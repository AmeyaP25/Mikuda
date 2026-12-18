//! Voice ID: whether a voice is the user's. See section 9 of
//! `docs/describe/voice.md` and section 12d of `safety.md`.
//!
//! A sentence becomes a row of numbers (a print), and two prints of the same
//! person point the same way. Only prints are kept, sealed for the user's own
//! account. It is a filter, not a lock: nothing here can say yes to a question.

use std::{
    fs,
    io::{BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, Sender},
    },
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use crate::{
    settings,
    system::{HEAR_RATE, System},
};

/// 3D-Speaker CAM++, Chinese and English, Apache-2.0.
pub const WHO_MODEL: &str = "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx";
const FILE: &str = "voice-id.txt";
const SETTING: &str = "only_my_voice";

/// At least this alike is the user. Measured with 26 people on 2026-12-19: of
/// sentences of 1.5 s, 0.9% of one's own are refused and 0.3% of others' taken.
const SURE: f32 = 0.45;
/// Between this and [`SURE`] it may be the user. It counts as no.
const MAYBE: f32 = 0.35;
/// The sentences read aloud must be this alike.
const SAME: f32 = 0.40;
/// A recording added later may sound different, but not like somebody else.
const STILL: f32 = 0.30;
/// A sentence read aloud must have this much sound.
const READ_AT_LEAST: usize = HEAR_RATE as usize * 3 / 2;
/// After so many misses in a row it begins again: the first may have been bad.
const MISSES: u32 = 3;
/// The first learning, and recordings added to it.
const MOST: usize = 4;
/// How many sentences a recording added later has.
const ADDED: usize = 3;
const READ: [&str; 6] = [
    "Every morning I open my notes and read them with a cup of tea.",
    "Please find the blue folder and put it next to the old pictures.",
    "The weather was warm, so we walked along the river until evening.",
    "Could you play some quiet music while I finish this long letter?",
    "My friend bought seven green apples and a large loaf of bread.",
    "When the work is done, close the window and tell me the time.",
];

const NOT_LEARNED: &str = "I have not learned your voice yet.";
const NO_MODEL: &str = "The Voice ID model is not installed.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Mine,
    /// Not sure. Counts as no.
    Unsure,
    Other,
    /// It could not be checked. Counts as no.
    Broken,
}

/// The same direction, with a length of one.
fn straight(mut print: Vec<f32>) -> Option<Vec<f32>> {
    let length = print.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !length.is_finite() || length < 1e-6 {
        return None;
    }
    print.iter_mut().for_each(|x| *x /= length);
    Some(print)
}

/// From -1 to 1. Both must be straight.
fn alike(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return -1.0;
    }
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn middle(prints: &[Vec<f32>]) -> Option<Vec<f32>> {
    let mut sum = prints.first()?.clone();
    for print in &prints[1..] {
        sum.iter_mut().zip(print).for_each(|(sum, x)| *sum += x);
    }
    straight(sum)
}

fn closest(known: &[Vec<f32>], print: &[f32]) -> f32 {
    known
        .iter()
        .map(|one| alike(one, print))
        .fold(-1.0, f32::max)
}

struct Learning {
    /// Added to what is known, instead of in its place.
    more: bool,
    prints: Vec<Vec<f32>>,
    misses: u32,
}

impl Learning {
    fn sentences(&self) -> usize {
        if self.more { ADDED } else { READ.len() }
    }
}

#[derive(Default)]
struct Inner {
    on: bool,
    /// The middle of each recording.
    known: Vec<Vec<f32>>,
    learning: Option<Learning>,
    /// What happened last, for the app window.
    note: String,
}

pub struct VoiceId {
    system: Arc<dyn System>,
    inner: Mutex<Inner>,
}

