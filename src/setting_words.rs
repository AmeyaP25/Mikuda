//! Settings changed by words, typed or spoken, with no brain. See
//! `docs/describe/program.md`, section 3.
//!
//! **Words may only make Mikuda safer or more private.** What gives it more
//! reach (private mode off, a cloud brain, using the mouse, the wake word, a
//! new talk key) needs a click in the window: the answer says where, and the
//! window opens that place. Only whole, clear sentences count; anything else
//! goes on as an ordinary request.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    brain::{self, Choice, Showing},
    settings,
    system::System,
    voice::Controls,
    web,
    window::story::{Story, Who},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Use the mouse and keyboard.
    Do,
    Show,
    /// Point at each step; the user does it.
    Guide,
    /// In Mikuda's own Chrome window.
    Background,
    Answer,
}

impl Way {
    fn written(self) -> &'static str {
        match self {
            Self::Do => "do",
            Self::Show => "show",
            Self::Guide => "guide",
            Self::Background => "background",
            Self::Answer => "answer",
        }
    }

    fn read(written: &str) -> Self {
        match written {
            "show" => Self::Show,
            "guide" => Self::Guide,
            "background" => Self::Background,
            "answer" => Self::Answer,
            _ => Self::Do,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Private(bool),
    /// Answers read out loud.
    Speak(bool),
    Wake(bool),
    /// Voice ID: answer only to the user's voice.
    OnlyMe(bool),
    /// Learn the voice, or delete it.
    MyVoice,
    /// The boy voice, or the girl voice.
    Boy(bool),
    Theme(&'static str),
    /// Floating, or the notch at the top of the screen.
    Style(&'static str),
    Startup(bool),
    Way(Way),
    /// The local model.
    Local,
    /// A brain that sends to the cloud, by its title.
    Cloud(&'static str),
    TalkKey,
}

/// Where in the window a click is needed: a part of Settings, `picker` for
/// the brain picker, or `way` for the buttons beside the message box.
pub type Place = &'static str;

impl Change {
    /// Where to click, when words may not do it.
    pub fn needs_click(self) -> Option<(Place, String)> {
        let (place, said) = match self {
            Self::Private(false) => (
                "privacy",
                "Private mode can only be turned off with a click. I opened Privacy in Settings.",
            ),
            Self::Wake(true) => (
                "voice",
                "The wake word keeps the microphone open, so it is turned on with a click. I \
                 opened Voice in Settings.",
            ),
            Self::OnlyMe(false) => (
                "voice",
                "Voice ID can only be turned off with a click. I opened Voice in Settings.",
            ),
            Self::MyVoice => (
                "voice",
                "Your voice is learned and deleted with a click. I opened Voice in Settings.",
            ),
            Self::TalkKey => (
                "voice",
                "A new talk key is chosen with a click. I opened Voice in Settings.",
            ),
            Self::Way(Way::Do) => (
                "way",
                "Letting me use the mouse and keyboard needs a click: press \"Do it\" beside the \
                 message box.",
            ),
            Self::Cloud(title) => {
                return Some((
                    "picker",
                    format!(
                        "{title} sends what is on the screen to the cloud, so it is chosen with \
                         a click. Pick it in the brain list at the top."
                    ),
                ));
            }
            _ => return None,
        };
        Some((place, said.into()))
    }
}

/// Lower case, no punctuation, no polite words around it.
fn plain(text: &str) -> String {
    let text = text.to_lowercase().replace(['\'', '’'], "");
    let text: String = text
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let mut words: Vec<&str> = text.split_whitespace().collect();
    for start in [
        &["hey", "mikuda"][..],
        &["hey", "glimpse"],
        &["glimpse"],
        &["mikuda"],
        &["please"],
        &["can", "you"],
        &["could", "you"],
        &["please"],
    ] {
        if words.starts_with(start) {
            words.drain(..start.len());
        }
    }
    for end in [&["please"][..], &["for", "me"], &["please"]] {
        if words.ends_with(end) {
            words.truncate(words.len() - end.len());
        }
    }
    words.join(" ")
}

/// "x on", "turn on x", "enable x" and the like, for any of the names.
fn switched(words: &str, names: &[&str]) -> Option<bool> {
    for name in names {
        let with_the = format!("the {name}");
        for name in [*name, with_the.as_str()] {
            for (on, ways) in [
                (true, ["on", "enable", "start", "activate"]),
                (false, ["off", "disable", "stop", "deactivate"]),
            ] {
                for way in ways {
                    let said = [
                        format!("{name} {way}"),
                        format!("turn {way} {name}"),
                        format!("turn {name} {way}"),
                        format!("switch {way} {name}"),
                        format!("switch {name} {way}"),
                        format!("{way} {name}"),
                    ];
                    if said.iter().any(|said| said == words) {
                        return Some(on);
                    }
                    if on
                        && (words == format!("use {name}") || words == format!("switch to {name}"))
                    {
                        return Some(true);
                    }
                }
            }
        }
    }
    None
}

/// "use x", "switch to x" and the like.
fn chosen<'a>(words: &'a str, verbs: &[&str]) -> Option<&'a str> {
    verbs.iter().find_map(|verb| {
        let rest = words.strip_prefix(verb)?.strip_prefix(' ')?;
        Some(rest.strip_prefix("the ").unwrap_or(rest))
    })
}

const PRIVATE: [&str; 2] = ["private mode", "privacy mode"];
const SPEAK: [&str; 8] = [
    "spoken replies",
    "spoken answers",
    "voice replies",
    "voice answers",
    "speaking answers",
    "speaking replies",
    "reading answers out loud",
    "your voice",
];
const WAKE: [&str; 4] = ["wake word", "wakeword", "hey glimpse", "hey mikuda"];
const VOICE_ID: [&str; 2] = ["voice id", "voice recognition"];
const STARTUP: [&str; 9] = [
    "start with windows",
    "start with the computer",
    "start with my computer",
    "start with my pc",
    "start with the pc",
    "start with the system",
    "start at startup",
    "start at login",
    "start when i sign in",
];

/// What the words ask to change, if they are a whole, clear settings
/// sentence.
pub fn read(request: &str) -> Option<Change> {
    let words = plain(request);
    let words = words.as_str();
    if words.is_empty() || words.split(' ').count() > 9 {
        return None;
    }
    if let Some(on) = switched(words, &PRIVATE) {
        return Some(Change::Private(on));
    }
    if matches!(
        words,
        "go private" | "be private" | "keep everything on this pc"
    ) {
        return Some(Change::Private(true));
    }
    if let Some(on) = switched(words, &SPEAK) {
        return Some(Change::Speak(on));
    }
    match words {
        "speak answers"
        | "speak your answers"
        | "speak replies"
        | "read answers out loud"
        | "read your answers out loud"
        | "unmute"
        | "unmute yourself"
        | "unmute your voice"
        | "talk out loud" => return Some(Change::Speak(true)),
        "dont speak answers"
        | "dont speak your answers"
        | "dont speak replies"
        | "stop speaking answers"
        | "stop speaking your answers"
        | "stop talking out loud"
        | "stop speaking out loud"
        | "dont talk out loud"
        | "dont read answers out loud"
        | "stop reading answers out loud"
        | "mute yourself"
        | "mute your voice"
        | "answer silently"
        | "answer in text only" => return Some(Change::Speak(false)),
        _ => {}
    }
    if let Some(on) = switched(words, &WAKE) {
        return Some(Change::Wake(on));
    }
    if let Some(on) = switched(words, &VOICE_ID) {
        return Some(Change::OnlyMe(on));
    }
    match words {
        "only answer to me"
        | "answer only to me"
        | "only answer to my voice"
        | "answer only to my voice"
        | "only listen to me"
        | "listen only to me"
        | "only listen to my voice"
        | "listen only to my voice" => return Some(Change::OnlyMe(true)),
        "answer to everyone"
        | "answer to anyone"
        | "answer to other voices"
        | "listen to everyone"
        | "listen to anyone" => return Some(Change::OnlyMe(false)),
        "learn my voice" | "learn my voice again" | "delete my voice" => {
            return Some(Change::MyVoice);
        }
        _ => {}
    }
    let voice = chosen(
        words,
        &["use", "switch to", "change to", "change the voice to"],
    )
    .unwrap_or(words);
    match voice.strip_prefix("a ").unwrap_or(voice) {
        "boy voice" | "male voice" | "mans voice" | "man voice" => return Some(Change::Boy(true)),
        "girl voice" | "female voice" | "womans voice" | "woman voice" => {
            return Some(Change::Boy(false));
        }
        _ => {}
    }
    // Look.
    let look = chosen(words, &["use", "switch to", "change to", "turn on", "go"]).unwrap_or(words);
    match look {
        "dark theme" | "dark mode" | "dark look" => return Some(Change::Theme("dark")),
        "light theme" | "light mode" | "light look" => {
            return Some(Change::Theme("light"));
        }
        "system theme" | "theme of the system" | "system look" | "follow the system theme" => {
            return Some(Change::Theme("system"));
        }
        _ => {}
    }
    match look {
        "notch" | "notch mode" | "notch style" | "the notch" => {
            return Some(Change::Style("notch"));
        }
        "floating" | "floating mode" | "floating style" | "float mode" | "the floating cloud"
        | "floating cloud" => return Some(Change::Style("floating")),
        _ => {}
    }
    match words {
        "go dark" => return Some(Change::Theme("dark")),
        "go light" => return Some(Change::Theme("light")),
        "turn off dark mode" | "dark mode off" | "turn dark mode off" => {
            return Some(Change::Theme("light"));
        }
        "follow the system" | "match the system theme" | "same theme as the system" => {
            return Some(Change::Theme("system"));
        }
        _ => {}
    }
    // Starting with the computer.
    for name in STARTUP {
        if words == name || words == format!("always {name}") {
            return Some(Change::Startup(true));
        }
        let rest = name.strip_prefix("start ").unwrap_or(name);
        if [
            format!("dont {name}"),
            format!("do not {name}"),
            format!("never {name}"),
            format!("stop starting {rest}"),
        ]
        .iter()
        .any(|said| said == words)
        {
            return Some(Change::Startup(false));
        }
        {
            for said in [format!("starting {rest}"), format!("start {rest}")] {
                if let Some(on) = switched(words, &[said.as_str()]) {
                    return Some(Change::Startup(on));
                }
            }
        }
    }
    if words == "stop starting by yourself" {
        return Some(Change::Startup(false));
    }
    // The way of working.
    // "Do it" alone is often an answer to the brain, so it counts only with
    // a verb or "mode".
    let verb = chosen(
        words,
        &["use", "switch to", "go to", "change to", "turn on"],
    );
    let way = verb.unwrap_or(words);
    let moded = way.strip_suffix(" mode");
    let marked = verb.is_some() || moded.is_some();
    match moded.unwrap_or(way) {
        "answer only" | "words only" => return Some(Change::Way(Way::Answer)),
        "show only" => return Some(Change::Way(Way::Show)),
        "guide me" | "guide me through it" | "guide me step by step" => {
            return Some(Change::Way(Way::Guide));
        }
        "guide" if marked => return Some(Change::Way(Way::Guide)),
        "background" | "the background" | "work in the background" if marked => {
            return Some(Change::Way(Way::Background));
        }
        "work in the background" => return Some(Change::Way(Way::Background)),
        "my mouse" | "you can use my mouse" | "take control" => {
            return Some(Change::Way(Way::Do));
        }
        "do it" if marked => return Some(Change::Way(Way::Do)),
        _ => {}
    }
    // The brain. "Switch to Codex" alone switches to its window, so a cloud
    // brain needs the word brain or model, or "use".
    let brain = chosen(
        words,
        &[
            "use",
            "switch to",
            "go back to",
            "change to",
            "change the brain to",
            "set the brain to",
            "switch the brain to",
        ],
    );
    if let Some(brain) = brain {
        let named = brain
            .strip_suffix(" brain")
            .or_else(|| brain.strip_suffix(" model"));
        let bare = named.unwrap_or(brain);
        let named = named.is_some() || words.contains(" brain to ") || words.starts_with("use ");
        match bare {
            "local" | "offline" | "on device" => {
                if named || bare == "local" {
                    return Some(Change::Local);
                }
            }
            "claude code" if named => return Some(Change::Cloud("Claude Code")),
            "codex" if named => return Some(Change::Cloud("Codex")),
            "claude" | "claude api" if named => return Some(Change::Cloud("The Claude API")),
            "gemini" | "gemini live" if named => return Some(Change::Cloud("Gemini Live")),
            "openrouter" | "open router" if named => return Some(Change::Cloud("OpenRouter")),
            "command code" if named => return Some(Change::Cloud("Command Code")),
            "openai" | "open ai" if named => return Some(Change::Cloud("OpenAI")),
            "deepseek" | "deep seek" if named => return Some(Change::Cloud("DeepSeek")),
            "cloud" if named => return Some(Change::Cloud("A cloud brain")),
            _ => {}
        }
    }
    if matches!(words, "go local" | "stay local" | "work offline") {
        return Some(Change::Local);
    }
    // The talk key.
    if [
        "change the talk key",
        "set the talk key",
        "change my talk key",
        "new talk key",
    ]
    .iter()
    .any(|start| words == *start || words.starts_with(&format!("{start} ")))
    {
        return Some(Change::TalkKey);
    }
    None
}

/// What may be changed from here.
pub struct Here<'a> {
    pub system: &'a dyn System,
    pub controls: Option<&'a Controls>,
    pub answer_only: &'a AtomicBool,
    pub showing: &'a Showing,
    pub story: &'a Story,
}

/// What was done, in words, and whether private mode was turned on now.
pub struct Done {
    pub said: String,
    pub private_now: bool,
}

fn said(said: impl Into<String>) -> Done {
    Done {
        said: said.into(),
        private_now: false,
    }
}

fn saved(here: &Here, changes: &[(&str, Option<String>)], words: &str) -> Done {
    match settings::set(here.system, changes) {
        Ok(()) => said(words),
        Err(why) => said(why),
    }
}

/// Do a change that words may make. One that needs a click is not done: the
/// window is asked to open the right place.
pub fn apply(change: Change, here: &Here) -> Done {
    if let Some((place, words)) = change.needs_click() {
        here.story.open(place);
        return said(words);
    }
    let system = here.system;
    match change {
        Change::Private(_) => {
            if settings::private(system) {
                return said("Private mode is already on.");
            }
            let mut done = saved(here, &[("private", Some("on".into()))], "");
            if !done.said.is_empty() {
                return done;
            }
            here.story.add(
                Who::Note,
                "Private mode is on: the screen and voice stay on this PC.",
                None,
            );
            done.private_now = true;
            done.said = match Choice::saved(system) {
                Some(choice) if choice.cloud() => format!(
                    "Private mode is on. {} is a cloud brain, so until you choose the local \
                     model I only do what needs no brain.",
                    choice.title()
                ),
                _ => "Private mode is on. Nothing leaves this PC now.".into(),
            };
            done
        }
        Change::Speak(on) => {
            let now = here.controls.map(|c| c.speak.load(Ordering::Relaxed));
            let now = now
                .or_else(|| settings::on(system, "speak"))
                .unwrap_or(true);
            if now == on {
                return said(if on {
                    "Spoken replies are already on."
                } else {
                    "Spoken replies are already off."
                });
            }
            if let Some(controls) = here.controls {
                controls.speak.store(on, Ordering::Relaxed);
            }
            let word = if on { "on" } else { "off" };
            let mut done = saved(
                here,
                &[("speak", Some(word.into()))],
                if on {
                    "Spoken replies are on."
                } else {
                    "Spoken replies are off. My answers are shown, not spoken."
                },
            );
            if on && here.controls.is_some_and(|c| !c.can_speak) {
                done.said += " I cannot speak here yet, though.";
            }
            done
        }
        Change::Wake(_) => {
            let now = here.controls.map(|c| c.wake.load(Ordering::Relaxed));
            if now.or_else(|| settings::on(system, "wake_word")) != Some(true) {
                return said("The wake word is already off.");
            }
            if let Some(controls) = here.controls {
                controls.wake.store(false, Ordering::Relaxed);
            }
            saved(
                here,
                &[("wake_word", Some("off".into()))],
                "The wake word is off. Hold the talk key to speak.",
            )
        }
        Change::OnlyMe(_) => {
            let Some(controls) = here.controls else {
                return said("Voice is not ready, so I cannot do that.");
            };
            if controls.id.on() {
                return said("I already answer only to your voice.");
            }
            match controls.id.turn(true) {
                Ok(()) => said(
                    "Voice ID is on. Spoken requests work only in your voice, and anyone can \
                     still say stop.",
                ),
                Err(why) => {
                    here.story.open("voice");
                    said(format!("{why} I opened Voice in Settings."))
                }
            }
        }
        Change::Boy(boy) => {
            let who = if boy { "boy" } else { "girl" };
            if settings::get(system, "voice").as_deref().unwrap_or("girl") == who {
                return said(format!("I already use the {who} voice."));
            }
            saved(
                here,
                &[("voice", Some(who.into()))],
                &format!("I will use the {who} voice from the next start."),
            )
        }
        Change::Style(style) => {
            if settings::get(system, "style")
                .as_deref()
                .unwrap_or("floating")
                == style
            {
                return said(format!("I am already in {style} style."));
            }
            saved(
                here,
                &[("style", Some(style.into()))],
                if style == "notch" {
                    "I am in the notch at the top of the screen now."
                } else {
                    "I am floating again. Drag me anywhere."
                },
            )
        }
        Change::Theme(theme) => {
            if settings::get(system, "theme")
                .as_deref()
                .unwrap_or("system")
                == theme
            {
                return said(match theme {
                    "system" => "The look already follows the system.".to_string(),
                    theme => format!("The look is already {theme}."),
                });
            }
            saved(
                here,
                &[("theme", Some(theme.into()))],
                match theme {
                    "dark" => "The look is dark now.",
                    "light" => "The look is light now.",
                    _ => "The look follows the system now.",
                },
            )
        }
        Change::Startup(on) => {
            if system.starts_with_system() == Some(on) {
                return said(if on {
                    "I already start when you sign in."
                } else {
                    "I already do not start by myself."
                });
            }
            match system.start_with_system(on) {
                Ok(()) if on => said("I will start when you sign in."),
                Ok(()) => said("I will not start by myself any more."),
                Err(why) => said(why),
            }
        }
        Change::Way(way) => {
            let now = Way::read(here.showing.way(here.answer_only));
            let words = match way {
                Way::Answer => "answer only: I answer in words and do not use the computer",
                Way::Guide => "guide: I point at each step on the screen, and you do it",
                Way::Show => "show only: I point at what I would do, and do nothing",
                Way::Background => {
                    "background: I work on web pages in my own Chrome window, and your mouse \
                     stays yours"
                }
                Way::Do => "do it: I use the mouse and keyboard while you watch",
            };
            if now == way {
                return said(format!("It is already {words}."));
            }
            if way == Way::Background {
                if !system.abilities().browse {
                    return said(web::setup::NOT_HERE);
                }
                // These ways do less, so words may not leave them for it.
                if now != Way::Do {
                    here.story.open("way");
                    return said(
                        "In the background I click and type in my own Chrome window, so it needs \
                         a click from here: press Background beside the message box.",
                    );
                }
                if !web::setup::asked(system) {
                    here.story.open("background");
                    return said(
                        "Background needs my Chrome add-on first. I opened the steps in Settings.",
                    );
                }
            }
            // Answer only never looks at the screen; showing and guiding do.
            if now == Way::Answer {
                here.story.open("way");
                return said(
                    "Showing and guiding look at your screen, so leaving answer only needs a \
                     click: press the way you want beside the message box.",
                );
            }
            here.showing.choose(here.answer_only, way.written());
            saved(
                here,
                &[("way", Some(way.written().into()))],
                &format!("Now {words}."),
            )
        }
        Change::Local => {
            let all = brain::choices(system);
            let saved_one = Choice::saved(system);
            if let Some(choice @ Choice::Local(_)) = &saved_one
                && all
                    .iter()
                    .any(|(one, problem)| one == choice && problem.is_none())
            {
                return said("I already use the local model.");
            }
            let Some((choice, _)) = all
                .into_iter()
                .find(|(choice, problem)| matches!(choice, Choice::Local(_)) && problem.is_none())
            else {
                return said(
                    "No local model is set up yet, so I cannot switch to one. Get one in \
                     Settings, Dependencies.",
                );
            };
            match choice.save(system) {
                Ok(()) => {
                    here.story
                        .add(Who::Note, &format!("Brain: {}", choice.about()), None);
                    said("I use the local model now. Nothing I see leaves this PC.")
                }
                Err(why) => said(why),
            }
        }
        // Each of these needs a click, and was answered above.
        Change::Cloud(_) | Change::TalkKey | Change::MyVoice => said(""),
    }
}

#[cfg(test)]
mod tests;
