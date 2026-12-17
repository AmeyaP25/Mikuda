//! Instant commands from the words to what happens, on a pretend desktop and
//! in a temporary folder. Nothing real is touched.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, mpsc::channel},
};

use super::*;
use crate::{
    brain::Worker,
    door::Service,
    guard::{Hand, Press, Source, State, Whose},
    input::{Input, Key},
    pretend::{Drawer, Happens, Pretend, Screen, change, ms, rig, user},
    system::{Abilities, OpenWindow},
    window::story::Story,
};

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    instant: Instant,
    _dir: tempfile::TempDir,
    root: PathBuf,
    drawer: &'static Drawer,
}

fn explorer() -> OpenWindow {
    OpenWindow {
        id: "1".into(),
        title: "Work".into(),
        app: "explorer".into(),
        minimized: false,
        front: true,
    }
}

fn setup() -> Rig {
    let (desk, screen, guard) = rig();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let drawer = Drawer::kept(&root);
    {
        let mut world = desk.world();
        world.drawer = Some(drawer);
        world.folder = Some(root.join("data"));
        world.open = vec![explorer()];
    }
    let system: Arc<dyn System> = desk.clone();
    let timers = Arc::new(Timers::new(system.clone()));
    let instant = Instant::new(guard.clone(), system, timers);
    Rig {
        desk,
        screen,
        guard,
        instant,
        _dir: dir,
        root,
        drawer,
    }
}

impl Rig {
    /// A file in a work folder, selected in the pretend Explorer.
    fn select(&self, name: &str) -> PathBuf {
        let folder = self.root.join("work");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(name);
        fs::write(&file, "kept").unwrap();
        *self.drawer.selected.lock().unwrap() = Ok(vec![file.clone()]);
        file
    }

    fn run(&self, words: &str) -> Result<String, Trouble> {
        let order = self.instant.understand(words).expect(words);
        let ticket = self.guard.begin(Source::User).unwrap();
        let done = self.instant.run(ticket, order);
        if done.is_ok() {
            self.guard.finish(ticket);
        }
        done
    }

    fn inputs(&self) -> Vec<Input> {
        self.desk.world().inputs()
    }
}

fn confirm(number: u64) -> Happens {
    Happens::Click(Whose::User, Press::Confirm(number))
}

#[test]
fn a_risky_key_asks_first() {
    let rig = setup();
    rig.desk.later(ms(1000), confirm(1));
    assert!(rig.run("press delete").is_ok());
    assert_eq!(rig.screen.asked.lock().unwrap().len(), 1);
    let deletes = rig
        .inputs()
        .iter()
        .filter(|input| **input == Input::KeyDown(Key::Delete))
        .count();
    assert_eq!(deletes, 1);

    // Without a yes, nothing is pressed.
    let rig = setup();
    assert_eq!(rig.run("press delete"), Err(Trouble::Ended));
    assert!(rig.inputs().is_empty());
}

#[test]
fn keys_go_to_the_users_window_not_ours() {
    let rig = setup();
    {
        let mut world = rig.desk.world();
        world.ours = vec!["1".into()];
        world.open = vec![OpenWindow {
            id: "7".into(),
            title: "Notes".into(),
            app: "notepad".into(),
            minimized: false,
            front: true,
        }];
    }
    rig.run("save").unwrap();
    let acts = rig.desk.world().window_acts.clone();
    assert_eq!(acts.first(), Some(&(WindowAction::Show, "7".into())));
    assert!(!rig.inputs().is_empty());

    // With no window of the user's behind ours, nothing is pressed.
    let rig = setup();
    {
        let mut world = rig.desk.world();
        world.ours = vec!["1".into()];
        world.open.clear();
    }
    assert!(matches!(rig.run("save"), Err(Trouble::Refused(_))));
    assert!(rig.inputs().is_empty());
}

