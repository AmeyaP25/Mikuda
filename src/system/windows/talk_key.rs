//! Hold a key to talk.
//!
//! The key is registered with Windows, so it does not also reach the app in
//! front, and nothing else that is typed is seen.

use std::{
    sync::mpsc::{Sender, sync_channel},
    thread,
    time::Duration,
};

use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{GetAsyncKeyState, MOD_NOREPEAT, RegisterHotKey},
    WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
};

use crate::voice::settings::TalkKey;

pub fn watch(key: TalkKey, out: Sender<bool>) -> Result<(), String> {
    let (ready, registered) = sync_channel(1);
    thread::Builder::new()
        .name("mikuda-talk-key".into())
        .spawn(move || {
            // The key belongs to the thread that registers it.
            // SAFETY: no window and no pointers are passed.
            let ok = unsafe {
                RegisterHotKey(
                    std::ptr::null_mut(),
                    1,
                    key.modifiers | MOD_NOREPEAT,
                    key.key.into(),
                )
            } != 0;
            let _ = ready.send(ok);
            let mut message = MSG::default();
            // SAFETY: the message is owned and lives through the call.
            while ok && unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
                if message.message != WM_HOTKEY {
                    continue;
                }
                if out.send(true).is_err() {
                    return;
                }
                // SAFETY: only reads whether this one key is down.
                while unsafe { GetAsyncKeyState(key.key.into()) } < 0 {
                    thread::sleep(Duration::from_millis(15));
                }
                if out.send(false).is_err() {
                    return;
                }
            }
        })
        .map_err(|_| "The talk key could not be watched.")?;
    match registered.recv() {
        Ok(true) => Ok(()),
        _ => Err("Another program is using the talk key.".into()),
    }
}
