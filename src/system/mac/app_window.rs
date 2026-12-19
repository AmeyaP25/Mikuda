//! The app window: Chrome or Edge without an address bar, with a profile of
//! its own, so nothing from the user's browser can look into it. Without
//! either, the user's own browser.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::Mac;
use crate::system::System;

const BROWSERS: [&str; 2] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
];

/// Always a browser window: false.
pub fn open(first: &str) -> Result<bool, String> {
    let own = BROWSERS
        .iter()
        .map(PathBuf::from)
        .find(|file| file.is_file());
    match own {
        Some(browser) => app(&browser, first)?,
        None => {
            let opened = Command::new("/usr/bin/open")
                .arg(first)
                .status()
                .is_ok_and(|status| status.success());
            if !opened {
                return Err("No browser opened my window.".into());
            }
        }
    }
    Ok(false)
}

fn app(browser: &Path, address: &str) -> Result<(), String> {
    let profile = Mac
        .big_folder()
        .ok_or("I have no place for my window's files.")?
        .join("window");
    Command::new(browser)
        .arg(format!("--app={address}"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--hide-crash-restore-bubble",
            "--disable-extensions",
            "--disable-sync",
            "--disable-background-networking",
            // It must go on asking while it is behind other windows.
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
            "--window-size=1080,760",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The browser did not start, so I have no window.")?;
    Ok(())
}
