//! yt-dlp (Unlicense), downloaded only when the user clicks, to get a
//! video's own transcript, or else only its sound. It is run as a program with
//! fixed options and the video's cleaned address after "--", so nothing can
//! become an option or a command. Its files go to a folder of their own,
//! which is deleted after.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    brain,
    system::System,
    voice::models::{self, Progress},
};

/// Its name while it downloads.
pub const ID: &str = "yt-dlp";
const RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
/// The release's own list of SHA-256 sums.
const SUMS: &str = "SHA2-256SUMS";
/// The longest a transcript or a sound may take to fetch.
const LIMIT: Duration = Duration::from_secs(180);
/// The longest video whose sound is fetched, in seconds.
const LONGEST_VIDEO: u32 = 2 * 60 * 60;

fn folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.big_folder()?.join("yt-dlp"))
}

/// The program: Mikuda's own copy, or one the user has.
pub fn program(system: &dyn System) -> Option<PathBuf> {
    let name = system.video_tool()?;
    folder(system)
        .map(|folder| folder.join(name))
        .filter(|file| file.is_file())
        .or_else(|| brain::on_path("yt-dlp"))
}

/// Whether Mikuda's own copy is there.
pub fn own(system: &dyn System) -> bool {
    let name = system.video_tool();
    name.zip(folder(system))
        .is_some_and(|(name, folder)| folder.join(name).is_file())
}

pub fn progress() -> Option<Progress> {
    models::progress(ID)
}

/// The sum the release gives for this file, from its list.
pub fn sum_for(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name && sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| sum.to_lowercase())
    })
}

/// Get it, or a newer one, beside everything else. Checked against the
/// release's own SHA-256 list before it is put in its place.
pub fn download(system: Arc<dyn System>) -> Result<(), String> {
    let name = system
        .video_tool()
        .ok_or("Getting yt-dlp is not built on this system yet.")?;
    let to = folder(&*system)
        .ok_or("There is no folder for it here.")?
        .join(name);
    models::begin(ID, 0, move |stop, tell| {
        let agent = ureq::Agent::config_builder()
            .tls_config(brain::messages::tls())
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .new_agent();
        let mut list = String::new();
        agent
            .get(format!("{RELEASE}/{SUMS}"))
            .call()
            .map_err(|_| "The download could not start. Is the internet on?")?
            .into_body()
            .into_reader()
            .take(64 * 1024)
            .read_to_string(&mut list)
            .map_err(|_| "The download broke off. Try again.")?;
        let sum = sum_for(&list, name).ok_or("The release did not list this file.")?;
        models::grab(&format!("{RELEASE}/{name}"), &to, 0, &sum, stop, tell)?;
        system.make_runnable(&to).inspect_err(|_| {
            let _ = fs::remove_file(&to);
        })
    })
}

/// Delete Mikuda's own copy.
pub fn remove(system: &dyn System) -> Result<(), String> {
    match folder(system) {
        Some(folder) if folder.is_dir() => {
            fs::remove_dir_all(folder).map_err(|_| "I could not delete it.".into())
        }
        _ => Ok(()),
    }
}

/// A folder for one video's files, deleted when this is dropped.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(system: &dyn System) -> Result<Self, String> {
        let mut random = [0_u8; 8];
        let _ = getrandom::fill(&mut random);
        let name = format!("video-{}", u64::from_le_bytes(random));
        let folder = system
            .data_folder()
            .ok_or("There is no folder for it here.")?
            .join(name);
        fs::create_dir_all(&folder).map_err(|_| "I cannot write my folder.")?;
        Ok(Self(folder))
    }

    fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(&self.0)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        files.sort();
        files
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Run it with these options and the video last, until it ends, `LIMIT`
/// or `stop`.
fn run(
    system: &dyn System,
    program: &Path,
    options: &[&str],
    video: &str,
    stop: &dyn Fn() -> bool,
) -> Result<(), String> {
    let mut child = Command::new(program)
        .args([
            "--ignore-config",
            "--no-playlist",
            "--quiet",
            "--no-warnings",
        ])
        .args(options)
        .arg("--")
        .arg(video)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "yt-dlp could not be started.")?;
    system.keep_with_us(&child);
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if stop() => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Stopped.".into());
            }
            Ok(None) if start.elapsed() > LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("yt-dlp took too long.".into());
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(_) => return Err("yt-dlp stopped working.".into()),
        }
    }
}

