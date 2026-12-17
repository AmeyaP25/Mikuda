//! Spoken file requests, and turning them into plans for the files selected in
//! File Explorer or on the Desktop.
use std::{path::PathBuf, process::Stdio};

use crate::{
    actions::{self, Op, Plan},
    open_windows::OpenWindow,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Zip,
    Unzip,
    Rename(String),
    Move(Place),
    Copy(Place),
    Trash,
    Open,
    Reveal,
    Compress,
    Convert(&'static str),
    Pdf,
    /// These two need no selection.
    Undo,
    Folder(Place),
}

impl Ask {
    fn needs_files(&self) -> bool {
        !matches!(self, Self::Undo | Self::Folder(_))
    }
}

/// Words that mean the selection.
fn selected(words: &str) -> bool {
    let rest = words
        .strip_prefix("all ")
        .unwrap_or(words)
        .replace("selected ", "");
    let mut words = rest.split(' ');
    let first = words.next().unwrap_or("");
    let noun = words.next();
    words.next().is_none()
        && ["this", "these", "it", "them", "that", "those", "the"].contains(&first)
        && match noun {
            None => first != "the",
            Some(noun) => [
                "file", "files", "folder", "folders", "image", "images", "photo", "photos",
                "picture", "pictures", "one", "ones", "zip",
            ]
            .contains(&noun),
        }
}

fn place(words: &str) -> Option<Place> {
    let words = words.strip_prefix("my ").unwrap_or(words);
    let words = words.strip_prefix("the ").unwrap_or(words);
    let words = words.strip_suffix(" folder").unwrap_or(words);
    Some(match words {
        "desktop" => Place::Desktop,
        "documents" => Place::Documents,
        "downloads" | "download" => Place::Downloads,
        "pictures" => Place::Pictures,
        "music" => Place::Music,
        "videos" => Place::Videos,
        _ => return None,
    })
}

/// `words` are lowercase with no polite parts. `said` keeps the case, for a
/// new name. File requests count only while File Explorer or the Desktop is in
/// front. No window being in front means the Desktop is.
pub fn parse(words: &str, said: &str, windows: &[OpenWindow], can_undo: bool) -> Option<Ask> {
    let explorer = windows
        .iter()
        .any(|w| w.front && w.app.eq_ignore_ascii_case("explorer"));
    let desktop = cfg!(windows) && !windows.iter().any(|w| w.front);
    let undo = [
        "undo",
        "undo that",
        "undo it",
        "bring it back",
        "bring them back",
        "restore it",
        "restore them",
    ];
    if undo.contains(&words) {
        return (can_undo && (explorer || desktop)).then_some(Ask::Undo);
    }
    if let Some(found) = ["open ", "show ", "show me ", "go to "]
        .iter()
        .find_map(|verb| words.strip_prefix(verb))
        .and_then(place)
    {
        return Some(Ask::Folder(found));
    }
    if !explorer && !desktop {
        return None;
    }
    let (verb, rest) = words.split_once(' ')?;
    let ask = match verb {
        "zip" if selected(rest) => Ask::Zip,
        "unzip" | "extract" if selected(rest) => Ask::Unzip,
        "open" if selected(rest) => Ask::Open,
        "delete" | "remove" | "trash" | "recycle" if selected(rest) => Ask::Trash,
        "compress" if selected(rest) => Ask::Compress,
        "show" if rest.strip_suffix(" in folder").is_some_and(selected) => Ask::Reveal,
        "rename" => {
            let (what, _) = rest.split_once(" to ")?;
            if !selected(what) {
                return None;
            }
            // The new name as said, without the full stop Whisper adds.
            let at = said.to_lowercase().find(" to ")? + 4;
            let name = said.get(at..)?.trim().trim_end_matches('.').trim();
            (!name.is_empty()).then(|| Ask::Rename(name.to_owned()))?
        }
        "move" | "send" | "put" | "copy" => {
            let (what, target) = rest
                .split_once(" to ")
                .or_else(|| rest.split_once(" into "))
                .or_else(|| rest.split_once(" in "))?;
            if !selected(what) {
                return None;
            }
            let bin = ["the recycle bin", "recycle bin", "the trash", "trash"];
            match place(target) {
                None if verb != "copy" && bin.contains(&target) => Ask::Trash,
                None => return None,
                Some(place) if verb == "copy" => Ask::Copy(place),
                Some(place) => Ask::Move(place),
            }
        }
        "convert" => {
            let (what, format) = rest
                .split_once(" to ")
                .or_else(|| rest.split_once(" into "))?;
            if !selected(what) {
                return None;
            }
            match format.trim_start_matches("a ") {
                "png" => Ask::Convert("png"),
                "jpg" | "jpeg" => Ask::Convert("jpg"),
                "pdf" => Ask::Pdf,
                _ => return None,
            }
        }
        "make" | "create" => {
            let what = rest
                .strip_prefix("a pdf from ")
                .or_else(|| rest.strip_prefix("a pdf of "))
                .map(|what| (what, Ask::Pdf))
                .or_else(|| {
                    rest.strip_prefix("a zip of ")
                        .or_else(|| rest.strip_prefix("a zip from "))
                        .map(|what| (what, Ask::Zip))
                })?;
            selected(what.0).then_some(what.1)?
        }
        _ => return None,
    };
    Some(ask)
}

/// The full path of a user folder, which may have been moved to OneDrive.
async fn folder(place: Place) -> Result<PathBuf, String> {
    let name = match place {
        Place::Desktop => "Desktop",
        Place::Documents => "Personal",
        Place::Downloads => "{374DE290-123F-4565-9164-39C4925E467B}",
        Place::Pictures => "My Pictures",
        Place::Music => "My Music",
        Place::Videos => "My Video",
    };
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
        (Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders').$env:MIKUDA_NAME";
    let path = PathBuf::from(powershell(script, "MIKUDA_NAME", name).await?.trim());
    if path.is_dir() {
        Ok(path)
    } else {
        Err("I cannot find that folder.".into())
    }
}

async fn powershell(script: &str, name: &str, value: &str) -> Result<String, String> {
    let output = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env(name, value)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|_| "I could not ask File Explorer.".to_owned())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// What is selected in the Explorer window. Each tab with a selection starts
/// with an empty line.
const SELECTION: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
    (New-Object -ComObject Shell.Application).Windows() | \
    Where-Object { $_.HWND -eq [int64]$env:MIKUDA_WINDOW } | ForEach-Object { \
    $items = @($_.Document.SelectedItems() | ForEach-Object { $_.Path }); \
    if ($items.Count) { ''; $items } }";

const DESKTOP_SELECTION: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
    $window = 0; (New-Object -ComObject Shell.Application).Windows() \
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

fn is_image(file: &std::path::Path) -> bool {
    file.extension().is_some_and(|e| {
        ["png", "jpg", "jpeg", "webp", "gif", "bmp"]
            .iter()
            .any(|known| e.eq_ignore_ascii_case(known))
    })
}

fn images(files: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let found: Vec<PathBuf> = files.iter().filter(|f| is_image(f)).cloned().collect();
    if found.is_empty() {
        Err("Select pictures for that.".into())
    } else {
        Ok(found)
    }
}

fn file_name(file: &std::path::Path) -> String {
    file.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Pair each file with a new path that is free.
fn pairs(files: &[PathBuf], to: impl Fn(&PathBuf) -> PathBuf) -> Vec<(PathBuf, PathBuf)> {
    let mut taken = Vec::new();
    files
        .iter()
        .map(|file| {
            let new = actions::free(to(file), &taken);
            taken.push(new.clone());
            (file.clone(), new)
        })
        .collect()
}

fn renamed(files: &[PathBuf], name: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || name.starts_with('.') {
        return Err("A file name cannot have those characters.".into());
    }
    let asked = std::path::Path::new(name);
    let new = |file: &PathBuf| {
        // Keep the old ending unless the new name brings one.
        let ending = asked
            .extension()
            .or_else(|| (!file.is_dir()).then(|| file.extension()).flatten());
        let stem = asked.file_stem().unwrap_or_default().to_string_lossy();
        let full = ending.map_or_else(
            || stem.to_string(),
            |e| format!("{stem}.{}", e.to_string_lossy()),
        );
        file.with_file_name(full)
    };
    // Changing only capitals is not a clash.
    if let [only] = files
        && file_name(&new(only)).eq_ignore_ascii_case(&file_name(only))
    {
        return Ok(vec![(only.clone(), new(only))]);
    }
    Ok(pairs(files, new))
}

/// The plan for `ask` on `files`. `folder` is the place it names, if any.
fn plan(ask: &Ask, files: Vec<PathBuf>, folder: Option<PathBuf>) -> Result<Plan, String> {
    let summary = actions::names(files.iter());
    let many = files.len() > 1;
    let these = if many {
        format!("{} items", files.len())
    } else {
        summary.clone()
    };
    let folder = folder.unwrap_or_default();
    let first = files.first().cloned().unwrap_or_default();
    let (op, done) = match ask {
        Ask::Zip => {
            let name = if many {
                "Archive".into()
            } else {
                first.file_stem().unwrap_or_default().to_string_lossy()
            };
            let to = actions::free(first.with_file_name(format!("{name}.zip")), &[]);
            let done = format!("Zipped into {}.", file_name(&to));
            (Op::Zip { files, to }, done)
        }
        Ask::Unzip => {
            if !first
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                || many
            {
                return Err("Select one zip file to unzip.".into());
            }
            let to = actions::free(first.with_extension(""), &[]);
            let done = format!("Unzipped into {}.", file_name(&to));
            (Op::Unzip { file: first, to }, done)
        }
        Ask::Rename(name) => (
            Op::Move(renamed(&files, name)?),
            format!("Renamed {these}."),
        ),
        Ask::Move(_) | Ask::Copy(_) => {
            if files.iter().any(|f| f.parent() == Some(&folder)) {
                return Err("That is already there.".into());
            }
            let moved = pairs(&files, |f| folder.join(file_name(f)));
            let place = file_name(&folder);
            if matches!(ask, Ask::Copy(_)) {
                (Op::Copy(moved), format!("Copied {these} to {place}."))
            } else {
                (Op::Move(moved), format!("Moved {these} to {place}."))
            }
        }
        Ask::Trash => (
            Op::Trash(files),
            format!("Moved {these} to the Recycle Bin."),
        ),
        Ask::Open => {
            if files.len() > 5 {
                return Err("That is too many to open at once.".into());
            }
            (Op::Open(files), format!("Opened {these}."))
        }
        Ask::Reveal => (Op::Reveal(first), "Showing it.".into()),
        // Anything that is not a picture is zipped instead.
        Ask::Compress if !files.iter().all(|f| is_image(f)) => {
            return self::plan(&Ask::Zip, files, None);
        }
        Ask::Compress => {
            let made = pairs(&files, |f| {
                let stem = f.file_stem().unwrap_or_default().to_string_lossy();
                f.with_file_name(format!("{stem}-compressed.jpg"))
            });
            (Op::Compress(made), format!("Compressed {these}."))
        }
        Ask::Convert(format) => {
            let pictures: Vec<PathBuf> = images(&files)?
                .into_iter()
                .filter(|f| {
                    !f.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case(format)
                            || (*format == "jpg" && e.eq_ignore_ascii_case("jpeg"))
                    })
                })
                .collect();
            if pictures.is_empty() {
                return Err(format!("That is already a {format}."));
            }
            let count = pictures.len();
            let made = pairs(&pictures, |f| f.with_extension(format));
            (Op::Convert(made), format!("Converted {count} to {format}."))
        }
        Ask::Pdf => {
            let pictures = images(&files)?;
            let to = actions::free(pictures[0].with_extension("pdf"), &[]);
            let done = format!("Made {}.", file_name(&to));
            (
                Op::Pdf {
                    images: pictures,
                    to,
                },
                done,
            )
        }
        Ask::Folder(_) => {
            let done = format!("Opened {}.", file_name(&folder));
            (Op::Open(vec![folder]), done)
        }
        Ask::Undo => return Err("There is nothing to undo.".into()),
    };
    Ok(Plan { op, summary, done })
}

/// Look at the selection and the folders, and plan the work.
pub async fn prepare(ask: Ask, windows: &[OpenWindow]) -> Result<Plan, String> {
    if ask == Ask::Undo {
        return actions::undo().ok_or_else(|| "There is nothing to undo.".into());
    }
    let files = if ask.needs_files() {
        let found = match windows.iter().find(|w| w.front) {
            Some(window) => powershell(SELECTION, "MIKUDA_WINDOW", &window.id).await?,
            None => powershell(DESKTOP_SELECTION, "MIKUDA_WINDOW", "").await?,
        };
        selection(&found)?
    } else {
        Vec::new()
    };
    let to = match ask {
        Ask::Move(place) | Ask::Copy(place) | Ask::Folder(place) => Some(folder(place).await?),
        _ => None,
    };
    plan(&ask, files, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(app: &str) -> Vec<OpenWindow> {
        vec![OpenWindow {
            id: "1".into(),
            title: "Downloads".into(),
            app: app.into(),
            minimized: false,
            front: true,
        }]
    }

    #[test]
    fn file_requests_count_only_in_file_explorer() {
        let explorer = front("explorer");
        let ask = |words: &str| parse(words, words, &explorer, false);
        for (words, wanted) in [
            ("zip these files", Ask::Zip),
            ("unzip this", Ask::Unzip),
            ("delete these", Ask::Trash),
            ("move this to the recycle bin", Ask::Trash),
            ("move these to downloads", Ask::Move(Place::Downloads)),
            (
                "copy this file into my documents folder",
                Ask::Copy(Place::Documents),
            ),
            ("compress these images", Ask::Compress),
            ("convert this to png", Ask::Convert("png")),
            ("convert these to pdf", Ask::Pdf),
            ("make a pdf from these photos", Ask::Pdf),
            ("open the selected file", Ask::Open),
            ("open downloads", Ask::Folder(Place::Downloads)),
        ] {
            assert_eq!(ask(words), Some(wanted), "{words}");
        }
        assert_eq!(
            parse(
                "rename this to tax 2026",
                "Rename this to Tax 2026.",
                &explorer,
                false
            ),
            Some(Ask::Rename("Tax 2026".into()))
        );
        for words in [
            "delete the last paragraph",
            "move this to the left",
            "copy this",
        ] {
            assert_eq!(ask(words), None, "{words}");
        }
        let design = front("Figma");
        assert_eq!(parse("delete this", "delete this", &design, false), None);
        assert_eq!(parse("undo", "undo", &design, true), None);
        assert_eq!(parse("undo", "undo", &explorer, true), Some(Ask::Undo));
    }

    #[test]
    fn plans_never_aim_at_a_file_that_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        for name in ["a.png", "b.txt", "a.zip"] {
            std::fs::write(file(name), "x").unwrap();
        }
        let zip = plan(&Ask::Zip, vec![file("a.png")], None).unwrap();
        assert!(matches!(zip.op, Op::Zip { to, .. } if to == file("a 2.zip")));
        let renamed = plan(&Ask::Rename("b".into()), vec![file("a.png")], None).unwrap();
        assert_eq!(renamed.op, Op::Move(vec![(file("a.png"), file("b.png"))]));
        let both = plan(&Ask::Compress, vec![file("a.png"), file("b.txt")], None).unwrap();
        assert!(matches!(both.op, Op::Zip { .. }));
        assert!(plan(&Ask::Rename("a/b".into()), vec![file("a.png")], None).is_err());
        assert!(plan(&Ask::Unzip, vec![file("b.txt")], None).is_err());
        assert!(plan(&Ask::Convert("png"), vec![file("a.png")], None).is_err());
    }

    #[test]
    fn one_tab_with_a_selection_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let line = file.display();
        assert_eq!(
            selection(&format!("\n{line}\n")).unwrap(),
            std::slice::from_ref(&file)
        );
        assert!(selection(&format!("\n{line}\n\n{line}\n")).is_err());
        assert!(selection("").is_err());
    }
}
