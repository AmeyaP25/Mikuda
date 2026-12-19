//! Mouse and keys through X11's test extension (XTest). Its events come from
//! XTest's own devices, which is how the watcher tells them from a real hand.
//!
//! X11 sends keys, not letters. A letter the keyboard does not have is put on
//! a spare key for a moment, as `docs/describe/linux.md` section 2 says.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use x11rb::{
    connection::Connection,
    protocol::{
        xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT},
        xtest::ConnectionExt as _,
    },
};

use super::{
    watch,
    xorg::{self, KeyMap, NO_SYMBOL, Xorg},
};
use crate::input::{Button, Input, Key};

const BUTTON_PRESS: u8 = 4;
const BUTTON_RELEASE: u8 = 5;
const MOTION: u8 = 6;
/// Apps need this long to notice that a key makes something new.
const NOTICE: Duration = Duration::from_millis(34);

const SHIFT: u32 = 0xffe1;

/// The keyboard map, read again when a key is not found.
static MAP: Mutex<Option<KeyMap>> = Mutex::new(None);

fn map() -> MutexGuard<'static, Option<KeyMap>> {
    MAP.lock().unwrap_or_else(|e| e.into_inner())
}

fn no_server() -> String {
    "The X11 server did not take the input.".into()
}

/// X11's symbol for a key.
pub fn symbol(key: Key) -> u32 {
    match key {
        Key::Ctrl => 0xffe3,
        Key::RightCtrl => 0xffe4,
        Key::Alt => 0xffe9,
        Key::RightAlt => 0xffea,
        Key::Shift => SHIFT,
        Key::Win => 0xffeb,
        Key::Enter => 0xff0d,
        Key::Tab => 0xff09,
        Key::Space => 0x20,
        Key::Esc => 0xff1b,
        Key::Backspace => 0xff08,
        Key::Delete => 0xffff,
        Key::Insert => 0xff63,
        Key::Home => 0xff50,
        Key::End => 0xff57,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::Up => 0xff52,
        Key::Down => 0xff54,
        Key::Left => 0xff51,
        Key::Right => 0xff53,
        Key::CapsLock => 0xffe5,
        Key::PrintScreen => 0xff61,
        Key::F(n) => 0xffbd + u32::from(n.clamp(1, 35)),
        Key::Char(letter) => letter_symbol(letter),
    }
}

/// X11's symbol for a letter in any language.
pub fn letter_symbol(letter: char) -> u32 {
    match letter {
        '\n' | '\r' => 0xff0d,
        '\t' => 0xff09,
        ' '..='~' | '\u{a0}'..='\u{ff}' => letter as u32,
        _ => 0x0100_0000 + letter as u32,
    }
}

fn fake(x: &Xorg, kind: u8, detail: u8, at: (i16, i16)) -> Result<(), String> {
    watch::expect_ours();
    if kind != MOTION {
        watch::expect_seen();
    }
    x.conn
        .xtest_fake_input(kind, detail, 0, x.root, at.0, at.1, 0)
        .map_err(|_| no_server())?;
    Ok(())
}

fn press(x: &Xorg, key: u8, down: bool) -> Result<(), String> {
    let kind = if down {
        KEY_PRESS_EVENT
    } else {
        KEY_RELEASE_EVENT
    };
    fake(x, kind, key, (0, 0))
}

/// The key for a symbol, reading the map again once if it is not there.
fn find(x: &Xorg, symbol: u32) -> Result<Option<(u8, bool)>, String> {
    let mut map = map();
    if let Some(found) = map.as_ref().and_then(|map| map.find(symbol)) {
        return Ok(Some(found));
    }
    let fresh = KeyMap::read(x)?;
    let found = fresh.find(symbol);
    *map = Some(fresh);
    Ok(found)
}

fn shift_key(x: &Xorg) -> Result<u8, String> {
    find(x, SHIFT)?
        .map(|(key, _)| key)
        .ok_or_else(|| "This keyboard has no Shift.".into())
}

/// A key the keyboard has, with Shift around it when needed.
fn tap(x: &Xorg, key: u8, shift: bool) -> Result<(), String> {
    let shift = if shift { Some(shift_key(x)?) } else { None };
    if let Some(shift) = shift {
        press(x, shift, true)?;
    }
    press(x, key, true)?;
    press(x, key, false)?;
    if let Some(shift) = shift {
        press(x, shift, false)?;
    }
    Ok(())
}

