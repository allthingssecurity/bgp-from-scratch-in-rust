//! The whole internet in a file: a public copy of what a village with many
//! neighbours has heard.

use crate::block::Block;
use std::collections::{HashMap, HashSet};
use std::io::{Error, ErrorKind, Read, Result};
use std::net::Ipv4Addr;

/// The records that we want: a table (13) with blocks of IPv4 (2).
const TABLE: u16 = 13;
const BLOCKS: u16 = 2;
/// The number of the fact that holds the path, as in chapter 3.
const PATH: u8 = 2;
const LONG: u8 = 0x10;

#[derive(Default)]
pub struct World {
    /// For each block: where does its path begin in `paths`, and how long
    /// is it?
    ways: HashMap<Block, (u32, u8)>,
    paths: Vec<u32>,
    /// How many ways were in the file, good and bad ones?
    pub heard: usize,
}

impl World {
    /// Read the file, one record after the other.
    pub fn read(file: &mut impl Read) -> Result<World> {
        let mut world = World::default();
        let mut head = [0; 12];
        let mut record = Vec::new();
        while more(file, &mut head)? {
            // 4 bytes for the time, 2 and 2 for the kind, 4 for the length
            let kind = u16::from_be_bytes([head[4], head[5]]);
            let part = u16::from_be_bytes([head[6], head[7]]);
            let length =
                u32::from_be_bytes([head[8], head[9], head[10], head[11]]);
            record.clear();
            file.take(length.into()).read_to_end(&mut record)?;
            if record.len() != length as usize {
                return Err(Error::other("the file is cut off"));
            }
            if (kind, part) == (TABLE, BLOCKS) {
                let broken = Error::other("this record is broken");
                world.add(&record).ok_or(broken)?;
            }
        }
        Ok(world)
    }

    /// One record: a block, and what each neighbour has said about it.
    fn add(&mut self, record: &[u8]) -> Option<()> {
        let mut rest = record.get(4..)?; // a number that we don't need
        let block = Block::take(&mut rest)?;
        let count = u16::from_be_bytes(take(&mut rest)?);
        let mut best: Option<Vec<u32>> = None;
        for _ in 0..count {
            let _who_and_when: [u8; 6] = take(&mut rest)?;
            let length = u16::from_be_bytes(take(&mut rest)?) as usize;
            let (facts, after) = rest.split_at_checked(length)?;
            rest = after;
            self.heard += 1;
            if let Some(path) = path(facts)
                && best.as_ref().is_none_or(|best| path.len() < best.len())
            {
                best = Some(path);
            }
        }
        if let Some(best) = best {
            let at = (self.paths.len() as u32, best.len() as u8);
            self.ways.insert(block, at);
            self.paths.extend(best);
        }
        Some(())
    }

    /// The smallest block with this address, and the way to it. Of a
    /// million blocks, only 33 can be the right one.
    pub fn find(&self, address: Ipv4Addr) -> Option<(Block, &[u32])> {
        (0..=32).rev().find_map(|length| {
            let block = Block::around(address, length);
            self.path(block).map(|path| (block, path))
        })
    }

    fn path(&self, block: Block) -> Option<&[u32]> {
        let (start, length) = *self.ways.get(&block)?;
        Some(&self.paths[start as usize..][..length as usize])
    }

    pub fn blocks(&self) -> usize {
        self.ways.len()
    }

    /// Networks that have a block of their own: the last ones on the paths.
    pub fn owners(&self) -> usize {
        let last = |block: &Block| self.path(*block)?.last().copied();
        self.ways
            .keys()
            .filter_map(last)
            .collect::<HashSet<_>>()
            .len()
    }

    /// How many paths have 1 network, 2 networks, and so on?
    pub fn lengths(&self) -> Vec<usize> {
        let mut counts = Vec::new();
        for (_, length) in self.ways.values() {
            let length = *length as usize;
            counts.resize(counts.len().max(length + 1), 0);
            counts[length] += 1;
        }
        counts
    }
}

