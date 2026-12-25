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

pub const VILLAGES: [Village; 5] = [
    village("Mill", 64501, 1791),
    village("Bridge", 64502, 1792),
    village("Hill", 64503, 1793),
    village("Lake", 64504, 1794),
    village("Harbour", 64505, 1795),
];

/// A road joins two villages.
pub type Road = (&'static Village, &'static Village);

pub fn roads() -> Vec<Road> {
    let road = |a: usize, b: usize| (&VILLAGES[a - 1], &VILLAGES[b - 1]);
    vec![road(1, 2), road(2, 5), road(1, 3), road(3, 4), road(4, 5)]
}

/// Who lives at the other end of my roads?
pub fn neighbours(me: &Village, roads: &[Road]) -> Vec<&'static Village> {
    let other_end = |&(a, b): &Road| match () {
        _ if a == me => Some(b),
        _ if b == me => Some(a),
        _ => None,
    };
    roads.iter().filter_map(other_end).collect()
}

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

/// For the screen: names are easier to read than numbers.
pub fn name_of(number: u16) -> String {
    match VILLAGES.iter().find(|one| one.number == number) {
        Some(village) => village.name.to_string(),
        None => number.to_string(),
    }
}
