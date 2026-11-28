//! Windows build detection (read-only HKLM CurrentVersion).

use crate::registry::read_hklm;
use fristy_core::capability::{detect, Capabilities, WindowsVersion};
use fristy_core::plan::RegData;

const CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

pub fn windows_version() -> WindowsVersion {
    let dword = |n: &str| match read_hklm(CV, n) {
        Ok(Some(RegData::Dword(v))) => Some(v),
        _ => None,
    };
    let string = |n: &str| match read_hklm(CV, n) {
        Ok(Some(RegData::String(s))) => Some(s),
        _ => None,
    };
    let build = string("CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0);
    WindowsVersion {
        major: dword("CurrentMajorVersionNumber").unwrap_or(10),
        minor: dword("CurrentMinorVersionNumber").unwrap_or(0),
        build,
        ubr: dword("UBR").unwrap_or(0),
    }
}

pub fn display_version() -> Option<String> {
    match read_hklm(CV, "DisplayVersion") {
        Ok(Some(RegData::String(s))) => Some(s),
        _ => None,
    }
}

pub fn is_64bit_os() -> bool {
    // FRISTY ships only as an x64 binary; if we are running at all on
    // x86_64 the OS is 64-bit. ARM64 Windows runs x64 via emulation.
    cfg!(target_pointer_width = "64")
}

pub fn capabilities() -> Capabilities {
    detect(windows_version(), is_64bit_os())
}
