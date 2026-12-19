//! Finding and opening apps and websites. Nothing goes through a shell.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

use super::app_window;
use crate::system::Launch;

/// Names people say, and what the app is called here.
const ALSO: [(&str, &str); 3] = [
    ("settings", "System Settings"),
    ("file explorer", "Finder"),
    ("finder", "Finder"),
];

/// Apps in the usual folders, by their name in small letters.
pub fn list() -> Vec<(String, Launch)> {
    let mut found = Vec::new();
    for folder in ["/Applications", "/System/Applications"] {
        collect(Path::new(folder), 0, &mut found);
    }
    if let Some(home) = std::env::home_dir() {
        collect(&home.join("Applications"), 0, &mut found);
    }
    for (said, name) in ALSO {
        found.push((said.into(), Launch::App(name.into())));
    }
    found
}

fn collect(folder: &Path, depth: u8, found: &mut Vec<(String, Launch)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_some_and(|end| end == "app") {
            let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };
            let launch = Launch::App(name.into());
            if launch.check().is_ok() {
                found.push((name.to_lowercase(), launch));
            }
        } else if depth < 1 && path.is_dir() && !path.is_symlink() {
            // Adobe's apps are each in a folder of their own.
            collect(&path, depth + 1, found);
        }
    }
}

/// The browser that opens websites here.
fn browser_for(address: &str) -> Option<PathBuf> {
    let url = NSURL::URLWithString(&NSString::from_str(address))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url)?;
    Some(PathBuf::from(app.path()?.to_string()))
}

/// The words for `open`. `ours` is the browser app Mikuda's own window runs
/// in: macOS would hand it the user's page, or only bring it to the front, so
/// the user's own one is started beside it.
fn words(launch: &Launch, browser: Option<&Path>, ours: Option<&Path>) -> Vec<String> {
    let text = |words: &[&str]| words.iter().map(|word| (*word).to_string()).collect();
    match launch {
        Launch::Website(address) => match ours {
            Some(ours) if browser == Some(ours) => {
                text(&["-n", "-a", &ours.to_string_lossy(), "--args", address])
            }
            _ => text(&[address]),
        },
        Launch::App(name) | Launch::Entry(name) => {
            let same = ours
                .and_then(Path::file_stem)
                .is_some_and(|ours| ours.eq_ignore_ascii_case(name.as_str()));
            if same {
                text(&["-n", "-a", name])
            } else {
                text(&["-a", name])
            }
        }
    }
}

pub fn open(launch: &Launch) -> Result<(), String> {
    launch.check()?;
    let ours = app_window::ours().map(|(_, app)| app);
    let browser = match launch {
        Launch::Website(address) if ours.is_some() => browser_for(address),
        _ => None,
    };
    let opened = Command::new("/usr/bin/open")
        .args(words(launch, browser.as_deref(), ours.as_deref()))
        .status();
    match opened {
        Ok(status) if status.success() => Ok(()),
        _ => Err(format!("I could not open \"{}\".", launch.target())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_own_browser_opens_not_mikudas_window() {
        let chrome = Path::new("/Applications/Google Chrome.app");
        let safari = Path::new("/Applications/Safari.app");
        let site = Launch::Website("https://example.com".into());
        let app = Launch::App("Google Chrome".into());
        assert_eq!(words(&site, None, None), ["https://example.com"]);
        assert_eq!(
            words(&site, Some(safari), Some(chrome)),
            ["https://example.com"]
        );
        assert_eq!(
            words(&site, Some(chrome), Some(chrome)),
            [
                "-n",
                "-a",
                "/Applications/Google Chrome.app",
                "--args",
                "https://example.com"
            ]
        );
        assert_eq!(
            words(&app, None, Some(chrome)),
            ["-n", "-a", "Google Chrome"]
        );
        assert_eq!(words(&app, None, None), ["-a", "Google Chrome"]);
    }

    #[test]
    fn apps_are_found_also_one_folder_down() {
        let dir = tempfile::tempdir().unwrap();
        for app in ["Figma.app", "Adobe/Photoshop.app", "a/b/Deep.app"] {
            fs::create_dir_all(dir.path().join(app)).unwrap();
        }
        let mut found = Vec::new();
        collect(dir.path(), 0, &mut found);
        let mut names: Vec<_> = found.into_iter().map(|(name, _)| name).collect();
        names.sort();
        assert_eq!(names, ["figma", "photoshop"]);
    }
}