/// Find the path among the facts about a way. Here each number has four
/// bytes. A network may stand there several times in a row, and counts once.
fn path(mut facts: &[u8]) -> Option<Vec<u32>> {
    while !facts.is_empty() {
        let [flags, kind] = take(&mut facts)?;
        let length = if flags & LONG == 0 {
            take::<1>(&mut facts)?[0].into()
        } else {
            u16::from_be_bytes(take(&mut facts)?)
        };
        let (mut content, after) = facts.split_at_checked(length.into())?;
        facts = after;
        if kind == PATH {
            let mut path = Vec::new();
            while !content.is_empty() {
                let [_order, count] = take(&mut content)?;
                for _ in 0..count {
                    path.push(u32::from_be_bytes(take(&mut content)?));
                }
            }
            path.dedup();
            return Some(path);
        }
    }
    None
}

/// Take a fixed number of bytes from the front.
fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (front, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(*front)
}

/// Fill the head, or find out that the file is over.
fn more(file: &mut impl Read, head: &mut [u8]) -> Result<bool> {
    if file.read(&mut head[..1])? == 0 {
        return Ok(false);
    }
    file.read_exact(&mut head[1..])
        .map(|()| true)
        .map_err(|e| match e.kind() {
            ErrorKind::UnexpectedEof => Error::other("the file is cut off"),
            _ => e,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One record with these ways to a block.
    fn record(block: &str, ways: &[&[u32]]) -> Vec<u8> {
        let block = Block::from_text(block).unwrap().to_bytes();
        let mut record = [&[0; 4], &block[..]].concat();
        record.extend((ways.len() as u16).to_be_bytes());
        for way in ways {
            let numbers: Vec<u8> =
                way.iter().flat_map(|one| one.to_be_bytes()).collect();
            let path = [&[2, way.len() as u8], &numbers[..]].concat();
            let head = [0x40, PATH, path.len() as u8];
            let facts = [&[0x40, 1, 1, 0], &head[..], &path].concat();
            record.extend([0; 6]);
            record.extend((facts.len() as u16).to_be_bytes());
            record.extend(facts);
        }
        let head = [0, 0, 0, 0, 0, 13, 0, 2];
        let length = (record.len() as u32).to_be_bytes();
        [&head[..], &length, &record].concat()
    }

    fn small_world() -> Vec<u8> {
        let mut file = record("10.0.0.0/8", &[&[1, 2, 3, 4], &[5, 5, 5, 4]]);
        file.extend([0, 0, 0, 0, 0, 13, 0, 1, 0, 0, 0, 3, 7, 7, 7]);
        file.extend(record("10.5.0.0/16", &[&[70_000, 80_000]]));
        file
    }

    #[test]
    fn the_smallest_block_and_the_shortest_way() {
        let world = World::read(&mut &small_world()[..]).unwrap();
        let find = |text: &str| {
            let (block, path) = world.find(text.parse().unwrap())?;
            Some((block.to_string(), path.to_vec()))
        };
        let large = Some(("10.0.0.0/8".to_string(), vec![5, 4]));
        let small = Some(("10.5.0.0/16".to_string(), vec![70_000, 80_000]));
        assert_eq!(find("10.6.1.1"), large);
        assert_eq!(find("10.5.1.1"), small);
        assert_eq!(find("11.5.1.1"), None);
        assert_eq!((world.blocks(), world.owners(), world.heard), (2, 2, 3));
        assert_eq!(world.lengths(), [0, 0, 2]);
    }

    #[test]
    fn a_file_that_is_cut_off_is_refused() {
        let file = small_world();
        let first = record("10.0.0.0/8", &[&[1, 2, 3, 4], &[5, 5, 5, 4]]).len();
        let whole = [0, first, first + 15, file.len()];
        for end in 0..file.len() {
            let read = World::read(&mut &file[..end]);
            assert_eq!(read.is_ok(), whole.contains(&end), "{end}");
        }
    }
}
