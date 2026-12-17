//! One Mikuda at a time, and a way for a second start to close the first.

use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
};

use super::wide;
use crate::system::CloseAsked;

/// `None` if Mikuda is running already. With `close` that one is told to quit.
pub fn claim(close: bool) -> Option<CloseAsked> {
    claim_named("Local\\MikudaApp", close)
}

fn claim_named(name: &str, close: bool) -> Option<CloseAsked> {
    let name = wide(name);
    // SAFETY: the name ends in zero and the other arguments are plain.
    let event = unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if event.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if close {
                SetEvent(event);
            }
            CloseHandle(event);
            return None;
        }
        event as usize
    };
    // The handle is never closed: its life is what marks Mikuda as running.
    Some(Box::new(move || {
        // SAFETY: the handle is live, and this does not wait.
        unsafe { WaitForSingleObject(event as _, 0) == WAIT_OBJECT_0 }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_is_refused_and_can_close_the_first() {
        let name = format!("Local\\MikudaTest{}", std::process::id());
        let asked = claim_named(&name, false).unwrap();
        assert!(!asked());
        assert!(claim_named(&name, false).is_none());
        assert!(!asked());
        assert!(claim_named(&name, true).is_none());
        assert!(asked());
        assert!(!asked(), "told once");
    }
}
