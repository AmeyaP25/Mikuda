//! Instant commands from the words to what happens, on a pretend desktop and
//! in a temporary folder. Nothing real is touched.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool, mpsc::channel},
};

use super::*;
use crate::{
    brain::Worker,
    door::Service,
    guard::{Hand, Press, Source, State, Whose},
    history::History,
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
    worker_with(rig, instant, &[request], false).0
}

/// The same for several requests, with the history kept in the rig's folder.
fn worker_with(
    rig: &Rig,
    instant: Instant,
    requests: &[&str],
    answer_only: bool,
) -> (Arc<Story>, Arc<History>) {
    worker_showing(rig, instant, requests, answer_only, Arc::default(), false)
}

fn worker_showing(
    rig: &Rig,
    instant: Instant,
    requests: &[&str],
    answer_only: bool,
    showing: Arc<crate::brain::Showing>,
    brains: bool,
) -> (Arc<Story>, Arc<History>) {
    let story = Arc::new(Story::default());
    let history = Arc::new(History::new(&*rig.desk));
    let worker = Worker {
        guard: rig.guard.clone(),
        service: Service::new(rig.guard.clone(), rig.screen.clone()),
        system: rig.desk.clone(),
        instant: Some(Arc::new(instant)),
        brains,
        story: story.clone(),
        history: history.clone(),
        answer_only: Arc::new(AtomicBool::new(answer_only)),
        showing,
        routines: Arc::new(crate::routines::Routines::new(&*rig.desk)),
        controls: None,
    };
    // One at a time, as the user would: queued ones count only the newest.
    for request in requests {
        let (ask, asked) = channel();
        ask.send((*request).to_owned()).unwrap();
        drop(ask);
        worker.run(&asked);
    }
    (story, history)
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

fn video(name: &str, address: &str, y: i32) -> crate::system::Thing {
    crate::system::Thing {
        kind: "link",
        name: name.into(),
        address: Some(address.into()),
        keys: None,
        area: crate::screen::Rect {
            x: 200,
            y,
            width: 300,
            height: 40,
        },
    }
}

fn plain_instant(rig: &Rig) -> Instant {
    let system: Arc<dyn System> = rig.desk.clone();
    Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    )
}

#[test]
fn one_clear_name_on_the_screen_is_clicked_with_no_brain() {
    let rig = setup();
    rig.desk.world().things = vec![
        video(
            "Funny Cats Compilation 2024",
            "https://youtube.com/watch?v=1",
            200,
        ),
        video("Dogs being dogs", "https://youtube.com/watch?v=2", 300),
    ];
    let story = worker(
        &rig,
        plain_instant(&rig),
        "Open the funny cat compilation video.",
    );
    let clicks = rig
        .inputs()
        .iter()
        .filter(|input| matches!(input, Input::ButtonDown(_)))
        .count();
    assert_eq!(clicks, 1);
    // It clicked the middle of the first video: x 350, y 220.
    assert!(
        rig.inputs().contains(&Input::MoveTo(350, 220)),
        "{:?}",
        rig.inputs()
    );
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(
        said.iter().any(|s| s.starts_with("Opened \"Funny Cats")),
        "{said:?}"
    );
    assert_eq!(story.since(0).len(), 2);
    assert!(rig.screen.problems.lock().unwrap().is_empty());
}

#[test]
fn an_unclear_name_is_left_to_the_brain() {
    let rig = setup();
    rig.desk.world().things = vec![
        video(
            "Funny Cats Compilation",
            "https://youtube.com/watch?v=1",
            200,
        ),
        video("Funny Cats Fails", "https://youtube.com/watch?v=3", 300),
    ];
    worker(&rig, plain_instant(&rig), "open funny cats");
    assert!(rig.inputs().is_empty());
    // With no brain in this test, it says it does not know the command.
    assert_eq!(rig.screen.problems.lock().unwrap().len(), 1);
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn a_risky_name_still_asks_first_with_no_brain() {
    let rig = setup();
    let mut button = video("Delete account", "", 200);
    button.kind = "button";
    button.address = None;
    rig.desk.world().things = vec![button];
    worker(&rig, plain_instant(&rig), "click delete account");
    let asked = rig.screen.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].1.contains("Delete account"), "{asked:?}");
    // Without a yes, nothing is clicked.
    assert!(
        !rig.inputs()
            .iter()
            .any(|input| matches!(input, Input::ButtonDown(_)))
    );
}

fn listed(name: &str) -> crate::system::Thing {
    crate::system::Thing {
        kind: "button",
        name: name.into(),
        address: None,
        keys: None,
        area: crate::screen::Rect {
            x: 300,
            y: 200,
            width: 100,
            height: 30,
        },
    }
}

