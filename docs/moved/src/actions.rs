//! Things done to files directly, with no model and no clicking.
//!
//! The rules live here: nothing is ever overwritten, deleting only means the
//! Recycle Bin, and a risky plan says so, so that it waits for a click. A model
//! cannot invent one: only a plan [`register`]ed in this process can run.
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use image::{DynamicImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder};

mod bin;

/// Larger moves and renames ask first.
const MANY: usize = 10;
const UNDO_FOR: Duration = Duration::from_secs(600);
const MAX_SIDE: u32 = 2560;

#[derive(Debug, PartialEq)]
pub enum Op {
    Zip {
        files: Vec<PathBuf>,
        to: PathBuf,
    },
    Unzip {
        file: PathBuf,
        to: PathBuf,
    },
    /// Rename or move, as (from, to).
    Move(Vec<(PathBuf, PathBuf)>),
    Copy(Vec<(PathBuf, PathBuf)>),
    Trash(Vec<PathBuf>),
    /// Take these back out of the Recycle Bin.
    Restore(Vec<PathBuf>),
    Open(Vec<PathBuf>),
    Reveal(PathBuf),
    Compress(Vec<(PathBuf, PathBuf)>),
    Convert(Vec<(PathBuf, PathBuf)>),
    Pdf {
        images: Vec<PathBuf>,
        to: PathBuf,
    },
    /// Ask these windows to close.
    Close(Vec<String>),
}

#[derive(Debug)]
pub struct Plan {
    pub op: Op,
    /// Shown on the bar while it waits for Confirm.
    pub summary: String,
    /// Said when it has worked.
    pub done: String,
}

impl Plan {
    /// Whether this needs a click on Confirm first.
    pub fn asks(&self) -> bool {
        match &self.op {
            Op::Trash(_) => true,
            Op::Move(pairs) => pairs.len() > MANY,
            _ => false,
        }
    }
}

enum Undo {
    /// Put these back, as (where it is, where it was).
    Back(Vec<(PathBuf, PathBuf)>),
    /// Recycle what was made.
    Made(Vec<PathBuf>),
    /// Take back what was recycled.
    Trashed(Vec<PathBuf>),
}

static PLANS: LazyLock<Mutex<HashMap<String, Plan>>> = LazyLock::new(Mutex::default);
static DONE: Mutex<Vec<(Instant, Undo)>> = Mutex::new(Vec::new());

/// Keep a plan until its action runs. Returns the action's target.
pub fn register(plan: Plan) -> String {
    let token = uuid::Uuid::new_v4().simple().to_string();
    let mut plans = PLANS.lock().unwrap();
    // Cancelled ones are never taken, so do not let them pile up.
    if plans.len() >= 16 {
        plans.clear();
    }
    plans.insert(token.clone(), plan);
    token
}

/// Run a registered plan. Each runs once.
pub fn run(token: &str) -> Result<(), String> {
    let plan = PLANS
        .lock()
        .unwrap()
        .remove(token)
        .ok_or("That action is no longer waiting.")?;
    if let Some(undo) = perform(plan.op)? {
        let mut done = DONE.lock().unwrap();
        done.push((Instant::now(), undo));
        if done.len() > 20 {
            done.remove(0);
        }
    }
    Ok(())
}

pub fn can_undo() -> bool {
    DONE.lock()
        .unwrap()
        .last()
        .is_some_and(|(at, _)| at.elapsed() < UNDO_FOR)
}

/// A plan that reverses the last file action.
pub fn undo() -> Option<Plan> {
    let (at, undo) = DONE.lock().unwrap().pop()?;
    if at.elapsed() >= UNDO_FOR {
        return None;
    }
    Some(match undo {
        Undo::Back(pairs) => Plan {
            summary: format!("put back {}", names(pairs.iter().map(|(_, to)| to))),
            done: "Put it back.".into(),
            op: Op::Move(pairs),
        },
        Undo::Trashed(files) => Plan {
            summary: names(files.iter()),
            done: "Put it back from the Recycle Bin.".into(),
            op: Op::Restore(files),
        },
        Undo::Made(files) => Plan {
            summary: names(files.iter()),
            done: "Moved what I made to the Recycle Bin.".into(),
            op: Op::Trash(files),
        },
    })
}

