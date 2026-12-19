use super::*;
use crate::{
    pretend::{Pretend, front},
    screen::Rect,
    system::Thing,
};

fn desk() -> (Pretend, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Pretend::new();
    desk.world().folder = Some(dir.path().to_owned());
    desk.world().calendar = 1_000_000;
    (desk, dir)
}

fn window(app: &str, title: &str) -> Front {
    let mut window = front("7", app);
    window.title = title.into();
    window
}

fn address_bar(desk: &Pretend, address: &str) {
    desk.world().things = vec![Thing {
        kind: "field",
        name: "Address and search bar".into(),
        address: Some(address.into()),
        keys: None,
        area: Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        },
    }];
}

/// A path written with "/", as this system writes it.
fn path(parts: &str) -> PathBuf {
    parts.split('/').collect()
}

fn visit(from: u64, until: u64, what: What) -> Visit {
    Visit {
        from,
        until,
        app: "app".into(),
        title: "title".into(),
        what,
    }
}

#[test]
fn the_whole_request_is_understood_and_nothing_else() {
    for (said, want) in [
        ("open my last project", Want::Project),
        ("mikuda open the last project", Want::Project),
        ("hey mikuda reopen the last file please", Want::Project),
        ("continue what i was working on", Want::Project),
        ("go back to my work", Want::Project),
        ("open the last page", Want::Page),
        ("play the last video", Want::Video),
        ("open my last youtube video", Want::Video),
        ("where was i", Want::Any),
        ("continue where i left off", Want::Any),
        ("take me back to where i left off", Want::Any),
    ] {
        assert_eq!(asked(said), Some(want), "{said}");
    }
    for said in [
        "open notepad",
        "open the last project and delete it",
        "what was my last project",
        "open last project files in chrome",
        "last project",
        "",
    ] {
        assert_eq!(asked(said), None, "{said}");
    }
}

#[test]
fn private_windows_password_managers_and_bank_pages_are_left_out() {
    for (app, title) in [
        ("msedge", "New tab - [InPrivate] - Microsoft Edge"),
        ("chrome", "YouTube - Google Chrome (Incognito)"),
        ("firefox", "Mozilla Firefox Private Browsing"),
        ("KeePassXC", "Passwords.kdbx - KeePassXC"),
        ("1Password", "1Password"),
        ("chrome", "Sign in - Google Accounts - Google Chrome"),
        ("chrome", "Dutch-Bangla Bank - Google Chrome"),
        ("notepad", "my pin 482913377.txt - Notepad"),
    ] {
        assert!(left_out(app, title), "{app} {title}");
    }
    assert!(!left_out("notepad", "shopping.txt - Notepad"));
    assert!(!left_out("chrome", "Cats - YouTube - Google Chrome"));
}

#[test]
fn only_plain_web_addresses_are_kept() {
    assert_eq!(
        kept_address("youtube.com/watch?v=abc123XYZ_-#t=10").as_deref(),
        Some("https://youtube.com/watch?v=abc123XYZ_-")
    );
    assert_eq!(
        kept_address("https://docs.rs/serde").as_deref(),
        Some("https://docs.rs/serde")
    );
    for bad in [
        "chrome://settings",
        "file:///C:/secret.txt",
        "javascript:alert(1)",
        "https://site.com/reset?token=abcd",
        "https://site.com/cb?code=123",
        "https://accounts.google.com/signin/v2",
        "https://www.paypal.com/checkout",
        "https://shop.com/checkout",
        "https://a.com/x?session=9",
        "https://mybank.com.bd/home",
        "two words",
        "",
    ] {
        assert_eq!(kept_address(bad), None, "{bad}");
    }
}

#[test]
fn the_title_names_a_recent_file() {
    let recent = vec![
        path("Work/report.docx"),
        path("Work/report final.docx"),
        path("Work/Mikuda"),
        path("x/ab.txt"),
    ];
    let named = |title| file_in_title(title, &recent);
    assert_eq!(
        named("report final - Word"),
        Some(path("Work/report final.docx"))
    );
    assert_eq!(
        named("*report.docx - Notepad"),
        Some(path("Work/report.docx"))
    );
    assert_eq!(named("Mikuda"), Some(path("Work/Mikuda")));
    assert_eq!(named("reports - Word"), None, "only whole words");
    assert_eq!(named("ab - Notepad"), None, "too short to be sure");
    assert_eq!(named("Untitled - Notepad"), None);
}

#[test]
fn a_window_becomes_a_visit_and_the_same_one_goes_on() {
    let (desk, _dir) = desk();
    let trail = Trail::new(&desk);
    desk.world().recent = vec![path("Work/plan.txt")];
    let mut looker = Looker::default();

    let first = looker
        .look(&desk, &window("notepad", "plan.txt - Notepad"))
        .unwrap();
    assert_eq!(first.what, What::File(path("Work/plan.txt")));

    // Seen every few seconds, as the follower does. The title may change.
    for _ in 0..5 {
        let seen = looker
            .look(&desk, &window("notepad", "*plan.txt - Notepad"))
            .unwrap();
        trail.note(seen);
        desk.world().calendar += 3;
    }
    assert_eq!(trail.count(), 1);
    assert_eq!(trail.all()[0].until - trail.all()[0].from, 12);

    address_bar(&desk, "youtube.com/watch?v=cats");
    let page = looker
        .look(&desk, &window("chrome", "Cats - YouTube - Google Chrome"))
        .unwrap();
    assert_eq!(
        page.what,
        What::Page("https://youtube.com/watch?v=cats".into())
    );
    assert_eq!(page.label(), "Cats - YouTube");

    let app = looker
        .look(
            &desk,
            &window("Code", "main.rs - Mikuda - Visual Studio Code"),
        )
        .unwrap();
    assert_eq!(app.what, What::App);
    assert_eq!(app.label(), "Visual Studio Code");
}

