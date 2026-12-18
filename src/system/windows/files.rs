//! Files, for the direct actions. Names are never put into a command: they are
//! passed beside it.

use std::{
    env, fs, io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::Mutex,
    thread,
    time::Duration,
};

use windows_sys::Win32::{
    Storage::FileSystem::{MOVEFILE_COPY_ALLOWED, MoveFileExW},
    System::Threading::CREATE_NO_WINDOW,
    UI::{
        Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_WANTNUKEWARNING,
            SHFILEOPSTRUCTW, SHFileOperationW, ShellExecuteW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

use super::bin;
use crate::system::{Files, Launch, Place};

pub struct Explorer;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// A script of ours. Values go in the environment, so none is ever read as a
/// command.
fn powershell(script: &str, values: &[(&str, &str)]) -> Command {
    let home = env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let program = Path::new(&home).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut command = Command::new(program);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
             [Console]::OutputEncoding = [Text.Encoding]::UTF8; {script}"
        ))
        .envs(values.iter().copied())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

fn ask(script: &str, values: &[(&str, &str)]) -> Result<String, String> {
    let output = powershell(script, values)
        .output()
        .map_err(|_| "I could not ask Windows about that.")?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Run a script until it ends or somebody stops it.
fn work(script: &str, from: &str, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
    const WHY: &str = "Windows could not do that zip action.";
    // Windows has room for about this much beside a program.
    if from.len() > 30_000 {
        return Err("Those are too many files for one zip.".into());
    }
    let mut child = powershell(script, &[("MIKUDA_FROM", from)])
        .env("MIKUDA_TO", to)
        .stdout(Stdio::null())
        .spawn()
        .map_err(|_| WHY)?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(None) if !stop() => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Stopped.".into());
            }
            _ => return Err(WHY.into()),
        }
    }
}

/// What is selected in the Explorer window. Each tab with a selection starts
/// with an empty line.
const SELECTION: &str = "(New-Object -ComObject Shell.Application).Windows() | \
    Where-Object { $_.HWND -eq [int64]$env:MIKUDA_WINDOW } | ForEach-Object { \
    $items = @($_.Document.SelectedItems() | ForEach-Object { $_.Path }); \
    if ($items.Count) { ''; $items } }";

const DESKTOP_SELECTION: &str = "$window = 0; (New-Object -ComObject Shell.Application).Windows() \
    .FindWindowSW(0, 0, 8, [ref]$window, 1).Document.SelectedItems() | \
    ForEach-Object { $_.Path }";

fn selection(output: &str) -> Result<Vec<PathBuf>, String> {
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    if lines.iter().filter(|line| line.is_empty()).count() > 1 {
        return Err("Several Explorer tabs have files selected. Keep one.".into());
    }
    let files: Vec<PathBuf> = lines
        .iter()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        // This PC and the like are not files.
        .filter(|path| path.is_absolute() && path.exists())
        .collect();
    if files.is_empty() {
        return Err("Select the files first.".into());
    }
    Ok(files)
}

impl Files for Explorer {
    fn selected(&self, window: Option<&str>) -> Result<Vec<PathBuf>, String> {
        selection(&match window {
            Some(id) => ask(SELECTION, &[("MIKUDA_WINDOW", id)])?,
            None => ask(DESKTOP_SELECTION, &[])?,
        })
    }

    /// It may have been moved to OneDrive, so Windows is asked.
    fn place(&self, place: Place) -> Result<PathBuf, String> {
        let name = match place {
            Place::Desktop => "Desktop",
            Place::Documents => "Personal",
            Place::Downloads => "{374DE290-123F-4565-9164-39C4925E467B}",
            Place::Pictures => "My Pictures",
            Place::Music => "My Music",
            Place::Videos => "My Video",
        };
        let script = "(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\\
            Explorer\\User Shell Folders').$env:MIKUDA_NAME";
        let path = PathBuf::from(ask(script, &[("MIKUDA_NAME", name)])?.trim());
        if path.is_absolute() && path.is_dir() {
            Ok(path)
        } else {
            Err("I cannot find that folder.".into())
        }
    }

    fn move_one(&self, from: &Path, to: &Path) -> io::Result<()> {
        // SAFETY: both strings end in zero.
        let moved = unsafe {
            MoveFileExW(
                wide(from).as_ptr(),
                wide(to).as_ptr(),
                MOVEFILE_COPY_ALLOWED,
            )
        };
        if moved == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn recycle(&self, files: &[PathBuf]) -> Result<(), String> {
        let mut list: Vec<u16> = Vec::new();
        for file in files {
            // A relative path would not go to the Recycle Bin, and Windows
            // reads these two as "many files".
            let name = file.to_string_lossy();
            if !file.is_absolute() || name.contains(['*', '?']) {
                return Err("Only full paths can be recycled.".into());
            }
            list.extend(wide(file));
        }
        if list.is_empty() {
            return Err("There is nothing to recycle.".into());
        }
        list.push(0);
        let mut job = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: list.as_ptr(),
            // The warning is for drives with no bin, where it would be for ever.
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING) as u16,
            // SAFETY: zero is valid for the fields not set.
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: the list ends in two zeroes and outlives the call.
        let code = unsafe { SHFileOperationW(&mut job) };
        if code != 0 || job.fAnyOperationsAborted != 0 {
            return Err("Windows did not move everything to the Recycle Bin.".into());
        }
        Ok(())
    }

    fn restore(&self, file: &Path) -> Result<(), String> {
        let drive: PathBuf = file.components().take(2).collect();
        bin::restore(&drive.join("$Recycle.Bin"), file, |from, to| {
            self.move_one(from, to)
        })
    }

