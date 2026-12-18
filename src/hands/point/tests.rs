//! Show only and Guide on the pretend desktop. Nothing real is touched, and
//! nothing may be sent even to the pretend one.

use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::{
    guard::{Guard, Hand, State},
    hands::{self, Hands},
    input::{Input, Key},
    pretend::{self, Pretend, Screen, ms, user},
};

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    ticket: Ticket,
    hands: Hands,
}

const COMPOSE: Rect = Rect {
    x: 300,
    y: 200,
    width: 100,
    height: 30,
};
const SEND: Rect = Rect {
    x: 500,
    y: 200,
    width: 100,
    height: 30,
};

fn rig(pointing: Pointing) -> Rig {
    let (desk, screen, guard) = pretend::rig();
    desk.world().names = vec![(COMPOSE, "Compose".into()), (SEND, "Send".into())];
    let ticket = guard.begin_talking().unwrap();
    guard.only_point(ticket).unwrap();
    let hands = Hands::new(guard.clone(), screen.clone(), Some(256)).pointing(pointing);
    Rig {
        desk,
        screen,
        guard,
        ticket,
        hands,
    }
}

impl Rig {
    /// The steps, decided on a first look, as a brain would.
    fn run(&self, steps: serde_json::Value) -> Result<Answer, Trouble> {
        let picture = self.hands.glance(self.ticket).unwrap().shot.id;
        let call = hands::read(
            "act",
            &json!({"action": "steps", "picture": picture, "steps": steps}),
        );
        self.hands.run(self.ticket, call)
    }

    fn steps(&self) -> Vec<String> {
        self.screen.steps.lock().unwrap().clone()
    }

    fn nothing_sent(&self) {
        assert!(
            self.desk.world().sent.is_empty(),
            "{:?}",
            self.desk.world().sent
        );
        assert!(self.desk.world().opened.is_empty());
        assert!(self.desk.world().copied.is_empty());
    }
}

fn press(at: (i32, i32)) -> Hand {
    Hand::Press {
        on_mikuda: false,
        at,
    }
}

#[test]
fn show_only_points_at_each_step_and_does_none() {
    let rig = rig(Pointing::Show);
    let answer = rig
        .run(json!([
            {"action": "keys", "keys": "Ctrl+N"},
            {"action": "click", "name": "Compose"},
            {"action": "type", "text": "Hello"},
            {"action": "click", "name": "Attach a file"},
            {"action": "website", "target": "https://sheets.new"},
        ]))
        .unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert!(
        answer.text.contains("all 5 steps, none done"),
        "{}",
        answer.text
    );
    assert!(
        answer.text.contains("1 of them were not on this screen"),
        "{}",
        answer.text
    );
    rig.nothing_sent();
    // The outline is around what Windows says is there.
    assert_eq!(*rig.screen.pointed.lock().unwrap(), [(COMPOSE, false)]);
    let steps = rig.steps();
    for words in [
        "1/5 I would press Ctrl+N",
        "2/5 I would click \"Compose\"",
        "3/5 I would type \"Hello\"",
        "4/5 Then I would click \"Attach a file\"",
        "5/5 I would open \"sheets.new\"",
        "✓ 2/5 Shown: Click \"Compose\"",
    ] {
        assert!(steps.iter().any(|s| s == words), "{words} in {steps:?}");
    }
    assert_eq!(rig.guard.state(), State::Running);
}

#[test]
fn a_risky_step_is_marked_and_still_never_done() {
    let rig = rig(Pointing::Show);
    let answer = rig
        .run(json!([{"action": "click", "name": "Send"}]))
        .unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert_eq!(*rig.screen.pointed.lock().unwrap(), [(SEND, true)]);
    assert!(
        rig.steps()
            .contains(&"I would click \"Send\", after you confirm".to_string()),
        "{:?}",
        rig.steps()
    );
    assert!(
        rig.screen.asked.lock().unwrap().is_empty(),
        "nothing to confirm"
    );
    rig.nothing_sent();
}

#[test]
fn guide_waits_for_the_users_own_click_on_the_thing() {
    let rig = rig(Pointing::Guide);
    let start = rig.desk.world().clock;
    // A key and a click on Mikuda are not the step, and pause nothing.
    rig.desk.later(ms(2_000), user(Hand::Key));
    rig.desk.later(
        ms(3_000),
        user(Hand::Press {
            on_mikuda: true,
            at: (5, 5),
        }),
    );
    rig.desk.later(ms(5_000), user(press((395, 205))));
    let answer = rig
        .run(json!([{"action": "click", "name": "Compose"}]))
        .unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert!(
        answer.text.contains("did the step with their own hands"),
        "{}",
        answer.text
    );
    assert_eq!(answer.pictures.len(), 1, "the brain sees the new screen");
    assert!(rig.desk.world().clock >= start + ms(5_000));
    rig.nothing_sent();
    let steps = rig.steps();
    assert!(
        steps.contains(&"Your turn: Click \"Compose\"".to_string()),
        "{steps:?}"
    );
    assert!(
        steps.contains(&"✓ You did: click \"Compose\"".to_string()),
        "{steps:?}"
    );
    assert_eq!(rig.hands.done(), ["The user did: Click \"Compose\""]);
    assert_eq!(rig.guard.state(), State::Running);
}

