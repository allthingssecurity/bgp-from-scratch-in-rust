//! Two public lists. The first says who may announce a block, the second
//! whom each village pays. On the internet every entry is signed by the
//! one who made it. Here we write them down ourselves.

use crate::block::Block;
use crate::country::{Deal, VILLAGES};
use std::net::Ipv4Addr;

/// "This village may announce this block, and parts of it, but no part that
/// is smaller than /longest."
pub struct Entry {
    pub block: Block,
    pub longest: u8,
    pub owner: u16,
}

/// Each village has made one entry for its own block.
pub fn owners() -> Vec<Entry> {
    let entry = |place: u8| Entry {
        block: Block::around(Ipv4Addr::new(10, place, 0, 0), 16),
        longest: 16,
        owner: 64500 + u16::from(place),
    };
    (1..=VILLAGES.len() as u8).map(entry).collect()
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    Right,
    /// There is no entry about this block.
    Unknown,
    /// There is an entry, but it says something else.
    Wrong,
}

/// May this village announce the block?
pub fn may_announce(list: &[Entry], owner: u16, block: Block) -> Answer {
    let about: Vec<&Entry> =
        list.iter().filter(|one| one.block.covers(block)).collect();
    let fits =
        |one: &&Entry| one.owner == owner && block.length() <= one.longest;
    match about.iter().any(fits) {
        true => Answer::Right,
        false if about.is_empty() => Answer::Unknown,
        false => Answer::Wrong,
    }
}

/// Whom does this village pay?
fn pays(number: u16) -> &'static [u16] {
    match number {
        64501 => &[64502, 64503],
        64502 => &[64505],
        64503 => &[64504],
        64504 => &[64505],
        _ => &[],
    }
}

/// Can the news have come this way? From its owner it goes up, to those who
/// are paid. Then it may cross one road between equals, and go down again.
pub fn way_is_possible(path: &[u16], deal: Deal) -> bool {
    let pays = |a: &u16, b: &u16| pays(*a).contains(b);
    let roads = path.len().saturating_sub(1);
    // The path begins next to me, and ends with the owner of the block.
    let down = path.windows(2).take_while(|two| pays(&two[0], &two[1]));
    let up = path
        .windows(2)
        .rev()
        .take_while(|two| pays(&two[1], &two[0]));
    let (down, up) = (down.count(), up.count());
    match deal {
        // I pay this neighbour, so it may tell me everything.
        Deal::IPay => up + down + 1 >= roads,
        // To me or to an equal, only news from below may be told.
        _ => up == roads,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Deal::*;

    #[test]
    fn the_list_of_owners() {
        let list = owners();
        let ask = |owner, text: &str| {
            may_announce(&list, owner, Block::from_text(text).unwrap())
        };
        assert_eq!(ask(64501, "10.1.0.0/16"), Answer::Right);
        assert_eq!(ask(64502, "10.1.0.0/16"), Answer::Wrong);
        assert_eq!(ask(64502, "10.1.7.0/24"), Answer::Wrong);
        // Not even the owner, because the entry says /16.
        assert_eq!(ask(64501, "10.1.7.0/24"), Answer::Wrong);
        assert_eq!(ask(64502, "10.9.0.0/16"), Answer::Unknown);
        assert_eq!(ask(64502, "10.0.0.0/8"), Answer::Unknown);
    }

    #[test]
    fn news_goes_up_and_then_down() {
        let (mill, bridge, hill, lake, harbour) =
            (64501, 64502, 64503, 64504, 64505);
        for (path, deal, possible) in [
            (&[mill][..], TheyPay, true),
            (&[lake, hill, mill], TheyPay, true),
            // Up on one side, down on the other.
            (&[bridge, harbour, lake, hill], IPay, true),
            (&[bridge, harbour, lake, hill], NobodyPays, false),
            // The leak of chapter 8.
            (&[mill, hill, lake], TheyPay, false),
            (&[hill, mill, bridge, harbour], IPay, false),
            // Bridge has no road to Hill.
            (&[bridge, hill], TheyPay, false),
        ] {
            assert_eq!(way_is_possible(path, deal), possible, "{path:?}");
        }
    }
}
