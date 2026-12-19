//! The sherpa-onnx library, which speaks, and taking files out of an archive.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    process::{Command, Stdio},
};

use crate::voice::MAC_LIBRARY;

unsafe extern "C" {
    fn dlopen(path: *const c_char, how: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Find everything it needs now, and keep its names to itself.
const NOW_AND_LOCAL: c_int = 2 | 4;

/// Stays loaded until the process ends.
pub struct Library(*mut c_void);

impl Library {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let path = CString::new(folder.join(MAC_LIBRARY).to_string_lossy().as_bytes())
            .map_err(|_| "Bad voice folder name.")?;
        // SAFETY: a whole path that ends in zero. It finds its own onnxruntime
        // beside it.
        let library = unsafe { dlopen(path.as_ptr(), NOW_AND_LOCAL) };
        if library.is_null() {
            return Err(format!("Cannot load {MAC_LIBRARY}."));
        }
        Ok(Self(library))
    }

    pub fn find(&self, name: &CStr) -> Result<*const c_void, String> {
        // SAFETY: the library was loaded above and is never unloaded.
        let found = unsafe { dlsym(self.0, name.as_ptr()) };
        if found.is_null() {
            return Err(format!("{MAC_LIBRARY} is not version 2.0.4."));
        }
        Ok(found)
    }
}

/// With macOS's own `tar`, which reads .tar.bz2.
pub fn unpack(archive: &Path, names: &[String], into: &Path) -> Result<(), String> {
    let done = Command::new("/usr/bin/tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .args(names)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if done.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err("I could not unpack the files. Is the disk full?".into())
    }
}
