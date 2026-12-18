//! Keep something so that only this Windows account can read it (DPAPI).
use std::ptr::{null, null_mut};

use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

const EMPTY: CRYPT_INTEGER_BLOB = CRYPT_INTEGER_BLOB {
    cbData: 0,
    pbData: null_mut(),
};

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        // Windows only reads it.
        pbData: bytes.as_ptr().cast_mut(),
    }
}

/// Copy what Windows made, and give its memory back.
fn taken(made: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if made.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: Windows filled this many bytes of its own memory, which nobody
    // else uses.
    unsafe {
        let bytes = std::slice::from_raw_parts(made.pbData, made.cbData as usize).to_vec();
        LocalFree(made.pbData.cast());
        bytes
    }
}

pub fn seal(plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut made = EMPTY;
    // SAFETY: the bytes live through the call; the rest is not used.
    let done = unsafe {
        CryptProtectData(
            &blob(plain),
            null(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut made,
        )
    };
    if done == 0 {
        return Err("Windows could not lock the file.".into());
    }
    Ok(taken(made))
}

pub fn unseal(sealed: &[u8]) -> Result<Vec<u8>, String> {
    let mut made = EMPTY;
    // SAFETY: the bytes live through the call; the rest is not used.
    let done = unsafe {
        CryptUnprotectData(
            &blob(sealed),
            null_mut(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut made,
        )
    };
    if done == 0 {
        return Err("Windows could not unlock the file.".into());
    }
    Ok(taken(made))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_is_hidden_and_comes_back() {
        let mut sealed = seal(b"numbers of a voice").unwrap();
        assert!(!sealed.windows(7).any(|part| part == b"numbers"));
        assert_eq!(unseal(&sealed).unwrap(), b"numbers of a voice");
        if let Some(last) = sealed.last_mut() {
            *last ^= 1;
        }
        assert!(unseal(&sealed).is_err());
    }
}
