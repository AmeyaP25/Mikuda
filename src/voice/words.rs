//! Text on its way to the voice: cut into sentences, cleared of markup, and
//! made of words the voice's word list knows. Kokoro silently skips the rest.
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write as _,
};

use super::sounds;

/// Long text with no full stop is cut here, so speaking can start.
const LONG: usize = 200;

/// Take the finished sentences out of `buffer`, leaving what may still grow.
pub fn sentences(buffer: &mut String) -> Vec<String> {
    let mut found = Vec::new();
    loop {
        let mut cut = None;
        let mut chars = buffer.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let after = chars.peek().map(|&(_, next)| next);
            // "3.5" and "github.com" do not end a sentence.
            let stop = matches!(c, '.' | '!' | '?') && after.is_some_and(char::is_whitespace);
            // The Bangla full stop, the dari, is never part of a number.
            let stop = stop || c == '\u{0964}';
            let long = at >= LONG && c == ' ';
            if c == '\n' || stop || long {
                cut = Some(at + c.len_utf8());
                break;
            }
        }
        let Some(cut) = cut else { return found };
        let sentence: String = buffer.drain(..cut).collect();
        if sentence.chars().any(char::is_alphanumeric) {
            found.push(sentence.trim().to_owned());
        }
    }
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

fn number(n: u64, out: &mut Vec<String>) {
    for (size, name) in [
        (1_000_000_000, "billion"),
        (1_000_000, "million"),
        (1000, "thousand"),
        (100, "hundred"),
    ] {
        if n >= size {
            number(n / size, out);
            out.push(name.into());
            if !n.is_multiple_of(size) {
                number(n % size, out);
            }
            return;
        }
    }
    if n < 20 {
        out.push(ONES[n as usize].into());
    } else {
        out.push(TENS[n as usize / 10].into());
        if !n.is_multiple_of(10) {
            out.push(ONES[n as usize % 10].into());
        }
    }
}

fn digits(text: &str, out: &mut Vec<String>) {
    // Long runs, and ones starting with 0, are codes rather than amounts.
    match text.parse() {
        Ok(n) if text.len() <= 9 && (text.len() == 1 || !text.starts_with('0')) => number(n, out),
        _ => out.extend(text.bytes().map(|d| ONES[usize::from(d - b'0')].to_owned())),
    }
}

/// The only words of two letters that a longer word is cut into, as in
/// "plugin". The list has many odd ones.
const SMALL: [&str; 8] = ["by", "go", "in", "my", "no", "on", "to", "up"];

/// A word the list does not have: as two it does, sounded out, or letter by
/// letter. `written` has its capitals, which tell "IT" from a name.
fn unknown(word: &str, written: &str, known: &HashSet<String>, out: &mut Vec<String>) {
    // A name is not to be cut into chance words, as "Nusrat" into "nus rat".
    let name = written.starts_with(char::is_uppercase);
    let least = if name { 4 } else { 3 };
    let part = |part: &str| {
        known.contains(part) && (part.len() >= least || !name && SMALL.contains(&part))
    };
    let split = (2..word.len().saturating_sub(1))
        .rev()
        .filter(|&i| word.is_char_boundary(i))
        .map(|i| word.split_at(i))
        .find(|(a, b)| part(a) && part(b));
    match split {
        Some((a, b)) => out.extend([a.to_owned(), b.to_owned()]),
        None => match sounds::out(written) {
            Some(word) => out.push(word),
            None => out.extend(word.chars().map(String::from)),
        },
    }
}

