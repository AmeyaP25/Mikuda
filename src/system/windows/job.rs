//! Programs Mikuda starts must end with it, even when Mikuda is killed. A model
//! left running fills the graphics card.

use std::{mem::zeroed, os::windows::io::AsRawHandle, process::Child, ptr::null, sync::OnceLock};

use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};

pub fn add(child: &Child) {
    // Never closed by us: Windows closes it when Mikuda ends, which ends
    // everything in it.
    static JOB: OnceLock<usize> = OnceLock::new();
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
