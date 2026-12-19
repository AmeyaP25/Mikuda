//! The watcher for the user's own mouse and keys: a listen-only event tap on
//! a thread that does nothing else. macOS switches a slow tap off; that is
//! "I cannot see your hands", and Mikuda stops.
//!
//! For keys only "Esc" or "some other key" is kept. Never which key.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use objc2_core_foundation::{CFMachPort, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};

use super::{MARK, Mac, screen::Screens};
use crate::{
    guard::{Event, Hand, Inbox, Whose},
    screen::Rect,
    system::{System, Touch, mac_keys},
};

/// We sent something and saw none of it for this long: the watcher is gone.
const DEAF: Duration = Duration::from_millis(500);

static INBOX: OnceLock<Inbox> = OnceLock::new();
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static UNSEEN: Mutex<Option<Instant>> = Mutex::new(None);
/// macOS switched the tap off.
static OFF: AtomicBool = AtomicBool::new(false);

/// A real hand was seen, and known as one.
static HAND: AtomicBool = AtomicBool::new(false);

/// Where Mikuda's own windows are, in pixels, set by them.
static OURS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());
/// Clicks on Mikuda, for its own windows.
static TOUCHES: Mutex<Vec<Touch>> = Mutex::new(Vec::new());

fn lock<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_ours(places: Vec<Rect>) {
    *lock(&OURS) = places;
}

pub fn touches() -> Vec<Touch> {
    std::mem::take(&mut *lock(&TOUCHES))
}

fn on_mikuda(x: i32, y: i32) -> bool {
    lock(&OURS).iter().any(|rect| rect.contains(x, y))
}

/// Called before we send, so that not seeing it can be noticed.
pub fn expect_ours() {
    lock(&UNSEEN).get_or_insert_with(Instant::now);
}

pub fn hand_seen() -> bool {
    HAND.load(Ordering::Relaxed)
}

pub fn alive() -> bool {
    let running = lock(&THREAD)
        .as_ref()
        .is_some_and(|thread| !thread.is_finished());
    running
        && !OFF.load(Ordering::Relaxed)
        && lock(&UNSEEN).is_none_or(|since| since.elapsed() < DEAF)
}

fn tell(what: Hand, from: Whose) {
    if let Some(inbox) = INBOX.get() {
        inbox.push(Event::Hand {
            from,
            what,
            at: Mac.now(),
        });
    }
}

fn bit(kind: CGEventType) -> CGEventMask {
    1 << kind.0
}

/// What the user did, from one event.
fn heard(kind: CGEventType, event: &CGEvent) {
    let field = |name| CGEvent::integer_value_field(Some(event), name);
    if field(CGEventField::EventSourceUserData) == MARK {
        *lock(&UNSEEN) = None;
        return;
    }
    // A real hand's events come from no program.
    let from = if field(CGEventField::EventSourceUnixProcessID) == 0 {
        HAND.store(true, Ordering::Relaxed);
        Whose::User
    } else {
        Whose::Program
    };
    let place = CGEvent::location(Some(event));
    let screens = Screens::now();
    let (x, y) = screens.to_pixels(place);
    let what = match kind {
        CGEventType::KeyDown => {
            if field(CGEventField::KeyboardEventKeycode) == i64::from(mac_keys::ESC) {
                Hand::EscDown
            } else {
                Hand::Key
            }
        }
        CGEventType::KeyUp => {
            if field(CGEventField::KeyboardEventKeycode) != i64::from(mac_keys::ESC) {
                return;
            }
            Hand::EscUp
        }
        // Command, Shift, Option or Control.
        CGEventType::FlagsChanged => Hand::Key,
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => {
            let scale = screens.scale_at(place);
            let along = |name| (field(name) as f64 * scale).round() as i32;
            Hand::Move {
                dx: along(CGEventField::MouseEventDeltaX),
                dy: along(CGEventField::MouseEventDeltaY),
            }
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            let mikuda = on_mikuda(x, y);
            if kind == CGEventType::LeftMouseDown && mikuda {
                touch(true, x, y, from);
            }
            Hand::Press {
                on_mikuda: mikuda,
                at: (x, y),
            }
        }
        CGEventType::LeftMouseUp => {
            touch(false, x, y, from);
            return;
        }
        CGEventType::ScrollWheel => Hand::Scroll,
        _ => return,
    };
    tell(what, from);
}

fn touch(down: bool, x: i32, y: i32, from: Whose) {
    let mut list = lock(&TOUCHES);
    if list.len() < 64 {
        list.push(Touch { down, x, y, from });
    }
}

unsafe extern "C-unwind" fn callback(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _: *mut c_void,
) -> *mut CGEvent {
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        OFF.store(true, Ordering::Relaxed);
        if let Some(inbox) = INBOX.get() {
            inbox.push(Event::Lost);
        }
    } else {
        // SAFETY: the system passes a valid event for this call.
        heard(kind, unsafe { event.as_ref() });
    }
    event.as_ptr()
}

/// Returns only once the watcher really runs.
pub fn start(inbox: Inbox) -> Result<(), String> {
    let failed = || {
        "I could not start watching your mouse and keyboard. Allow Mikuda in System \
         Settings, Privacy & Security, Input Monitoring."
            .to_string()
    };
    INBOX.set(inbox).map_err(|_| failed())?;
    let mask = [
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
        CGEventType::LeftMouseDragged,
        CGEventType::RightMouseDown,
        CGEventType::RightMouseUp,
        CGEventType::RightMouseDragged,
        CGEventType::OtherMouseDown,
        CGEventType::OtherMouseUp,
        CGEventType::OtherMouseDragged,
        CGEventType::ScrollWheel,
    ]
    .into_iter()
    .fold(0, |all, kind| all | bit(kind));
    let (ready, started) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("watchers".into())
        .spawn(move || {
            // SAFETY: the callback lives as long as the program and takes no
            // data of ours.
            let tap = unsafe {
                CGEvent::tap_create(
                    CGEventTapLocation::HIDEventTap,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::ListenOnly,
                    mask,
                    Some(callback),
                    std::ptr::null_mut(),
                )
            };
            let Some(tap) = tap else {
                let _ = ready.send(false);
                return;
            };
            let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
            let Some(run_loop) = CFRunLoop::current() else {
                let _ = ready.send(false);
                return;
            };
            // SAFETY: a constant of the system.
            run_loop.add_source(source.as_deref(), unsafe { kCFRunLoopCommonModes });
            CGEvent::tap_enable(&tap, true);
            let _ = ready.send(true);
            CFRunLoop::run();
        })
        .map_err(|_| failed())?;
    *lock(&THREAD) = Some(thread);
    match started.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Ok(()),
        _ => Err(failed()),
    }
}
