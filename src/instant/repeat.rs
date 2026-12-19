//! Repeat mode: "scroll down every 20 seconds", "press down every 15 to 20
//! seconds". Understood with no model, and repeated with no model, so no
//! tokens are spent. See `docs/describe/plans/roadmap.md` section 5.
//!
//! Only steps that cannot lose or send anything are repeated: scrolling, and
//! keys that move around a page. Each round checks that the same app is still
//! in front. The user's hand pauses it, Esc twice stops it, and "continue"
//! goes on from where it was.
//!
//! A harder repeat ("like this reel and go to the next one every 20
//! seconds") is done once by the brain. The steps that worked (keys, clicks
//! by name, opening, waiting; never typed text) are then repeated with no
//! model, each passing every check again.

use std::time::Duration;

use serde_json::Value;

use super::{timers, words};
use crate::input::Key;

/// At most this often.
const SOONEST: Duration = Duration::from_secs(2);
const LATEST: Duration = Duration::from_secs(3600);
/// Unless the user says otherwise.
pub const TIMES: u32 = 200;
pub const LONGEST: Duration = Duration::from_secs(3600);
/// Even when the user asks for more.
const MOST_TIMES: u32 = 2000;
const MOST_LONG: Duration = Duration::from_secs(8 * 3600);

/// What is repeated.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Positive scrolls up.
    Scroll(i32),
    Keys(String),
    /// Steps that worked once, each as the brain's `steps` tool takes it.
    Saved(Vec<Value>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Repeat {
    pub step: Step,
    /// From the shortest to the longest time between rounds. A random time
    /// in between, when they differ.
    pub every: (Duration, Duration),
    pub times: u32,
    pub longest: Duration,
    /// "scroll down", for the bar and the answers.
    pub what: String,
    /// The first round was already done, by the brain: wait before the next.
    pub first_done: bool,
}

/// A repeat the brain must do once first.
#[derive(Clone, Debug, PartialEq)]
pub struct Harder {
    /// What to do each time, in the user's words.
    pub task: String,
    pub every: (Duration, Duration),
    pub times: u32,
    pub longest: Duration,
}

impl Harder {
    /// With the steps that did it.
    pub fn with(self, steps: Vec<Value>, first_done: bool) -> Repeat {
        let mut what: String = self.task.chars().take(60).collect();
        if what.len() < self.task.len() {
            what.push('…');
        }
        Repeat {
            step: Step::Saved(steps),
            every: self.every,
            times: self.times,
            longest: self.longest,
            what,
            first_done,
        }
    }
}

impl Repeat {
    /// The time before the next round, from a random number.
    pub fn pause(&self, random: u64) -> Duration {
        let (short, long) = self.every;
        let spread = long.saturating_sub(short).as_millis() as u64;
        short
            + Duration::from_millis(if spread == 0 {
                0
            } else {
                random % (spread + 1)
            })
    }

    pub fn every_in_words(&self) -> String {
        let (short, long) = self.every;
        if short == long {
            format!("every {}", seconds(short))
        } else {
            format!("every {} to {}", short.as_secs(), seconds(long))
        }
    }
}

fn seconds(time: Duration) -> String {
    match time.as_secs() {
        1 => "second".into(),
        n if n % 60 == 0 && n >= 120 => format!("{} minutes", n / 60),
        60 => "minute".into(),
        n => format!("{n} seconds"),
    }
}

/// A number of one or two words at `at`, and how many words it took.
fn number_at(words: &[&str], at: usize) -> Option<(u64, usize)> {
    if let (Some(first), Some(second)) = (words.get(at), words.get(at + 1))
        && let Some(n) = timers::number(&format!("{first} {second}"))
        && timers::number(first) != Some(n)
    {
        return Some((n, 2));
    }
    timers::number(words.get(at)?).map(|n| (n, 1))
}

fn unit(word: &str) -> Option<u64> {
    match word {
        "s" | "secs" | "sec" => Some(1),
        "m" | "mins" => Some(60),
        "h" | "hrs" | "hr" => Some(3600),
        _ => timers::unit(word),
    }
}

/// "20 seconds", "15 to 20 seconds", "minute", "2 minutes". The times and
/// how many words they took.
fn interval(words: &[&str], at: usize) -> Option<((u64, u64), usize)> {
    if let Some(one) = words.get(at).and_then(|w| unit(w)) {
        return Some(((one, one), 1));
    }
    let (first, used) = number_at(words, at)?;
    let mut next = at + used;
    let mut second = first;
    if matches!(words.get(next), Some(&"to" | &"or" | &"and")) {
        let (n, used) = number_at(words, next + 1)?;
        second = n;
        next += 1 + used;
    }
    let one = unit(words.get(next)?)?;
    Some(((first * one, second * one), next + 1 - at))
}

/// "for 10 minutes" or "30 times". What it says, and how many words it took.
enum Limit {
    Times(u64),
    Long(u64),
}

fn limit(words: &[&str], at: usize) -> Option<(Limit, usize)> {
    if words.get(at) == Some(&"for") {
        let (n, used) = number_at(words, at + 1)?;
        let one = unit(words.get(at + 1 + used)?)?;
        return Some((Limit::Long(n * one), used + 2));
    }
    let (n, used) = number_at(words, at)?;
    matches!(words.get(at + used), Some(&"times" | &"time")).then_some((Limit::Times(n), used + 1))
}

/// Keys that only move around: they cannot send, delete or close anything.
fn harmless(chord: &str) -> bool {
    let keys: Vec<Option<Key>> = chord.split('+').map(Key::named).collect();
    let moving = |key: &Option<Key>| {
        matches!(
            key,
            Some(
                Key::Up
                    | Key::Down
                    | Key::Left
                    | Key::Right
                    | Key::PageUp
                    | Key::PageDown
                    | Key::Home
                    | Key::End
                    | Key::Space
            )
        )
    };
    match keys.as_slice() {
        [key] => moving(key) || matches!(key, Some(Key::Char(c)) if c.is_ascii_alphanumeric()),
        [Some(Key::Shift), key] => moving(key),
        _ => false,
    }
}

const NOT_ALONE: &str = "I only repeat scrolling and keys that move around, such as down or page \
     down, by myself. Something that could send, delete or close needs your click each time.";

/// Words people say around a repeat that change nothing about it: "hey
/// Mikuda, look at the reel and set a timer for scroll every 10s".
const FILLER: &[&str] = &[
    "hey",
    "ok",
    "okay",
    "mikuda",
    "please",
    "can",
    "you",
    "could",
    "would",
    "just",
    "look",
    "looking",
    "watch",
    "at",
    "the",
    "a",
    "an",
    "this",
    "that",
    "these",
    "my",
    "reel",
    "reels",
    "video",
    "videos",
    "short",
    "shorts",
    "page",
    "feed",
    "post",
    "posts",
    "instagram",
    "insta",
    "facebook",
    "youtube",
    "tiktok",
    "and",
    "then",
    "set",
    "timer",
    "for",
    "to",
    "me",
    "keep",
    "repeat",
    "start",
    "will",
    "be",
    "one",
    "time",
    "it",
    "on",
    "in",
    "of",
    "so",
    "auto",
    "automatically",
    "again",
    "do",
    "each",
];

/// Small words, with "10s" as "10 s", and "each", "every after" and "after
/// every" as "every".
fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.to_lowercase().split_whitespace() {
        let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
        let rest = &word[digits.len()..];
        if !digits.is_empty() && !rest.is_empty() && unit(rest).is_some() {
            out.push(digits);
            out.push(rest.to_string());
        } else {
            out.push(word.to_string());
        }
    }
    let mut merged: Vec<String> = Vec::new();
    for word in out {
        let word = if word == "each" {
            "every".to_string()
        } else {
            word
        };
        match (merged.last().map(String::as_str), word.as_str()) {
            (Some("every"), "after") => {}
            (Some("after"), "every") => *merged.last_mut().unwrap_or(&mut String::new()) = word,
            _ => merged.push(word),
        }
    }
    merged
}

