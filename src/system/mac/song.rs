//! The song in Music or Spotify, and their back, pause and next. macOS lets
//! only its own programs read every app's song, so these two are asked
//! themselves, with fixed words. macOS asks the user to allow it once for each
//! app, and only after a click on the player: looking alone never asks.

use std::{
    ffi::c_void,
    process::{Command, Stdio},
    time::Duration,
};

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

use super::{devices, screen};
use crate::system::{Media, Playing};

/// A cover bigger than this is not read.
const LARGEST_COVER: usize = 2 * 1024 * 1024;
/// Between the parts of an answer. No song has it in its name.
const BETWEEN: char = '\u{1f}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Player {
    Music,
    Spotify,
}

const PLAYERS: [Player; 2] = [Player::Music, Player::Spotify];

impl Player {
    fn id(self) -> &'static str {
        match self {
            Self::Music => "com.apple.Music",
            Self::Spotify => "com.spotify.client",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Spotify => "Spotify",
        }
    }

    /// Length in the app's own numbers, as seconds.
    fn length(self, number: f64) -> f64 {
        match self {
            Self::Music => number,
            Self::Spotify => number / 1000.0,
        }
    }

    fn running(self) -> bool {
        autoreleasepool(|_| {
            !NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
                self.id(),
            ))
            .is_empty()
        })
    }
}

/// macOS's way to name an app. Its own header packs it like this.
#[repr(C, packed(2))]
struct Target {
    kind: u32,
    data: *mut c_void,
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, data: *const c_void, size: isize, out: *mut Target) -> i16;
    fn AEDisposeDesc(target: *mut Target) -> i16;
    fn AEDeterminePermissionToAutomateTarget(
        target: *const Target,
        class: u32,
        id: u32,
        ask: u8,
    ) -> i32;
}

/// Whether the user lets Mikuda ask this app. Only with `ask` may macOS show
/// its question, and then this waits for the answer.
fn allowed(player: Player, ask: bool) -> bool {
    const ANY: u32 = u32::from_be_bytes(*b"****");
    let id = player.id();
    let mut target = Target {
        kind: 0,
        data: std::ptr::null_mut(),
    };
    // SAFETY: the name lives through the call that copies it; the target is
    // released once, after its last use.
    unsafe {
        if AECreateDesc(
            u32::from_be_bytes(*b"bund"),
            id.as_ptr().cast(),
            id.len() as isize,
            &mut target,
        ) != 0
        {
            return false;
        }
        let answer = AEDeterminePermissionToAutomateTarget(&target, ANY, ANY, u8::from(ask));
        AEDisposeDesc(&mut target);
        answer == 0
    }
}

fn run(script: &str) -> Option<String> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Only fixed words go in here.
fn tell(player: Player, what: &str) -> Option<String> {
    run(&format!(
        "with timeout of 3 seconds\ntell application id \"{}\"\n{what}\nend tell\nend timeout",
        player.id()
    ))
}

const SONG: &str = "if player state is stopped then return \"\"
set us to character id 31
set t to current track
return (name of t) & us & (artist of t) & us & ((player state) as text) & us & (player position as text) & us & ((duration of t) as text)";

/// What `SONG` answered.
fn read(player: Player, answer: &str) -> Option<Playing> {
    let parts: Vec<&str> = answer.split(BETWEEN).map(str::trim).collect();
    let [title, artist, state, at, length] = parts[..] else {
        return None;
    };
    if title.is_empty() {
        return None;
    }
    // Some languages write 3,5 for 3.5.
    let number = |text: &str| text.replace(',', ".").parse::<f64>().ok();
    let time = || {
        let at = Duration::try_from_secs_f64(number(at)?).ok()?;
        let length = Duration::try_from_secs_f64(player.length(number(length)?)).ok()?;
        (!length.is_zero()).then(|| (at.min(length), length))
    };
    Some(Playing {
        title: title.to_owned(),
        artist: artist.to_owned(),
        cover: None,
        paused: state != "playing",
        at: time(),
        only_name: false,
    })
}

/// The bytes AppleScript writes as `«data tdta89504E…»`.
fn bytes(answer: &str) -> Option<Vec<u8>> {
    let hex = answer.strip_prefix("«data ")?.strip_suffix('»')?.get(4..)?;
    if hex.is_empty() || hex.len() % 2 != 0 || hex.len() / 2 > LARGEST_COVER || !hex.is_ascii() {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).ok())
        .collect()
}

/// Spotify gives only a web address for its cover, and nothing is fetched.
fn cover(player: Player) -> Option<Vec<u8>> {
    (player == Player::Music)
        .then(|| tell(player, "return raw data of artwork 1 of current track"))
        .flatten()
        .and_then(|answer| bytes(&answer))
}

/// The song that plays, else one that is paused. Until the user allowed it,
/// only the name of the app that plays.
pub fn now_playing(with_cover: bool) -> Option<Playing> {
    let mut paused = None;
    for player in PLAYERS.into_iter().filter(|player| player.running()) {
        if !allowed(player, false) {
            if devices::plays(player.id()) {
                return Some(Playing {
                    title: player.name().into(),
                    ..Playing::default()
                });
            }
            continue;
        }
        let Some(mut song) = tell(player, SONG).and_then(|answer| read(player, &answer)) else {
            continue;
        };
        if song.paused && paused.is_some() {
            continue;
        }
        if with_cover {
            song.cover = cover(player);
        }
        if !song.paused {
            return Some(song);
        }
        paused = Some(song);
    }
    on_youtube().or(paused)
}

