mod act;
mod app;
mod brain;
mod character;
mod door;
mod guard;
mod hands;
mod input;
mod jpeg;
mod mcp;
mod risk;
mod screen;
mod system;
mod trial;
mod ui;
mod voice;

#[cfg(test)]
mod pretend;
#[cfg(test)]
mod tests;

use std::process::ExitCode;

const HELP: &str = "Use: mikuda [--help | --version | start | demo | pictures <folder> | \
                    watch | windows | brain [claude-code | claude | local <folder>] | \
                    voice [wake on|off | speak on|off | girl | boy | key <keys>] | mcp | \
                    try notepad|long|drag|ask|brain|voice]";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["watch"] => trial::watch(),
        ["windows"] => trial::windows(),
        ["start"] => app::run(app::Mode::Start),
        ["demo"] => app::run(app::Mode::Demo),
        ["pictures", folder] => ui::demo::pictures(system::current(), folder),
        ["brain", ref rest @ ..] => {
            brain::choose(system::current(), rest).map(|text| println!("{text}"))
        }
        ["voice", ref rest @ ..] => {
            voice::settings::choose(system::current(), rest).map(|text| println!("{text}"))
        }
        // Started by Mikuda itself.
        ["voice-process", folder] => system::current().voice_process(folder.as_ref()),
        // Nothing but messages may be written to the output from here on.
        ["mcp"] => door::pass_through(system::current()).and_then(|found| {
            if found {
                Ok(())
            } else {
                app::run(app::Mode::Tools)
            }
        }),
        ["try", "voice"] => app::run(app::Mode::TryVoice),
        ["try", "brain"] => app::run(app::Mode::TryBrain),
        ["try", what] if trial::TASKS.contains(&what) => app::run(app::Mode::Try(what.into())),
        _ => answer(&words, system::current()).map(|text| println!("{text}")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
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
mod main_tests {
    use super::*;
    use pretend::Pretend;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn says_what_it_can_do_here() {
        let text = answer(&[], &Pretend::new()).unwrap();
        assert!(text.contains("a pretend desktop"), "{text}");
        assert!(text.contains("can see and control"), "{text}");
    }

    #[test]
    fn a_wrong_word_is_refused() {
        for line in ["dance", "--version now"] {
            assert!(answer(&words(line), &Pretend::new()).is_err(), "{line}");
        }
    }
}