/// What to repeat, from the words left over. `None` when a word is not
/// understood: then it is not read as a repeat at all.
fn step(rest: &[&str]) -> Option<Result<(Step, String), String>> {
    let rest: Vec<&str> = rest
        .iter()
        .map(|word| match *word {
            "scrolling" | "scrolls" => "scroll",
            "pressing" | "presses" => "press",
            other => other,
        })
        .collect();
    if let Some(at) = rest.iter().position(|word| *word == "press") {
        if !rest[..at].iter().all(|word| FILLER.contains(word)) {
            return None;
        }
        let keys: Vec<&str> = rest[at + 1..]
            .iter()
            .filter(|word| {
                (*word == &"page" || !FILLER.contains(word))
                    && !["key", "keys", "arrow", "button"].contains(word)
            })
            .copied()
            .collect();
        let keys = keys
            .join(" ")
            .replace("page down", "pagedown")
            .replace("page up", "pageup")
            .replace(' ', "+");
        let chord = words::pressed(&keys)?;
        if !harmless(&chord) {
            return Some(Err(NOT_ALONE.into()));
        }
        return Some(Ok((Step::Keys(chord.clone()), format!("press {chord}"))));
    }
    if !rest.contains(&"scroll") {
        return None;
    }
    let known = |word: &&str| FILLER.contains(word) || ["scroll", "up", "down"].contains(word);
    if !rest.iter().all(known) {
        return None;
    }
    // Reels and shorts move one at a time: one step of the wheel each, so
    // none is skipped. "One scroll" means the same.
    let one = ["reel", "reels", "short", "shorts", "one"]
        .iter()
        .any(|word| rest.contains(word));
    let steps = if one { 1 } else { words::SCROLL_STEPS };
    Some(Ok(if rest.contains(&"up") {
        (Step::Scroll(steps), "scroll up".into())
    } else {
        // Reels and pages go down.
        (Step::Scroll(-steps), "scroll down".into())
    }))
}

