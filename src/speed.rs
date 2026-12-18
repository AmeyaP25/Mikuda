//! `mikuda times`: the speed table, made from the task times on this PC and
//! the user's own times by hand. See `docs/describe/plans/speed.md` and
//! `test-tasks.md`. Only reads, except for making an empty hand-times file.

use std::{collections::BTreeMap, fs, path::Path};

use crate::{brain::times, system::System};

/// The test tasks, word for word as in `test-tasks.md`. Task 12 is the
/// user's own, so its words come from the hand-times file.
pub const TEST_TASKS: [&str; 11] = [
    "Open Notepad and type hello from Mikuda",
    "Open youtube.com",
    "Search the web for weather today",
    "Open Calculator and work out 48 times 37",
    "Open my Downloads folder",
    "Make a new folder called Test on the desktop",
    "Scroll down",
    "Open the Display page in Windows Settings",
    "Copy the address of this browser tab and paste it into Notepad",
    "Open a new browser tab and go to wikipedia.org",
    "Find 4 YouTube videos about cats and list their titles and links in a new Google Sheet",
];

const HAND_FILE: &str = "hand-times.csv";
const HAND_START: &str = "# Your own times by hand, in seconds, for the test tasks in \
                          test-tasks.md: number,seconds\n\
                          # Task 12 is yours: add its exact words after the seconds, such as\n\
                          # 12,40,crop this picture to a square\n";
/// A change smaller than this is "the same".
const SAME: f32 = 0.10;

/// One line of the task times.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub time: String,
    pub brain: String,
    pub request: String,
    pub first: Option<f32>,
    pub all: Option<f32>,
    pub replies: Option<f32>,
    pub ended: String,
    pub listing: Option<f32>,
    /// What the user wrote: yes or no.
    pub correct: Option<bool>,
}

/// The fields of one CSV line. Quotes may hold commas and doubled quotes.
fn fields(line: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match (letter, quoted) {
            ('"', true) if letters.peek() == Some(&'"') => {
                letters.next();
                field.push('"');
            }
            ('"', _) => quoted = !quoted,
            (',', false) => all.push(std::mem::take(&mut field)),
            (letter, _) => field.push(letter),
        }
    }
    all.push(field);
    all
}

fn yes_or_no(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "yes" | "y" | "1" | "true" | "ok" | "✓" | "✅" => Some(true),
        "no" | "n" | "0" | "false" | "✗" | "❌" => Some(false),
        _ => None,
    }
}

/// The lines of one task-times file, each read by its own head, so older
/// files with fewer columns count too.
pub fn rows(text: &str) -> Vec<Row> {
    let mut lines = text.lines();
    let Some(head) = lines.next() else {
        return Vec::new();
    };
    let head = fields(head);
    let at = |name: &str| head.iter().position(|field| field.trim() == name);
    let (time, brain, request) = (at("time (UTC)"), at("brain"), at("request"));
    let (first, all, replies) = (at("first action (s)"), at("all (s)"), at("replies"));
    let (ended, listing, correct) = (at("ended"), at("list (ms)"), at("correct"));
    let (Some(time), Some(brain), Some(request)) = (time, brain, request) else {
        return Vec::new();
    };
    lines
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields = fields(line);
            let text = |at: Option<usize>| {
                at.and_then(|at| fields.get(at))
                    .map(|field| field.trim().to_string())
                    .unwrap_or_default()
            };
            let number = |at: Option<usize>| text(at).parse::<f32>().ok();
            let mut asked = text(Some(request));
            // Written with a mark so a spreadsheet does not take it for a formula.
            if asked.starts_with('\'') {
                asked.remove(0);
            }
            Row {
                time: text(Some(time)),
                brain: text(Some(brain)),
                request: asked,
                first: number(first),
                all: number(all),
                replies: number(replies),
                ended: text(ended),
                listing: number(listing),
                correct: yes_or_no(&text(correct)),
            }
        })
        .collect()
}