/// A few file names, for reading.
pub fn names<'a>(files: impl Iterator<Item = &'a PathBuf>) -> String {
    let all: Vec<String> = files
        .map(|file| {
            file.file_name()
                .unwrap_or(file.as_os_str())
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    match all.len() {
        0..=3 => all.join(", "),
        more => format!("{} and {} more", all[..3].join(", "), more - 3),
    }
}

/// `wanted`, or "name 2.ext" and so on if something is there or about to be.
pub fn free(wanted: PathBuf, taken: &[PathBuf]) -> PathBuf {
    let used = |path: &PathBuf| path.exists() || taken.contains(path);
    if !used(&wanted) {
        return wanted;
    }
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let ending = wanted
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    (2..)
        .map(|n| wanted.with_file_name(format!("{stem} {n}{ending}")))
        .find(|path| !used(path))
        .unwrap_or_else(|| wanted.clone())
}

fn failed(what: &str, file: &Path, error: impl std::fmt::Display) -> String {
    format!(
        "Could not {what} {} ({error})",
        names([file.to_owned()].iter())
    )
}

fn perform(op: Op) -> Result<Option<Undo>, String> {
    Ok(match op {
        Op::Zip { files, to } => {
            new_path(&to)?;
            powershell(
                "Compress-Archive -LiteralPath ($env:MIKUDA_FROM -split \"`n\") \
                 -DestinationPath $env:MIKUDA_TO",
                &files,
                &to,
            )?;
            Some(Undo::Made(vec![to]))
        }
        Op::Unzip { file, to } => {
            new_path(&to)?;
            // Refuses names that would land outside the folder.
            powershell(
                "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                 [IO.Compression.ZipFile]::ExtractToDirectory($env:MIKUDA_FROM, $env:MIKUDA_TO)",
                std::slice::from_ref(&file),
                &to,
            )?;
            Some(Undo::Made(vec![to]))
        }
        Op::Move(pairs) => {
            let mut back = Vec::new();
            for (from, to) in pairs {
                move_one(&from, &to).map_err(|e| failed("move", &from, e))?;
                back.push((to, from));
            }
            Some(Undo::Back(back))
        }
        Op::Copy(pairs) => {
            let mut made = Vec::new();
            for (from, to) in pairs {
                if to.starts_with(&from) {
                    return Err("A folder cannot be copied into itself.".into());
                }
                copy_one(&from, &to).map_err(|e| failed("copy", &from, e))?;
                made.push(to);
            }
            Some(Undo::Made(made))
        }
        Op::Trash(files) => {
            recycle(&files)?;
            Some(Undo::Trashed(files))
        }
        Op::Restore(files) => {
            for file in &files {
                bin::restore(file)?;
            }
            Some(Undo::Made(files))
        }
        Op::Open(files) => {
            for file in files {
                shell_open(&file)?;
            }
            None
        }
        Op::Reveal(file) => {
            reveal(&file)?;
            None
        }
        Op::Compress(pairs) => {
            let mut made = Vec::new();
            for (from, to) in pairs {
                new_path(&to)?;
                let picture = load(&from)?;
                let picture = if picture.width().max(picture.height()) > MAX_SIDE {
                    picture.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3)
                } else {
                    picture
                };
                write_new(&to, &jpeg(&picture, 75)?)?;
                let size = |file: &Path| fs::metadata(file).map_or(0, |m| m.len());
                if size(&to) >= size(&from) {
                    // Our own file, made a moment ago.
                    let _ = fs::remove_file(&to);
                    return Err(format!(
                        "{} is already as small as I can make it.",
                        names([from].iter())
                    ));
                }
                made.push(to);
            }
            Some(Undo::Made(made))
        }
        Op::Convert(pairs) => {
            let mut made = Vec::new();
            for (from, to) in pairs {
                new_path(&to)?;
                let picture = load(&from)?;
                let bytes = if to.extension().is_some_and(|e| e == "png") {
                    let mut bytes = std::io::Cursor::new(Vec::new());
                    picture
                        .write_to(&mut bytes, image::ImageFormat::Png)
                        .map_err(|e| failed("convert", &from, e))?;
                    bytes.into_inner()
                } else {
                    jpeg(&picture, 92)?
                };
                write_new(&to, &bytes)?;
                made.push(to);
            }
            Some(Undo::Made(made))
        }
        Op::Pdf { images, to } => {
            new_path(&to)?;
            let mut pages = Vec::new();
            for file in images {
                let picture = load(&file)?;
                pages.push((picture.width(), picture.height(), jpeg(&picture, 90)?));
            }
            write_new(&to, &pdf(&pages))?;
            Some(Undo::Made(vec![to]))
        }
        Op::Close(windows) => {
            for window in windows {
                crate::open_windows::act("close_window", &window);
            }
            None
        }
    })
}

fn new_path(to: &Path) -> Result<(), String> {
    if to.exists() {
        Err(format!(
            "{} is already there.",
            names([to.to_owned()].iter())
        ))
    } else {
        Ok(())
    }
}

fn write_new(to: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::File::create_new(to)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|e| failed("write", to, e))
}

