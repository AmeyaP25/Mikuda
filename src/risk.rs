//! What needs a real click on Confirm before it may happen. See
//! `docs/describe/safety.md`, section 7.

use crate::input::Key;

/// Names that make a click or a request risky.
const NAMES: &[&str] = &[
    // Something is lost.
    "delete",
    "erase",
    "remove",
    "trash",
    "reset",
    "format",
    "uninstall",
    // Money is spent.
    "pay",
    "buy",
    "purchase",
    "checkout",
    "order",
    "transfer",
    // Others see it.
    "send",
    "publish",
    "submit",
    "post",
    "reply",
    "share",
    "unsubscribe",
    // Someone gets access.
    "allow",
    "approve",
    "permission",
    "permissions",
    "grant",
    "revoke",
    "sign out",
];

/// Words that make typed text risky.
const COMMANDS: &[&str] = &[
    "del",
    "erase",
    "rm",
    "rmdir",
    "rd",
    "remove-item",
    "unlink",
    "shred",
    "truncate",
    "format",
    "diskpart",
    "dd",
    "mkfs",
    "wipefs",
    "icacls",
    "chmod",
    "chown",
    "chgrp",
    "setfacl",
    "grant",
    "revoke",
    "curl",
    "iwr",
    "iex",
    "invoke-expression",
    "reg",
    "shutdown",
    "taskkill",
];

/// Programs where Enter alone usually sends. By program name, in small letters.
const CHAT_AND_MAIL: &[&str] = &[
    "discord",
    "element",
    "hxoutlook",
    "messenger",
    "ms-teams",
    "olk",
    "outlook",
    "signal",
    "skype",
    "slack",
    "teams",
    "telegram",
    "thunderbird",
    "viber",
    "whatsapp",
    "zoom",
];

/// Chat and mail on the web, or in an app all Store apps share a name with:
/// these are found by the window's title.
const CHAT_AND_MAIL_TITLES: &[&str] = &[
    "discord",
    "gmail",
    "inbox",
    "mail",
    "messenger",
    "outlook",
    "slack",
    "teams",
    "telegram",
    "whatsapp",
];

/// Whole words and phrases, in any case. A hyphen is tried both ways, so that
/// `remove-item` is found and so is "Sign-out".
fn has(text: &str, list: &[&str]) -> bool {
    let lower = text.to_lowercase();
    [true, false].into_iter().any(|keep_hyphen| {
        let words: Vec<&str> = lower
            .split(|c: char| !(c.is_alphanumeric() || (keep_hyphen && c == '-')))
            .map(|word| word.trim_matches('-'))
            .filter(|word| !word.is_empty())
            .collect();
        let line = format!(" {} ", words.join(" "));
        list.iter()
            .any(|entry| line.contains(&format!(" {entry} ")))
    })
}

pub fn risky_name(name: &str) -> bool {
    has(name, NAMES)
}

pub fn risky_text(text: &str) -> bool {
    has(text, COMMANDS)
}

/// Whether a web field is for a password, a one-time code or a card, by what
/// the page itself says about it: its type, names and labels.
pub fn secret_field(hints: &str) -> bool {
    const PARTS: &[&str] = &[
        "password",
        "passwd",
        "passphrase",
        "passcode",
        "autocomplete=cc-",
        "one-time-code",
        "cardnumber",
        "creditcard",
        "cvv",
    ];
    const WORDS: &[&str] = &[
        "card number",
        "credit card",
        "debit card",
        "cc-number",
        "cc number",
        "ccnumber",
        "cvc",
        "csc",
        "security code",
        "expiry date",
        "expiration date",
        "pin",
        "otp",
    ];
    let lower = hints.to_lowercase();
    PARTS.iter().any(|part| lower.contains(part)) || has(hints, WORDS)
}

pub fn chat_or_mail(app: &str, title: &str) -> bool {
    CHAT_AND_MAIL.contains(&app.to_lowercase().as_str()) || has(title, CHAT_AND_MAIL_TITLES)
}

pub fn risky_keys(keys: &[Key], in_chat: bool, risky_reason: bool) -> bool {
    let deletes = keys
        .iter()
        .any(|key| matches!(key, Key::Delete | Key::Backspace));
    let enter = keys.contains(&Key::Enter);
    deletes || (enter && (keys.len() > 1 || in_chat || risky_reason))
}

/// Every delete, and moving or renaming many things. Used when file actions
/// arrive in N6.
#[allow(dead_code)]
pub fn risky_files(deletes: bool, changed: usize) -> bool {
    deletes || changed > 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_word_asks_and_look_alikes_do_not() {
        for word in NAMES {
            assert!(
                risky_name(&format!("{} now", word.to_uppercase())),
                "{word}"
            );
        }
        for word in COMMANDS {
            assert!(risky_text(&format!("x && {word} y")), "{word}");
        }
        for name in ["model", "senders", "Payment history", "formatting"] {
            assert!(!risky_name(name), "{name}");
        }
        for text in ["model", "a warm address", "delete is only a word here"] {
            assert!(!risky_text(text), "{text}");
        }
        assert!(risky_name("Sign-out"));
        assert!(risky_text("Remove-Item C:\\x"));
        assert!(risky_text("rm -rf /"));
    }

    #[test]
    fn password_and_card_fields_are_known_and_others_are_not() {
        for hints in [
            "type=password; name=x",
            "type=text; autocomplete=cc-number",
            "type=tel; name=cardNumber",
            "type=text; name=card_number",
            "type=text; label=Card number",
            "type=text; id=login-password-again",
            "type=text; autocomplete=one-time-code",
            "type=text; placeholder=CVC",
            "type=text; label=Enter your PIN",
        ] {
            assert!(secret_field(hints), "{hints}");
        }
        for hints in [
            "type=text; name=q; placeholder=Search",
            "type=text; name=spinner; label=Shopping list",
            "type=text; label=Discard reason",
        ] {
            assert!(!secret_field(hints), "{hints}");
        }
    }

    #[test]
    fn keys_that_ask() {
        use Key::*;
        assert!(risky_keys(&[Delete], false, false));
        assert!(risky_keys(&[Shift, Backspace], false, false));
        assert!(risky_keys(&[Ctrl, Enter], false, false));
        assert!(!risky_keys(&[Enter], false, false));
        assert!(risky_keys(&[Enter], true, false));
        assert!(risky_keys(&[Enter], false, true));
        assert!(!risky_keys(&[Ctrl, Char('l')], true, false));
        assert!(chat_or_mail("Slack", ""));
        assert!(chat_or_mail("chrome", "Inbox (3) - Gmail - Google Chrome"));
        assert!(!chat_or_mail("notepad", "Untitled - Notepad"));
        assert!(risky_files(true, 1) && risky_files(false, 11) && !risky_files(false, 10));
    }
}
