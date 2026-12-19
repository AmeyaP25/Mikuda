//! How much memory and disk this PC has.

use std::{path::Path, ptr::null_mut};

use windows_sys::Win32::{
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
};

use super::wide;

pub fn memory() -> Option<u64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the record says its own size, and lives through the call.
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
}

/// What this user may still write there.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = wide(folder.to_str()?);
    let mut free = 0;
    // SAFETY: the name ends with a zero, and the number lives through the call.
    let told =
        unsafe { GetDiskFreeSpaceExW(folder.as_ptr(), &mut free, null_mut(), null_mut()) } != 0;
    told.then_some(free)
}
