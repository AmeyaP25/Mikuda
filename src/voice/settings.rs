//! What the user chose about voice, kept in a small file.

use std::fs;

use crate::system::System;

const FILE: &str = "voice.txt";

const ALT: u32 = 1;
const CONTROL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

/// The key to hold while talking. The numbers are the ones Windows uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Mac and Linux have no talk key yet.
pub struct TalkKey {
    pub modifiers: u32,
    pub key: u16,
}

impl TalkKey {
    /// One or more of ctrl, alt, shift and win, then space, a letter, a digit
    /// or F1 to F12. A key alone would be taken from every other program.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop()?.to_ascii_lowercase();
        let mut modifiers = 0;
        for part in parts {
            modifiers |= match part.to_ascii_lowercase().as_str() {
                "ctrl" => CONTROL,
                "alt" => ALT,
                "shift" => SHIFT,
                "win" => WIN,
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
    /// Listen for "Hey Mikuda". The microphone is open all the time then.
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

    fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            settings.set(&line.split_whitespace().collect::<Vec<_>>());
        }
        settings
    }

    fn written(&self) -> String {
        let on = |on| if on { "on" } else { "off" };
        format!(
            "wake {}\nspeak {}\n{}\nkey {}\n",
            on(self.wake),
            on(self.speak),
            if self.boy { "boy" } else { "girl" },
            self.key
        )
    }

    pub fn saved(system: &dyn System) -> Self {
        system
            .data_folder()
            .and_then(|folder| fs::read_to_string(folder.join(FILE)).ok())
            .map(|text| Self::read(&text))
            .unwrap_or_default()
    }

    fn in_words(&self) -> String {
        let wake = if self.wake {
            "\"Hey Mikuda\" is on: the microphone is open while Mikuda runs."
        } else {
            "\"Hey Mikuda\" is off: the microphone opens only while you hold the key."
        };
        format!(
            "{wake}\nTalk key: {}. Hold it, speak, let go.\nAnswers are {}, with the {} voice.\n\
             Your sound never leaves this computer.",
            self.key,
            if self.speak { "spoken" } else { "only shown" },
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
        return Ok(format!("{}{missing}\nUse: {USE}", settings.in_words()));
    }
    if !settings.set(words) {
        return Err(format!("Use: {USE}"));
    }
    const WHY: &str = "I could not remember that choice.";
    let folder = system.data_folder().ok_or(WHY)?;
    fs::create_dir_all(&folder).map_err(|_| WHY)?;
    fs::write(folder.join(FILE), settings.written()).map_err(|_| WHY)?;
    Ok(format!(
        "{}\nIt counts from the next time Mikuda starts.",
        settings.in_words()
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
        assert!(!Settings::read("wake maybe\nnonsense").wake);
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
        assert_eq!(Settings::read(&settings.written()), settings);
        assert_eq!(settings.key, "alt+m");
    }
}
