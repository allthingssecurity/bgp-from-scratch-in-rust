//! The villages of our small country.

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

pub fn by_name(name: &str) -> Option<&'static Village> {
    VILLAGES.iter().find(|one| one.name == name)
}

pub fn by_number(number: u16) -> Option<&'static Village> {
    VILLAGES.iter().find(|one| one.number == number)
}
