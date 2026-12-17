//! Understanding commands that need no model: open, switch to, minimize, close,
//! search, scroll, shortcuts and typing.
//!
//! This only says what was asked for. Doing it goes through the same checks,
//! confirmation and takeover rules as anything a model asks for. A phrase that
//! is not clearly one of these goes to the model.
use std::sync::{Arc, OnceLock};

use crate::{actions, file_requests as files, open_windows::OpenWindow};

const SCROLL_STEPS: i32 = 5;

const SITES: &[(&str, &str)] = &[
    ("youtube", "https://youtube.com"),
    ("google", "https://google.com"),
    ("gmail", "https://mail.google.com"),
    ("github", "https://github.com"),
    ("wikipedia", "https://wikipedia.org"),
];
const ALIASES: &[(&str, &str)] = &[
    // How Whisper has been heard to spell "Figma".
    ("fema", "figma"),
    ("female", "figma"),
    ("sigma", "figma"),
    ("fig ma", "figma"),
    ("chrome", "google chrome"),
    ("edge", "microsoft edge"),
    ("calc", "calculator"),
    ("vs code", "visual studio code"),
    ("windows settings", "settings"),
];
/// Endings that make a single word a website rather than, say, a file name.
const DOMAINS: &[&str] = &[
    "com", "org", "net", "io", "dev", "app", "ai", "co", "bd", "edu", "gov",
];
/// Phrase, then the keys. `mod` is Ctrl, or Command on macOS.
const SHORTCUTS: &[(&str, &str)] = &[
    ("copy", "mod+c"),
    ("paste", "mod+v"),
    ("cut", "mod+x"),
    ("undo", "mod+z"),
    ("redo", "mod+y"),
    ("select all", "mod+a"),
    ("save", "mod+s"),
    ("new tab", "mod+t"),
    ("close tab", "mod+w"),
    ("reopen tab", "mod+shift+t"),
    ("next tab", "mod+tab"),
    ("previous tab", "mod+shift+tab"),
    ("refresh", "f5"),
    ("reload", "f5"),
    ("go back", "alt+left"),
    ("go forward", "alt+right"),
    ("zoom in", "mod+="),
    ("zoom out", "mod+-"),
    ("show desktop", "win+d"),
    ("switch window", "alt+tab"),
];
const KEYS: &[&str] = &[
    "ctrl",
    "alt",
    "shift",
    "win",
    "enter",
    "tab",
    "esc",
    "escape",
    "space",
    "up",
    "down",
    "left",
    "right",
    "pageup",
    "pagedown",
    "home",
    "end",
    "delete",
    "backspace",
];

/// Installed apps as (lowercase name, launcher id), filled in the background.
pub type Apps = Arc<OnceLock<Vec<(String, String)>>>;

pub fn load_apps(apps: Apps) {
    if !cfg!(windows) {
        return;
    }
    tokio::spawn(async move {
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
                      Get-StartApps | ForEach-Object { $_.Name + \"`t\" + $_.AppID }";
        let output = tokio::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null())
            .output()
            .await;
        if let Ok(output) = output {
            let _ = apps.set(app_list(&String::from_utf8_lossy(&output.stdout)));
        }
    });
}

fn app_list(lines: &str) -> Vec<(String, String)> {
    lines
        .lines()
        .filter_map(|line| line.trim().split_once('\t'))
        // The launcher takes names only, so ids that are file paths are left
        // for the model.
        .filter(|(_, id)| !id.contains(['/', '\\']))
        .map(|(name, id)| (name.to_lowercase(), id.to_owned()))
        .collect()
}

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Positive scrolls up.
    Scroll(i32),
    Keys(Vec<String>),
    Type(String),
    /// Something to do to a window that is already open.
    Window {
        action: &'static str,
        id: String,
        label: String,
        /// It was in front already, so the answer says so.
        already: bool,
    },
    /// Only an answer: there is nothing to do.
    Say(String),
    /// Work on files, planned once the selection has been read.
    File(files::Ask),
    Quit {
        ids: Vec<String>,
        label: String,
    },
    /// A planned action, ready to run.
    Planned {
        token: String,
        /// Wait for a click on Confirm first.
        asks: bool,
        done: String,
    },
    Open {
        action: &'static str,
        target: String,
        label: String,
    },
}

impl Command {
    /// Whether this acts on whichever window has focus.
    pub fn needs_window(&self) -> bool {
        !matches!(
            self,
            Self::Open { .. }
                | Self::Window { .. }
                | Self::Say(_)
                | Self::File(_)
                | Self::Quit { .. }
                | Self::Planned { .. }
        ) && !matches!(self, Self::Keys(keys) if keys == &["alt", "tab"] || keys == &["win", "d"])
    }
}