/// Words only, small letters, without "hey Mikuda" before them: a spoken
/// request is written a little differently each time.
pub fn plain(text: &str) -> String {
    let words: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let mut words: Vec<&str> = words.split_whitespace().collect();
    for start in [["hey", "mikuda"].as_slice(), ["mikuda"].as_slice()] {
        if words.starts_with(start) {
            words.drain(..start.len());
        }
    }
    words.join(" ")
}

/// The user's times by hand: task number, seconds, and the words of task 12.
#[derive(Debug, Default, PartialEq)]
pub struct ByHand {
    pub seconds: BTreeMap<usize, f32>,
    pub own_task: Option<String>,
}

pub fn by_hand(text: &str) -> ByHand {
    let mut hand = ByHand::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields = fields(line);
        let Some(number) = fields.first().and_then(|n| n.trim().parse::<usize>().ok()) else {
            continue;
        };
        if !(1..=12).contains(&number) {
            continue;
        }
        if let Some(seconds) = fields
            .get(1)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|s| *s > 0.0)
        {
            hand.seconds.insert(number, seconds);
        }
        if number == 12
            && let Some(words) = fields.get(2).map(|w| w.trim()).filter(|w| !w.is_empty())
        {
            hand.own_task = Some(words.to_string());
        }
    }
    hand
}

/// Which test task a request is, if any.
fn task_number(request: &str, hand: &ByHand) -> Option<usize> {
    let asked = plain(request);
    if asked.is_empty() {
        return None;
    }
    if let Some(i) = TEST_TASKS.iter().position(|task| plain(task) == asked) {
        return Some(i + 1);
    }
    hand.own_task
        .as_deref()
        .is_some_and(|own| plain(own) == asked)
        .then_some(12)
}

fn middle(mut values: Vec<f32>) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let half = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        f32::midpoint(values[half - 1], values[half])
    } else {
        values[half]
    })
}

/// What a group of tries came to.
#[derive(Debug, Default, PartialEq)]
struct Sum {
    tries: usize,
    finished: usize,
    first: Option<f32>,
    all: Option<f32>,
    replies: Option<f32>,
    listing: Option<f32>,
    right: usize,
    marked: usize,
}

fn sum(rows: &[&Row]) -> Sum {
    // A time counts only when the work finished: a stopped task is quick
    // for the wrong reason.
    let done: Vec<&&Row> = rows.iter().filter(|r| r.ended == "finished").collect();
    let pick = |get: fn(&Row) -> Option<f32>| middle(done.iter().filter_map(|r| get(r)).collect());
    Sum {
        tries: rows.len(),
        finished: done.len(),
        first: pick(|r| r.first),
        all: pick(|r| r.all),
        replies: pick(|r| r.replies),
        listing: pick(|r| r.listing),
        right: rows.iter().filter(|r| r.correct == Some(true)).count(),
        marked: rows.iter().filter(|r| r.correct.is_some()).count(),
    }
}

fn shown(value: Option<f32>) -> String {
    value.map_or("–".into(), |v| format!("{v:.1}"))
}

/// "Faster", "slower" or "same", from the middle whole times.
fn verdict(before: Option<f32>, after: Option<f32>) -> &'static str {
    match (before, after) {
        (None, None) => "–",
        (None, Some(_)) => "new",
        (Some(_), None) => "not tried again",
        (Some(before), Some(after)) if after < before * (1.0 - SAME) => "**faster**",
        (Some(before), Some(after)) if after > before * (1.0 + SAME) => "**slower**",
        _ => "same",
    }
}

fn whole(before: &Sum, after: &Sum, split: bool) -> String {
    if split {
        format!("{} → {}", shown(before.all), shown(after.all))
    } else {
        shown(after.all)
    }
}

fn tries(sum: &Sum) -> String {
    format!("{} ({} finished)", sum.tries, sum.finished)
}

fn correct(sum: &Sum) -> String {
    if sum.marked == 0 {
        "not marked".into()
    } else {
        format!("{}/{}", sum.right, sum.marked)
    }
}

