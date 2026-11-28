//! Native taskbar control (supported operations only) and AppBar
//! registration for the FRISTY taskbar/dock.
//!
//! * Auto-hide: `SHAppBarMessage(ABM_SETSTATE)` — documented.
//! * Hide/show: `ShowWindow` on `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`.
//!   Unofficial but non-destructive: Explorer keeps running, nothing is
//!   patched, and showing the window again fully restores it. The watchdog
//!   process and the emergency hotkey both call [`set_native_visible(true)`].
//! * AppBar: FRISTY's own windows register as AppBars (`ABM_NEW`/`ABM_SETPOS`)
//!   so maximised windows don't cover them — this is how Windows officially
//!   supports third-party desktop toolbars on any edge.

use fristy_core::platform::PlatformError;
use fristy_core::theme::Edge;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn tray_windows() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            v.push(h);
        }
        let mut after: Option<HWND> = None;
        while let Ok(h) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if h.is_invalid() {
                break;
            }
            v.push(h);
            after = Some(h);
        }
    }
    v
}

pub fn native_present() -> bool {
    !tray_windows().is_empty()
}

pub fn set_native_visible(visible: bool) -> Result<(), PlatformError> {
    let wins = tray_windows();
    if wins.is_empty() {
        // Explorer not running (e.g. restarting). Nothing to hide; for show
        // the caller may restart Explorer via `restart_explorer_if_missing`.
        return if visible { Ok(()) } else { Err(PlatformError::Api("Explorer taskbar not found".into())) };
    }
    for h in wins {
        unsafe {
            let _ = ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
    Ok(())
}

pub fn native_visible() -> bool {
    tray_windows().first().map(|h| unsafe { IsWindowVisible(*h).as_bool() }).unwrap_or(false)
}

fn appbar_data(hwnd: Option<HWND>) -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: hwnd.unwrap_or_default(), ..Default::default() }
}

pub fn native_auto_hide() -> bool {
    let mut d = appbar_data(None);
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32;
    state & ABS_AUTOHIDE != 0
}

pub fn set_native_auto_hide(enabled: bool) -> Result<(), PlatformError> {
    let mut d = appbar_data(tray_windows().first().copied());
    let cur = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32;
    d.lParam = LPARAM(if enabled { (cur | ABS_AUTOHIDE) as isize } else { (cur & !ABS_AUTOHIDE) as isize });
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    Ok(())
}

fn abe(edge: Edge) -> u32 {
    match edge {
        Edge::Left => ABE_LEFT,
        Edge::Top => ABE_TOP,
        Edge::Right => ABE_RIGHT,
        Edge::Bottom => ABE_BOTTOM,
    }
}

/// Register `hwnd` as an AppBar. `callback_msg` is a registered window
/// message delivered on ABN_* notifications.
pub fn appbar_register(hwnd: HWND, callback_msg: u32) -> bool {
    let mut d = appbar_data(Some(hwnd));
    d.uCallbackMessage = callback_msg;
    unsafe { SHAppBarMessage(ABM_NEW, &mut d) != 0 }
}

/// Reserve `thickness` physical pixels on `edge` of the monitor rect
/// `monitor` and move the window there. Returns the granted rect.
pub fn appbar_set_pos(hwnd: HWND, edge: Edge, monitor: RECT, thickness: i32) -> RECT {
    let mut d = appbar_data(Some(hwnd));
    d.uEdge = abe(edge);
    d.rc = monitor;
    match edge {
        Edge::Top => d.rc.bottom = d.rc.top + thickness,
        Edge::Bottom => d.rc.top = d.rc.bottom - thickness,
        Edge::Left => d.rc.right = d.rc.left + thickness,
        Edge::Right => d.rc.left = d.rc.right - thickness,
    }
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d) };
    // Windows may have shifted the rect (e.g. the native taskbar occupies
    // the same edge); re-apply our thickness from the adjusted side.
    match edge {
        Edge::Top => d.rc.bottom = d.rc.top + thickness,
        Edge::Bottom => d.rc.top = d.rc.bottom - thickness,
        Edge::Left => d.rc.right = d.rc.left + thickness,
        Edge::Right => d.rc.left = d.rc.right - thickness,
    }
    unsafe {
        SHAppBarMessage(ABM_SETPOS, &mut d);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), d.rc.left, d.rc.top, d.rc.right - d.rc.left, d.rc.bottom - d.rc.top, SWP_NOACTIVATE);
    }
    d.rc
}

pub fn appbar_unregister(hwnd: HWND) {
    let mut d = appbar_data(Some(hwnd));
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
}

/// Tell Explorer the taskbar settings changed (alignment etc.).
pub fn broadcast_setting_change(area: &str) {
    let w: Vec<u16> = area.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w.as_ptr() as isize), SMTO_ABORTIFHUNG, 2000, None);
    }
}

/// If Explorer's shell is not running at all (crashed), start it. Never
/// kills Explorer.
pub fn restart_explorer_if_missing() -> bool {
    if native_present() {
        return false;
    }
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    std::process::Command::new(format!(r"{windir}\explorer.exe")).spawn().is_ok()
}
