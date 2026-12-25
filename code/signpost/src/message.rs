//! The messages of BGP: from bytes and to bytes.

use std::io::{Error, Read, Result};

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
    /// NOTIFICATION: something is wrong, and I close the line.
    Goodbye { reason: u8, detail: u8 },
    /// KEEPALIVE: I am still here.
    StillHere,
}
use Message::*;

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

    /// The name that the rules of BGP give it, for the screen.
    pub fn name(&self) -> &'static str {
        match self {
            Open { .. } => "OPEN",
            Goodbye { .. } => "NOTIFICATION",
            StillHere => "KEEPALIVE",
        }
    }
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

    #[test]
    fn what_goes_in_comes_out() {
        let goodbye = Goodbye {
            reason: 4,
            detail: 0,
        };
        let mut line = Vec::new();
        for message in [&HELLO, &StillHere, &goodbye] {
            line.extend(message.to_bytes());
        }
        let mut line = &line[..];
        for message in [HELLO, StillHere, goodbye] {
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
