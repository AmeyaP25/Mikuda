//! Mikuda's own window: a plain window that shows our page through WebView2,
//! the quick panel, and the tray icon, all on one thread of their own.
//!
//! WebView2Loader.dll is loaded only when the window opens, from beside the
//! program, so Mikuda starts without it; without it, or without the WebView2
//! runtime, the window is Edge as before.
//!
//! The pages may only go to our own server: every other address is refused,
//! new windows, downloads and permissions too. Developer tools, the browser's
//! menus and its keys are off.

use std::{
    cell::RefCell,
    ffi::c_void,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicPtr, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
    time::Duration,
};

use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, WebMessageReceivedEventHandler,
};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Dwm::DwmSetWindowAttribute,
    System::{
        LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use windows62::{
    Win32::{
        Foundation::{HWND as Hwnd, RECT as Rect62},
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree},
    },
    core::{HRESULT, Interface, PCWSTR, PWSTR},
};

use super::{real_pixels, screen, wide};
use crate::system::{Shell, Shown};

const SHOW: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const MENU_OPEN: usize = 1;
const MENU_QUICK: usize = 2;
const MENU_STOP: usize = 3;
const MENU_QUIT: usize = 4;
/// The quick panel, in points.
const QUICK: (i32, i32) = (400, 580);
/// The main window, in points.
const MAIN: (i32, i32) = (1180, 800);
/// How long WebView2 may take to start before Edge is used instead.
const START: Duration = Duration::from_secs(30);
/// Windows 11's attributes for the title bar and the corners.
const DARK_TITLE: u32 = 20;
const CORNERS: u32 = 33;
const ROUND: u32 = 2;

/// The main window, so other threads can ask it to show.
static MAIN_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

type Create = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut c_void, *mut c_void) -> HRESULT;

/// What the window thread keeps.
struct Here {
    main: HWND,
    quick: HWND,
    views: Vec<(HWND, ICoreWebView2Controller)>,
    shell: Sender<Shell>,
    icon: HICON,
    /// Sent when Explorer starts again, so the tray icon is put back.
    taskbar: u32,
}

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

/// A copy of what is needed, so no borrow is held while WebView2 runs.
fn here<T>(take: impl FnOnce(&Here) -> T) -> Option<T> {
    HERE.with(|here| here.try_borrow().ok()?.as_ref().map(take))
}

/// Where the loader must be: beside the program.
fn loader() -> Option<PathBuf> {
    let file = std::env::current_exe()
        .ok()?
        .parent()?
        .join("WebView2Loader.dll");
    file.is_file().then_some(file)
}

/// Start the window. Ok once both pages are loading.
pub fn start(first: &str, quick: &str, shell: Sender<Shell>, data: PathBuf) -> Result<(), String> {
    let loader = loader().ok_or("WebView2Loader.dll is not beside the program.")?;
    let (first, quick) = (first.to_owned(), quick.to_owned());
    let (tell, told) = channel();
    thread::spawn(move || {
        let started = run_start(&loader, &data, &first, &quick, shell);
        let worked = started.is_ok();
        // Nobody waits any more: it took too long, and Edge is used.
        if tell.send(started).is_err() || !worked {
            end();
            return;
        }
        pump();
    });
    told.recv_timeout(START)
        .unwrap_or_else(|_| Err("WebView2 took too long to start.".into()))
}

/// Ask the Mikuda that runs in another process to show its window.
pub fn show_running() -> bool {
    // SAFETY: a zero-ended class name. This process was just started by the
    // user, so it may hand on the right to come to the front.
    unsafe {
        let other = FindWindowW(wide("MikudaWindow").as_ptr(), std::ptr::null());
        if other.is_null() {
            return false;
        }
        AllowSetForegroundWindow(ASFW_ANY);
        PostMessageW(other, SHOW, 2, 0) != 0
    }
}

/// Show a window, or end them all. From any thread.
pub fn show(which: Shown) {
    let main = MAIN_WINDOW.load(Ordering::Acquire);
    if main.is_null() {
        return;
    }
    let which = match which {
        Shown::Quick => 0,
        Shown::Gone => 1,
    };
    // SAFETY: posting to a window that may be gone only fails.
    unsafe { PostMessageW(main, SHOW, which, 0) };
}

