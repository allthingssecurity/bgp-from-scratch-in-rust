//! The thinking: what have I heard, and which way is best? There are no
//! lines and no threads here.

use crate::block::Block;
use crate::country::{Deal, Neighbours, Village};
use crate::lists::{self, Answer};
use crate::message::Way;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

/// Which of the public lists does this village look at?
#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
pub enum Checks {
    #[default]
    Nothing,
    Owners,
    OwnersAndWays,
}

pub struct Signposts {
    me: &'static Village,
    /// What have I agreed with each neighbour?
    deals: BTreeMap<u16, Deal>,
    /// For each block: who told me, and what.
    heard: BTreeMap<Block, BTreeMap<u16, Way>>,
    /// A mistake in the settings: I tell everybody everything.
    pub careless: bool,
    pub checks: Checks,
}

impl Signposts {
    /// At the beginning I know only my own block. Its path is empty,
    /// because the letter is already there.
    pub fn new(me: &'static Village, neighbours: &Neighbours) -> Signposts {
        let deal = |(who, deal): &(&Village, Deal)| (who.number, *deal);
        let mut signposts = Signposts {
            me,
            deals: neighbours.iter().map(deal).collect(),
            heard: BTreeMap::new(),
            careless: false,
            checks: Checks::Nothing,
        };
        signposts.claim(me.block());
        signposts
    }

    /// Say that a block is mine. Nobody checks whether that is true.
    pub fn claim(&mut self, block: Block) {
        self.pretend(block, vec![]);
    }

    /// Invent a way, with other villages on it.
    pub fn pretend(&mut self, block: Block, path: Vec<u16>) {
        let next = self.me.address();
        self.hear(self.me.number, block, Way { path, next });
    }

    /// Write down what a neighbour says. It takes the place of what the same
    /// neighbour has said about this block before.
    pub fn hear(&mut self, from: u16, block: Block, way: Way) {
        let refused = self.why_not(from, block, &way).is_some();
        let ways = self.heard.entry(block).or_default();
        ways.remove(&from);
        if !refused {
            ways.insert(from, way);
        }
    }

    /// Is there a reason not to believe this?
    pub fn why_not(&self, from: u16, block: Block, way: &Way) -> Option<&str> {
        // Am I on this way myself? Then it is a circle.
        if way.path.contains(&self.me.number) {
            return Some("a circle");
        }
        let owner = *way.path.last()?;
        if from == self.me.number || self.checks == Checks::Nothing {
            return None;
        }
        let list = lists::owners();
        if lists::may_announce(&list, owner, block) == Answer::Wrong {
            return Some("refused: not the owner");
        }
        let possible = lists::way_is_possible(&way.path, self.deal(from));
        if self.checks == Checks::OwnersAndWays && !possible {
            return Some("refused: nobody would carry this");
        }
        None
    }

    /// The neighbour takes back what it has said about this block.
    pub fn take_back(&mut self, from: u16, block: Block) {
        if let Some(ways) = self.heard.get_mut(&block) {
            ways.remove(&from);
        }
    }

    /// The best way. Money comes first, then the length. If both are equal,
    /// the neighbour with the smaller number wins.
    pub fn best(&self, block: Block) -> Option<(u16, &Way)> {
        let ways = self.heard.get(&block)?;
        let order = |(from, way): &(&u16, &Way)| {
            (self.deal(**from), way.path.len(), **from)
        };
        let (from, way) = ways.iter().min_by_key(order)?;
        Some((*from, way))
    }

    /// My own block costs nothing, so it counts like the best deal.
    fn deal(&self, number: u16) -> Deal {
        *self.deals.get(&number).unwrap_or(&Deal::TheyPay)
    }

