//! The private line to Mikuda's Chrome add-on, for Background. See
//! `docs/describe/background.md` and `docs/describe/safety.md`, 12e.
//!
//! Chrome starts this program as the add-on's helper, and lets only our
//! add-on do so. The helper finds the open Mikuda through the door, with a
//! secret of its own. What goes over the line is a short list of actions:
//! never scripts, never commands for Chrome.

pub mod line;
pub mod setup;

#[cfg(test)]
pub mod pretend;
#[cfg(test)]
mod tests;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use serde_json::{Value, json};

use crate::guard::{Browser, Guard, Ticket, Trouble};

/// The longest one action may take, loading a page included.
const ACTION: Duration = Duration::from_secs(30);
/// The longest wait for the add-on to come in. It looks for Mikuda twice a
/// minute.
const REACH: Duration = Duration::from_secs(40);
const NOT_REACHED: &str = "My Chrome add-on does not answer. Open Chrome, and check in Settings, \
                           Background, that the add-on is there.";
const YOURS: &str = "My Chrome window is in front, so it is yours now. Click another window, then \
                     ask again.";

/// Said when nothing is open in the window yet.
pub const NO_PAGE: &str =
    "No page is open in Mikuda's own Chrome window yet. Open one with website.";

type Put = Arc<dyn Fn(Value) + Send + Sync>;

#[derive(Default)]
struct Inner {
    /// The add-on's line and its number.
    line: Option<(u64, Put)>,
    lines: u64,
    number: u64,
    /// The answer that is waited for, and the answer once it came.
    waiting: Option<u64>,
    answer: Option<Value>,
    /// The work the add-on does something for now.
    work: Option<Ticket>,
    /// It was told once that its files are newer now.
    renewed: bool,
}

/// What an action came to, when the work goes on.
pub enum Reply {
    Ok(Value),
    /// Not done, and surely so.
    No(String),
    /// It may have been done. It must never be done again.
    Unknown,
}

pub struct Web {
    guard: Arc<Guard>,
    inner: Mutex<Inner>,
}

impl Web {
    pub fn new(guard: Arc<Guard>) -> Arc<Self> {
        Arc::new(Self {
            guard,
            inner: Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The add-on came in. `send` must not wait. None when one is in
    /// already, such as from another Chrome profile.
    pub fn join(&self, send: impl Fn(Value) + Send + Sync + 'static) -> Option<u64> {
        let mut inner = self.lock();
        if inner.line.is_some() {
            return None;
        }
        inner.lines += 1;
        let number = inner.lines;
        inner.line = Some((number, Arc::new(send)));
        Some(number)
    }

    /// The add-on is gone.
    pub fn leave(&self, line: u64) {
        let work = {
            let mut inner = self.lock();
            if inner
                .line
                .as_ref()
                .is_none_or(|(number, _)| *number != line)
            {
                return;
            }
            inner.line = None;
            inner.work.take()
        };
        if let Some(work) = work {
            self.guard.browser(work, Browser::Lost);
        }
    }

    /// The add-on said something. Never waits.
    pub fn heard(&self, said: Value) {
        if let Some(version) = said["hello"].as_str() {
            // Its files were renewed at the start: let Chrome read them again.
            if version != setup::version() && !std::mem::replace(&mut self.lock().renewed, true) {
                self.put(json!({"do": "renew"}));
            }
            return;
        }
        if let Some(news) = said["news"].as_str() {
            let what = match news {
                "front" => Browser::Front,
                "closed" => Browser::Closed,
                "cancelled" => Browser::Cancelled,
                _ => return,
            };
            // Only for the work it was said about.
            let work = self.lock().work;
            if let Some(work) = work.filter(|work| said["work"].as_u64() == Some(*work)) {
                self.guard.browser(work, what);
            }
            return;
        }
        let mut inner = self.lock();
        if inner.waiting.is_some() && said["number"].as_u64() == inner.waiting {
            inner.waiting = None;
            inner.answer = Some(said);
        }
    }

    pub fn ready(&self) -> bool {
        self.lock().line.is_some()
    }

    fn put(&self, message: Value) {
        let line = self.lock().line.clone();
        if let Some((_, send)) = line {
            send(message);
        }
    }

    /// Wait for the add-on, starting Chrome if it does not run, and begin
    /// this work in its window. True if a page is open there already.
    pub fn begin(&self, ticket: Ticket) -> Result<bool, Trouble> {
        let system = self.guard.system();
        if !self.ready() {
            let _ = system.start_browser();
            let until = system.now() + REACH;
            while !self.ready() {
                if system.now() >= until {
                    self.guard.give_up(ticket, NOT_REACHED);
                    return Err(Trouble::Ended);
                }
                self.guard.wait(ticket, Duration::from_millis(100))?;
            }
        }
        self.lock().work = Some(ticket);
        let why = match self.ask(ticket, "begin", json!({}))? {
            Reply::Ok(now) if now["front"] != true => return Ok(now["open"] == true),
            Reply::Ok(_) => YOURS,
            _ => NOT_REACHED,
        };
        self.end();
        self.guard.give_up(ticket, why);
        Err(Trouble::Ended)
    }

    /// The work is over: the add-on lets go of the page. The window stays.
    pub fn end(&self) {
        let work = self.lock().work.take();
        if let Some(work) = work {
            self.put(json!({"do": "end", "work": work}));
        }
    }

    /// Ask for one action and wait for its answer. Nothing is sent once the
    /// work is over, and the waiting ends with the work.
    pub fn ask(&self, ticket: Ticket, what: &str, mut parts: Value) -> Result<Reply, Trouble> {
        let number = {
            let mut inner = self.lock();
            inner.number += 1;
            inner.waiting = Some(inner.number);
            inner.answer = None;
            inner.number
        };
        parts["do"] = what.into();
        parts["number"] = number.into();
        parts["work"] = ticket.into();
        let done = self.ask_now(ticket, parts);
        self.lock().waiting = None;
        if matches!(done, Err(Trouble::Ended)) {
            self.end();
        }
        done
    }

    fn ask_now(&self, ticket: Ticket, message: Value) -> Result<Reply, Trouble> {
        let system = self.guard.system();
        self.guard.send_behind(ticket, || self.put(message))?;
        let until = system.now() + ACTION;
        loop {
            self.guard.check(ticket)?;
            let answer = self.lock().answer.take();
            if let Some(mut answer) = answer {
                return Ok(match answer["no"].as_str() {
                    None => Reply::Ok(answer["ok"].take()),
                    Some(why) => refusal(why).map_or(Reply::Unknown, Reply::No),
                });
            }
            if system.now() >= until {
                return Ok(Reply::Unknown);
            }
            system.sleep(Duration::from_millis(5));
        }
    }
}

/// Why the add-on did not do something, in words for a brain. None when it
/// cannot tell whether it was done.
fn refusal(why: &str) -> Option<String> {
    let words = match why {
        "none" => NO_PAGE,
        "other tab" => "The person opened another tab in Mikuda's window, so it is theirs now.",
        "not web" => "Only http and https pages can be used.",
        "changed" => "The page changed just before, so it was not done. Look again.",
        "unknown" => "The add-on does not know that action.",
        "no page" => "There is no page to go to in that direction.",
        "unreadable" => "The page could not be read. Look again.",
        other => {
            let why: String = other
                .strip_prefix("not opened: ")?
                .chars()
                .filter(|c| c.is_ascii_graphic())
                .take(60)
                .collect();
            return Some(format!("The page did not open: {why}."));
        }
    };
    Some(words.into())
}
