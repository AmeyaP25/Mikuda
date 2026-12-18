//! Whole conversations with a pretend microphone, pretend speakers and text
//! that the test makes up.

use super::*;
use crate::system::Speaker;
use crate::{
    guard::{Hand, Press, Source, Trouble, Whose},
    pretend::{Happens, Loud, Pretend, hum, ms, user},
};

const QUIET: f32 = 0.001;
const SPEECH: f32 = 0.05;

struct Rig {
    desk: Arc<Pretend>,
    guard: Arc<Guard>,
    panel: Panel,
    loud: Arc<Loud>,
    mouth: Arc<Mouth>,
    voice: Voice,
    keys: Sender<bool>,
    requests: Receiver<String>,
    work: Receiver<Job>,
    give: Sender<Text>,
    unwanted: Unwanted,
    /// What Whisper makes of any sound.
    hears: &'static str,
    /// How many times it was asked, and how long the last sound was.
    asked: usize,
    length: usize,
}

fn rig(wake: bool) -> Rig {
    let desk = Arc::new(Pretend::new());
    desk.world().frozen = true;
    let system: Arc<dyn System> = desk.clone();
    let panel = Panel::new(system.clone());
    let guard = Arc::new(Guard::new(system.clone(), Arc::new(panel.clone())));
    guard.start_watching().unwrap();
    let loud = Arc::new(Loud::default());
    let mouth = Mouth::new(system.clone(), loud.clone());
    panel.speak_with(mouth.clone());
    let (keys, pressed) = channel();
    let (ask, requests) = channel();
    let (jobs, work) = channel();
    let (give, texts) = channel();
    let unwanted = Unwanted::default();
    let voice = Voice::new(
        system,
        guard.clone(),
        panel.clone(),
        Some(mouth.clone()),
        wake,
        (pressed, ask, jobs, texts, unwanted.clone()),
    );
    let mut rig = Rig {
        desk,
        guard,
        panel,
        loud,
        mouth,
        voice,
        keys,
        requests,
        work,
        give,
        unwanted,
        hears: "",
        asked: 0,
        length: 0,
    };
    rig.sound(QUIET, 50);
    rig
}

impl Rig {
    fn tick(&mut self) {
        self.voice.tick();
        for job in self.work.try_iter() {
            if let Job::Write { id, sound, .. } = job {
                let wanted = !self.unwanted.lock().unwrap().contains(&id);
                self.asked += 1;
                self.length = sound.len();
                let text = if wanted { self.hears } else { "" };
                self.give.send((id, Ok(text.into()))).unwrap();
            }
        }
    }

    /// So many pieces of 20 ms. They are lost while the microphone is closed.
    fn sound(&mut self, level: f32, count: usize) {
        for n in 0..count {
            // Real speech has gaps, and a fan has none.
            let gap = level == SPEECH && n % 5 == 4;
            let level = if gap { 0.006 } else { level };
            let out = {
                let mut world = self.desk.world();
                world.clock += ms(20);
                world.microphone.clone()
            };
            if let Some(out) = out {
                let _ = out.try_send(Caught::Sound(hum(level)));
            }
            self.tick();
        }
    }

    /// Somebody says this, and is quiet for a second.
    fn says(&mut self, words: &'static str) -> Option<String> {
        self.hears = words;
        self.sound(SPEECH, 40);
        self.sound(QUIET, 50);
        self.requests.try_recv().ok()
    }

    /// The brain does a request and says something. Its sound plays on.
    fn answers(&mut self, words: &str) {
        let ticket = self.guard.begin_talking().unwrap();
        self.tick();
        crate::guard::Display::say(&self.panel, words);
        self.guard.finish(ticket);
        while self.mouth.one(&mut Beep, Duration::ZERO) && self.loud.heard() == 0 {}
        self.tick();
    }

    fn open(&self) -> bool {
        self.desk.world().microphone.is_some()
    }
}

struct Beep;

