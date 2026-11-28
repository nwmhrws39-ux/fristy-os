//! DWM effects for FRISTY's *own* windows: Mica / Acrylic system backdrops,
//! rounded corners, dark title bars and border colours. These attributes are
//! documented for Windows 11 (backdrop types need build 22621+).

use fristy_core::color::Color;
use fristy_core::theme::Material;
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::Controls::MARGINS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corners {
    Default,
    Square,
    Round,
    RoundSmall,
}

fn set<T>(h: HWND, attr: DWMWINDOWATTRIBUTE, v: &T) -> bool {
    unsafe { DwmSetWindowAttribute(h, attr, v as *const T as *const _, std::mem::size_of::<T>() as u32).is_ok() }
}

/// Apply a backdrop matching the theme material. Returns false when the OS
/// rejected it (e.g. Mica on 21H2); the UI then renders its own CSS fallback.
pub fn apply_material(h: HWND, m: Material, build: u32) -> bool {
    let backdrop = match m {
        Material::Mica => DWMSBT_MAINWINDOW,
        Material::Acrylic | Material::Blur => DWMSBT_TRANSIENTWINDOW,
        _ => DWMSBT_NONE,
    };
    if build < 22621 {
        return matches!(m, Material::Solid | Material::Transparent | Material::Gradient);
    }
    if backdrop != DWMSBT_NONE {
        // Backdrops show through only where the client area is transparent.
        let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        unsafe {
            let _ = DwmExtendFrameIntoClientArea(h, &margins);
        }
    }
    set(h, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop)
}

pub fn set_corners(h: HWND, c: Corners) -> bool {
    let v = match c {
        Corners::Default => DWMWCP_DEFAULT,
        Corners::Square => DWMWCP_DONOTROUND,
        Corners::Round => DWMWCP_ROUND,
        Corners::RoundSmall => DWMWCP_ROUNDSMALL,
    };
    set(h, DWMWA_WINDOW_CORNER_PREFERENCE, &v)
}

pub fn set_dark(h: HWND, dark: bool) -> bool {
    let v: i32 = dark as i32;
    set(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &v)
}

pub fn set_border_color(h: HWND, c: Option<Color>) -> bool {
    // DWMWA_COLOR_NONE = 0xFFFFFFFE hides the border; DEFAULT = 0xFFFFFFFF
    let v = match c {
        Some(c) if c.a == 0 => COLORREF(0xFFFF_FFFE),
        Some(c) => COLORREF(c.r as u32 | (c.g as u32) << 8 | (c.b as u32) << 16),
        None => COLORREF(0xFFFF_FFFF),
    };
    set(h, DWMWA_BORDER_COLOR, &v)
}

/// Exclude a FRISTY surface from Aero Peek / Win+Tab / Alt+Tab.
pub fn exclude_from_peek(h: HWND) -> bool {
    let v: i32 = 1;
    set(h, DWMWA_EXCLUDED_FROM_PEEK, &v)
}

pub fn composition_enabled() -> bool {
    unsafe { DwmIsCompositionEnabled().map(|b| b.as_bool()).unwrap_or(false) }
}
