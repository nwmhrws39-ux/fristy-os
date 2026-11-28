//! Top-level window enumeration and management for the FRISTY taskbar,
//! dock, window switcher and layout engine. Only public user32/DWM APIs;
//! FRISTY never injects into or hooks other processes.

use fristy_core::platform::PlatformError;
use serde::Serialize;
use std::collections::HashMap;
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, MAX_PATH, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Serialize)]
pub struct WindowInfo {
    /// HWND as integer (stable for the window's lifetime)
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
    pub exe_path: Option<String>,
    pub exe_name: Option<String>,
    pub minimized: bool,
    pub maximized: bool,
    pub foreground: bool,
    pub topmost: bool,
    pub monitor: isize,
    pub flashing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub handle: isize,
    pub device: String,
    pub primary: bool,
    pub bounds: [i32; 4],
    pub work: [i32; 4],
    pub dpi: u32,
}

pub fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}

fn is_cloaked(h: HWND) -> bool {
    let mut c: u32 = 0;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c != 0 }
}

/// Same heuristic Windows uses for Alt+Tab / taskbar buttons.
pub fn is_taskbar_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || is_cloaked(h) {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        if ex & WS_EX_NOACTIVATE.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        let owner = GetWindow(h, GW_OWNER).unwrap_or_default();
        if !owner.is_invalid() && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        GetWindowTextLengthW(h) > 0
    }
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hp, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(hp);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn title(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..got as usize])
    }
}

pub fn info(h: HWND) -> WindowInfo {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let exe_path = process_path(pid);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        WindowInfo {
            hwnd: h.0 as isize,
            title: title(h),
            pid,
            exe_name: exe_path.as_ref().and_then(|p| p.rsplit('\\').next().map(|s| s.to_string())),
            exe_path,
            minimized: IsIconic(h).as_bool(),
            maximized: IsZoomed(h).as_bool(),
            foreground: GetForegroundWindow() == h,
            topmost: ex & WS_EX_TOPMOST.0 != 0,
            monitor: MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize,
            flashing: false,
        }
    }
}

unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HWND>);
    if is_taskbar_window(h) {
        v.push(h);
    }
    BOOL(1)
}

/// Windows in Z-order, filtered to those that would get a taskbar button.
/// Windows belonging to FRISTY's own process are excluded.
pub fn list_windows() -> Vec<WindowInfo> {
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut v as *mut _ as isize));
    }
    let me = std::process::id();
    v.into_iter().map(info).filter(|w| w.pid != me).collect()
}

/// Group windows by executable (for grouped taskbar buttons).
pub fn grouped(list: &[WindowInfo]) -> Vec<(String, Vec<&WindowInfo>)> {
    let mut order: Vec<String> = Vec::new();
    let mut m: HashMap<String, Vec<&WindowInfo>> = HashMap::new();
    for w in list {
        let k = w.exe_path.clone().unwrap_or_else(|| format!("pid:{}", w.pid)).to_lowercase();
        if !m.contains_key(&k) {
            order.push(k.clone());
        }
        m.entry(k).or_default().push(w);
    }
    order.into_iter().map(|k| { let v = m.remove(&k).unwrap(); (k, v) }).collect()
}

pub fn activate(h: HWND) -> Result<(), PlatformError> {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // Windows only lets the foreground process change the foreground
        // window. FRISTY's taskbar has just received a user click, so it is
        // the foreground process; a synthetic Alt key-up keeps the
        // documented foreground-lock rules satisfied in the edge cases.
        if !SetForegroundWindow(h).as_bool() {
            let input = [INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: KEYEVENTF_KEYUP, ..Default::default() } } }];
            SendInput(&input, std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
        }
    }
    Ok(())
}

pub fn minimize(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
    }
}
pub fn restore(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
    }
}
pub fn maximize(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_MAXIMIZE);
    }
}
/// Polite close request (the app may ask to save).
pub fn close(h: HWND) {
    unsafe {
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// Taskbar-click semantics: activate, or minimise if already foreground.
pub fn toggle(h: HWND) -> Result<(), PlatformError> {
    unsafe {
        if GetForegroundWindow() == h && !IsIconic(h).as_bool() {
            minimize(h);
            Ok(())
        } else {
            activate(h)
        }
    }
}

pub fn set_topmost(h: HWND, on: bool) {
    unsafe {
        let _ = SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Move a window into a rectangle given in percent of a monitor's work area
/// (used by layouts / workspace restore / snapping zones).
pub fn place_percent(h: HWND, monitor: &MonitorInfo, x: f32, y: f32, w: f32, hgt: f32) {
    let [l, t, r, b] = monitor.work;
    let (mw, mh) = ((r - l) as f32, (b - t) as f32);
    unsafe {
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // Compensate for the invisible resize borders DWM adds on Windows 11.
        let mut wr = RECT::default();
        let mut fr = RECT::default();
        let _ = GetWindowRect(h, &mut wr);
        let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
        let (dl, dt, dr, db) = (fr.left - wr.left, fr.top - wr.top, wr.right - fr.right, wr.bottom - fr.bottom);
        let px = l + (mw * x / 100.0) as i32 - dl;
        let py = t + (mh * y / 100.0) as i32 - dt;
        let pw = (mw * w / 100.0) as i32 + dl + dr;
        let ph = (mh * hgt / 100.0) as i32 + dt + db;
        let _ = SetWindowPos(h, None, px, py, pw, ph, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

unsafe extern "system" fn mon_cb(hm: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<MonitorInfo>);
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hm, &mut mi as *mut _ as *mut MONITORINFO).as_bool() {
        let r = mi.monitorInfo.rcMonitor;
        let w = mi.monitorInfo.rcWork;
        let mut dx = 96u32;
        let mut dy = 96u32;
        let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(hm, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let dev = String::from_utf16_lossy(&mi.szDevice).trim_end_matches('\0').to_string();
        v.push(MonitorInfo {
            handle: hm.0 as isize,
            device: dev,
            primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            bounds: [r.left, r.top, r.right, r.bottom],
            work: [w.left, w.top, w.right, w.bottom],
            dpi: dx,
        });
    }
    BOOL(1)
}

pub fn monitors() -> Vec<MonitorInfo> {
    let mut v: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(mon_cb), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.bounds[0], m.bounds[1]));
    v
}

pub fn foreground() -> Option<WindowInfo> {
    let h = unsafe { GetForegroundWindow() };
    (!h.is_invalid()).then(|| info(h))
}

/// Live DWM thumbnail of `src` drawn into FRISTY window `dest` (taskbar
/// hover previews). Returns the thumbnail id; call `thumbnail_unregister`.
pub fn thumbnail_register(dest: HWND, src: HWND, rect: [i32; 4], opacity: u8) -> Result<isize, PlatformError> {
    unsafe {
        let id = DwmRegisterThumbnail(dest, src).map_err(|e| PlatformError::Api(e.to_string()))?;
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: rect[0], top: rect[1], right: rect[2], bottom: rect[3] },
            opacity,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
            ..Default::default()
        };
        DwmUpdateThumbnailProperties(id, &props).map_err(|e| PlatformError::Api(e.to_string()))?;
        Ok(id as isize)
    }
}

pub fn thumbnail_unregister(id: isize) {
    unsafe {
        let _ = DwmUnregisterThumbnail(id as _);
    }
}
