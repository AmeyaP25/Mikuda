//! The watcher for the user's own mouse and keys, on X11: XInput2's raw
//! events, on a connection and a thread of its own. Raw events reach us
//! whatever window is under the pointer.
//!
//! Each event says which device made it. XTest's devices are programs: ours
//! when we just sent something, another program's otherwise. Every other
//! device, and any device not known, is the user's hand.
//!
//! For keys only "Esc" or "some other key" is kept. Never which key.

use std::{
    collections::HashSet,
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use x11rb::{
    connection::Connection,
    protocol::{
        Event as XEvent,
        xinput::{self, ConnectionExt as _, XIEventMask},
        xproto::ConnectionExt as _,
    },
};

use super::{
    Linux,
    xorg::{self, KeyMap, Xorg},
};
use crate::{
    guard::{Event, Hand, Inbox, Whose},
    system::System,
};

/// We sent something and saw none of it for this long: the watcher is gone.
const DEAF: Duration = Duration::from_millis(500);
/// XTest input this soon after ours is taken as ours.
const OURS_FOR: Duration = Duration::from_secs(1);
const ESC: u32 = 0xff1b;

static INBOX: OnceLock<Inbox> = OnceLock::new();
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static UNSEEN: Mutex<Option<Instant>> = Mutex::new(None);
static SENT: Mutex<Option<Instant>> = Mutex::new(None);
static BROKEN: AtomicBool = AtomicBool::new(false);
/// A real hand was seen, and known as one.
static HAND: AtomicBool = AtomicBool::new(false);

fn lock<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

/// Called before we send a key or button, so that not seeing it can be
/// noticed. Moves are not counted: a move to where the pointer is already
/// makes no event.
pub fn expect_ours() {
    *lock(&SENT) = Some(Instant::now());
}

pub fn expect_seen() {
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
        && !BROKEN.load(Ordering::Relaxed)
        && lock(&UNSEEN).is_none_or(|since| since.elapsed() < DEAF)
}

fn tell(what: Hand, from: Whose) {
    if let Some(inbox) = INBOX.get() {
        inbox.push(Event::Hand {
            from,
            what,
            at: Linux.now(),
        });
    }
}

/// Who made an event, from its device.
pub fn whose(source: u16, xtest: &HashSet<u16>, sent_lately: bool) -> Whose {
    if !xtest.contains(&source) {
        Whose::User
    } else if sent_lately {
        Whose::Mikuda
    } else {
        Whose::Program
    }
}

/// XTest's devices, by name. Read again when devices come or go.
fn xtest_devices(x: &Xorg) -> Result<HashSet<u16>, String> {
    let reply = x
        .conn
        .xinput_xi_query_device(u16::from(xinput::Device::ALL))
        .map_err(|_| "The X11 server did not answer.")?
        .reply()
        .map_err(|_| "The X11 server did not list its devices.")?;
    Ok(reply
        .infos
        .iter()
        .filter(|info| String::from_utf8_lossy(&info.name).contains("XTEST"))
        .map(|info| info.deviceid)
        .collect())
}

struct Watcher {
    x: Xorg,
    xtest: HashSet<u16>,
    escs: Vec<u8>,
    last: (i32, i32),
}

impl Watcher {
    fn pointer(&self) -> (i32, i32) {
        self.x
            .conn
            .query_pointer(self.x.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map_or(self.last, |reply| {
                (i32::from(reply.root_x), i32::from(reply.root_y))
            })
    }

    fn from(&self, source: u16) -> Whose {
        let sent_lately = lock(&SENT).is_some_and(|at| at.elapsed() < OURS_FOR);
        let from = whose(source, &self.xtest, sent_lately);
        if self.xtest.contains(&source) {
            *lock(&UNSEEN) = None;
        }
        if from == Whose::User {
            HAND.store(true, Ordering::Relaxed);
        }
        from
    }

    fn heard(&mut self, event: XEvent) -> Result<(), String> {
        match event {
            XEvent::XinputRawKeyPress(raw) => {
                let from = self.from(raw.sourceid);
                let what = if self.escs.contains(&(raw.detail as u8)) {
                    Hand::EscDown
                } else {
                    Hand::Key
                };
                if from != Whose::Mikuda {
                    tell(what, from);
                }
            }
            XEvent::XinputRawKeyRelease(raw) => {
                let from = self.from(raw.sourceid);
                if from != Whose::Mikuda && self.escs.contains(&(raw.detail as u8)) {
                    tell(Hand::EscUp, from);
                }
            }
            XEvent::XinputRawButtonPress(raw) => {
                let from = self.from(raw.sourceid);
                let what = match raw.detail {
                    // The wheel, up, down, left and right.
                    4..=7 => Hand::Scroll,
                    _ => Hand::Press {
                        // Mikuda has no windows of its own on Linux yet.
                        on_mikuda: false,
                        at: self.pointer(),
                    },
                };
                if from != Whose::Mikuda {
                    tell(what, from);
                }
            }
            XEvent::XinputRawButtonRelease(raw) => {
                self.from(raw.sourceid);
            }
            XEvent::XinputRawMotion(raw) => {
                let from = self.from(raw.sourceid);
                let now = self.pointer();
                let (dx, dy) = (now.0 - self.last.0, now.1 - self.last.1);
                self.last = now;
                if from != Whose::Mikuda && (dx != 0 || dy != 0) {
                    tell(Hand::Move { dx, dy }, from);
                }
            }
            XEvent::XinputHierarchy(_) => self.xtest = xtest_devices(&self.x)?,
            XEvent::MappingNotify(_) => {
                self.escs = KeyMap::read(&self.x)?.all_for(ESC);
            }
            XEvent::Error(_) => {}
            _ => {}
        }
        Ok(())
    }
}

fn begin() -> Result<Watcher, String> {
    let x = xorg::open()?;
    fn failed<E>(_: E) -> String {
        "XInput2 is missing, so I cannot see your hands.".into()
    }
    let version = x
        .conn
        .xinput_xi_query_version(2, 2)
        .map_err(failed)?
        .reply()
        .map_err(failed)?;
    if (version.major_version, version.minor_version) < (2, 0) {
        return Err("XInput2 is too old, so I cannot see your hands.".into());
    }
    let raw = XIEventMask::RAW_KEY_PRESS
        | XIEventMask::RAW_KEY_RELEASE
        | XIEventMask::RAW_BUTTON_PRESS
        | XIEventMask::RAW_BUTTON_RELEASE
        | XIEventMask::RAW_MOTION;
    x.conn
        .xinput_xi_select_events(
            x.root,
            &[
                xinput::EventMask {
                    deviceid: u16::from(xinput::Device::ALL_MASTER),
                    mask: vec![raw],
                },
                // Devices coming and going can only be asked of all devices.
                xinput::EventMask {
                    deviceid: u16::from(xinput::Device::ALL),
                    mask: vec![XIEventMask::HIERARCHY],
                },
            ],
        )
        .map_err(failed)?
        .check()
        .map_err(failed)?;
    let xtest = xtest_devices(&x)?;
    let escs = KeyMap::read(&x)?.all_for(ESC);
    let mut watcher = Watcher {
        x,
        xtest,
        escs,
        last: (0, 0),
    };
    watcher.last = watcher.pointer();
    Ok(watcher)
}

/// Returns only once the watcher really runs.
pub fn start(inbox: Inbox) -> Result<(), String> {
    INBOX
        .set(inbox)
        .map_err(|_| "The watcher runs already.".to_string())?;
    let (ready, started) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("watchers".into())
        .spawn(move || {
            let mut watcher = match begin() {
                Ok(watcher) => {
                    let _ = ready.send(Ok(()));
                    watcher
                }
                Err(why) => {
                    let _ = ready.send(Err(why));
                    return;
                }
            };
            loop {
                let fine = watcher
                    .x
                    .conn
                    .wait_for_event()
                    .map_err(|_| String::new())
                    .and_then(|event| watcher.heard(event));
                if fine.is_err() {
                    BROKEN.store(true, Ordering::Relaxed);
                    if let Some(inbox) = INBOX.get() {
                        inbox.push(Event::Lost);
                    }
                    return;
                }
            }
        })
        .map_err(|_| "I could not start watching your mouse and keyboard.".to_string())?;
    *lock(&THREAD) = Some(thread);
    match started.recv_timeout(Duration::from_secs(2)) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(why)) => Err(why),
        Err(_) => Err("I could not start watching your mouse and keyboard.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_xtest_devices_are_programs_and_anything_else_is_the_user() {
        let xtest: HashSet<u16> = [4, 5].into();
        assert_eq!(whose(4, &xtest, true), Whose::Mikuda);
        assert_eq!(whose(5, &xtest, false), Whose::Program);
        // A mouse, a keyboard, or a device never seen before.
        assert_eq!(whose(9, &xtest, true), Whose::User);
        assert_eq!(whose(250, &xtest, false), Whose::User);
    }
}
