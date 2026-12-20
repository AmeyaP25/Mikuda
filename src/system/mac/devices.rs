//! The microphones there are, and whether another app plays sound. Only
//! questions to macOS's sound system: nothing is opened or heard here.

use std::{ffi::c_void, ptr, ptr::NonNull};

use objc2_core_foundation::{CFRetained, CFString};

#[repr(C)]
struct Address {
    what: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(
        object: u32,
        address: *const Address,
        more_size: u32,
        more: *const c_void,
        size: *mut u32,
    ) -> i32;
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const Address,
        more_size: u32,
        more: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> i32;
}

/// The sound system itself.
const SYSTEM: u32 = 1;
const ANY: &[u8; 4] = b"glob";
const INPUT: &[u8; 4] = b"inpt";
const NUMBER: u32 = size_of::<u32>() as u32;
/// Plays the Mac's own dings, which are not another app's sound.
const DINGS: &str = "systemsoundserverd";

fn address(what: &[u8; 4], scope: &[u8; 4]) -> Address {
    Address {
        what: u32::from_be_bytes(*what),
        scope: u32::from_be_bytes(*scope),
        element: 0,
    }
}

/// How many bytes the answer has.
fn size(object: u32, address: &Address) -> Option<u32> {
    let mut size = 0;
    // SAFETY: the address and the place for the answer live through the call.
    let status =
        unsafe { AudioObjectGetPropertyDataSize(object, address, 0, ptr::null(), &mut size) };
    (status == 0).then_some(size)
}

fn numbers(object: u32, what: &[u8; 4]) -> Vec<u32> {
    let address = address(what, ANY);
    let Some(mut size) = size(object, &address) else {
        return Vec::new();
    };
    let mut all = vec![0_u32; (size / NUMBER) as usize];
    size = all.len() as u32 * NUMBER;
    // SAFETY: the list has room for `size` bytes, and macOS writes no more.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &address,
            0,
            ptr::null(),
            &mut size,
            all.as_mut_ptr().cast(),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    // There may be fewer now than a moment ago.
    all.truncate((size / NUMBER) as usize);
    all
}

fn number(object: u32, what: &[u8; 4]) -> Option<u32> {
    let (mut value, mut size) = (0_u32, NUMBER);
    // SAFETY: the answer is one 32-bit number, and it has room for it.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &address(what, ANY),
            0,
            ptr::null(),
            &mut size,
            ptr::from_mut(&mut value).cast(),
        )
    };
    (status == 0 && size == NUMBER).then_some(value)
}

fn text(object: u32, what: &[u8; 4]) -> Option<String> {
    let mut value: *mut CFString = ptr::null_mut();
    let mut size = size_of::<*mut CFString>() as u32;
    // SAFETY: the answer is one text object, and it has room for it.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &address(what, ANY),
            0,
            ptr::null(),
            &mut size,
            ptr::from_mut(&mut value).cast(),
        )
    };
    let value = NonNull::new(value).filter(|_| status == 0)?;
    // SAFETY: macOS gives this text to the one who asked, who must release it.
    let value = unsafe { CFRetained::from_raw(value) }.to_string();
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The microphones that work now, the usual one first, by id and name.
pub fn microphones() -> Vec<(String, String)> {
    let usual = number(SYSTEM, b"dIn ");
    let mut devices = numbers(SYSTEM, b"dev#");
    devices.sort_by_key(|device| Some(*device) != usual);
    devices
        .into_iter()
        .filter(|device| size(*device, &address(b"stm#", INPUT)).is_some_and(|size| size > 0))
        .filter(|device| number(*device, b"hidn") != Some(1))
        .filter_map(|device| {
            let name = text(device, b"lnam").unwrap_or_else(|| "Microphone".into());
            Some((text(device, b"uid ")?, name))
        })
        .collect()
}

/// Whether an app other than Mikuda has its sound running. Needs macOS 14.2;
/// before it the list is empty.
pub fn others_playing() -> bool {
    let own = std::process::id();
    numbers(SYSTEM, b"prs#").into_iter().any(|process| {
        number(process, b"piro") == Some(1)
            && number(process, b"ppid").is_some_and(|pid| pid != own)
            && !text(process, b"pbid").is_some_and(|id| id.ends_with(DINGS))
    })
}

/// Whether this app, or a part of it, has its sound running.
pub fn plays(app: &str) -> bool {
    numbers(SYSTEM, b"prs#").into_iter().any(|process| {
        number(process, b"piro") == Some(1)
            && text(process, b"pbid").is_some_and(|id| {
                id.strip_prefix(app)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only questions: no microphone is opened.
    #[test]
    fn the_microphones_have_ids_of_their_own() {
        let all = microphones();
        for (at, (id, name)) in all.iter().enumerate() {
            assert!(!id.is_empty() && !name.is_empty());
            assert!(all[..at].iter().all(|(other, _)| other != id));
        }
    }

    /// By hand, with and without a song: `cargo test real_mac_sound -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks about this Mac's real sound"]
    fn the_real_mac_sound_can_be_told() {
        println!("microphones: {}", microphones().len());
        println!("others playing: {}", others_playing());
    }
}