fn copy_one(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_one(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        // Fails rather than replaces.
        let mut new = fs::File::create_new(to)?;
        std::io::copy(&mut fs::File::open(from)?, &mut new)?;
    }
    Ok(())
}

/// The picture the right way up.
fn load(file: &Path) -> Result<DynamicImage, String> {
    let mut decoder = ImageReader::open(file)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| failed("open", file, e))?
        .into_decoder()
        .map_err(|e| failed("read", file, e))?;
    let turn = decoder.orientation().map_err(|e| failed("read", file, e))?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|e| failed("read", file, e))?;
    picture.apply_orientation(turn);
    Ok(picture)
}

/// As JPEG, with see-through parts on white.
fn jpeg(picture: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut flat = picture.to_rgba8();
    for pixel in flat.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in 0..3 {
            pixel[channel] =
                ((u16::from(pixel[channel]) * alpha + 255 * (255 - alpha)) / 255) as u8;
        }
    }
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&DynamicImage::ImageRgba8(flat).into_rgb8())
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// A PDF with one picture to a page, from (width, height, JPEG).
fn pdf(pages: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut starts = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n", starts.len()).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect();
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    let tree = format!(
        "<< /Type /Pages /Count {} /Kids [{}] >>",
        pages.len(),
        kids.join(" ")
    );
    object(&mut out, tree.as_bytes());
    for (i, (width, height, jpeg)) in pages.iter().enumerate() {
        let (page, content, picture) = (3 + i * 3, 4 + i * 3, 5 + i * 3);
        debug_assert_eq!(page + 1, content);
        // 150 dots to the inch.
        let (w, h) = (*width as f32 * 0.48, *height as f32 * 0.48);
        let body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {content} 0 R \
             /Resources << /XObject << /I {picture} 0 R >> >> >>"
        );
        object(&mut out, body.as_bytes());
        let draw = format!("q {w} 0 0 {h} 0 0 cm /I Do Q");
        let body = format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len());
        object(&mut out, body.as_bytes());
        let mut body = format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        )
        .into_bytes();
        body.extend(jpeg);
        body.extend(b"\nendstream");
        object(&mut out, &body);
    }
    let table = out.len();
    let count = starts.len() + 1;
    out.extend(format!("xref\n0 {count}\n0000000000 65535 f \n").bytes());
    for start in &starts {
        out.extend(format!("{start:010} 00000 n \n").bytes());
    }
    out.extend(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").bytes(),
    );
    out
}

#[cfg(windows)]
fn powershell(script: &str, from: &[PathBuf], to: &Path) -> Result<(), String> {
    let from: Vec<String> = from.iter().map(|f| f.display().to_string()).collect();
    // Paths go in the environment, so none is ever read as a command.
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("$ErrorActionPreference = 'Stop'; {script}"))
        .env("MIKUDA_FROM", from.join("\n"))
        .env("MIKUDA_TO", to)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Windows could not do that zip action.".into())
    }
}

#[cfg(not(windows))]
fn powershell(_: &str, _: &[PathBuf], _: &Path) -> Result<(), String> {
    Err("Zip files are Windows only for now.".into())
}

#[cfg(windows)]
mod system {
    use std::{os::windows::ffi::OsStrExt, path::Path, path::PathBuf, ptr::null};