fn pump() {
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: the usual message loop of this thread.
    unsafe {
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn run_start(
    loader: &Path,
    data: &Path,
    first: &str,
    quick: &str,
    shell: Sender<Shell>,
) -> Result<(), String> {
    real_pixels();
    // SAFETY: this thread's own COM, as WebView2 needs.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|_| "COM did not start for the window.")?;
    let create = load(loader)?;
    let origin = first.splitn(4, '/').take(3).collect::<Vec<_>>().join("/") + "/";
    let (main, quick_window, icon) = windows()?;
    HERE.with(|here| {
        *here.borrow_mut() = Some(Here {
            main,
            quick: quick_window,
            views: Vec::new(),
            shell,
            icon,
            // SAFETY: a constant name.
            taskbar: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        })
    });
    MAIN_WINDOW.store(main, Ordering::Release);
    tray(true);
    let environment = environment(create, data)?;
    for (window, address) in [(main, first), (quick_window, quick)] {
        let view = view(&environment, window, &origin)?;
        // SAFETY: a valid controller of this thread.
        unsafe {
            let page = view.CoreWebView2().map_err(|_| "WebView2 has no page.")?;
            page.Navigate(PCWSTR(wide(address).as_ptr()))
                .map_err(|_| "WebView2 did not open the page.")?;
        }
        HERE.with(|here| {
            if let Some(here) = &mut *here.borrow_mut() {
                here.views.push((window, view));
            }
        });
        fit(window);
    }
    // SAFETY: our own window.
    unsafe {
        ShowWindow(main, SW_SHOW);
        SetForegroundWindow(main);
    }
    Ok(())
}

/// The loader's one function, from the file beside the program.
fn load(loader: &Path) -> Result<Create, String> {
    let name: Vec<u16> = loader
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: a full path, so no other file of that name is loaded.
    let library = unsafe { LoadLibraryW(name.as_ptr()) };
    if library.is_null() {
        return Err("WebView2Loader.dll did not load.".into());
    }
    // SAFETY: the name is a valid C string.
    let found = unsafe {
        GetProcAddress(
            library,
            c"CreateCoreWebView2EnvironmentWithOptions".as_ptr().cast(),
        )
    };
    let found = found.ok_or("WebView2Loader.dll is not the one I know.")?;
    // SAFETY: the loader's documented signature.
    Ok(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(found) })
}

fn environment(create: Create, data: &Path) -> Result<ICoreWebView2Environment, String> {
    let folder = wide(&data.to_string_lossy());
    let (tx, rx) = channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: the handler lives until it is called.
            unsafe {
                create(
                    PCWSTR::null(),
                    PCWSTR(folder.as_ptr()),
                    null_mut(),
                    handler.as_raw(),
                )
            }
            .ok()
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |done, environment| {
            done?;
            let _ = tx.send(environment);
            Ok(())
        }),
    )
    .map_err(|_| "The WebView2 runtime is not installed or did not start.")?;
    rx.recv()
        .ok()
        .flatten()
        .ok_or_else(|| "The WebView2 runtime did not start.".into())
}

/// A page inside one window, with every way out shut.
fn view(
    environment: &ICoreWebView2Environment,
    window: HWND,
    origin: &str,
) -> Result<ICoreWebView2Controller, String> {
    let environment = environment.clone();
    let (tx, rx) = channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: our own window, alive on this thread.
            unsafe { environment.CreateCoreWebView2Controller(Hwnd(window), &handler) }
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |done, controller| {
            done?;
            let _ = tx.send(controller);
            Ok(())
        }),
    )
    .map_err(|_| "WebView2 could not make the page.")?;
    let controller = rx
        .recv()
        .ok()
        .flatten()
        .ok_or("WebView2 could not make the page.")?;
    // SAFETY: a valid controller of this thread.
    unsafe { shut(&controller, origin) }.map_err(|_| "WebView2 refused its settings.")?;
    Ok(controller)
}