impl VoiceId {
    pub fn load(system: Arc<dyn System>) -> Self {
        let known = read_file(&*system).unwrap_or_default();
        // With a broken settings file nobody knows what was chosen. Then it
        // is on for a user whose voice was learned.
        let on = settings::on(&*system, SETTING).unwrap_or_else(|| {
            settings::trouble(&*system).is_some() && file(&*system).is_some_and(|f| f.exists())
        });
        Self {
            system,
            inner: Mutex::new(Inner {
                on,
                known,
                ..Inner::default()
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether only the user's voice may ask for something.
    pub fn on(&self) -> bool {
        self.lock().on
    }

    #[cfg(test)]
    pub fn learned(&self) -> bool {
        !self.lock().known.is_empty()
    }

    pub fn learning(&self) -> bool {
        self.lock().learning.is_some()
    }

    pub fn turn(&self, on: bool) -> Result<(), String> {
        let mut inner = self.lock();
        if on {
            ready(&*self.system)?;
            if inner.known.is_empty() {
                return Err(NOT_LEARNED.into());
            }
        }
        let word = if on { "on" } else { "off" };
        settings::set(&*self.system, &[(SETTING, Some(word.into()))])?;
        inner.on = on;
        inner.note.clear();
        Ok(())
    }

    /// Begin to learn the voice, or add a recording to it.
    pub fn learn(&self, more: bool) -> Result<(), String> {
        ready(&*self.system)?;
        let mut inner = self.lock();
        if more && inner.known.is_empty() {
            return Err(NOT_LEARNED.into());
        }
        if more && inner.known.len() >= MOST {
            return Err("I have enough recordings. Use \"Learn again\" instead.".into());
        }
        inner.note.clear();
        inner.learning = Some(Learning {
            more,
            prints: Vec::new(),
            misses: 0,
        });
        Ok(())
    }

    /// End learning. What was known before stays.
    pub fn cancel(&self, why: &str) {
        let mut inner = self.lock();
        if inner.learning.take().is_some() {
            inner.note = why.into();
        }
    }

    /// Forget the voice, which also turns Voice ID off.
    pub fn delete(&self) -> Result<(), String> {
        const WHY: &str = "I could not delete your voice.";
        let mut inner = self.lock();
        inner.learning = None;
        let file = file(&*self.system).ok_or(WHY)?;
        match fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(WHY.into()),
            _ => {}
        }
        inner.known.clear();
        inner.on = false;
        inner.note = "Your voice was deleted, and Voice ID is off.".into();
        settings::set(&*self.system, &[(SETTING, Some("off".into()))])
    }

    /// Whose voice this print is.
    pub fn whose(&self, print: Result<Vec<f32>, String>) -> Verdict {
        let Some(print) = print.ok().and_then(straight) else {
            return Verdict::Broken;
        };
        let inner = self.lock();
        if inner.known.iter().all(|one| one.len() != print.len()) {
            return Verdict::Broken;
        }
        match closest(&inner.known, &print) {
            alike if alike >= SURE => Verdict::Mine,
            alike if alike >= MAYBE => Verdict::Unsure,
            _ => Verdict::Other,
        }
    }

    /// Whether a sentence that was read aloud is long enough to learn from.
    pub fn long_enough(&self, sound: &[f32]) -> bool {
        let enough = sound.len() >= READ_AT_LEAST;
        if !enough {
            self.lock().note = "That was too short. Read the whole sentence.".into();
        }
        enough
    }

    /// The print of one sentence that was read aloud.
    pub fn heard(&self, print: Result<Vec<f32>, String>) {
        let mut guard = self.lock();
        let inner = &mut *guard;
        let Some(learning) = &mut inner.learning else {
            return;
        };
        let Some(print) = print.ok().and_then(straight) else {
            inner.learning = None;
            inner.note = "I could not check your voice. Try again.".into();
            return;
        };
        if let Some(middle) = middle(&learning.prints)
            && alike(&middle, &print) < SAME
        {
            learning.misses += 1;
            inner.note = if learning.misses >= MISSES {
                learning.prints.clear();
                learning.misses = 0;
                "The sentences do not sound like one voice, so I begin again. Is it noisy, or \
                 is someone else talking?"
            } else {
                "That sounded different. Read it once more."
            }
            .into();
            return;
        }
        learning.prints.push(print);
        learning.misses = 0;
        inner.note.clear();
        if learning.prints.len() < learning.sentences() {
            return;
        }
        let more = learning.more;
        let found = middle(&learning.prints);
        inner.learning = None;
        let Some(found) = found else {
            inner.note = "I could not learn your voice. Try again.".into();
            return;
        };
        let mut known = Vec::new();
        if more {
            if closest(&inner.known, &found) < STILL {
                inner.note =
                    "That did not sound like the voice I know, so I did not add it.".into();
                return;
            }
            known.clone_from(&inner.known);
        }
        known.push(found);
        inner.note = match write_file(&*self.system, &known) {
            Ok(()) => {
                inner.known = known;
                if more {
                    "Added. I know your voice a little better now."
                } else {
                    "I know your voice now."
                }
                .into()
            }
            Err(why) => why,
        };
    }

    /// For the app window. None of the numbers are in it.
    pub fn view(&self) -> Value {
        let why = ready(&*self.system).err();
        let inner = self.lock();
        json!({
            "on": inner.on,
            "learned": !inner.known.is_empty(),
            "canAdd": !inner.known.is_empty() && inner.known.len() < MOST,
            "why": why,
            "note": inner.note,
            "learning": inner.learning.as_ref().map(|learning| json!({
                "number": learning.prints.len() + 1,
                "of": learning.sentences(),
                "sentence": READ[learning.prints.len().min(READ.len() - 1)],
            })),
        })
    }
}

/// Whether Voice ID can work here, or why not.
pub fn ready(system: &dyn System) -> Result<(), String> {
    if !system.knows_voices() {
        return Err("Voice ID is not built on this system yet.".into());
    }
    match super::voice_folder(system) {
        Some(folder) if folder.join(WHO_MODEL).is_file() => Ok(()),
        _ => Err(NO_MODEL.into()),
    }
}

/// One line for `mikuda voice` and `mikuda doctor`.
pub fn in_words(system: &dyn System) -> String {
    if let Err(why) = ready(system) {
        return why;
    }
    let learned = read_file(system).is_some();
    let on = settings::on(system, SETTING) == Some(true);
    match (learned, on) {
        (true, true) => "Voice ID is on: spoken requests work only in your voice.",
        (true, false) => "Voice ID is off. Your voice is learned.",
        (false, true) => "Voice ID is on, but I cannot read your voice. Learn it again.",
        (false, false) => "Voice ID is off. Your voice is not learned.",
    }
    .into()
}

fn file(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join(FILE))
}

fn read_file(system: &dyn System) -> Option<Vec<Vec<f32>>> {
    let text = fs::read_to_string(file(system)?).ok()?;
    let sealed = BASE64_STANDARD.decode(text.trim()).ok()?;
    let kept: Value = serde_json::from_slice(&system.unseal(&sealed).ok()?).ok()?;
    // Prints of two models cannot be compared.
    if kept["model"] != WHO_MODEL {
        return None;
    }
    let known: Option<Vec<Vec<f32>>> = kept["voices"]
        .as_array()?
        .iter()
        .take(MOST)
        .map(|one| {
            let print: Option<Vec<f32>> = one
                .as_array()?
                .iter()
                .map(|x| x.as_f64().map(|x| x as f32))
                .collect();
            straight(print?)
        })
        .collect();
    known.filter(|known| !known.is_empty())
}

fn write_file(system: &dyn System, known: &[Vec<f32>]) -> Result<(), String> {
    const WHY: &str = "I could not keep your voice.";
    let text = json!({"model": WHO_MODEL, "voices": known}).to_string();
    let sealed = system.seal(text.as_bytes())?;
    let file = file(system).ok_or(WHY)?;
    settings::write_safely(&file, &BASE64_STANDARD.encode(sealed)).map_err(|_| WHY.into())
}

/// Makes a print of a sound.
pub trait Judge {
    /// Load it. Half a second.
    fn warm(&mut self) -> Result<(), String>;
    fn print(&mut self, sound: &[f32]) -> Result<Vec<f32>, String>;
    /// Not needed for now: give the memory back.
    fn rest(&mut self);
}

pub enum Check {
    Warm,
    Rest,
    Look { id: u64, sound: Vec<f32> },
}

pub type Print = (u64, Result<Vec<f32>, String>);

/// Each look gets exactly one answer.
pub fn run(judge: &mut dyn Judge, checks: &Receiver<Check>, prints: &Sender<Print>) {
    for check in checks {
        match check {
            // A problem is told when it matters.
            Check::Warm => {
                let _ = judge.warm();
            }
            Check::Rest => judge.rest(),
            Check::Look { id, sound } => {
                if prints.send((id, judge.print(&sound))).is_err() {
                    return;
                }
            }
        }
    }
}

struct Running {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The model, in a process of its own, so a fault in it cannot take Mikuda
/// down.
pub struct Apart {
    system: Arc<dyn System>,
    /// Mikuda itself, which is also that process.
    us: PathBuf,
    folder: PathBuf,
    running: Option<Running>,
}

const STOPPED: &str = "Voice ID stopped.";
/// No model makes a longer print.
const LONGEST: usize = 4096;

impl Apart {
    pub fn new(system: Arc<dyn System>, us: PathBuf, folder: PathBuf) -> Self {
        Self {
            system,
            us,
            folder,
            running: None,
        }
    }

    fn start(&self) -> Result<Running, String> {
        let mut child = Command::new(&self.us)
            .arg("who-process")
            .arg(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| STOPPED)?;
        self.system.keep_with_us(&child);
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(STOPPED)?;
        let mut running = Running {
            child,
            input,
            output: BufReader::new(output),
        };
        // An empty answer first means that it is ready.
        take(&mut running.output, LONGEST).map_err(|_| STOPPED)?;
        Ok(running)
    }
}

impl Judge for Apart {
    fn warm(&mut self) -> Result<(), String> {
        if self.running.is_none() {
            self.running = Some(self.start()?);
        }
        Ok(())
    }

    fn print(&mut self, sound: &[f32]) -> Result<Vec<f32>, String> {
        // If it crashed, once more with a new one.
        for _ in 0..2 {
            self.warm()?;
            let Some(running) = &mut self.running else {
                break;
            };
            if give(&mut running.input, sound).is_ok()
                && let Ok(print) = take(&mut running.output, LONGEST)
            {
                return Ok(print);
            }
            self.running = None;
        }
        Err(STOPPED.into())
    }

    fn rest(&mut self) {
        self.running = None;
    }
}

/// Numbers between the two processes: how many, then each one.
pub fn give(out: &mut impl Write, numbers: &[f32]) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(4 + numbers.len() * 4);
    bytes.extend((numbers.len() as u32).to_le_bytes());
    bytes.extend(numbers.iter().flat_map(|x| x.to_le_bytes()));
    out.write_all(&bytes)?;
    out.flush()
}

pub fn take(from: &mut impl Read, most: usize) -> std::io::Result<Vec<f32>> {
    let mut count = [0; 4];
    from.read_exact(&mut count)?;
    let count = u32::from_le_bytes(count) as usize;
    if count > most {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; count * 4];
    from.read_exact(&mut bytes)?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|x| f32::from_le_bytes(*x))
        .collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::pretend::Pretend;

    /// A print this far from the user's, in degrees.
    pub fn turned(degrees: f32) -> Vec<f32> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        vec![cos * 3.0, sin * 3.0]
    }

