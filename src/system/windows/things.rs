//! What is in a window, as text: buttons, links, fields and the like, with
//! their names and places. Asked through UI Automation in one call, on its own
//! thread, so a slow app cannot hold anything up.

use std::{
    sync::{OnceLock, mpsc},
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::HWND,
    System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    UI::Accessibility::{
        AutomationElementMode_None, CUIAutomation, IUIAutomation, IUIAutomationElement,
        IUIAutomationValuePattern, TreeScope_Descendants, UIA_AcceleratorKeyPropertyId,
        UIA_BoundingRectanglePropertyId, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
        UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
        UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_IsOffscreenPropertyId,
        UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_NamePropertyId,
        UIA_RadioButtonControlTypeId, UIA_SliderControlTypeId, UIA_SplitButtonControlTypeId,
        UIA_TabItemControlTypeId, UIA_TextControlTypeId, UIA_TreeItemControlTypeId,
        UIA_ValuePatternId, UIA_ValueValuePropertyId,
    },
};

use super::real_pixels;
use crate::{screen::Rect, system::Thing};

/// Longer than one name, as a whole window has many. Pages can be slow.
const WAIT: Duration = Duration::from_millis(700);
/// More than this is noise for a model, and slow to send.
const AT_MOST: usize = 400;

type Ask = (usize, mpsc::Sender<Vec<Thing>>);

static ASK: OnceLock<mpsc::Sender<Ask>> = OnceLock::new();

/// The kinds worth naming to a model, in its words.
fn kind(id: i32) -> Option<&'static str> {
    let kinds = [
        (UIA_ButtonControlTypeId, "button"),
        (UIA_SplitButtonControlTypeId, "button"),
        (UIA_HyperlinkControlTypeId, "link"),
        (UIA_EditControlTypeId, "field"),
        (UIA_ComboBoxControlTypeId, "choice"),
        (UIA_CheckBoxControlTypeId, "check box"),
        (UIA_RadioButtonControlTypeId, "option"),
        (UIA_MenuItemControlTypeId, "menu item"),
        (UIA_TabItemControlTypeId, "tab"),
        (UIA_ListItemControlTypeId, "list item"),
        (UIA_TreeItemControlTypeId, "tree item"),
        (UIA_DataItemControlTypeId, "cell"),
        (UIA_SliderControlTypeId, "slider"),
        (UIA_TextControlTypeId, "text"),
    ];
    kinds
        .iter()
        .find(|(kind, _)| kind.0 == id)
        .map(|(_, word)| *word)
}

/// Where a link goes, or the page a browser shows. Never what is in any other
/// field: that may be private.
fn address(element: &IUIAutomationElement, kind: &str, name: &str) -> Option<String> {
    let bar = kind == "field" && name.to_lowercase().contains("address");
    if kind != "link" && !bar {
        return None;
    }
    // SAFETY: plain reads of cached values.
    let value = unsafe {
        element
            .GetCachedPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .ok()?
            .CachedValue()
            .ok()?
    };
    let value = String::from_utf16_lossy(&value).trim().to_string();
    (!value.is_empty()).then_some(value)
}

fn list(automation: &IUIAutomation, window: usize) -> Option<Vec<Thing>> {
    // SAFETY: plain calls on live COM objects; the window id came from
    // Windows and is only read.
    unsafe {
        let root = automation.ElementFromHandle(HWND(window as *mut _)).ok()?;
        let cache = automation.CreateCacheRequest().ok()?;
        for property in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_ValueValuePropertyId,
            UIA_AcceleratorKeyPropertyId,
        ] {
            cache.AddProperty(property).ok()?;
        }
        cache.AddPattern(UIA_ValuePatternId).ok()?;
        // Only the values, not live links back into the app: faster.
        cache
            .SetAutomationElementMode(AutomationElementMode_None)
            .ok()?;
        let condition = automation.ControlViewCondition().ok()?;
        let found = root
            .FindAllBuildCache(TreeScope_Descendants, &condition, &cache)
            .ok()?;
        let mut things = Vec::new();
        for i in 0..found.Length().ok()? {
            if things.len() >= AT_MOST {
                break;
            }
            let Ok(element) = found.GetElement(i) else {
                continue;
            };
            if element
                .CachedIsOffscreen()
                .is_ok_and(|hidden| hidden.as_bool())
            {
                continue;
            }
            let Some(kind) = element.CachedControlType().ok().and_then(|id| kind(id.0)) else {
                continue;
            };
            let name = element
                .CachedName()
                .map(|name| String::from_utf16_lossy(&name))
                .unwrap_or_default();
            let Ok(area) = element.CachedBoundingRectangle() else {
                continue;
            };
            let address = address(&element, kind, &name);
            let keys = element
                .CachedAcceleratorKey()
                .map(|keys| String::from_utf16_lossy(&keys).trim().to_string())
                .ok()
                .filter(|keys| !keys.is_empty());
            things.push(Thing {
                kind,
                name,
                address,
                keys,
                area: Rect {
                    x: area.left,
                    y: area.top,
                    width: area.right - area.left,
                    height: area.bottom - area.top,
                },
            });
        }
        Some(things)
    }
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
        for (window, answer) in asked {
            let things = automation
                .as_ref()
                .and_then(|automation| list(automation, window))
                .unwrap_or_default();
            let _ = answer.send(things);
        }
    });
    ask
}

/// `None` if the window is not known, or answers too slowly.
pub fn in_window(id: &str) -> Option<Vec<Thing>> {
    let window: usize = id.parse().ok().filter(|&window| window != 0)?;
    let (answer, wait) = mpsc::channel();
    ASK.get_or_init(start).send((window, answer)).ok()?;
    wait.recv_timeout(WAIT).ok()
}
