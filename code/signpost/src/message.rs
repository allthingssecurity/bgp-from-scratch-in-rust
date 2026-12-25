//! The messages of BGP: from bytes and to bytes.

use crate::block::Block;
use std::io::{Error, Read, Result};
use std::net::Ipv4Addr;

/// Every message begins with 16 bytes of 255. They mean nothing today.
const START: [u8; 16] = [255; 16];
/// The start, two bytes for the length, and one for the kind.
const HEAD: usize = 19;
const LONGEST: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// OPEN: who I am, and how many seconds of silence I accept.
    Open {
        number: u16,
        silence: u16,
        id: [u8; 4],
    },
    /// UPDATE: the news.
    News(News),
    /// NOTIFICATION: something is wrong, and I close the line.
    Goodbye { reason: u8, detail: u8 },
    /// KEEPALIVE: I am still here.
    StillHere,
}
use Message::*;

/// Some blocks can no longer be reached through me, and others can.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub taken_back: Vec<Block>,
    /// The way to all the blocks in the next line.
    pub way: Option<Way>,
    pub blocks: Vec<Block>,
}

/// How a block can be reached.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// The villages on the way. The one who told us comes first.
    pub path: Vec<u16>,
    /// The address to which the letters go next.
    pub next: Ipv4Addr,
}

impl Message {
    pub fn to_bytes(&self) -> Vec<u8> {
        let (kind, content) = match self {
            Open {
                number,
                silence,
                id,
            } => {
                let mut content = vec![4]; // version 4 of BGP
                content.extend(number.to_be_bytes());
                content.extend(silence.to_be_bytes());
                content.extend(id);
                content.push(0); // no extra wishes
                (1, content)
            }
            News(news) => (2, news.to_bytes()),
            Goodbye { reason, detail } => (3, vec![*reason, *detail]),
            StillHere => (4, vec![]),
        };
        let length = (HEAD + content.len()) as u16;
        [&START[..], &length.to_be_bytes(), &[kind], &content].concat()
    }

    fn from_parts(kind: u8, content: &[u8]) -> Option<Message> {
        match (kind, content) {
            (1, [4, n1, n2, s1, s2, i1, i2, i3, i4, _, ..]) => Some(Open {
                number: u16::from_be_bytes([*n1, *n2]),
                silence: u16::from_be_bytes([*s1, *s2]),
                id: [*i1, *i2, *i3, *i4],
            }),
            (2, content) => News::from_bytes(content).map(Message::News),
            (3, [reason, detail, ..]) => Some(Goodbye {
                reason: *reason,
                detail: *detail,
            }),
            (4, []) => Some(StillHere),
            _ => None,
        }
    }

    /// Read one message from a line: the head first, then the rest.
    pub fn read(line: &mut impl Read) -> Result<Message> {
        let mut head = [0; HEAD];
        line.read_exact(&mut head)?;
        let length = u16::from_be_bytes([head[16], head[17]]) as usize;
        if head[..16] != START || !(HEAD..=LONGEST).contains(&length) {
            return Err(Error::other("this is not BGP"));
        }
        let mut content = vec![0; length - HEAD];
        line.read_exact(&mut content)?;
        Message::from_parts(head[18], &content)
            .ok_or(Error::other("I can't read this message"))
    }
}

// The numbers of the facts about a way, and what must stand before each.
const ORIGIN: u8 = 1;
const PATH: u8 = 2;
const NEXT: u8 = 3;
/// "Everybody has to understand this fact."
const MUST_KNOW: u8 = 0x40;
/// The length of this fact has two bytes and not one.
const LONG: u8 = 0x10;

impl Way {
    /// Three facts: where the news comes from, the path, the next step.
    fn to_bytes(&self) -> Vec<u8> {
        let mut path = vec![2, self.path.len() as u8]; // 2: in this order
        path.extend(self.path.iter().flat_map(|one| one.to_be_bytes()));
        [
            fact(ORIGIN, &[0]), // 0: from the village itself
            fact(PATH, &path),
            fact(NEXT, &self.next.octets()),
        ]
        .concat()
    }

