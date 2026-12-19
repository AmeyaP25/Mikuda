//! The files Windows lists as used lately: the shortcuts in the Recent
//! folder. Only read, never opened or run. Written from Microsoft's published
//! description of the shortcut file (MS-SHLLINK); only the local path is read.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Most shortcuts read, newest first.
const AT_MOST: usize = 200;
/// The size of the fixed part at the start of every shortcut.
const HEADER: usize = 0x4C;
const HAS_ID_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
/// The link info has a volume and a local path.
const LOCAL_PATH: u32 = 0x1;

pub fn files() -> Vec<PathBuf> {
    let Some(folder) =
        env::var_os("APPDATA").map(|data| Path::new(&data).join(r"Microsoft\Windows\Recent"))
    else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut links: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ending| ending.eq_ignore_ascii_case("lnk"))
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    links.sort_by_key(|link| std::cmp::Reverse(link.0));
    links
        .into_iter()
        .take(AT_MOST)
        .filter_map(|(_, link)| fs::read(link).ok())
        .filter_map(|bytes| target(&bytes))
        .collect()
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// Text that ends with a zero byte. Only plain ASCII: other letters depend
/// on the code page, so the path could be wrong.
fn ascii(bytes: &[u8], at: usize) -> Option<String> {
    let rest = bytes.get(at..)?;
    let end = rest.iter().position(|&b| b == 0)?;
    let text = &rest[..end];
    text.is_ascii()
        .then(|| String::from_utf8_lossy(text).into_owned())
}

/// UTF-16 text that ends with a zero.
fn wide(bytes: &[u8], at: usize) -> Option<String> {
    let mut units = Vec::new();
    let mut at = at;
    loop {
        let unit = half(bytes, at)?;
        if unit == 0 {
            break;
        }
        units.push(unit);
        at += 2;
    }
    String::from_utf16(&units).ok()
}

/// The local path a shortcut points to.
pub fn target(bytes: &[u8]) -> Option<PathBuf> {
    if word(bytes, 0)? as usize != HEADER {
        return None;
    }
    let flags = word(bytes, 0x14)?;
    let mut at = HEADER;
    if flags & HAS_ID_LIST != 0 {
        at += 2 + half(bytes, at)? as usize;
    }
    if flags & HAS_LINK_INFO == 0 {
        return None;
    }
    let info = at;
    let size = word(bytes, info)? as usize;
    let info_bytes = bytes.get(info..info + size)?;
    let header_size = word(info_bytes, 4)? as usize;
    if word(info_bytes, 8)? & LOCAL_PATH == 0 {
        return None;
    }
    let (base, suffix) = if header_size >= 0x24 {
        (
            wide(info_bytes, word(info_bytes, 28)? as usize)?,
            wide(info_bytes, word(info_bytes, 32)? as usize).unwrap_or_default(),
        )
    } else {
        (
            ascii(info_bytes, word(info_bytes, 16)? as usize)?,
            ascii(info_bytes, word(info_bytes, 24)? as usize).unwrap_or_default(),
        )
    };
    let path = PathBuf::from(base + &suffix);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shortcut with only the parts read here.
    fn shortcut(path: &str, unicode: bool, id_list: bool) -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER];
        bytes[0..4].copy_from_slice(&(HEADER as u32).to_le_bytes());
        let flags = HAS_LINK_INFO | if id_list { HAS_ID_LIST } else { 0 };
        bytes[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        if id_list {
            bytes.extend_from_slice(&3_u16.to_le_bytes());
            bytes.extend_from_slice(&[9, 9, 9]);
        }
        let header: u32 = if unicode { 0x24 } else { 0x1C };
        let mut info = vec![0_u8; header as usize];
        let put = |info: &mut Vec<u8>, at: usize, value: u32| {
            info[at..at + 4].copy_from_slice(&value.to_le_bytes())
        };
        put(&mut info, 4, header);
        put(&mut info, 8, LOCAL_PATH);
        let base = info.len() as u32;
        info.extend(path.bytes().filter(u8::is_ascii));
        info.push(0);
        put(&mut info, 16, base);
        let suffix = info.len() as u32;
        info.push(0);
        put(&mut info, 24, suffix);
        if unicode {
            let base = info.len() as u32;
            for unit in path.encode_utf16().chain([0]) {
                info.extend_from_slice(&unit.to_le_bytes());
            }
            put(&mut info, 28, base);
            let suffix = info.len() as u32;
            info.extend_from_slice(&[0, 0]);
            put(&mut info, 32, suffix);
        }
        let size = info.len() as u32;
        put(&mut info, 0, size);
        bytes.extend(info);
        bytes
    }

    #[test]
    fn the_local_path_is_read() {
        let path = r"C:\Users\me\Documents\report.docx";
        for (unicode, id_list) in [(false, false), (false, true), (true, true)] {
            assert_eq!(
                target(&shortcut(path, unicode, id_list)),
                Some(PathBuf::from(path)),
                "{unicode} {id_list}"
            );
        }
        let bangla = r"C:\Users\me\Documents\গান.mp3";
        assert_eq!(
            target(&shortcut(bangla, true, false)),
            Some(PathBuf::from(bangla))
        );
    }

    #[test]
    fn broken_or_strange_shortcuts_give_nothing() {
        let good = shortcut(r"C:\a\b.txt", false, true);
        for cut in [0, 10, HEADER, good.len() - 5] {
            assert_eq!(target(&good[..cut]), None, "{cut}");
        }
        let mut no_local = good.clone();
        let info = HEADER + 5;
        no_local[info + 8] = 0;
        assert_eq!(target(&no_local), None);
        assert_eq!(target(&shortcut("relative\\b.txt", false, false)), None);
        assert_eq!(target(&[0xFF; 200]), None);
    }
}
