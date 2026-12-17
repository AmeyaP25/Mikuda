//! The app window: Microsoft Edge without an address bar, with a profile of its
//! own, so nothing from the user's browser can look into it.

use std::{
    env,
    path::PathBuf,
    process::{Command, Stdio},
};

use super::{Windows, job, screen};
use crate::system::System;

fn edge() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|root| PathBuf::from(root).join(r"Microsoft\Edge\Application\msedge.exe"))
        .find(|file| file.is_file())
}

pub fn open(address: &str) -> Result<(), String> {
    let edge = edge().ok_or("My window needs Microsoft Edge, which I did not find.")?;
    let profile = Windows
        .big_folder()
        .ok_or("I have no place for my window's files.")?
        .join("window");
    let mut command = Command::new(edge);
    command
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
        .stderr(Stdio::null());
    // On the second monitor if there is one. The main one starts at 0, 0.
    let second = screen::monitors()
        .unwrap_or_default()
        .into_iter()
        .find(|monitor| !monitor.area.contains(0, 0));
    if let Some(monitor) = second {
        let (x, y) = (monitor.area.x + 60, monitor.area.y + 60);
        command.arg(format!("--window-position={x},{y}"));
    }
    let child = command
        .spawn()
        .map_err(|_| "Microsoft Edge did not start, so I have no window.")?;
    // It ends with Mikuda.
    job::add(&child);
    Ok(())
}
