//! The user's API keys. They come from the environment, as before, or from
//! the system's own safe store: Windows Credential Manager, or the Keychain
//! on a Mac. The environment
//! wins, like every other setting. A key is never shown, logged or sent
//! anywhere but to its own service.

use crate::{brain::messages::Secret, system::System};

/// The longest key taken. Real ones are far shorter.
const LONGEST: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Claude,
    Gemini,
    OpenAi,
    OpenRouter,
    CommandCode,
    DeepSeek,
    /// Hearing and speaking Bangla in the cloud.
    Sarvam,
}

/// Where a key was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Environment,
    Kept,
}

impl Key {
    pub fn read(name: &str) -> Option<Self> {
        match name {
            "claude" => Some(Self::Claude),
            "gemini" => Some(Self::Gemini),
            "openai" => Some(Self::OpenAi),
            "openrouter" => Some(Self::OpenRouter),
            "commandcode" => Some(Self::CommandCode),
            "deepseek" => Some(Self::DeepSeek),
            "sarvam" => Some(Self::Sarvam),
            _ => None,
        }
    }

    pub fn environment(self) -> &'static str {
        match self {
            Self::Claude => "ANTHROPIC_API_KEY",
            Self::Gemini => "GEMINI_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
            Self::OpenRouter => "OPENROUTER_API_KEY",
            Self::CommandCode => "COMMAND_CODE_API_KEY",
            Self::DeepSeek => "DEEPSEEK_API_KEY",
            Self::Sarvam => "SARVAM_API_KEY",
        }
    }

    /// Its name in the safe store, after "Mikuda/".
    fn kept_as(self) -> &'static str {
        match self {
            Self::Claude => "claude-api-key",
            Self::Gemini => "gemini-api-key",
            Self::OpenAi => "openai-api-key",
            Self::OpenRouter => "openrouter-api-key",
            Self::CommandCode => "commandcode-api-key",
            Self::DeepSeek => "deepseek-api-key",
            Self::Sarvam => "sarvam-api-key",
        }
    }

    pub fn in_words(self) -> &'static str {
        match self {
            Self::Claude => "Claude API key",
            Self::Gemini => "Gemini API key",
            Self::OpenAi => "OpenAI key",
            Self::OpenRouter => "OpenRouter key",
            Self::CommandCode => "Command Code key",
            Self::DeepSeek => "DeepSeek key",
            Self::Sarvam => "Sarvam API key",
        }
    }
}

fn from_environment(key: Key) -> Option<Secret> {
    Secret::new(&std::env::var(key.environment()).ok()?)
}

pub fn get(system: &dyn System, key: Key) -> Option<Secret> {
    from_environment(key).or_else(|| Secret::new(&system.secret(key.kept_as())?))
}

pub fn found(system: &dyn System, key: Key) -> Option<Found> {
    if from_environment(key).is_some() {
        Some(Found::Environment)
    } else {
        system
            .secret(key.kept_as())
            .and_then(|text| Secret::new(&text))
            .map(|_| Found::Kept)
    }
}

/// Keep a key in the safe store, or remove it with None.
pub fn keep(system: &dyn System, key: Key, value: Option<&str>) -> Result<(), String> {
    let Some(value) = value.map(str::trim) else {
        return system.keep_secret(key.kept_as(), None);
    };
    if value.len() < 8
        || value.len() > LONGEST
        || value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || !c.is_ascii())
    {
        return Err("That does not look like a key.".into());
    }
    system.keep_secret(key.kept_as(), Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn a_key_is_kept_found_and_removed() {
        let desk = Pretend::new();
        // The test may run where a real key is set.
        if from_environment(Key::Gemini).is_some() {
            return;
        }
        assert_eq!(found(&desk, Key::Gemini), None);
        assert!(keep(&desk, Key::Gemini, Some("short")).is_err());
        assert!(keep(&desk, Key::Gemini, Some("has a space in it")).is_err());
        keep(&desk, Key::Gemini, Some("  AIzaSyTestKey123  ")).unwrap();
        assert_eq!(found(&desk, Key::Gemini), Some(Found::Kept));
        assert_eq!(
            get(&desk, Key::Gemini).unwrap().reveal(),
            "AIzaSyTestKey123"
        );
        assert_eq!(desk.world().secrets[0].0, "gemini-api-key");
        keep(&desk, Key::Gemini, None).unwrap();
        assert_eq!(found(&desk, Key::Gemini), None);
    }

    #[test]
    fn a_key_never_shows_in_debug_text() {
        let desk = Pretend::new();
        if from_environment(Key::Claude).is_some() {
            return;
        }
        keep(&desk, Key::Claude, Some("sk-ant-secret-words")).unwrap();
        let shown = format!("{:?}", get(&desk, Key::Claude));
        assert!(!shown.contains("secret-words"), "{shown}");
    }
}