/// A letter the keyboard does not have: lent to a spare key, typed, and
/// given back, unless the user changed the keyboard meanwhile.
fn lend(x: &Xorg, symbol: u32) -> Result<(), String> {
    let spare = map()
        .as_ref()
        .and_then(KeyMap::spare)
        .ok_or("Every key of this keyboard is used, so I cannot type that letter.")?;
    let per_key = map().as_ref().map_or(1, |map| map.per_key.max(1));
    let ours = vec![symbol; usize::from(per_key)];
    let change = |symbols: &[u32]| -> Result<(), String> {
        x.conn
            .change_keyboard_mapping(1, spare, per_key, symbols)
            .map_err(|_| no_server())?;
        x.conn.flush().map_err(|_| no_server())
    };
    change(&ours)?;
    std::thread::sleep(NOTICE);
    let typed = press(x, spare, true).and_then(|()| press(x, spare, false));
    // A round trip: the server has handled all of it.
    x.conn
        .get_input_focus()
        .map_err(|_| no_server())?
        .reply()
        .map_err(|_| no_server())?;
    std::thread::sleep(NOTICE);
    // Given back only if it still holds our letter.
    let now = KeyMap::read(x)?;
    // The server may keep it in another shape, so only the letter is compared.
    if now.of(spare).first() == Some(&symbol) {
        change(&vec![NO_SYMBOL; usize::from(per_key)])?;
        std::thread::sleep(NOTICE);
        *map() = Some(KeyMap::read(x)?);
    } else {
        *map() = Some(now);
    }
    typed
}

fn key(x: &Xorg, key: Key, down: bool) -> Result<(), String> {
    let (code, _) =
        find(x, symbol(key))?.ok_or_else(|| "This keyboard has no such key.".to_string())?;
    press(x, code, down)
}

fn button(which: Button) -> u8 {
    match which {
        Button::Left => 1,
        Button::Middle => 2,
        Button::Right => 3,
    }
}

pub fn send(input: Input) -> Result<(), String> {
    let x = xorg::get().ok_or("There is no X11 screen here.")?;
    match input {
        Input::KeyDown(k) => key(x, k, true)?,
        Input::KeyUp(k) => key(x, k, false)?,
        Input::Text(letter) => {
            let symbol = letter_symbol(letter);
            match find(x, symbol)? {
                Some((code, shift)) => tap(x, code, shift)?,
                None => lend(x, symbol)?,
            }
        }
        Input::MoveTo(to_x, to_y) => {
            let at = (
                i16::try_from(to_x).map_err(|_| "That place is off the screen.")?,
                i16::try_from(to_y).map_err(|_| "That place is off the screen.")?,
            );
            fake(x, MOTION, 0, at)?;
        }
        Input::ButtonDown(b) => fake(x, BUTTON_PRESS, button(b), (0, 0))?,
        Input::ButtonUp(b) => fake(x, BUTTON_RELEASE, button(b), (0, 0))?,
        Input::Scroll(steps) => {
            // Buttons 4 and 5 are the wheel, up and down.
            let wheel = if steps > 0 { 4 } else { 5 };
            for _ in 0..steps.unsigned_abs().min(50) {
                fake(x, BUTTON_PRESS, wheel, (0, 0))?;
                fake(x, BUTTON_RELEASE, wheel, (0, 0))?;
            }
        }
    }
    x.conn.flush().map_err(|_| no_server())
}

/// Whether any key or button is down. It does not keep which.
pub fn anything_down() -> bool {
    let Some(x) = xorg::get() else {
        return false;
    };
    let keys = x
        .conn
        .query_keymap()
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .is_some_and(|reply| reply.keys.iter().any(|bits| *bits != 0));
    let buttons = x
        .conn
        .query_pointer(x.root)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        // Buttons 1 to 5.
        .is_some_and(|reply| u16::from(reply.mask) & 0x1f00 != 0);
    keys || buttons
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_any_language_have_a_symbol() {
        assert_eq!(letter_symbol('a'), 0x61);
        assert_eq!(letter_symbol('é'), 0xe9);
        assert_eq!(letter_symbol('\n'), 0xff0d);
        // বাংলা: "ক" is U+0995.
        assert_eq!(letter_symbol('ক'), 0x0100_0995);
        assert_eq!(letter_symbol('😀'), 0x0101_f600);
    }

    #[test]
    fn keys_have_their_symbols() {
        assert_eq!(symbol(Key::Esc), 0xff1b);
        assert_eq!(symbol(Key::F(1)), 0xffbe);
        assert_eq!(symbol(Key::F(12)), 0xffc9);
        assert_eq!(symbol(Key::Char('z')), 0x7a);
    }
}
