//! Files, for the direct actions. Names are never put into a command or a
//! script: they are passed beside it, and every path is whole, so none can be
//! read as an option.

use std::{
    ffi::{CString, c_char, c_int},
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
    time::Duration,
};

use objc2_foundation::{NSFileManager, NSString, NSURL};

use crate::system::{Files, Place};

pub struct Finder;

unsafe extern "C" {
    fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> c_int;
}

/// `renamex_np` fails instead of replacing what is there.
const RENAME_EXCL: u32 = 4;
const EXDEV: i32 = 18;

/// Where each file went in the Trash this time Mikuda runs, to put it back.
static TRASHED: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

/// The paths of what is selected in Finder's front window, or on the Desktop
/// when no Finder window is open. One a line.
const SELECTION: &str = r#"
tell application "Finder" to set picked to selection as alias list
set out to ""
repeat with one in picked
    set out to out & POSIX path of one & linefeed
end repeat
return out
"#;

fn selection(output: &str) -> Result<Vec<PathBuf>, String> {
    let files: Vec<PathBuf> = output
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.exists())
        .collect();
    if files.is_empty() {
        return Err("Select the files first.".into());
    }
    Ok(files)
}

fn whole(path: &Path) -> Result<CString, io::Error> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a name with a zero in it"))
}

/// Copy a file to a new name that must not be there yet.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let copied = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    if copied.is_err() {
        // Our own half copy.
        let _ = fs::remove_file(to);
    }
    copied?;
    if let Ok(facts) = source.metadata() {
        let _ = fs::set_permissions(to, facts.permissions());
    }
    Ok(())
}

/// Wait for a program until it ends or somebody stops it.
fn wait(mut child: Child, stop: &dyn Fn() -> bool, why: &str) -> Result<(), String> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(None) if !stop() => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Stopped.".into());
            }
            _ => return Err(why.into()),
        }
    }
}

