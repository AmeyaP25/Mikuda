//! The microphone and the speakers. Windows changes the sound to and from what
//! the device wants.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
            AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, DEVICE_STATE_ACTIVE, EDataFlow,
            Endpoints::IAudioMeterInformation, IAudioCaptureClient, IAudioClient,
            IAudioRenderClient, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
            IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eCapture, eConsole, eRender,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            STGM_READ,
        },
    },
    core::{HSTRING, Interface, Result as Done},
};

use crate::system::{Caught, HEAR_RATE, PIECE, SAY_RATE, Speaker};

/// How often the device is looked after.
const TURN: Duration = Duration::from_millis(10);
/// Room in the device, in units of 100 nanoseconds: 200 ms.
const ROOM: i64 = 2_000_000;
/// How much sound the device is given ahead.
const AHEAD: u32 = SAY_RATE / 10;
/// Silent for this long, the speakers are let go.
const IDLE: Duration = Duration::from_secs(2);

/// Whole numbers of 32 bits with a point in them.
const FLOAT: u16 = 3;

/// The user's usual device, or the one with this id if it is there, for one
/// channel of plain sound.
fn open(flow: EDataFlow, rate: u32, chosen: Option<&str>) -> Done<IAudioClient> {
    open_as(flow, rate, chosen, false)
}

/// With `loopback`, the speakers are heard instead of played to.
fn open_as(flow: EDataFlow, rate: u32, chosen: Option<&str>, loopback: bool) -> Done<IAudioClient> {
    let format = WAVEFORMATEX {
        wFormatTag: FLOAT,
        nChannels: 1,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    // SAFETY: COM is started on this thread before it is used on it, and the
    // format lives through the call.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = match chosen
            .and_then(|id| devices.GetDevice(&HSTRING::from(id)).ok())
            .filter(|device| {
                device
                    .GetState()
                    .is_ok_and(|state| state == DEVICE_STATE_ACTIVE)
            }) {
            Some(device) => device,
            None => devices.GetDefaultAudioEndpoint(flow, eConsole)?,
        };
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let mut flags =
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if loopback {
            flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
        }
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, ROOM, 0, &format, None)?;
        Ok(client)
    }
}

/// Whether Windows has a usual microphone and speakers. Neither is opened.
pub fn devices() -> (bool, bool) {
    // SAFETY: COM is started on this thread before it is used on it.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(devices) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return (false, false);
        };
        let has = |flow| devices.GetDefaultAudioEndpoint(flow, eConsole).is_ok();
        (has(eCapture), has(eRender))
    }
}

/// Louder than this, an app is playing: about -40 dB.
const PLAYING: f32 = 0.01;

/// Whether an app other than Mikuda plays sound on the usual speakers now.
/// Windows' own short dings do not count.
pub fn others_playing() -> bool {
    let own = std::process::id();
    // SAFETY: COM is started on this thread before it is used on it; plain
    // calls on live COM objects.
    let playing = || -> Done<bool> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for at in 0..sessions.GetCount()? {
                let Ok(session) = sessions.GetSession(at) else {
                    continue;
                };
                let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if control.GetProcessId().unwrap_or(own) == own
                    || control.IsSystemSoundsSession().0 == 0
                {
                    continue;
                }
                let Ok(meter) = session.cast::<IAudioMeterInformation>() else {
                    continue;
                };
                if meter.GetPeakValue().unwrap_or(0.0) > PLAYING {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    };
    playing().unwrap_or(false)
}

/// The microphones that work now, the usual one first, by id and name.
pub fn microphones() -> Vec<(String, String)> {
    // SAFETY: COM is started on this thread before it is used on it; the id
    // Windows gives is freed after it was copied.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(devices) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return Vec::new();
        };
        let id_of = |device: &IMMDevice| -> Option<String> {
            let id = device.GetId().ok()?;
            let text = id.to_string().ok();
            CoTaskMemFree(Some(id.0.cast()));
            text
        };
        let usual = devices
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .ok()
            .and_then(|device| id_of(&device));
        let Ok(all) = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for at in 0..all.GetCount().unwrap_or(0) {
            let Ok(device) = all.Item(at) else { continue };
            let Some(id) = id_of(&device) else { continue };
            let name = device
                .OpenPropertyStore(STGM_READ)
                .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
                .map(|value| value.to_string())
                .unwrap_or_default();
            let name = if name.trim().is_empty() {
                "Microphone".to_string()
            } else {
                name
            };
            found.push((id, name));
        }
        if let Some(usual) = usual
            && let Some(at) = found.iter().position(|(id, _)| *id == usual)
        {
            let first = found.remove(at);
            found.insert(0, first);
        }
        found
    }
}

/// Open while this lives.
struct Microphone(Arc<AtomicBool>);

impl Drop for Microphone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub fn microphone(chosen: Option<String>, out: SyncSender<Caught>) -> Box<dyn Send> {
    let closed = Arc::new(AtomicBool::new(false));
    let over = closed.clone();
    thread::spawn(move || {
        if listen(chosen.as_deref(), &out, &over).is_err() && !over.load(Ordering::Relaxed) {
            let _ = out.try_send(Caught::Gone);
        }
    });
    Box::new(Microphone(closed))
}

fn listen(chosen: Option<&str>, out: &SyncSender<Caught>, over: &AtomicBool) -> Done<()> {
    capture(&open(eCapture, HEAR_RATE, chosen)?, out, over)
}