#[test]
fn guide_pauses_when_the_user_clicks_somewhere_else() {
    let rig = rig(Pointing::Guide);
    rig.desk.later(ms(500), user(press((10, 10))));
    let ended = rig.run(json!([
        {"action": "click", "name": "Compose"},
        {"action": "click", "name": "Send"},
    ]));
    assert!(matches!(ended, Err(Trouble::Ended)));
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.steps().iter().any(|s| s.contains(ELSEWHERE)));
    // The second step was never pointed at.
    assert_eq!(rig.screen.pointed.lock().unwrap().len(), 1);
    rig.nothing_sent();
}

#[test]
fn typing_counts_as_done_once_the_hands_rest() {
    let rig = rig(Pointing::Guide);
    let start = rig.desk.world().clock;
    for at in [300, 600, 900] {
        rig.desk.later(ms(at), user(Hand::Key));
    }
    let answer = rig
        .run(json!([{"action": "type", "text": "Hello"}]))
        .unwrap();
    assert!(!answer.failed, "{}", answer.text);
    // The last key, then a rest, then the screen settles.
    let took = rig.desk.world().clock - start;
    assert!(took >= ms(900 + 1_200), "{took:?}");
    assert!(took < ms(4_000), "{took:?}");
    rig.nothing_sent();
}

#[test]
fn guide_gives_up_after_two_minutes_of_nothing() {
    let rig = rig(Pointing::Guide);
    let start = rig.desk.world().clock;
    let ended = rig.run(json!([{"action": "keys", "keys": "Ctrl+T"}]));
    assert!(matches!(ended, Err(Trouble::Ended)));
    assert!(rig.desk.world().clock - start >= GUIDE_WAIT);
    assert_eq!(rig.guard.state(), State::Ready);
    assert_eq!(*rig.screen.problems.lock().unwrap(), [GAVE_UP]);
}

#[test]
fn esc_twice_stops_guide() {
    let rig = rig(Pointing::Guide);
    rig.desk.later(ms(1_000), user(Hand::EscDown));
    rig.desk.later(ms(1_050), user(Hand::EscUp));
    rig.desk.later(ms(1_200), user(Hand::EscDown));
    let ended = rig.run(json!([{"action": "click", "name": "Compose"}]));
    assert!(matches!(ended, Err(Trouble::Ended)));
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn pointing_work_can_never_send_and_the_users_hands_never_pause_it() {
    let (desk, _, guard) = pretend::rig();
    let ticket = guard.begin_talking().unwrap();
    guard.only_point(ticket).unwrap();
    for input in [
        Input::KeyDown(Key::Enter),
        Input::Text('a'),
        Input::MoveTo(5, 5),
    ] {
        assert!(matches!(
            guard.send(ticket, input),
            Err(Trouble::Refused(_))
        ));
    }
    assert!(matches!(guard.hands_off(ticket), Err(Trouble::Refused(_))));
    guard.between_actions(ticket).unwrap();
    for hand in [
        Hand::Key,
        press((1, 1)),
        Hand::Scroll,
        Hand::Move { dx: 50, dy: 0 },
    ] {
        desk.now_happens(user(hand));
        assert_eq!(guard.state(), State::Running, "{hand:?}");
    }
    assert!(desk.world().sent.is_empty());
    // The next piece of work acts again as usual.
    let next = guard.begin_talking().unwrap();
    guard.hands_off(next).unwrap();
    guard.send(next, Input::MoveTo(5, 5)).unwrap();
}

#[test]
fn guide_sees_only_kinds_of_hands_never_which_key() {
    let (desk, _, guard) = pretend::rig();
    let ticket = guard.begin_talking().unwrap();
    guard.only_point(ticket).unwrap();
    let start = desk.world().clock;
    desk.now_happens(user(Hand::Key));
    desk.now_happens(user(Hand::Move { dx: 3, dy: 0 }));
    let seen = guard.hands_since(ticket, start).unwrap();
    // A move is not kept, and a key is only "a key".
    assert_eq!(seen, [(start, Hand::Key)]);
}
