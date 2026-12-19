//! Keep something so that only this Mac user can read it: AES-256 and a
//! SHA-256 check from macOS's own CommonCrypto, with a key of 64 random bytes
//! kept in the Keychain. Like DPAPI on Windows, a copied file is useless
//! without the user's Keychain.
use std::ffi::{c_int, c_void};

use super::keychain;

/// The Keychain entry with the key, as 128 hex letters.
const KEY_NAME: &str = "seal-key";
const VERSION: u8 = 1;
const IV: usize = 16;
const CHECK: usize = 32;

unsafe extern "C" {
    // From `CommonCrypto/CommonCryptor.h` and `CommonHMAC.h`, in libSystem.
    fn CCCrypt(
        op: u32,
        alg: u32,
        options: u32,
        key: *const c_void,
        key_length: usize,
        iv: *const c_void,
        data_in: *const c_void,
        data_in_length: usize,
        data_out: *mut c_void,
        data_out_available: usize,
        data_out_moved: *mut usize,
    ) -> c_int;
    fn CCHmac(
        alg: u32,
        key: *const c_void,
        key_length: usize,
        data: *const c_void,
        data_length: usize,
        mac_out: *mut c_void,
    );
}

const ENCRYPT: u32 = 0;
const DECRYPT: u32 = 1;
const AES: u32 = 0;
const PKCS7: u32 = 1;
const SHA256: u32 = 2;

/// 32 bytes to lock with, then 32 to check with.
type Key = [u8; 64];

fn crypt(op: u32, key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![0_u8; data.len() + IV];
    let mut moved = 0;
    // SAFETY: every pointer comes with its length, and `out` has room for the
    // data and one more block.
    let status = unsafe {
        CCCrypt(
            op,
            AES,
            PKCS7,
            key.as_ptr().cast(),
            key.len(),
            iv.as_ptr().cast(),
            data.as_ptr().cast(),
            data.len(),
            out.as_mut_ptr().cast(),
            out.len(),
            &mut moved,
        )
    };
    (status == 0).then(|| {
        out.truncate(moved);
        out
    })
}

fn check(key: &[u8], data: &[u8]) -> [u8; CHECK] {
    let mut mac = [0_u8; CHECK];
    // SAFETY: every pointer comes with its length; SHA-256 fills 32 bytes.
    unsafe {
        CCHmac(
            SHA256,
            key.as_ptr().cast(),
            key.len(),
            data.as_ptr().cast(),
            data.len(),
            mac.as_mut_ptr().cast(),
        );
    }
    mac
}

fn seal_with(key: &Key, plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut iv = [0_u8; IV];
    getrandom::fill(&mut iv).map_err(|_| "macOS gave no random numbers.")?;
    let locked = crypt(ENCRYPT, &key[..32], &iv, plain).ok_or("macOS could not lock the file.")?;
    let mut sealed = vec![VERSION];
    sealed.extend(iv);
    sealed.extend(locked);
    let mac = check(&key[32..], &sealed);
    sealed.extend(mac);
    Ok(sealed)
}

fn unseal_with(key: &Key, sealed: &[u8]) -> Result<Vec<u8>, String> {
    const WHY: &str = "macOS could not unlock the file.";
    if sealed.len() < 1 + IV + CHECK || sealed[0] != VERSION {
        return Err(WHY.into());
    }
    let (body, mac) = sealed.split_at(sealed.len() - CHECK);
    // The same time whatever is wrong, so nothing is learned from it.
    let wrong = check(&key[32..], body)
        .iter()
        .zip(mac)
        .fold(0, |wrong, (a, b)| wrong | (a ^ b));
    if wrong != 0 {
        return Err(WHY.into());
    }
    crypt(DECRYPT, &key[..32], &body[1..=IV], &body[1 + IV..]).ok_or_else(|| WHY.into())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Key> {
    let mut key = [0_u8; 64];
    if text.len() != key.len() * 2 {
        return None;
    }
    for (at, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(at * 2..at * 2 + 2)?, 16).ok()?;
    }
    Some(key)
}

/// The key, made the first time something is sealed.
fn key(make: bool) -> Result<Key, String> {
    if let Some(key) = keychain::secret(KEY_NAME).as_deref().and_then(from_hex) {
        return Ok(key);
    }
    if !make {
        return Err("The key for this file is not in the Keychain.".into());
    }
    let mut key = [0_u8; 64];
    getrandom::fill(&mut key).map_err(|_| "macOS gave no random numbers.")?;
    keychain::keep_secret(KEY_NAME, Some(&hex(&key)))?;
    Ok(key)
}

pub fn seal(plain: &[u8]) -> Result<Vec<u8>, String> {
    seal_with(&key(true)?, plain)
}

pub fn unseal(sealed: &[u8]) -> Result<Vec<u8>, String> {
    unseal_with(&key(false)?, sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a key of the test's own, never the Keychain.
    #[test]
    fn what_is_sealed_is_hidden_and_comes_back() {
        let key: Key = std::array::from_fn(|at| at as u8);
        let mut sealed = seal_with(&key, b"numbers of a voice").unwrap();
        assert!(!sealed.windows(7).any(|part| part == b"numbers"));
        assert_eq!(unseal_with(&key, &sealed).unwrap(), b"numbers of a voice");
        let other: Key = std::array::from_fn(|at| at as u8 ^ 1);
        assert!(unseal_with(&other, &sealed).is_err());
        if let Some(last) = sealed.last_mut() {
            *last ^= 1;
        }
        assert!(unseal_with(&key, &sealed).is_err());
        assert!(unseal_with(&key, b"").is_err());
    }

    #[test]
    fn the_key_is_kept_as_hex() {
        let key: Key = std::array::from_fn(|at| (at * 7) as u8);
        assert_eq!(from_hex(&hex(&key)), Some(key));
        assert_eq!(from_hex("abc"), None);
        assert_eq!(from_hex(&"zz".repeat(64)), None);
    }
}