#[test]
fn a_delete_needs_a_real_confirm_and_can_be_undone() {
    let rig = setup();
    let file = rig.select("report.txt");
    rig.desk.later(ms(1000), confirm(1));
    let said = rig.run("delete these").unwrap();
    assert!(!file.exists(), "{said}");
    let question = rig.screen.asked.lock().unwrap()[0].1.clone();
    assert!(question.contains("Recycle Bin") && question.contains("report.txt"));
    assert!(
        rig.root
            .join("$bin")
            .join("work")
            .join("report.txt")
            .exists()
    );

    rig.run("undo").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "kept");
    assert!(rig.instant.understand("undo").is_none() || rig.run("undo").is_err());
}

#[test]
fn nothing_but_a_real_confirm_deletes() {
    let nobody: [fn(&Pretend); 4] = [
        |_| {},
        |desk| desk.later(ms(1000), Happens::Click(Whose::Program, Press::Confirm(1))),
        |desk| desk.later(ms(1000), Happens::Click(Whose::User, Press::Cancel(1))),
        |desk| desk.later(ms(1000), user(Hand::EscDown)),
    ];
    for (index, happens) in nobody.into_iter().enumerate() {
        let rig = setup();
        let file = rig.select("report.txt");
        happens(&rig.desk);
        assert!(rig.run("delete these").is_err(), "case {index}");
        assert!(file.exists(), "case {index}");
        assert!(!rig.root.join("$bin").exists(), "case {index}");
    }
}

#[test]
fn files_that_changed_while_asking_are_left_alone() {
    let rig = setup();
    let file = rig.select("report.txt");
    let changed = file.clone();
    rig.desk.later(
        ms(500),
        change(move |_| fs::write(&changed, "a longer text now").unwrap()),
    );
    rig.desk.later(ms(1000), confirm(1));
    assert!(matches!(rig.run("delete these"), Err(Trouble::Refused(_))));
    assert!(file.exists());
}

#[test]
fn a_harmless_file_action_needs_no_question() {
    let rig = setup();
    let file = rig.select("notes.txt");
    rig.run("copy this to my documents").unwrap();
    assert!(rig.screen.asked.lock().unwrap().is_empty());
    assert!(file.exists());
    assert!(rig.root.join("Documents").join("notes.txt").exists());
}

#[test]
fn a_timer_is_set_without_touching_anything() {
    let rig = setup();
    let said = rig.run("set a timer for 5 minutes").unwrap();
    assert!(said.contains('5'), "{said}");
    assert!(rig.inputs().is_empty());
}

/// The whole way, as a typed request goes.
fn worker(rig: &Rig, instant: Instant, request: &str) -> Arc<Story> {
    let story = Arc::new(Story::default());
    let worker = Worker {
        guard: rig.guard.clone(),
        service: Service::new(rig.guard.clone(), rig.screen.clone()),
        system: rig.desk.clone(),
        instant: Some(Arc::new(instant)),
        brains: false,
        story: story.clone(),
    };
    let (ask, requests) = channel();
    ask.send(request.to_owned()).unwrap();
    drop(ask);
    worker.run(&requests);
    story
}

#[test]
fn without_the_abilities_it_only_says_so() {
    let rig = setup();
    rig.desk.world().abilities = Abilities::NONE;
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    worker(&rig, instant, "press enter");
    assert!(rig.inputs().is_empty());
    assert_eq!(rig.screen.said.lock().unwrap().as_slice(), [NOT_ALLOWED]);
    assert_eq!(rig.guard.state(), State::Ready);

    // Words alone still work.
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    worker(&rig, instant, "set a timer for 2 minutes");
    assert_eq!(rig.screen.said.lock().unwrap().len(), 2);
}

#[test]
fn what_is_not_a_command_goes_nowhere_without_a_brain() {
    let rig = setup();
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    let story = worker(&rig, instant, "write me a poem about rain");
    assert!(rig.inputs().is_empty());
    assert_eq!(rig.screen.problems.lock().unwrap().len(), 1);
    assert_eq!(story.since(0).len(), 1, "only the request");
}
