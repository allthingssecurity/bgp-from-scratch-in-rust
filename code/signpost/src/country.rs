//! The villages of our small country.

use crate::block::Block;
use std::net::Ipv4Addr;

/// Everybody lives on this computer, and has a door of their own.
pub const HERE: &str = "127.0.0.1";

#[derive(Debug, PartialEq)]
pub struct Village {
    pub name: &'static str,
    /// Its number. No two villages have the same one.
    pub number: u16,
    pub door: u16,
}

pub const VILLAGES: [Village; 2] =
    [village("Mill", 64501, 1791), village("Bridge", 64502, 1792)];

const fn village(name: &'static str, number: u16, door: u16) -> Village {
    Village { name, number, door }
}

impl Village {
    /// 1 for Mill, 2 for Bridge, and so on.
    fn place(&self) -> u8 {
        (self.number - 64500) as u8
    }

    /// The addresses in this village: 10.1.0.0/16 for Mill, 10.2.0.0/16 for
    /// Bridge.
    pub fn block(&self) -> Block {
        let start = Ipv4Addr::new(10, self.place(), 0, 0);
        Block::new(start, 16).expect("a good block")
    }

    /// The address of the signpost itself.
    pub fn address(&self) -> Ipv4Addr {
        Ipv4Addr::new(10, self.place(), 0, 1)
    }
}

pub fn by_name(name: &str) -> Option<&'static Village> {
    VILLAGES.iter().find(|one| one.name == name)
}

pub fn by_number(number: u16) -> Option<&'static Village> {
    VILLAGES.iter().find(|one| one.number == number)
}
