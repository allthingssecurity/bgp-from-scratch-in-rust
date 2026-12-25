//! Addresses, and blocks of addresses.

use std::fmt;
use std::net::Ipv4Addr;

/// All addresses that begin in the same way. `length` says how many of the
/// 32 bits are the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Block {
    start: u32,
    length: u8,
}

impl Block {
    pub fn new(start: Ipv4Addr, length: u8) -> Option<Block> {
        let start = u32::from(start);
        (length <= 32 && start & !mask(length) == 0)
            .then_some(Block { start, length })
    }

    /// The block of this length that has the address.
    pub fn around(address: Ipv4Addr, length: u8) -> Block {
        let start = u32::from(address) & mask(length);
        Block { start, length }
    }

    /// From a text such as 10.5.0.0/16.
    pub fn from_text(text: &str) -> Option<Block> {
        let (start, length) = text.split_once('/')?;
        Block::new(start.parse().ok()?, length.parse().ok()?)
    }

    pub fn length(&self) -> u8 {
        self.length
    }

    /// Does this address belong to the block?
    pub fn has(&self, address: Ipv4Addr) -> bool {
        u32::from(address) & mask(self.length) == self.start
    }

    /// Is the other block the same one, or a part of this one?
    pub fn covers(&self, other: Block) -> bool {
        self.length <= other.length && self.has(other.start.into())
    }

    /// The length, then only as many bytes as are needed.
    pub fn to_bytes(self) -> Vec<u8> {
        let needed = self.length.div_ceil(8) as usize;
        [&[self.length], &self.start.to_be_bytes()[..needed]].concat()
    }

    /// Take one block from the front of a row of bytes.
    pub fn take(bytes: &mut &[u8]) -> Option<Block> {
        let (&length, rest) = bytes.split_first()?;
        let needed = length.div_ceil(8) as usize;
        if length > 32 || rest.len() < needed {
            return None;
        }
        let mut start = [0; 4];
        start[..needed].copy_from_slice(&rest[..needed]);
        *bytes = &rest[needed..];
        // Bits after the length mean nothing, so we make them 0.
        let start = u32::from_be_bytes(start) & mask(length);
        Some(Block { start, length })
    }
}

/// As many ones as the length says, and then zeros.
fn mask(length: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(length)).unwrap_or(0)
}

impl fmt::Display for Block {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", Ipv4Addr::from(self.start), self.length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(text: &str) -> Block {
        Block::from_text(text).unwrap()
    }

    #[test]
    fn an_address_is_in_the_block_if_it_begins_in_the_same_way() {
        let harbour = block("10.5.0.0/16");
        for (address, inside) in [
            ("10.5.0.0", true),
            ("10.5.7.20", true),
            ("10.5.255.255", true),
            ("10.6.0.0", false),
            ("10.4.255.255", false),
        ] {
            let address = address.parse().unwrap();
            assert_eq!(harbour.has(address), inside, "{address}");
        }
        assert!(block("0.0.0.0/0").has("203.0.113.9".parse().unwrap()));
    }

    #[test]
    fn what_goes_in_comes_out_for_every_length() {
        for length in 0..=32 {
            let start = Ipv4Addr::from(0xCB00_71FF & mask(length));
            let one = Block::new(start, length).unwrap();
            assert_eq!(block(&one.to_string()), one);
            let bytes = one.to_bytes();
            assert_eq!(bytes.len(), 1 + length.div_ceil(8) as usize);
            let mut rest = &bytes[..];
            assert_eq!(Block::take(&mut rest), Some(one));
            assert!(rest.is_empty());
        }
    }

    #[test]
    fn broken_blocks_are_refused() {
        for text in ["10.5.0.0", "10.5.0.0/33", "10.5.0.1/16", "x/8"] {
            assert_eq!(Block::from_text(text), None, "{text}");
        }
        for bytes in [&[33, 1, 2, 3, 4, 5][..], &[16, 10], &[]] {
            assert_eq!(Block::take(&mut &bytes[..]), None);
        }
    }
}
