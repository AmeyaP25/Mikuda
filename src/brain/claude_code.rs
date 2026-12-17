//! Claude Code: the installed program, on the user's own plan, with only
//! Mikuda's tools.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{Ending, on_path, program, work::TURN};
use crate::{
    door::{self, Service},
    guard::{Guard, Ticket},
    hands::{self, Hands},
    system::System,
};

/// Silence longer than this, while no action runs, is an error.
const SILENCE: Duration = Duration::from_secs(60);
/// What it may use. Not `stop`, and nothing can resume.
pub const TOOLS: [&str; 4] = ["look", "act", "draw", "status"];

pub fn find() -> Option<PathBuf> {
    on_path("claude").or_else(|| {
        let home = std::env::home_dir()?;
        let file = home.join(".local").join("bin").join(program("claude"));
        file.is_file().then_some(file)
    })
}

/// What a line from the program means.
#[derive(Debug, PartialEq)]
enum Line {
    /// Every conversation has an id, so the next message can go on with it.
    Session(String),
    /// A new message starts: the words before were said between actions.
    NewMessage,
    Words(String),
    End(Result<String, String>),
    Other,
}

fn read(line: &str) -> Line {
    let Ok(line) = serde_json::from_str::<Value>(line) else {
        return Line::Other;
    };
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    match line["type"].as_str().unwrap_or_default() {
        "system" if line["subtype"] == "init" => Line::Session(text(&line["session_id"])),
        "stream_event" => match line["event"]["type"].as_str().unwrap_or_default() {
            "message_start" => Line::NewMessage,
            "content_block_delta" if line["event"]["delta"]["type"] == "text_delta" => {
                Line::Words(text(&line["event"]["delta"]["text"]))
            }
            _ => Line::Other,
        },
        "result" => {
            let said = text(&line["result"]);
            Line::End(
                if line["is_error"] == true || line["subtype"] != "success" {
                    Err(in_words(&said))
                } else {
                    Ok(said)
                },
            )
        }
        _ => Line::Other,
    }
}

/// Its error in our own plain words.
fn in_words(error: &str) -> String {
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&[
        "/login",
        "not logged in",
        "authentication",
        "oauth",
        "api key",
    ]) {
        "Claude Code is not signed in. Open a terminal, run \"claude\" and type /login."
    } else if has(&["limit", "quota"]) {
        "The limit of your Claude plan is reached. Try again later."
    } else if has(&["connection", "network", "internet", "enotfound"]) {
        "Claude Code cannot reach the internet."
    } else {
        "Claude Code had an error."
    }
    .into()
}

/// The running program. Dropping it ends it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A file that says how to reach Mikuda. It is gone when the work is over.
struct Note(PathBuf);

impl Drop for Note {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn command(file: &Path, about: &str, session: Option<&str>, tools: Option<&Path>) -> Command {
    let mut command = Command::new(file);
    command
        .args(["--print", "--output-format", "stream-json", "--verbose"])
        .arg("--include-partial-messages")
        .args(["--model", "sonnet", "--effort", "low"])
        // None of its own tools, no plugins, no personal or project settings.
        .args(["--tools", "", "--setting-sources", ""])
        .args(["--strict-mcp-config", "--disable-slash-commands"])
        .args(["--no-chrome", "--permission-mode", "dontAsk"])
        .args(["--system-prompt", about])
        // It must use the user's plan, not bill a key.
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env("ENABLE_TOOL_SEARCH", "false");
    if let Some(tools) = tools {
        let names = TOOLS.map(|tool| format!("mcp__mikuda__{tool}")).join(",");
        command.arg("--mcp-config").arg(tools);
        command.args(["--allowedTools", &names]);
    }
    if let Some(session) = session {
        command.args(["--resume", session]);
    }
    command
}

pub struct ClaudeCode {
    system: Arc<dyn System>,
    service: Arc<Service>,
    session: Option<String>,
}

impl ClaudeCode {
    pub fn new(system: Arc<dyn System>, service: Arc<Service>) -> Self {
        Self {
            system,
            service,
            session: None,
        }
    }

    pub fn run(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        hands: Option<Arc<Hands>>,
        about: &str,
        request: &str,
    ) -> Ending {
        let mut ending = Ending::default();
        if let Err(why) = self.talk(guard, ticket, hands, about, request, &mut ending) {
            guard.give_up(ticket, &why);
        }
        ending
    }

