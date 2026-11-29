//! Notification area (system tray) for the FRISTY taskbar.
//!
//! Read-only sources: the Windows taskbar's UI Automation tree (verified on
//! build 26100: tray icons are `SystemTray.NormalButton` with AutomationId
//! `NotifyItemIcon`; the "Show hidden icons" chevron is a
//! `SystemTray.NormalButton` with AutomationId `SystemTrayIcon`) and
//! `HKCU\Control Panel\NotifyIconSettings` (Windows 11: owning executable and
//! whether the icon is pinned to the taskbar).
//!
//! Actions use UI Automation's Invoke pattern on the real Windows buttons,
//! so apps receive exactly the click Windows would send. Opening the
//! chevron shows Windows' own overflow panel (real icons, real right-click
//! menus). Nothing is injected into Explorer.

use crate::registry;
use fristy_core::plan::RegData;
use serde::Serialize;
use windows::core::BSTR;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

#[derive(Debug, Clone, Serialize)]
pub struct TrayItem {
    /// Tooltip / accessible name (what Windows shows on hover)
    pub name: String,
    pub exe_path: Option<String>,
    /// Pinned to the taskbar (shown next to the clock) vs. in the overflow.
    pub promoted: bool,
}

fn automation() -> Option<IUIAutomation> {
    crate::wallpaper::ensure_com();
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() }
}

fn tray_root(a: &IUIAutomation) -> Option<IUIAutomationElement> {
    let h = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Shell_TrayWnd"), windows::core::PCWSTR::null()).ok()? };
    unsafe { a.ElementFromHandle(h).ok() }
}

fn find_all(a: &IUIAutomation, root: &IUIAutomationElement, id: &str) -> Vec<IUIAutomationElement> {
    let mut v = Vec::new();
    unsafe {
        let Ok(cond) = a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))) else { return v };
        if let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond) {
            for i in 0..arr.Length().unwrap_or(0) {
                if let Ok(e) = arr.GetElement(i) {
                    v.push(e);
                }
            }
        }
    }
    v
}

fn name_of(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentName().map(|b| b.to_string()).unwrap_or_default() }
}

fn class_of(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentClassName().map(|b| b.to_string()).unwrap_or_default() }
}

/// Expand `{KNOWNFOLDERID}\rest` paths stored by Windows.
fn expand_known(p: &str) -> String {
    if let Some(rest) = p.strip_prefix('{') {
        if let Some((guid, tail)) = rest.split_once('}') {
            if let Ok(g) = windows::core::GUID::try_from(guid) {
                if let Some(base) = crate::apps::known_folder(&g) {
                    return format!("{base}{tail}");
                }
            }
        }
    }
    p.to_string()
}

struct RegIcon {
    exe: String,
    tooltip: String,
    promoted: bool,
}

fn registry_icons() -> Vec<RegIcon> {
    const K: &str = r"Control Panel\NotifyIconSettings";
    let mut out = Vec::new();
    for sub in registry::list_subkeys_hkcu(K).unwrap_or_default() {
        let key = format!(r"{K}\{sub}");
        let s = |n: &str| match registry::read_hkcu(&key, n) {
            Ok(Some(RegData::String(v))) => Some(v),
            _ => None,
        };
        let Some(exe) = s("ExecutablePath") else { continue };
        let promoted = matches!(registry::read_hkcu(&key, "IsPromoted"), Ok(Some(RegData::Dword(1))));
        out.push(RegIcon { exe: expand_known(&exe), tooltip: s("InitialTooltip").unwrap_or_default(), promoted });
    }
    out
}

/// Icons currently in the notification area, with owning executables when
/// Windows records them.
pub fn items() -> Vec<TrayItem> {
    let Some(a) = automation() else { return vec![] };
    let Some(root) = tray_root(&a) else { return vec![] };
    let reg = registry_icons();
    let running: Vec<String> = crate::windows_list::list_windows().into_iter().filter_map(|w| w.exe_path).map(|p| p.to_lowercase()).collect();
    let mut out: Vec<TrayItem> = find_all(&a, &root, "NotifyItemIcon")
        .iter()
        .map(|e| {
            let name = name_of(e);
            let first = name.lines().next().unwrap_or("").to_lowercase();
            let exe = reg
                .iter()
                .find(|r| !r.tooltip.is_empty() && (first.contains(&r.tooltip.to_lowercase()) || r.tooltip.to_lowercase().contains(&first)))
                .or_else(|| reg.iter().find(|r| first.contains(&std::path::Path::new(&r.exe).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default())))
                .map(|r| r.exe.clone());
            TrayItem { name, exe_path: exe, promoted: true }
        })
        .collect();
    // pinned icons of running apps that UIA did not expose (e.g. hidden bar)
    for r in reg.iter().filter(|r| r.promoted && running.contains(&r.exe.to_lowercase())) {
        if !out.iter().any(|i| i.exe_path.as_deref().map(|e| e.eq_ignore_ascii_case(&r.exe)).unwrap_or(false)) {
            out.push(TrayItem { name: r.tooltip.clone(), exe_path: Some(r.exe.clone()), promoted: true });
        }
    }
    out
}

fn invoke(e: &IUIAutomationElement) -> bool {
    unsafe {
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return p.Invoke().is_ok();
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
            return p.DoDefaultAction().is_ok();
        }
    }
    false
}

fn try_open_overflow() -> bool {
    let Some(a) = automation() else { return false };
    let Some(root) = tray_root(&a) else { return false };
    find_all(&a, &root, "SystemTrayIcon").iter().find(|e| class_of(e) == "SystemTray.NormalButton").map(invoke).unwrap_or(false)
}

fn try_click(name: &str) -> bool {
    let Some(a) = automation() else { return false };
    let Some(root) = tray_root(&a) else { return false };
    let want = name.lines().next().unwrap_or(name);
    find_all(&a, &root, "NotifyItemIcon").iter().find(|e| name_of(e).lines().next().unwrap_or("") == want).map(invoke).unwrap_or(false)
}

/// Windows ignores clicks on its taskbar buttons while the taskbar window
/// is hidden. When FRISTY's taskbar replaces it (auto-hide + hidden), show
/// it for the action — auto-hide keeps it out of sight at the screen edge —
/// and keep it showing while Windows' hidden-icons panel is open.
fn with_taskbar_shown(f: impl Fn() -> bool) -> bool {
    if f() {
        return true;
    }
    if !crate::taskbar::is_replaced() {
        return false;
    }
    crate::taskbar::hold_shown(true);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let ok = f();
    if !ok {
        crate::taskbar::hold_shown(false);
    }
    ok
}

/// Open Windows' own "Show hidden icons" panel.
pub fn open_overflow() -> bool {
    with_taskbar_shown(try_open_overflow)
}

/// Click a tray icon (left click) by its name.
pub fn click(name: &str) -> bool {
    let n = name.to_string();
    with_taskbar_shown(move || try_click(&n))
}

/// Is Windows' overflow panel currently open?
pub fn overflow_open() -> bool {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("TopLevelWindowForOverflowXamlIsland"), windows::core::PCWSTR::null())
            .map(|h| windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(h).as_bool())
            .unwrap_or(false)
    }
}
