//! One Mikuda app at a time, and a way for a second start to close it.

#[cfg(windows)]
mod windows {
    use std::sync::Arc;

    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
        UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE},
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// The running app's "close now" signal. The handle lasts as long as the
    /// process, which is what marks Mikuda as running.
    pub struct Running(usize);

    impl Running {
        /// `None` if Mikuda is running already. With `close` it is told to quit.
        pub fn claim(close: bool) -> Option<Self> {
            let name = wide("Local\\MikudaApp");
            // SAFETY: the name ends in zero and the other arguments are plain.
            unsafe {
                let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    if close {
                        SetEvent(event);
                    }
                    return None;
                }
                Some(Self(event as usize))
            }
        }

        /// Notify `quit` when another start asks this one to close.
        pub fn watch(&self, quit: Arc<tokio::sync::Notify>) {
            let event = self.0;
            std::thread::spawn(move || {
                // SAFETY: the handle is never closed.
                unsafe { WaitForSingleObject(event as _, INFINITE) };
                quit.notify_one();
            });
        }
    }

    /// Close the app's own window, an Edge window titled Mikuda.
    pub fn close_window() {
        let (class, title) = (wide("Chrome_WidgetWin_1"), wide("Mikuda"));
        // SAFETY: both strings end in zero, and a gone window is harmless.
        unsafe {
            let window = FindWindowW(class.as_ptr(), title.as_ptr());
            if !window.is_null() {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
    }
}

#[cfg(not(windows))]
mod windows {
    use std::sync::Arc;

    pub struct Running;

    impl Running {
        pub fn claim(_: bool) -> Option<Self> {
            Some(Self)
        }

        pub fn watch(&self, _: Arc<tokio::sync::Notify>) {}
    }

    pub fn close_window() {}
}

pub use windows::{Running, close_window};
