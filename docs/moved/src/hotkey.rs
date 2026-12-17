//! Hold a key to talk. Windows only for now.
//!
//! The key is registered with Windows, so it does not also reach the app in
//! front, and nothing else that is typed is seen.
use tokio::sync::mpsc;

pub const DEFAULT: &str = "ctrl+space";

#[derive(Debug, PartialEq, Eq)]
struct Combo {
    modifiers: u32,
    key: u16,
}

const ALT: u32 = 1;
const CONTROL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

/// One or more of ctrl, alt, shift and win, then space, a letter, a digit or
/// F1 to F12. A key alone would be taken from every other program.
fn parse(text: &str) -> Option<Combo> {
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
    (modifiers != 0).then_some(Combo { modifiers, key })
}

/// Send `true` when the key goes down and `false` when it is let go.
#[cfg(windows)]
pub fn watch(text: &str, out: mpsc::UnboundedSender<bool>) -> Result<(), String> {
    use std::{sync::mpsc::sync_channel, time::Duration};
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, MOD_NOREPEAT, RegisterHotKey},
        WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
    };

    let combo = parse(text).ok_or_else(|| format!("Unknown talk key: {text}"))?;
    let (ready, registered) = sync_channel(1);
    std::thread::Builder::new()
        .name("mikuda-talk-key".into())
        .spawn(move || {
            // The key belongs to the thread that registers it.
            let ok = unsafe {
                RegisterHotKey(
                    std::ptr::null_mut(),
                    1,
                    combo.modifiers | MOD_NOREPEAT,
                    combo.key.into(),
                )
            } != 0;
            let _ = ready.send(ok);
            let mut message = MSG::default();
            while ok && unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
                if message.message != WM_HOTKEY {
                    continue;
                }
                if out.send(true).is_err() {
                    return;
                }
                while unsafe { GetAsyncKeyState(combo.key.into()) } < 0 {
                    std::thread::sleep(Duration::from_millis(15));
                }
                if out.send(false).is_err() {
                    return;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    match registered.recv() {
        Ok(true) => Ok(()),
        _ => Err(format!(
            "Another program is using {text}, so it cannot be held to talk."
        )),
    }
}

#[cfg(not(windows))]
pub fn watch(text: &str, _: mpsc::UnboundedSender<bool>) -> Result<(), String> {
    parse(text);
    Err("Holding a key to talk works on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_keys_need_a_modifier() {
        assert_eq!(
            parse(DEFAULT),
            Some(Combo {
                modifiers: CONTROL,
                key: 0x20
            })
        );
        assert_eq!(
            parse("Ctrl+Shift+F9"),
            Some(Combo {
                modifiers: CONTROL | SHIFT,
                key: 0x78
            })
        );
        for wrong in ["space", "ctrl+", "hyper+a", "ctrl+f13", ""] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
