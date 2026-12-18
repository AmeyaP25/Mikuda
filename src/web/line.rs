//! The line itself: from Chrome to this program as its helper, and from
//! there to the open Mikuda. Messages are only passed on.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Shutdown, TcpStream},
    sync::{Arc, mpsc::channel},
    thread,
};

use serde_json::Value;

use super::{Web, setup};
use crate::{door, system::System};

/// The longest message from the add-on: a picture of a page.
const FROM_CHROME: u64 = 48 * 1024 * 1024;
/// The longest message Chrome takes.
const TO_CHROME: usize = 1024 * 1024;

/// Talk with the add-on until it goes away. Nothing here may act.
pub fn serve(web: &Arc<Web>, mut input: impl BufRead, mut output: TcpStream) {
    let (send, messages) = channel::<Value>();
    let Some(line) = web.join(move |message| {
        let _ = send.send(message);
    }) else {
        return;
    };
    let writer = thread::spawn(move || {
        for message in messages {
            if output.write_all(format!("{message}\n").as_bytes()).is_err() {
                break;
            }
        }
    });
    let mut said = Vec::new();
    loop {
        said.clear();
        let count = (&mut input)
            .take(FROM_CHROME)
            .read_until(b'\n', &mut said)
            .unwrap_or(0);
        if count == 0 || said.last() != Some(&b'\n') {
            break;
        }
        if let Ok(said) = serde_json::from_slice(&said) {
            web.heard(said);
        }
    }
    // Also drops the sender, which ends the writer.
    web.leave(line);
    let _ = writer.join();
}

/// Be the helper Chrome starts for the add-on. Ends when Chrome or Mikuda
/// does. With no Mikuda open it ends at once, and the add-on tries later.
pub fn help(system: &dyn System, asker: &str) -> Result<(), String> {
    if asker != setup::ORIGIN {
        return Err("Only Mikuda's own add-on may use this.".into());
    }
    let Some(stream) = door::add_on_line(system) else {
        return Ok(());
    };
    let mut to = stream.try_clone().map_err(|e| e.kind().to_string())?;
    thread::spawn(move || {
        let _ = from_chrome(&mut io::stdin().lock(), &mut to);
        // Chrome is done: Mikuda must hear it.
        let _ = to.shutdown(Shutdown::Both);
    });
    let _ = to_chrome(&mut BufReader::new(stream), &mut io::stdout().lock());
    Ok(())
}

/// Chrome puts the length before each message. Mikuda uses lines.
fn from_chrome(input: &mut impl Read, output: &mut impl Write) -> io::Result<()> {
    loop {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let size = u64::from(u32::from_ne_bytes(size));
        if size >= FROM_CHROME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut message = Vec::new();
        input.take(size).read_to_end(&mut message)?;
        if message.len() as u64 != size {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        // Written JSON has no line breaks of its own.
        message.retain(|byte| !matches!(byte, b'\n' | b'\r'));
        message.push(b'\n');
        output.write_all(&message)?;
        output.flush()?;
    }
}

fn to_chrome(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let message = line.trim_ascii();
        if message.len() >= TO_CHROME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        output.write_all(&(message.len() as u32).to_ne_bytes())?;
        output.write_all(message)?;
        output.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_pass_whole_in_both_directions() {
        let mut chrome = Vec::new();
        for text in ["{\"a\":1}", "{\"b\":\"বাংলা\"}"] {
            chrome.extend((text.len() as u32).to_ne_bytes());
            chrome.extend(text.as_bytes());
        }
        let mut lines = Vec::new();
        assert!(from_chrome(&mut &chrome[..], &mut lines).is_err(), "ends");
        assert_eq!(
            String::from_utf8(lines.clone()).unwrap(),
            "{\"a\":1}\n{\"b\":\"বাংলা\"}\n"
        );
        let mut back = Vec::new();
        to_chrome(&mut &lines[..], &mut back).unwrap();
        assert_eq!(back, chrome);
    }

    #[test]
    fn a_length_that_lies_ends_the_line() {
        let mut out = Vec::new();
        for bad in [
            [&u32::MAX.to_ne_bytes()[..], b"{}"].concat(),
            [&9_u32.to_ne_bytes()[..], b"{}"].concat(),
        ] {
            assert!(from_chrome(&mut &bad[..], &mut out).is_err());
            assert!(out.is_empty());
        }
    }

    #[test]
    fn only_our_add_on_is_helped() {
        let desk = crate::pretend::Pretend::new();
        let other = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/";
        assert!(help(&desk, other).is_err());
        assert!(help(&desk, setup::ORIGIN).is_ok(), "no Mikuda is open");
    }
}
