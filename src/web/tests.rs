//! The line to the add-on, on the pretend desktop.

use std::sync::Arc;

use serde_json::json;

use super::{pretend::AddOn, *};
use crate::{
    guard::State,
    pretend::{self, Pretend, Screen, change, ms},
};

fn rig() -> (Arc<Pretend>, Arc<Screen>, Arc<Guard>, Arc<Web>, Ticket) {
    let (desk, screen, guard) = pretend::rig();
    let ticket = guard.begin_talking().unwrap();
    guard.only_behind(ticket).unwrap();
    let web = Web::new(guard.clone());
    (desk, screen, guard, web, ticket)
}

#[test]
fn an_add_on_that_never_comes_ends_the_work_and_chrome_was_started() {
    let (desk, screen, guard, web, ticket) = rig();
    assert_eq!(web.begin(ticket), Err(Trouble::Ended));
    assert_eq!(desk.world().browsers_started, 1);
    assert_eq!(guard.state(), State::Ready);
    assert_eq!(screen.problems.lock().unwrap().as_slice(), [NOT_REACHED]);
}

#[test]
fn an_add_on_that_comes_late_is_used() {
    let (desk, _, _, web, ticket) = rig();
    let late = web.clone();
    desk.later(
        ms(20_000),
        change(move |_| {
            AddOn::new(&late, Vec::new());
        }),
    );
    assert_eq!(web.begin(ticket), Ok(true));
}

#[test]
fn a_window_in_front_belongs_to_the_user() {
    let (_, screen, guard, web, ticket) = rig();
    let add_on = AddOn::new(&web, Vec::new());
    add_on.chrome().front = true;
    assert_eq!(web.begin(ticket), Err(Trouble::Ended));
    assert_eq!(guard.state(), State::Ready);
    assert_eq!(screen.problems.lock().unwrap().as_slice(), [YOURS]);
}

#[test]
fn only_background_work_may_send_and_only_while_it_runs() {
    let (_, _, guard, web, ticket) = rig();
    let add_on = AddOn::new(&web, Vec::new());
    web.begin(ticket).unwrap();
    guard.stop();
    let before = add_on.chrome().asked.len();
    assert!(matches!(
        web.ask(ticket, "click", json!({})),
        Err(Trouble::Ended)
    ));
    let asked = add_on.chrome().asked.clone();
    assert!(
        asked[before..].iter().all(|one| one["do"] == "end"),
        "{asked:?}"
    );

    guard.resume();
    let other = guard.begin_talking().unwrap();
    assert!(matches!(
        web.ask(other, "click", json!({})),
        Err(Trouble::Refused(_))
    ));
}

#[test]
fn news_about_other_work_and_unknown_messages_do_nothing() {
    let (_, _, guard, web, ticket) = rig();
    let add_on = AddOn::new(&web, Vec::new());
    web.begin(ticket).unwrap();
    for said in [
        json!({"news": "closed", "work": ticket + 1}),
        json!({"news": "closed"}),
        json!({"news": "confirm", "work": ticket}),
        json!({"number": 999, "ok": {}}),
        json!("stop"),
        json!(null),
    ] {
        web.heard(said);
        assert_eq!(guard.state(), State::Running);
    }
    web.leave(*add_on.line.lock().unwrap() + 1);
    assert!(web.ready(), "an old line cannot end the new one");
}

#[test]
fn an_older_add_on_is_told_once_to_read_its_files_again() {
    let (_, _, _, web, _) = rig();
    let add_on = AddOn::new(&web, Vec::new());
    web.heard(json!({"hello": setup::version()}));
    assert!(add_on.chrome().asked.is_empty());
    web.heard(json!({"hello": "0.1"}));
    web.heard(json!({"hello": "0.1"}));
    assert_eq!(add_on.chrome().asked, [json!({"do": "renew"})]);
}

#[test]
fn what_cannot_be_told_is_never_called_not_done() {
    for sure in ["none", "changed", "not web", "other tab", "unknown"] {
        assert!(refusal(sure).is_some(), "{sure}");
    }
    for unsure in ["silent", "over", "Detached while handling command."] {
        assert!(refusal(unsure).is_none(), "{unsure}");
    }
}
