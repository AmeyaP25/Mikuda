//! Putting the add-on's files where the user can pick them, and telling
//! Chrome which program helps it. The user adds it to Chrome by hand.

use std::{fs, path::PathBuf};

use serde_json::{Value, json};

use crate::{settings, system::System};

/// The add-on's own address. It comes from the key in its manifest, so it is
/// the same on every computer.
pub const ORIGIN: &str = "chrome-extension://ihnoakpgdhnaefijccgoopljofcicehe/";
/// What the add-on calls this program.
const HELPER: &str = "com.mikuda.background";
const MANIFEST: &str = include_str!("../../addon/manifest.json");
const WORKER: &str = include_str!("../../addon/worker.js");
/// Set once the user asked for the add-on.
const ASKED: &str = "add_on";

pub const NOT_HERE: &str = "Background is not built on this system yet.";

/// The version of the add-on's files in this program.
pub fn version() -> String {
    serde_json::from_str::<Value>(MANIFEST)
        .ok()
        .and_then(|manifest| manifest["version"].as_str().map(String::from))
        .unwrap_or_default()
}

/// Where the add-on's files are, for "Load unpacked".
pub fn folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join("Mikuda for Chrome"))
}

/// Whether the user asked for the add-on before.
pub fn asked(system: &dyn System) -> bool {
    settings::on(system, ASKED) == Some(true)
}

/// Write the files and tell Chrome who helps the add-on. Nothing is added to
/// Chrome by this: only the user can do that.
pub fn put(system: &dyn System) -> Result<PathBuf, String> {
    const WHY: &str = "I could not write the add-on's files.";
    if !system.abilities().browse {
        return Err(NOT_HERE.into());
    }
    let folder = folder(system).ok_or(WHY)?;
    fs::create_dir_all(&folder).map_err(|_| WHY)?;
    fs::write(folder.join("manifest.json"), MANIFEST).map_err(|_| WHY)?;
    fs::write(folder.join("worker.js"), WORKER).map_err(|_| WHY)?;
    let us = std::env::current_exe().map_err(|_| "I cannot find my own program file.")?;
    let helper = json!({
        "name": HELPER,
        "description": "Mikuda, for its own Chrome add-on",
        "path": us.display().to_string(),
        "type": "stdio",
        "allowed_origins": [ORIGIN],
    });
    let file = folder.with_file_name("chrome-helper.json");
    fs::write(&file, helper.to_string()).map_err(|_| WHY)?;
    system.add_browser_helper(HELPER, &file)?;
    if !asked(system) {
        settings::set(system, &[(ASKED, Some("on".into()))])?;
    }
    Ok(folder)
}

/// At the start: this program may have moved, or be newer than the files.
pub fn refresh(system: &dyn System) {
    if system.abilities().browse
        && asked(system)
        && let Err(why) = put(system)
    {
        eprintln!("{why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn the_files_are_written_and_chrome_is_told_only_about_ours() {
        let home = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(home.path().into());
        assert!(!asked(&desk));
        refresh(&desk);
        assert!(desk.world().helpers.is_empty(), "never unasked");

        let folder = put(&desk).unwrap();
        assert!(asked(&desk));
        let worker = fs::read_to_string(folder.join("worker.js")).unwrap();
        assert_eq!(worker, WORKER);
        let (name, file) = desk.world().helpers[0].clone();
        assert_eq!(name, HELPER);
        let helper: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(helper["allowed_origins"], json!([ORIGIN]));
        assert!(WORKER.contains(&format!("const HOST = \"{HELPER}\"")));
    }

    #[test]
    fn the_add_on_asks_for_no_more_than_it_needs() {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(
            manifest["permissions"],
            json!(["alarms", "debugger", "nativeMessaging", "storage", "tabs"])
        );
        for never in [
            "host_permissions",
            "externally_connectable",
            "content_scripts",
        ] {
            assert!(manifest.get(never).is_none(), "{never}");
        }
        assert!(!version().is_empty());
    }

    #[test]
    fn where_it_is_not_built_nothing_is_written() {
        let home = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(home.path().into());
        desk.world().abilities.browse = false;
        assert_eq!(put(&desk), Err(NOT_HERE.into()));
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }
}