/// What this PC plays, as the microphone is heard. Only on request.
pub fn playing(out: SyncSender<Caught>) -> Box<dyn Send> {
    let closed = Arc::new(AtomicBool::new(false));
    let over = closed.clone();
    thread::spawn(move || {
        let heard = open_as(eRender, HEAR_RATE, None, true)
            .and_then(|client| capture(&client, &out, &over));
        if heard.is_err() && !over.load(Ordering::Relaxed) {
            let _ = out.try_send(Caught::Gone);
        }
    });
    Box::new(Microphone(closed))
}

fn capture(client: &IAudioClient, out: &SyncSender<Caught>, over: &AtomicBool) -> Done<()> {
    // SAFETY: plain calls on live COM objects. The sound is read only between
    // GetBuffer and ReleaseBuffer, at the length Windows gave.
    unsafe {
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut kept: Vec<f32> = Vec::new();
        while !over.load(Ordering::Relaxed) {
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                if silent || data.is_null() {
                    kept.resize(kept.len() + count as usize, 0.0);
                } else {
                    let sound = std::slice::from_raw_parts(data.cast::<f32>(), count as usize);
                    kept.extend_from_slice(sound);
                }
                capture.ReleaseBuffer(count)?;
            }
            while kept.len() >= PIECE {
                let rest = kept.split_off(PIECE);
                // If we are slow a piece is lost, and the device never waits.
                let _ = out.try_send(Caught::Sound(std::mem::replace(&mut kept, rest)));
            }
            thread::sleep(TURN);
        }
        let _ = client.Stop();
    }
    Ok(())
}

#[derive(Default)]
struct Queue {
    sound: VecDeque<f32>,
    /// The device still holds sound that was not heard yet.
    device: bool,
    cut: bool,
    closed: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    more: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Speakers(Arc<Shared>);

pub fn speaker() -> Arc<dyn Speaker> {
    let shared = Arc::new(Shared {
        queue: Mutex::default(),
        more: Condvar::new(),
    });
    let ours = shared.clone();
    thread::spawn(move || {
        while wait(&ours) {
            // A device that was pulled out: once more, on the one used now.
            if play(&ours).is_err() && play(&ours).is_err() {
                let mut queue = ours.lock();
                queue.sound.clear();
                queue.device = false;
            }
        }
    });
    Arc::new(Speakers(shared))
}

/// Until there is something to play. False once nobody needs the speakers.
fn wait(shared: &Shared) -> bool {
    let mut queue = shared.lock();
    while queue.sound.is_empty() && !queue.closed {
        queue = shared.more.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
    queue.cut = false;
    !queue.closed
}

fn play(shared: &Shared) -> Done<()> {
    let client = open(eRender, SAY_RATE, None)?;
    let mut last = Instant::now();
    let mut running = false;
    // SAFETY: plain calls on live COM objects. Sound is written only between
    // GetBuffer and ReleaseBuffer, at most as much as was asked for.
    unsafe {
        let render: IAudioRenderClient = client.GetService()?;
        let room = client.GetBufferSize()?;
        loop {
            let held = client.GetCurrentPadding()?;
            let mut queue = shared.lock();
            if queue.closed {
                break;
            }
            if std::mem::take(&mut queue.cut) && running {
                // Also what the device already has.
                client.Stop()?;
                client.Reset()?;
                running = false;
                queue.device = false;
                continue;
            }
            let count = queue
                .sound
                .len()
                .min(AHEAD.min(room).saturating_sub(held) as usize);
            queue.device = held > 0 || count > 0;
            if count > 0 {
                let data = render.GetBuffer(count as u32)?.cast::<f32>();
                for (at, sample) in queue.sound.drain(..count).enumerate() {
                    data.add(at).write(sample);
                }
                render.ReleaseBuffer(count as u32, 0)?;
            }
            let busy = queue.device;
            drop(queue);
            if busy {
                last = Instant::now();
                if !running {
                    client.Start()?;
                    running = true;
                }
            } else if last.elapsed() > IDLE {
                break;
            }
            thread::sleep(TURN);
        }
        let _ = client.Stop();
    }
    Ok(())
}

impl Speaker for Speakers {
    fn play(&self, sound: &[f32]) {
        self.0.lock().sound.extend(sound);
        self.0.more.notify_one();
    }

    fn cut(&self) {
        let mut queue = self.0.lock();
        queue.sound.clear();
        queue.cut = true;
    }

    fn playing(&self) -> bool {
        let queue = self.0.lock();
        !queue.sound.is_empty() || queue.device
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

    /// On a real PC: whether something plays, and that the speakers can be
    /// heard. Never the microphone. Run by hand, with or without sound.
    #[test]
    #[ignore = "hears the real speakers"]
    fn the_real_speakers_can_be_heard() {
        println!("others playing: {}", others_playing());
        let (out, heard) = std::sync::mpsc::sync_channel(1000);
        let open = playing(out);
        thread::sleep(Duration::from_secs(2));
        drop(open);
        let mut pieces = 0;
        while let Ok(caught) = heard.try_recv() {
            assert!(matches!(caught, Caught::Sound(_)), "it could not be opened");
            pieces += 1;
        }
        println!("pieces in 2 s: {pieces} (none while nothing plays)");
    }
}