/// Settings and guards for one page.
unsafe fn shut(controller: &ICoreWebView2Controller, origin: &str) -> windows62::core::Result<()> {
    unsafe {
        if let Ok(second) = controller.cast::<ICoreWebView2Controller2>() {
            let (r, g, b) = if dark() {
                (0x18, 0x18, 0x1a)
            } else {
                (0xf6, 0xf5, 0xf2)
            };
            let _ = second.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: r,
                G: g,
                B: b,
            });
        }
        let page = controller.CoreWebView2()?;
        let settings = page.Settings()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(true)?;
        if let Ok(more) = settings.cast::<ICoreWebView2Settings3>() {
            more.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(more) = settings.cast::<ICoreWebView2Settings4>() {
            more.SetIsPasswordAutosaveEnabled(false)?;
            more.SetIsGeneralAutofillEnabled(false)?;
        }
        if let Ok(more) = settings.cast::<ICoreWebView2Settings6>() {
            more.SetIsSwipeNavigationEnabled(false)?;
        }
        let mut token = 0i64;
        let ours = origin.to_owned();
        page.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    let allowed = args.Uri(&mut uri).is_ok() && {
                        let text = uri.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(uri.0 as *const c_void));
                        text.starts_with(&ours)
                    };
                    if !allowed {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        page.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        page.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        if let Ok(more) = page.cast::<ICoreWebView2_4>() {
            more.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        let ours = origin.to_owned();
        page.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut source = PWSTR::null();
                let mut text = PWSTR::null();
                let from = if args.Source(&mut source).is_ok() {
                    let from = source.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(source.0 as *const c_void));
                    from
                } else {
                    String::new()
                };
                let said = if args.TryGetWebMessageAsString(&mut text).is_ok() {
                    let said = text.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(text.0 as *const c_void));
                    said
                } else {
                    String::new()
                };
                // Only our own page, and only these few words.
                if from.starts_with(&ours) {
                    heard(&said);
                }
                Ok(())
            })),
            &mut token,
        )?;
        controller.SetIsVisible(true)?;
    }
    Ok(())
}

/// A word from our page: window things only, never work.
fn heard(said: &str) {
    match said {
        "theme dark" => title(true),
        "theme light" => title(false),
        "open" => show_main(),
        "hide quick" => {
            if let Some(quick) = here(|here| here.quick) {
                // SAFETY: our own window.
                unsafe { ShowWindow(quick, SW_HIDE) };
            }
        }
        _ => {}
    }
}

/// Whether Windows shows apps dark.
fn dark() -> bool {
    let mut value = 1u32;
    let mut size = 4u32;
    // SAFETY: a DWORD read into a DWORD.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    read == 0 && value == 0
}

/// The title bar dark or light, like the page.
fn title(dark: bool) {
    if let Some(main) = here(|here| here.main) {
        let on: i32 = dark.into();
        // SAFETY: an int for an int attribute of our window.
        unsafe { DwmSetWindowAttribute(main, DARK_TITLE, (&raw const on).cast(), 4) };
    }
}

fn instance() -> HINSTANCE {
    // SAFETY: this program's own module.
    unsafe { GetModuleHandleW(null()) }
}

/// Load the blue character directly so it is available even without windres.
fn character_icon(size: i32) -> Option<HICON> {
    let ico = include_bytes!("../../../assets/mikuda.ico");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let entry = ico.get(6..6 + 16 * count)?.chunks_exact(16).min_by_key(|entry| {
        let width = if entry[0] == 0 { 256 } else { i32::from(entry[0]) };
        (width.abs_diff(size), width < size)
    })?;
    let length = u32::from_le_bytes(entry[8..12].try_into().ok()?);
    let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
    let data = ico.get(offset..offset.checked_add(length as usize)?)?;
    let mut aligned = vec![0u32; data.len().div_ceil(4)];
    let buffer = aligned.as_mut_ptr().cast::<u8>();
    // SAFETY: the aligned buffer has room for the whole resource and lives through the call.
    let icon = unsafe {
        std::ptr::copy_nonoverlapping(data.as_ptr(), buffer, data.len());
        CreateIconFromResourceEx(buffer, length, 1, 0x0003_0000, size, size, 0)
    };
    (!icon.is_null()).then_some(icon)
}

