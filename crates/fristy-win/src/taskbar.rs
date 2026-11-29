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

/// While FRISTY's taskbar replaces the Windows one, the Windows taskbar is
/// switched to auto-hide (so it stops reserving the bottom of the screen and
/// FRISTY's bar can sit at the very bottom) and its window is hidden. The
/// previous auto-hide state is saved to a file so that the watchdog — a
/// separate process — can restore it too.
static HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn autohide_file() -> std::path::PathBuf {
    crate::platform::fristy_data_dir().join("native-autohide-before-hide.txt")
}

pub fn set_native_visible(visible: bool) -> Result<(), PlatformError> {
    let wins = tray_windows();
    if visible {
        HIDDEN.store(false, std::sync::atomic::Ordering::SeqCst);
        if let Ok(prev) = std::fs::read_to_string(autohide_file()) {
            let _ = set_native_auto_hide(prev.trim() == "true");
            let _ = std::fs::remove_file(autohide_file());
        }
    }
    if wins.is_empty() {
        // Explorer not running (e.g. restarting). Nothing to hide; for show
        // the caller may restart Explorer via `restart_explorer_if_missing`.
        return if visible { Ok(()) } else { Err(PlatformError::Api("Explorer taskbar not found".into())) };
    }
    if !visible && !HIDDEN.swap(true, std::sync::atomic::Ordering::SeqCst) {
        if !autohide_file().exists() {
            let _ = std::fs::create_dir_all(crate::platform::fristy_data_dir());
            let _ = std::fs::write(autohide_file(), native_auto_hide().to_string());
        }
        let _ = set_native_auto_hide(true);
    }
    for h in wins {
        unsafe {
            let _ = ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
    Ok(())
}

static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HOLD_SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

pub fn is_replaced() -> bool {
    HIDDEN.load(std::sync::atomic::Ordering::SeqCst)
}

/// Temporarily show the (auto-hidden) Windows taskbar so Windows accepts an
/// action on it; `keep_native_hidden` hides it again once Windows' panel
/// has closed (or after 30 s at most).
pub fn hold_shown(on: bool) {
    HOLD.store(on, std::sync::atomic::Ordering::SeqCst);
    *HOLD_SINCE.lock().unwrap() = on.then(std::time::Instant::now);
    if on {
        for h in tray_windows() {
            unsafe {
                let _ = ShowWindow(h, SW_SHOWNA);
            }
        }
    }
}

/// Explorer can show its taskbar again (auto-hide slide-in, Explorer
/// restart). Called every second while FRISTY's taskbar replaces it.
pub fn keep_native_hidden() {
    if HOLD.load(std::sync::atomic::Ordering::SeqCst) {
        let elapsed = HOLD_SINCE.lock().unwrap().map(|t| t.elapsed().as_secs()).unwrap_or(99);
        if (crate::tray::overflow_open() && elapsed < 30) || elapsed < 2 {
            return;
        }
        HOLD.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    if HIDDEN.load(std::sync::atomic::Ordering::SeqCst) {
        for h in tray_windows() {
            unsafe {
                if IsWindowVisible(h).as_bool() {
                    let _ = ShowWindow(h, SW_HIDE);
                }
            }
        }
    }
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

// ---- Windows taskbar colour / transparency effect (unofficial) ----------------
//
// `SetWindowCompositionAttribute` is an undocumented user32 export that
// Windows itself and tools like TranslucentTB use to set accent/blur effects
// on top-level windows. FRISTY calls it on the Explorer taskbar windows from
// its own process — nothing is injected into Explorer. Explorer resets the
// effect on some events, so the app re-applies it periodically while enabled.
// Mode `Normal` restores Windows' own appearance (ACCENT_DISABLED).

use fristy_core::theme::{NativeTaskbarEffect, NativeTaskbarMode};
use windows::core::s;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WinCompAttrData {
    attribute: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}

type SwcaFn = unsafe extern "system" fn(HWND, *mut WinCompAttrData) -> i32;

fn swca() -> Option<SwcaFn> {
    unsafe {
        let lib = LoadLibraryW(w!("user32.dll")).ok()?;
        let p = GetProcAddress(lib, s!("SetWindowCompositionAttribute"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, SwcaFn>(p))
    }
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_GRADIENT: u32 = 1;
const ACCENT_ENABLE_TRANSPARENTGRADIENT: u32 = 2;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

pub fn set_native_effect(fx: NativeTaskbarEffect) -> Result<(), PlatformError> {
    let f = swca().ok_or_else(|| PlatformError::Unsupported("SetWindowCompositionAttribute not available".into()))?;
    let (state, mut color) = match fx.mode {
        NativeTaskbarMode::Normal => (ACCENT_DISABLED, 0),
        NativeTaskbarMode::Clear => (ACCENT_ENABLE_TRANSPARENTGRADIENT, fx.color.to_abgr_u32()),
        NativeTaskbarMode::Blur => (ACCENT_ENABLE_BLURBEHIND, fx.color.to_abgr_u32()),
        NativeTaskbarMode::Acrylic => (ACCENT_ENABLE_ACRYLICBLURBEHIND, fx.color.to_abgr_u32()),
        NativeTaskbarMode::Opaque => (ACCENT_ENABLE_GRADIENT, fx.color.with_alpha(255).to_abgr_u32()),
    };
    // Acrylic with alpha 0 renders as fully opaque on some builds; keep >= 1.
    if state == ACCENT_ENABLE_ACRYLICBLURBEHIND && color >> 24 == 0 {
        color |= 0x0100_0000;
    }
    let wins = tray_windows();
    if wins.is_empty() {
        return Err(PlatformError::Api("Explorer taskbar not found".into()));
    }
    for h in wins {
        let mut policy = AccentPolicy { accent_state: state, accent_flags: if state == ACCENT_DISABLED { 0 } else { 2 }, gradient_color: color, animation_id: 0 };
        let mut data = WinCompAttrData { attribute: WCA_ACCENT_POLICY, data: &mut policy as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
        unsafe { f(h, &mut data) };
    }
    if fx.mode == NativeTaskbarMode::Normal {
        // let Explorer repaint its own background
        broadcast_setting_change("TraySettings");
    }
    Ok(())
}

// ---- Windows taskbar shape (rounded / floating / narrow) via window region ---
//
// SetWindowRgn clips which part of the Explorer taskbar window is visible.
// It is applied from FRISTY's process (no injection) and fully removed by
// setting a NULL region. Explorer can reset the region when it resizes the
// taskbar (DPI change, monitor change), so the app re-applies it.

use fristy_core::native_taskbar::NativeTaskbarShape;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, GetWindowRgnBox, SetWindowRgn, HRGN};

static ACTIVE_SHAPE: std::sync::Mutex<Option<NativeTaskbarShape>> = std::sync::Mutex::new(None);

fn region_for(h: HWND, s: NativeTaskbarShape) -> Option<(i32, i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    let (w, ht) = (r.right - r.left, r.bottom - r.top);
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) }.max(96) as i32;
    let sc = |v: u8| (v as i32 * dpi + 48) / 96;
    let m = sc(s.margin);
    let vis_w = ((w as i64 * s.width_percent.clamp(30, 100) as i64) / 100) as i32 - 2 * m;
    let x = (w - vis_w) / 2;
    // keep the icon area: trim only a little at the top, leave a small
    // floating gap above the screen edge at the bottom
    let y = sc(2).min(ht / 8);
    let bottom_gap = m.min(sc(6)).min(ht / 6);
    let rh = ht - y - bottom_gap;
    Some((x, y, x + vis_w, y + rh, (sc(s.corner_radius) * 2).min(rh)))
}

pub fn set_native_shape(s: NativeTaskbarShape) -> Result<(), PlatformError> {
    let wins = tray_windows();
    if wins.is_empty() {
        return Err(PlatformError::Api("Explorer taskbar not found".into()));
    }
    for h in &wins {
        unsafe {
            if s.is_full() {
                SetWindowRgn(*h, None, true);
            } else if let Some((l, t, r, b, d)) = region_for(*h, s) {
                let rgn = CreateRoundRectRgn(l, t, r + 1, b + 1, d.max(1), d.max(1));
                // the system owns the region after a successful call
                if SetWindowRgn(*h, Some(rgn), true) == 0 {
                    let _ = DeleteObject(rgn.into());
                }
            }
        }
    }
    *ACTIVE_SHAPE.lock().unwrap() = if s.is_full() { None } else { Some(s) };
    Ok(())
}

/// Re-apply the shape only if Explorer replaced/removed the region.
pub fn reapply_native_shape() {
    let Some(s) = *ACTIVE_SHAPE.lock().unwrap() else { return };
    for h in tray_windows() {
        let mut cur = RECT::default();
        let kind = unsafe { GetWindowRgnBox(h, &mut cur) };
        let want = region_for(h, s);
        let ok = kind.0 != 0 && want.map(|(l, t, r, b, _)| cur.left == l && cur.top == t && cur.right == r + 1 && cur.bottom == b + 1).unwrap_or(true);
        if !ok {
            let _ = set_native_shape(s);
            return;
        }
    }
}

pub fn clear_native_shape() {
    *ACTIVE_SHAPE.lock().unwrap() = None;
    for h in tray_windows() {
        unsafe { SetWindowRgn(h, HRGN::default().into(), true) };
    }
}

/// Primary taskbar window rect (physical px) for overlays and previews.
pub fn primary_rect() -> Option<RECT> {
    let h = *tray_windows().first()?;
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some(r)
}

/// Press the Windows key (opens the Windows Start menu) — used by the
/// FRISTY Start button overlay when the FRISTY Start menu is disabled.
pub fn press_win_key() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let k = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_LWIN, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
    unsafe { SendInput(&[k(false), k(true)], std::mem::size_of::<INPUT>() as i32) };
}

/// Restart the Explorer shell (only on an explicit user click — e.g. for
/// the 21H2 taskbar size setting). Explorer is always started again.
pub fn restart_explorer() -> Result<(), PlatformError> {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_TERMINATE, PROCESS_SYNCHRONIZE};
    unsafe {
        let shell = GetShellWindow();
        let mut pid = 0u32;
        if !shell.is_invalid() {
            GetWindowThreadProcessId(shell, Some(&mut pid));
        }
        if pid != 0 {
            if let Ok(hp) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                let _ = TerminateProcess(hp, 1);
                WaitForSingleObject(hp, 5000);
                let _ = windows::Win32::Foundation::CloseHandle(hp);
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(800));
    restart_explorer_if_missing();
    Ok(())
}

/// Bounding box of the region currently set on the Windows taskbar (None =
/// no region, i.e. Windows' normal shape). Diagnostics/tests.
pub fn native_region_box() -> Option<(i32, i32, i32, i32)> {
    let h = *tray_windows().first()?;
    let mut r = RECT::default();
    let kind = unsafe { GetWindowRgnBox(h, &mut r) };
    (kind.0 > 1).then_some((r.left, r.top, r.right, r.bottom))
}
