//! Static wallpapers via the documented `IDesktopWallpaper` COM interface
//! (per-monitor), and the live-wallpaper desktop layer.
//!
//! **Live wallpaper layer (unofficial):** sending message 0x052C to
//! `Progman` makes Explorer create a `WorkerW` window between the wallpaper
//! and the desktop icons. FRISTY parents its own wallpaper window into it.
//! This is the same non-invasive technique used by established wallpaper
//! tools; it changes no files or settings. On Windows 11 24H2 the WorkerW is
//! a child of Progman; on earlier builds it is a top-level sibling — both
//! are handled. Detaching repaints the original wallpaper.

use fristy_core::platform::PlatformError;
use fristy_core::wallpaper::Fit;
use windows::core::{w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn com<T>(r: windows::core::Result<T>) -> Result<T, PlatformError> {
    r.map_err(|e| PlatformError::Api(e.message().to_string()))
}

/// Initialise COM (apartment-threaded) on the calling thread; harmless if
/// already initialised.
pub fn ensure_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn dw() -> Result<IDesktopWallpaper, PlatformError> {
    ensure_com();
    unsafe { com(CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)) }
}

unsafe fn take(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

/// (monitor device path, current wallpaper file) for every monitor.
pub fn current() -> Result<Vec<(String, String)>, PlatformError> {
    let d = dw()?;
    let mut out = Vec::new();
    unsafe {
        let n = com(d.GetMonitorDevicePathCount())?;
        for i in 0..n {
            let id = take(com(d.GetMonitorDevicePathAt(i))?);
            let wp = d.GetWallpaper(&HSTRING::from(id.as_str())).map(|p| take(p)).unwrap_or_default();
            out.push((id, wp));
        }
    }
    Ok(out)
}

/// Set a static wallpaper. `monitor` None = all monitors. The path must be
/// an existing local image file.
pub fn set(monitor: Option<&str>, path: &str, fit: Option<Fit>) -> Result<(), PlatformError> {
    let p = std::path::Path::new(path);
    if !p.is_absolute() || !p.is_file() {
        return Err(PlatformError::NotAllowed(format!("wallpaper file not found: {path}")));
    }
    let d = dw()?;
    unsafe {
        if let Some(f) = fit {
            com(d.SetPosition(DESKTOP_WALLPAPER_POSITION(f.dwpos())))?;
        }
        let mon = monitor.map(HSTRING::from);
        com(d.SetWallpaper(mon.as_ref().map(|h| PCWSTR(h.as_ptr())).unwrap_or(PCWSTR::null()), &HSTRING::from(path)))
    }
}

pub fn set_solid_background(rgb: (u8, u8, u8)) -> Result<(), PlatformError> {
    let d = dw()?;
    unsafe { com(d.SetBackgroundColor(windows::Win32::Foundation::COLORREF(rgb.0 as u32 | (rgb.1 as u32) << 8 | (rgb.2 as u32) << 16))) }
}

// ---- live wallpaper layer ---------------------------------------------------

unsafe extern "system" fn find_worker(top: HWND, lp: LPARAM) -> BOOL {
    let out = &mut *(lp.0 as *mut HWND);
    // The WorkerW we want is the sibling *after* the one hosting SHELLDLL_DefView.
    if let Ok(_defview) = FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
        if let Ok(worker) = FindWindowExW(None, Some(top), w!("WorkerW"), PCWSTR::null()) {
            *out = worker;
        }
    }
    BOOL(1)
}

/// Locate (creating if needed) the window behind the desktop icons.
pub fn desktop_layer() -> Result<HWND, PlatformError> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).map_err(|_| PlatformError::Api("Progman not found (Explorer not running?)".into()))?;
        let mut _res = 0usize;
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, Some(&mut _res));
        // Windows 11 24H2+: WorkerW is a child of Progman.
        if let Ok(child) = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()) {
            if !child.is_invalid() {
                return Ok(child);
            }
        }
        let mut worker = HWND::default();
        let _ = EnumWindows(Some(find_worker), LPARAM(&mut worker as *mut _ as isize));
        if !worker.is_invalid() {
            return Ok(worker);
        }
        Err(PlatformError::Unsupported("desktop wallpaper layer unavailable on this build".into()))
    }
}

/// Parent `wnd` (FRISTY's wallpaper window) into the desktop layer and size
/// it to cover the virtual screen. Returns false when the layer could not be
/// found; callers then fall back to a bottom-most window.
pub fn attach(wnd: HWND) -> Result<(), PlatformError> {
    let layer = desktop_layer()?;
    unsafe {
        let _ = SetParent(wnd, Some(layer));
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let cx = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let cy = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        // child coords are relative to the layer, which spans the virtual screen
        let _ = SetWindowPos(wnd, None, 0, 0, cx, cy, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
        let _ = (x, y);
    }
    Ok(())
}

/// Detach and force Explorer to repaint the real wallpaper.
pub fn detach(wnd: HWND) {
    unsafe {
        let _ = SetParent(wnd, None);
        let _ = ShowWindow(wnd, SW_HIDE);
        // Re-applying the current wallpaper repaints the desktop layer.
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, None, SPIF_SENDCHANGE);
    }
}