/// Both windows, hidden, and the small icon shared by the windows and tray.
fn windows() -> Result<(HWND, HWND, HICON), String> {
    let instance = instance();
    // SAFETY: GetSystemMetrics requires no handles or pointers.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    // SAFETY: resource 1 is the icon windres puts in if available.
    let icon = character_icon(32).unwrap_or_else(|| unsafe {
        LoadImageW(instance, 1 as _, IMAGE_ICON, 32, 32, 0)
    });
    let small = character_icon(size).unwrap_or(icon);
    let (main_class, quick_class) = (wide("MikudaWindow"), wide("MikudaQuick"));
    for (class, background) in [(&main_class, 0), (&quick_class, 0)] {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: icon,
            hIconSm: small,
            // SAFETY: a system cursor.
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            lpszClassName: class.as_ptr(),
            hbrBackground: background as _,
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: a filled class; a second register of the same only fails.
        unsafe { RegisterClassExW(&class) };
    }
    let monitors = screen::monitors().unwrap_or_default();
    // On the second monitor if there is one. The main one starts at 0, 0.
    let place = monitors
        .iter()
        .find(|monitor| !monitor.area.contains(0, 0))
        .or_else(|| monitors.iter().find(|monitor| monitor.area.contains(0, 0)));
    let (x, y, width, height) = match place {
        Some(monitor) => {
            let scale = monitor.dpi as f32 / 96.0;
            let width = ((MAIN.0 as f32 * scale) as i32).min(monitor.area.width - 40);
            let height = ((MAIN.1 as f32 * scale) as i32).min(monitor.area.height - 80);
            (
                monitor.area.x + (monitor.area.width - width) / 2,
                monitor.area.y + (monitor.area.height - height) / 2,
                width,
                height,
            )
        }
        None => (CW_USEDEFAULT, CW_USEDEFAULT, MAIN.0, MAIN.1),
    };
    // SAFETY: our registered class.
    let main = unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            main_class.as_ptr(),
            wide("Glimpse").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    // SAFETY: the same.
    let quick = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            quick_class.as_ptr(),
            wide("Glimpse quick panel").as_ptr(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            QUICK.0,
            QUICK.1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if main.is_null() || quick.is_null() {
        return Err("The window could not be made.".into());
    }
    let round = ROUND;
    // SAFETY: an int for an int attribute of our window.
    unsafe { DwmSetWindowAttribute(quick, CORNERS, (&raw const round).cast(), 4) };
    let on: i32 = dark().into();
    // SAFETY: the same.
    unsafe { DwmSetWindowAttribute(main, DARK_TITLE, (&raw const on).cast(), 4) };
    Ok((main, quick, small))
}

/// Put the tray icon in, or take it out.
fn tray(add: bool) {
    let Some((main, icon)) = here(|here| (here.main, here.icon)) else {
        return;
    };
    // SAFETY: a plain struct, zeroed then filled.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = main;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = TRAY;
    data.hIcon = icon;
    for (to, from) in data.szTip.iter_mut().zip("Glimpse".encode_utf16()) {
        *to = from;
    }
    // SAFETY: a filled struct for our window.
    unsafe { Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &data) };
}

/// The page fills its window.
fn fit(window: HWND) {
    let Some(view) = here(|here| {
        here.views
            .iter()
            .find(|(of, _)| *of == window)
            .map(|(_, view)| view.clone())
    })
    .flatten() else {
        return;
    };
    let mut area: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: our own window.
    unsafe { GetClientRect(window, &mut area) };
    let bounds = Rect62 {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    };
    // SAFETY: a valid controller of this thread.
    unsafe {
        let _ = view.SetBounds(bounds);
        let _ = view.NotifyParentWindowPositionChanged();
    }
}

fn focus(window: HWND) {
    let view = here(|here| {
        here.views
            .iter()
            .find(|(of, _)| *of == window)
            .map(|(_, view)| view.clone())
    })
    .flatten();
    if let Some(view) = view {
        // SAFETY: a valid controller of this thread.
        let _ = unsafe { view.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
}

fn show_main() {
    let Some((main, quick)) = here(|here| (here.main, here.quick)) else {
        return;
    };
    // SAFETY: our own windows.
    unsafe {
        ShowWindow(quick, SW_HIDE);
        if IsIconic(main) != 0 {
            ShowWindow(main, SW_RESTORE);
        } else {
            ShowWindow(main, SW_SHOW);
        }
        SetForegroundWindow(main);
    }
    focus(main);
}

/// The quick panel above the tray, on the main monitor; again hides it.
fn toggle_quick() {
    let Some(quick) = here(|here| here.quick) else {
        return;
    };
    // SAFETY: our own window.
    if unsafe { IsWindowVisible(quick) } != 0 {
        unsafe { ShowWindow(quick, SW_HIDE) };
        return;
    }
    let mut work: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: the work area into a RECT.
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) };
    let scale = unsafe { GetDpiForWindow(quick) }.max(96) as f32 / 96.0;
    let (width, height) = (
        (QUICK.0 as f32 * scale) as i32,
        ((QUICK.1 as f32 * scale) as i32).min(work.bottom - work.top - 24),
    );
    let gap = (12.0 * scale) as i32;
    // SAFETY: our own window.
    unsafe {
        SetWindowPos(
            quick,
            HWND_TOPMOST,
            work.right - width - gap,
            work.bottom - height - gap,
            width,
            height,
            SWP_SHOWWINDOW,
        );
        SetForegroundWindow(quick);
    }
    fit(quick);
    focus(quick);
}

