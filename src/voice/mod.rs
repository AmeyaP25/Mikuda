//! Hearing and speaking. Everything runs on this PC. See
//! `docs/describe/voice.md`.
//!
//! It runs beside the window and the work. It may ask for work and stop it, but
//! it has no way to say yes to a question: only a real click can.

pub mod heard;
pub mod mouth;
pub mod settings;
mod split;
mod whisper;
#[allow(dead_code)] // Mac and Linux have no voice process yet.
pub mod words;

#[cfg(test)]
mod tests;

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel, sync_channel},
    },
    thread,
    time::Duration,
};

use crate::{
    brain::program,
    guard::{Guard, State},
    system::{Caught, HEAR_RATE, System},
    ui::{Panel, wording},
};
use heard::{Cut, Ears, FOLLOW, How, cut_in, follow_up, hint};
use mouth::{Kokoro, Mouth};
use settings::{Settings, TalkKey};
use split::{Splitter, Step, has_speech, loudness};
use whisper::{Job, Text};

const WHISPER: &str = "whisper-server";
const WHISPER_MODEL: &str = "ggml-base.en.bin";

/// The files of the voice.
pub const LIBRARY: &str = "sherpa-onnx-c-api.dll";
pub const MODEL: &str = "model.onnx";
pub const VOICES: &str = "voices.bin";
pub const TOKENS: &str = "tokens.txt";
pub const LIST: &str = "lexicon-us-en.txt";

/// The end of the last word, after the key is let go.
const TAIL: Duration = Duration::from_millis(200);
/// Whisper hears 30 seconds at once.
const LONGEST_HELD: usize = HEAR_RATE as usize * 28;
/// How much is looked through for "stop" while Mikuda talks, and how often.
const RECENT: usize = HEAR_RATE as usize * 22 / 10;
const LOOK: Duration = Duration::from_secs(1);
/// Before trying a microphone again that went away.
const AGAIN: Duration = Duration::from_secs(3);
/// The brain gets a request at the latest after this long.
const HANDED_OVER: Duration = Duration::from_secs(2);
/// Pieces that wait at most. More are lost, and the device never waits.
const PIECES: usize = 100;

fn whisper_folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.big_folder()?.join("whisper"))
}

fn voice_folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.big_folder()?.join("voice"))
}

/// What is not there yet, in plain words.
pub fn missing(system: &dyn System) -> Option<String> {
    let Some((ears, voice)) = whisper_folder(system).zip(voice_folder(system)) else {
        return Some("Voice is not built on this system yet.".into());
    };
    let files = [
        ears.join(program(WHISPER)),
        ears.join(WHISPER_MODEL),
        voice.join(LIBRARY),
        voice.join(MODEL),
        voice.join(VOICES),
        voice.join(TOKENS),
        voice.join(LIST),
    ];
    let gone = files.iter().find(|file| !file.is_file())?;
    Some(format!(
        "Voice is not installed: {} is missing.",
        gone.display()
    ))
}

struct Microphone {
    /// Closes it when dropped.
    _open: Box<dyn Send>,
    sound: Receiver<Caught>,
}

/// A recording while the talk key is down.
struct Held {
    sound: Vec<f32>,
    /// Set once the key was let go.
    until: Option<Duration>,
}

/// Something being said without the key.
struct Speaking {
    how: How,
    /// Already being turned into text, in case it is over.
    early: Option<(u64, Option<Result<String, String>>)>,
}

/// What the app window can change while Mikuda runs.
pub struct Controls {
    pub wake: AtomicBool,
    pub speak: AtomicBool,
    /// Down and up, as the talk key does.
    talk: Mutex<Option<Sender<bool>>>,
    /// Whether answers can be spoken here at all.
    pub can_speak: bool,
}

impl Controls {
    /// Switches with no microphone behind them.
    #[cfg(test)]
    pub fn for_tests(wake: bool, speak: bool) -> Self {
        Self {
            wake: AtomicBool::new(wake),
            speak: AtomicBool::new(speak),
            talk: Mutex::new(None),
            can_speak: true,
        }
    }

    /// The microphone button of the app window: like holding the talk key.
    pub fn talk(&self, down: bool) {
        if let Some(talk) = &*self.talk.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = talk.send(down);
        }
    }
}

/// Ids of sound that does not need to become text any more.
type Unwanted = Arc<Mutex<Vec<u64>>>;