/// The words of a YouTube json3 transcript.
pub fn transcript_text(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    let mut text = String::new();
    for event in value["events"].as_array()? {
        for part in event["segs"].as_array().into_iter().flatten() {
            if let Some(words) = part["utf8"].as_str() {
                text += words;
            }
        }
        text.push(' ');
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// Which transcript is best: English, then the video's own language, then
/// Bangla, then any.
fn rank(file: &Path) -> u8 {
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let language = name
        .strip_prefix("v.")
        .and_then(|rest| rest.strip_suffix(".json3"))
        .unwrap_or_default();
    match language {
        "en" | "en-orig" => 0,
        language if language.ends_with("-orig") => 1,
        language if language.starts_with("en") => 2,
        "bn" | "bn-orig" => 3,
        _ => 4,
    }
}

/// The video's own transcript, if it has one.
pub fn transcript(
    system: &dyn System,
    program: &Path,
    video: &str,
    stop: &dyn Fn() -> bool,
) -> Result<Option<String>, String> {
    let scratch = Scratch::new(system)?;
    let out = scratch.0.join("v.%(ext)s");
    let out = out.to_string_lossy();
    run(
        system,
        program,
        &[
            "--skip-download",
            "--write-subs",
            "--write-auto-subs",
            "--sub-langs",
            "en,.*-orig",
            "--sub-format",
            "json3",
            "-o",
            &out,
        ],
        video,
        stop,
    )?;
    let mut files: Vec<PathBuf> = scratch
        .files()
        .into_iter()
        .filter(|file| file.extension().is_some_and(|ending| ending == "json3"))
        .collect();
    files.sort_by_key(|file| rank(file));
    Ok(files
        .iter()
        .filter_map(|file| fs::read_to_string(file).ok())
        .find_map(|json| transcript_text(&json)))
}

/// Only the video's sound, as M4A where there is one. Its folder goes when
/// the `Scratch` is dropped.
pub fn sound(
    system: &dyn System,
    program: &Path,
    video: &str,
    stop: &dyn Fn() -> bool,
) -> Result<(Scratch, PathBuf), String> {
    let scratch = Scratch::new(system)?;
    let out = scratch.0.join("a.%(ext)s");
    let out = out.to_string_lossy();
    let longest = format!("duration <= {LONGEST_VIDEO}");
    run(
        system,
        program,
        &[
            "-f",
            "bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/bestaudio",
            "--match-filter",
            &longest,
            "-o",
            &out,
        ],
        video,
        stop,
    )?;
    let file = scratch
        .files()
        .into_iter()
        .find(|file| {
            file.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("a."))
                && file.extension().is_some_and(|ending| ending != "part")
        })
        .ok_or("yt-dlp could not get the sound. The video may be too long or private.")?;
    Ok((scratch, file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_is_read_from_the_release_list() {
        let sum = "a".repeat(64);
        let list = format!(
            "{} yt-dlp\n{sum}  yt-dlp.exe\n{} *yt-dlp_macos\n",
            "b".repeat(64),
            "c".repeat(64)
        );
        assert_eq!(sum_for(&list, "yt-dlp.exe"), Some(sum));
        assert_eq!(sum_for(&list, "yt-dlp_macos"), Some("c".repeat(64)));
        assert_eq!(sum_for(&list, "other.exe"), None);
        assert_eq!(sum_for("short yt-dlp.exe", "yt-dlp.exe"), None);
    }

    #[test]
    fn the_words_of_a_transcript_are_read() {
        let json = r#"{"events":[{"tStartMs":0},{"segs":[{"utf8":"Never "},{"utf8":"gonna"}]},
            {"segs":[{"utf8":"\n"}]},{"segs":[{"utf8":"give you up"}]}]}"#;
        assert_eq!(
            transcript_text(json).as_deref(),
            Some("Never gonna give you up")
        );
        assert_eq!(transcript_text(r#"{"events":[]}"#), None);
        assert_eq!(transcript_text("broken"), None);
    }

    #[test]
    fn english_comes_first_then_the_videos_own_language() {
        let mut files: Vec<PathBuf> = ["v.bn.json3", "v.hi-orig.json3", "v.en.json3", "v.de.json3"]
            .iter()
            .map(PathBuf::from)
            .collect();
        files.sort_by_key(|file| rank(file));
        assert_eq!(files[0], PathBuf::from("v.en.json3"));
        assert_eq!(files[1], PathBuf::from("v.hi-orig.json3"));
        assert_eq!(files[2], PathBuf::from("v.bn.json3"));
    }

    #[test]
    fn the_scratch_folder_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let desk = crate::pretend::Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let scratch = Scratch::new(&desk).unwrap();
        let folder = scratch.0.clone();
        fs::write(folder.join("a.m4a"), "x").unwrap();
        assert!(folder.is_dir());
        drop(scratch);
        assert!(!folder.exists());
    }
}
