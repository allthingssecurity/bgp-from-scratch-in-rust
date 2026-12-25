//! signpost: a small program that tells other networks the way. For learning
//! only.

mod block;
mod country;
mod message;
mod talk;

use block::Block;
use country::by_name;
use std::io::{Error, Result};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let result = match words[..] {
        [] => {
            println!("signpost {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [name] => village(name),
        ["is", address, "in", block] => is_in(address, block),
        _ => {
            println!("signpost knows: Bridge, Mill, is ADDRESS in BLOCK");
            Ok(())
        }
    };
    if let Err(problem) = result {
        println!("it did not work: {problem}");
    }
}

/// Bridge waits at its door. Mill goes there.
fn village(name: &str) -> Result<()> {
    let nobody = || Error::other(format!("there is no village called {name}"));
    let me = by_name(name).ok_or_else(nobody)?;
    match by_name("Bridge") {
        Some(bridge) if bridge != me => talk::visit(me, bridge),
        _ => talk::wait(me),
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
