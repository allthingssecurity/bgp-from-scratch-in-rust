//! The talk between two neighbours, over one line.

use crate::country::{HERE, Village, by_number};
use crate::message::Message::{self, *};
use crate::message::Way;
use std::io::{Error, ErrorKind, Result, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

/// After so many seconds of silence, the neighbour counts as gone.
const SILENCE: u16 = 9;

/// Wait at my door, and talk to everybody who comes.
pub fn wait(me: &'static Village) -> Result<()> {
    let door = TcpListener::bind((HERE, me.door))?;
    println!("{:7} waits at door {}", me.name, me.door);
    for line in door.incoming() {
        let line = line?;
        thread::spawn(move || {
            if let Err(problem) = talk(me, line) {
                println!("{:7} {problem}", me.name);
            }
        });
    }
    Ok(())
}

/// Go to the door of a neighbour, and talk.
pub fn visit(me: &'static Village, other: &Village) -> Result<()> {
    talk(me, TcpStream::connect((HERE, other.door))?)
}

fn talk(me: &Village, mut line: TcpStream) -> Result<()> {
    let hello = Open {
        number: me.number,
        silence: SILENCE,
        id: me.address().octets(),
    };
    line.write_all(&hello.to_bytes())?;
    println!("{:7} says OPEN: I am {}", me.name, me.number);
    let Open {
        number, silence, ..
    } = Message::read(&mut line)?
    else {
        return Err(Error::other("the first message was not OPEN"));
    };
    let Some(other) = by_number(number) else {
        return Err(Error::other(format!("nobody has the number {number}")));
    };
    println!(
        "{:7} hears OPEN: I am {number}, so it is {}",
        me.name, other.name
    );

    // Both sides keep to the shorter time.
    let silence = Duration::from_secs(silence.min(SILENCE).into());
    let letters = letter_box(line.try_clone()?, silence / 3);
    letters.send(StillHere).map_err(Error::other)?;
    let mine = News {
        way: Way {
            path: vec![me.number],
            next: me.address(),
        },
        blocks: vec![me.block()],
    };
    println!("{:7} says UPDATE: {} through me", me.name, me.block());
    letters.send(mine).map_err(Error::other)?;
    let result = listen(me, other, &mut line, silence);
    if result.is_err() {
        let _ = letters.send(Goodbye {
            reason: 4,
            detail: 0,
        });
        thread::sleep(Duration::from_millis(100));
    }
    let _ = line.shutdown(Shutdown::Both);
    result
}

/// Read what the neighbour says, until it says goodbye or nothing at all.
fn listen(
    me: &Village,
    other: &Village,
    line: &mut TcpStream,
    silence: Duration,
) -> Result<()> {
    line.set_read_timeout(Some(silence))?;
    loop {
        match Message::read(line) {
            Ok(Goodbye { .. }) => {
                println!("{:7} hears NOTIFICATION: goodbye", me.name);
                return Ok(());
            }
            Ok(News { way, blocks }) => {
                for block in blocks {
                    println!(
                        "{:7} hears UPDATE: {block}, the way is {:?}, send to {}",
                        me.name, way.path, way.next
                    );
                }
            }
            Ok(message) => {
                println!(
                    "{:7} hears {} from {}",
                    me.name,
                    message.name(),
                    other.name
                );
            }
            Err(e) if is_silence(&e) => {
                let seconds = silence.as_secs();
                let why = format!(
                    "{seconds} seconds of silence. {} is gone",
                    other.name
                );
                return Err(Error::other(why));
            }
            Err(_) => {
                println!("{:7} the line to {} is closed", me.name, other.name);
                return Ok(());
            }
        }
    }
}

fn is_silence(error: &Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

/// Put a message in, and it goes out on the line. If nobody puts one in for
/// a while, "I am still here" goes out.
fn letter_box(mut line: TcpStream, pause: Duration) -> Sender<Message> {
    let (sender, letters) = channel::<Message>();
    thread::spawn(move || {
        loop {
            let message = match letters.recv_timeout(pause) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => StillHere,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            if line.write_all(&message.to_bytes()).is_err() {
                break;
            }
        }
    });
    sender
}
