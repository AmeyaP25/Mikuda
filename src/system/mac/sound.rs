//! The microphone, through macOS's Audio Queues, which change the sound from
//! what the device gives to what we want. And the user's permission for it.

use std::{
    ffi::c_void,
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    thread,
    time::{Duration, Instant},
};

use block2::RcBlock;
use objc2::{class, msg_send, runtime::Bool};
use objc2_core_foundation::CFString;
use objc2_foundation::NSString;

use super::devices;
use crate::system::{Caught, HEAR_RATE, PIECE};

pub type Queue = *mut c_void;
pub type Status = i32;

/// What the sound looks like, as macOS writes it.
#[repr(C)]
pub struct Format {
    rate: f64,
    kind: u32,
    flags: u32,
    bytes_in_packet: u32,
    frames_in_packet: u32,
    bytes_in_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

impl Format {
    /// One channel of numbers with a point in them.
    pub fn plain(rate: u32) -> Self {
        Self::floats(rate, 1)
    }

    pub fn rate(&self) -> u32 {
        self.rate.round() as u32
    }

    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// The same with more channels, one after the other in each frame.
    pub fn floats(rate: u32, channels: u32) -> Self {
        Self {
            rate: f64::from(rate),
            kind: four(b"lpcm"),
            flags: FLOAT_PACKED,
            bytes_in_packet: SAMPLE * channels,
            frames_in_packet: 1,
            bytes_in_frame: SAMPLE * channels,
            channels,
            bits: 32,
            reserved: 0,
        }
    }
}

/// The first parts of a buffer. macOS makes them.
#[repr(C)]
pub struct Buffer {
    room: u32,
    pub data: *const c_void,
    pub size: u32,
}

#[repr(C)]
struct Address {
    what: u32,
    scope: u32,
    element: u32,
}

type Filled =
    unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer, *const c_void, u32, *const c_void);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewInput(
        format: *const Format,
        filled: Filled,
        ours: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> Status;
    pub fn AudioQueueAllocateBuffer(queue: Queue, size: u32, buffer: *mut *mut Buffer) -> Status;
    pub fn AudioQueueEnqueueBuffer(
        queue: Queue,
        buffer: *mut Buffer,
        count: u32,
        packets: *const c_void,
    ) -> Status;
    fn AudioQueueSetProperty(queue: Queue, what: u32, data: *const c_void, size: u32) -> Status;
    pub fn AudioQueueStart(queue: Queue, at: *const c_void) -> Status;
    pub fn AudioQueueDispose(queue: Queue, now: u8) -> Status;
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const Address,
        more_size: u32,
        more: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> Status;
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

const fn four(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

/// Numbers with a point in them, one after the other.
const FLOAT_PACKED: u32 = 1 | 8;
pub const SAMPLE: u32 = size_of::<f32>() as u32;
/// Buffers of one piece each: 160 ms in all, if we are slow.
const BUFFERS: usize = 8;
/// An open microphone that gives nothing for this long is gone. Silence also
/// arrives as sound.
const DEAF: Duration = Duration::from_secs(3);
const TURN: Duration = Duration::from_millis(10);

unsafe extern "C" {
    fn sysctlbyname(
        name: *const std::ffi::c_char,
        old: *mut c_void,
        old_size: *mut usize,
        new: *const c_void,
        new_size: usize,
    ) -> i32;
}

/// The quick cores of an Apple chip, or all the real ones of an Intel one.
pub fn quick_cores() -> Option<usize> {
    [c"hw.perflevel0.physicalcpu", c"hw.physicalcpu"]
        .into_iter()
        .find_map(|name| {
            let (mut count, mut size) = (0_i32, size_of::<i32>());
            // SAFETY: the answer is one number, and it has room for it.
            let status = unsafe {
                sysctlbyname(
                    name.as_ptr(),
                    ptr::from_mut(&mut count).cast(),
                    &mut size,
                    ptr::null(),
                    0,
                )
            };
            usize::try_from(count)
                .ok()
                .filter(|n| status == 0 && *n > 0)
        })
}

/// Whether macOS has a usual microphone and speakers. Neither is opened.
pub fn devices() -> (bool, bool) {
    let has = |what| {
        let address = Address {
            what,
            scope: four(b"glob"),
            element: 0,
        };
        let (mut device, mut size) = (0_u32, SAMPLE);
        // SAFETY: object 1 is the sound system; the answer is one number, and
        // it has room for it.
        let status = unsafe {
            AudioObjectGetPropertyData(
                1,
                &address,
                0,
                ptr::null(),
                &mut size,
                ptr::from_mut(&mut device).cast(),
            )
        };
        status == 0 && device != 0
    };
    (has(four(b"dIn ")), has(four(b"dOut")))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    NotAsked,
    No,
    Yes,
}

/// What the user answered, or chose in System Settings.
pub fn permission() -> Permission {
    // The written value of AVMediaTypeAudio.
    let sound = NSString::from_str("soun");
    // SAFETY: a plain question with the argument and answer it is made for.
    let status: isize =
        unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*sound] };
    match status {
        0 => Permission::NotAsked,
        3 => Permission::Yes,
        _ => Permission::No,
    }
}

/// Let macOS ask the user, once. Returns at once. Only after this is Mikuda in
/// the list in System Settings.
pub fn ask() {
    let sound = NSString::from_str("soun");
    let answered = RcBlock::new(|_: Bool| {});
    // SAFETY: the arguments it is made for; macOS keeps its own copy of the
    // block.
    unsafe {
        let _: () = msg_send![
            class!(AVCaptureDevice),
            requestAccessForMediaType: &*sound,
            completionHandler: &*answered
        ];
    }
}

