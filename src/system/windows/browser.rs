//! Chrome, for Background: telling it who helps Mikuda's add-on, and
//! starting it without a window. See `docs/describe/background.md`.

use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::null,
};

use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::{
        Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW},
        Threading::DETACHED_PROCESS,
    },
};

use super::{setup::text_value, wide};

const HELPERS: &str = r"Software\Google\Chrome\NativeMessagingHosts";
const CHROME: &str = r"Google\Chrome\Application\chrome.exe";
/// Where Chrome is installed: for everyone, or for this user.
const PLACES: [&str; 3] = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"];

/// Only for this user, so no administrator is needed.
pub fn add_helper(name: &str, file: &Path) -> Result<(), String> {
    let key = format!(r"{HELPERS}\{name}");
    let path = file.display().to_string();
    if text_value(&key, "").as_deref() == Some(&path) {
        return Ok(());
    }
    let value = wide(&path);
    // SAFETY: a zero-ended string with its size in bytes; no name means the
    // key's own value.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(&key).as_ptr(),
            null(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if set == ERROR_SUCCESS {
        Ok(())
    } else {
        Err("Windows did not let me tell Chrome about the add-on.".into())
    }
}

pub fn start() -> Result<(), String> {
    let chrome = PLACES
        .iter()
        .filter_map(|root| Some(PathBuf::from(std::env::var_os(root)?).join(CHROME)))
        .find(|path| path.is_file())
        .ok_or("Chrome is not installed.")?;
    Command::new(chrome)
        .arg("--no-startup-window")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Chrome did not start.".into())
}