struct Voice {
    system: Arc<dyn System>,
    guard: Arc<Guard>,
    panel: Panel,
    mouth: Option<Arc<Mouth>>,
    wake: bool,
    switches: Arc<Controls>,
    keys: Receiver<bool>,
    ask: Sender<String>,
    jobs: Sender<Job>,
    texts: Receiver<Text>,
    unwanted: Unwanted,

    microphone: Option<Microphone>,
    /// How often in a row it failed, and when to try again.
    gone: u32,
    again: Duration,

    held: Option<Held>,
    ears: Ears,
    splitter: Splitter,
    speaking: Option<Speaking>,
    /// Said, and waiting to become text.
    waiting: Vec<(u64, How)>,
    count: u64,
    /// Until when a follow-up needs no name.
    follow: Option<Duration>,
    recent: VecDeque<f32>,
    look: Option<u64>,
    looked: Duration,
    /// When a request was handed over that did not begin yet.
    asked: Option<Duration>,
    /// The guard shows that Mikuda listens because of us.
    listening: bool,
    level: f32,
}

impl Voice {
    fn tick(&mut self) {
        let now = self.system.now();
        self.switch();
        let audible = self.mouth.as_ref().is_some_and(|mouth| mouth.audible());
        self.watch_state();
        while let Ok(down) = self.keys.try_recv() {
            self.key(down, now);
        }
        self.look_after_microphone(now);
        self.take_sound(now, audible);
        if self
            .held
            .as_ref()
            .is_some_and(|held| held.until.is_some_and(|until| now >= until))
        {
            self.let_go(now);
        }
        while let Ok((id, text)) = self.texts.try_recv() {
            self.text(id, text, now);
        }
        self.look_for_stop(now, audible);
        self.show(now, audible);
        if let Some(mouth) = &self.mouth
            && mouth.trouble()
        {
            self.panel.tell(wording::NO_VOICE);
        }
    }

    /// Follow the switches of the app window.
    fn switch(&mut self) {
        let wake = self.switches.wake.load(Ordering::Relaxed);
        if wake != self.wake {
            self.wake = wake;
            if wake {
                let _ = self.jobs.send(Job::Warm);
            } else {
                // The microphone closes at once.
                self.forget();
            }
        }
        if let Some(mouth) = &self.mouth {
            mouth.mute(!self.switches.speak.load(Ordering::Relaxed));
        }
    }

    fn busy(&self) -> bool {
        matches!(self.guard.state(), State::Running | State::Asking)
    }

    /// Whether "stop" has something to stop: the work, or a job beside it.
    fn stoppable(&self) -> bool {
        self.busy() || self.guard.beside()
    }

    /// The user stopped, took over or types: nothing half heard may go on.
    fn watch_state(&mut self) {
        let state = self.guard.state();
        if matches!(state, State::Running | State::Asking) {
            self.asked = None;
        }
        if self.listening && state != State::Listening {
            self.listening = false;
            if matches!(state, State::Stopped | State::Paused | State::Typing) {
                self.forget();
                self.held = None;
            }
        }
        if matches!(state, State::Stopped | State::Paused) {
            self.ears.armed_until = None;
            // The last words may arrive a moment after the stop.
            // A timer that rings now is said all the same.
            if let Some(mouth) = &self.mouth
                && mouth.busy()
                && !self.panel.ringing()
            {
                mouth.cut();
            }
        }
    }

    fn forget(&mut self) {
        self.splitter.forget();
        self.cancel_early();
        self.speaking = None;
        self.waiting.clear();
        self.ears.armed_until = None;
        self.follow = None;
    }

    fn key(&mut self, down: bool, now: Duration) {
        if !down {
            if let Some(held) = &mut self.held {
                held.until = Some(now + TAIL);
            }
            return;
        }
        if let Some(mouth) = &self.mouth {
            mouth.cut();
            mouth.warm();
        }
        let _ = self.jobs.send(Job::Warm);
        self.splitter.forget();
        self.cancel_early();
        self.speaking = None;
        self.held = Some(Held {
            sound: Vec::new(),
            until: None,
        });
        // The key is worth another try at once.
        self.again = now;
    }