/// Rewrite a sentence so that every word of it gets spoken. `known` holds the
/// lowercase words of the word list.
pub fn speakable(text: &str, known: &HashSet<String>) -> String {
    let mut out: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        if token.contains("://") {
            out.push("a link".into());
            continue;
        }
        let token = token.replace('’', "'");
        // Trailing punctuation is where the voice pauses.
        let end = token.chars().rev().find(|c| !"*_`\"')]".contains(*c));
        let pause = end.filter(|c| ".,!?:;".contains(*c));
        let before = out.len();
        let mut run = String::new();
        let mut chars = token.chars().peekable();
        let flush = |run: &mut String, out: &mut Vec<String>| {
            let written = run.trim_matches('\'');
            let word = written.to_lowercase();
            if word.is_empty() {
            } else if word.bytes().all(|b| b.is_ascii_digit()) {
                digits(&word, out);
            } else if known.contains(&word) {
                out.push(word);
            } else {
                unknown(&word, written, known, out);
            }
            run.clear();
        };
        while let Some(c) = chars.next() {
            let digit = run.ends_with(|c: char| c.is_ascii_digit());
            if c.is_alphabetic() || c.is_ascii_digit() || c == '\'' {
                // "5pm" is a number and a word.
                if !run.is_empty() && c != '\'' && digit != c.is_ascii_digit() {
                    flush(&mut run, &mut out);
                }
                run.push(c);
                continue;
            }
            flush(&mut run, &mut out);
            let number_follows = chars.peek().is_some_and(char::is_ascii_digit);
            match c {
                '.' if digit && number_follows => out.push("point".into()),
                '.' if chars.peek().is_some_and(|c| c.is_alphabetic()) => out.push("dot".into()),
                '%' => out.push("percent".into()),
                '&' => out.push("and".into()),
                '+' => out.push("plus".into()),
                _ => {}
            }
        }
        flush(&mut run, &mut out);
        if let Some(pause) = pause
            && out.len() > before
            && let Some(last) = out.last_mut()
        {
            last.push(pause);
        }
    }
    out.join(" ")
}

/// Words the list lacks, spelled in its own sounds. The name comes first.
const OWN: [(&str, &str); 36] = [
    ("mikuda", "m i k ˈ u d ə"),
    ("api", "ˌ A p ˌ i ˈ I"),
    ("canva", "k ˈ æ n v ə"),
    ("chatgpt", "ʧ ˌ æ t ʤ ˌ i p ˌ i t ˈ i"),
    ("config", "k ˈ ɑ n f ɪ ɡ"),
    ("ctrl", "k ə n t ɹ ˈ O l"),
    ("davinci", "d ə v ˈ ɪ n ʧ i"),
    ("dropbox", "d ɹ ˈ ɑ p b ˌ ɑ k s"),
    ("esc", "ə s k ˈ A p"),
    ("figma", "f ˈ ɪ ɡ m ə"),
    ("firefox", "f ˈ I ə ɹ f ˌ ɑ k s"),
    ("github", "ɡ ˈ ɪ t h ˌ ʌ b"),
    ("gmail", "ʤ ˈ i m ˌ A l"),
    ("ipad", "ˈ I p ˌ æ d"),
    ("iphone", "ˈ I f ˌ O n"),
    ("jpeg", "ʤ ˈ A p ˌ ɛ ɡ"),
    ("jpg", "ʤ ˈ A p ˌ ɛ ɡ"),
    ("json", "ʤ ˈ A s ᵊ n"),
    ("linkedin", "l ˌ ɪ ŋ k t ˈ ɪ n"),
    ("microsoft", "m ˈ I k ɹ ə s ˌ ɔ f t"),
    ("openai", "ˌ O p ᵊ n ˌ A ˈ I"),
    ("photopea", "f ˈ O ɾ O p ˌ i"),
    ("pinterest", "p ˈ ɪ n t ɹ ə s t"),
    ("plugin", "p l ˈ ʌ ɡ ˌ ɪ n"),
    ("popup", "p ˈ ɑ p ˌ ʌ p"),
    ("priya", "p ɹ ˈ i j ə"),
    ("reddit", "ɹ ˈ ɛ ɾ ᵻ t"),
    ("sarvam", "s ˈ ɑ ɹ v ə m"),
    ("shubh", "ʃ ˈ u b"),
    ("spotify", "s p ˈ ɑ ɾ ə f ˌ I"),
    ("tiktok", "t ˈ ɪ k t ˌ ɑ k"),
    ("vivaldi", "v ᵻ v ˈ ɑ l d i"),
    ("vscode", "v ˌ i ˌ ɛ s k ˈ O d"),
    ("whatsapp", "w ˈ ʌ t s ˌ æ p"),
    ("wifi", "w ˈ I f ˌ I"),
    ("wikipedia", "w ˌ ɪ k ᵻ p ˈ i d i ə"),
];

