//! Every word on the bar, in one place, so it can be translated.

pub const LISTENING: &str = "Listening";
pub const THINKING: &str = "Thinking";
pub const WORKING: &str = "Working";
pub const CHANGING: &str = "Changing course after this step…";
pub const DONE: &str = "Done";
/// In Background, before a site is open.
pub const BEHIND: &str = "My Chrome window";
pub const JOB: &str = "1 job running";
pub const PAUSED: &str = "Over to you";
pub const STOPPED: &str = "Stopped";
pub const ASKING: &str = "Shall I do this?";
pub const CONFIRM: &str = "Confirm";
pub const CANCEL: &str = "Cancel";
pub const RESUME: &str = "Resume";
pub const EMPTY_BOX: &str = "What can I do for you?";
pub const ONLY_A_TEST: &str = "This is only a test. Use \"start\" to get an answer.";
pub const NO_KEYBOARD: &str = "I could not take the keyboard.";
pub const STUCK_WINDOW: &str = "My window stopped answering, so I stopped.";

pub fn seconds(left: u64) -> String {
    format!("{left} s")
}

pub const HEARD_NOTHING: &str = "I did not hear any words.";
pub const NO_MICROPHONE: &str = "I cannot hear your microphone.";
pub const NO_EARS: &str = "My ears stopped working. Try again.";
pub const NO_VOICE: &str = "I lost my voice, so I only write.";
/// Voice ID.
pub const ONLY_MINE: &str = "I only answer to my user's voice.";
pub const NOT_SURE: &str = "I'm not sure that was you. Say it again, or hold the talk key.";
pub const CANNOT_CHECK: &str = "I cannot check whose voice that is. Hold the talk key, or type.";
pub const NO_KEY: &str = "Another program is using the talk key.";
