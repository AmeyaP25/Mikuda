//! The speakers, through macOS's Audio Queues. Opened only while there is
//! something to say.

use std::{
    collections::VecDeque,
    ffi::c_void,
    ptr,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use super::sound::{
    AudioQueueAllocateBuffer, AudioQueueDispose, AudioQueueEnqueueBuffer, AudioQueueStart, Buffer,
    Format, Queue, SAMPLE, Status,
};
use crate::system::{SAY_RATE, Speaker};

type Played = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format,
        played: Played,
        ours: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> Status;
}

/// 20 ms in each buffer, 120 ms in all.
const PART: usize = SAY_RATE as usize / 50;
const BUFFERS: usize = 6;
const TURN: Duration = Duration::from_millis(5);
/// Silent for this long, the speakers are let go.
const IDLE: Duration = Duration::from_secs(2);
/// A device that plays nothing of what it holds for this long is gone.
const STUCK: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Waiting {
    sound: VecDeque<f32>,
    /// The device still holds sound that was not heard yet.
    device: bool,
    cut: bool,
    closed: bool,
}

struct Shared {
    waiting: Mutex<Waiting>,
    more: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Speakers(Arc<Shared>);

pub fn speaker() -> Arc<dyn Speaker> {
    let shared = Arc::new(Shared {
        waiting: Mutex::default(),
        more: Condvar::new(),
    });
    let ours = shared.clone();
    thread::spawn(move || {
        while wait(&ours) {
            // A device that was pulled out: once more, on the one used now.
            if !play(&ours) && !play(&ours) {
                ours.lock().sound.clear();
            }
            ours.lock().device = false;
        }
    });
    Arc::new(Speakers(shared))
}

/// Until there is something to play. False once nobody needs the speakers.
fn wait(shared: &Shared) -> bool {
    let mut waiting = shared.lock();
    while waiting.sound.is_empty() && !waiting.closed {
        waiting = shared.more.wait(waiting).unwrap_or_else(|e| e.into_inner());
    }
    waiting.cut = false;
    !waiting.closed
}

/// The buffers macOS has played, as numbers so they can go between threads.
type Free = Mutex<Vec<usize>>;

fn free_ones(free: &Free) -> MutexGuard<'_, Vec<usize>> {
    free.lock().unwrap_or_else(|e| e.into_inner())
}

/// An open queue. While it lives macOS calls `played` with `free`.
struct Open<'a> {
    queue: Queue,
    _free: &'a Free,
}

impl<'a> Open<'a> {
    fn new(free: &'a Free) -> Option<Self> {
        let format = Format::plain(SAY_RATE);
        let mut queue = ptr::null_mut();
        // SAFETY: `free` lives longer than the queue, which is ended in `drop`
        // before it. With no run loop macOS uses its own thread.
        let made = unsafe {
            AudioQueueNewOutput(
                &format,
                played,
                ptr::from_ref(free).cast_mut().cast(),
                ptr::null(),
                ptr::null(),
                0,
                &mut queue,
            )
        };
        if made != 0 || queue.is_null() {
            return None;
        }
        let open = Self { queue, _free: free };
        for _ in 0..BUFFERS {
            let mut buffer = ptr::null_mut();
            // SAFETY: the queue is live.
            let made =
                unsafe { AudioQueueAllocateBuffer(queue, PART as u32 * SAMPLE, &mut buffer) };
            if made != 0 || buffer.is_null() {
                return None;
            }
            free_ones(free).push(buffer as usize);
        }
        Some(open)
    }

    /// Give macOS one part. False when it does not take it.
    fn give(&self, buffer: usize, part: impl ExactSizeIterator<Item = f32>) -> bool {
        let buffer = buffer as *mut Buffer;
        let count = part.len().min(PART);
        // SAFETY: a buffer of this live queue that macOS is done with, with
        // room for `PART` samples.
        unsafe {
            let data = (*buffer).data.cast_mut().cast::<f32>();
            for (at, sample) in part.take(PART).enumerate() {
                data.add(at).write(sample);
            }
            (*buffer).size = count as u32 * SAMPLE;
            AudioQueueEnqueueBuffer(self.queue, buffer, 0, ptr::null()) == 0
        }
    }