    /// Open only while the name is listened for or the key is held.
    fn look_after_microphone(&mut self, now: Duration) {
        let wanted = self.wake || self.held.is_some();
        if !wanted {
            self.microphone = None;
            self.gone = 0;
        } else if self.microphone.is_none() && now >= self.again {
            let (out, sound) = sync_channel(PIECES);
            match self.system.microphone(out) {
                Some(open) => self.microphone = Some(Microphone { _open: open, sound }),
                None => self.lost(now),
            }
        }
    }

    fn lost(&mut self, now: Duration) {
        self.microphone = None;
        self.gone += 1;
        // Once is a short gap, as when another device is plugged in.
        if self.gone == 1 {
            return;
        }
        self.again = now + AGAIN;
        self.forget();
        if self.held.take().is_some() || self.gone == 2 {
            self.panel.tell(wording::NO_MICROPHONE);
        }
    }

    fn take_sound(&mut self, now: Duration, audible: bool) {
        loop {
            let Some(microphone) = &self.microphone else {
                return;
            };
            match microphone.sound.try_recv() {
                Ok(Caught::Sound(piece)) => {
                    self.gone = 0;
                    self.piece(&piece, now, audible);
                }
                Ok(Caught::Gone) => return self.lost(now),
                Err(_) => return,
            }
        }
    }

    fn piece(&mut self, piece: &[f32], now: Duration, audible: bool) {
        self.level = loudness(piece);
        if let Some(held) = &mut self.held {
            held.sound.extend_from_slice(piece);
            if held.sound.len() >= LONGEST_HELD {
                held.until = Some(now);
            }
            return;
        }
        self.recent.extend(piece);
        let extra = self.recent.len().saturating_sub(RECENT);
        self.recent.drain(..extra);

        let step = self.splitter.push(piece);
        if step == Some(Step::Began) {
            let how = How {
                held: false,
                follow: self.follow.is_some() && !self.active(audible),
                over: audible,
                began: now,
            };
            self.speaking = Some(Speaking { how, early: None });
        }
        if let Some(speaking) = &mut self.speaking {
            speaking.how.over |= audible;
        }
        match step {
            Some(Step::Pause) => {
                let id = self.write(self.splitter.sound().to_vec());
                if let Some(speaking) = &mut self.speaking {
                    speaking.early = Some((id, None));
                }
            }
            Some(Step::GoesOn) => self.cancel_early(),
            Some(Step::Nothing) => {
                self.cancel_early();
                self.speaking = None;
            }
            Some(Step::End) => {
                let Some(speaking) = self.speaking.take() else {
                    return;
                };
                match speaking.early {
                    Some((_, Some(text))) => self.heard(text, speaking.how, now),
                    Some((id, None)) => self.waiting.push((id, speaking.how)),
                    None => {
                        let id = self.write(self.splitter.sound().to_vec());
                        self.waiting.push((id, speaking.how));
                    }
                }
            }
            Some(Step::Began) | None => {}
        }
    }

    /// Send sound off to become text.
    fn write(&mut self, sound: Vec<f32>) -> u64 {
        self.count += 1;
        let windows = self.system.windows();
        let hint = hint(windows.into_iter().map(|window| window.app));
        let id = self.count;
        let _ = self.jobs.send(Job::Write { id, sound, hint });
        id
    }

    fn cancel_early(&mut self) {
        if let Some(speaking) = &mut self.speaking
            && let Some((id, None)) = speaking.early.take()
        {
            let mut unwanted = self.unwanted.lock().unwrap_or_else(|e| e.into_inner());
            unwanted.push(id);
        }
    }

    /// The key was let go, and the last word is in.
    fn let_go(&mut self, now: Duration) {
        let Some(held) = self.held.take() else {
            return;
        };
        if !has_speech(&held.sound) {
            self.panel.tell(wording::HEARD_NOTHING);
            return;
        }
        let id = self.write(held.sound);
        let how = How {
            held: true,
            began: now,
            ..How::default()
        };
        self.waiting.push((id, how));
    }

    fn text(&mut self, id: u64, text: Result<String, String>, now: Duration) {
        if self.look == Some(id) {
            self.look = None;
            if let Ok(text) = text {
                self.cut_in(&text);
            }
        } else if let Some(at) = self.waiting.iter().position(|(other, _)| *other == id) {
            let (_, how) = self.waiting.remove(at);
            self.heard(text, how, now);
        } else if let Some(Speaking {
            early: Some((other, early)),
            ..
        }) = &mut self.speaking
            && *other == id
        {
            *early = Some(text);
        }
    }

