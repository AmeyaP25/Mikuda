//! "Open the funny cats video", "click Export": find the one thing in the
//! window in front whose name matches, with no model. Strict on purpose:
//! anything unclear goes to the brain.

use crate::system::Thing;

/// What may be clicked this way. Never plain text, fields or check boxes.
const KINDS: [&str; 6] = [
    "link",
    "button",
    "menu item",
    "tab",
    "list item",
    "tree item",
];

/// The verbs, longest first.
const VERBS: [&str; 11] = [
    "click on ",
    "click ",
    "open ",
    "play ",
    "press ",
    "select ",
    "choose ",
    "tap ",
    "watch ",
    "go to ",
    "show ",
];

/// Words that say nothing about which thing is meant.
const EMPTY: [&str; 30] = [
    "the", "a", "an", "on", "of", "to", "in", "and", "with", "for", "that", "this", "says",
    "video", "videos", "link", "button", "tab", "menu", "item", "option", "called", "named",
    "titled", "about", "one", "page", "me", "please", "it",
];

/// Small letters and numbers, one word each.
pub fn plain_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// "cats" and "cat" are the same word here.
pub fn same_word(a: &str, b: &str) -> bool {
    let one = |word: &str| -> String {
        if word.len() > 3 {
            word.strip_suffix('s').unwrap_or(word).to_string()
        } else {
            word.to_string()
        }
    };
    a == b || one(a) == one(b)
}

/// The words that name the thing, if the request is "verb + a name".
/// `request` is already cleaned by `words::words`.
pub fn wanted(request: &str) -> Option<Vec<String>> {
    let rest = VERBS.iter().find_map(|verb| request.strip_prefix(verb))?;
    let words: Vec<String> = plain_words(rest)
        .into_iter()
        .filter(|word| !EMPTY.contains(&word.as_str()))
        .collect();
    (!words.is_empty() && words.len() <= 12).then_some(words)
}

/// "Open YouTube tab" means a tab that is open already: the only one whose
/// name has all the words, however long it is. Browsers add to tab names.
pub fn pick_tab(query: &[String], things: &[Thing]) -> Option<usize> {
    let mut found = things.iter().enumerate().filter(|(_, thing)| {
        let name = plain_words(&thing.name);
        thing.kind == "tab"
            && thing.area.width > 0
            && thing.area.height > 0
            && query
                .iter()
                .all(|word| name.iter().any(|n| same_word(n, word)))
    });
    let (only, _) = found.next()?;
    found.next().is_none().then_some(only)
}

/// The one thing that is meant, or `None` when it is not clear.
pub fn pick(query: &[String], things: &[Thing]) -> Option<usize> {
    let has = |name: &[String], word: &String| name.iter().any(|n| same_word(n, word));
    let mut found: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, thing) in things.iter().enumerate() {
        if !KINDS.contains(&thing.kind) || thing.area.width <= 0 || thing.area.height <= 0 {
            continue;
        }
        let name = plain_words(&thing.name);
        if name.is_empty() || !query.iter().all(|word| has(&name, word)) {
            continue;
        }
        // One word may only name a short thing: "Export", not every title
        // with "cats" in it.
        if query.len() == 1 && name.len() > 3 {
            continue;
        }
        found.push((i, name));
    }
    // The same link twice, such as a picture and a title, is one thing.
    let key =
        |i: usize, name: &[String]| things[i].address.clone().unwrap_or_else(|| name.join(" "));
    let mut keys: Vec<String> = found.iter().map(|(i, name)| key(*i, name)).collect();
    keys.dedup();
    keys.sort();
    keys.dedup();
    match keys.len() {
        0 => None,
        1 => found.first().map(|(i, _)| *i),
        // Several: only a name that is exactly the words asked for.
        _ => {
            let exact: Vec<&(usize, Vec<String>)> = found
                .iter()
                .filter(|(_, name)| {
                    name.len() == query.len()
                        && name.iter().zip(query).all(|(n, q)| same_word(n, q))
                })
                .collect();
            let mut exact_keys: Vec<String> = exact.iter().map(|(i, name)| key(*i, name)).collect();
            exact_keys.sort();
            exact_keys.dedup();
            (exact_keys.len() == 1).then(|| exact[0].0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Rect;

    fn thing(kind: &'static str, name: &str, address: Option<&str>) -> Thing {
        Thing {
            kind,
            name: name.into(),
            address: address.map(String::from),
            keys: None,
            area: Rect {
                x: 10,
                y: 10,
                width: 50,
                height: 20,
            },
        }
    }

    fn query(request: &str) -> Vec<String> {
        wanted(request).unwrap()
    }

    #[test]
    fn only_a_verb_and_a_name() {
        assert_eq!(query("open the funny cats video"), ["funny", "cats"]);
        assert_eq!(query("click on export"), ["export"]);
        assert_eq!(
            query("play cats compilation 2024"),
            ["cats", "compilation", "2024"]
        );
        for no in [
            "open the",
            "what is this",
            "type hello",
            "find cats",
            "open",
        ] {
            assert!(wanted(no).is_none(), "{no}");
        }
    }

    #[test]
    fn one_clear_match_is_picked() {
        let page = [
            thing("link", "Funny Cats Compilation 2024", Some("v=1")),
            thing("link", "Funny Cats Compilation 2024", Some("v=1")),
            thing("link", "Dogs being dogs", Some("v=2")),
            thing("text", "funny cats in the comments", None),
            thing("button", "Export", None),
            thing("button", "Export as PDF", None),
        ];
        assert_eq!(
            pick(&query("play the funny cat compilation"), &page),
            Some(0)
        );
        assert_eq!(pick(&query("open dogs being dogs"), &page), Some(2));
        // "Export" is exactly one of them.
        assert_eq!(pick(&query("click export"), &page), Some(4));
        assert_eq!(pick(&query("click export as pdf"), &page), Some(5));
    }

    #[test]
    fn a_named_tab_is_one_that_is_open() {
        let mut tabs = vec![
            thing("link", "YouTube", Some("https://youtube.com")),
            thing("tab", "YouTube - High memory usage - 1.2 GB", None),
            thing("tab", "Facebook", None),
        ];
        assert_eq!(pick_tab(&query("open youtube tab"), &tabs), Some(1));
        assert_eq!(pick_tab(&query("open new youtube tab"), &tabs), None);
        // Two of them: the brain looks or asks.
        tabs.push(thing("tab", "Cats - YouTube", None));
        assert_eq!(pick_tab(&query("open youtube tab"), &tabs), None);
        assert_eq!(pick_tab(&query("open cats youtube tab"), &tabs), Some(3));
    }

    #[test]
    fn anything_unclear_goes_to_the_brain() {
        let page = [
            thing("link", "Funny Cats Compilation", Some("v=1")),
            thing("link", "Funny Cats Fails", Some("v=3")),
            thing("link", "Cats", Some("v=4")),
            thing("text", "Hats for sale", None),
            thing("check box", "Remember me", None),
            thing("field", "Search", None),
        ];
        // Two different videos.
        assert_eq!(pick(&query("open funny cats"), &page), None);
        // One word, and many long names have it: only the short one counts.
        assert_eq!(pick(&query("open cats"), &page), Some(2));
        // Plain text, check boxes and fields are never clicked this way.
        assert_eq!(pick(&query("click hats for sale"), &page), None);
        assert_eq!(pick(&query("click remember me"), &page), None);
        assert_eq!(pick(&query("open search"), &page), None);
        // Heard wrong: no match.
        assert_eq!(pick(&query("play funny hats"), &page), None);
    }
}
