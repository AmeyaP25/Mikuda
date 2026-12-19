//! Monitors, pictures of them, the front window and the pointer.

use std::{mem::zeroed, ptr::null_mut};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
        GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromPoint,
        ReleaseDC, SRCCOPY, SelectObject,
    },
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetWindowRect, GetWindowTextW,
            GetWindowThreadProcessId,
        },
    },
};

use super::{open_windows::program, real_pixels};
use crate::{
    screen::{Monitor, Picture, Rect},
    system::Front,
};

fn rect(r: RECT) -> Rect {
    Rect {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    }
}

unsafe extern "system" fn collect(handle: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> i32 {
    // SAFETY: `found` is the vector passed to EnumDisplayMonitors below, and
    // the structure says its own size.
    unsafe {
        let found = &mut *(found as *mut Vec<Monitor>);
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, (&raw mut info).cast()) != 0 {
            let (mut dpi, mut other) = (96, 96);
            GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
            let end = info.szDevice.iter().position(|c| *c == 0).unwrap_or(0);
            found.push(Monitor {
                id: String::from_utf16_lossy(&info.szDevice[..end]),
                area: rect(info.monitorInfo.rcMonitor),
                dpi,
            });
        }
    }
    1
}

pub fn monitors() -> Result<Vec<Monitor>, String> {
    real_pixels();
    let mut found: Vec<Monitor> = Vec::new();
    // SAFETY: the callback runs only during this call.
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            Some(collect),
            (&raw mut found) as LPARAM,
        )
    };
    // Windows can list them in another order without anything having changed.
    found.sort_by(|a, b| a.id.cmp(&b.id));
    if found.is_empty() {
        return Err("Windows shows no screen.".into());
    }
    Ok(found)
}

/// Without the taskbar.
pub fn free_area(monitor: &Monitor) -> Rect {
    real_pixels();
    let (x, y) = monitor.area.middle();
    // SAFETY: the structure says its own size.
    unsafe {
        let handle = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, (&raw mut info).cast()) == 0 {
            return monitor.area;
        }
        rect(info.monitorInfo.rcWork)
    }
}

pub fn capture(monitor: &Monitor) -> Result<Picture, String> {
    real_pixels();
    let Rect {
        x,
        y,
        width,
        height,
    } = monitor.area;
    let mut pixels = vec![0_u8; width as usize * height as usize * 4];
    // SAFETY: the bitmap is as large as the copy into it and out of it, and
    // everything made here is freed here.
    let copied = unsafe {
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative: the first row is the top one.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut copied = false;
        if !bitmap.is_null() && !bits.is_null() {
            let old = SelectObject(memory, bitmap);
            // CAPTUREBLT takes see-through windows too.
            let how = SRCCOPY | CAPTUREBLT;
            copied = BitBlt(memory, 0, 0, width, height, screen, x, y, how) != 0;
            if copied {
                std::ptr::copy_nonoverlapping(bits.cast(), pixels.as_mut_ptr(), pixels.len());
            }
            SelectObject(memory, old);
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        copied
    };
    if !copied {
        return Err("The screen could not be captured. It may be locked.".into());
    }
    // Windows leaves the "how solid" part empty.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    let mut picture = Picture {
        width,
        height,
        pixels,
        covered: Vec::new(),
    };
    // Recorders see Mikuda; its own pictures must not.
    crate::system::covers::cover(monitor, &mut picture);
    if picture.is_black() {
        return Err("The screen came out black. It may be protected or locked.".into());
    }
    Ok(picture)
}

/// `None` if it cannot be asked, which also means: higher than us.
///
/// # Safety
/// `process` must be an open process handle.
unsafe fn elevated(process: HANDLE) -> Option<bool> {
    // SAFETY: the out values are owned and their sizes are passed along.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut answer: TOKEN_ELEVATION = zeroed();
        let mut length = 0;
        let found = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut answer).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        CloseHandle(token);
        (found != 0).then_some(answer.TokenIsElevated != 0)
    }
}

/// Whether a window runs as administrator while we do not.
fn above_us(window: HWND) -> bool {
    // SAFETY: handles are checked and closed. The current process handle needs
    // no closing.
    unsafe {
        if elevated(GetCurrentProcess()) == Some(true) {
            return false;
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return true;
        }
        let answer = elevated(process);
        CloseHandle(process);
        answer != Some(false)
    }
}

pub fn front() -> Option<Front> {
    real_pixels();
    let mut title = [0_u16; 512];
    let mut area = RECT::default();
    // SAFETY: the buffers are as long as the lengths passed with them.
    let (window, length) = unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        GetWindowRect(window, &mut area);
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        (window, length.max(0) as usize)
    };
    Some(Front {
        id: (window as usize).to_string(),
        app: program(window),
        title: String::from_utf16_lossy(&title[..length]),
        area: rect(area),
        elevated: above_us(window),
    })
}

pub fn pointer() -> (i32, i32) {
    real_pixels();
    let mut point = POINT::default();
    // SAFETY: an owned out value.
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}