    /// Decide what whole words mean.
    fn heard(&mut self, text: Result<String, String>, how: How, now: Duration) {
        let Ok(text) = text else {
            self.panel.tell(wording::NO_EARS);
            return;
        };
        let busy = self.stoppable();
        let own = self.mouth.as_ref().map(|mouth| mouth.own());
        let own = own.unwrap_or_default();
        match self.ears.hear(&text, how, busy, &own, now) {
            Some(heard::Voice::Command(request)) => self.request(request, now),
            Some(heard::Voice::Listening) => {
                self.quiet();
                if let Some(mouth) = &self.mouth {
                    mouth.warm();
                }
                if !self.wake {
                    // The microphone closes with the key.
                    self.ears.armed_until = None;
                }
            }
            Some(heard::Voice::Stop) => self.stop(busy),
            Some(heard::Voice::Bye) => {
                self.quiet();
                self.follow = None;
                self.ears.armed_until = None;
            }
            None if how.held => self.panel.tell(wording::HEARD_NOTHING),
            None => {}
        }
    }

    fn request(&mut self, request: String, now: Duration) {
        self.quiet();
        if let Some(mouth) = &self.mouth {
            mouth.warm();
        }
        // A new request changes course: the action in progress finishes,
        // then the old work ends. It also counts as resuming.
        if self.busy() {
            use crate::guard::Display;
            self.panel.step(wording::CHANGING);
        }
        self.guard.change_course();
        self.listening = false;
        self.asked = Some(now);
        self.follow = self.wake.then_some(now + FOLLOW);
        let _ = self.ask.send(request);
    }

    fn quiet(&self) {
        if let Some(mouth) = &self.mouth {
            mouth.cut();
        }
    }

    fn stop(&mut self, busy: bool) {
        self.quiet();
        self.follow = None;
        if busy {
            self.guard.stop();
        }
    }

    /// While Mikuda talks, its own voice hides where sentences begin and end.
    /// So the last moments are looked through, again and again.
    fn look_for_stop(&mut self, now: Duration, audible: bool) {
        let due = now.saturating_sub(self.looked) >= LOOK;
        if !audible || !due || self.look.is_some() || self.held.is_some() || !self.wake {
            return;
        }
        self.looked = now;
        let recent: Vec<f32> = self.recent.iter().copied().collect();
        // With headphones it is silent here.
        if has_speech(&recent) {
            self.look = Some(self.write(recent));
        }
    }

    fn cut_in(&mut self, text: &str) {
        let Some(mouth) = &self.mouth else { return };
        if !mouth.busy() {
            return;
        }
        match cut_in(text, &mouth.own()) {
            Some(Cut::Stop) => self.stop(self.stoppable()),
            Some(Cut::Quiet) => self.quiet(),
            Some(Cut::Name) => {
                self.quiet();
                // What came before the name is our own voice.
                self.splitter.keep_last(RECENT);
            }
            None => {}
        }
    }

    /// Whether Mikuda works or talks, so it is not the user's turn.
    fn active(&self, audible: bool) -> bool {
        let now = self.system.now();
        audible
            || self.busy()
            || self.mouth.as_ref().is_some_and(|mouth| mouth.busy())
            || self
                .asked
                .is_some_and(|at| now.saturating_sub(at) < HANDED_OVER)
    }

    fn show(&mut self, now: Duration, audible: bool) {
        let state = self.guard.state();
        let hearing = self.splitter.talking() || !self.waiting.is_empty();
        let paused = matches!(state, State::Paused | State::Stopped);
        let active = self.active(audible);
        let follow = follow_up(&mut self.follow, now, active, paused, hearing);
        if !hearing && self.ears.armed_until.is_some_and(|until| now >= until) {
            self.ears.armed_until = None;
        }
        let armed = self.ears.armed_until.is_some();
        // Only once sound really arrives: before that, words would be lost.
        let held = self.held.as_ref().is_some_and(|h| !h.sound.is_empty());
        let wanted = held || armed || follow;
        if wanted && !self.listening {
            self.listening = self.guard.listen(true);
        } else if !wanted && self.listening {
            self.listening = self.guard.listen(false);
        }
        let shown = held || ((armed || follow) && self.splitter.talking());
        self.panel
            .hearing(shown.then_some((self.level * 500.0).min(100.0) as u8));
    }
}

