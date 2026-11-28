//! Fullscreen / game detection signals for the gaming policy.

use fristy_core::gaming::{PowerSource, Signals, UserState};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn user_state() -> UserState {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN => UserState::D3dFullscreen,
        Ok(s) if s == QUNS_BUSY => UserState::Busy,
        Ok(s) if s == QUNS_PRESENTATION_MODE => UserState::Presentation,
        Ok(s) if s == QUNS_NOT_PRESENT => UserState::Locked,
        _ => UserState::Normal,
    }
}

/// True if the foreground window (not the desktop/shell) covers its monitor.
pub fn foreground_covers_monitor() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || h == GetDesktopWindow() || h == GetShellWindow() {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls);
        let cls = String::from_utf16_lossy(&cls[..n as usize]);
        if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut mi).as_bool() {
            return false;
        }
        let b = mi.rcMonitor;
        r.left <= b.left && r.top <= b.top && r.right >= b.right && r.bottom >= b.bottom
    }
}

pub fn power() -> PowerSource {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return PowerSource::Ac;
    }
    match (s.ACLineStatus, s.BatteryLifePercent) {
        (0, p) if p <= 100 => PowerSource::Battery { percent: p },
        _ => PowerSource::Ac,
    }
}

pub fn signals() -> Signals {
    Signals {
        user_state: user_state(),
        power: power(),
        foreground_exe: crate::windows_list::foreground().and_then(|w| w.exe_name),
        foreground_covers_monitor: foreground_covers_monitor(),
    }
}
