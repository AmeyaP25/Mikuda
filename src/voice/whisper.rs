//! Speech to text with our own whisper.cpp server, which only this PC can
//! reach.

use std::{
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    Unwanted, WHISPER,
    models::{self, Ear, Language},
    sarvam,
};
use crate::{
    brain::program,
    settings,
    system::{HEAR_RATE, System},
    ui::wording,
};

const LOAD_TIME: Duration = Duration::from_secs(30);
const ONE_TIME: Duration = Duration::from_secs(20);
const THREADS: usize = 8;
/// Shorter recordings are filled up with silence, or Whisper refuses them.
const SHORTEST: usize = HEAR_RATE as usize * 5 / 4;

pub enum Job {
    /// Load it: somebody is about to speak.
    Warm,
    Write {
        id: u64,
        sound: Vec<f32>,
        hint: String,
    },
}

pub type Text = (u64, Result<String, &'static str>);

/// Said when the chosen model cannot be used.
const NOT_READY: &str = "The speech model you chose is not ready. Choose one in Settings, Voice.";

/// A sound file in memory: 16-bit, one channel.
pub fn wav(sound: &[f32]) -> Vec<u8> {
    let samples = sound.len().max(SHORTEST);
    let size = samples as u32 * 2;
    let mut file = Vec::with_capacity(44 + samples * 2);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // Plain numbers, one channel.
    file.extend(1_u16.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(HEAR_RATE.to_le_bytes());
    file.extend((HEAR_RATE * 2).to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    for at in 0..samples {
        let sample = sound.get(at).copied().unwrap_or(0.0);
        file.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    file
}

const EDGE: &str = "mikuda-sound-7f3a91c2";

/// The file and the settings, the way a web form sends them.
fn form(sound: &[f32], hint: &str) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in [
        ("response_format", "text"),
        ("temperature", "0"),
        ("prompt", hint),
    ] {
        let part = format!(
            "--{EDGE}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend(part.bytes());
    }
    let head = format!(
        "--{EDGE}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\
         Content-Type: audio/wav\r\n\r\n"
    );
    body.extend(head.bytes());
    body.extend(wav(sound));
    body.extend(format!("\r\n--{EDGE}--\r\n").bytes());
    body
}

/// The running server. Dropping it ends the program.
pub struct Whisper {
    child: Child,
    /// What it was started with.
    ear: Ear,
    url: String,
    agent: ureq::Agent,
}

impl Whisper {
    /// Start it, and wait until it can be used. Less than a second, usually.
    pub fn start(
        system: &dyn System,
        folder: &Path,
        model: &Path,
        language: Language,
    ) -> Result<Self, String> {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|door| door.local_addr())
            .map_err(|_| "There is no free port for my ears.")?
            .port();
        let threads = thread::available_parallelism().map_or(4, |n| n.get().min(THREADS));
        let child = Command::new(folder.join(program(WHISPER)))
            .current_dir(folder)
            .arg("--model")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args([
                "--threads",
                &threads.to_string(),
                "--language",
                language.code(),
            ])
            .args(["--no-timestamps", "--no-gpu"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Whisper could not be started.")?;
        system.keep_with_us(&child);
        let agent = ureq::Agent::config_builder()
            // What is said must not go through a proxy.
            .proxy(None)
            .timeout_global(Some(ONE_TIME))
            .build()
            .new_agent();
        let ear = Ear::Whisper {
            model: model.to_owned(),
            language,
        };
        let mut whisper = Self {
            child,
            ear,
            url: format!("http://127.0.0.1:{port}"),
            agent,
        };
        let start = Instant::now();
        while whisper.agent.get(&whisper.url).call().is_err() {
            if whisper.child.try_wait().is_ok_and(|end| end.is_some()) {
                return Err("Whisper ended by itself.".into());
            }
            if start.elapsed() > LOAD_TIME {
                return Err("Whisper did not load.".into());
            }
            thread::sleep(Duration::from_millis(30));
        }
        Ok(whisper)
    }

    pub fn write(&self, sound: &[f32], hint: &str) -> Result<String, &'static str> {
        self.agent
            .post(format!("{}/inference", self.url))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={EDGE}"),
            )
            .send(&form(sound, hint)[..])
            .and_then(|mut answer| answer.body_mut().read_to_string())
            .map_err(|_| wording::NO_EARS)
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What hears now. A running Whisper is kept while it is still the chosen one,
/// and started or changed when another one is.
fn ready(
    system: &dyn System,
    folder: &Path,
    whisper: &mut Option<Whisper>,
) -> Result<Ear, &'static str> {
    let ear = models::ear(system).map_err(|why| {
        if why == settings::PRIVATE {
            settings::PRIVATE
        } else {
            NOT_READY
        }
    })?;
    if whisper.as_ref().is_some_and(|running| running.ear != ear) {
        *whisper = None;
    }
    match &ear {
        Ear::Whisper { model, language } if whisper.is_none() => {
            let started = Whisper::start(system, folder, model, *language);
            *whisper = Some(started.map_err(|_| wording::NO_EARS)?);
        }
        // Its memory is not needed while the cloud hears.
        Ear::Sarvam { .. } => *whisper = None,
        Ear::Whisper { .. } => {}
    }
    Ok(ear)
}

/// Do the jobs one after the other. Each writing job gets exactly one
/// answer, and those that are not needed any more an empty one.
pub fn run(
    system: &Arc<dyn System>,
    folder: &Path,
    jobs: &Receiver<Job>,
    texts: &Sender<Text>,
    unwanted: &Unwanted,
) {
    let mut whisper = None;
    for job in jobs {
        let Job::Write { id, sound, hint } = job else {
            // A problem is told when it matters.
            let _ = ready(&**system, folder, &mut whisper);
            continue;
        };
        let skip = {
            let mut unwanted = unwanted.lock().unwrap_or_else(|e| e.into_inner());
            let found = unwanted.iter().position(|other| *other == id);
            unwanted.retain(|other| *other > id);
            found.is_some()
        };
        let text = if skip {
            Ok(String::new())
        } else {
            match ready(&**system, folder, &mut whisper) {
                Err(why) => Err(why),
                Ok(Ear::Sarvam { language }) => sarvam::hear(&**system, &wav(&sound), language),
                Ok(Ear::Whisper { language, .. }) => {
                    // The hint is English, and would pull other languages
                    // towards it.
                    let hint = if language == Language::English {
                        &hint[..]
                    } else {
                        ""
                    };
                    let written = whisper.as_ref().map(|running| running.write(&sound, hint));
                    let written = written.unwrap_or(Err(wording::NO_EARS));
                    if written.is_err() {
                        // One that fails is started again next time.
                        whisper = None;
                    }
                    written
                }
            }
        };
        if texts.send((id, text)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_file_is_plain_and_never_too_short() {
        let file = wav(&[0.0, 1.0, -2.0]);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(file.len(), 44 + SHORTEST * 2);
        assert_eq!(&file[40..44], (SHORTEST as u32 * 2).to_le_bytes());
        assert_eq!(&file[44..50], [0, 0, 255, 127, 1, 128]);
        assert_eq!(wav(&vec![0.0; 30_000]).len(), 44 + 60_000);
    }
}