    /// Put the model "there", and give the desktop a folder of its own.
    pub fn install(desk: &Pretend) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        desk.world().folder = Some(dir.path().to_owned());
        desk.world().knows_voices = true;
        let voice = dir.path().join("voice");
        fs::create_dir_all(&voice).unwrap();
        fs::write(voice.join(WHO_MODEL), "pretend").unwrap();
        dir
    }

    fn desk() -> (Arc<Pretend>, tempfile::TempDir) {
        let desk = Arc::new(Pretend::new());
        let dir = install(&desk);
        (desk, dir)
    }

    pub fn learn(id: &VoiceId) {
        id.learn(false).unwrap();
        for degrees in [0.0, 5.0, -5.0, 3.0, -3.0, 0.0] {
            id.heard(Ok(turned(degrees)));
        }
        assert!(id.learned() && !id.learning());
    }

    #[test]
    fn it_learns_turns_on_and_is_kept_sealed() {
        let (desk, dir) = desk();
        let id = VoiceId::load(desk.clone());
        assert!(!id.on() && !id.learned());
        assert_eq!(id.turn(true).unwrap_err(), NOT_LEARNED);
        assert_eq!(id.learn(true).unwrap_err(), NOT_LEARNED);
        learn(&id);
        assert!(!id.on(), "the user turns it on");
        id.turn(true).unwrap();

        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        let kept = BASE64_STANDARD.decode(text).unwrap();
        assert!(!String::from_utf8_lossy(&kept).contains("voices"));
        let again = VoiceId::load(desk);
        assert!(again.on());
        for (degrees, verdict) in [
            (0.0, Verdict::Mine),
            (60.0, Verdict::Mine),
            (66.0, Verdict::Unsure),
            (80.0, Verdict::Other),
            (180.0, Verdict::Other),
        ] {
            assert_eq!(again.whose(Ok(turned(degrees))), verdict, "{degrees}");
        }
    }

    #[test]
    fn what_cannot_be_checked_is_never_the_user() {
        let (desk, dir) = desk();
        let id = VoiceId::load(desk.clone());
        assert_eq!(id.whose(Ok(turned(0.0))), Verdict::Broken, "not learned");
        learn(&id);
        id.turn(true).unwrap();
        for print in [
            Err("gone".into()),
            Ok(Vec::new()),
            Ok(vec![0.0, 0.0]),
            Ok(vec![f32::NAN, 1.0]),
            Ok(vec![1.0, 0.0, 0.0]),
        ] {
            assert_eq!(id.whose(print), Verdict::Broken);
        }
        // A voice file that cannot be read keeps it on, and takes nobody.
        fs::write(dir.path().join(FILE), "nonsense").unwrap();
        let again = VoiceId::load(desk.clone());
        assert!(again.on() && !again.learned());
        assert_eq!(again.whose(Ok(turned(0.0))), Verdict::Broken);
        // The same when the settings file is broken.
        fs::write(dir.path().join("settings.toml"), "what is this").unwrap();
        assert!(VoiceId::load(desk.clone()).on());
        fs::remove_file(dir.path().join(FILE)).unwrap();
        assert!(!VoiceId::load(desk).on(), "never had a voice");
    }

    #[test]
    fn two_voices_are_not_learned_as_one() {
        let (desk, _dir) = desk();
        let id = VoiceId::load(desk);
        id.learn(false).unwrap();
        id.heard(Ok(turned(0.0)));
        id.heard(Ok(turned(90.0)));
        assert!(id.view()["note"].as_str().unwrap().contains("different"));
        assert_eq!(id.view()["learning"]["number"], 2);
        id.heard(Ok(turned(90.0)));
        id.heard(Ok(turned(90.0)));
        assert_eq!(id.view()["learning"]["number"], 1, "it begins again");
        // A fault ends it, and nothing half learned is kept.
        id.heard(Err("gone".into()));
        assert!(!id.learning() && !id.learned());
    }

    #[test]
    fn a_recording_is_added_only_if_it_may_be_the_same_person() {
        let (desk, _dir) = desk();
        let id = VoiceId::load(desk);
        learn(&id);
        let add = |degrees| {
            id.learn(true).unwrap();
            for _ in 0..ADDED {
                id.heard(Ok(turned(degrees)));
            }
        };
        add(90.0);
        assert_eq!(id.whose(Ok(turned(90.0))), Verdict::Other);
        // With a cold.
        add(50.0);
        assert_eq!(id.whose(Ok(turned(90.0))), Verdict::Mine);
        assert_eq!(id.whose(Ok(turned(0.0))), Verdict::Mine);
        add(50.0);
        add(50.0);
        assert!(id.learn(true).is_err(), "enough");
    }

    #[test]
    fn learning_again_keeps_the_old_voice_until_it_is_done() {
        let (desk, _dir) = desk();
        let id = VoiceId::load(desk);
        learn(&id);
        id.turn(true).unwrap();
        id.learn(false).unwrap();
        id.heard(Ok(turned(120.0)));
        id.cancel("Stopped.");
        assert_eq!(id.whose(Ok(turned(0.0))), Verdict::Mine);
        assert!(id.on());
    }

    #[test]
    fn deleting_also_turns_it_off() {
        let (desk, dir) = desk();
        let id = VoiceId::load(desk.clone());
        learn(&id);
        id.turn(true).unwrap();
        id.delete().unwrap();
        assert!(!id.on() && !id.learned());
        assert!(!dir.path().join(FILE).exists());
        let again = VoiceId::load(desk);
        assert!(!again.on() && !again.learned());
    }

    #[test]
    fn without_the_model_it_cannot_be_turned_on() {
        let (desk, dir) = desk();
        let id = VoiceId::load(desk.clone());
        learn(&id);
        fs::remove_file(dir.path().join("voice").join(WHO_MODEL)).unwrap();
        assert_eq!(id.turn(true).unwrap_err(), NO_MODEL);
        assert_eq!(id.learn(false).unwrap_err(), NO_MODEL);
        desk.world().knows_voices = false;
        assert!(ready(&*desk).unwrap_err().contains("not built"));
    }

    #[test]
    fn numbers_cross_between_the_processes() {
        let mut pipe = Vec::new();
        give(&mut pipe, &[0.5, -1.0]).unwrap();
        assert_eq!(take(&mut &pipe[..], 2).unwrap(), [0.5, -1.0]);
        assert!(take(&mut &pipe[..], 1).is_err());
        assert!(take(&mut &pipe[..7], 2).is_err());
    }
}
