//! Small commands to try N2 on the real computer, before there is a character
//! or a bar. There is no Confirm button yet, so anything risky is refused.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use crate::{
    act::{Action, Request, Seen, look, run as act},
    guard::{Display, Event, Guard, Hand, Inbox, Source, State, Ticket, Trouble},
    input::Button,
    system::{self, Launch},
};

/// Until N3 draws the window, there is nothing to show.
struct NoDisplay;

impl Display for NoDisplay {
    fn can_ask(&self) -> bool {
        false
    }

    fn ask(&self, _: u64, _: &str) -> bool {
        false
    }

    fn clear(&self) {}

    fn problem(&self, what: &str) {
        eprintln!("{what}");
    }
}

/// Show what the watchers notice, and do nothing else. Never which key.
pub fn watch() -> Result<(), String> {
    let system = system::current();
    let inbox = Inbox::default();
    system.watch(inbox.clone())?;
    println!("Watching for 20 seconds. Move, click, scroll and type.");
    let until = system.now() + Duration::from_secs(20);
    let (mut moves, mut last) = (0_u32, None);
    while system.now() < until {
        for event in inbox.take() {
            let text = match &event {
                Event::Hand {
                    from,
                    what: Hand::Move { .. },
                    ..
                } => {
                    moves += 1;
                    format!("{from:?} moved the mouse")
                }
                Event::Hand { from, what, .. } => format!("{from:?}: {what:?}"),
                other => format!("{other:?}"),
            };
            if last.as_ref() != Some(&text) {
                println!("{text}");
                last = Some(text);
            }
        }
        system.sleep(Duration::from_millis(10));
    }
    println!("Done. {moves} mouse moves.");
    Ok(())
}

pub fn windows() -> Result<(), String> {
    for window in system::current().windows() {
        let mark = match (window.front, window.minimized) {
            (true, _) => "in front",
            (_, true) => "minimized",
            _ => "",
        };
        println!("{mark:<10} {:<20} {}", window.app, window.title);
    }
    Ok(())
}

fn in_words(trouble: Trouble, guard: &Guard) -> String {
    match trouble {
        Trouble::Refused(why) => why,
        Trouble::Ended => match guard.state() {
            State::Paused => "Paused: you took over. I let go of everything.".into(),
            State::Stopped => "Stopped. I let go of everything.".into(),
            _ => "That task ended.".into(),
        },
    }
}

/// One action on the newest screenshot, only while Notepad is in front.
struct Steps<'a> {
    guard: &'a Guard,
    ticket: Ticket,
    seen: Seen,
}

impl Steps<'_> {
    fn in_notepad(&self) -> bool {
        self.seen
            .shot
            .front
            .as_ref()
            .is_some_and(|front| front.app.eq_ignore_ascii_case("notepad"))
    }

    fn do_one(&mut self, action: Action) -> Result<(), Trouble> {
        if !self.in_notepad() && !matches!(action, Action::Open(_)) {
            return Err(Trouble::Refused(
                "Notepad is not in front, so I did nothing.".into(),
            ));
        }
        let request = Request {
            action,
            shot: self.seen.shot.id,
            reason: String::new(),
        };
        self.seen = match act(self.guard, self.ticket, &request)? {
            Some(seen) => seen,
            None => look(self.guard, self.ticket)?,
        };
        Ok(())
    }

    /// A place in the Notepad window, as parts of the picture.
    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        let monitor = &self.seen.shot.monitor;
        let area = self
            .seen
            .shot
            .front
            .as_ref()
            .map_or(monitor.area, |f| f.area);
        let (px, py) = monitor.part(
            area.x + (area.width as f32 * x) as i32,
            area.y + (area.height as f32 * y) as i32,
        );
        (px.clamp(0.0, 1.0), py.clamp(0.0, 1.0))
    }
}

fn notepad(guard: &Guard, ticket: Ticket, what: &str) -> Result<(), Trouble> {
    guard.wait_for_hands_off(ticket)?;
    let seen = look(guard, ticket)?;
    let mut steps = Steps {
        guard,
        ticket,
        seen,
    };
    steps.do_one(Action::Open(Launch::App("notepad".into())))?;
    for _ in 0..50 {
        if steps.in_notepad() {
            break;
        }
        guard.wait(ticket, Duration::from_millis(100))?;
        steps.seen = look(guard, ticket)?;
    }
    // A new empty tab: Notepad may have opened the user's old text.
    steps.do_one(Action::Keys("Ctrl+N".into()))?;
    steps.do_one(Action::Click {
        at: steps.inside(0.5, 0.5),
        button: Button::Left,
        times: 1,
        name: "Text editor".into(),
    })?;
    let line = "Hello from Mikuda. বাংলা 😀 ";
    match what {
        "long" => steps.do_one(Action::Type(line.repeat(20))),
        "drag" => {
            steps.do_one(Action::Type(line.repeat(5)))?;
            for turn in 0..20 {
                let (a, b) = (steps.inside(0.2, 0.4), steps.inside(0.8, 0.6));
                let (from, to) = if turn % 2 == 0 { (a, b) } else { (b, a) };
                steps.do_one(Action::Drag {
                    from,
                    to,
                    name: "Text editor".into(),
                })?;
            }
            Ok(())
        }
        _ => steps.do_one(Action::Type(line.into())),
    }
}

pub fn run(what: &str) -> Result<(), String> {
    if !["notepad", "long", "drag"].contains(&what) {
        return Err("Use: mikuda try notepad, long or drag".into());
    }
    let guard = Arc::new(Guard::new(system::shared(), Arc::new(NoDisplay)).for_trial());
    guard.start_watching()?;
    println!("Hands off. Touch the mouse or keyboard to pause me. Esc twice stops.");
    let ticket = guard.begin(Source::User)?;

    // Stop and takeover work even while a step is busy.
    let over = Arc::new(AtomicBool::new(false));
    let pump = {
        let (guard, over) = (guard.clone(), over.clone());
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                guard.tick();
                thread::sleep(Duration::from_millis(5));
            }
        })
    };
    let done = notepad(&guard, ticket, what);
    if done == Err(Trouble::Ended) {
        thread::sleep(Duration::from_millis(600));
    }
    let done = done.map_err(|trouble| in_words(trouble, &guard));
    guard.finish(ticket);
    over.store(true, Ordering::Relaxed);
    let _ = pump.join();
    done.map(|()| println!("Done."))
}
