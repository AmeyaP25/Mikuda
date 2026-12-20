//! What this Mac plays, through ScreenCaptureKit: never the microphone, and
//! never Mikuda's own voice. It uses the Screen Recording permission. No
//! picture is taken.

use std::{
    ffi::c_void,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread,
    time::Duration,
};

use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::{
    SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamOutput, SCStreamOutputType,
};

use super::screen;
use crate::system::{Caught, HEAR_RATE, PIECE};

/// How long macOS may take to begin or to end.
const WAIT: Duration = Duration::from_secs(5);
const TURN: Duration = Duration::from_millis(20);

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    /// Not ours to release.
    fn CMSampleBufferGetDataBuffer(buffer: &CMSampleBuffer) -> *const c_void;
    fn CMBlockBufferGetDataLength(block: *const c_void) -> usize;
    fn CMBlockBufferCopyDataBytes(
        block: *const c_void,
        from: usize,
        length: usize,
        to: *mut c_void,
    ) -> i32;
}

struct Ours {
    out: SyncSender<Caught>,
    kept: Mutex<Vec<f32>>,
    /// macOS ended it, as when the permission is taken away.
    ended: AtomicBool,
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and what it holds may
    // be used from any thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = AnyThread]
    #[name = "MikudaHear"]
    #[ivars = Ours]
    struct Hear;

    // SAFETY: nothing to keep to.
    unsafe impl NSObjectProtocol for Hear {}

    // SAFETY: the method has the arguments the protocol gives.
    unsafe impl SCStreamOutput for Hear {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn got(&self, _: &SCStream, buffer: &CMSampleBuffer, kind: SCStreamOutputType) {
            if kind == SCStreamOutputType::Audio {
                self.ivars().take(&samples(buffer));
            }
        }
    }

    // SAFETY: the method has the arguments the protocol gives.
    unsafe impl SCStreamDelegate for Hear {
        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _: &SCStream, _: &NSError) {
            self.ivars().ended.store(true, Ordering::Relaxed);
        }
    }
);

impl Hear {
    fn make(out: SyncSender<Caught>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ours {
            out,
            kept: Mutex::default(),
            ended: AtomicBool::new(false),
        });
        // SAFETY: the usual way to make an NSObject.
        unsafe { msg_send![super(this), init] }
    }
}

impl Ours {
    /// Send on what makes whole pieces, and keep the rest.
    fn take(&self, sound: &[f32]) {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.extend_from_slice(sound);
        while kept.len() >= PIECE {
            let rest = kept.split_off(PIECE);
            // If we are slow a piece is lost, and macOS never waits.
            let piece = std::mem::replace(&mut *kept, rest);
            let _ = self.out.try_send(Caught::Sound(piece));
        }
    }
}

/// The numbers in a buffer: one channel with a point in them, as asked for.
fn samples(buffer: &CMSampleBuffer) -> Vec<f32> {
    // SAFETY: the buffer lives through this function, and so does its data.
    // The list has room for the whole numbers that are copied into it.
    unsafe {
        let block = CMSampleBufferGetDataBuffer(buffer);
        if block.is_null() {
            return Vec::new();
        }
        let mut sound = vec![0.0_f32; CMBlockBufferGetDataLength(block) / size_of::<f32>()];
        let length = sound.len() * size_of::<f32>();
        if length == 0
            || CMBlockBufferCopyDataBytes(block, 0, length, sound.as_mut_ptr().cast()) != 0
        {
            return Vec::new();
        }
        sound
    }
}

/// Open while this lives.
struct Hearing(Arc<AtomicBool>);

impl Drop for Hearing {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub fn playing(out: SyncSender<Caught>) -> Box<dyn Send> {
    let closed = Arc::new(AtomicBool::new(false));
    let over = closed.clone();
    thread::spawn(move || {
        let fine = autoreleasepool(|_| listen(&out, &over)).is_some();
        if !fine && !over.load(Ordering::Relaxed) {
            let _ = out.try_send(Caught::Gone);
        }
    });
    Box::new(Hearing(closed))
}

/// Until `over`. None when the sound cannot be heard.
fn listen(out: &SyncSender<Caught>, over: &AtomicBool) -> Option<()> {
    let monitor = screen::monitors().ok()?.into_iter().next()?;
    let (filter, _) = screen::filter(&monitor).ok()?;
    let hear = Hear::make(out.clone());
    // SAFETY: new objects, set up before they are used. `hear` lives until
    // the stream has ended below.
    let stream = unsafe {
        let config = SCStreamConfiguration::new();
        config.setCapturesAudio(true);
        config.setExcludesCurrentProcessAudio(true);
        config.setSampleRate(HEAR_RATE as isize);
        config.setChannelCount(1);
        // Pictures cannot be switched off, but nobody gets them.
        config.setWidth(2);
        config.setHeight(2);
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &filter,
            &config,
            Some(ProtocolObject::from_ref(&*hear)),
        );
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*hear),
                SCStreamOutputType::Audio,
                None,
            )
            .ok()?;
        stream
    };
    let started = answer(|block| {
        // SAFETY: macOS keeps its own copy of the block.
        unsafe { stream.startCaptureWithCompletionHandler(Some(block)) }
    });
    let mut fine = started;
    while fine && !over.load(Ordering::Relaxed) {
        thread::sleep(TURN);
        fine = !hear.ivars().ended.load(Ordering::Relaxed);
    }
    // Also when it did not begin in time: it may still begin.
    answer(|block| {
        // SAFETY: as above.
        unsafe { stream.stopCaptureWithCompletionHandler(Some(block)) }
    });
    fine.then_some(())
}

/// Ask, and wait until macOS says it is done. False on an error.
fn answer(ask: impl FnOnce(&block2::DynBlock<dyn Fn(*mut NSError)>)) -> bool {
    let (tell, told) = mpsc::channel();
    let block = RcBlock::new(move |error: *mut NSError| {
        let _ = tell.send(error.is_null());
    });
    ask(&block);
    told.recv_timeout(WAIT).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_goes_on_in_whole_pieces() {
        let (out, heard) = mpsc::sync_channel(10);
        let ours = Ours {
            out,
            kept: Mutex::default(),
            ended: AtomicBool::new(false),
        };
        ours.take(&vec![0.5; PIECE - 1]);
        assert!(heard.try_recv().is_err());
        ours.take(&vec![0.5; PIECE + 2]);
        for _ in 0..2 {
            assert!(matches!(heard.try_recv(), Ok(Caught::Sound(piece)) if piece.len() == PIECE));
        }
        assert!(heard.try_recv().is_err());
        assert_eq!(ours.kept.lock().unwrap().len(), 1);
    }

    /// By hand: `cargo test real_mac_can_be_heard -- --ignored --nocapture`.
    #[test]
    #[ignore = "hears what this Mac really plays"]
    fn the_real_mac_can_be_heard() {
        let (out, heard) = mpsc::sync_channel(1000);
        let open = playing(out);
        thread::sleep(Duration::from_secs(3));
        drop(open);
        let (mut pieces, mut loudest) = (0, 0.0_f32);
        while let Ok(caught) = heard.try_recv() {
            let Caught::Sound(piece) = caught else {
                panic!("it could not be opened; is Screen Recording allowed?");
            };
            pieces += 1;
            loudest = piece.iter().fold(loudest, |most, s| most.max(s.abs()));
        }
        println!("pieces in about 3 s: {pieces} (50 a second), loudest {loudest}");
    }
}
