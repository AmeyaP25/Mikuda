//! How much memory and disk this Mac has.

use std::path::Path;

use objc2_foundation::{NSFileManager, NSFileSystemFreeSize, NSNumber, NSProcessInfo, NSString};

pub fn memory() -> u64 {
    NSProcessInfo::processInfo().physicalMemory()
}

pub fn free_space(folder: &Path) -> Option<u64> {
    let path = NSString::from_str(folder.to_str()?);
    let facts = NSFileManager::defaultManager()
        .attributesOfFileSystemForPath_error(&path)
        .ok()?;
    // SAFETY: a constant string of the system's.
    let free = facts.objectForKey(unsafe { NSFileSystemFreeSize })?;
    Some(free.downcast_ref::<NSNumber>()?.unsignedLongLongValue())
}
