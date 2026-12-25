//! The whole country in one program. Only we as readers can see it from
//! above. Each village still knows only what its neighbours say.

use crate::country::{Road, VILLAGES, Village, by_name, name_of};
use crate::country::{neighbours, roads};
use crate::village::{Event, Office};
use std::io::{Error, Result};
use std::net::Ipv4Addr;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// What the reader wants: `build Hill Harbour`, `letter Mill 10.5.7.20`.
pub fn run(mut words: &[&str]) -> Result<()> {
    let mut roads = roads();
    let mut letters = Vec::new();
    while !words.is_empty() {
        words = match words {
            ["build", a, b, rest @ ..] => {
                roads.push(road(a, b)?);
                rest
            }
            ["letter", from, to, rest @ ..] => {
                let to: Ipv4Addr = to.parse().map_err(Error::other)?;
                letters.push((find(from)?, to));
                rest
            }
            _ => return Err(Error::other(format!("what is {}?", words[0]))),
        };
    }

    let mut offices = Vec::new();
    for me in &VILLAGES {
        let loud = me.name == "Mill" && letters.is_empty();
        offices.push(Office::open(me, neighbours(me, &roads), loud)?);
    }
    thread::sleep(Duration::from_millis(1500));
    if letters.is_empty() {
        show(&offices)?;
    }
    letters
        .iter()
        .try_for_each(|(from, to)| walk(&offices, from, *to))
}

fn find(name: &str) -> Result<&'static Village> {
    let nobody = || Error::other(format!("there is no village called {name}"));
    by_name(name).ok_or_else(nobody)
}

fn road(a: &str, b: &str) -> Result<Road> {
    Ok((find(a)?, find(b)?))
}

fn show(offices: &[Office]) -> Result<()> {
    for office in offices {
        let (answer, text) = channel();
        office.tell(Event::Show(answer));
        let text = text.recv().map_err(Error::other)?;
        print!("\nThe signposts in {}\n{text}", office.me.name);
    }
    Ok(())
}

/// A letter goes from village to village. Each one is asked only for the
/// next step.
fn walk(offices: &[Office], from: &Village, to: Ipv4Addr) -> Result<()> {
    println!("A letter to {to}");
    let mut here = from.number;
    for _ in 0..20 {
        let office = offices.iter().find(|one| one.me.number == here);
        let office = office.ok_or(Error::other("no such village"))?;
        let (answer, next) = channel();
        office.tell(Event::Letter(to, answer));
        let name = office.me.name;
        match next.recv().map_err(Error::other)? {
            None => {
                println!("  {name}: no signpost. The letter is lost");
                return Ok(());
            }
            Some(next) if next == here => {
                println!("  {name}: it is here");
                return Ok(());
            }
            Some(next) => {
                println!("  {name}: to {}", name_of(next));
                here = next;
            }
        }
    }
    println!("  The letter goes round and round");
    Ok(())
}
