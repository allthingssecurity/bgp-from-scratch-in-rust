//! The whole country in one program. Only we as readers can see it from
//! above. Each village still knows only what its neighbours say.

use crate::country::{Road, VILLAGES, Village, by_name, name_of};
use crate::country::{neighbours, roads};
use crate::village::{Event, Office};
use std::io::{Error, Result};
use std::net::Ipv4Addr;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// Something that happens after all signposts are up.
enum Later {
    Close(Vec<Road>),
    Letter(&'static Village, Ipv4Addr),
}

/// What the reader wants, for example `close Bridge Harbour`, and then
/// `letter Mill 10.5.7.20`.
pub fn run(mut words: &[&str]) -> Result<()> {
    let mut roads = roads();
    let mut later = Vec::new();
    while !words.is_empty() {
        words = match words {
            ["build", "all", rest @ ..] => {
                roads = all_roads()?;
                rest
            }
            ["build", a, b, rest @ ..] => {
                roads.push(road(a, b)?);
                rest
            }
            ["close", a, b, rest @ ..] => {
                later.push(Later::Close(vec![road(a, b)?]));
                rest
            }
            ["leave", name, rest @ ..] => {
                let me = find(name)?;
                let mine =
                    roads.iter().filter(|one| one.a == me || one.b == me);
                later.push(Later::Close(mine.copied().collect()));
                rest
            }
            ["letter", from, to, rest @ ..] => {
                let to = to.parse().map_err(Error::other)?;
                later.push(Later::Letter(find(from)?, to));
                rest
            }
            _ => return Err(Error::other(format!("what is {}?", words[0]))),
        };
    }

    let letters = later.iter().any(|one| matches!(one, Later::Letter(..)));
    let mut offices = Vec::new();
    for me in &VILLAGES {
        let loud = me.name == "Mill" && !letters;
        offices.push(Office::open(me, neighbours(me, &roads), loud)?);
    }
    let mut messages = quiet(&offices);
    for one in later {
        match one {
            Later::Letter(from, to) => walk(&offices, from, to)?,
            Later::Close(roads) => {
                println!();
                for Road { a, b, .. } in roads {
                    println!("The road {} - {} is closed.", a.name, b.name);
                    for (me, other) in [(a, b), (b, a)] {
                        let office = offices.iter().find(|one| one.me == me);
                        office.expect("all are open").close(other.number);
                    }
                }
                let now = quiet(&offices);
                println!("After {} messages it is quiet.", now - messages);
                messages = now;
            }
        }
    }
    if !letters {
        show(&offices)?;
    }
    Ok(())
}

/// Wait until nobody has anything new to say. How many messages were sent?
fn quiet(offices: &[Office]) -> usize {
    let count = || offices.iter().map(|one| one.sent.load(Relaxed)).sum();
    loop {
        let before: usize = count();
        thread::sleep(Duration::from_millis(800));
        if count() == before && before > 0 {
            return before;
        }
    }
}

/// Every village has a road to every other one, and nobody pays.
fn all_roads() -> Result<Vec<Road>> {
    let mut roads = Vec::new();
    for a in &VILLAGES {
        for b in VILLAGES.iter().filter(|b| a.number < b.number) {
            roads.push(road(a.name, b.name)?);
        }
    }
    Ok(roads)
}

fn find(name: &str) -> Result<&'static Village> {
    let nobody = || Error::other(format!("there is no village called {name}"));
    by_name(name).ok_or_else(nobody)
}

/// A new road between equals.
fn road(a: &str, b: &str) -> Result<Road> {
    Ok(Road {
        a: find(a)?,
        b: find(b)?,
        a_pays: false,
    })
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