fn menu(main: HWND) {
    // SAFETY: a menu of our own, shown and destroyed here.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (id, name) in [
            (MENU_OPEN, "Open Glimpse"),
            (MENU_QUICK, "Quick panel"),
            (MENU_STOP, "Stop"),
            (MENU_QUIT, "Quit Glimpse"),
        ] {
            if id == MENU_QUIT {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, id, wide(name).as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // The menu goes when clicked beside.
        SetForegroundWindow(main);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            at.x,
            at.y,
            0,
            main,
            null(),
        );
        DestroyMenu(menu);
        chosen_item(chosen as usize);
    }
}

fn chosen_item(item: usize) {
    match item {
        MENU_OPEN => show_main(),
        MENU_QUICK => toggle_quick(),
        MENU_STOP => tell(Shell::Stop),
        MENU_QUIT => tell(Shell::Quit),
        _ => {}
    }
}

fn tell(what: Shell) {
    if let Some(shell) = here(|here| here.shell.clone()) {
        let _ = shell.send(what);
    }
}

/// The windows and the tray icon go, and the thread ends.
fn end() {
    tray(false);
    MAIN_WINDOW.store(null_mut(), Ordering::Release);
    let taken = HERE.with(|here| here.borrow_mut().take());
    if let Some(here) = taken {
        for (_, view) in &here.views {
            // SAFETY: valid controllers of this thread.
            let _ = unsafe { view.Close() };
        }
        // SAFETY: our own windows.
        unsafe {
            DestroyWindow(here.quick);
            DestroyWindow(here.main);
        }
    }
    // SAFETY: ends this thread's loop.
    unsafe { PostQuitMessage(0) };
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let (main, quick, taskbar) =
        here(|here| (here.main, here.quick, here.taskbar)).unwrap_or((null_mut(), null_mut(), 0));
    match message {
        WM_SIZE => {
            fit(window);
            return 0;
        }
        WM_MOVE => fit(window),
        WM_SETFOCUS => focus(window),
        WM_DPICHANGED if window == main => {
            // SAFETY: Windows gives the new place.
            let place = unsafe { &*(lparam as *const RECT) };
            unsafe {
                SetWindowPos(
                    window,
                    null_mut(),
                    place.left,
                    place.top,
                    place.right - place.left,
                    place.bottom - place.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            return 0;
        }
        // The quick panel goes when the user looks elsewhere.
        WM_ACTIVATE if window == quick && (wparam & 0xffff) as u32 == WA_INACTIVE => {
            unsafe { ShowWindow(quick, SW_HIDE) };
        }
        // Closing hides it: Mikuda stays in the tray.
        WM_CLOSE if window == main || window == quick => {
            unsafe { ShowWindow(window, SW_HIDE) };
            return 0;
        }
        SHOW if window == main => {
            match wparam {
                0 => toggle_quick(),
                2 => show_main(),
                _ => end(),
            }
            return 0;
        }
        TRAY if window == main => {
            match (lparam & 0xffff) as u32 {
                WM_LBUTTONUP => toggle_quick(),
                WM_LBUTTONDBLCLK => show_main(),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(main),
                _ => {}
            }
            return 0;
        }
        _ if message == taskbar && taskbar != 0 => tray(true),
        _ => {}
    }
    // SAFETY: the default for everything else.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
#[test]
fn blue_character_loads_at_windows_icon_sizes() {
    for size in [16, 20, 24, 32] {
        let icon = character_icon(size).expect("bundled blue character");
        // SAFETY: this test owns the icon returned by character_icon.
        assert_ne!(unsafe { DestroyIcon(icon) }, 0);
    }
}
