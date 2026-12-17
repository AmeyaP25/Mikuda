//! Every word on the bar, in one place, so it can be translated.

pub const LISTENING: &str = "Listening";
pub const THINKING: &str = "Thinking";
pub const WORKING: &str = "Working";
pub const DONE: &str = "Done";
pub const PAUSED: &str = "Over to you";
pub const STOPPED: &str = "Stopped";
pub const ASKING: &str = "Shall I do this?";
pub const CONFIRM: &str = "Confirm";
pub const CANCEL: &str = "Cancel";
pub const RESUME: &str = "Resume";
pub const EMPTY_BOX: &str = "What can I do for you?";
pub const NO_BRAIN: &str = "No brain yet. It comes in N4.";
pub const NO_KEYBOARD: &str = "I could not take the keyboard.";
pub const STUCK_WINDOW: &str = "My window stopped answering, so I stopped.";

pub fn seconds(left: u64) -> String {
    format!("{left} s")
}
