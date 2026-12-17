//! The running program: the character on screen, and work beside it.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
    time::Duration,
};

use crate::{
    brain::Worker,
    door::{self, Service},
    guard::{Guard, State},
    mcp, system, trial,
    ui::{Panel, Ui, demo, draw::Writer, wording},
};

#[derive(Clone, PartialEq, Eq)]
pub enum Mode {
    Start,
    /// Show every state, and act on nothing.
    Demo,
    /// One of the `try` tasks.
    Try(String),
    /// Like `Start`, but a brain may use the mouse and keyboard although that
    /// was not tested yet.
    TryBrain,
    /// Started by another assistant, with no other Mikuda open.
    Tools,
}

pub fn run(mode: Mode) -> Result<(), String> {
    let system = system::shared();
    let panel = Panel::new(system.clone());
    let guard = Guard::new(system.clone(), Arc::new(panel.clone()));
    let guard = Arc::new(match mode {
        Mode::Try(_) | Mode::TryBrain => guard.for_trial(),
        _ => guard,
    });
    // The demo is for looking at, so it may be in screenshots.
    let stage = system.stage(mode != Mode::Demo)?;
    // The watchers also report the clicks on Mikuda.
    guard.start_watching()?;
    let writer = Writer::new(system.font());
    let mut ui = Ui::new(
        system.clone(),
        guard.clone(),
        panel.clone(),
        stage,
        Some(writer),
    );

    // Keeps stop and takeover working even if this window or the work hangs.
    let over = Arc::new(AtomicBool::new(false));
    let pump = {
        let (guard, panel, over) = (guard.clone(), panel.clone(), over.clone());
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                if matches!(guard.state(), State::Running | State::Asking) && !panel.alive() {
                    guard.fail(wording::STUCK_WINDOW);
                }
                thread::sleep(Duration::from_millis(5));
            }
        })
    };

    // Requests go to the brain, and other assistants come in by the door.
    let (ask, requests) = channel();
    let service = Service::new(guard.clone(), Arc::new(panel.clone()));
    let mut brain = None;
    let mut _door = None;
    if matches!(mode, Mode::Start | Mode::TryBrain | Mode::Tools) {
        _door = Some(door::open(&service, system.data_folder())?);
        ui.answers = true;
        let worker = Worker {
            guard: guard.clone(),
            service: service.clone(),
            system: system.clone(),
        };
        brain = Some(thread::spawn(move || worker.run(&requests)));
    }
    let gone = Arc::new(AtomicBool::new(false));
    if mode == Mode::Tools {
        let (service, gone) = (service.clone(), gone.clone());
        thread::spawn(move || {
            let input = std::io::stdin().lock();
            mcp::serve(&service, input, std::io::stdout(), mcp::Visitor::Outside);
            gone.store(true, Ordering::Relaxed);
        });
    }

    let start = system.now();
    let mut work = None;
    loop {
        let open = match mode {
            Mode::Demo => demo::frame(&mut ui, system.now().saturating_sub(start)),
            _ => ui.frame(),
        };
        if !open || gone.load(Ordering::Relaxed) {
            break;
        }
        if let Some(request) = ui.take_request() {
            let _ = ask.send(request);
        }
        // A moment for the character to appear first.
        if let Mode::Try(what) = &mode
            && work.is_none()
            && system.now().saturating_sub(start) >= Duration::from_secs(1)
        {
            let (guard, panel, what) = (guard.clone(), panel.clone(), what.clone());
            println!("Hands off. Touch the mouse or keyboard to pause me. Esc twice stops.");
            work = Some(thread::spawn(move || trial::work(&guard, &panel, &what)));
        }
        // Faster while our cursor moves.
        system.sleep(Duration::from_millis(if ui.busy { 8 } else { 16 }));
    }
    // Nothing may go on without the window.
    guard.stop();
    drop(ask);
    over.store(true, Ordering::Relaxed);
    let _ = pump.join();
    if let Some(brain) = brain {
        // This also ends the local model.
        let _ = brain.join();
    }
    if let Some(work) = work {
        let _ = work.join();
    }
    Ok(())
}