/// A request split around "every …": the other words, the times, and the
/// limits the user gave.
struct Split {
    rest: Vec<String>,
    every: (u64, u64),
    times: Option<u64>,
    longest: Option<u64>,
}

fn split(text: &str) -> Option<Split> {
    let owned = tokens(text);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let every = all.iter().position(|word| *word == "every")?;
    let ((short, long), used) = interval(&all, every + 1)?;
    let mut rest: Vec<String> = all[..every].iter().map(|w| (*w).to_string()).collect();
    let mut after = every + 1 + used;
    let (mut times, mut longest) = (None, None);
    while after < all.len() {
        if let Some((found, used)) = limit(&all, after) {
            match found {
                Limit::Times(n) => times = Some(n),
                Limit::Long(n) => longest = Some(n),
            }
            after += used;
        } else {
            rest.push(all[after].to_string());
            after += 1;
        }
    }
    Some(Split {
        rest,
        every: (short.min(long), short.max(long)),
        times,
        longest,
    })
}

/// The times between rounds, and the limits, kept in bounds.
fn bounded(split: &Split) -> Result<((Duration, Duration), u32, Duration), String> {
    let (short, long) = split.every;
    let every = (Duration::from_secs(short), Duration::from_secs(long));
    if every.0 < SOONEST {
        return Err("At most every 2 seconds, please.".into());
    }
    if every.1 > LATEST {
        return Err("At least once an hour, please.".into());
    }
    let times = split
        .times
        .map_or(TIMES, |n| n.clamp(1, u64::from(MOST_TIMES)) as u32);
    let longest = split.longest.map_or(LONGEST, |n| {
        Duration::from_secs(n).clamp(SOONEST, MOST_LONG)
    });
    Ok((every, times, longest))
}

/// The words of a repeat, or why it cannot be one. `None` when it is not
/// a repeat at all.
pub fn parse(text: &str) -> Option<Result<Repeat, String>> {
    let split = split(text)?;
    let rest: Vec<&str> = split.rest.iter().map(String::as_str).collect();
    let (step, what) = match step(&rest)? {
        Ok(found) => found,
        Err(why) => return Some(Err(why)),
    };
    Some(bounded(&split).map(|(every, times, longest)| Repeat {
        step,
        every,
        times,
        longest,
        what,
        first_done: false,
    }))
}

/// Words around the task that say nothing about it.
const AROUND_TASK: &[&str] = &[
    "hey",
    "ok",
    "okay",
    "mikuda",
    "please",
    "can",
    "you",
    "could",
    "would",
    "just",
    "and",
    "then",
    "keep",
    "repeat",
    "repeating",
    "on",
    "again",
    "automatically",
    "auto",
];

