mod system;

use std::process::ExitCode;

const HELP: &str = "Use: mikuda [--help | --version]";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    match answer(&words, system::current()) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

/// What to say for these words. An error is one plain sentence.
fn answer(words: &[String], system: &dyn system::System) -> Result<String, String> {
    let version = env!("CARGO_PKG_VERSION");
    match words {
        [] => Ok(format!(
            "Mikuda {version} on {}. {}",
            system.name(),
            system.abilities().in_words()
        )),
        [word] if word == "--version" => Ok(format!("mikuda {version}")),
        [word] if word == "--help" => Ok(HELP.to_string()),
        _ => Err(format!("Mikuda does not know that command. {HELP}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use system::{Abilities, System};

    struct Pretend;

    impl System for Pretend {
        fn name(&self) -> &'static str {
            "a pretend desktop"
        }

        fn abilities(&self) -> Abilities {
            Abilities::NONE
        }
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn says_what_it_can_do_here() {
        let text = answer(&[], &Pretend).unwrap();
        assert!(text.contains("a pretend desktop"), "{text}");
        assert!(text.contains("cannot see or control the screen"), "{text}");
    }

    #[test]
    fn a_wrong_word_is_refused() {
        for line in ["dance", "--version now"] {
            assert!(answer(&words(line), &Pretend).is_err(), "{line}");
        }
    }
}
