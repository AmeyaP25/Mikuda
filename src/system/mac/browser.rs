//! Chrome, for Background: telling it who helps Mikuda's add-on, and
//! starting it without a window. See `docs/describe/background.md`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Chrome reads its helpers from here, for this user only.
const HELPERS: &str = "Library/Application Support/Google/Chrome/NativeMessagingHosts";
const CHROME: &str = "Google Chrome.app";

fn helper_file(home: &Path, name: &str) -> PathBuf {
    home.join(HELPERS).join(format!("{name}.json"))
}

/// Chrome wants the file in its own folder, so it is copied there.
pub fn add_helper(name: &str, file: &Path) -> Result<(), String> {
    const WHY: &str = "macOS did not let me tell Chrome about the add-on.";
    let home = std::env::home_dir().ok_or(WHY)?;
    let text = fs::read_to_string(file).map_err(|_| WHY)?;
    let target = helper_file(&home, name);
    if fs::read_to_string(&target).is_ok_and(|kept| kept == text) {
        return Ok(());
    }
    crate::settings::write_safely(&target, &text).map_err(|_| WHY.into())
}

fn chrome() -> Option<PathBuf> {
    let mut places = vec![PathBuf::from("/Applications")];
    places.extend(std::env::home_dir().map(|home| home.join("Applications")));
    places
        .into_iter()
        .map(|folder| folder.join(CHROME))
        .find(|app| app.is_dir())
}

/// The words for `open`. `-n` because Mikuda's own window is a Chrome too:
/// without it macOS would only wake that one. When the user's Chrome runs
/// already, the new one hands over to it and ends.
fn words(chrome: &Path) -> Vec<String> {
    ["-n", "-g", "-j", "-a"]
        .iter()
        .map(|word| (*word).to_string())
        .chain([
            chrome.to_string_lossy().into_owned(),
            "--args".into(),
            "--no-startup-window".into(),
        ])
        .collect()
}

pub fn start() -> Result<(), String> {
    let chrome = chrome().ok_or("Chrome is not installed.")?;
    let started = Command::new("/usr/bin/open")
        .args(words(&chrome))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match started {
        Ok(status) if status.success() => Ok(()),
        _ => Err("Chrome did not start.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_goes_where_chrome_looks() {
        assert_eq!(
            helper_file(Path::new("/Users/a"), "com.mikuda.background"),
            Path::new(
                "/Users/a/Library/Application Support/Google/Chrome/NativeMessagingHosts/\
                 com.mikuda.background.json"
            )
        );
    }

    #[test]
    fn chrome_starts_hidden_beside_mikudas_window() {
        assert_eq!(
            words(Path::new("/Applications/Google Chrome.app")),
            [
                "-n",
                "-g",
                "-j",
                "-a",
                "/Applications/Google Chrome.app",
                "--args",
                "--no-startup-window"
            ]
        );
    }
}
