//! The talk between two neighbours, over one line.

use crate::country::{HERE, Village, name_of};
use crate::message::Message::{self, *};
use crate::village::{Event, Office};
use std::io::{Error, ErrorKind, Result, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

/// After so many seconds of silence, the neighbour counts as gone.
const SILENCE: u16 = 9;

/// Wait at my door, and talk to everybody who comes.
pub fn wait(office: Office, door: TcpListener) {
    for line in door.incoming().flatten() {
        let office = office.clone();
        thread::spawn(move || {
            if let Err(problem) = talk(&office, line) {
                office.say(&problem.to_string());
            }
        });
    }
}

/// Go to the door of a neighbour, and talk. If nobody is there, or the talk
/// is over, try again a little later.
pub fn visit(office: Office, other: &Village) {
    loop {
        let line = TcpStream::connect((HERE, other.door));
        if let Ok(line) = line
            && let Err(problem) = talk(&office, line)
        {
            office.say(&problem.to_string());
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn talk(office: &Office, mut line: TcpStream) -> Result<()> {
    let hello = Open {
        number: office.me.number,
        silence: SILENCE,
        id: office.me.address().octets(),
    };
    line.write_all(&hello.to_bytes())?;
    line.set_read_timeout(Some(Duration::from_secs(SILENCE.into())))?;
    let Open {
        number, silence, ..
    } = Message::read(&mut line)?
    else {
        return Err(Error::other("the first message was not OPEN"));
    };
    if !office
        .neighbours
        .iter()
        .any(|(who, _)| who.number == number)
    {
        return Err(Error::other(format!("{number} is not a neighbour")));
    }

    if !office.may_talk_to(number) {
        return Ok(()); // the road is closed, or we talk already
    }

    // Both sides keep to the shorter time.
    let silence = Duration::from_secs(silence.min(SILENCE).into());
    let letters = letter_box(line.try_clone()?, silence / 3);
    letters.send(StillHere).map_err(Error::other)?;
    office.tell(Event::Here(number, letters.clone()));
    let result = listen(office, number, &mut line, silence);
    office.tell(Event::Gone(number));
    office.talk_is_over(number);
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
    office: &Office,
    from: u16,
    line: &mut TcpStream,
    silence: Duration,
) -> Result<()> {
    line.set_read_timeout(Some(silence))?;
    loop {
        match Message::read(line) {
            Ok(News(news)) => office.tell(Event::Heard(from, news)),
            Ok(StillHere) => {}
            Ok(Goodbye { .. } | Open { .. }) => return Ok(()),
            Err(e) if is_silence(&e) => {
                let (seconds, name) = (silence.as_secs(), name_of(from));
                let why = format!("{seconds} seconds of silence from {name}");
                return Err(Error::other(why));
            }
            Err(_) => return Ok(()),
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