#[test]
fn nothing_is_noted_from_left_out_or_own_windows() {
    let (desk, _dir) = desk();
    let mut looker = Looker::default();
    address_bar(&desk, "https://site.com/reset?token=abcd");
    assert_eq!(
        looker.look(&desk, &window("chrome", "Reset - Google Chrome")),
        None
    );
    assert_eq!(
        looker.look(
            &desk,
            &window("chrome", "New Tab - [InPrivate] - Microsoft Edge")
        ),
        None
    );
    assert_eq!(looker.look(&desk, &window("explorer", "Home")), None);
    assert_eq!(looker.look(&desk, &window("notepad", "")), None);
    desk.world().ours = vec!["7".into()];
    assert_eq!(
        looker.look(&desk, &window("notepad", "plan.txt - Notepad")),
        None
    );
}

#[test]
fn watch_mode_is_off_until_turned_on_and_off_in_private_mode() {
    let (desk, _dir) = desk();
    assert!(!on(&desk));
    settings::set(&desk, &[(SETTING, Some("true".into()))]).unwrap();
    assert!(on(&desk));
    settings::set(&desk, &[("private", Some("on".into()))]).unwrap();
    assert!(!on(&desk));
}

#[test]
fn kept_after_a_restart_and_forgotten_when_old_or_asked() {
    let (desk, dir) = desk();
    let trail = Trail::new(&desk);
    trail.note(visit(1_000_000, 1_000_000, What::File(r"C:\a.txt".into())));
    trail.note(visit(
        1_000_100,
        1_000_100,
        What::Page("https://docs.rs/".into()),
    ));
    assert!(dir.path().join(FILE).exists());
    let again = Trail::new(&desk);
    assert_eq!(again.count(), 2);
    assert!(again.forget(1_000_000, 1_000_200));
    assert!(!again.forget(5, 1_000_200));
    assert_eq!(Trail::new(&desk).count(), 1);

    desk.world().calendar = 1_000_100 + KEPT_SECONDS + 1;
    assert_eq!(Trail::new(&desk).count(), 0, "older than 30 days");

    let trail = Trail::new(&desk);
    trail.note(visit(1, 1, What::App));
    assert_eq!(trail.clear(), 1);
    assert!(!dir.path().join(FILE).exists(), "no file is left");
}

#[test]
fn the_last_one_of_its_kind_that_was_not_only_passing_by() {
    let trail = Trail::none();
    trail.note(visit(100, 200, What::File(r"C:\work\long.psd".into())));
    trail.note(visit(
        300,
        400,
        What::Page("https://youtube.com/watch?v=a".into()),
    ));
    trail.note(visit(500, 600, What::Page("https://docs.rs/".into())));
    trail.note(visit(700, 702, What::File(r"C:\x\glance.txt".into())));
    let last = |want| trail.last(want).map(|visit| visit.what);
    assert_eq!(
        last(Want::Project),
        Some(What::File(r"C:\work\long.psd".into()))
    );
    assert_eq!(
        last(Want::Page),
        Some(What::Page("https://docs.rs/".into()))
    );
    assert_eq!(
        last(Want::Video),
        Some(What::Page("https://youtube.com/watch?v=a".into()))
    );
    assert_eq!(last(Want::Any), Some(What::Page("https://docs.rs/".into())));
    let only_short = Trail::none();
    only_short.note(visit(1, 2, What::App));
    assert_eq!(
        only_short.last(Want::Project).map(|v| v.what),
        Some(What::App)
    );
    assert_eq!(only_short.last(Want::Page), None);
}

#[test]
fn an_app_opens_by_its_start_menu_name() {
    let apps = vec![
        (
            "visual studio code".to_string(),
            Launch::Entry("Microsoft.VisualStudioCode".into()),
        ),
        ("notepad".to_string(), Launch::App("Notepad".into())),
    ];
    let mut code = visit(1, 100, What::App);
    code.app = "Code".into();
    code.title = "main.rs - Mikuda - Visual Studio Code".into();
    assert_eq!(
        app_launch(&code, &apps),
        Some(Launch::Entry("Microsoft.VisualStudioCode".into()))
    );
    let mut notepad = visit(1, 100, What::App);
    notepad.app = "notepad".into();
    notepad.title = "Untitled".into();
    assert_eq!(
        app_launch(&notepad, &apps),
        Some(Launch::App("Notepad".into()))
    );
    let mut unknown = visit(1, 100, What::App);
    unknown.title = "Something - Strange App".into();
    assert_eq!(app_launch(&unknown, &apps), None);
}