    fn start(&self) -> bool {
        // SAFETY: the queue is live; no time means now.
        unsafe { AudioQueueStart(self.queue, ptr::null()) == 0 }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        // SAFETY: ours, ended once. "Now" also drops what the device holds,
        // waits until no more calls come, and frees the buffers.
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

/// macOS has played a buffer.
unsafe extern "C" fn played(ours: *mut c_void, _: Queue, buffer: *mut Buffer) {
    // SAFETY: what we gave `AudioQueueNewOutput`; it lives until the queue ended.
    let free = unsafe { &*ours.cast::<Free>() };
    free_ones(free).push(buffer as usize);
}

/// Until there is nothing more to say, or it must be quiet. False when the
/// speakers cannot be used.
fn play(shared: &Shared) -> bool {
    let free = Free::default();
    let Some(open) = Open::new(&free) else {
        return false;
    };
    let mut running = false;
    let mut last = Instant::now();
    let (mut held, mut moved) = (0, Instant::now());
    loop {
        let mut waiting = shared.lock();
        // Closing the queue throws away what the device still has.
        if waiting.closed || waiting.cut {
            waiting.device = false;
            return true;
        }
        let mut given = false;
        while !waiting.sound.is_empty() {
            let Some(buffer) = free_ones(&free).pop() else {
                break;
            };
            let count = waiting.sound.len().min(PART);
            if !open.give(buffer, waiting.sound.drain(..count)) {
                return false;
            }
            given = true;
        }
        let holds = BUFFERS - free_ones(&free).len();
        waiting.device = holds > 0;
        let busy = waiting.device;
        drop(waiting);
        // A buffer came back, or was given after it came back: it plays.
        if given || holds != held {
            (held, moved) = (holds, Instant::now());
        }
        if busy {
            last = Instant::now();
            if !running {
                if !open.start() {
                    return false;
                }
                running = true;
                moved = Instant::now();
            }
            if moved.elapsed() > STUCK {
                return false;
            }
        } else if last.elapsed() > IDLE {
            return true;
        }
        thread::sleep(TURN);
    }
}

impl Speaker for Speakers {
    fn play(&self, sound: &[f32]) {
        self.0.lock().sound.extend(sound);
        self.0.more.notify_one();
    }

    fn cut(&self) {
        let mut waiting = self.0.lock();
        waiting.sound.clear();
        waiting.cut = true;
    }

    fn playing(&self) -> bool {
        let waiting = self.0.lock();
        !waiting.sound.is_empty() || waiting.device
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        self.0.lock().closed = true;
        self.0.more.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn until_quiet(speaker: &dyn Speaker) -> Duration {
        let start = Instant::now();
        while speaker.playing() && start.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(2));
        }
        start.elapsed()
    }

    /// Only silence is played, but the real speakers are opened:
    /// `cargo test -- --ignored the_real_speakers`
    #[test]
    #[ignore = "opens the speakers, with silence"]
    fn the_real_speakers_play_to_the_end_and_stop_at_once() {
        let speaker = speaker();
        let silence = vec![0.0; SAY_RATE as usize];
        // Longer than `STUCK`, in two parts.
        for _ in 0..3 {
            speaker.play(&silence);
        }
        let took = until_quiet(&*speaker);
        assert!((2_700..4_500).contains(&took.as_millis()), "{took:?}");
        speaker.play(&silence);
        thread::sleep(Duration::from_millis(300));
        assert!(speaker.playing());
        speaker.cut();
        let took = until_quiet(&*speaker);
        assert!(took < Duration::from_millis(100), "{took:?}");
        // And it speaks again after that.
        speaker.play(&silence);
        let took = until_quiet(&*speaker);
        assert!((800..2_500).contains(&took.as_millis()), "{took:?}");
    }
}