fn keys(chord: &str) -> Vec<String> {
    let primary = if cfg!(target_os = "macos") {
        "meta"
    } else {
        "ctrl"
    };
    chord
        .split('+')
        .map(|key| if key == "mod" { primary } else { key }.to_owned())
        .collect()
}

fn pressed(chord: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = chord.split('+').map(|k| k.trim().to_owned()).collect();
    let known = |key: &String| {
        KEYS.contains(&key.as_str())
            || (key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric())
            || key
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (1..=12).contains(&n))
    };
    parts.iter().all(known).then_some(parts)
}

/// The text to type, unless it reads like a longer request.
fn literal(text: &str) -> Option<&str> {
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return (!inner.is_empty()).then_some(inner);
        }
    }
    let lower = format!("{} ", text.to_lowercase());
    let vague = [
        "in ", "into ", "on ", "a ", "an ", "the ", "my ", "out ", "it ", "this ", "that ",
    ];
    let joined = [" and ", " then ", " in ", " into "];
    (!text.is_empty()
        && !vague.iter().any(|word| lower.starts_with(word))
        && !joined.iter().any(|word| lower.contains(word)))
    .then_some(text)
}

fn website(name: &str) -> Option<String> {
    let host = name.split('/').next()?;
    let (rest, ending) = host.rsplit_once('.')?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._/".contains(c);
    (!rest.is_empty() && DOMAINS.contains(&ending) && name.chars().all(plain))
        .then(|| format!("https://{name}"))
}

/// Lowercase letters and digits with single spaces. Edge puts invisible
/// characters in its titles.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| c != '\u{200b}')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn alias(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, full)| full)
}

/// The open window called `name`. The front one wins.
fn window<'a>(name: &str, open: &'a [OpenWindow]) -> Option<&'a OpenWindow> {
    let wanted = alias(name);
    let is = |window: &&OpenWindow| {
        let app = window.app.to_lowercase();
        let title = plain(&window.title);
        // Only the end of a title names the program. A web page about an app
        // is not that app.
        let program = title.rsplit([' ', '-', '—', '|']).next().unwrap_or("");
        app == wanted
            || app == name
            || title == wanted
            || wanted.ends_with(&format!(" {app}"))
            || [" - ", " — "]
                .iter()
                .any(|dash| title.ends_with(&format!("{dash}{wanted}")))
            || (program == wanted && title.ends_with(&format!(" - {wanted}")))
    };
    open.iter()
        .find(|w| w.front && is(w))
        .or_else(|| open.iter().find(is))
}

/// Letters to change, add or remove to turn one word into the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The one app or open program that sounds like a misheard `name`.
fn closest(name: &str, apps: &[(String, String)], open: &[OpenWindow]) -> Option<String> {
    if name.len() < 4 || name.contains('.') {
        return None;
    }
    let mut near: Vec<(usize, String)> = apps
        .iter()
        .map(|(app, _)| app.clone())
        .chain(open.iter().map(|w| w.app.to_lowercase()))
        .filter(|app| app.chars().next() == name.chars().next())
        .map(|app| (distance(name, &app), app))
        .filter(|(far, app)| {
            *far <= if app.len() >= 8 { 2 } else { 1 } + usize::from(name.len() == 4)
        })
        .collect();
    near.sort();
    near.dedup();
    match near.as_slice() {
        [(_, only)] => Some(only.clone()),
        [(best, first), (next, _), ..] if best < next => Some(first.clone()),
        _ => None,
    }
}