    /// What I tell this neighbour: the best way, with my own number in
    /// front. But only if one of the two pays me for the letters.
    pub fn to_tell(&self, to: u16, block: Block) -> Option<Way> {
        let (from, way) = self.best(block)?;
        let paid = [self.deal(from), self.deal(to)].contains(&Deal::TheyPay);
        (paid || self.careless).then(|| Way {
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
    use crate::country::{Deal::*, VILLAGES};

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

    const BRIDGE: u16 = 64502;
    const HILL: u16 = 64503;

    /// Mill, after its two neighbours have told it about Harbour.
    fn mill_with(bridge: Deal, hill: Deal) -> Signposts {
        let neighbours = vec![(&VILLAGES[1], bridge), (&VILLAGES[2], hill)];
        let mut mill = Signposts::new(&VILLAGES[0], &neighbours);
        mill.hear(HILL, block(HARBOUR), way(&[64503, 64504, 64505]));
        mill.hear(BRIDGE, block(HARBOUR), way(&[64502, 64505]));
        mill
    }

    fn mill() -> Signposts {
        mill_with(IPay, IPay)
    }

    fn best(signposts: &Signposts) -> Option<u16> {
        signposts.best(block(HARBOUR)).map(|(from, _)| from)
    }

    #[test]
    fn the_shorter_way_wins() {
        assert_eq!(best(&mill()), Some(64502));
        let told = mill_with(TheyPay, IPay)
            .to_tell(HILL, block(HARBOUR))
            .unwrap();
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
    fn money_comes_before_the_length() {
        assert_eq!(best(&mill_with(IPay, TheyPay)), Some(HILL));
        assert_eq!(best(&mill_with(IPay, NobodyPays)), Some(HILL));
        assert_eq!(best(&mill_with(NobodyPays, TheyPay)), Some(HILL));
        assert_eq!(best(&mill_with(NobodyPays, NobodyPays)), Some(BRIDGE));
    }

    /// Nobody carries letters between two others for nothing.
    #[test]
    fn i_tell_a_way_only_if_one_of_the_two_pays() {
        for (from, to, told) in [
            (TheyPay, TheyPay, true),
            (TheyPay, NobodyPays, true),
            (TheyPay, IPay, true),
            (NobodyPays, TheyPay, true),
            (IPay, TheyPay, true),
            (NobodyPays, NobodyPays, false),
            (NobodyPays, IPay, false),
            (IPay, NobodyPays, false),
            (IPay, IPay, false),
        ] {
            let mut mill = mill_with(from, to);
            mill.take_back(HILL, block(HARBOUR));
            let way = mill.to_tell(HILL, block(HARBOUR));
            assert_eq!(way.is_some(), told, "{from:?} {to:?}");
            // My own block I tell to everybody.
            assert!(mill.to_tell(HILL, block("10.1.0.0/16")).is_some());
        }
    }

    #[test]
    fn a_claim_wins_even_if_it_is_false() {
        let mut mill = mill();
        mill.claim(block(HARBOUR));
        assert_eq!(best(&mill), Some(64501));
        let told = mill.to_tell(HILL, block(HARBOUR)).unwrap();
        assert_eq!(told.path, [64501]);
    }

    #[test]
    fn a_village_that_checks_refuses_false_news() {
        let small = block("10.5.7.0/24");
        for (checks, claim, invented) in [
            (Checks::Nothing, true, true),
            (Checks::Owners, false, true),
            (Checks::OwnersAndWays, false, false),
        ] {
            let mut mill = mill();
            mill.checks = checks;
            mill.hear(HILL, small, way(&[64503]));
            assert_eq!(mill.best(small).is_some(), claim);
            // Hill has no road to Harbour, and Harbour doesn't pay it.
            mill.deals.insert(HILL, NobodyPays);
            mill.hear(HILL, block(HARBOUR), way(&[64503, 64505]));
            assert_eq!(best(&mill) == Some(HILL), invented);
        }
    }

    #[test]
    fn a_careless_village_tells_everything() {
        let mut mill = mill();
        assert_eq!(mill.to_tell(HILL, block(HARBOUR)), None);
        mill.careless = true;
        let told = mill.to_tell(HILL, block(HARBOUR)).unwrap();
        assert_eq!(told.path, [64501, 64502, 64505]);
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
        assert_eq!(mill.to_tell(HILL, block(HARBOUR)), None);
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
