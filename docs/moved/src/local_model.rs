//! Run a local GGUF model through a private llama.cpp `llama-server`.
use std::{
    env, fs, io,
    net::TcpListener,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use tokio::process::{Child, Command};

/// Large models read many gigabytes from disk on first load.
const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const EXE: &str = if cfg!(windows) {
    "llama-server.exe"
} else {
    "llama-server"
};

#[derive(Debug, PartialEq, Eq)]
pub struct Files {
    pub model: PathBuf,
    /// Vision projector. Without it the model cannot see screen captures.
    pub mmproj: Option<PathBuf>,
}

/// Accept a `.gguf` file or a folder holding exactly one model.
pub fn resolve(path: &Path) -> Result<Files, String> {
    let folder = if path.is_dir() {
        path
    } else if path.is_file() {
        path.parent().unwrap_or(Path::new("."))
    } else {
        return Err(format!("No model at {}", path.display()));
    };
    let mut models = Vec::new();
    let mut projectors = Vec::new();
    let entries = fs::read_dir(if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    })
    .map_err(|e| format!("Cannot read {} ({})", folder.display(), e.kind()))?;
    for file in entries.flatten().map(|entry| entry.path()) {
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let name = name.to_ascii_lowercase();
        if !name.ends_with(".gguf") {
            continue;
        }
        if name.starts_with("mmproj") {
            projectors.push(file);
        } else if !name.contains("-of-") || name.contains("-00001-of-") {
            // llama.cpp finds the remaining shards from the first one.
            models.push(file);
        }
    }
    models.sort();
    projectors.sort();
    let model = if path.is_file() {
        path.to_owned()
    } else if models.len() == 1 {
        models.remove(0)
    } else {
        let found: Vec<String> = models.iter().map(|m| m.display().to_string()).collect();
        return Err(format!(
            "Expected one model in {}, found {}. Pass the .gguf file to use.\n{}",
            path.display(),
            found.len(),
            found.join("\n")
        ));
    };
    // With several projectors there is no safe guess about which one matches.
    let mmproj = (projectors.len() == 1).then(|| projectors.remove(0));
    Ok(Files { model, mmproj })
}

/// `MIKUDA_LLAMA_SERVER`, then the Mikuda folder, then `PATH`.
fn server_binary() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MIKUDA_LLAMA_SERVER") {
        return Ok(path.into());
    }
    let installed =
        env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Mikuda").join("llama.cpp"));
    installed
        .into_iter()
        .chain(env::var_os("PATH").iter().flat_map(env::split_paths))
        .map(|dir| dir.join(EXE))
        .find(|file| file.is_file())
        .ok_or_else(|| {
            "llama-server not found. Install llama.cpp, or set MIKUDA_LLAMA_SERVER.".into()
        })
}

fn free_port() -> io::Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// A running server. Dropping it stops the process.
pub struct Server {
    _child: Child,
    pub endpoint: String,
}

impl Server {
    pub async fn start(files: &Files) -> Result<Self, String> {
        let port = free_port().map_err(|e| format!("No free local port ({})", e.kind()))?;
        let log = env::temp_dir().join("mikuda-llama-server.log");
        let output = fs::File::create(&log)
            .map_err(|e| format!("Cannot create {} ({})", log.display(), e.kind()))?;
        let errors = output
            .try_clone()
            .map_err(|e| format!("Cannot open {} ({})", log.display(), e.kind()))?;
        let mut command = Command::new(server_binary()?);
        command.arg("--model").arg(&files.model);
        if let Some(mmproj) = &files.mmproj {
            command.arg("--mmproj").arg(mmproj);
        }
        command
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            // One user, so one slot. Long reasoning makes desktop steps very slow.
            .args(["--parallel", "1", "--ctx-size", "16384"])
            .args(["--jinja", "--reasoning", "off"])
            // Qwen-VL needs this many to place clicks accurately.
            .args(["--image-min-tokens", "1024"])
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            .kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|e| format!("Cannot start llama-server ({})", e.kind()))?;
        let health = format!("http://127.0.0.1:{port}/health");
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|_| "Cannot create a local HTTP client".to_owned())?;
        let started = Instant::now();
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!(
                    "llama-server exited ({status}). See {}",
                    log.display()
                ));
            }
            if client
                .get(&health)
                .send()
                .await
                .is_ok_and(|reply| reply.status().is_success())
            {
                break;
            }
            if started.elapsed() > LOAD_TIMEOUT {
                return Err(format!("Model did not load in time. See {}", log.display()));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(Self {
            _child: child,
            endpoint: format!("http://127.0.0.1:{port}/v1"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_resolves_first_shard_and_projector() {
        let dir = env::temp_dir().join(format!("mikuda-local-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for name in [
            "m-00001-of-00002.gguf",
            "m-00002-of-00002.gguf",
            "mmproj-F16.gguf",
        ] {
            fs::write(dir.join(name), []).unwrap();
        }
        let files = resolve(&dir).unwrap();
        assert_eq!(files.model, dir.join("m-00001-of-00002.gguf"));
        assert_eq!(files.mmproj, Some(dir.join("mmproj-F16.gguf")));

        fs::write(dir.join("other.gguf"), []).unwrap();
        assert!(resolve(&dir).unwrap_err().contains("found 2"));
        assert_eq!(
            resolve(&dir.join("other.gguf")).unwrap().model,
            dir.join("other.gguf")
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