/// Whether a short word doubles its last letter before an ending, as in
/// "unpin" and "unpinned".
fn doubles(word: &str) -> bool {
    let vowel = |c: u8| b"aeiou".contains(&c);
    match word.as_bytes() {
        // "quit" doubles too, but "wait" does not.
        [.., a, b, c] => {
            word.len() <= 6 && !vowel(*a) && vowel(*b) && !vowel(*c) && !b"wxy".contains(c)
        }
        _ => false,
    }
}

/// Lines to add to the word list, which has "open" but not "opens" or
/// "opened", and "copy" but not "copied". Also returns every lowercase word
/// the voice then knows.
pub fn more_words(list: &str) -> (String, HashSet<String>) {
    // In order, so that the same words are made every time.
    let mut words: BTreeMap<&str, &str> = list
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect();
    let mut known: HashSet<String> = words.keys().map(|w| (*w).to_owned()).collect();
    let mut more = sounds::lines();
    let mut add = |word: String, sounds: &str, end: &str| {
        if known.insert(word.clone()) {
            let end = if end.is_empty() {
                ""
            } else {
                &format!(" {end}")
            };
            let _ = writeln!(more, "{word} {sounds}{end}");
        }
    };
    for (word, sounds) in OWN {
        add(word.to_owned(), sounds, "");
        words.entry(word).or_insert(sounds);
    }
    // Words in "e" go first: "pined" is from "pine", not from "pin".
    let (with_e, others): (Vec<_>, Vec<_>) = words.iter().partition(|(w, _)| w.ends_with('e'));
    for (&word, &sounds) in with_e.into_iter().chain(others) {
        if word.len() < 2 || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            continue;
        }
        let last = sounds.chars().last().unwrap_or(' ');
        let s = match last {
            'p' | 't' | 'k' | 'f' | 'θ' => "s",
            's' | 'z' | 'ʃ' | 'ʒ' | 'ʧ' | 'ʤ' => "ᵻ z",
            _ => "z",
        };
        let ed = match last {
            't' | 'd' => "ᵻ d",
            'p' | 'k' | 'f' | 'θ' | 's' | 'ʃ' | 'ʧ' => "t",
            _ => "d",
        };
        add(format!("{word}'s"), sounds, s);
        // "copy" gives "copies" and "copied", but "play" gives "plays".
        let y = word
            .strip_suffix('y')
            .filter(|stem| !stem.ends_with(['a', 'e', 'i', 'o', 'u']));
        if let Some(stem) = y {
            add(format!("{stem}ies"), sounds, s);
            add(format!("{stem}ied"), sounds, ed);
            add(format!("{word}ing"), sounds, "ɪ ŋ");
            continue;
        }
        let plural = if s == "ᵻ z" && !word.ends_with('e') {
            "es"
        } else {
            "s"
        };
        add(format!("{word}{plural}"), sounds, s);
        if let Some(stem) = word.strip_suffix('e') {
            add(format!("{word}d"), sounds, ed);
            add(format!("{stem}ing"), sounds, "ɪ ŋ");
        } else {
            add(format!("{word}ed"), sounds, ed);
            add(format!("{word}ing"), sounds, "ɪ ŋ");
            if doubles(word) {
                let end = &word[word.len() - 1..];
                add(format!("{word}{end}ed"), sounds, ed);
                add(format!("{word}{end}ing"), sounds, "ɪ ŋ");
            }
        }
    }
    (more, known)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "open ˈ O p ᵊ n\nrename ɹ i n ˈ A m\nthat ð ˈ æ t\n\
        note n ˈ O t\npad p ˈ æ d\npoint p ˈ YOnt";

    #[test]
    fn sentences_wait_until_they_are_whole() {
        let mut buffer = "It is 3.5 GB. Saved to github.com".to_owned();
        assert_eq!(sentences(&mut buffer), ["It is 3.5 GB."]);
        assert_eq!(buffer, " Saved to github.com");
        buffer.push_str("! Bye.\n\n**");
        assert_eq!(sentences(&mut buffer), ["Saved to github.com!", "Bye."]);
        assert!(!sentences(&mut "word ".repeat(100)).is_empty());
    }

    #[test]
    fn word_endings_are_added_in_the_right_sounds() {
        let (more, known) = more_words(LIST);
        for line in [
            "opens ˈ O p ᵊ n z",
            "opened ˈ O p ᵊ n d",
            "renamed ɹ i n ˈ A m d",
            "renaming ɹ i n ˈ A m ɪ ŋ",
            "that's ð ˈ æ t s",
            "noted n ˈ O t ᵻ d",
        ] {
            assert!(more.lines().any(|l| l == line), "{line}");
        }
        assert!(known.contains("mikuda") && known.contains("open"));
    }

    #[test]
    fn endings_that_change_the_spelling_are_known_too() {
        let list = "copy k ˈ ɑ p i\nplay p l ˈ A\nunpin ʌ n p ˈ ɪ n\n\
            pin p ˈ ɪ n\npine p ˈ I n\nimage ˈ ɪ m ɪ ʤ";
        let (more, known) = more_words(list);
        for line in [
            "copied k ˈ ɑ p i d",
            "copies k ˈ ɑ p i z",
            "copying k ˈ ɑ p i ɪ ŋ",
            "played p l ˈ A d",
            "unpinned ʌ n p ˈ ɪ n d",
            "pined p ˈ I n d",
            "images ˈ ɪ m ɪ ʤ ᵻ z",
            "plugins p l ˈ ʌ ɡ ˌ ɪ n z",
            "github's ɡ ˈ ɪ t h ˌ ʌ b z",
        ] {
            assert!(more.lines().any(|l| l == line), "{line}");
        }
        assert!(!known.contains("copyed") && !known.contains("plaied"));
        assert_eq!(speakable("Copied!", &known), "copied!");
    }

    #[test]
    fn short_joined_words_are_cut_in_two() {
        let known = ["sign", "in", "screen", "on", "xq", "zap"]
            .map(str::to_owned)
            .into();
        assert_eq!(speakable("signin onscreen", &known), "sign in on screen");
        assert_eq!(speakable("zpxq", &known), "z p x q");
        // A name is sounded out in one piece.
        assert_eq!(speakable("screenzap", &known), "screen zap");
        assert!(speakable("Screenzap", &known).starts_with("zq"));
    }

    #[test]
    fn everything_becomes_words_the_voice_knows() {
        let (_, known) = more_words(LIST);
        for (text, said) in [
            ("**Opened** `notepad`.", "opened note pad."),
            ("That’s 42%!", "that's forty two percent!"),
            ("Open 3.5", "open three point five"),
            ("open zq", "open z q"),
            ("see https://a.b/c", "s e e a link"),
        ] {
            assert_eq!(speakable(text, &known), said, "{text}");
        }
        let mut year = Vec::new();
        digits("2026", &mut year);
        assert_eq!(year.join(" "), "two thousand twenty six");
        let mut code = Vec::new();
        digits("007", &mut code);
        assert_eq!(code.join(" "), "zero zero seven");
    }
}
