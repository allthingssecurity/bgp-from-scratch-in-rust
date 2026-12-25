//! signpost: a small program that tells other networks the way. For learning
//! only.

mod block;
mod country;
mod map;
mod message;
mod signposts;
mod talk;
mod village;

use block::Block;
use std::io::{Error, Result};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let result = match words[..] {
        [] => {
            println!("signpost {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["country", ref rest @ ..] => map::run(rest),
        [name] => village(name),
        ["is", address, "in", block] => is_in(address, block),
        _ => {
            println!("signpost knows: country, Mill, is ADDRESS in BLOCK");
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
    let _office = village::Office::open(me, neighbours, true)?;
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