    /// As a double click would.
    fn open(&self, file: &Path) -> Result<(), String> {
        let verb = super::wide("open");
        // SAFETY: both strings end in zero.
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                wide(file).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        // Above 32 means it started. For a folder an error means nothing.
        if result as usize > 32 || file.is_dir() {
            Ok(())
        } else {
            Err("Windows could not open that.".into())
        }
    }

    fn show(&self, file: &Path) -> Result<(), String> {
        // A name cannot contain quotes on Windows.
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", file.display()))
            .spawn()
            .map(drop)
            .map_err(|_| "Windows could not show that.".into())
    }

    fn zip(&self, files: &[PathBuf], to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
        let from: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
        let script = "Compress-Archive -LiteralPath ($env:MIKUDA_FROM -split \"`n\") \
                      -DestinationPath $env:MIKUDA_TO";
        let done = work(script, &from.join("\n"), to, stop);
        if done.is_err() {
            // Our own unfinished file: nothing was here before.
            let _ = fs::remove_file(to);
        }
        done
    }

    fn unzip(&self, file: &Path, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
        // Windows refuses names that would land outside the folder.
        let script = "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                      [IO.Compression.ZipFile]::ExtractToDirectory($env:MIKUDA_FROM, $env:MIKUDA_TO)";
        work(script, &file.display().to_string(), to, stop)
    }
}

/// The last list of apps, so one can be opened by name without asking again.
static APPS: Mutex<Vec<(String, Launch)>> = Mutex::new(Vec::new());

/// Apps in the Start menu, by their name in small letters.
pub fn apps() -> Vec<(String, Launch)> {
    let script = "Get-StartApps | ForEach-Object { $_.Name + \"`t\" + $_.AppID }";
    let apps = app_list(&ask(script, &[]).unwrap_or_default());
    if !apps.is_empty() {
        *APPS.lock().unwrap_or_else(|e| e.into_inner()) = apps.clone();
    }
    apps
}

/// The Start menu entry with exactly this name. Apps from the Store, such as
/// Calculator, have no file there, only an entry.
pub fn entry(name: &str) -> Option<Launch> {
    let known = APPS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let apps = if known.is_empty() { apps() } else { known };
    entry_in(&apps, name)
}

fn entry_in(apps: &[(String, Launch)], name: &str) -> Option<Launch> {
    let name = name.to_lowercase();
    apps.iter()
        .find(|(app, launch)| *app == name && matches!(launch, Launch::Entry(_)))
        .map(|(_, launch)| launch.clone())
}

fn app_list(lines: &str) -> Vec<(String, Launch)> {
    lines
        .lines()
        .filter_map(|line| line.trim().split_once('\t'))
        .map(|(name, id)| {
            // An id that is a path is never used: the Start menu has the name.
            let launch = if id.contains(['/', '\\']) {
                Launch::App(name.trim().into())
            } else {
                Launch::Entry(id.into())
            };
            (name.trim().to_lowercase(), launch)
        })
        .filter(|(_, launch)| launch.check().is_ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tab_with_a_selection_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "x").unwrap();
        let line = file.display();
        assert_eq!(
            selection(&format!("\n{line}\n")).unwrap(),
            std::slice::from_ref(&file)
        );
        assert!(selection(&format!("\n{line}\n\n{line}\n")).is_err());
        assert!(selection("").is_err());
    }

    #[test]
    fn apps_are_started_by_entry_or_name_and_never_by_path() {
        let apps = app_list(
            "Google Chrome\tChrome\r\nNotepad\tMicrosoft.WindowsNotepad_x!App\r\n\
             Old Tool\tC:\\tools\\old.exe\r\nBad\t-x\r\n",
        );
        assert_eq!(
            apps,
            [
                ("google chrome".into(), Launch::Entry("Chrome".into())),
                (
                    "notepad".into(),
                    Launch::Entry("Microsoft.WindowsNotepad_x!App".into())
                ),
                ("old tool".into(), Launch::App("Old Tool".into())),
            ]
        );
        assert_eq!(
            entry_in(&apps, "Notepad"),
            Some(Launch::Entry("Microsoft.WindowsNotepad_x!App".into()))
        );
        // One that Windows gives as a path, or a name that only looks alike.
        assert_eq!(entry_in(&apps, "Old Tool"), None);
        assert_eq!(entry_in(&apps, "Note"), None);
    }

    /// Real Windows zip files, but only in a temporary folder of its own.
    #[test]
    #[ignore = "starts PowerShell"]
    fn zips_and_unzips_odd_names_and_never_outside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let odd = "it's [1] বাংলা & $env;.txt";
        fs::write(file(odd), "hello").unwrap();
        let go = &|| false;
        Explorer.zip(&[file(odd)], &file("a.zip"), go).unwrap();
        Explorer.unzip(&file("a.zip"), &file("out"), go).unwrap();
        assert_eq!(fs::read_to_string(file("out").join(odd)).unwrap(), "hello");
        // A name in it that climbs out of the folder.
        let script = "Add-Type -AssemblyName System.IO.Compression, \
            System.IO.Compression.FileSystem; \
            $zip = [IO.Compression.ZipFile]::Open($env:MIKUDA_TO, 'Create'); \
            $null = $zip.CreateEntry('../outside.txt'); $zip.Dispose()";
        work(script, "", &file("bad.zip"), go).unwrap();
        assert!(Explorer.unzip(&file("bad.zip"), &file("in"), go).is_err());
        assert!(!file("outside.txt").exists());
        // Stopping ends it and leaves no half zip.
        assert!(
            Explorer
                .zip(&[file(odd)], &file("b.zip"), &|| true)
                .is_err()
        );
        assert!(!file("b.zip").exists());
    }
}
