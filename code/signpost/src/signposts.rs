//! The thinking: what have I heard, and which way is best? There are no
//! lines and no threads here.

use crate::block::Block;
use crate::country::Village;
use crate::message::Way;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

pub struct Signposts {
    me: &'static Village,
    /// For each block: who told me, and what.
    heard: BTreeMap<Block, BTreeMap<u16, Way>>,
}

impl Signposts {
    /// At the beginning I know only my own block. Its path is empty,
    /// because the letter is already there.
    pub fn new(me: &'static Village) -> Signposts {
        let way = Way {
            path: vec![],
            next: me.address(),
        };
        let mine = BTreeMap::from([(me.number, way)]);
        Signposts {
            me,
            heard: BTreeMap::from([(me.block(), mine)]),
        }
    }

    /// Write down what a neighbour says. It takes the place of what the same
    /// neighbour has said about this block before.
    pub fn hear(&mut self, from: u16, block: Block, way: Way) {
        let ways = self.heard.entry(block).or_default();
        ways.remove(&from);
        // Am I on this way myself? Then it is a circle.
        if !way.path.contains(&self.me.number) {
            ways.insert(from, way);
        }
    }

    /// The neighbour takes back what it has said about this block.
    pub fn take_back(&mut self, from: u16, block: Block) {
        if let Some(ways) = self.heard.get_mut(&block) {
            ways.remove(&from);
        }
    }

    /// The shortest way. If two are equally short, the neighbour with the
    /// smaller number wins.
    pub fn best(&self, block: Block) -> Option<(u16, &Way)> {
        let ways = self.heard.get(&block)?;
        let (from, way) = ways
            .iter()
            .min_by_key(|(from, way)| (way.path.len(), **from))?;
        Some((*from, way))
    }

    /// What I tell my neighbours: the best way, with my own number in front.
    pub fn to_tell(&self, block: Block) -> Option<Way> {
        let (_, way) = self.best(block)?;
        Some(Way {
            path: [&[self.me.number], &way.path[..]].concat(),
            next: self.me.address(),
        })
    }

    pub fn blocks(&self) -> Vec<Block> {
        self.heard.keys().copied().collect()
    }

    /// A letter is here. Which neighbour gets it? If several signposts fit,
    /// the one with the smallest block wins.
    pub fn next_step(&self, address: Ipv4Addr) -> Option<u16> {
        let fits =
            |block: &Block| block.has(address) && self.best(*block).is_some();
        let blocks = self.blocks().into_iter().filter(fits);
        let block = blocks.max_by_key(|block| block.length())?;
        self.best(block).map(|(from, _)| from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::VILLAGES;

    const HARBOUR: &str = "10.5.0.0/16";

    fn block(text: &str) -> Block {
        Block::from_text(text).unwrap()
    }

    fn way(path: &[u16]) -> Way {
        Way {
            path: path.to_vec(),
            next: Ipv4Addr::new(10, 9, 0, 1),
        }
    }

    /// Mill, after its two neighbours have told it about Harbour.
    fn mill() -> Signposts {
        let mut mill = Signposts::new(&VILLAGES[0]);
        mill.hear(64503, block(HARBOUR), way(&[64503, 64504, 64505]));
        mill.hear(64502, block(HARBOUR), way(&[64502, 64505]));
        mill
    }

    fn best(signposts: &Signposts) -> Option<u16> {
        signposts.best(block(HARBOUR)).map(|(from, _)| from)
    }

    #[test]
    fn the_shorter_way_wins() {
        assert_eq!(best(&mill()), Some(64502));
        let told = mill().to_tell(block(HARBOUR)).unwrap();
        assert_eq!(told.path, [64501, 64502, 64505]);
        assert_eq!(told.next, Ipv4Addr::new(10, 1, 0, 1));
    }

    #[test]
    fn with_equally_short_ways_the_smaller_number_wins() {
        let mut mill = mill();
        mill.hear(64503, block(HARBOUR), way(&[64503, 64505]));
        assert_eq!(best(&mill), Some(64502));
    }

    #[test]
    fn new_news_takes_the_place_of_the_old() {
        let mut mill = mill();
        let long = way(&[64502, 64510, 64509, 64508, 64505]);
        mill.hear(64502, block(HARBOUR), long);
        assert_eq!(best(&mill), Some(64503));
    }

    #[test]
    fn what_is_taken_back_no_longer_counts() {
        let mut mill = mill();
        mill.take_back(64502, block(HARBOUR));
        assert_eq!(best(&mill), Some(64503));
        mill.take_back(64503, block(HARBOUR));
        assert_eq!(best(&mill), None);
        assert_eq!(mill.to_tell(block(HARBOUR)), None);
    }

    #[test]
    fn a_circle_is_not_a_way() {
        let mut mill = mill();
        let circle = way(&[64502, 64501, 64503, 64505]);
        mill.hear(64502, block(HARBOUR), circle);
        assert_eq!(best(&mill), Some(64503));
    }

    #[test]
    fn the_smallest_block_wins_even_if_its_way_is_longer() {
        let mut mill = mill();
        let quay = block("10.5.7.0/24");
        mill.hear(64503, quay, way(&[64503, 64504, 64505]));
        let step = |text: &str| mill.next_step(text.parse().unwrap());
        assert_eq!(step("10.5.7.20"), Some(64503));
        assert_eq!(step("10.5.8.20"), Some(64502));
        assert_eq!(step("10.1.0.9"), Some(64501));
        assert_eq!(step("10.9.0.9"), None);
    }
}
