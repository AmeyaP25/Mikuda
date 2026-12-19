//! Which kind of desktop runs: X11 or Wayland. Modern desktops often run X11
//! beside Wayland, and old settings can name one that is gone, so the
//! sockets are looked at. Nothing connects here: connecting to an X11 server
//! and leaving again can make it restart.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    X11,
    /// Mikuda can talk, but cannot see or act yet.
    Wayland,
    /// No desktop at all, such as over SSH. Talking still works.
    None,
}

/// Wayland wins whenever it runs, even with X11 beside it: through X11 only
/// the older apps can be seen, and the user's hand over the others could not
/// be, so Mikuda must not act. There is no setting that chooses X11 then.
pub fn which(env: &dyn Fn(&str) -> Option<String>, exists: &dyn Fn(&Path) -> bool) -> Desktop {
    let x11 = x11_socket(env).is_some_and(|socket| exists(&socket));
    let wayland = wayland_socket(env).is_some_and(|socket| exists(&socket))
        || env("XDG_SESSION_TYPE").is_some_and(|kind| kind.trim().eq_ignore_ascii_case("wayland"));
    if wayland {
        Desktop::Wayland
    } else if x11 {
        Desktop::X11
    } else {
        Desktop::None
    }
}

/// The desktop this Mikuda runs on. Asked once.
pub fn current() -> Desktop {
    static FOUND: std::sync::OnceLock<Desktop> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        // A server may listen only on a hidden ("abstract") socket of the
        // same name, listed with an "@" in front.
        let hidden = std::fs::read_to_string("/proc/net/unix").unwrap_or_default();
        which(&|name| std::env::var(name).ok(), &|path| {
            std::fs::symlink_metadata(path).is_ok()
                || hidden
                    .lines()
                    .any(|line| line.ends_with(&format!(" @{}", path.display())))
        })
    })
}

/// `:0` or `:1.0` is `/tmp/.X11-unix/X0` or `X1`. A display on another
/// computer has no socket here, and counts as one found.
fn x11_socket(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let display = env("DISPLAY")?;
    let display = display.trim();
    let (host, rest) = display.split_once(':')?;
    let number: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if number.is_empty() {
        return None;
    }
    if !host.is_empty() && host != "unix" {
        return Some(PathBuf::from("/"));
    }
    Some(PathBuf::from(format!("/tmp/.X11-unix/X{number}")))
}

fn wayland_socket(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let name = env("WAYLAND_DISPLAY").filter(|name| !name.trim().is_empty())?;
    let name = PathBuf::from(name.trim());
    if name.is_absolute() {
        return Some(name);
    }
    Some(PathBuf::from(env("XDG_RUNTIME_DIR")?).join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(vars: &[(&str, &str)], sockets: &[&str]) -> Desktop {
        let env = |name: &str| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        };
        let exists = |path: &Path| sockets.iter().any(|one| Path::new(one) == path);
        which(&env, &exists)
    }

    #[test]
    fn x11_alone_is_x11() {
        assert_eq!(
            found(&[("DISPLAY", ":0")], &["/tmp/.X11-unix/X0"]),
            Desktop::X11
        );
        assert_eq!(
            found(&[("DISPLAY", ":1.0")], &["/tmp/.X11-unix/X1"]),
            Desktop::X11
        );
    }

    #[test]
    fn wayland_wins_over_its_x11_for_old_apps() {
        let vars = [
            ("DISPLAY", ":0"),
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ];
        let sockets = ["/tmp/.X11-unix/X0", "/run/user/1000/wayland-0"];
        assert_eq!(found(&vars, &sockets), Desktop::Wayland);
    }

    #[test]
    fn a_setting_that_names_a_gone_desktop_is_not_believed() {
        let vars = [
            ("DISPLAY", ":0"),
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ];
        // The Wayland socket is gone.
        assert_eq!(found(&vars, &["/tmp/.X11-unix/X0"]), Desktop::X11);
        // The X11 one is gone.
        assert_eq!(found(&[("DISPLAY", ":3")], &[]), Desktop::None);
    }

    #[test]
    fn x11_is_never_chosen_while_wayland_runs() {
        let vars = [("DISPLAY", ":0"), ("XDG_SESSION_TYPE", "wayland")];
        assert_eq!(found(&vars, &["/tmp/.X11-unix/X0"]), Desktop::Wayland);
        let vars = [
            ("DISPLAY", ":0"),
            ("MIKUDA_DESKTOP", "x11"),
            ("WAYLAND_DISPLAY", "/run/w"),
        ];
        assert_eq!(
            found(&vars, &["/tmp/.X11-unix/X0", "/run/w"]),
            Desktop::Wayland
        );
    }

    #[test]
    fn nothing_at_all() {
        assert_eq!(found(&[], &[]), Desktop::None);
        assert_eq!(found(&[("DISPLAY", "nonsense")], &[]), Desktop::None);
    }
}
