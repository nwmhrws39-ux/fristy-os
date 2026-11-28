//! Power actions, power plans, radios, cursors and other quick-settings
//! state. Each function reports real state or `None` when unavailable.

use fristy_core::platform::PlatformError;
use serde::Serialize;
use windows::core::GUID;
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Lock,
    Sleep,
    SignOut,
    Restart,
    Shutdown,
}

fn enable_shutdown_privilege() -> Result<(), PlatformError> {
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok).map_err(|e| PlatformError::Api(e.message().to_string()))?;
        let mut luid = LUID::default();
        let r = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid);
        if r.is_ok() {
            let tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
            let _ = AdjustTokenPrivileges(tok, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(tok);
        r.map_err(|e| PlatformError::Api(e.message().to_string()))
    }
}

/// Power actions are only ever triggered by an explicit user click in the
/// FRISTY Start menu / quick settings (with a confirmation for restart and
/// shutdown in the UI). Apps get the normal WM_QUERYENDSESSION chance to
/// save — FRISTY never forces (no EWX_FORCE).
pub fn power(action: PowerAction) -> Result<(), PlatformError> {
    unsafe {
        match action {
            PowerAction::Lock => windows::Win32::System::Shutdown::LockWorkStation().map_err(|e| PlatformError::Api(e.message().to_string())),
            PowerAction::Sleep => {
                if SetSuspendState(false, false, false) { Ok(()) } else { Err(PlatformError::Api("sleep not available".into())) }
            }
            PowerAction::SignOut => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED).map_err(|e| PlatformError::Api(e.message().to_string())),
            PowerAction::Restart | PowerAction::Shutdown => {
                enable_shutdown_privilege()?;
                let f = if action == PowerAction::Restart { EWX_REBOOT } else { EWX_POWEROFF };
                ExitWindowsEx(f, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED).map_err(|e| PlatformError::Api(e.message().to_string()))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

fn guid_str(g: &GUID) -> String {
    format!("{g:?}")
}

pub fn power_plans() -> Vec<PowerPlan> {
    let mut out = Vec::new();
    unsafe {
        let mut active: *mut GUID = std::ptr::null_mut();
        let act = if PowerGetActiveScheme(None, &mut active).is_ok() && !active.is_null() { let g = *active; windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(active as *mut _))); Some(g) } else { None };
        for i in 0..32u32 {
            let mut g = GUID::zeroed();
            let mut size = std::mem::size_of::<GUID>() as u32;
            if PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as *mut u8), &mut size).is_err() {
                break;
            }
            let mut nsize = 0u32;
            let _ = PowerReadFriendlyName(None, Some(&g), None, None, None, &mut nsize);
            let mut buf = vec![0u8; nsize as usize];
            let name = if PowerReadFriendlyName(None, Some(&g), None, None, Some(buf.as_mut_ptr()), &mut nsize).is_ok() {
                let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                String::from_utf16_lossy(&w).trim_end_matches('\0').to_string()
            } else {
                guid_str(&g)
            };
            out.push(PowerPlan { guid: guid_str(&g), name, active: act == Some(g) });
        }
    }
    out
}

pub fn set_power_plan(guid: &str) -> Result<(), PlatformError> {
    // only plans that actually exist can be activated
    let plans = power_plans();
    if !plans.iter().any(|p| p.guid.eq_ignore_ascii_case(guid)) {
        return Err(PlatformError::NotAllowed("unknown power plan".into()));
    }
    let g = GUID::try_from(guid.trim_matches(|c| c == '{' || c == '}')).map_err(|_| PlatformError::NotAllowed("bad guid".into()))?;
    unsafe { PowerSetActiveScheme(None, Some(&g)).ok().map_err(|e| PlatformError::Api(e.message().to_string())) }
}

/// Reload cursors from the registry (after a scheme change) or restore the
/// Windows defaults when the scheme values were reset.
pub fn reload_cursors() -> Result<(), PlatformError> {
    unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE).map_err(|e| PlatformError::Api(e.message().to_string())) }
}

pub fn mouse_trails() -> u32 {
    let mut v = 0u32;
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETMOUSETRAILS, 0, Some(&mut v as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    v
}

/// Pointer trails: 0/1 = off, 2..=16 = trail length (documented SPI).
pub fn set_mouse_trails(n: u32) -> Result<(), PlatformError> {
    let n = if n > 16 { 16 } else { n };
    unsafe { SystemParametersInfoW(SPI_SETMOUSETRAILS, n, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).map_err(|e| PlatformError::Api(e.message().to_string())) }
}

#[derive(Debug, Clone, Serialize)]
pub struct Radio {
    pub kind: String,
    pub name: String,
    pub on: bool,
}

/// Wi-Fi / Bluetooth radios via WinRT `Windows.Devices.Radios`.
pub fn radios() -> Option<Vec<Radio>> {
    use windows::Devices::Radios::*;
    let list = Radio::GetRadiosAsync().ok()?.get().ok()?;
    let mut out = Vec::new();
    for r in list {
        let kind = match r.Kind().ok()? {
            RadioKind::WiFi => "wifi",
            RadioKind::Bluetooth => "bluetooth",
            RadioKind::MobileBroadband => "cellular",
            _ => continue,
        };
        out.push(self::Radio { kind: kind.into(), name: r.Name().map(|h| h.to_string()).unwrap_or_default(), on: r.State().ok()? == RadioState::On });
    }
    Some(out)
}

pub fn set_radio(kind: &str, on: bool) -> Result<(), PlatformError> {
    use windows::Devices::Radios::*;
    let e = |x: windows::core::Error| PlatformError::Api(x.message().to_string());
    let access = Radio::RequestAccessAsync().map_err(e)?.get().map_err(e)?;
    if access != RadioAccessStatus::Allowed {
        return Err(PlatformError::Unsupported("Windows denied radio access (check Settings → Privacy → Radios)".into()));
    }
    let want = match kind {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err(PlatformError::NotAllowed(kind.into())),
    };
    for r in Radio::GetRadiosAsync().map_err(e)?.get().map_err(e)? {
        if r.Kind().map_err(e)? == want {
            let res = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).map_err(e)?.get().map_err(e)?;
            if res != RadioAccessStatus::Allowed {
                return Err(PlatformError::Api("radio state change refused".into()));
            }
        }
    }
    Ok(())
}