/// Voice, running beside everything else.
pub struct Running {
    over: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
    mouth: Option<Arc<Mouth>>,
    controls: Arc<Controls>,
}

impl Running {
    /// A typed request is on its way, so an answer is too.
    pub fn warm(&self) {
        if let Some(mouth) = &self.mouth {
            mouth.warm();
        }
    }

    pub fn controls(&self) -> &Arc<Controls> {
        &self.controls
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        if let Some(mouth) = &self.mouth {
            mouth.close();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Start hearing and speaking. Mikuda also works without it.
pub fn start(
    system: &Arc<dyn System>,
    guard: &Arc<Guard>,
    panel: &Panel,
    ask: Sender<String>,
) -> Result<Running, String> {
    if let Some(why) = missing(&**system) {
        return Err(why);
    }
    let settings = Settings::saved(&**system);
    let (ears, voice) = whisper_folder(&**system)
        .zip(voice_folder(&**system))
        .ok_or("Voice is not built on this system yet.")?;

    let mut mouth = None;
    // Made even when speaking is off, so it can be turned on. It loads the
    // voice only when it first speaks.
    if let Some(speaker) = system.speaker()
        && let Ok(us) = std::env::current_exe()
    {
        let ours = Mouth::new(system.clone(), speaker);
        ours.mute(!settings.speak);
        mouth::start(&ours, Kokoro::new(system.clone(), us, voice, settings.boy));
        panel.speak_with(ours.clone());
        mouth = Some(ours);
    }

    let (press, keys) = channel();
    let key = TalkKey::read(&settings.key).ok_or("The talk key is not a key I know.")?;
    if let Err(why) = system.talk_key(key, press.clone()) {
        eprintln!("{why} Choose another one: mikuda voice key ctrl+alt+m");
        panel.tell(wording::NO_KEY);
    }

    let (jobs, work) = channel();
    let (give, texts) = channel();
    let unwanted = Unwanted::default();
    {
        let (system, unwanted) = (system.clone(), unwanted.clone());
        thread::spawn(move || whisper::run(&system, &ears, &work, &give, &unwanted));
    }
    if settings.wake {
        let _ = jobs.send(Job::Warm);
    }

    let over = Arc::new(AtomicBool::new(false));
    let mut ours = Voice::new(
        system.clone(),
        guard.clone(),
        panel.clone(),
        mouth.clone(),
        settings.wake,
        (keys, ask, jobs, texts, unwanted),
    );
    let controls = Arc::new(Controls {
        wake: AtomicBool::new(settings.wake),
        speak: AtomicBool::new(settings.speak),
        talk: Mutex::new(Some(press)),
        can_speak: mouth.is_some(),
    });
    ours.switches = controls.clone();
    let (end, clock) = (over.clone(), system.clone());
    let thread = thread::spawn(move || {
        while !end.load(Ordering::Relaxed) {
            ours.tick();
            clock.sleep(Duration::from_millis(10));
        }
    });
    Ok(Running {
        over,
        thread: Some(thread),
        mouth,
        controls,
    })
}

/// The talk key, requests, sound that becomes text, and the text.
type Ends = (
    Receiver<bool>,
    Sender<String>,
    Sender<Job>,
    Receiver<Text>,
    Unwanted,
);

impl Voice {
    fn new(
        system: Arc<dyn System>,
        guard: Arc<Guard>,
        panel: Panel,
        mouth: Option<Arc<Mouth>>,
        wake: bool,
        (keys, ask, jobs, texts, unwanted): Ends,
    ) -> Self {
        Self {
            again: system.now(),
            looked: system.now(),
            system,
            guard,
            panel,
            mouth,
            wake,
            switches: Arc::new(Controls {
                wake: AtomicBool::new(wake),
                speak: AtomicBool::new(true),
                talk: Mutex::new(None),
                can_speak: false,
            }),
            keys,
            ask,
            jobs,
            texts,
            unwanted,
            microphone: None,
            gone: 0,
            held: None,
            ears: Ears::default(),
            splitter: Splitter::default(),
            speaking: None,
            waiting: Vec::new(),
            count: 0,
            follow: None,
            recent: VecDeque::new(),
            look: None,
            asked: None,
            listening: false,
            level: 0.0,
        }
    }
}