    fn talk(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        hands: Option<Arc<Hands>>,
        about: &str,
        request: &str,
        ending: &mut Ending,
    ) -> Result<(), String> {
        const NO_FOLDER: &str = "I could not write in my own folder.";
        let folder = self
            .system
            .data_folder()
            .ok_or(NO_FOLDER)?
            .join("claude-code");
        fs::create_dir_all(&folder).map_err(|_| NO_FOLDER)?;
        let mut request = request.to_string();
        // Both must live until the program has ended.
        let mut inside = None;
        if let Some(hands) = hands {
            let visit = self.service.let_in(ticket, hands)?;
            let note = Note(folder.join("mikuda-tools.json"));
            let us = std::env::current_exe().map_err(|_| NO_FOLDER)?;
            let tools = json!({"mcpServers": {"mikuda": {
                "type": "stdio",
                "command": us,
                "args": ["mcp"],
                "env": {door::ADDRESS: visit.address.clone()},
            }}});
            fs::write(&note.0, tools.to_string()).map_err(|_| NO_FOLDER)?;
            request += "\n\n";
            request += &hands::open_windows(guard);
            inside = Some((visit, note));
        }
        let tools = inside.as_ref().map(|(_, note)| note.0.as_path());
        let file = find().ok_or("Claude Code is not installed.")?;
        let mut running = command(&file, about, self.session.as_deref(), tools)
            // Away from any project.
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map(Running)
            .map_err(|_| "Claude Code could not be started.")?;
        self.system.keep_with_us(&running.0);
        // The request goes in here, so it is in no list of running programs.
        if let Some(mut input) = running.0.stdin.take() {
            let _ = input.write_all(request.as_bytes());
        }
        let output = running.0.stdout.take().ok_or("Claude Code said nothing.")?;
        let (give, lines) = channel();
        thread::spawn(move || pass_on(output, &give));
        self.listen(guard, ticket, &lines, ending)
    }

    fn listen(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        lines: &Receiver<Line>,
        ending: &mut Ending,
    ) -> Result<(), String> {
        let mut said = String::new();
        let mut silent = Duration::ZERO;
        loop {
            // Stopped or taken over: leaving here ends the program.
            if guard.is_over(ticket) {
                return Ok(());
            }
            let start = Instant::now();
            let line = lines.recv_timeout(TURN);
            silent = if line.is_ok() || self.service.busy() {
                Duration::ZERO
            } else {
                silent + start.elapsed()
            };
            match line {
                Ok(Line::Session(id)) if !id.is_empty() => self.session = Some(id),
                Ok(Line::NewMessage) => {
                    ending.replies += 1;
                    said.clear();
                }
                Ok(Line::Words(words)) => {
                    said += &words;
                    self.service.display().say(said.trim());
                }
                Ok(Line::End(Ok(answer))) => {
                    ending.answer = answer.trim().into();
                    ending.finished = true;
                    return Ok(());
                }
                Ok(Line::End(Err(why))) => {
                    // A conversation that failed may fail again.
                    self.session = None;
                    return Err(why);
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.session = None;
                    return Err("Claude Code ended before it had answered.".into());
                }
                Err(RecvTimeoutError::Timeout) if silent < SILENCE => {}
                Err(RecvTimeoutError::Timeout) => {
                    return Err("Claude Code took too long to answer.".into());
                }
            }
        }
    }
}

fn pass_on(output: impl Read, give: &Sender<Line>) {
    for line in BufReader::new(output).lines() {
        let Ok(line) = line else { return };
        if give.send(read(&line)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_only_our_tools_and_no_key() {
        let command = command(
            Path::new("claude"),
            "You are Mikuda.",
            Some("12"),
            Some(Path::new("tools.json")),
        );
        let words: Vec<String> = command
            .get_args()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        let after = |name: &str| {
            let at = words.iter().position(|w| w == name).expect(name);
            words[at + 1].clone()
        };
        assert_eq!(after("--tools"), "");
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--resume"), "12");
        assert!(words.contains(&"--strict-mcp-config".into()));
        let allowed = after("--allowedTools");
        assert!(!allowed.contains("stop") && !allowed.contains("resume"));
        for key in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] {
            assert!(
                command.get_envs().any(|(k, v)| k == key && v.is_none()),
                "{key}"
            );
        }
    }

    #[test]
    fn its_lines_are_understood() {
        let words = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#;
        assert_eq!(read(words), Line::Words("Hi".into()));
        let init = r#"{"type":"system","subtype":"init","session_id":"a-1"}"#;
        assert_eq!(read(init), Line::Session("a-1".into()));
        let good = r#"{"type":"result","subtype":"success","is_error":false,"result":"Done."}"#;
        assert_eq!(read(good), Line::End(Ok("Done.".into())));
        let out = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
        match read(out) {
            Line::End(Err(why)) => assert!(why.contains("not signed in"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(read("not json"), Line::Other);
    }
}
