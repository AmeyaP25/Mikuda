//! Windows. Everything works in real pixels.

mod input;
mod names;
mod open;
mod open_windows;
mod screen;
mod watch;

use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};

use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};

use super::{Abilities, Front, Launch, OpenWindow, System, WindowAction};
use crate::{
    guard::Inbox,
    input::Input,
    screen::{Monitor, Picture},
};

/// Our private mark on everything we send: "MKDA".
const MARK: usize = 0x4D4B_4441;

/// Turn on real pixels for the thread that is about to need them.
fn real_pixels() {
    // SAFETY: changes only the calling thread.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub struct Windows;

impl System for Windows {
    fn name(&self) -> &'static str {
        "Windows"
    }

    /// Stays "no" until it was tried on the real computer.
    fn abilities(&self) -> Abilities {
        Abilities::NONE
    }

    fn now(&self) -> Duration {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        screen::monitors()
    }

    fn capture(&self, monitor: &Monitor) -> Result<Picture, String> {
        screen::capture(monitor)
    }

    fn front(&self) -> Option<Front> {
        screen::front()
    }

    fn pointer(&self) -> (i32, i32) {
        screen::pointer()
    }

    fn send(&self, input: Input) -> Result<(), String> {
        input::send(input)
    }

    fn watch(&self, inbox: Inbox) -> Result<(), String> {
        watch::start(inbox)
    }

    fn watching(&self) -> bool {
        watch::alive()
    }

    fn hands_down(&self) -> bool {
        input::anything_down()
    }

    fn name_at(&self, x: i32, y: i32) -> Option<String> {
        names::at(x, y)
    }

    fn windows(&self) -> Vec<OpenWindow> {
        open_windows::list()
    }

    fn window(&self, action: WindowAction, id: &str) -> bool {
        open_windows::act(action, id)
    }

    fn open(&self, launch: &Launch) -> Result<(), String> {
        open::open(launch)
    }
}
