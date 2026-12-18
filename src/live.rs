//! Live steps: short words for the bar and the app window about what Mikuda
//! is doing now. Made from the actions themselves, so they cost no model
//! trip. Text from the screen or the brain is quoted and cut short.

use crate::{
    act::Action,
    system::{Launch, WindowAction},
};

/// Most characters of a name or text inside a step.
const QUOTE_AT_MOST: usize = 40;
/// Most characters of a reason a step failed.
const WHY_AT_MOST: usize = 90;

/// Shortened, on one line, in quotes.
fn quote(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = one_line.chars().take(QUOTE_AT_MOST).collect();
    if one_line.chars().count() > QUOTE_AT_MOST {
        short.push('…');
    }
    format!("\"{short}\"")
}

/// "youtube.com" from "https://www.youtube.com/results?q=cats".
fn site(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() {
        quote(address)
    } else {
        quote(host)
    }
}

/// What is being done now, and what was done, in a few words.
pub fn words(action: &Action) -> (String, String) {
    let pair = |now: String, done: String| (now, done);
    match action {
        Action::Look => pair("Looking at the screen".into(), "Looked".into()),
        Action::Move(_) => pair("Moving the pointer".into(), "Moved the pointer".into()),
        Action::Click { name, times, .. } => {
            let name = quote(name);
            if *times > 1 {
                pair(
                    format!("Double-clicking {name}"),
                    format!("Double-clicked {name}"),
                )
            } else {
                pair(format!("Clicking {name}"), format!("Clicked {name}"))
            }
        }
        Action::Drag { name, .. } => {
            let name = quote(name);
            pair(format!("Dragging {name}"), format!("Dragged {name}"))
        }
        Action::Scroll { steps, .. } => {
            let way = if *steps > 0 { "up" } else { "down" };
            pair(format!("Scrolling {way}"), format!("Scrolled {way}"))
        }
        Action::Keys(keys) => {
            let keys: String = keys.chars().take(QUOTE_AT_MOST).collect();
            pair(format!("Pressing {keys}"), format!("Pressed {keys}"))
        }
        Action::Type(text) => {
            let text = quote(text);
            pair(format!("Typing {text}"), format!("Typed {text}"))
        }
        Action::Paste(text) => {
            let lines = text.lines().count().max(1);
            let what = if lines == 1 {
                quote(text)
            } else {
                format!("{lines} lines")
            };
            pair(format!("Pasting {what}"), format!("Pasted {what}"))
        }
        Action::Wait(ms) => {
            let seconds = (*ms as f32 / 1000.0).max(0.1);
            pair(
                format!("Waiting {seconds:.1} s"),
                format!("Waited {seconds:.1} s"),
            )
        }
        Action::Open(Launch::Website(address)) => {
            let site = site(address);
            pair(format!("Opening {site}"), format!("Opened {site}"))
        }
        Action::Open(Launch::App(name)) => {
            let name = quote(name);
            pair(format!("Opening {name}"), format!("Opened {name}"))
        }
        // A Start menu id says nothing to the user.
        Action::Open(Launch::Entry(_)) => pair("Opening an app".into(), "Opened an app".into()),
        Action::Window { action, .. } => match action {
            WindowAction::Show => pair("Switching windows".into(), "Switched windows".into()),
            WindowAction::Minimize => {
                pair("Minimizing a window".into(), "Minimized a window".into())
            }
            WindowAction::Maximize => {
                pair("Maximizing a window".into(), "Maximized a window".into())
            }
            WindowAction::Close => pair("Closing a window".into(), "Closed a window".into()),
        },
    }
}

/// "Step 2 of 5: " in a list of steps, nothing for one action.
pub fn count(of: Option<(usize, usize)>) -> String {
    match of {
        Some((number, total)) if total > 1 => format!("{number}/{total} "),
        _ => String::new(),
    }
}

/// Being done now.
pub fn now(of: Option<(usize, usize)>, what: &str) -> String {
    format!("{}{what}…", count(of))
}

/// Done.
pub fn done(of: Option<(usize, usize)>, what: &str) -> String {
    format!("✓ {}{what}", count(of))
}

/// Not done, in plain words.
pub fn failed(of: Option<(usize, usize)>, why: &str) -> String {
    let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = why.chars().take(WHY_AT_MOST).collect();
    if why.chars().count() > WHY_AT_MOST {
        short.push('…');
    }
    format!("✗ {}{short}", count(of))
}

/// Waiting for what a step expects.
pub fn waiting(of: Option<(usize, usize)>, words: &str) -> String {
    format!("{}Waiting for {}…", count(of), quote(words))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Button;

    #[test]
    fn steps_are_short_and_plain() {
        let open = Action::Open(Launch::Website(
            "https://www.youtube.com/results?search_query=cats".into(),
        ));
        assert_eq!(
            words(&open),
            (
                "Opening \"youtube.com\"".into(),
                "Opened \"youtube.com\"".into()
            )
        );
        let click = Action::Click {
            at: (0.5, 0.5),
            button: Button::Left,
            times: 1,
            name: "Funny   Cats\nCompilation".into(),
        };
        assert_eq!(words(&click).0, "Clicking \"Funny Cats Compilation\"");
        let long = Action::Type("x".repeat(100));
        assert!(words(&long).0.ends_with("…\""), "{}", words(&long).0);
        assert!(words(&long).0.chars().count() < 60);
        let paste = Action::Paste("a\nb\nc".into());
        assert_eq!(words(&paste).1, "Pasted 3 lines");
        assert_eq!(words(&Action::Keys("Ctrl+L".into())).0, "Pressing Ctrl+L");
        assert_eq!(words(&Action::Wait(1500)).0, "Waiting 1.5 s");
    }

    #[test]
    fn counted_in_a_list_and_failures_cut_short() {
        assert_eq!(
            now(Some((2, 5)), "Clicking \"Export\""),
            "2/5 Clicking \"Export\"…"
        );
        assert_eq!(now(Some((1, 1)), "Pressing Ctrl+L"), "Pressing Ctrl+L…");
        assert_eq!(done(None, "Pressed Ctrl+L"), "✓ Pressed Ctrl+L");
        let why = failed(Some((3, 4)), &"too long ".repeat(30));
        assert!(why.starts_with("✗ 3/4 too long"), "{why}");
        assert!(why.chars().count() < 110, "{why}");
        assert_eq!(waiting(None, "cats"), "Waiting for \"cats\"…");
    }
}
