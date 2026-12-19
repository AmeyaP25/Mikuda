//! Hold a key to talk.
//!
//! The key is registered with macOS, so it does not also reach the app in
//! front, and nothing else that is typed is seen. It needs no permission.

use std::{
    ffi::c_void,
    ptr,
    sync::{Mutex, mpsc::Sender},
};

use objc2::MainThreadMarker;

use crate::{input::Key, system::mac_keys, voice::settings::TalkKey};

const CLASS: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
const RELEASED: u32 = 6;

#[repr(C)]
struct Kind {
    class: u32,
    kind: u32,
}

#[repr(C)]
struct Id {
    owner: u32,
    number: u32,
}

type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetEventDispatcherTarget() -> *mut c_void;
    fn GetEventKind(event: *mut c_void) -> u32;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        kinds: *const Kind,
        ours: *mut c_void,
        made: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: Id,
        target: *mut c_void,
        options: u32,
        made: *mut *mut c_void,
    ) -> i32;
}

static OUT: Mutex<Option<Sender<bool>>> = Mutex::new(None);

/// The key's place and its modifiers, the way macOS counts them.
fn places(key: TalkKey) -> Option<(u32, u32)> {
    let plain = match key.key {
        0x20 => Key::Space,
        0x70..=0x7B => Key::F((key.key - 0x70 + 1) as u8),
        letter => Key::Char(char::from(u8::try_from(letter).ok()?)),
    };
    let (code, _) = mac_keys::code(plain)?;
    // Alt, Ctrl, Shift and Win here; Option, Control, Shift and Command there.
    let modifiers = [(1, 1 << 11), (2, 1 << 12), (4, 1 << 9), (8, 1 << 8)]
        .into_iter()
        .filter(|(ours, _)| key.modifiers & ours != 0)
        .fold(0, |all, (_, theirs)| all | theirs);
    Some((code.into(), modifiers))
}

unsafe extern "C" fn heard(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    // SAFETY: macOS gives a live event.
    let down = unsafe { GetEventKind(event) } == PRESSED;
    if let Some(out) = &*OUT.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = out.send(down);
    }
    0
}

/// Once, on the program's first thread, where the windows also read events.
pub fn watch(key: TalkKey, out: Sender<bool>) -> Result<(), String> {
    const FAILED: &str = "The talk key could not be watched.";
    MainThreadMarker::new().ok_or(FAILED)?;
    let (code, modifiers) = places(key).ok_or(FAILED)?;
    *OUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
    let kinds = [PRESSED, RELEASED].map(|kind| Kind { class: CLASS, kind });
    let mut made = ptr::null_mut();
    // SAFETY: the handler is a plain function that lives as long as the
    // program; the list is read during the call only.
    let done = unsafe {
        let target = GetEventDispatcherTarget();
        InstallEventHandler(
            target,
            heard,
            kinds.len(),
            kinds.as_ptr(),
            ptr::null_mut(),
            &mut made,
        ) == 0
            && RegisterEventHotKey(
                code,
                modifiers,
                Id {
                    owner: u32::from_be_bytes(*b"MKDA"),
                    number: 1,
                },
                target,
                0,
                &mut made,
            ) == 0
    };
    if done {
        Ok(())
    } else {
        Err("Another program is using the talk key.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_keys_have_their_mac_places() {
        let places = |text| places(TalkKey::read(text).unwrap());
        assert_eq!(places("alt+space"), Some((49, 1 << 11)));
        assert_eq!(places("ctrl+shift+m"), Some((46, 1 << 12 | 1 << 9)));
        assert_eq!(places("win+f1"), Some((122, 1 << 8)));
    }
}