    fn from_bytes(mut bytes: &[u8]) -> Option<Way> {
        let (mut path, mut next) = (None, None);
        while !bytes.is_empty() {
            let [flags, kind, ..] = *bytes else {
                return None;
            };
            bytes = &bytes[2..];
            let length = if flags & LONG == 0 { 1 } else { 2 };
            let content = take_part(&mut bytes, length)?;
            match (kind, content) {
                (PATH, []) => path = Some(vec![]),
                (PATH, [2, count, all @ ..]) => {
                    if all.len() != 2 * *count as usize {
                        return None;
                    }
                    let one = |two: &[u8]| u16::from_be_bytes([two[0], two[1]]);
                    path = Some(all.chunks(2).map(one).collect());
                }
                (NEXT, [a, b, c, d]) => {
                    next = Some(Ipv4Addr::new(*a, *b, *c, *d));
                }
                (PATH | NEXT, _) => return None,
                // Facts that we don't know, or don't need.
                _ => {}
            }
        }
        Some(Way {
            path: path?,
            next: next?,
        })
    }
}

fn fact(kind: u8, content: &[u8]) -> Vec<u8> {
    match u8::try_from(content.len()) {
        Ok(length) => [&[MUST_KNOW, kind, length], content].concat(),
        Err(_) => {
            let [a, b] = (content.len() as u16).to_be_bytes();
            [&[MUST_KNOW | LONG, kind, a, b], content].concat()
        }
    }
}

/// Take a length of one or two bytes from the front, and then as many bytes
/// as it says.
fn take_part<'a>(bytes: &mut &'a [u8], size: usize) -> Option<&'a [u8]> {
    let (length, rest) = bytes.split_at_checked(size)?;
    let length = length.iter().fold(0, |sum, &b| sum * 256 + b as usize);
    let (part, rest) = rest.split_at_checked(length)?;
    *bytes = rest;
    Some(part)
}

/// The content of an UPDATE has three parts: what is taken back, the facts
/// about the way, and the blocks.
impl News {
    fn to_bytes(&self) -> Vec<u8> {
        let taken_back = to_bytes(&self.taken_back);
        let way = self.way.as_ref().map(Way::to_bytes).unwrap_or_default();
        let mut content = Vec::new();
        for part in [taken_back, way] {
            content.extend((part.len() as u16).to_be_bytes());
            content.extend(part);
        }
        content.extend(to_bytes(&self.blocks));
        content
    }

    fn from_bytes(mut content: &[u8]) -> Option<News> {
        let taken_back = take_part(&mut content, 2)?;
        let way = take_part(&mut content, 2)?;
        let news = News {
            taken_back: take_blocks(taken_back)?,
            way: Way::from_bytes(way),
            blocks: take_blocks(content)?,
        };
        // Blocks without a way are of no use.
        (news.way.is_some() || news.blocks.is_empty()).then_some(news)
    }
}

fn to_bytes(blocks: &[Block]) -> Vec<u8> {
    blocks.iter().flat_map(|one| one.to_bytes()).collect()
}

