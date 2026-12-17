//! Programs Mikuda starts must end with it, even when Mikuda is killed. A model
//! left running fills the graphics card.

use std::{mem::zeroed, os::windows::io::AsRawHandle, process::Child, ptr::null, sync::OnceLock};

use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

/// Never closed by us: Windows closes it when Mikuda ends, which ends
/// everything in it.
static JOB: OnceLock<usize> = OnceLock::new();

pub fn add(child: &Child) {
    let job = *JOB.get_or_init(|| {
        // SAFETY: the structure is owned and its size is passed along.
        unsafe {
            let job = CreateJobObjectW(null(), null());
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            job as usize
        }
    });
    // SAFETY: both handles are live. If it fails, Mikuda still ends the program
    // itself when it closes normally.
    unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle()) };
}

/// Whether a program was started by this Mikuda and ends with it.
pub fn holds(process: u32) -> bool {
    let Some(job) = JOB.get() else {
        return false;
    };
    // SAFETY: the handle is checked and closed here, and the answer is ours.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return false;
        }
        let mut inside = 0;
        let known = IsProcessInJob(handle, *job as _, &mut inside);
        CloseHandle(handle);
        known != 0 && inside != 0
    }
}
