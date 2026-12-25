//! One village at work: it hears, decides, and passes the news on.

use crate::block::Block;
use crate::country::{HERE, Neighbours, Village, name_of};
use crate::message::{Message, News, Way};
use crate::signposts::{Checks, Signposts};
use crate::talk;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, Result};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

/// Things that happen, one after the other.
pub enum Event {
    /// A neighbour is on the line. Letters for it go in here.
    Here(u16, Sender<Message>),
    /// A neighbour has news.
    Heard(u16, News),
    /// The line to a neighbour has ended.
    Gone(u16),
    /// The road to a neighbour is closed.
    Close(u16),
    /// Somebody has typed in that this block is ours.
    Claim(Block),
    /// Somebody has invented a way: this block, with these villages.
    Pretend(Block, Vec<u16>),
    /// Somebody has made a mistake in the settings.
    Careless,
    /// Somebody wants to see all signposts.
    Show(Sender<String>),
    /// A letter is here. Who gets it next?
    Letter(Ipv4Addr, Sender<Option<u16>>),
}

/// What every part of the program needs to know about its village.
#[derive(Clone)]
pub struct Office {
    pub me: &'static Village,
    pub neighbours: Neighbours,
    /// Does this village write on the screen what it does?
    pub loud: bool,
    desk: Sender<Event>,
    /// The neighbours to whom we talk now, and those whose road is closed.
    taken: Arc<Mutex<BTreeSet<u16>>>,
    closed: Arc<Mutex<BTreeSet<u16>>>,
    /// How many messages with news have we sent?
    pub sent: Arc<AtomicUsize>,
}

type Lines = BTreeMap<u16, Sender<Message>>;

impl Office {
    pub fn say(&self, words: &str) {
        if self.loud {
            println!("{:8}{words}", self.me.name);
        }
    }

    pub fn tell(&self, event: Event) {
        let _ = self.desk.send(event);
    }

    /// There is only one line for each road, and none for a closed one.
    pub fn may_talk_to(&self, number: u16) -> bool {
        !self.closed.lock().unwrap().contains(&number)
            && self.taken.lock().unwrap().insert(number)
    }

    pub fn talk_is_over(&self, number: u16) {
        self.taken.lock().unwrap().remove(&number);
    }

    pub fn close(&self, number: u16) {
        self.closed.lock().unwrap().insert(number);
        self.tell(Event::Close(number));
    }

    /// Open the village. It talks to all its neighbours at the same time.
    pub fn open(
        me: &'static Village,
        neighbours: Neighbours,
        loud: bool,
        checks: Checks,
    ) -> Result<Office> {
        let taken = |e| Error::other(format!("door {}: {e}", me.door));
        let door = TcpListener::bind((HERE, me.door)).map_err(taken)?;
        let (desk, events) = channel();
        let office = Office {
            me,
            neighbours,
            loud,
            desk,
            taken: Arc::default(),
            closed: Arc::default(),
            sent: Arc::default(),
        };
        let one = office.clone();
        thread::spawn(move || one.work(events, checks));
        // One line for each road: the smaller number goes to the larger.
        for (other, _) in office.neighbours.clone() {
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
    fn work(&self, events: Receiver<Event>, checks: Checks) {
        let mut signposts = Signposts::new(self.me, &self.neighbours);
        signposts.checks = checks;
        let mut lines = Lines::new();
        for event in events {
            match event {
                Event::Here(number, line) => {
                    self.say(&format!("talks to {}", name_of(number)));
                    for block in signposts.blocks() {
                        let way = signposts.to_tell(number, block);
                        self.pass_on(&line, block, None, way);
                    }
                    lines.insert(number, line);
                }
                Event::Heard(from, news) => {
                    for block in news.taken_back {
                        self.lose(&mut signposts, from, block, &lines);
                    }
                    for block in news.blocks {
                        let way = news.way.clone().expect("checked before");
                        let mut words =
                            format!("{block}: {}", names(&way.path));
                        if let Some(why) = signposts.why_not(from, block, &way)
                        {
                            words += &format!(" ({why})");
                        }
                        let hear = |s: &mut Signposts| s.hear(from, block, way);
                        self.change(
                            &mut signposts,
                            block,
                            &lines,
                            &words,
                            hear,
                        );
                    }
                }
                Event::Gone(number) => {
                    self.say(&format!("the line to {} ended", name_of(number)));
                    lines.remove(&number);
                    for block in signposts.blocks() {
                        self.lose(&mut signposts, number, block, &lines);
                    }
                }
                Event::Close(number) => {
                    if let Some(line) = lines.get(&number) {
                        // 6, 2: the people here have closed it.
                        let (reason, detail) = (6, 2);
                        let _ = line.send(Message::Goodbye { reason, detail });
                    }
                }
                Event::Claim(block) => {
                    let words = format!("{block}: it is mine");
                    let claim = |s: &mut Signposts| s.claim(block);
                    self.change(&mut signposts, block, &lines, &words, claim);
                }
                Event::Pretend(block, path) => {
                    let words = format!("{block}: I know a way");
                    let pretend = |s: &mut Signposts| s.pretend(block, path);
                    self.change(&mut signposts, block, &lines, &words, pretend);
                }
                Event::Careless => {
                    for (to, line) in &lines {
                        for block in signposts.blocks() {
                            let before = signposts.to_tell(*to, block);
                            signposts.careless = true;
                            let after = signposts.to_tell(*to, block);
                            signposts.careless = false;
                            self.pass_on(line, block, before, after);
                        }
                    }
                    signposts.careless = true;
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

    /// What this neighbour has said about the block no longer counts.
    fn lose(
        &self,
        signposts: &mut Signposts,
        from: u16,
        block: Block,
        lines: &Lines,
    ) {
        let words = format!("{block}: not through {}", name_of(from));
        let take_back = |s: &mut Signposts| s.take_back(from, block);
        self.change(signposts, block, lines, &words, take_back);
    }

    /// Change the book. Then tell each neighbour what is different for it.
    fn change(
        &self,
        signposts: &mut Signposts,
        block: Block,
        lines: &Lines,
        words: &str,
        change: impl FnOnce(&mut Signposts),
    ) {
        let to_tell = |signposts: &Signposts| -> Vec<Option<Way>> {
            lines
                .keys()
                .map(|to| signposts.to_tell(*to, block))
                .collect()
        };
        let before = to_tell(signposts);
        let old = signposts.best(block).map(|(from, _)| from);
        change(signposts);
        let after = to_tell(signposts);
        let new = signposts.best(block).map(|(from, _)| from);
        let sign = match new {
            _ if new == old => String::new(),
            Some(new) => format!(" -> signpost to {}", name_of(new)),
            None => " -> no signpost".to_string(),
        };
        self.say(&format!("hears {words}{sign}"));
        for (line, (before, after)) in
            lines.values().zip(before.into_iter().zip(after))
        {
            self.pass_on(line, block, before, after);
        }
    }

    /// Tell one neighbour the new way, or that there is none any more. If
    /// nothing is different, say nothing.
    fn pass_on(
        &self,
        line: &Sender<Message>,
        block: Block,
        before: Option<Way>,
        after: Option<Way>,
    ) {
        if before == after {
            return;
        }
        let (taken_back, blocks) = match after {
            Some(_) => (vec![], vec![block]),
            None => (vec![block], vec![]),
        };
        self.sent.fetch_add(1, Relaxed);
        let _ = line.send(Message::News(News {
            taken_back,
            way: after,
            blocks,
        }));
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
