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
