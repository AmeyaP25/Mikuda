//! Taking named files out of an archive with Windows' own `tar.exe`, which
//! reads .zip and .tar.bz2.

use std::{
    env,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub fn unpack(archive: &Path, names: &[String], into: &Path) -> Result<(), String> {
    let home = env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    // Never one from the search path.
    let tar = PathBuf::from(home).join(r"System32\tar.exe");
    if !tar.is_file() {
        return Err("This Windows is too old to unpack the files. Update Windows first.".into());
    }
    let done = Command::new(tar)
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .args(names)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if done.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err("I could not unpack the files. Is the disk full?".into())
    }
}