/// Browsers as macOS names them, and whose sound theirs is.
const BROWSERS: [(&str, &str); 8] = [
    ("Google Chrome", "com.google.Chrome"),
    ("Safari", "com.apple.WebKit"),
    ("Microsoft Edge", "com.microsoft.edgemac"),
    ("Brave Browser", "com.brave.Browser"),
    ("Firefox", "org.mozilla"),
    ("Arc", "company.thebrowser"),
    ("Vivaldi", "com.vivaldi.Vivaldi"),
    ("Opera", "com.operasoftware.Opera"),
];

/// The YouTube page that plays, by the title of its window: only while its
/// tab is the one that shows. Nothing in the page is read.
fn on_youtube() -> Option<Playing> {
    let playing: Vec<&str> = BROWSERS
        .iter()
        .filter(|(_, sound)| devices::plays(sound))
        .map(|(name, _)| *name)
        .collect();
    if playing.is_empty() {
        return None;
    }
    screen::listed()
        .iter()
        .filter(|window| playing.contains(&window.app.as_str()))
        .find_map(|window| youtube_title(&window.title))
        .map(|title| Playing {
            title,
            only_name: true,
            ..Playing::default()
        })
}

/// The video's name out of "(3) Name - YouTube - Google Chrome".
fn youtube_title(title: &str) -> Option<String> {
    let end = [" - YouTube", " | YouTube Music"]
        .iter()
        .filter_map(|mark| title.rfind(mark))
        .max()?;
    let name = title[..end].trim();
    // How many notices there are, not a part of the name.
    let name = match name
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "))
    {
        Some((count, rest)) if count.trim_end_matches('+').parse::<u32>().is_ok() => rest.trim(),
        _ => name,
    };
    (!name.is_empty()).then(|| name.to_owned())
}

/// Only for the user's own click, so macOS may ask its question here.
pub fn press(key: Media) -> bool {
    let running: Vec<Player> = PLAYERS
        .into_iter()
        .filter(|player| player.running())
        .collect();
    // The one that is heard, else the one whose song is shown.
    let Some(player) = running
        .iter()
        .copied()
        .find(|player| devices::plays(player.id()))
        .or_else(|| {
            running.iter().copied().find(|player| {
                allowed(*player, false)
                    && tell(*player, SONG).is_some_and(|answer| read(*player, &answer).is_some())
            })
        })
    else {
        return false;
    };
    let what = match key {
        Media::Previous => "previous track",
        Media::PlayPause => "playpause",
        Media::Next => "next track",
    };
    allowed(player, true) && tell(player, what).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_read_from_the_answer() {
        let song = read(
            Player::Music,
            "Amar Sonar Bangla\u{1f}Tagore, R.\u{1f}playing\u{1f}12,5\u{1f}200.0",
        )
        .unwrap();
        assert_eq!(song.title, "Amar Sonar Bangla");
        assert_eq!(song.artist, "Tagore, R.");
        assert!(!song.paused);
        assert_eq!(
            song.at,
            Some((Duration::from_millis(12_500), Duration::from_secs(200)))
        );
        // Spotify counts the length in thousandths.
        let song = read(Player::Spotify, "A\u{1f}\u{1f}paused\u{1f}3\u{1f}200000").unwrap();
        assert!(song.paused);
        assert_eq!(
            song.at,
            Some((Duration::from_secs(3), Duration::from_secs(200)))
        );
        // A radio has no length.
        let song = read(
            Player::Music,
            "Radio\u{1f}\u{1f}playing\u{1f}3\u{1f}missing value",
        );
        assert_eq!(song.unwrap().at, None);
        for strange in ["", "only a name", "\u{1f}\u{1f}playing\u{1f}1\u{1f}2"] {
            assert_eq!(read(Player::Music, strange), None);
        }
    }

    #[test]
    fn a_youtube_name_is_read_from_the_window() {
        for (title, name) in [
            ("Paper Lanterns - YouTube", Some("Paper Lanterns")),
            (
                "(3) A - B (Live) - YouTube - Google Chrome",
                Some("A - B (Live)"),
            ),
            ("(99+) গান - YouTube", Some("গান")),
            ("(Official) Song - YouTube", Some("(Official) Song")),
            ("Song | YouTube Music", Some("Song")),
            ("Song - YouTube Music", Some("Song")),
            ("YouTube", None),
            (" - YouTube", None),
            ("Inbox - Mail", None),
        ] {
            assert_eq!(youtube_title(title).as_deref(), name, "{title}");
        }
    }

    #[test]
    fn a_cover_is_read_and_strange_ones_are_not() {
        assert_eq!(
            bytes("«data tdta89504E47»"),
            Some(vec![0x89, 0x50, 0x4E, 0x47])
        );
        for strange in [
            "",
            "«data tdta»",
            "«data tdta895»",
            "«data tdtaXX»",
            "missing value",
            "«data é»",
        ] {
            assert_eq!(bytes(strange), None, "{strange}");
        }
    }
}
