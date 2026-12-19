//! Which requests a quick model may do. Judged by the words alone, with no
//! model trip. Unsure means clever: a hard task on the quick model costs more
//! time than a simple one on the clever model.

/// Claude Code's names for its models.
pub const QUICK_CODE: &str = "haiku";
pub const CLEVER_CODE: &str = "sonnet";
/// The Claude API's names.
pub const QUICK_API: &str = "claude-haiku-5-5";

/// Most words of a simple request.
const WORDS_AT_MOST: usize = 14;
/// Words that join two pieces of work. One join is still simple.
const JOINS: [&str; 5] = ["and", "then", "after", "also", "plus"];
/// Beginnings of words that mean thinking, writing or many items.
const HEAVY: [&str; 30] = [
    "sheet",
    "spreadsheet",
    "table",
    "excel",
    "doc",
    "design",
    "banner",
    "logo",
    "draw",
    "write",
    "essay",
    "story",
    "summar",
    "compare",
    "explain",
    "why",
    "plan",
    "analy",
    "translat",
    "fix",
    "debug",
    "code",
    "research",
    "email",
    "mail",
    "each",
    "every",
    "list",
    "find",
    "figure",
];
/// More than two of something is a bigger task.
const MANY: [&str; 8] = [
    "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// Whether it only says to go on with what was talked about, such as "Okay,
/// go ahead". How hard that is, these words do not tell.
pub fn goes_on(request: &str) -> bool {
    const WORDS: [&str; 16] = [
        "ok", "okay", "yes", "yeah", "sure", "please", "go", "ahead", "on", "do", "it", "continue",
        "proceed", "again", "try", "now",
    ];
    let words = words(request);
    !words.is_empty() && words.iter().all(|word| WORDS.contains(&word.as_str()))
}

/// Whether the quick model may do this request.
pub fn simple(request: &str) -> bool {
    let words = words(request);
    if words.is_empty() || words.len() > WORDS_AT_MOST {
        return false;
    }
    let heavy = |word: &String| HEAVY.iter().any(|start| word.starts_with(start));
    let many =
        |word: &String| MANY.contains(&word.as_str()) || word.parse::<u32>().is_ok_and(|n| n > 2);
    let joins = words
        .iter()
        .filter(|word| JOINS.contains(&word.as_str()))
        .count();
    !words.iter().any(|word| heavy(word) || many(word)) && joins <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_single_tasks_are_simple() {
        for request in [
            "open youtube",
            "search cats on youtube",
            "click the subscribe button",
            "open notepad and type hello",
            "close this tab",
            "play the second video",
            "what is 2 plus 2",
            "scroll down a bit",
            "go to gmail.com",
            "open the first 2 videos",
        ] {
            assert!(simple(request), "{request}");
        }
    }

    #[test]
    fn only_going_on_is_known() {
        for request in ["Okay, go ahead", "yes", "continue", "try again"] {
            assert!(goes_on(request), "{request}");
        }
        for request in ["", "go to gmail.com", "open youtube"] {
            assert!(!goes_on(request), "{request}");
        }
    }

    #[test]
    fn several_steps_writing_and_many_items_are_not() {
        for request in [
            "",
            "find 4 cat videos and put them in a google sheet",
            "open youtube then search cats and then open the first one",
            "write a short story about dogs in notepad",
            "explain what this page says",
            "open the first 5 videos in new tabs",
            "open three tabs",
            "make a banner like this reference",
            "summarize this article",
            "compare the prices on these two pages",
            "please open the settings of this app and turn on the dark mode for every window",
        ] {
            assert!(!simple(request), "{request}");
        }
    }
}