fn take_blocks(mut bytes: &[u8]) -> Option<Vec<Block>> {
    let mut blocks = Vec::new();
    while !bytes.is_empty() {
        blocks.push(Block::take(&mut bytes)?);
    }
    Some(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: Message = Open {
        number: 64501,
        silence: 9,
        id: [10, 1, 0, 1],
    };

    #[test]
    fn an_open_message_has_29_bytes() {
        let bytes = HELLO.to_bytes();
        assert_eq!(bytes.len(), 29);
        let after_start = [0, 29, 1, 4, 251, 245, 0, 9, 10, 1, 0, 1, 0];
        assert_eq!(bytes[16..], after_start);
    }

    fn harbour_through_bridge() -> Message {
        News(News {
            taken_back: vec![],
            way: Some(Way {
                path: vec![64502, 64505],
                next: Ipv4Addr::new(10, 2, 0, 1),
            }),
            blocks: vec![Block::from_text("10.5.0.0/16").unwrap()],
        })
    }

    #[test]
    fn the_news_has_these_bytes() {
        let expected = [
            0, 0, // nothing is taken back
            0, 20, // so many bytes about the way
            0x40, 1, 1, 0, // where the news comes from
            0x40, 2, 6, 2, 2, 251, 246, 251, 249, // the path
            0x40, 3, 4, 10, 2, 0, 1, // the next step
            16, 10, 5, // the block
        ];
        let bytes = harbour_through_bridge().to_bytes();
        assert_eq!(bytes[HEAD..], expected);
    }

    /// What BIRD, a program that networks use, said to us on 25 December
    /// 2026: 203.0.113.0/24 through 64502.
    #[test]
    fn we_can_read_the_news_of_another_program() {
        let digits = "00000012400101004002040201fbf6400304ac11000218cb0071";
        let byte = |i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap();
        let content: Vec<u8> = (0..digits.len()).step_by(2).map(byte).collect();
        let news = News::from_bytes(&content).unwrap();
        let way = Way {
            path: vec![64502],
            next: Ipv4Addr::new(172, 17, 0, 2),
        };
        assert_eq!(news.way, Some(way));
        assert_eq!(news.blocks, [Block::from_text("203.0.113.0/24").unwrap()]);
        // At the end of its list, it sends an empty one.
        assert_eq!(News::from_bytes(&[0; 4]), Some(News::default()));
    }

    #[test]
    fn a_block_that_is_taken_back_needs_no_way() {
        let harbour = Block::from_text("10.5.0.0/16").unwrap();
        let news = News {
            taken_back: vec![harbour],
            ..News::default()
        };
        assert_eq!(news.to_bytes(), [0, 3, 16, 10, 5, 0, 0]);
        assert_eq!(News::from_bytes(&news.to_bytes()), Some(news));
    }

    #[test]
    fn news_that_is_cut_off_is_refused() {
        let bytes = harbour_through_bridge().to_bytes();
        for end in HEAD..bytes.len() - 3 {
            assert_eq!(News::from_bytes(&bytes[HEAD..end]), None, "{end}");
        }
    }

    #[test]
    fn a_very_long_path_fits_too() {
        let mut long = harbour_through_bridge();
        if let News(News { way: Some(way), .. }) = &mut long {
            way.path = (1..=200).collect();
        }
        let bytes = long.to_bytes();
        assert_eq!(Message::read(&mut &bytes[..]).unwrap(), long);
    }

    #[test]
    fn what_goes_in_comes_out() {
        let goodbye = Goodbye {
            reason: 4,
            detail: 0,
        };
        let mut line = Vec::new();
        let news = harbour_through_bridge();
        for message in [&HELLO, &StillHere, &news, &goodbye] {
            line.extend(message.to_bytes());
        }
        let mut line = &line[..];
        for message in [HELLO, StillHere, news, goodbye] {
            assert_eq!(Message::read(&mut line).unwrap(), message);
        }
        assert!(Message::read(&mut line).is_err());
    }

    /// Somebody else knocks at the door: a browser, or a broken program.
    #[test]
    fn other_bytes_are_refused() {
        let browser = b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert!(Message::read(&mut &browser[..]).is_err());
        for at in 0..29 {
            let mut bytes = HELLO.to_bytes();
            bytes[at] ^= 0x80;
            let read = Message::read(&mut &bytes[..]);
            assert!(read.is_err() || read.unwrap() != HELLO || at == 28);
        }
    }

    #[test]
    fn a_length_that_is_too_large_or_too_small_is_refused() {
        for length in [0u16, 18, 4097, 65535] {
            let mut bytes = StillHere.to_bytes();
            bytes[16..18].copy_from_slice(&length.to_be_bytes());
            assert!(Message::read(&mut &bytes[..]).is_err());
        }
    }
}
