//! The windows on the taskbar, asked straight from the system: no screenshot
//! and no model. Windows only, for now. Elsewhere the list is empty.

/// What can be done to a listed window.
pub const ACTIONS: [&str; 4] = [
    "show_window",
    "minimize_window",
    "maximize_window",
    "close_window",
];

#[derive(Clone, Debug, PartialEq)]
pub struct OpenWindow {
    pub id: String,
    pub title: String,
    /// The program's file name without its ending, such as `chrome`.
    pub app: String,
    pub minimized: bool,
    /// The window in use, or the last one before Mikuda's own.
    pub front: bool,
}

#[cfg(target_os = "windows")]
pub use native::{act, list, note_front, pointer_on_own_window};

#[cfg(not(target_os = "windows"))]
pub fn note_front() {}

#[cfg(not(target_os = "windows"))]
pub fn list() -> Vec<OpenWindow> {
    Vec::new()
}

#[cfg(not(target_os = "windows"))]
pub fn act(_: &str, _: &str) -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn pointer_on_own_window() -> bool {
    false
}

#[cfg(target_os = "windows")]
mod native {
    use std::{
        path::Path,
        sync::atomic::{AtomicBool, Ordering},
    };

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, POINT},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, VK_MENU, keybd_event},
        UI::WindowsAndMessaging::{
            EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetCursorPos,
            GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
            GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
            SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow,
            SwitchToThisWindow, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WindowFromPoint,
        },
    };

    use super::{ACTIONS, OpenWindow};

    /// The title of Mikuda's own window, which is never listed.
    const OWN: &str = "Mikuda";

    fn program(window: HWND) -> String {
        let mut process = 0;
        let mut path = [0_u16; 1024];
        let mut length = path.len() as u32;
        // SAFETY: the buffers are as long as the lengths passed with them.
        unsafe {
            GetWindowThreadProcessId(window, &mut process);
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
            if handle.is_null() {
                return String::new();
            }
            let found = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut length);
            CloseHandle(handle);
            if found == 0 {
                return String::new();
            }
        }
        let path = String::from_utf16_lossy(&path[..length as usize]);
        Path::new(&path)
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Whether the window has a button on the taskbar.
    fn on_taskbar(window: HWND) -> bool {
        // SAFETY: only reads from a window handle, which may have gone.
        unsafe {
            let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            let mut cloaked = 0_u32;
            DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED as u32,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            // Cloaked windows are suspended or on another virtual desktop.
            IsWindowVisible(window) != 0
                && cloaked == 0
                && (style & WS_EX_APPWINDOW != 0
                    || (style & WS_EX_TOOLWINDOW == 0 && GetWindow(window, GW_OWNER).is_null()))
        }
    }

    unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> i32 {
        // SAFETY: `found` is the vector passed to EnumWindows below.
        let found = unsafe { &mut *(found as *mut Vec<OpenWindow>) };
        if !on_taskbar(window) {
            return 1;
        }
        let mut title = [0_u16; 512];
        // SAFETY: the buffer is as long as the length passed with it.
        let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        if title.is_empty() || title == OWN || title == "Program Manager" {
            return 1;
        }
        found.push(OpenWindow {
            id: (window as usize).to_string(),
            title,
            app: program(window),
            // SAFETY: only reads from the handle.
            minimized: unsafe { IsIconic(window) } != 0,
            front: false,
        });
        1
    }

    /// Whether the Desktop was the last thing in use.
    static ON_DESKTOP: AtomicBool = AtomicBool::new(false);

    /// Remember whether the user is on the Desktop. Mikuda's own windows and
    /// the taskbar do not count, so it is still known after typing to Mikuda.
    pub fn note_front() {
        let mut class = [0_u16; 64];
        let mut title = [0_u16; 64];
        // SAFETY: the buffers are as long as the lengths passed with them.
        let (window, class_length, title_length) = unsafe {
            let window = GetForegroundWindow();
            (
                window,
                GetClassNameW(window, class.as_mut_ptr(), class.len() as i32),
                GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32),
            )
        };
        if window.is_null() {
            return;
        }
        match String::from_utf16_lossy(&class[..class_length.max(0) as usize]).as_str() {
            "Progman" | "WorkerW" => ON_DESKTOP.store(true, Ordering::Relaxed),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {}
            _ if String::from_utf16_lossy(&title[..title_length.max(0) as usize]) == OWN => {}
            _ if program(window).to_lowercase().starts_with("mikuda") => {}
            _ => ON_DESKTOP.store(false, Ordering::Relaxed),
        }
    }

    /// Front to back.
    pub fn list() -> Vec<OpenWindow> {
        let mut found: Vec<OpenWindow> = Vec::new();
        // SAFETY: the callback runs only during this call.
        unsafe { EnumWindows(Some(collect), (&raw mut found) as LPARAM) };
        note_front();
        // On the Desktop no window is in front.
        if !ON_DESKTOP.load(Ordering::Relaxed)
            && let Some(first) = found.iter_mut().find(|window| !window.minimized)
        {
            first.front = true;
        }
        found
    }

    /// Windows lets a background program switch windows only just after input,
    /// so Alt is held for the call. It is injected, so it is not taken for the
    /// user. Returns whether the window really came to the front.
    fn bring_forward(window: HWND) -> bool {
        // SAFETY: the caller checked the handle, and Alt is always released.
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            if GetForegroundWindow() == window {
                return true;
            }
            keybd_event(VK_MENU as u8, 0, 0, 0);
            SetForegroundWindow(window);
            keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
            for attempt in 0..20 {
                if GetForegroundWindow() == window {
                    return true;
                }
                if attempt == 5 {
                    SwitchToThisWindow(window, 1);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        false
    }

    /// Do one of [`ACTIONS`] to a listed window. False if it could not.
    pub fn act(action: &str, id: &str) -> bool {
        let Ok(handle) = id.parse::<usize>() else {
            return false;
        };
        let window = handle as HWND;
        // SAFETY: the handle is checked, and a closed window is harmless.
        unsafe {
            if !ACTIONS.contains(&action) || IsWindow(window) == 0 {
                return false;
            }
            match action {
                "minimize_window" => {
                    ShowWindow(window, SW_MINIMIZE);
                }
                "maximize_window" => {
                    ShowWindow(window, SW_MAXIMIZE);
                    return bring_forward(window);
                }
                // The app may still ask about unsaved work.
                "close_window" => return PostMessageW(window, WM_CLOSE, 0, 0) != 0,
                _ => return bring_forward(window),
            }
        }
        true
    }

    /// Whether the pointer is over Mikuda, its bar or its confirm button.
    pub fn pointer_on_own_window() -> bool {
        let mut point = POINT::default();
        // SAFETY: plain queries with an owned out value.
        unsafe {
            if GetCursorPos(&mut point) == 0 {
                return false;
            }
            let window = GetAncestor(WindowFromPoint(point), GA_ROOT);
            !window.is_null() && program(window).to_lowercase().starts_with("mikuda")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_actions_on_real_windows_run() {
        assert!(!act("show_window", "not a handle"));
        assert!(!act("format_disk", "1"));
    }

    /// Prints what is on this computer's taskbar.
    #[test]
    #[ignore]
    fn live_list() {
        for window in list() {
            println!("{window:?}");
        }
    }
}
