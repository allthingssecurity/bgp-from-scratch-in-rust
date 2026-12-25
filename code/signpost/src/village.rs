//! One village at work: it hears, decides, and passes the news on.

use crate::block::Block;
use crate::country::{HERE, Village, name_of};
use crate::message::{Message, Way};
use crate::signposts::Signposts;
use crate::talk;
use std::collections::BTreeMap;
use std::io::{Error, Result};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

/// Things that happen, one after the other.
pub enum Event {
    /// A neighbour is on the line. Letters for it go in here.
    Here(u16, Sender<Message>),
    /// A neighbour has news.
    Heard(u16, Way, Vec<Block>),
    /// The line to a neighbour has ended.
    Gone(u16),
    /// Somebody wants to see all signposts.
    Show(Sender<String>),
    /// A letter is here. Who gets it next?
    Letter(Ipv4Addr, Sender<Option<u16>>),
}

/// What every part of the program needs to know about its village.
#[derive(Clone)]
pub struct Office {
    pub me: &'static Village,
    pub neighbours: Vec<&'static Village>,
    /// Does this village write on the screen what it does?
    pub loud: bool,
    desk: Sender<Event>,
}

impl Office {
    pub fn say(&self, words: &str) {
        if self.loud {
            println!("{:8}{words}", self.me.name);
        }
    }

    pub fn tell(&self, event: Event) {
        let _ = self.desk.send(event);
    }

    /// Open the village. It talks to all its neighbours at the same time.
    pub fn open(
        me: &'static Village,
        neighbours: Vec<&'static Village>,
        loud: bool,
    ) -> Result<Office> {
        let taken = |e| Error::other(format!("door {}: {e}", me.door));
        let door = TcpListener::bind((HERE, me.door)).map_err(taken)?;
        let (desk, events) = channel();
        let office = Office {
            me,
            neighbours,
            loud,
            desk,
        };
        let one = office.clone();
        thread::spawn(move || one.work(events));
        // One line for each road: the smaller number goes to the larger.
        for other in office.neighbours.clone() {
            if me.number < other.number {
                let one = office.clone();
                thread::spawn(move || talk::visit(one, other));
            }
        }
        let one = office.clone();
        thread::spawn(move || talk::wait(one, door));
        Ok(office)
    }

    /// Take one event after the other from the desk.
    fn work(&self, events: Receiver<Event>) {
        let mut signposts = Signposts::new(self.me);
        let mut lines = BTreeMap::new();
        for event in events {
            match event {
                Event::Here(number, line) => {
                    self.say(&format!("talks to {}", name_of(number)));
                    for block in signposts.blocks() {
                        pass_on(&signposts, block, [&line]);
                    }
                    lines.insert(number, line);
                }
                Event::Heard(from, way, blocks) => {
                    for block in blocks {
                        self.hear(&mut signposts, from, &way, block, &lines);
                    }
                }
                Event::Gone(number) => {
                    self.say(&format!("the line to {} ended", name_of(number)));
                    lines.remove(&number);
                }
                Event::Show(answer) => {
                    let _ = answer.send(show(&signposts));
                }
                Event::Letter(address, answer) => {
                    let _ = answer.send(signposts.next_step(address));
                }
            }
        }
    }

    /// Write the news down. If my signpost changes, tell all neighbours.
    fn hear(
        &self,
        signposts: &mut Signposts,
        from: u16,
        way: &Way,
        block: Block,
        lines: &BTreeMap<u16, Sender<Message>>,
    ) {
        let before = signposts.to_tell(block);
        let old = signposts.best(block).map(|(from, _)| from);
        signposts.hear(from, block, way.clone());
        let new = signposts.best(block).map(|(from, _)| from);
        let mut words = format!("hears {block}: {}", names(&way.path));
        if way.path.contains(&self.me.number) {
            words += " (a circle)";
        } else if let Some(new) = new.filter(|_| new != old) {
            words += &format!(" -> signpost to {}", name_of(new));
        }
        self.say(&words);
        if signposts.to_tell(block) != before {
            pass_on(signposts, block, lines.values());
        }
    }
}

fn pass_on<'a>(
    signposts: &Signposts,
    block: Block,
    lines: impl IntoIterator<Item = &'a Sender<Message>>,
) {
    if let Some(way) = signposts.to_tell(block) {
        for line in lines {
            let way = way.clone();
            let _ = line.send(Message::News {
                way,
                blocks: vec![block],
            });
        }
    }
}

fn names(path: &[u16]) -> String {
    let all: Vec<String> = path.iter().map(|one| name_of(*one)).collect();
    all.join(", ")
}

fn show(signposts: &Signposts) -> String {
    let mut text = String::new();
    for block in signposts.blocks() {
        if let Some((from, way)) = signposts.best(block) {
            text += &match way.path[..] {
                [] => format!("  {block}  at home\n"),
                _ => format!(
                    "  {block}  to {:8} the way: {}\n",
                    name_of(from),
                    names(&way.path)
                ),
            };
        }
    }
    text
}