#[test]
fn saved_steps_are_done_again_with_no_brain() {
    use crate::routines::Routines;
    let rig = setup();
    rig.desk.world().things = vec![listed("Export")];
    let steps = vec![
        serde_json::json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
        serde_json::json!({"action": "click", "name": "Export"}),
    ];
    assert!(Routines::new(&*rig.desk).keep("notepad", "export the picture for the web", steps));
    let story = worker(&rig, rig_instant(&rig), "Export the picture for the web.");
    let pressed: Vec<Input> = rig.inputs();
    assert!(
        pressed.contains(&Input::KeyDown(Key::Char('e'))),
        "{pressed:?}"
    );
    assert!(pressed.contains(&Input::MoveTo(350, 215)), "{pressed:?}");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(said.iter().any(|s| s.contains("with no brain")), "{said:?}");
    assert!(
        story
            .since(0)
            .iter()
            .any(|line| line.text.contains("with no brain"))
    );
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn saved_steps_that_do_not_work_any_more_are_dropped_and_go_to_the_brain() {
    use crate::routines::Routines;
    let rig = setup();
    let steps = vec![
        serde_json::json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
        serde_json::json!({"action": "click", "name": "Export"}),
    ];
    assert!(Routines::new(&*rig.desk).keep("notepad", "export the picture for the web", steps));
    // The app changed: no "Export" any more.
    worker(&rig, rig_instant(&rig), "export the picture for the web");
    assert!(
        !rig.inputs()
            .iter()
            .any(|input| matches!(input, Input::ButtonDown(_)))
    );
    // This test asks no brain, so it says so.
    assert!(
        rig.screen
            .problems
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("asks no brain"))
    );
    assert!(
        Routines::new(&*rig.desk)
            .find("notepad", "export the picture for the web")
            .is_none()
    );
    // And "forget saved steps" says how many there were.
    assert!(Routines::new(&*rig.desk).keep(
        "notepad",
        "a",
        vec![serde_json::json!({"action": "keys", "keys": "Ctrl+S"})]
    ));
    worker(&rig, rig_instant(&rig), "forget the saved steps");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(said.iter().any(|s| s.contains("of 1 request")), "{said:?}");
    assert!(Routines::new(&*rig.desk).find("notepad", "a").is_none());
}

fn rig_instant(rig: &Rig) -> Instant {
    let system: Arc<dyn System> = rig.desk.clone();
    Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    )
}

#[test]
fn answer_only_never_acts_and_every_task_goes_in_the_history() {
    let rig = setup();
    let (_, history) = worker_with(&rig, plain_instant(&rig), &["press enter"], true);
    assert!(rig.inputs().is_empty(), "answer only never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::ANSWER_ONLY]
    );
    let (_, history_again) = worker_with(
        &rig,
        plain_instant(&rig),
        &["press enter", "set a timer for 2 minutes"],
        false,
    );
    assert!(!rig.inputs().is_empty(), "without it, it acts");
    // Kept in the folder, so all three are there.
    let all = history_again.all();
    assert_eq!(all.len(), 3);
    assert_eq!(all[2].request, "press enter");
    assert_eq!(all[2].answer, crate::brain::ANSWER_ONLY);
    assert_eq!(all[0].brain, "instant");
    assert_eq!(all[0].how, "finished");
    drop(history);
}

#[test]
fn show_only_once_changes_nothing_and_then_lets_go() {
    let rig = setup();
    let showing = Arc::new(crate::brain::Showing::default());
    showing.once.store(true, Ordering::Relaxed);
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing.clone(),
        false,
    );
    assert!(rig.inputs().is_empty(), "show only never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::SHOW_ONLY]
    );
    assert!(!showing.once.load(Ordering::Relaxed), "only once");
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing,
        false,
    );
    assert!(!rig.inputs().is_empty(), "the next request acts again");
}

#[test]
fn guide_without_a_brain_does_nothing_and_says_so() {
    let rig = setup();
    let showing = Arc::new(crate::brain::Showing::default());
    showing.choose(&AtomicBool::new(false), "guide");
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing.clone(),
        true,
    );
    assert!(rig.inputs().is_empty(), "guide never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::GUIDE_ONLY]
    );
    // Words alone still work in guide.
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["set a timer for 2 minutes"],
        false,
        showing,
        true,
    );
    assert_eq!(rig.screen.said.lock().unwrap().len(), 2);
}

#[test]
fn private_mode_keeps_every_cloud_brain_out() {
    let rig = setup();
    crate::settings::set(
        &*rig.desk,
        &[
            ("private", Some("on".into())),
            ("brain", Some("claude".into())),
        ],
    )
    .unwrap();
    for (choice, problem) in crate::brain::choices(&*rig.desk) {
        if choice.cloud() {
            assert!(problem.is_some(), "{choice:?}");
        }
    }
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["write me a poem about rain"],
        false,
        Arc::default(),
        true,
    );
    assert_eq!(
        rig.screen.problems.lock().unwrap().as_slice(),
        [crate::settings::PRIVATE]
    );
}

#[test]
fn forget_everything_deletes_the_history_and_forget_that_does_not() {
    let rig = setup();
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &["set a timer for 2 minutes", "forget that"],
        false,
    );
    assert_eq!(history.count(), 1);
    let (_, history) = worker_with(&rig, plain_instant(&rig), &["forget everything"], false);
    assert_eq!(history.count(), 0);
    assert_eq!(History::new(&*rig.desk).count(), 0);
}
