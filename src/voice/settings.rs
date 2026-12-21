//! What the user chose about voice, kept in a small file.

use crate::{settings as saved, system::System};

const ALT: u32 = 1;
const CONTROL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

/// The key to hold while talking. The numbers are the ones Windows uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Linux has no talk key yet.
pub struct TalkKey {
    pub modifiers: u32,
    pub key: u16,
}

impl TalkKey {
    /// One or more of ctrl, alt, shift and win, or a Mac's names for them, then space, a letter, a digit
    /// or F1 to F12. A key alone would be taken from every other program.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop()?.to_ascii_lowercase();
        let mut modifiers = 0;
        for part in parts {
            modifiers |= match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => CONTROL,
                "alt" | "option" => ALT,
                "shift" => SHIFT,
                "win" | "cmd" | "command" => WIN,
                _ => return None,
            };
        }
        let key = match last.as_str() {
            "space" => 0x20,
            key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
                u16::from(key.as_bytes()[0].to_ascii_uppercase())
            }
            key => {
                let number: u16 = key.strip_prefix('f')?.parse().ok()?;
                (1..=12).contains(&number).then_some(0x70 + number - 1)?
            }
        };
        (modifiers != 0).then_some(Self { modifiers, key })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Listen for "Hey Glimpse". The microphone is open all the time then.
    pub wake: bool,
    /// Say the answers aloud.
    pub speak: bool,
    pub boy: bool,
    pub key: String,
}

impl Default for Settings {
    /// The microphone opens by itself only after the user asked for it.
    fn default() -> Self {
        Self {
            wake: false,
            speak: true,
            boy: false,
            key: "ctrl+space".into(),
        }
    }
}

impl Settings {
    /// Change one thing. False if the words mean nothing.
    fn set(&mut self, words: &[&str]) -> bool {
        match words {
            ["wake", on @ ("on" | "off")] => self.wake = *on == "on",
            ["speak", on @ ("on" | "off")] => self.speak = *on == "on",
            [who @ ("girl" | "boy")] => self.boy = *who == "boy",
            ["key", key] if TalkKey::read(key).is_some() => self.key = key.to_ascii_lowercase(),
            _ => return false,
        }
        true
    }

    pub fn saved(system: &dyn System) -> Self {
        let mut settings = Self {
            key: system.usual_talk_key().into(),
            ..Self::default()
        };
        if let Some(wake) = saved::on(system, "wake_word") {
            settings.wake = wake;
        }
        if let Some(speak) = saved::on(system, "speak") {
            settings.speak = speak;
        }
        settings.boy = saved::get(system, "voice").as_deref() == Some("boy");
        if let Some(key) = saved::get(system, "talk_key").filter(|key| TalkKey::read(key).is_some())
        {
            settings.key = key.to_ascii_lowercase();
        }
        settings
    }

    /// The microphone the user chose, by its id. None is the usual one.
    pub fn microphone(system: &dyn System) -> Option<String> {
        saved::get(system, "microphone").filter(|id| !id.is_empty())
    }

    /// Choose one of the system's microphones, or the usual one with "".
    pub fn choose_microphone(system: &dyn System, id: &str) -> Result<(), String> {
        let id = id.trim();
        if !id.is_empty() && !system.microphones().iter().any(|(one, _)| one == id) {
            return Err("That microphone is not here. Plug it in, then choose it again.".into());
        }
        let value = (!id.is_empty()).then(|| id.to_string());
        saved::set(system, &[("microphone", value)])
    }

    pub fn save(&self, system: &dyn System) -> Result<(), String> {
        saved::set(
            system,
            &[
                ("wake_word", Some(self.wake.to_string())),
                ("speak", Some(self.speak.to_string())),
                ("voice", Some(if self.boy { "boy" } else { "girl" }.into())),
                ("talk_key", Some(self.key.clone())),
            ],
        )
    }

    fn in_words(&self, speaks: bool) -> String {
        let wake = if self.wake {
            "\"Hey Glimpse\" is on: the microphone is open while Glimpse runs."
        } else {
            "\"Hey Glimpse\" is off: the microphone opens only when you tap or hold the key."
        };
        format!(
            "{wake}\nTalk key: {}. Tap it and speak, or hold it while you speak.\nAnswers are {}, with the {} voice.\n\
             Your sound never leaves this computer.",
            self.key,
            if self.speak && speaks {
                "spoken"
            } else {
                "only shown"
            },
            if self.boy { "boy" } else { "girl" },
        )
    }
}

/// `mikuda voice`: show how it is set, or change one thing.
pub fn choose(system: &dyn System, words: &[&str]) -> Result<String, String> {
    const USE: &str = "mikuda voice [wake on|off | speak on|off | girl | boy | key ctrl+space]";
    let mut settings = Settings::saved(system);
    if words.is_empty() {
        let missing = match super::missing(system) {
            Some(why) => format!("\n{why}"),
            None => String::new(),
        };
        return Ok(format!(
            "{}\n{}{missing}\nUse: {USE}",
            settings.in_words(system.speaks()),
            super::who::in_words(system)
        ));
    }
    if !settings.set(words) {
        return Err(format!("Use: {USE}"));
    }
    settings.save(system)?;
    Ok(format!(
        "{}\nIt counts from the next time Glimpse starts.",
        settings.in_words(system.speaks())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_keys_need_a_modifier() {
        let key = |modifiers, key| Some(TalkKey { modifiers, key });
        assert_eq!(TalkKey::read(&Settings::default().key), key(CONTROL, 0x20));
        assert_eq!(TalkKey::read("Ctrl+Shift+F9"), key(CONTROL | SHIFT, 0x78));
        for wrong in ["space", "ctrl+", "hyper+a", "ctrl+f13", ""] {
            assert_eq!(TalkKey::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_microphone_stays_closed_until_the_user_asks() {
        assert!(!Settings::default().wake);
        let desk = crate::pretend::Pretend::new();
        assert!(!Settings::saved(&desk).wake);
    }

    #[test]
    fn choices_are_read_back_as_written() {
        let mut settings = Settings::default();
        for words in [
            &["wake", "on"][..],
            &["speak", "off"],
            &["boy"],
            &["key", "Alt+M"],
        ] {
            assert!(settings.set(words), "{words:?}");
        }
        assert!(!settings.set(&["key", "m"]));
        let dir = tempfile::tempdir().unwrap();
        let desk = crate::pretend::Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        settings.save(&desk).unwrap();
        assert_eq!(Settings::saved(&desk), settings);
        assert_eq!(settings.key, "alt+m");
    }
}