/// A repeat that is not a simple one: the brain does it once, and its steps
/// are repeated. `text` as `words::words` gives it. `None` when it is not a
/// repeat, or not one Mikuda repeats ("every day" goes to the brain as it is).
pub fn harder(text: &str) -> Option<Result<Harder, String>> {
    let split = split(text)?;
    if split.every.1 > LATEST.as_secs() {
        return None;
    }
    let rest: Vec<&str> = split.rest.iter().map(String::as_str).collect();
    // A simple one, or one that was refused, is never done by a brain.
    if step(&rest).is_some() {
        return None;
    }
    let start = rest
        .iter()
        .position(|word| !AROUND_TASK.contains(word))
        .unwrap_or(rest.len());
    let end = rest
        .iter()
        .rposition(|word| !AROUND_TASK.contains(word))
        .map_or(start, |at| at + 1)
        .max(start);
    let task = &rest[start..end];
    if task
        .iter()
        .all(|word| FILLER.contains(word) || *word == "it")
    {
        return Some(Err(
            "Say what to do each time, such as \"click next every 20 seconds\".".into(),
        ));
    }
    Some(bounded(&split).map(|(every, times, longest)| Harder {
        task: task.join(" "),
        every,
        times,
        longest,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Repeat {
        parse(text).unwrap().unwrap()
    }

    #[test]
    fn simple_repeats_are_understood() {
        let r = read("scroll down every 20 seconds");
        assert_eq!(r.step, Step::Scroll(-words::SCROLL_STEPS));
        assert_eq!(r.every, (Duration::from_secs(20), Duration::from_secs(20)));
        assert_eq!((r.times, r.longest), (TIMES, LONGEST));

        let r = read("press down every 15 to 20 seconds");
        assert_eq!(r.step, Step::Keys("down".into()));
        assert_eq!(r.every, (Duration::from_secs(15), Duration::from_secs(20)));

        let r = read("keep pressing the down arrow every ten seconds for 30 minutes");
        assert_eq!(r.step, Step::Keys("down".into()));
        assert_eq!(r.longest, Duration::from_secs(1800));

        let r = read("every minute scroll up 50 times");
        assert_eq!(r.step, Step::Scroll(words::SCROLL_STEPS));
        assert_eq!(r.every.0, Duration::from_secs(60));
        assert_eq!(r.times, 50);

        assert_eq!(read("press j every 5 s").step, Step::Keys("j".into()));
        assert_eq!(
            read("press page down every 9 seconds").step,
            Step::Keys("pagedown".into())
        );
        assert_eq!(
            read("press page down every twenty five seconds").every.0,
            Duration::from_secs(25)
        );
    }

    #[test]
    fn not_a_repeat_is_left_alone() {
        for text in [
            "scroll down",
            "open calculator every day",
            "every 20 seconds",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn nothing_that_could_send_delete_or_close_is_repeated() {
        for text in [
            "press enter every 10 seconds",
            "press delete every 10 seconds",
            "press ctrl+w every 10 seconds",
            "press alt+f4 every 30 seconds",
            "press backspace every 5 seconds",
        ] {
            assert_eq!(parse(text), Some(Err(NOT_ALONE.into())), "{text}");
        }
    }

    #[test]
    fn too_often_or_too_long_is_refused_or_kept_in_bounds() {
        assert!(matches!(parse("scroll down every second"), Some(Err(_))));
        assert!(matches!(parse("scroll down every 2 hours"), Some(Err(_))));
        let r = read("scroll down every 10 seconds 100000 times for 100 hours");
        assert_eq!((r.times, r.longest), (MOST_TIMES, MOST_LONG));
    }

    #[test]
    fn a_harder_repeat_keeps_the_task_for_the_brain() {
        let h = harder("like this reel and go to the next one every 20 seconds")
            .unwrap()
            .unwrap();
        assert_eq!(h.task, "like this reel and go to the next one");
        assert_eq!(h.every, (Duration::from_secs(20), Duration::from_secs(20)));
        assert_eq!((h.times, h.longest), (TIMES, LONGEST));

        let h = harder("please click next every 15 to 30 seconds 10 times")
            .unwrap()
            .unwrap();
        assert_eq!(h.task, "click next");
        assert_eq!(h.times, 10);
        let r = h.with(
            vec![serde_json::json!({"action": "keys", "keys": "j"})],
            true,
        );
        assert_eq!(r.what, "click next");
        assert!(r.first_done);
        assert!(matches!(r.step, Step::Saved(ref steps) if steps.len() == 1));

        // Simple ones, and refused ones, are never for the brain.
        assert_eq!(harder("scroll down every 20 seconds"), None);
        assert_eq!(harder("press enter every 10 seconds"), None);
        // Not a repeat, or not one Mikuda repeats.
        assert_eq!(harder("summarize every email"), None);
        assert_eq!(harder("check my mail every day"), None);
        assert!(matches!(harder("click next every second"), Some(Err(_))));
        assert!(matches!(
            harder("please do it every 10 seconds"),
            Some(Err(_))
        ));
    }

    #[test]
    fn the_pause_is_between_the_two_times() {
        let r = read("press down every 15 to 20 seconds");
        assert_eq!(r.pause(0), Duration::from_secs(15));
        assert_eq!(r.pause(5000), Duration::from_secs(20));
        assert!(r.pause(123_456) <= Duration::from_secs(20));
        assert_eq!(r.every_in_words(), "every 15 to 20 seconds");
    }
}
