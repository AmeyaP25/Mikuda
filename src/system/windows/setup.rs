//! What the first setup needs from Windows: keys kept in Windows Credential
//! Manager, starting with Windows, and whether the microphone is allowed.
//! See `docs/describe/look.md`, section 8.

use std::{
    env,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    },
    System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

use super::wide;

/// Every key Mikuda keeps is named with this first, so it is easy to find
/// and remove in Credential Manager.
const PREFIX: &str = "Mikuda/";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Mikuda";
const CONSENT: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// The longest key kept. Real ones are far shorter.
const LONGEST: usize = 512;

pub fn secret(name: &str) -> Option<String> {
    let target = wide(&format!("{PREFIX}{name}"));
    let mut found: *mut CREDENTIALW = null_mut();
    // SAFETY: the name ends with a zero; Windows gives back its own memory,
    // freed below.
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0
        || found.is_null()
    {
        return None;
    }
    // SAFETY: Windows filled the record; the blob has the size it says.
    let text = unsafe {
        let record = &*found;
        let size = record.CredentialBlobSize as usize;
        let bytes = if record.CredentialBlob.is_null() || size > LONGEST {
            Vec::new()
        } else {
            std::slice::from_raw_parts(record.CredentialBlob, size).to_vec()
        };
        CredFree(found.cast());
        bytes
    };
    String::from_utf8(text).ok().filter(|text| !text.is_empty())
}

pub fn keep_secret(name: &str, value: Option<&str>) -> Result<(), String> {
    let target = wide(&format!("{PREFIX}{name}"));
    let Some(value) = value else {
        // SAFETY: the name ends with a zero.
        let gone = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0;
        return if gone || secret(name).is_none() {
            Ok(())
        } else {
            Err("Windows did not let me remove the key.".into())
        };
    };
    if value.is_empty() || value.len() > LONGEST {
        return Err("That does not look like a key.".into());
    }
    let mut blob = value.as_bytes().to_vec();
    let mut target = target;
    let mut user = wide("Mikuda");
    let record = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: user.as_mut_ptr(),
        ..Default::default()
    };
    // SAFETY: every pointer in the record lives until the call returns.
    let kept = unsafe { CredWriteW(&record, 0) } != 0;
    blob.fill(0);
    if kept {
        Ok(())
    } else {
        Err("Windows did not let me keep the key.".into())
    }
}

pub(super) fn text_value(key: &str, name: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: a string read into a buffer of the size given.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// What starts Mikuda when the user signs in.
fn run_line() -> Option<String> {
    let program = env::current_exe().ok()?;
    // With no terminal window, as run.bat does.
    Some(format!(
        "conhost.exe --headless \"{}\" app",
        program.display()
    ))
}

/// Whether Windows starts this very program when the user signs in.
pub fn starts_with_windows() -> bool {
    text_value(RUN, RUN_NAME).is_some_and(|line| Some(line) == run_line())
}

/// Only for this user, so no administrator is needed.
pub fn start_with_windows(on: bool) -> Result<(), String> {
    if !on {
        // SAFETY: both names end with a zero.
        unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(RUN_NAME).as_ptr(),
            )
        };
        return if text_value(RUN, RUN_NAME).is_none() {
            Ok(())
        } else {
            Err("Windows did not let me turn that off.".into())
        };
    }
    let line = wide(&run_line().ok_or("I cannot tell where I am installed.")?);
    // SAFETY: a zero-ended string with its size in bytes.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(RUN_NAME).as_ptr(),
            REG_SZ,
            line.as_ptr().cast(),
            (line.len() * 2) as u32,
        )
    };
    if set == ERROR_SUCCESS {
        Ok(())
    } else {
        Err("Windows did not let me start with it.".into())
    }
}

/// Whether Windows lets desktop programs use the microphone: both the switch
/// for all apps and the one for desktop apps must not say "Deny".
pub fn microphone_allowed() -> Option<bool> {
    let all = text_value(CONSENT, "Value")?;
    let desktop = text_value(&format!(r"{CONSENT}\NonPackaged"), "Value");
    Some(
        !all.eq_ignore_ascii_case("deny")
            && !desktop.is_some_and(|v| v.eq_ignore_ascii_case("deny")),
    )
}

/// The microphone page of Windows Settings.
pub fn open_microphone_settings() -> Result<(), String> {
    let page = wide("ms-settings:privacy-microphone");
    // SAFETY: zero-ended strings; nothing runs but the Settings page.
    let done = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            page.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if done as usize > 32 {
        Ok(())
    } else {
        Err("Windows Settings did not open.".into())
    }
}
