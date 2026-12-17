//! Timers and reminders. They are saved, so closing Mikuda does not lose them:
//! one that came due while it was closed is told at the next start.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::{task::JoinHandle, time::Instant};

/// A time on the clock, as said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    hour: u32,
    minute: u32,
    /// `Some(true)` after noon. Not said, it is whichever comes first.
    pm: Option<bool>,
    tomorrow: bool,
}

#[derive(Debug, PartialEq)]
pub enum Ask {
    Set { after: Duration, about: String },
    At { clock: Clock, about: String },
    Cancel,
    Left,
}

fn number(word: &str) -> Option<u64> {
    const WORDS: [&str; 20] = [
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    const TENS: [(&str, u64); 5] = [
        ("twenty", 20),
        ("thirty", 30),
        ("forty", 40),
        ("fifty", 50),
        ("sixty", 60),
    ];
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    if word == "a" || word == "an" {
        return Some(1);
    }
    let small = |w: &str| WORDS.iter().position(|x| *x == w).map(|i| i as u64 + 1);
    let (first, then) = word.split_once(['-', ' ']).unwrap_or((word, ""));
    if let Some((_, tens)) = TENS.iter().find(|(name, _)| *name == first) {
        return if then.is_empty() {
            Some(*tens)
        } else {
            small(then).filter(|n| *n < 10).map(|n| tens + n)
        };
    }
    small(word)
}

fn unit(word: &str) -> Option<u64> {
    match word.trim_end_matches('s') {
        "second" | "sec" => Some(1),
        "minute" | "min" => Some(60),
        "hour" => Some(3600),
        _ => None,
    }
}

/// "ten minutes", "half an hour", "1 hour and 30 minutes", "5 minute".
fn length(text: &str) -> Option<Duration> {
    let text = text.replace("half an hour", "30 minutes").replace('-', " ");
    let words: Vec<&str> = text.split(' ').filter(|w| *w != "and").collect();
    let mut total = 0_u64;
    let mut at = 0;
    while at < words.len() {
        // "twenty five minutes" is one number.
        let (count, used) = match words.get(at + 1) {
            Some(next) if unit(next).is_none() => (number(&format!("{} {next}", words[at]))?, 2),
            _ => (number(words[at])?, 1),
        };
        let size = unit(words.get(at + used)?)?;
        total = total.checked_add(count.checked_mul(size)?)?;
        at += used + 1;
    }
    (1..=86_400)
        .contains(&total)
        .then(|| Duration::from_secs(total))
}

/// "5 pm", "17:30", "five thirty p.m.", "noon", "9 tomorrow".
fn clock(text: &str) -> Option<Clock> {
    let text = text
        .replace("a.m", "am")
        .replace("p.m", "pm")
        .replace("o'clock", "")
        .replace('.', ":")
        .replace('-', " ");
    let mut words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let mut tomorrow = false;
    if words.first() == Some(&"tomorrow") {
        words.remove(0);
        tomorrow = true;
    } else if words.last() == Some(&"tomorrow") {
        words.pop();
        tomorrow = true;
    }
    if words.first() == Some(&"at") {
        words.remove(0);
    }
    let mut pm = None;
    if let Some(last) = words.last_mut() {
        for (ending, after_noon) in [("am", false), ("pm", true)] {
            if let Some(rest) = last.strip_suffix(ending)
                && (rest.is_empty() || rest.ends_with(|c: char| c.is_ascii_digit()))
            {
                pm = Some(after_noon);
                *last = rest;
                break;
            }
        }
    }
    words.retain(|w| !w.is_empty());
    let (hour, minute) = match words.as_slice() {
        ["noon"] if pm.is_none() => (12, 0),
        ["midnight"] if pm.is_none() => (0, 0),
        [one] => match one.split_once(':') {
            Some((hour, minute)) if minute.len() == 2 => (hour.parse().ok()?, minute.parse().ok()?),
            Some(_) => return None,
            None => (u32::try_from(number(one)?).ok()?, 0),
        },
        [hour, minutes @ ..] if minutes.len() <= 2 => (
            u32::try_from(number(hour)?).ok()?,
            u32::try_from(number(&minutes.join(" "))?).ok()?,
        ),
        _ => return None,
    };
    let named = matches!(words.as_slice(), ["noon" | "midnight"]);
    if named {
        pm = Some(hour == 12);
    }
    let fits = match pm {
        Some(_) if !named => (1..=12).contains(&hour),
        _ => hour < 24,
    };
    (fits && minute < 60).then_some(Clock {
        hour,
        minute,
        pm,
        tomorrow,
    })
}

/// How long from `now`, in seconds since midnight, and the time it will be.
fn until(clock: Clock, now: u32) -> (Duration, String) {
    const DAY: u32 = 86_400;
    let at = |hour: u32| hour * 3600 + clock.minute * 60;
    let hours = match clock.pm {
        Some(pm) => vec![clock.hour % 12 + if pm { 12 } else { 0 }],
        // Tomorrow at 9 is in the morning.
        None if clock.tomorrow || clock.hour == 0 || clock.hour > 12 => vec![clock.hour],
        None => vec![clock.hour % 12, clock.hour % 12 + 12],
    };
    let (wait, second) = hours
        .into_iter()
        .map(|hour| {
            let wait = if clock.tomorrow {
                DAY + at(hour) - now
            } else {
                (at(hour) + DAY - now - 1) % DAY + 1
            };
            (wait, at(hour))
        })
        .min()
        .unwrap_or((DAY, now));
    let hour = second / 3600;
    let said = format!(
        "{}:{:02} {}{}",
        (hour + 11) % 12 + 1,
        clock.minute,
        if hour < 12 { "AM" } else { "PM" },
        if now + wait >= DAY { " tomorrow" } else { "" }
    );
    (Duration::from_secs(wait.into()), said)
}

/// Seconds since midnight here.
#[cfg(windows)]
fn local_time() -> Option<u32> {
    let mut now = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: fills the structure passed to it.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
    Some(u32::from(now.wHour) * 3600 + u32::from(now.wMinute) * 60 + u32::from(now.wSecond))
}

#[cfg(not(windows))]
fn local_time() -> Option<u32> {
    None
}

/// `words` are lowercase with no polite parts.
pub fn parse(words: &str) -> Option<Ask> {
    let set = |after, about: &str| {
        Some(Ask::Set {
            after,
            about: about.to_owned(),
        })
    };
    let at = |time: &str, about: &str| {
        Some(Ask::At {
            clock: clock(time)?,
            about: about.to_owned(),
        })
    };
    if let Some(rest) = words
        .strip_prefix("set a timer for ")
        .or_else(|| words.strip_prefix("set timer for "))
        .or_else(|| words.strip_prefix("timer for "))
        .or_else(|| words.strip_prefix("start a timer for "))
    {
        return set(length(rest)?, "");
    }
    if let Some(rest) = words
        .strip_prefix("set a ")
        .or_else(|| words.strip_prefix("start a "))
        .and_then(|w| w.strip_suffix(" timer"))
    {
        return set(length(rest)?, "");
    }
    if let Some(rest) = words.strip_prefix("remind me ") {
        if let Some(rest) = rest.strip_prefix("in ") {
            let (time, about) = rest.split_once(" to ")?;
            return set(length(time)?, about);
        }
        // "at 5 pm to call", "tomorrow at 9 to call".
        if rest.starts_with("at ") || rest.starts_with("tomorrow ") {
            let (time, about) = rest.split_once(" to ")?;
            return at(time, about);
        }
        let rest = rest.strip_prefix("to ")?;
        if let Some((about, time)) = rest.rsplit_once(" in ")
            && let Some(after) = length(time)
        {
            return set(after, about);
        }
        let (about, time) = rest.rsplit_once(" at ")?;
        return match about.strip_suffix(" tomorrow") {
            Some(about) => at(&format!("tomorrow {time}"), about),
            None => at(time, about),
        };
    }
    match words {
        "cancel the timer"
        | "cancel timer"
        | "stop the timer"
        | "cancel all timers"
        | "cancel the reminder"
        | "cancel my reminders" => Some(Ask::Cancel),
        "how much time is left" | "how long is left" | "how much time left" => Some(Ask::Left),
        _ => None,
    }
}

pub fn spoken(time: Duration) -> String {
    let seconds = time.as_secs();
    let part = |n: u64, name: &str| {
        (n > 0).then(|| format!("{n} {name}{}", if n == 1 { "" } else { "s" }))
    };
    [
        part(seconds / 3600, "hour"),
        part(seconds / 60 % 60, "minute"),
        part(seconds % 60, "second"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

struct Timer {
    id: u64,
    end: Instant,
    /// The same moment on the calendar, for the saved copy.
    due: u64,
    message: String,
    task: JoinHandle<()>,
}

#[derive(Default)]
struct List {
    timers: Vec<Timer>,
    next: u64,
    file: Option<PathBuf>,
}

impl List {
    /// One `seconds since 1970, tab, message` to a line.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let lines: String = self
            .timers
            .iter()
            .map(|t| format!("{}\t{}\n", t.due, t.message))
            .collect();
        // Not saved only means it is lost if Mikuda closes.
        let _ = std::fs::write(file, lines);
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn saved(file: &Path) -> Vec<(u64, String)> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (due, message) = line.split_once('\t')?;
            Some((due.parse().ok()?, message.to_owned()))
        })
        .collect()
}

#[derive(Default)]
pub struct Timers(Arc<Mutex<List>>);

impl Timers {
    /// Start the saved ones again. `ring` is told at once about any that came
    /// due while Mikuda was closed.
    pub fn restore(&self, file: PathBuf, ring: impl Fn(String) + Clone + Send + 'static) {
        let found = saved(&file);
        self.0.lock().unwrap().file = Some(file);
        for (due, message) in found {
            match due.checked_sub(now()).filter(|left| *left > 0) {
                Some(left) => self.start(Duration::from_secs(left), message, ring.clone()),
                None => ring(format!("While I was closed: {message}")),
            }
        }
        self.0.lock().unwrap().save();
    }

    fn start(&self, after: Duration, message: String, ring: impl FnOnce(String) + Send + 'static) {
        let mut list = self.0.lock().unwrap();
        list.next += 1;
        let (id, shared, text) = (list.next, self.0.clone(), message.clone());
        let task = tokio::spawn(async move {
            tokio::time::sleep(after).await;
            {
                let mut list = shared.lock().unwrap();
                list.timers.retain(|t| t.id != id);
                list.save();
            }
            ring(text);
        });
        list.timers.push(Timer {
            id,
            end: Instant::now() + after,
            due: now() + after.as_secs(),
            message,
            task,
        });
        list.save();
    }

    /// Do what was asked and say what happened. `ring` gets the message when a
    /// timer ends.
    pub fn handle(&self, ask: Ask, ring: impl FnOnce(String) + Send + 'static) -> String {
        match ask {
            Ask::Set { after, about } => {
                let (message, reply) = if about.is_empty() {
                    (
                        format!("Your {} timer is done.", spoken(after)),
                        format!("Timer set for {}.", spoken(after)),
                    )
                } else {
                    (
                        format!("Reminder: {about}."),
                        format!("I will remind you in {}.", spoken(after)),
                    )
                };
                self.start(after, message, ring);
                reply
            }
            Ask::At { clock, about } => {
                let Some(time) = local_time() else {
                    return "Clock times are Windows only for now.".into();
                };
                let (after, said) = until(clock, time);
                self.start(after, format!("Reminder: {about}."), ring);
                format!("I will remind you at {said}.")
            }
            Ask::Cancel => {
                let mut list = self.0.lock().unwrap();
                let count = list.timers.len();
                list.timers.drain(..).for_each(|t| t.task.abort());
                list.save();
                match count {
                    0 => "There is no timer.".into(),
                    1 => "Cancelled the timer.".into(),
                    n => format!("Cancelled {n} timers."),
                }
            }
            Ask::Left => match self.0.lock().unwrap().timers.iter().map(|t| t.end).min() {
                Some(end) => format!(
                    "{} left.",
                    spoken(Duration::from_secs((end - Instant::now()).as_secs().max(1)))
                ),
                None => "There is no timer.".into(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_understood_however_they_are_said() {
        let after = |words: &str| match parse(words) {
            Some(Ask::Set { after, .. }) => after.as_secs(),
            _ => 0,
        };
        for (words, seconds) in [
            ("set a timer for 10 minutes", 600),
            ("set a timer for ten minutes", 600),
            ("set a 5 minute timer", 300),
            ("set a timer for twenty five seconds", 25),
            ("set a timer for an hour and 30 minutes", 5400),
            ("set a timer for half an hour", 1800),
            ("remind me in two minutes to call mom", 120),
            ("remind me to drink water in 1 hour", 3600),
        ] {
            assert_eq!(after(words), seconds, "{words}");
        }
        for unclear in [
            "set a timer for later",
            "remind me to call mom",
            "set a timer for 0 minutes",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
        assert_eq!(
            spoken(Duration::from_secs(3661)),
            "1 hour 1 minute 1 second"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_timer_rings_once_and_can_be_cancelled() {
        let timers = Timers::default();
        let (ring, mut rung) = tokio::sync::mpsc::unbounded_channel();
        let set = |about: &str| Ask::Set {
            after: Duration::from_secs(60),
            about: about.into(),
        };
        let first = ring.clone();
        timers.handle(set("tea"), move |m| drop(first.send(m)));
        assert_eq!(timers.handle(Ask::Left, |_| {}), "1 minute left.");
        tokio::time::advance(Duration::from_secs(61)).await;
        assert_eq!(rung.recv().await.unwrap(), "Reminder: tea.");
        timers.handle(set(""), move |m| drop(ring.send(m)));
        assert_eq!(timers.handle(Ask::Cancel, |_| {}), "Cancelled the timer.");
        assert!(rung.recv().await.is_none());
    }

    #[test]
    fn clock_times_are_understood() {
        let at = |words: &str, now: u32| match parse(words) {
            Some(Ask::At { clock, about }) => Some((until(clock, now * 3600).1, about)),
            _ => None,
        };
        for (words, hour, wanted) in [
            ("remind me at 5 pm to call mom", 10, "5:00 PM"),
            ("remind me to call mom at 5 p.m", 18, "5:00 PM tomorrow"),
            ("remind me to call mom at 17:30", 10, "5:30 PM"),
            ("remind me to call mom at five thirty pm", 10, "5:30 PM"),
            ("remind me to call mom at 5.30pm", 10, "5:30 PM"),
            ("remind me to call mom at 9", 10, "9:00 PM"),
            ("remind me to call mom at 9", 22, "9:00 AM tomorrow"),
            ("remind me tomorrow at 9 to call mom", 8, "9:00 AM tomorrow"),
            (
                "remind me to call mom tomorrow at 9 am",
                8,
                "9:00 AM tomorrow",
            ),
            ("remind me to call mom at noon", 10, "12:00 PM"),
            ("remind me to call mom at midnight", 10, "12:00 AM tomorrow"),
            ("remind me to call mom at 12 am", 10, "12:00 AM tomorrow"),
        ] {
            assert_eq!(
                at(words, hour),
                Some((wanted.into(), "call mom".into())),
                "{words}"
            );
        }
        for unclear in [
            "remind me to look at the report",
            "remind me to call mom at 25:00",
            "remind me to call mom at 13 pm",
            "remind me at lunch to call mom",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
        assert_eq!(
            until(clock("5 pm").unwrap(), 16 * 3600 + 59 * 60).0,
            Duration::from_secs(60)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn timers_outlive_a_restart_and_missed_ones_are_told() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("timers.txt");
        std::fs::write(
            &file,
            format!("1\tReminder: old.\n{}\tReminder: new.\n", now() + 60),
        )
        .unwrap();
        let (ring, mut rung) = tokio::sync::mpsc::unbounded_channel();
        let timers = Timers::default();
        timers.restore(file.clone(), move |m| drop(ring.send(m)));
        assert_eq!(
            rung.try_recv().unwrap(),
            "While I was closed: Reminder: old."
        );
        assert_eq!(saved(&file).len(), 1);
        tokio::time::advance(Duration::from_secs(61)).await;
        assert_eq!(rung.recv().await.unwrap(), "Reminder: new.");
        assert!(saved(&file).is_empty());
    }
}
