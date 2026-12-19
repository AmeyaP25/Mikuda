//! Starting Mikuda when the user signs in: a launch agent of this user only,
//! so no password is needed. macOS reads it at the next sign-in.

use std::{
    fs,
    path::{Path, PathBuf},
};

const NAME: &str = "com.ferdousmikdad.mikuda";

fn file() -> Option<PathBuf> {
    Some(
        std::env::home_dir()?
            .join("Library/LaunchAgents")
            .join(format!("{NAME}.plist")),
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The agent for this program, started as the app.
fn agent(program: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{NAME}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>app</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#,
        escaped(&program.to_string_lossy())
    )
}

/// Whether macOS starts this very program at sign-in.
pub fn starts() -> bool {
    let (Some(file), Ok(program)) = (file(), std::env::current_exe()) else {
        return false;
    };
    fs::read_to_string(file).is_ok_and(|kept| kept == agent(&program))
}

pub fn start(on: bool) -> Result<(), String> {
    let file = file().ok_or("I cannot find your home folder.")?;
    if !on {
        return match fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err("macOS did not let me turn that off.".into())
            }
            _ => Ok(()),
        };
    }
    let program = std::env::current_exe().map_err(|_| "I cannot tell where I am installed.")?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|_| "macOS did not let me turn that on.")?;
    }
    crate::settings::write_safely(&file, &agent(&program))
        .map_err(|_| "macOS did not let me turn that on.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_starts_this_program_as_the_app() {
        let text = agent(Path::new("/Applications/A & B.app/Contents/MacOS/mikuda"));
        assert!(text.contains(
            "<string>/Applications/A &amp; B.app/Contents/MacOS/mikuda</string>\n    <string>app</string>"
        ));
        assert!(text.contains("<key>RunAtLoad</key><true/>"));
    }
}
