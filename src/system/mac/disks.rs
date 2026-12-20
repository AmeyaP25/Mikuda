//! The disks besides the one macOS is on, where finding files by name may
//! also look.

use std::path::{Path, PathBuf};

use objc2::{rc::autoreleasepool, runtime::AnyObject};
use objc2_foundation::{
    NSArray, NSFileManager, NSNumber, NSString, NSURL, NSURLResourceKey, NSURLVolumeIsBrowsableKey,
    NSURLVolumeIsLocalKey, NSURLVolumeIsReadOnlyKey, NSURLVolumeIsRemovableKey,
    NSVolumeEnumerationOptions,
};

/// The home folder first, then the user's other disks.
pub fn folders() -> Vec<PathBuf> {
    std::env::home_dir().into_iter().chain(others()).collect()
}

/// Not network shares, USB sticks, opened .dmg files or Time Machine.
fn others() -> Vec<PathBuf> {
    autoreleasepool(|_| {
        let found = NSFileManager::defaultManager()
            .mountedVolumeURLsIncludingResourceValuesForKeys_options(
                None::<&NSArray<NSURLResourceKey>>,
                NSVolumeEnumerationOptions::SkipHiddenVolumes,
            );
        let mut all: Vec<PathBuf> = found
            .iter()
            .flat_map(|all| all.to_vec())
            .filter(|disk| {
                // SAFETY: constants of the system.
                let (local, browsable, read_only, removable) = unsafe {
                    (
                        NSURLVolumeIsLocalKey,
                        NSURLVolumeIsBrowsableKey,
                        NSURLVolumeIsReadOnlyKey,
                        NSURLVolumeIsRemovableKey,
                    )
                };
                is(disk, local) == Some(true)
                    && is(disk, browsable) == Some(true)
                    && is(disk, read_only) == Some(false)
                    && is(disk, removable) == Some(false)
            })
            .filter_map(|disk| Some(PathBuf::from(disk.path()?.to_string())))
            .filter(|disk| disk.starts_with("/Volumes") && !keeps_backups(disk))
            .collect();
        all.sort();
        all
    })
}

fn is(disk: &NSURL, key: &NSString) -> Option<bool> {
    let mut value: Option<objc2::rc::Retained<AnyObject>> = None;
    // SAFETY: the key is one of the system's, and its answer is an object.
    unsafe { disk.getResourceValue_forKey_error(&mut value, key) }.ok()?;
    Some(value?.downcast::<NSNumber>().ok()?.boolValue())
}

/// What Time Machine puts on its disk, now and in older versions.
fn keeps_backups(disk: &Path) -> bool {
    ["Backups.backupdb", "backup_manifest.plist"]
        .iter()
        .any(|name| disk.join(name).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_disk_is_known() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!keeps_backups(dir.path()));
        std::fs::create_dir(dir.path().join("Backups.backupdb")).unwrap();
        assert!(keeps_backups(dir.path()));
    }

    #[test]
    fn home_comes_first_and_the_system_disk_never_again() {
        let all = folders();
        assert_eq!(all.first(), std::env::home_dir().as_ref());
        assert!(all[1..].iter().all(|disk| disk.starts_with("/Volumes")));
    }
}
