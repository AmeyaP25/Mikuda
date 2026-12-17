//! The one boundary for everything that depends on the system.
//!
//! The rest of Mikuda asks through [`System`] and never checks which system it
//! is on. Screen, input, windows and the watchers are added to the trait in the
//! phase that builds them.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux::Linux as Current;
#[cfg(target_os = "macos")]
use mac::Mac as Current;
#[cfg(windows)]
use windows::Windows as Current;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
compile_error!("Mikuda is made for Windows, Mac and Linux only");

pub trait System {
    fn name(&self) -> &'static str;

    /// What is possible here, right now.
    fn abilities(&self) -> Abilities;
}

/// Everything is "no" until it is built and tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abilities {
    pub see: bool,
    pub control: bool,
    /// Notice the user's own mouse and keys. Without this, never control.
    pub watch_user: bool,
}

impl Abilities {
    pub const NONE: Self = Self {
        see: false,
        control: false,
        watch_user: false,
    };

    /// Whether Mikuda may move the mouse or type.
    pub fn may_act(self) -> bool {
        self.see && self.control && self.watch_user
    }

    pub fn in_words(self) -> &'static str {
        if self.may_act() {
            "It can see and control the screen."
        } else if self.see {
            "It can see the screen but cannot control it."
        } else {
            "It cannot see or control the screen yet."
        }
    }
}

/// The system this program was built for.
pub fn current() -> &'static dyn System {
    &Current
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    fn never_acts_without_watching_the_user() {
        let blind = Abilities {
            see: true,
            control: true,
            watch_user: false,
        };
        assert!(!blind.may_act());
    }

    #[test]
    fn only_this_folder_asks_which_system_it_is() {
        fn look(folder: &Path, found: &mut Vec<String>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().unwrap() != "system" {
                        look(&path, found);
                    }
                    continue;
                }
                let code = fs::read_to_string(&path).unwrap();
                let asks = ["cfg(windows", "cfg(unix", "target_os", "target_family"];
                if asks.iter().any(|ask| code.contains(ask)) {
                    found.push(path.display().to_string());
                }
            }
        }

        let mut found = Vec::new();
        look(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.is_empty(), "move this behind src/system: {found:?}");
    }
}
