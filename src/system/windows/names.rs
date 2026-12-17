//! The real name of what is at a place, asked through UI Automation on its own
//! thread, so a slow app cannot hold up a stop.

use std::{
    sync::{OnceLock, mpsc},
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::POINT,
    System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, UIA_PaneControlTypeId,
        UIA_WindowControlTypeId,
    },
};

use super::real_pixels;
use crate::screen::Rect;

const WAIT: Duration = Duration::from_millis(100);

type Found = (Option<String>, Option<Rect>);
type Ask = (i32, i32, mpsc::Sender<Found>);

static ASK: OnceLock<mpsc::Sender<Ask>> = OnceLock::new();

/// The element's own name, or its parent's when it has none.
fn find(automation: &IUIAutomation, x: i32, y: i32) -> Option<String> {
    let name = |element: &IUIAutomationElement| {
        // SAFETY: a plain read from a live element.
        let name = String::from_utf16_lossy(&unsafe { element.CurrentName() }.ok()?);
        (!name.trim().is_empty()).then_some(name)
    };
    // SAFETY: plain calls on live COM objects.
    unsafe {
        let element = automation.ElementFromPoint(POINT { x, y }).ok()?;
        if let Some(name) = name(&element) {
            return Some(name);
        }
        let walker = automation.ControlViewWalker().ok()?;
        let parent = walker.GetParentElement(&element).ok()?;
        let kind = parent.CurrentControlType().ok()?;
        // A window's title is not the name of what was clicked.
        if kind == UIA_WindowControlTypeId || kind == UIA_PaneControlTypeId {
            return None;
        }
        name(&parent)
    }
}

/// The box around the element at a place.
fn bounds(automation: &IUIAutomation, x: i32, y: i32) -> Option<Rect> {
    // SAFETY: plain calls on live COM objects.
    let area = unsafe {
        automation
            .ElementFromPoint(POINT { x, y })
            .ok()?
            .CurrentBoundingRectangle()
            .ok()?
    };
    let area = Rect {
        x: area.left,
        y: area.top,
        width: area.right - area.left,
        height: area.bottom - area.top,
    };
    (area.width > 0 && area.height > 0).then_some(area)
}

fn start() -> mpsc::Sender<Ask> {
    let (ask, asked) = mpsc::channel::<Ask>();
    thread::spawn(move || {
        real_pixels();
        // SAFETY: COM is started on this thread before it is used on it.
        let automation: Option<IUIAutomation> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        for (x, y, answer) in asked {
            let found = automation.as_ref();
            let _ = answer.send((
                found.and_then(|a| find(a, x, y)),
                found.and_then(|a| bounds(a, x, y)),
            ));
        }
    });
    ask
}

fn ask(x: i32, y: i32) -> Option<Found> {
    let (answer, wait) = mpsc::channel();
    ASK.get_or_init(start).send((x, y, answer)).ok()?;
    wait.recv_timeout(WAIT).ok()
}

pub fn at(x: i32, y: i32) -> Option<String> {
    ask(x, y)?.0
}

pub fn area(x: i32, y: i32) -> Option<Rect> {
    ask(x, y)?.1
}
