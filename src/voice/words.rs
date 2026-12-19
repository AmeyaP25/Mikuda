//! Text on its way to the voice: cut into sentences, cleared of markup, and
//! made of words the voice's word list knows. Kokoro silently skips the rest.
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
};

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

/// A word the list does not have: as two it does, or letter by letter.
fn unknown(word: &str, known: &HashSet<String>, out: &mut Vec<String>) {
    let split = (3..word.len().saturating_sub(2))
        .rev()
        .filter(|&i| word.is_char_boundary(i))
        .map(|i| word.split_at(i))
        .find(|(a, b)| known.contains(*a) && known.contains(*b));
    match split {
        Some((a, b)) => out.extend([a.to_owned(), b.to_owned()]),
        None => out.extend(word.chars().map(String::from)),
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
            let word = run.trim_matches('\'').to_lowercase();
            if word.is_empty() {
            } else if word.bytes().all(|b| b.is_ascii_digit()) {
                digits(&word, out);
            } else if known.contains(&word) {
                out.push(word);
            } else {
                unknown(&word, known, out);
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
const OWN: [(&str, &str); 6] = [
    ("mikuda", "m i k ˈ u d ə"),
    ("mikuda's", "m i k ˈ u d ə z"),
    ("ctrl", "k ə n t ɹ ˈ O l"),
    ("esc", "ə s k ˈ A p"),
    ("figma", "f ˈ ɪ ɡ m ə"),
    ("figma's", "f ˈ ɪ ɡ m ə z"),
];

/// Lines to add to the word list, which has "open" but not "opens" or
/// "opened". Also returns every lowercase word the voice then knows.
pub fn more_words(list: &str) -> (String, HashSet<String>) {
    let words: HashMap<&str, &str> = list
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect();
    let mut known: HashSet<String> = words.keys().map(|w| (*w).to_owned()).collect();
    let mut more = String::new();
    let mut add = |word: String, sounds: &str, end: &str| {
        if known.insert(word.clone()) {
            let _ = writeln!(more, "{word} {sounds} {end}");
        }
    };
    for (word, sounds) in OWN {
        add(word.to_owned(), sounds, "");
    }
    for (&word, &sounds) in &words {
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
        let plural = if s == "ᵻ z" { "es" } else { "s" };
        add(format!("{word}{plural}"), sounds, s);
        if let Some(stem) = word.strip_suffix('e') {
            add(format!("{word}d"), sounds, ed);
            add(format!("{stem}ing"), sounds, "ɪ ŋ");
        } else {
            add(format!("{word}ed"), sounds, ed);
            add(format!("{word}ing"), sounds, "ɪ ŋ");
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
