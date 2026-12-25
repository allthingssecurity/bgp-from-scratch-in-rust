//! signpost: a small program that tells other networks the way. For learning
//! only.

mod block;
mod country;
mod lists;
mod map;
mod message;
mod signposts;
mod talk;
mod village;
mod world;

use block::Block;
use std::io::{BufReader, Error, Result};
use world::World;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let result = match words[..] {
        [] => {
            println!("signpost {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["country", ref rest @ ..] => map::run(rest),
        ["world", ref addresses @ ..] => world(addresses),
        ["meet", "BIRD"] => meet_bird(),
        [name] => village(name),
        ["is", address, "in", block] => is_in(address, block),
        _ => {
            println!(
                "signpost knows: country, world, meet BIRD, Mill, is ADDRESS in BLOCK"
            );
            Ok(())
        }
    };
    if let Err(problem) = result {
        println!("it did not work: {problem}");
    }
}

/// One village in this window. The others run in other windows.
fn village(name: &str) -> Result<()> {
    let nobody = || Error::other(format!("there is no village called {name}"));
    let me = country::by_name(name).ok_or_else(nobody)?;
    let neighbours = country::neighbours(me, &country::roads());
    let _office =
        village::Office::open(me, neighbours, true, Default::default())?;
    loop {
        std::thread::park();
    }
}

/// Mill has a road to BIRD, and to nobody else.
fn meet_bird() -> Result<()> {
    let neighbours = vec![(&country::BIRD, country::Deal::IPay)];
    let mill = &country::VILLAGES[0];
    let _office =
        village::Office::open(mill, neighbours, true, Default::default())?;
    loop {
        std::thread::park();
    }
}

/// Does the address belong to the block?
fn is_in(address: &str, block: &str) -> Result<()> {
    let address = address.parse().map_err(Error::other)?;
    let not_a_block = || Error::other(format!("{block} is not a block"));
    let block = Block::from_text(block).ok_or_else(not_a_block)?;
    println!("{}", if block.has(address) { "yes" } else { "no" });
    Ok(())
}

/// Read the table of the world, and look for the way to each address.
fn world(addresses: &[&str]) -> Result<()> {
    let mut file = BufReader::with_capacity(1 << 20, std::io::stdin());
    let world = World::read(&mut file)?;
    println!("{} blocks, {} owners", world.blocks(), world.owners());
    println!("{} ways were in the file", world.heard);
    println!("networks on the shortest way:");
    for (length, count) in world.lengths().iter().enumerate().skip(1) {
        println!("{length:4} {count:8}");
    }
    for text in addresses {
        match world.find(text.parse().map_err(Error::other)?) {
            None => println!("{text}: no signpost"),
            Some((block, path)) => {
                println!("{text}: {block}, the way {path:?}")
            }
        }
    }
    Ok(())
}