/// The tables, in Markdown. With `since`, lines before that day are "before"
/// and the rest "after".
pub fn table(rows: &[Row], hand: &ByHand, since: Option<&str>) -> String {
    let split = since.is_some();
    let after_of = |row: &Row| since.is_none_or(|day| row.time.as_str() >= day);
    let mut text = String::from("## Test tasks\n\n");
    if let Some(day) = since {
        text += &format!(
            "Before {day} → from {day} on. Times are middle values of finished tries.\n\n"
        );
    } else {
        text += "Times are middle values of finished tries.\n\n";
    }
    text += "| # | By hand (s) | Brain | Tries | First action (s) | Whole (s) | Replies | Correct | Faster than by hand |";
    if split {
        text += " Change |";
    }
    text += "\n|---|---|---|---|---|---|---|---|---|";
    if split {
        text += "---|";
    }
    text += "\n";
    let mut groups: BTreeMap<(usize, String), Vec<&Row>> = BTreeMap::new();
    for row in rows {
        if let Some(number) = task_number(&row.request, hand) {
            groups
                .entry((number, row.brain.clone()))
                .or_default()
                .push(row);
        }
    }
    let mut seen = Vec::new();
    for ((number, brain), group) in &groups {
        seen.push(*number);
        let (after, before): (Vec<&Row>, Vec<&Row>) =
            group.iter().copied().partition(|row| after_of(row));
        let (after, before) = (sum(&after), sum(&before));
        let hand_time = hand.seconds.get(number).copied();
        let faster = match (hand_time, after.all) {
            (Some(hand), Some(all)) if all > 0.0 => format!("{:.1}×", hand / all),
            _ => "–".into(),
        };
        text += &format!(
            "| {number} | {} | {brain} | {} | {} | {} | {} | {} | {faster} |",
            shown(hand_time),
            tries(&after),
            shown(after.first),
            whole(&before, &after, split),
            shown(after.replies),
            correct(&after),
        );
        if split {
            text += &format!(" {} |", verdict(before.all, after.all));
        }
        text += "\n";
    }
    let missing: Vec<String> = (1..=12)
        .filter(|n| !seen.contains(n))
        .map(|n| n.to_string())
        .collect();
    if !missing.is_empty() {
        text += &format!("\nNot tried yet: {}.\n", missing.join(", "));
    }
    if hand.seconds.is_empty() {
        text += &format!("No times by hand yet: write them in {HAND_FILE} in Mikuda's folder.\n");
    }

    text += "\n## Every request, by brain\n\n";
    text += "| Brain | Tries | First action (s) | Whole (s) | Replies | List of things (ms) |";
    if split {
        text += " Change |";
    }
    text += "\n|---|---|---|---|---|---|";
    if split {
        text += "---|";
    }
    text += "\n";
    let mut brains: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in rows {
        brains.entry(&row.brain).or_default().push(row);
    }
    for (brain, group) in brains {
        let (after, before): (Vec<&Row>, Vec<&Row>) =
            group.into_iter().partition(|row| after_of(row));
        let (after, before) = (sum(&after), sum(&before));
        text += &format!(
            "| {brain} | {} | {} | {} | {} | {} |",
            tries(&after),
            shown(after.first),
            whole(&before, &after, split),
            shown(after.replies),
            after.listing.map_or("–".into(), |ms| format!("{ms:.0}")),
        );
        if split {
            text += &format!(" {} |", verdict(before.all, after.all));
        }
        text += "\n";
    }
    if rows.is_empty() {
        text += "\nNo task times yet: use Mikuda, and each request is written down.\n";
    }
    text
}

/// Every task-times file in the folder: the one in use and those kept from
/// before its columns changed.
fn all_rows(folder: &Path) -> Vec<Row> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name == times::FILE
                || (name.starts_with("task-times-before-") && name.ends_with(".csv"))
        })
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|file| fs::read_to_string(file).ok())
        .flat_map(|text| rows(&text))
        .collect()
}

