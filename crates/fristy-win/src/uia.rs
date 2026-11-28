//! Locate elements of the Windows taskbar with UI Automation (a public,
//! read-only accessibility API — nothing is injected or modified). Used to
//! place the FRISTY Start button and clock overlays exactly over the native
//! ones. Identifiers differ between builds, so several are tried.

use windows::core::BSTR;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

fn automation() -> Option<IUIAutomation> {
    crate::wallpaper::ensure_com();
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() }
}

fn find_by(a: &IUIAutomation, root: &IUIAutomationElement, prop: UIA_PROPERTY_ID, value: &str) -> Option<RECT> {
    unsafe {
        let cond = a.CreatePropertyCondition(prop, &VARIANT::from(BSTR::from(value))).ok()?;
        let el = root.FindFirst(TreeScope_Descendants, &cond).ok()?;
        let r = el.CurrentBoundingRectangle().ok()?;
        (r.right > r.left && r.bottom > r.top).then_some(r)
    }
}

fn taskbar_root(a: &IUIAutomation) -> Option<IUIAutomationElement> {
    let h = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Shell_TrayWnd"), windows::core::PCWSTR::null()).ok()? };
    unsafe { a.ElementFromHandle(h).ok() }
}

/// Bounding rectangle (physical px) of the Windows Start button.
pub fn start_button_rect() -> Option<RECT> {
    let a = automation()?;
    let root = taskbar_root(&a)?;
    find_by(&a, &root, UIA_AutomationIdPropertyId, "StartButton").or_else(|| find_by(&a, &root, UIA_NamePropertyId, "Start"))
}

/// Bounding rectangle of the taskbar clock / date area.
pub fn clock_rect() -> Option<RECT> {
    let a = automation()?;
    let root = taskbar_root(&a)?;
    // 22H2+: "SystemTrayIcon" with a clock name; 21H2: TrayClockWClass
    find_by(&a, &root, UIA_ClassNamePropertyId, "TrayClockWClass")
        .or_else(|| find_by(&a, &root, UIA_AutomationIdPropertyId, "SystemTrayIcon"))
        .or_else(|| find_by(&a, &root, UIA_AutomationIdPropertyId, "ClockButton"))
}

/// One element of the Windows taskbar's UI Automation tree.
#[derive(Debug, Clone, serde::Serialize)]
pub struct UiNode {
    pub depth: usize,
    pub name: String,
    pub automation_id: String,
    pub class: String,
    pub control_type: i32,
    pub rect: (i32, i32, i32, i32),
}

/// Walk the UIA tree under a top-level window class (diagnostics / locating
/// tray icons). Read-only.
pub fn dump(window_class: &str, max: usize) -> Vec<UiNode> {
    let mut out = Vec::new();
    let Some(a) = automation() else { return out };
    let Ok(h) = (unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(&windows::core::HSTRING::from(window_class), windows::core::PCWSTR::null()) }) else { return out };
    let Ok(root) = (unsafe { a.ElementFromHandle(h) }) else { return out };
    let Ok(walker) = (unsafe { a.ControlViewWalker() }) else { return out };
    fn rec(w: &IUIAutomationTreeWalker, el: &IUIAutomationElement, depth: usize, out: &mut Vec<UiNode>, max: usize) {
        if out.len() >= max || depth > 12 {
            return;
        }
        unsafe {
            let r = el.CurrentBoundingRectangle().unwrap_or_default();
            out.push(UiNode {
                depth,
                name: el.CurrentName().map(|b| b.to_string()).unwrap_or_default(),
                automation_id: el.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default(),
                class: el.CurrentClassName().map(|b| b.to_string()).unwrap_or_default(),
                control_type: el.CurrentControlType().map(|c| c.0).unwrap_or(0),
                rect: (r.left, r.top, r.right, r.bottom),
            });
            let mut c = w.GetFirstChildElement(el).ok();
            while let Some(ch) = c {
                rec(w, &ch, depth + 1, out, max);
                c = w.GetNextSiblingElement(&ch).ok();
            }
        }
    }
    rec(&walker, &root, 0, &mut out, max);
    out
}