/// macOS's own zip programs, with nothing from the user's settings.
fn tool(name: &str) -> Command {
    let mut command = Command::new(Path::new("/usr/bin").join(name));
    command
        .env_remove("ZIPOPT")
        .env_remove("UNZIP")
        .env_remove("UNZIPOPT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Files that share a folder, in the order given, so each zip call can run in
/// that folder and keep the names short.
fn by_folder(files: &[PathBuf]) -> Result<Vec<(PathBuf, Vec<PathBuf>)>, String> {
    let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for file in files {
        let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
            return Err("Only files in a folder can be zipped.".into());
        };
        if !file.is_absolute() {
            return Err("Only full paths can be zipped.".into());
        }
        // "./" first, so a name that starts with "-" is never an option.
        let name = Path::new(".").join(name);
        match groups.iter_mut().find(|(one, _)| one == folder) {
            Some((_, names)) => names.push(name),
            None => groups.push((folder.to_path_buf(), vec![name])),
        }
    }
    if groups.is_empty() {
        return Err("There is nothing to zip.".into());
    }
    Ok(groups)
}

/// A name in a zip that would land outside the folder.
fn climbs_out(name: &str) -> bool {
    let path = Path::new(name);
    path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
}

impl Files for Finder {
    fn selected(&self, _window: Option<&str>) -> Result<Vec<PathBuf>, String> {
        // macOS asks the user once whether Mikuda may ask Finder.
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", SELECTION])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|_| "I could not ask Finder about that.")?;
        if !output.status.success() {
            return Err(
                "Finder did not answer. Allow Mikuda to control Finder in System \
                        Settings > Privacy & Security > Automation."
                    .into(),
            );
        }
        selection(&String::from_utf8_lossy(&output.stdout))
    }

    fn place(&self, place: Place) -> Result<PathBuf, String> {
        let name = match place {
            Place::Desktop => "Desktop",
            Place::Documents => "Documents",
            Place::Downloads => "Downloads",
            Place::Pictures => "Pictures",
            Place::Music => "Music",
            Place::Videos => "Movies",
        };
        let path = std::env::home_dir()
            .ok_or("I cannot find your home folder.")?
            .join(name);
        if path.is_dir() {
            Ok(path)
        } else {
            Err("I cannot find that folder.".into())
        }
    }

    fn move_one(&self, from: &Path, to: &Path) -> io::Result<()> {
        let (source, target) = (whole(from)?, whole(to)?);
        // SAFETY: both strings end in zero.
        if unsafe { renamex_np(source.as_ptr(), target.as_ptr(), RENAME_EXCL) } == 0 {
            return Ok(());
        }
        let failed = io::Error::last_os_error();
        // To another disk: a file is copied and then removed. A folder is not
        // done, so nothing can be left half way.
        if failed.raw_os_error() != Some(EXDEV) || !from.is_file() {
            return Err(failed);
        }
        copy_new(from, to)?;
        fs::remove_file(from)
    }

    fn recycle(&self, files: &[PathBuf]) -> Result<(), String> {
        if files.is_empty() {
            return Err("There is nothing to move to the Trash.".into());
        }
        if files.iter().any(|file| !file.is_absolute()) {
            return Err("Only full paths can go to the Trash.".into());
        }
        let manager = NSFileManager::defaultManager();
        for file in files {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
            let mut went = None;
            manager
                .trashItemAtURL_resultingItemURL_error(&url, Some(&mut went))
                .map_err(|_| "macOS did not move everything to the Trash.")?;
            if let Some(path) = went.and_then(|went| went.path()) {
                TRASHED
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((file.clone(), PathBuf::from(path.to_string())));
            }
        }
        Ok(())
    }

    fn restore(&self, file: &Path) -> Result<(), String> {
        let name = file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let mut trashed = TRASHED.lock().unwrap_or_else(|e| e.into_inner());
        let at = trashed
            .iter()
            .rposition(|(from, went)| from == file && went.exists())
            .ok_or_else(|| format!("{name} is not in the Trash, or Mikuda was restarted."))?;
        let failed = |e: io::Error| format!("Could not put back {name} ({e}).");
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        self.move_one(&trashed[at].1, file).map_err(failed)?;
        trashed.remove(at);
        Ok(())
    }

    fn open(&self, file: &Path) -> Result<(), String> {
        if !file.is_absolute() {
            return Err("Only full paths can be opened.".into());
        }
        match Command::new("/usr/bin/open").arg(file).status() {
            Ok(status) if status.success() => Ok(()),
            _ => Err("macOS could not open that.".into()),
        }
    }

    fn show(&self, file: &Path) -> Result<(), String> {
        if !file.is_absolute() {
            return Err("Only full paths can be shown.".into());
        }
        match Command::new("/usr/bin/open").arg("-R").arg(file).status() {
            Ok(status) if status.success() => Ok(()),
            _ => Err("macOS could not show that.".into()),
        }
    }

    fn zip(&self, files: &[PathBuf], to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
        const WHY: &str = "macOS could not make the zip.";
        if !to.is_absolute() {
            return Err(WHY.into());
        }
        let mut done = Ok(());
        // One call a folder; each adds to the same zip. Links are kept as
        // links, so nothing from outside is taken in.
        for (folder, names) in by_folder(files)? {
            done = tool("zip")
                .args(["-q", "-r", "-y"])
                .arg(to)
                .args(&names)
                .current_dir(&folder)
                .spawn()
                .map_err(|_| WHY.to_string())
                .and_then(|child| wait(child, stop, WHY));
            if done.is_err() {
                break;
            }
        }
        if done.is_err() {
            // Our own unfinished file: nothing was here before.
            let _ = fs::remove_file(to);
        }
        done
    }

    fn unzip(&self, file: &Path, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
        const WHY: &str = "macOS could not open the zip.";
        if !file.is_absolute() || !to.is_absolute() {
            return Err(WHY.into());
        }
        // Look at every name first, and refuse the zip if one climbs out.
        let names = tool("unzip")
            .arg("-Z1")
            .arg(file)
            .stdout(Stdio::piped())
            .output()
            .map_err(|_| WHY)?;
        if !names.status.success() {
            return Err(WHY.into());
        }
        if String::from_utf8_lossy(&names.stdout)
            .lines()
            .any(climbs_out)
        {
            return Err("That zip has names that would land outside its folder.".into());
        }
        // Never over a file that is there.
        let child = tool("unzip")
            .args(["-q", "-n"])
            .arg(file)
            .arg("-d")
            .arg(to)
            .spawn()
            .map_err(|_| WHY)?;
        wait(child, stop, WHY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_is_only_files_that_are_there() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "x").unwrap();
        let folder = format!("{}/", dir.path().display());
        let output = format!("{}\n{folder}\n/not/there\nrelative\n", file.display());
        assert_eq!(selection(&output).unwrap(), [file, PathBuf::from(folder)]);
        assert!(selection("").is_err());
    }

    #[test]
    fn zips_run_once_a_folder_with_safe_names() {
        let groups =
            by_folder(&["/a/-x.txt".into(), "/b/two.txt".into(), "/a/three".into()]).unwrap();
        assert_eq!(
            groups,
            [
                (
                    PathBuf::from("/a"),
                    vec![PathBuf::from("./-x.txt"), PathBuf::from("./three")]
                ),
                (PathBuf::from("/b"), vec![PathBuf::from("./two.txt")]),
            ]
        );
        assert!(by_folder(&["relative.txt".into()]).is_err());
        assert!(by_folder(&[]).is_err());
    }

    #[test]
    fn names_that_climb_out_are_seen() {
        assert!(climbs_out("../x"));
        assert!(climbs_out("a/../../x"));
        assert!(climbs_out("/etc/x"));
        assert!(!climbs_out("a/b.txt"));
        assert!(!climbs_out("a..b/c"));
    }

    /// A real move in a temporary folder of its own: never over a file.
    #[test]
    fn a_move_never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("c"),
        );
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert!(Finder.move_one(&a, &b).is_err());
        assert_eq!(fs::read_to_string(&b).unwrap(), "b");
        Finder.move_one(&a, &c).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&c).unwrap(), "a");
        copy_new(&c, &b).unwrap_err();
        copy_new(&c, &a).unwrap();
        assert_eq!(fs::read_to_string(&a).unwrap(), "a");
    }

    /// macOS's own zip programs, in a temporary folder of its own.
    #[test]
    #[ignore = "starts zip and unzip"]
    fn zips_and_unzips_odd_names() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let odd = "-it's [1] বাংলা & $HOME;.txt";
        fs::write(file(odd), "hello").unwrap();
        let go = &|| false;
        Finder.zip(&[file(odd)], &file("a.zip"), go).unwrap();
        Finder.unzip(&file("a.zip"), &file("out"), go).unwrap();
        assert_eq!(fs::read_to_string(file("out").join(odd)).unwrap(), "hello");
        assert!(Finder.zip(&[file(odd)], &file("b.zip"), &|| true).is_err());
        assert!(!file("b.zip").exists());
    }
}
