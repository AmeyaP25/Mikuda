//! Taking files back out of the Windows Recycle Bin. For each file the bin
//! keeps `$R…`, the file itself, and `$I…`, which says where it was.
use std::{
    fs,
    path::{Path, PathBuf},
};

/// When it was deleted and from where, read from an `$I` file.
fn record(bytes: &[u8]) -> Option<(u64, PathBuf)> {
    let number = |at: usize| Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?));
    // Windows 10 gives the path's length first. Before it, the path was fixed.
    let start = match number(0)? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let path: Vec<u16> = bytes
        .get(start..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|&c| c != 0)
        .collect();
    Some((number(16)?, PathBuf::from(String::from_utf16(&path).ok()?)))
}

/// The `$I` and `$R` of the last time `file` was recycled.
fn newest(bin: &Path, file: &Path) -> Option<(PathBuf, PathBuf)> {
    let wanted = file.to_string_lossy().to_lowercase();
    // One folder to a user. The others cannot be opened.
    fs::read_dir(bin)
        .ok()?
        .filter_map(|user| fs::read_dir(user.ok()?.path()).ok())
        .flatten()
        .filter_map(|entry| {
            let info = entry.ok()?.path();
            let rest = info.file_name()?.to_str()?.strip_prefix("$I")?.to_owned();
            let kept = info.with_file_name(format!("$R{rest}"));
            let (when, from) = record(&fs::read(&info).ok()?)?;
            (from.to_string_lossy().to_lowercase() == wanted && kept.exists())
                .then_some((when, info, kept))
        })
        .max_by_key(|(when, ..)| *when)
        .map(|(_, info, kept)| (info, kept))
}

/// Put `file` back where it was, out of the bin of its drive. `move_one`
/// never replaces what is there now.
pub fn restore(
    bin: &Path,
    file: &Path,
    move_one: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let name = file
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let failed = |e: std::io::Error| format!("Could not put back {name} ({e}).");
    let (info, kept) =
        newest(bin, file).ok_or_else(|| format!("{name} is not in the Recycle Bin."))?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    move_one(&kept, file).map_err(failed)?;
    // The note about a file that is no longer in the bin.
    let _ = fs::remove_file(info);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_deletion_of_a_path_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("S-1-5-21");
        fs::create_dir(&user).unwrap();
        for (id, when) in [("OLD.txt", 1_u64), ("NEW.txt", 2)] {
            let mut bytes: Vec<u8> = [2_u64, 5, when]
                .iter()
                .flat_map(|n| n.to_le_bytes())
                .collect();
            let path: Vec<u16> = "C:\\Work\\A.txt\0".encode_utf16().collect();
            bytes.extend((path.len() as u32).to_le_bytes());
            bytes.extend(path.iter().flat_map(|c| c.to_le_bytes()));
            fs::write(user.join(format!("$I{id}")), bytes).unwrap();
            fs::write(user.join(format!("$R{id}")), "x").unwrap();
        }
        let found = newest(dir.path(), Path::new("c:\\work\\a.txt")).unwrap();
        assert_eq!(found.1, user.join("$RNEW.txt"));
        assert!(newest(dir.path(), Path::new("C:\\Work\\B.txt")).is_none());
        // Put back into a pretend folder, and never over what is there.
        let back = dir.path().join("Work").join("A.txt");
        let found = |from: &Path, to: &Path| -> std::io::Result<()> {
            assert_eq!(from, user.join("$RNEW.txt"));
            std::fs::write(to, "x")
        };
        let record = user.join("$INEW.txt");
        let bytes = fs::read(&record).unwrap();
        let mut moved: Vec<u8> = bytes[..24].to_vec();
        let path: Vec<u16> = format!("{}\0", back.display()).encode_utf16().collect();
        moved.extend((path.len() as u32).to_le_bytes());
        moved.extend(path.iter().flat_map(|c| c.to_le_bytes()));
        fs::write(&record, moved).unwrap();
        restore(dir.path(), &back, found).unwrap();
        assert!(back.exists() && !record.exists());
        assert!(restore(dir.path(), &back, found).is_err());
    }
}
