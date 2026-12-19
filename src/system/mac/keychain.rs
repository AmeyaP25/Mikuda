//! The user's keys in the Mac's Keychain.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
};

use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

/// Every key is under this name, so it is easy to find in Keychain Access.
const SERVICE: &str = "Mikuda";
const NOT_THERE: i32 = -25300;

/// Asked once per start: macOS may ask the user each time, and the window
/// looks every second whether a key is there.
static KNOWN: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());

fn known() -> MutexGuard<'static, BTreeMap<String, Option<String>>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn secret(name: &str) -> Option<String> {
    let mut known = known();
    if let Some(value) = known.get(name) {
        return value.clone();
    }
    let value = get_generic_password(SERVICE, name)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|text| !text.is_empty());
    known.insert(name.into(), value.clone());
    value
}

pub fn keep_secret(name: &str, value: Option<&str>) -> Result<(), String> {
    let mut known = known();
    match value {
        Some(value) => set_generic_password(SERVICE, name, value.as_bytes())
            .map_err(|_| "The Keychain did not let me keep the key.")?,
        None => match delete_generic_password(SERVICE, name) {
            Err(why) if why.code() != NOT_THERE => {
                return Err("The Keychain did not let me remove the key.".into());
            }
            _ => {}
        },
    }
    known.insert(name.into(), value.map(str::to_owned));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the real Keychain, under a name of its own, removed again.
    #[test]
    #[ignore = "uses the real Keychain"]
    fn a_key_is_kept_and_removed() {
        let name = format!("test-{}", std::process::id());
        assert_eq!(secret(&name), None);
        keep_secret(&name, Some("not-a-real-key")).unwrap();
        known().clear();
        assert_eq!(secret(&name).as_deref(), Some("not-a-real-key"));
        keep_secret(&name, None).unwrap();
        known().clear();
        assert_eq!(secret(&name), None);
        keep_secret(&name, None).unwrap();
    }
}
