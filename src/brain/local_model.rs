//! Runs a local model through our own llama.cpp server, which only this PC can
//! reach.

use std::{
    fs::{self, File},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{
    messages::{Server, Talks},
    on_path, program,
};
use crate::system::System;

/// Large models read many gigabytes from disk on first load.
const LOAD_TIME: Duration = Duration::from_secs(600);
const REPLY_TIME: Duration = Duration::from_secs(600);

#[derive(Debug, PartialEq, Eq)]
pub struct Files {
    pub model: PathBuf,
    /// What lets the model see. Without it there are no pictures.
    pub sight: Option<PathBuf>,
}

/// Accept a `.gguf` file or a folder holding exactly one model.
pub fn find(path: &Path) -> Result<Files, String> {
    let folder = if path.is_dir() {
        path
    } else if path.is_file() {
        path.parent().unwrap_or(Path::new("."))
    } else {
        return Err(format!("There is no model at {}.", path.display()));
    };
    let entries =
        fs::read_dir(folder).map_err(|_| format!("I cannot read {}.", folder.display()))?;
    let (mut models, mut sights) = (Vec::new(), Vec::new());
    for file in entries.flatten().map(|entry| entry.path()) {
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let name = name.to_ascii_lowercase();
        if !name.ends_with(".gguf") {
            continue;
        }
        if name.starts_with("mmproj") {
            sights.push(file);
        } else if !name.contains("-of-") || name.contains("-00001-of-") {
            // llama.cpp finds the other parts from the first one.
            models.push(file);
        }
    }
    let model = if path.is_file() {
        path.to_owned()
    } else if models.len() == 1 {
        models.remove(0)
    } else {
        return Err(format!(
            "{} has {} models. Name one .gguf file.",
            path.display(),
            models.len()
        ));
    };
    // With several there is no safe guess about which one fits.
    let sight = (sights.len() == 1).then(|| sights.remove(0));
    Ok(Files { model, sight })
}

/// The one the user named, then Mikuda's folder, then the usual places.
pub fn llama(system: &dyn System) -> Result<PathBuf, String> {
    const NAME: &str = "llama-server";
    std::env::var_os("MIKUDA_LLAMA_SERVER")
        .map(PathBuf::from)
        .or_else(|| {
            let file = system.big_folder()?.join("llama.cpp").join(program(NAME));
            file.is_file().then_some(file)
        })
        .or_else(|| on_path(NAME))
        .ok_or_else(|| "The local AI engine is missing. Get it in Settings, Dependencies.".into())
}

/// The running server. Dropping it ends the program.
pub struct Llama {
    child: Child,
    started: Instant,
    log: PathBuf,
    ready: bool,
    /// Whether the model can see pictures.
    pub sees: bool,
    pub server: Arc<Server>,
    health: String,
}

impl Llama {
    /// Starts loading, and returns at once.
    pub fn start(system: &dyn System, path: &Path) -> Result<Self, String> {
        let files = find(path)?;
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|door| door.local_addr())
            .map_err(|_| "There is no free port for the local model.")?
            .port();
        let log = std::env::temp_dir().join("mikuda-llama-server.log");
        let no_log = |_| "I could not write the local model's log.".to_string();
        let output = File::create(&log).map_err(no_log)?;
        let errors = output.try_clone().map_err(no_log)?;
        let mut command = Command::new(llama(system)?);
        command.arg("--model").arg(&files.model);
        if let Some(sight) = &files.sight {
            command.arg("--mmproj").arg(sight);
            // Fewer, and clicks land beside the button.
            command.args(["--image-min-tokens", "1024"]);
        }
        let child = command
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            // One user, so one at a time. Long reasoning makes each step slow.
            .args(["--parallel", "1", "--ctx-size", "16384"])
            .args(["--jinja", "--reasoning", "off", "--no-ui"])
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            .spawn()
            .map_err(|_| "llama.cpp could not be started.")?;
        system.keep_with_us(&child);
        Ok(Self {
            child,
            started: Instant::now(),
            log,
            ready: false,
            sees: files.sight.is_some(),
            server: Arc::new(Server {
                name: "The local model",
                talks: Talks::Messages,
                extra: Value::Null,
                session: None,
                url: format!("http://127.0.0.1:{port}/v1/messages"),
                key: None,
                cloud: false,
                limit: REPLY_TIME,
            }),
            health: format!("http://127.0.0.1:{port}/health"),
        })
    }

    /// Whether it has finished loading. Ask again in a moment if not.
    pub fn ready(&mut self) -> Result<bool, String> {
        if let Ok(Some(_)) = self.child.try_wait() {
            return Err(format!(
                "The local model ended by itself. Its log is {}.",
                self.log.display()
            ));
        }
        if !self.ready {
            let agent = ureq::Agent::config_builder()
                .proxy(None)
                .timeout_global(Some(Duration::from_millis(500)))
                .build()
                .new_agent();
            self.ready = agent.get(&self.health).call().is_ok();
            if !self.ready && self.started.elapsed() > LOAD_TIME {
                return Err("The local model did not load in 10 minutes.".into());
            }
        }
        Ok(self.ready)
    }
}

impl Drop for Llama {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_gives_its_first_part_and_what_lets_it_see() {
        let folder = std::env::temp_dir().join(format!("mikuda-model-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in [
            "m-00001-of-00002.gguf",
            "m-00002-of-00002.gguf",
            "mmproj-F16.gguf",
        ] {
            fs::write(folder.join(name), []).unwrap();
        }
        let files = find(&folder).unwrap();
        assert_eq!(files.model, folder.join("m-00001-of-00002.gguf"));
        assert_eq!(files.sight, Some(folder.join("mmproj-F16.gguf")));

        fs::write(folder.join("other.gguf"), []).unwrap();
        fs::write(folder.join("mmproj-F32.gguf"), []).unwrap();
        assert!(find(&folder).unwrap_err().contains("2 models"));
        let named = find(&folder.join("other.gguf")).unwrap();
        assert_eq!(named.model, folder.join("other.gguf"));
        assert_eq!(named.sight, None, "two of them: no safe guess");
        fs::remove_dir_all(&folder).unwrap();
    }
}
