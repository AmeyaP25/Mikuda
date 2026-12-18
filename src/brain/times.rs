//! One line per task in a file on this PC, so speed is measured, not guessed.

use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::system::System;

pub const FILE: &str = "task-times.csv";
/// "Finished" does not mean correct: the user fills in the last column.
/// The picture is the longest side sent; the list is how long Windows took,
/// on average, to name the things in the front window.
pub const HEAD: &str = "time (UTC),brain,request,first action (s),all (s),replies,ended,\
                        picture,list (ms),correct\n";

pub struct Task<'a> {
    pub brain: &'a str,
    pub request: &'a str,
    /// Looking and waiting are not a first action.
    pub first: Option<Duration>,
    pub all: Duration,
    pub replies: u32,
    pub how: &'a str,
    /// The longest side of the pictures, if any could be sent.
    pub picture: Option<u32>,
    /// How long one list of things took, if there was one.
    pub listing: Option<Duration>,
}

impl<'a> Task<'a> {
    /// A task that needed no picture.
    pub fn plain(brain: &'a str, request: &'a str, all: Duration, how: &'a str) -> Self {
        Self {
            brain,
            request,
            first: None,
            all,
            replies: 0,
            how,
            picture: None,
            listing: None,
        }
    }
}

fn line(now: Duration, task: &Task) -> String {
    let seconds = |time: Duration| format!("{:.1}", time.as_secs_f32());
    // A spreadsheet must not take a request for a formula.
    let formula = task.request.starts_with(['=', '+', '-', '@']);
    let request = format!("{}{}", if formula { "'" } else { "" }, task.request)
        .replace(['\r', '\n'], " ")
        .replace('"', "\"\"");
    format!(
        "{},{},\"{request}\",{},{},{},{},{},{},\n",
        date(now.as_secs()),
        task.brain,
        task.first.map(seconds).unwrap_or_default(),
        seconds(task.all),
        task.replies,
        task.how,
        task.picture
            .map(|size| size.to_string())
            .unwrap_or_default(),
        task.listing
            .map(|took| took.as_millis().to_string())
            .unwrap_or_default(),
    )
}

/// Seconds since 1970 as a date. Counts in blocks of 400 years that start in
/// March, so that the day a leap year adds is the last one.
fn date(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let (block, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!(
        "{:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        block * 400 + year + next,
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

pub fn add(system: &dyn System, task: &Task) {
    let Some(folder) = system.data_folder() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Not writing a time down is no reason to stop.
    let _ = fs::create_dir_all(&folder);
    let file = folder.join(FILE);
    // A file from before these columns is kept beside, under its own head,
    // so no line ends up under the wrong column.
    let first = fs::File::open(&file).ok().and_then(|opened| {
        let mut head = String::new();
        BufReader::new(opened).read_line(&mut head).ok()?;
        Some(head)
    });
    if let Some(head) = &first
        && head.trim_end() != HEAD.trim_end()
    {
        let stamp = date(now.as_secs()).replace([' ', ':'], "-");
        let _ = fs::rename(&file, folder.join(format!("task-times-before-{stamp}.csv")));
    }
    let new = !file.exists();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(file) {
        let head = if new { HEAD } else { "" };
        let _ = file.write_all(format!("{head}{}", line(now, task)).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_lines_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00:00");
        assert_eq!(date(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(date(1_798_761_599), "2026-12-31 23:59:59");
        let task = Task {
            brain: "claude",
            request: "=say \"hi\"\nnow",
            first: None,
            all: Duration::from_millis(2340),
            replies: 2,
            how: "finished",
            picture: Some(1024),
            listing: Some(Duration::from_millis(183)),
        };
        assert_eq!(
            line(Duration::ZERO, &task),
            "1970-01-01 00:00:00,claude,\"'=say \"\"hi\"\" now\",,2.3,2,finished,1024,183,\n"
        );
        let plain = Task::plain(
            "instant",
            "scroll down",
            Duration::from_millis(400),
            "finished",
        );
        assert_eq!(
            line(Duration::ZERO, &plain),
            "1970-01-01 00:00:00,instant,\"scroll down\",,0.4,0,finished,,,\n"
        );
    }

    #[test]
    fn an_older_file_is_kept_beside_and_a_new_one_begins() {
        let dir = tempfile::tempdir().unwrap();
        let desk = crate::pretend::Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let old = "time (UTC),brain,request,first action (s),all (s),replies,ended,correct\n\
                   2026-12-18 10:00:00,claude-code,\"open youtube.com\",1.0,3.0,1,finished,yes\n";
        fs::write(dir.path().join(FILE), old).unwrap();
        add(
            &desk,
            &Task::plain("instant", "scroll down", Duration::ZERO, "finished"),
        );
        add(
            &desk,
            &Task::plain("instant", "scroll up", Duration::ZERO, "finished"),
        );
        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.starts_with(HEAD), "{text}");
        assert_eq!(text.lines().count(), 3, "{text}");
        let kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("task-times-before-")
            })
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].path()).unwrap(), old);
    }
}