impl mouth::Maker for Beep {
    fn warm(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn make(&mut self, _: &str) -> Result<Vec<f32>, String> {
        Ok(vec![0.1; 100])
    }
}

#[test]
fn the_microphone_is_open_only_while_the_key_is_held() {
    let mut rig = rig(false);
    assert!(!rig.open());
    assert_eq!(rig.desk.world().opened_microphone, 0);

    rig.keys.send(true).unwrap();
    rig.tick();
    assert!(rig.open());
    rig.hears = " Open Notepad.\n";
    rig.sound(QUIET, 5);
    assert_eq!(rig.guard.state(), State::Listening);
    rig.sound(SPEECH, 40);
    assert_eq!(rig.asked, 0, "not before the key is let go");
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 15);
    assert!(!rig.open());
    assert_eq!(rig.requests.try_recv().unwrap(), "Open Notepad");
    assert_eq!(rig.guard.state(), State::Ready);
    // Nothing is listened for afterwards.
    rig.sound(QUIET, 200);
    assert_eq!(rig.desk.world().opened_microphone, 1);
}

#[test]
fn silence_is_never_turned_into_words() {
    let mut rig = rig(false);
    rig.hears = "Thanks for watching!";
    rig.keys.send(true).unwrap();
    rig.sound(QUIET, 60);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 20);
    assert_eq!(rig.asked, 0);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn without_the_name_nothing_happens() {
    let mut rig = rig(true);
    assert!(rig.open());
    assert_eq!(rig.says("Open the window, please."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    let request = rig.says("Hey Mikuda, open Figma.");
    assert_eq!(request.as_deref(), Some("open Figma"));
}

#[test]
fn the_request_may_come_after_the_name() {
    let mut rig = rig(true);
    assert_eq!(rig.says("Hey Mikuda."), None);
    assert_eq!(rig.guard.state(), State::Listening);
    let request = rig.says("Open Figma.");
    assert_eq!(request.as_deref(), Some("Open Figma"));

    rig.says("Hey Mikuda.");
    rig.sound(QUIET, 450);
    assert_eq!(rig.guard.state(), State::Ready);
    assert_eq!(rig.says("Open Figma."), None, "too late");
}

#[test]
fn a_short_pause_does_not_cut_a_sentence_in_two() {
    let mut rig = rig(true);
    rig.hears = "Hey Mikuda, open";
    rig.sound(SPEECH, 40);
    rig.sound(QUIET, 25);
    assert_eq!(rig.asked, 1, "already during the pause");
    let half = rig.length;
    let request = rig.says("Hey Mikuda, open the calculator.");
    assert_eq!(request.as_deref(), Some("open the calculator"));
    assert_eq!(rig.asked, 2);
    assert!(rig.length > half + 40 * crate::system::PIECE);
}

#[test]
fn a_follow_up_needs_no_name_until_it_closes() {
    let mut rig = rig(true);
    assert!(rig.says("Hey Mikuda, what time is it?").is_some());
    rig.answers("It is ten past nine.");
    rig.sound(QUIET, 10);
    assert_eq!(rig.guard.state(), State::Ready, "still talking");
    rig.loud.end();
    rig.sound(QUIET, 50);
    assert_eq!(rig.guard.state(), State::Listening);
    assert_eq!(rig.says("Thank you."), None);
    let next = rig.says("And what day is it?");
    assert_eq!(next.as_deref(), Some("And what day is it?"));

    rig.answers("It is Friday.");
    rig.loud.end();
    rig.sound(QUIET, 50);
    assert_eq!(rig.says("Bye."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    assert_eq!(rig.says("Open the door."), None, "not for Mikuda");
}

#[test]
fn taking_over_closes_the_conversation() {
    let mut rig = rig(true);
    assert!(rig.says("Hey Mikuda, open Figma.").is_some());
    // It acts, and the user takes the mouse.
    rig.guard.begin(Source::User).unwrap();
    rig.tick();
    rig.desk.now_happens(user(Hand::Press {
        on_mikuda: false,
        at: (0, 0),
    }));
    rig.sound(QUIET, 100);
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(rig.says("I think we can close it."), None);
    assert_eq!(rig.guard.state(), State::Paused);
    // Called by name it starts again: the user asks for something new.
    assert!(rig.says("Hey Mikuda, close it.").is_some());
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn stop_alone_stops_only_running_work() {
    let mut rig = rig(true);
    assert_eq!(rig.says("Stop."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    rig.guard.begin(Source::User).unwrap();
    assert_eq!(rig.says("Stop!"), None);
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn stop_alone_also_stops_a_job_beside_the_chat() {
    let mut rig = rig(true);
    rig.guard.set_beside(true);
    let before = rig.guard.stops();
    assert_eq!(rig.says("Stop."), None);
    assert_eq!(rig.guard.stops(), before + 1);
}

#[test]
fn a_voice_never_says_yes() {
    for (wake, words) in [
        (true, "Hey Mikuda, yes, confirm."),
        (true, "Yes."),
        (false, "Confirm."),
    ] {
        let mut rig = rig(wake);
        // The window must be alive to ask.
        let guard = rig.guard.clone();
        let ticket = guard.begin(Source::User).unwrap();
        let asking = thread::spawn(move || guard.ask(ticket, "Delete 3 files"));
        while rig.guard.state() != State::Asking && !asking.is_finished() {
            thread::sleep(ms(1));
        }
        if !wake {
            rig.keys.send(true).unwrap();
        }
        rig.says(words);
        if !wake {
            rig.keys.send(false).unwrap();
            rig.sound(QUIET, 20);
        }
        rig.guard.stop();
        assert!(asking.join().unwrap().is_err(), "{words}");
        assert!(rig.desk.world().sent.is_empty());
    }
}

#[test]
fn it_can_be_cut_off_while_it_talks() {
    for (words, state) in [
        ("is open now stop", State::Stopped),
        ("is open now wait", State::Running),
        ("is open now hey Mikuda", State::Running),
    ] {
        let mut rig = rig(true);
        rig.guard.begin_talking().unwrap();
        crate::guard::Display::say(&rig.panel, "The door is open now. ");
        while rig.mouth.one(&mut Beep, Duration::ZERO) && rig.loud.heard() == 0 {}
        // It hears itself, again and again.
        rig.hears = "The door is open now.";
        rig.sound(SPEECH, 100);
        assert!(rig.mouth.busy());
        rig.hears = words;
        rig.sound(SPEECH, 60);
        assert!(!rig.mouth.busy(), "{words}");
        assert_eq!(rig.guard.state(), state, "{words}");
        assert!(rig.requests.try_recv().is_err());
    }
}

#[test]
fn the_talk_key_silences_it_at_once() {
    let mut rig = rig(false);
    rig.answers("A long story.");
    assert!(rig.mouth.busy());
    rig.keys.send(true).unwrap();
    rig.tick();
    assert!(!rig.mouth.busy());
}

#[test]
fn every_ending_silences_it() {
    let ends: [fn(&Guard); 3] = [
        |guard| guard.stop(),
        |guard| guard.press(Whose::User, Press::Stop),
        |guard| {
            guard.begin_talking().unwrap();
        },
    ];
    for end in ends {
        let mut rig = rig(false);
        rig.answers("A long story. With more. And more.");
        assert!(rig.mouth.busy());
        end(&rig.guard);
        assert!(!rig.mouth.busy());
        assert!(!rig.loud.playing());
    }
}

#[test]
fn words_that_arrive_after_a_stop_are_not_spoken() {
    let mut rig = rig(false);
    rig.guard.begin_talking().unwrap();
    rig.guard.stop();
    crate::guard::Display::say(&rig.panel, "I will now. ");
    rig.tick();
    assert!(!rig.mouth.busy());
}

#[test]
fn stopping_while_listening_throws_the_words_away() {
    let mut rig = rig(false);
    rig.hears = "Delete everything.";
    rig.keys.send(true).unwrap();
    rig.sound(SPEECH, 40);
    for at in [0, 100] {
        let at = rig.desk.world().clock + ms(at);
        rig.desk.world().clock = at;
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscDown));
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscUp));
    }
    rig.tick();
    assert_eq!(rig.guard.state(), State::Stopped);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 30);
    assert!(rig.requests.try_recv().is_err());
    assert_eq!(rig.guard.state(), State::Stopped);
    assert!(!rig.open());
}

#[test]
fn listening_does_not_let_a_tool_resume() {
    let rig = rig(false);
    let ticket = rig.guard.begin(Source::User).unwrap();
    rig.desk.now_happens(user(Hand::Key));
    assert_eq!(rig.guard.check(ticket), Err(Trouble::Ended));
    assert!(rig.guard.listen(true));
    assert!(rig.guard.begin(Source::Tool).is_err());
    assert!(!rig.guard.listen(false));
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.guard.begin(Source::Tool).is_err());
    // The same after typing that was cancelled.
    rig.guard.listen(true);
    rig.guard.start_typing();
    rig.guard.end_typing(false);
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn a_microphone_that_goes_away_is_tried_again() {
    let mut rig = rig(true);
    let gone = |rig: &Rig| {
        let out = rig.desk.world().microphone.clone();
        out.unwrap().send(Caught::Gone).unwrap();
    };
    gone(&rig);
    rig.sound(QUIET, 2);
    assert!(rig.open(), "a short gap");
    rig.sound(QUIET, 5);
    gone(&rig);
    rig.tick();
    rig.tick();
    gone(&rig);
    rig.sound(QUIET, 2);
    assert!(!rig.open());
    rig.sound(QUIET, 160);
    assert!(rig.open());
}

/// With the real files of the voice and of Whisper, but no microphone and no
/// speakers. Build first, then: `cargo test -- --ignored real_files --nocapture`
#[test]
#[ignore = "needs the downloaded files, and some seconds"]
fn real_files_understand_each_other() {
    use mouth::Maker;
    use std::time::Instant;

    let system: Arc<dyn System> = crate::system::shared();
    assert_eq!(missing(&*system), None);
    let us = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/release")
        .join(program("mikuda"));
    let start = Instant::now();
    let folder = whisper_folder(&*system).unwrap();
    let whisper = whisper::Whisper::start(&*system, &folder).unwrap();
    println!("Whisper is ready after {:?}", start.elapsed());
    for boy in [false, true] {
        let folder = voice_folder(&*system).unwrap();
        let mut kokoro = Kokoro::new(system.clone(), us.clone(), folder, boy);
        let start = Instant::now();
        kokoro.warm().unwrap();
        println!("The voice is ready after {:?}", start.elapsed());
        for (said, order) in [
            ("Hey Mikuda, open the calculator.", "calculator"),
            ("Hey Mikuda, scroll down.", "scroll down"),
            ("Hey Mikuda, switch to Figma.", "to figma"),
        ] {
            let start = Instant::now();
            let sound = kokoro.make(said).unwrap();
            let spoken = start.elapsed();
            // From 24,000 to 16,000 samples a second, in a quiet room.
            let heard = |n: usize| {
                let at = n * 3 / 2;
                let next = if n.is_multiple_of(2) { at } else { at + 1 };
                (sound[at] + sound.get(next).copied().unwrap_or(0.0)) / 2.0
            };
            let mut room = vec![0.0005; 16_000];
            room.extend((0..sound.len() * 2 / 3).map(heard));
            room.extend(vec![0.0005; 24_000]);
            let mut splitter = Splitter::default();
            let mut texts = Vec::new();
            for piece in room.chunks(crate::system::PIECE) {
                if splitter.push(piece) == Some(Step::End) {
                    let start = Instant::now();
                    let text = whisper
                        .write(splitter.sound(), &hint(["Figma".into()]))
                        .unwrap();
                    println!(
                        "boy {boy}: {said:?} made in {spoken:?}, heard as {text:?} in {:?}",
                        start.elapsed()
                    );
                    texts.push(text);
                }
            }
            assert_eq!(texts.len(), 1, "{texts:?}");
            let got = Ears::default().hear(&texts[0], How::default(), false, "", Duration::ZERO);
            let Some(heard::Voice::Command(got)) = got else {
                panic!("{said} became {texts:?}");
            };
            // It may hear "switched" for "switch", which a brain understands.
            assert!(got.to_lowercase().ends_with(order), "{got}");
        }
    }
}

#[test]
fn a_new_request_by_name_while_acting_changes_course_after_the_action() {
    let mut rig = rig(true);
    let ticket = rig.guard.begin(Source::User).unwrap();
    // An action runs.
    rig.guard.hands_off(ticket).unwrap();
    assert_eq!(
        rig.says("Hey Mikuda, no, dogs instead."),
        Some("no, dogs instead".into())
    );
    // The action in progress may finish; the bar says what comes.
    assert!(rig.guard.check(ticket).is_ok());
    assert_eq!(rig.panel.now().2.as_deref(), Some(wording::CHANGING));
    assert!(rig.guard.between_actions(ticket).is_err());
    assert!(rig.guard.changed_course(ticket));
    assert_eq!(rig.guard.state(), State::Ready);
}