fn a_day(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    matches!(parts[..], [y, m, d] if y.len() == 4 && m.len() == 2 && d.len() == 2
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())))
}

/// `mikuda times [--since YYYY-MM-DD]`.
pub fn run(system: &dyn System, words: &[&str]) -> Result<String, String> {
    const USE: &str = "Use: mikuda times [--since YYYY-MM-DD]";
    let since = match words {
        [] => None,
        ["--since", day] if a_day(day) => Some(*day),
        _ => return Err(USE.into()),
    };
    let folder = system
        .data_folder()
        .ok_or("I cannot find Mikuda's folder.")?;
    let hand_file = folder.join(HAND_FILE);
    let mut text = String::new();
    let hand = match fs::read_to_string(&hand_file) {
        Ok(hand) => by_hand(&hand),
        Err(_) => {
            // An empty one to fill in. Not making it is no reason to stop.
            let _ = fs::create_dir_all(&folder);
            let blank: String = (1..=12).map(|n| format!("{n},\n")).collect();
            if fs::write(&hand_file, format!("{HAND_START}{blank}")).is_ok() {
                text += &format!(
                    "Made {} for your times by hand. Fill it in and run this again.\n\n",
                    hand_file.display()
                );
            }
            ByHand::default()
        }
    };
    text += &table(&all_rows(&folder), &hand, since);
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE_TEXT: &str = "time (UTC),brain,request,first action (s),all (s),replies,ended,picture,list (ms),correct\n\
        2026-12-18 10:00:00,claude-code,\"Open youtube.com\",2.0,9.0,3,finished,1568,300,yes\n\
        2026-12-18 10:01:00,claude-code,\"Hey Mikuda, open YouTube.com.\",2.2,11.0,3,finished,1568,320,\n\
        2026-12-20 10:00:00,claude-code,\"open youtube.com\",1.0,3.0,1,finished,1568,180,yes\n\
        2026-12-20 10:01:00,claude-code,\"open youtube.com\",0.5,1.0,1,stopped,1568,180,\n\
        2026-12-20 10:02:00,instant,\"scroll down\",,0.4,0,finished,,,yes\n\
        2026-12-20 10:03:00,claude,\"say \"\"hi, you\"\"\",,2.0,1,finished,1024,,\n";

    #[test]
    fn lines_are_read_by_their_own_head() {
        let all = rows(FILE_TEXT);
        assert_eq!(all.len(), 6);
        assert_eq!(all[0].request, "Open youtube.com");
        assert_eq!(all[0].listing, Some(300.0));
        assert_eq!(all[0].correct, Some(true));
        assert_eq!(all[1].correct, None);
        assert_eq!(all[4].first, None);
        assert_eq!(all[5].request, "say \"hi, you\"");
        // An older file has no picture or list columns.
        let old = rows(
            "time (UTC),brain,request,first action (s),all (s),replies,ended,correct\n\
             2026-12-18 10:00:00,claude,\"'=1+1\",1.0,2.0,1,finished,no\n",
        );
        assert_eq!(old[0].request, "=1+1");
        assert_eq!(old[0].listing, None);
        assert_eq!(old[0].correct, Some(false));
        assert!(rows("").is_empty());
        assert!(rows("a,b\n1,2\n").is_empty(), "a file of something else");
    }

    #[test]
    fn spoken_requests_match_the_test_tasks() {
        let hand = by_hand("12,40,Crop this picture to a square\n");
        assert_eq!(task_number("Open youtube.com", &hand), Some(2));
        assert_eq!(task_number("Hey Mikuda, open YouTube.com.", &hand), Some(2));
        assert_eq!(task_number("mikuda scroll down", &hand), Some(7));
        assert_eq!(
            task_number("crop this picture to a square!", &hand),
            Some(12)
        );
        assert_eq!(task_number("open youtube.com now", &hand), None);
        assert_eq!(task_number("", &hand), None);
        assert_eq!(TEST_TASKS.len(), 11);
    }

    #[test]
    fn hand_times_skip_notes_and_nonsense() {
        let hand = by_hand(&format!(
            "{HAND_START}1,12.5\n2,\n7,abc\n13,9\n0,1\n12,40,crop it\n"
        ));
        assert_eq!(hand.seconds.len(), 2);
        assert_eq!(hand.seconds[&1], 12.5);
        assert_eq!(hand.seconds[&12], 40.0);
        assert_eq!(hand.own_task.as_deref(), Some("crop it"));
    }

    #[test]
    fn middles_count_only_finished_tries() {
        assert_eq!(middle(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(middle(vec![4.0, 1.0]), Some(2.5));
        assert_eq!(middle(Vec::new()), None);
        let all = rows(FILE_TEXT);
        let youtube: Vec<&Row> = all[2..4].iter().collect();
        let got = sum(&youtube);
        assert_eq!((got.tries, got.finished), (2, 1));
        assert_eq!(got.all, Some(3.0), "the stopped try is not a time");
        assert_eq!((got.right, got.marked), (1, 1));
    }

    #[test]
    fn the_table_says_what_got_faster() {
        let all = rows(FILE_TEXT);
        let hand = by_hand("2,15\n");
        let text = table(&all, &hand, Some("2026-12-20"));
        // Before: 9 and 11 finished, middle 10. After: 3. By hand 15: 5 times.
        assert!(
            text.contains("| 2 | 15.0 | claude-code | 2 (1 finished) | 1.0 | 10.0 → 3.0 | 1.0 | 1/1 | 5.0× | **faster** |"),
            "{text}"
        );
        assert!(
            text.contains("| 7 | – | instant | 1 (1 finished) |"),
            "{text}"
        );
        assert!(
            text.contains("| instant | 1 (1 finished) | – | – → 0.4 |"),
            "{text}"
        );
        assert!(text.contains("| new |"), "{text}");
        assert!(
            text.contains("Not tried yet: 1, 3, 4, 5, 6, 8, 9, 10, 11, 12."),
            "{text}"
        );
        let whole = table(&all, &hand, None);
        assert!(!whole.contains("→"), "{whole}");
        assert!(
            whole.contains("| 2 | 15.0 | claude-code | 4 (3 finished) | 2.0 | 9.0 |"),
            "{whole}"
        );
        assert!(table(&[], &ByHand::default(), None).contains("No task times yet"));
    }

    #[test]
    fn verdicts() {
        assert_eq!(verdict(Some(10.0), Some(9.5)), "same");
        assert_eq!(verdict(Some(10.0), Some(8.0)), "**faster**");
        assert_eq!(verdict(Some(10.0), Some(12.0)), "**slower**");
        assert_eq!(verdict(Some(10.0), None), "not tried again");
    }

    #[test]
    fn the_command_reads_the_folder_and_makes_a_hand_file() {
        let dir = tempfile::tempdir().unwrap();
        let desk = crate::pretend::Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        fs::write(dir.path().join(times::FILE), FILE_TEXT).unwrap();
        fs::write(
            dir.path().join("task-times-before-2026-12-17-00-00-00.csv"),
            "time (UTC),brain,request,first action (s),all (s),replies,ended,correct\n\
             2026-12-17 10:00:00,claude-code,\"open youtube.com\",5.0,20.0,6,finished,yes\n",
        )
        .unwrap();
        let text = run(&desk, &[]).unwrap();
        assert!(text.contains("Made "), "{text}");
        assert!(dir.path().join(HAND_FILE).exists());
        assert!(
            text.contains("| 2 | – | claude-code | 5 (4 finished) |"),
            "{text}"
        );
        let again = run(&desk, &["--since", "2026-12-20"]).unwrap();
        assert!(!again.contains("Made "), "{again}");
        assert!(run(&desk, &["--since", "yesterday"]).is_err());
        assert!(run(&desk, &["now"]).is_err());
    }
}