/// Open while this lives.
struct Microphone(Arc<AtomicBool>);

impl Drop for Microphone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// With `device`, the microphone with that id if it is there, else the usual one.
pub fn microphone(device: Option<&str>, out: SyncSender<Caught>) -> Box<dyn Send> {
    let device = device.map(str::to_owned);
    let closed = Arc::new(AtomicBool::new(false));
    let over = closed.clone();
    thread::spawn(move || {
        if !listen(device.as_deref(), &out, &over) && !over.load(Ordering::Relaxed) {
            let _ = out.try_send(Caught::Gone);
        }
    });
    Box::new(Microphone(closed))
}

/// What macOS's sound thread needs.
struct Ours {
    out: SyncSender<Caught>,
    state: Mutex<State>,
}

struct State {
    kept: Vec<f32>,
    last: Instant,
}

/// Until `over`. False when the microphone cannot be used.
fn listen(device: Option<&str>, out: &SyncSender<Caught>, over: &AtomicBool) -> bool {
    if permission() == Permission::NotAsked {
        ask();
        while permission() == Permission::NotAsked {
            if over.load(Ordering::Relaxed) {
                return true;
            }
            thread::sleep(TURN);
        }
    }
    // Without it macOS gives silence, and nobody would know why.
    if permission() != Permission::Yes {
        return false;
    }
    let ours = Ours {
        out: out.clone(),
        state: Mutex::new(State {
            kept: Vec::new(),
            last: Instant::now(),
        }),
    };
    let Some(open) = Open::new(device, &ours) else {
        return false;
    };
    let mut fine = true;
    while fine && !over.load(Ordering::Relaxed) {
        thread::sleep(TURN);
        fine = ours
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last
            .elapsed()
            < DEAF;
    }
    drop(open);
    fine
}

/// An open queue. While it lives macOS calls `filled` with `ours`.
struct Open<'a> {
    queue: Queue,
    _ours: &'a Ours,
}

impl<'a> Open<'a> {
    fn new(device: Option<&str>, ours: &'a Ours) -> Option<Self> {
        let format = Format::plain(HEAR_RATE);
        let mut queue = ptr::null_mut();
        // SAFETY: `ours` lives longer than the queue, which is ended in
        // `drop` before it. With no run loop macOS uses its own thread.
        let made = unsafe {
            AudioQueueNewInput(
                &format,
                filled,
                ptr::from_ref(ours).cast_mut().cast(),
                ptr::null(),
                ptr::null(),
                0,
                &mut queue,
            )
        };
        if made != 0 || queue.is_null() {
            return None;
        }
        let open = Self { queue, _ours: ours };
        if let Some(device) = device {
            choose(queue, device);
        }
        for _ in 0..BUFFERS {
            let mut buffer = ptr::null_mut();
            // SAFETY: the queue is live, and the buffer is its own.
            let ready = unsafe {
                AudioQueueAllocateBuffer(queue, PIECE as u32 * SAMPLE, &mut buffer) == 0
                    && AudioQueueEnqueueBuffer(queue, buffer, 0, ptr::null()) == 0
            };
            if !ready {
                return None;
            }
        }
        // SAFETY: the queue is live; no time means now.
        (unsafe { AudioQueueStart(queue, ptr::null()) } == 0).then_some(open)
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        // SAFETY: ours, ended once. "Now" waits until no more calls come, and
        // frees the buffers.
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

/// Use this microphone. One that is gone changes nothing: the queue stays on
/// the usual one.
fn choose(queue: Queue, device: &str) {
    if !devices::microphones().iter().any(|(id, _)| id == device) {
        return;
    }
    let device = CFString::from_str(device);
    let device: *const CFString = &*device;
    // SAFETY: the queue is live; the value is one text object, which lives
    // through the call.
    unsafe {
        AudioQueueSetProperty(
            queue,
            four(b"aqcd"),
            ptr::from_ref(&device).cast(),
            size_of::<*const CFString>() as u32,
        )
    };
}

/// macOS filled a buffer.
unsafe extern "C" fn filled(
    ours: *mut c_void,
    queue: Queue,
    buffer: *mut Buffer,
    _: *const c_void,
    _: u32,
    _: *const c_void,
) {
    // SAFETY: what we gave `AudioQueueNewInput`; it lives until the queue ended.
    let ours = unsafe { &*ours.cast::<Ours>() };
    // SAFETY: macOS gives a live buffer with `size` bytes of our format.
    let sound = unsafe {
        let buffer = &*buffer;
        if buffer.data.is_null() {
            &[]
        } else {
            std::slice::from_raw_parts(buffer.data.cast::<f32>(), (buffer.size / SAMPLE) as usize)
        }
    };
    {
        let mut state = ours.state.lock().unwrap_or_else(|e| e.into_inner());
        if !sound.is_empty() {
            state.last = Instant::now();
        }
        state.kept.extend_from_slice(sound);
        while state.kept.len() >= PIECE {
            let rest = state.kept.split_off(PIECE);
            // If we are slow a piece is lost, and the device never waits.
            let piece = std::mem::replace(&mut state.kept, rest);
            let _ = ours.out.try_send(Caught::Sound(piece));
        }
    }
    // SAFETY: the same live buffer, given back to be filled again. While the
    // queue ends this fails, and that is right.
    unsafe { AudioQueueEnqueueBuffer(queue, buffer, 0, ptr::null()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only questions: nothing is opened and the user is not asked.
    #[test]
    fn macos_answers_about_sound_without_opening_it() {
        let _ = permission();
        let _ = devices();
        assert!(quick_cores().is_some_and(|cores| cores > 0));
    }
}