fn title_case(name: &str) -> String {
    name.split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Switch to it if it is open, and start it if it is not.
fn open(name: &str, apps: &[(String, String)], windows: &[OpenWindow]) -> Option<Command> {
    let site = SITES
        .iter()
        .find(|(site, _)| *site == name)
        .map(|(_, url)| (*url).to_owned())
        .or_else(|| website(name));
    let known = |name: &str| {
        window(name, windows).is_some() || apps.iter().any(|(app, _)| app == alias(name))
    };
    let name = if known(name) || site.is_some() {
        name.to_owned()
    } else {
        closest(alias(name), apps, windows)?
    };
    let label = title_case(alias(&name));
    if let Some(found) = window(&name, windows) {
        // Shown even when in front: the Mikuda window may be covering it.
        return Some(Command::Window {
            action: "show_window",
            id: found.id.clone(),
            label,
            already: found.front && !found.minimized,
        });
    }
    let command = |action, target| Command::Open {
        action,
        target,
        label: label.clone(),
    };
    if let Some((_, id)) = apps.iter().find(|(app, _)| app == alias(&name)) {
        return Some(command("launch_app", id.clone()));
    }
    site.map(|url| command("open_url", url))
}

/// Whisper sometimes spells a name out, as in "F-I-G-M-A".
fn unspell(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let letters: Vec<&str> = word.split('-').collect();
            if letters.len() > 2 && letters.iter().all(|letter| letter.len() == 1) {
                letters.concat()
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Can you open Figma from the taskbar, please" is "open figma".
fn bare_request(words: &str) -> &str {
    const BEFORE: [&str; 17] = [
        "hey ",
        "ok ",
        "okay ",
        "so ",
        "now ",
        "and ",
        "mikuda ",
        "please ",
        "can you ",
        "could you ",
        "would you ",
        "will you ",
        "let's ",
        "lets ",
        "let us ",
        "i want you to ",
        "i want to ",
    ];
    const AFTER: [&str; 4] = [" please", " for me", " now", " again"];
    let mut words = words;
    loop {
        let before = words;
        for start in BEFORE {
            words = words.strip_prefix(start).unwrap_or(words);
        }
        for end in AFTER {
            words = words.strip_suffix(end).unwrap_or(words);
        }
        if words == before {
            return words;
        }
    }
}

/// The name in "the Figma app from the bottom task bar".
fn bare_name(name: &str) -> &str {
    let name = match name.split_once(" from ") {
        Some((name, place))
            if ["bar", "bottom", "desktop", "below"]
                .iter()
                .any(|word| place.contains(word)) =>
        {
            name
        }
        _ => name,
    };
    let name = ["the ", "my ", "up "]
        .iter()
        .fold(name, |name, word| name.strip_prefix(word).unwrap_or(name));
    [" app", " application", " window", " program"]
        .iter()
        .fold(name, |name, word| name.strip_suffix(word).unwrap_or(name))
}

fn search_url(site: &str, query: &str) -> Option<Command> {
    let (base, key) = match site {
        "youtube" => ("https://www.youtube.com/results", "search_query"),
        _ => ("https://www.google.com/search", "q"),
    };
    let url = url::Url::parse_with_params(base, [(key, query)]).ok()?;
    Some(Command::Open {
        action: "open_url",
        target: url.into(),
        label: format!("a search for {query}"),
    })
}

/// A web search, unless it is about something already on the screen.
fn search(words: &str, apps: &[(String, String)], windows: &[OpenWindow]) -> Option<Command> {
    let mut site = "google";
    let mut rest = words;
    // "open chrome and search cats"
    if let Some((first, then)) = words.split_once(" and ")
        && let Some(name) = first
            .strip_prefix("open ")
            .or_else(|| first.strip_prefix("go to "))
    {
        match bare_name(name) {
            "youtube" => site = "youtube",
            "chrome" | "google chrome" | "google" | "edge" | "microsoft edge" | "browser" => {}
            _ => return None,
        }
        rest = then;
    }
    let mut query = [
        "search youtube for ",
        "search google for ",
        "search on google for ",
        "search for ",
        "search ",
        "google ",
    ]
    .iter()
    .find_map(|verb| {
        let query = rest.strip_prefix(verb)?;
        if verb.contains("youtube") {
            site = "youtube";
        }
        Some(query)
    })?;
    for (end, place) in [
        (" on youtube", "youtube"),
        (" in youtube", "youtube"),
        (" on google", "google"),
        (" in google", "google"),
        (" in chrome", "google"),
        (" on chrome", "google"),
    ] {
        if let Some(left) = query.strip_suffix(end) {
            (query, site) = (left, place);
        }
    }
    let here = query
        .split(' ')
        .any(|word| ["this", "here", "my"].contains(&word));
    let inside = [" in ", " on "].iter().any(|joint| {
        query.rsplit_once(joint).is_some_and(|(_, name)| {
            let name = bare_name(name);
            window(name, windows).is_some() || apps.iter().any(|(app, _)| app == alias(name))
        })
    });
    (!query.is_empty() && !here && !inside).then(|| search_url(site, query))?
}

/// "minimize it", "close Figma".
fn arrange(words: &str, windows: &[OpenWindow]) -> Option<Command> {
    let (verb, name) = words.split_once(' ')?;
    let action = match verb {
        "minimize" | "minimise" => "minimize_window",
        "maximize" | "maximise" => "maximize_window",
        "close" => "close_window",
        _ => return None,
    };
    if action == "minimize_window" && ["all", "everything", "all windows"].contains(&name) {
        return Some(Command::Keys(keys("win+d")));
    }
    let front = ["it", "this", "that", "this window", "the window", "window"];
    // Only an exact name, so a misheard one cannot close the wrong thing.
    let found = if front.contains(&name) {
        windows.iter().find(|w| w.front)?
    } else {
        window(bare_name(name), windows)?
    };
    let label = if front.contains(&name) {
        "the window".into()
    } else {
        title_case(alias(bare_name(name)))
    };
    Some(Command::Window {
        action,
        id: found.id.clone(),
        label,
        already: false,
    })
}

fn listing(windows: &[OpenWindow]) -> Command {
    let mut names: Vec<String> = Vec::new();
    for window in windows {
        // Shared by all Store apps, so only the title tells them apart.
        let name = if window.app.is_empty() || window.app == "ApplicationFrameHost" {
            window.title.clone()
        } else {
            title_case(&window.app)
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Command::Say(if names.is_empty() {
        "Nothing is open.".into()
    } else {
        format!("You have {} open.", names.join(", "))
    })
}

/// What was said, in lowercase with no punctuation or polite parts.
pub fn words(text: &str) -> String {
    let spoken = plain(&text.replace([',', '?', '!'], " "));
    let spoken = unspell(spoken.trim_end_matches('.'));
    bare_request(spoken.trim_end()).to_owned()
}

pub fn parse(text: &str, apps: &[(String, String)], windows: &[OpenWindow]) -> Option<Command> {
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return None;
    }
    // Typed text keeps its case and punctuation.
    if let Some((verb, rest)) = text.split_once(' ')
        && verb.eq_ignore_ascii_case("type")
    {
        return literal(rest.trim()).map(|t| Command::Type(t.to_owned()));
    }
    // Whisper adds commas and full stops where the speaker paused.
    let words = &words(text);
    let words = words.as_str();
    if let Some(ask) = files::parse(words, text, windows, actions::can_undo()) {
        return Some(Command::File(ask));
    }
    if let Some(name) = words.strip_prefix("quit ").map(bare_name) {
        // Only an exact name, as for closing.
        let app = window(name, windows)?.app.clone();
        let ids = windows
            .iter()
            .filter(|w| w.app == app && !app.eq_ignore_ascii_case("explorer"))
            .map(|w| w.id.clone())
            .collect::<Vec<_>>();
        let label = title_case(alias(name));
        return (!ids.is_empty()).then_some(Command::Quit { ids, label });
    }
    match words {
        "scroll down" => return Some(Command::Scroll(-SCROLL_STEPS)),
        "scroll up" => return Some(Command::Scroll(SCROLL_STEPS)),
        _ => {}
    }
    if let Some((_, chord)) = SHORTCUTS.iter().find(|(phrase, _)| *phrase == words) {
        return Some(Command::Keys(keys(chord)));
    }
    if let Some(chord) = words.strip_prefix("press ") {
        return pressed(chord).map(Command::Keys);
    }
    if [
        "what is open",
        "what's open",
        "what apps are open",
        "which apps are open",
        "what is running",
    ]
    .contains(&words)
    {
        return Some(listing(windows));
    }
    if let Some(command) = search(words, apps, windows).or_else(|| arrange(words, windows)) {
        return Some(command);
    }
    [
        "open ",
        "launch ",
        "start ",
        "go to ",
        "switch to ",
        "bring up ",
        "show me ",
        "show ",
    ]
    .iter()
    .find_map(|verb| words.strip_prefix(verb))
    .and_then(|name| open(bare_name(name), apps, windows))
}

pub fn done(command: &Command) -> String {
    match command {
        Command::Scroll(delta) if *delta < 0 => "Scrolled down.".into(),
        Command::Scroll(_) => "Scrolled up.".into(),
        Command::Keys(chord) => format!("Pressed {}.", chord.join("+")),
        Command::Type(_) => "Typed it.".into(),
        Command::Open { label, .. } => format!("Opened {label}."),
        Command::Say(answer) => answer.clone(),
        Command::File(_) => String::new(),
        Command::Quit { label, .. } => format!("Closed {label}."),
        Command::Planned { done, .. } => done.clone(),
        Command::Window {
            label,
            already: true,
            ..
        } => format!("{label} is already open."),
        Command::Window { action, label, .. } => match *action {
            "minimize_window" => format!("Minimized {label}."),
            "maximize_window" => format!("Maximized {label}."),
            "close_window" => format!("Closed {label}."),
            _ => format!("Switched to {label}."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<(String, String)> {
        app_list(
            "Google Chrome\tChrome\r\nNotepad\tMicrosoft.WindowsNotepad_x!App\r\n\
             Old Tool\tC:\\tools\\old.exe\r\n",
        )
    }

    #[test]
    fn clear_commands_are_instant_and_the_rest_go_to_the_model() {
        let parse = |text| parse(text, &apps(), &[]);
        assert_eq!(parse("Scroll down."), Some(Command::Scroll(-SCROLL_STEPS)));
        assert_eq!(parse("please new tab"), Some(Command::Keys(keys("mod+t"))));
        assert_eq!(
            parse("press ctrl+shift+f5"),
            Some(Command::Keys(vec![
                "ctrl".into(),
                "shift".into(),
                "f5".into()
            ]))
        );
        assert_eq!(
            parse("type Hello from Mikuda!"),
            Some(Command::Type("Hello from Mikuda!".into()))
        );
        assert_eq!(
            parse("type \"rock and roll\""),
            Some(Command::Type("rock and roll".into()))
        );
        for (text, target) in [
            ("open chrome", "Chrome"),
            ("Open Notepad", "Microsoft.WindowsNotepad_x!App"),
            ("open youtube", "https://youtube.com"),
            ("go to wikipedia.org", "https://wikipedia.org"),
        ] {
            assert!(
                matches!(parse(text), Some(Command::Open { target: found, .. }) if found == target),
                "{text}"
            );
        }
        for unclear in [
            "open notepad and type hi",
            "open notes.txt",
            "open old tool",
            "scroll down to the comments",
            "type my address",
            "type hello in the search box",
            "press the blue button",
            "copy the address of this tab",
            "what is on my screen",
            "type hi\nrm -rf",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
    }

    fn taskbar() -> Vec<OpenWindow> {
        let window = |id: &str, title: &str, app: &str, minimized, front| OpenWindow {
            id: id.into(),
            title: title.into(),
            app: app.into(),
            minimized,
            front,
        };
        vec![
            window(
                "1",
                "Figma tips - YouTube - Google Chrome",
                "chrome",
                false,
                true,
            ),
            window("2", "Design – Figma", "Figma", true, false),
            window("3", "notes - Notepad", "Notepad", false, false),
        ]
    }

    #[test]
    fn open_windows_are_switched_to_rather_than_started_again() {
        let windows = taskbar();
        let parse = |text| parse(text, &apps(), &windows);
        let act = |action, id: &str, label: &str| {
            Some(Command::Window {
                action,
                id: id.into(),
                label: label.into(),
                already: false,
            })
        };
        for text in [
            "open figma",
            "Can you open the Figma from bottom task bar?",
            "Okay, let's open FEMA.",
            "open the female",
            "switch to figma please",
            "Open F-I-G-M-A.",
        ] {
            assert_eq!(parse(text), act("show_window", "2", "Figma"), "{text}");
        }
        let chrome = parse("open chrome").unwrap();
        assert_eq!(done(&chrome), "Google Chrome is already open.");
        assert_eq!(parse("open notpad"), act("show_window", "3", "Notepad"));
        assert_eq!(
            parse("minimize it"),
            act("minimize_window", "1", "the window")
        );
        assert_eq!(parse("close notepad"), act("close_window", "3", "Notepad"));
        assert_eq!(parse("close notpad"), None);
        assert_eq!(
            parse("minimise everything"),
            Some(Command::Keys(keys("win+d")))
        );
        assert_eq!(
            parse("what is open?"),
            Some(Command::Say("You have Chrome, Figma, Notepad open.".into()))
        );
    }

    #[test]
    fn quitting_closes_every_window_of_the_app() {
        let windows = taskbar();
        assert_eq!(
            parse("quit notepad", &apps(), &windows),
            Some(Command::Quit {
                ids: vec!["3".into()],
                label: "Notepad".into()
            })
        );
        assert_eq!(parse("quit blender", &apps(), &windows), None);
    }

    #[test]
    fn searches_go_straight_to_the_results() {
        let windows = taskbar();
        let found = |text| match parse(text, &apps(), &windows) {
            Some(Command::Open { target, .. }) => target,
            other => format!("{other:?}"),
        };
        for text in [
            "search logo design",
            "Open Chrome and search for logo design.",
            "can you google logo design",
        ] {
            assert_eq!(
                found(text),
                "https://www.google.com/search?q=logo+design",
                "{text}"
            );
        }
        assert_eq!(
            found("search cats & dogs on youtube"),
            "https://www.youtube.com/results?search_query=cats+%26+dogs"
        );
        for unclear in [
            "search this page",
            "search for layers in figma",
            "search my files",
        ] {
            assert_eq!(parse(unclear, &apps(), &windows), None, "{unclear}");
        }
    }
}
