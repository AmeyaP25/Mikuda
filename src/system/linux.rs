use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use super::{Abilities, Front, Launch, OpenWindow, System, WindowAction};
use crate::{
    guard::Inbox,
    input::Input,
    screen::{Monitor, Picture},
};

const NOT_BUILT: &str = "That is not built on Linux yet.";

pub struct Linux;

impl System for Linux {
    fn guarded_folders(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = [
            "/usr", "/bin", "/sbin", "/lib", "/lib64", "/etc", "/boot", "/proc", "/sys", "/dev",
            "/var", "/opt", "/root", "/snap",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = std::env::home_dir() {
            all.extend([".config", ".local", ".ssh", ".gnupg"].map(|name| home.join(name)));
        }
        all
    }

    fn name(&self) -> &'static str {
        "Linux"
    }

    fn abilities(&self) -> Abilities {
        Abilities::NONE
    }

    fn now(&self) -> Duration {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        Err(NOT_BUILT.into())
    }

    fn capture(&self, _: &Monitor) -> Result<Picture, String> {
        Err(NOT_BUILT.into())
    }

    fn front(&self) -> Option<Front> {
        None
    }

    fn pointer(&self) -> (i32, i32) {
        (0, 0)
    }

    fn send(&self, _: Input) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }

    fn watch(&self, _: Inbox) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }

    fn watching(&self) -> bool {
        false
    }

    fn hands_down(&self) -> bool {
        false
    }

    fn name_at(&self, _: i32, _: i32) -> Option<String> {
        None
    }

    fn windows(&self) -> Vec<OpenWindow> {
        Vec::new()
    }

    fn window(&self, _: WindowAction, _: &str) -> bool {
        false
    }

    fn open(&self, _: &Launch) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
}