    use windows_sys::Win32::{
        Storage::FileSystem::{MOVEFILE_COPY_ALLOWED, MoveFileExW},
        UI::{
            Shell::{
                FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_WANTNUKEWARNING,
                SHFILEOPSTRUCTW, SHFileOperationW, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    /// Never replaces what is there.
    pub fn move_one(from: &Path, to: &Path) -> std::io::Result<()> {
        // SAFETY: both strings end in zero.
        let moved = unsafe {
            MoveFileExW(
                wide(from).as_ptr(),
                wide(to).as_ptr(),
                MOVEFILE_COPY_ALLOWED,
            )
        };
        if moved == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub fn recycle(files: &[PathBuf]) -> Result<(), String> {
        let mut list: Vec<u16> = Vec::new();
        for file in files {
            // A relative path would not go to the Recycle Bin.
            if !file.is_absolute() {
                return Err("Only full paths can be recycled.".into());
            }
            list.extend(wide(file));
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

    /// As a double click would.
    pub fn shell_open(file: &Path) -> Result<(), String> {
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        // SAFETY: both strings end in zero.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                wide(file).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        // Above 32 means it started.
        if result as usize > 32 {
            Ok(())
        } else {
            Err("Windows could not open that.".into())
        }
    }

    pub fn reveal(file: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", file.display()))
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
mod system {
    use std::path::{Path, PathBuf};

    const WINDOWS_ONLY: &str = "That is Windows only for now.";

    pub fn move_one(from: &Path, to: &Path) -> std::io::Result<()> {
        if to.exists() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        std::fs::rename(from, to)
    }

    pub fn recycle(_: &[PathBuf]) -> Result<(), String> {
        Err(WINDOWS_ONLY.into())
    }

    pub fn shell_open(_: &Path) -> Result<(), String> {
        Err(WINDOWS_ONLY.into())
    }

    pub fn reveal(_: &Path) -> Result<(), String> {
        Err(WINDOWS_ONLY.into())
    }
}

use system::{move_one, recycle, reveal, shell_open};

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(op: Op) -> Plan {
        Plan {
            op,
            summary: "things".into(),
            done: String::new(),
        }
    }

    #[test]
    fn risky_plans_ask_and_only_registered_ones_run() {
        let trash = plan(Op::Trash(Vec::new()));
        assert!(trash.asks());
        let many = (0..=MANY).map(|_| (PathBuf::new(), PathBuf::new()));
        assert!(plan(Op::Move(many.collect())).asks());
        assert!(!plan(Op::Open(Vec::new())).asks());
        assert!(run("made up").is_err());
        let token = register(plan(Op::Open(Vec::new())));
        assert!(run(&token).is_ok());
        assert!(run(&token).is_err());
    }

    #[test]
    fn nothing_is_overwritten_and_moves_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        fs::write(file("a.txt"), "a").unwrap();
        fs::write(file("b.txt"), "b").unwrap();
        assert_eq!(free(file("a.txt"), &[]), file("a 2.txt"));
        assert_eq!(free(file("c.txt"), &[file("c.txt")]), file("c 2.txt"));
        for op in [
            Op::Move(vec![(file("a.txt"), file("b.txt"))]),
            Op::Copy(vec![(file("a.txt"), file("b.txt"))]),
        ] {
            assert!(perform(op).is_err());
        }
        assert_eq!(fs::read_to_string(file("b.txt")).unwrap(), "b");

        run(&register(plan(Op::Move(vec![(
            file("a.txt"),
            file("c.txt"),
        )]))))
        .unwrap();
        assert!(can_undo() && !file("a.txt").exists());
        run(&register(undo().unwrap())).unwrap();
        assert!(file("a.txt").exists() && !file("c.txt").exists());
    }

    #[test]
    fn pictures_convert_compress_and_become_a_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        // Noise, so the PNG is large and JPEG is smaller.
        let noisy = image::RgbaImage::from_fn(200, 100, |x, y| {
            let v = (x * 7919 + y * 104_729).wrapping_mul(2_654_435_761) >> 13;
            image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
        });
        noisy.save(file("p.png")).unwrap();
        let one = |to: &str| vec![(file("p.png"), file(to))];
        perform(Op::Convert(one("p.jpg"))).unwrap();
        perform(Op::Compress(one("p-compressed.jpg"))).unwrap();
        perform(Op::Pdf {
            images: vec![file("p.png"), file("p.jpg")],
            to: file("p.pdf"),
        })
        .unwrap();
        let pdf = fs::read(file("p.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF") && pdf.ends_with(b"%%EOF\n"));
        assert!(perform(Op::Convert(one("p.jpg"))).is_err());
    }

    /// Makes real files in a temporary folder, and puts one in the Recycle Bin.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_zip_and_recycle() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        fs::write(file("it's [1].txt"), "hello").unwrap();
        perform(Op::Zip {
            files: vec![file("it's [1].txt")],
            to: file("a.zip"),
        })
        .unwrap();
        perform(Op::Unzip {
            file: file("a.zip"),
            to: file("out"),
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(file("out").join("it's [1].txt")).unwrap(),
            "hello"
        );
        fs::write(file("mikuda test file.txt"), "safe to delete").unwrap();
        perform(Op::Trash(vec![file("mikuda test file.txt")])).unwrap();
        assert!(!file("mikuda test file.txt").exists());
        // And back again, out of the bin.
        perform(Op::Restore(vec![file("mikuda test file.txt")])).unwrap();
        assert_eq!(
            fs::read_to_string(file("mikuda test file.txt")).unwrap(),
            "safe to delete"
        );
    }
}
