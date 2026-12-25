//! signpost: a small program that tells other networks the way. For learning
//! only.

mod country;
mod message;
mod talk;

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
        _ => {
            println!("signpost knows: Bridge, Mill");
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
