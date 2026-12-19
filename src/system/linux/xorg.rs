//! The one connection to the X11 server, its names for things, and the
//! keyboard map. Opened only when [`super::desktop`] found X11.

use std::sync::OnceLock;

use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt as _, Window},
    rust_connection::RustConnection,
};

use super::desktop::{self, Desktop};

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_CLOSE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WORKAREA,
        UTF8_STRING,
        WM_CHANGE_STATE,
    }
}

pub struct Xorg {
    pub conn: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
}

/// The connection, or `None` when this is not X11 or the server did not answer.
pub fn get() -> Option<&'static Xorg> {
    static ONE: OnceLock<Option<Xorg>> = OnceLock::new();
    ONE.get_or_init(|| {
        if desktop::current() != Desktop::X11 {
            return None;
        }
        open().ok()
    })
    .as_ref()
}

/// A new connection. The watcher has one of its own, so that waiting for
/// events never holds up a picture or a click.
pub fn open() -> Result<Xorg, String> {
    fn failed<E>(_: E) -> String {
        "The X11 server did not answer.".into()
    }
    let (conn, screen) = x11rb::connect(None).map_err(|_| "I could not reach the X11 server.")?;
    let root = conn
        .setup()
        .roots
        .get(screen)
        .ok_or("The X11 server has no screen.")?
        .root;
    let atoms = Atoms::new(&conn).map_err(failed)?.reply().map_err(failed)?;
    Ok(Xorg { conn, root, atoms })
}

/// What each key makes: for each key, the symbol alone, then with Shift, and
/// so on. Symbols are X11's "keysyms".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    pub first: u8,
    pub per_key: u8,
    pub symbols: Vec<u32>,
}

pub const NO_SYMBOL: u32 = 0;

impl KeyMap {
    pub fn read(x: &Xorg) -> Result<Self, String> {
        let setup = x.conn.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let reply = x
            .conn
            .get_keyboard_mapping(first, last - first + 1)
            .map_err(|_| "The X11 server did not answer.")?
            .reply()
            .map_err(|_| "The X11 server did not give its keyboard.")?;
        Ok(Self {
            first,
            per_key: reply.keysyms_per_keycode,
            symbols: reply.keysyms,
        })
    }

    fn keys(&self) -> impl Iterator<Item = (u8, &[u32])> {
        let per_key = usize::from(self.per_key.max(1));
        self.symbols
            .chunks(per_key)
            .enumerate()
            .filter_map(|(at, symbols)| {
                Some((self.first.checked_add(u8::try_from(at).ok()?)?, symbols))
            })
    }

    /// The key that makes this symbol, and whether Shift is needed for it.
    pub fn find(&self, symbol: u32) -> Option<(u8, bool)> {
        self.keys().find_map(|(key, symbols)| match symbols {
            [alone, ..] if *alone == symbol => Some((key, false)),
            [_, shifted, ..] if *shifted == symbol => Some((key, true)),
            _ => None,
        })
    }

    /// The symbols of one key.
    pub fn of(&self, key: u8) -> &[u32] {
        self.keys()
            .find(|(one, _)| *one == key)
            .map_or(&[], |(_, symbols)| symbols)
    }

    /// The last key that makes nothing, to lend for a letter the keyboard
    /// does not have.
    pub fn spare(&self) -> Option<u8> {
        self.keys()
            .filter(|(_, symbols)| symbols.iter().all(|symbol| *symbol == NO_SYMBOL))
            .map(|(key, _)| key)
            .last()
    }

    /// The keys that make this symbol alone, such as both Esc keys.
    pub fn all_for(&self, symbol: u32) -> Vec<u8> {
        self.keys()
            .filter(|(_, symbols)| symbols.first() == Some(&symbol))
            .map(|(key, _)| key)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Key 10 makes "a" and "A", key 11 "1" and "!", key 12 nothing, key 13 Esc.
    pub fn map() -> KeyMap {
        KeyMap {
            first: 10,
            per_key: 2,
            symbols: vec![0x61, 0x41, 0x31, 0x21, 0, 0, 0xff1b, 0],
        }
    }

    #[test]
    fn finds_a_key_and_whether_shift_is_needed() {
        let map = map();
        assert_eq!(map.find(0x61), Some((10, false)));
        assert_eq!(map.find(0x41), Some((10, true)));
        assert_eq!(map.find(0x21), Some((11, true)));
        assert_eq!(map.find(0x0995), None);
        assert_eq!(map.all_for(0xff1b), vec![13]);
        assert_eq!(map.of(11), &[0x31, 0x21]);
    }

    #[test]
    fn lends_only_a_key_that_makes_nothing() {
        assert_eq!(map().spare(), Some(12));
        let full = KeyMap {
            first: 10,
            per_key: 1,
            symbols: vec![0x61],
        };
        assert_eq!(full.spare(), None);
    }
}
