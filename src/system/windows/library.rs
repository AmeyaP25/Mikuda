//! Loading the sherpa-onnx library, which speaks and tells voices apart.

use std::{ffi::CStr, os::windows::ffi::OsStrExt, path::Path};

use windows_sys::Win32::{
    Foundation::HMODULE,
    System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW},
};

use crate::voice::WINDOWS_LIBRARY as LIBRARY;

/// The sherpa-onnx library, which stays loaded until the process ends.
pub struct Library(HMODULE);

impl Library {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let path: Vec<u16> = folder
            .join(LIBRARY)
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect();
        // SAFETY: the path ends in zero. The altered search path makes the
        // library find its own onnxruntime, not the one Windows ships.
        let library = unsafe {
            LoadLibraryExW(
                path.as_ptr(),
                std::ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if library.is_null() {
            return Err(format!("Cannot load {LIBRARY}."));
        }
        Ok(Self(library))
    }

    pub fn find(&self, name: &CStr) -> Result<unsafe extern "system" fn() -> isize, String> {
        // SAFETY: the library was loaded above and is never unloaded.
        unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }
            .ok_or_else(|| format!("{LIBRARY} is not version 2.0.4."))
    }
}
