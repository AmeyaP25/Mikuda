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

const NOT_BUILT: &str = "That is not built on Mac yet.";

pub struct Mac;

impl System for Mac {
    fn guarded_folders(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = [
            "/System",
            "/Library",
            "/Applications",
            "/usr",
            "/bin",
            "/sbin",
            "/etc",
            "/private",
            "/var",
            "/opt",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        all.extend(std::env::home_dir().map(|home| home.join("Library")));
        all
    }

    fn name(&self) -> &'static str {
        "Mac"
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
