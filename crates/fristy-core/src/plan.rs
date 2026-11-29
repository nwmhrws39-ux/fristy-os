//! Translate a desired `Theme` into a concrete, auditable list of operations.
//!
//! The planner is the only place that decides *what* to change on Windows.
//! The Windows layer (`fristy-win`) only executes operations, and refuses any
//! registry write that is not in [`REGISTRY_ALLOWLIST`]. Every write is to
//! HKEY_CURRENT_USER — FRISTY never writes HKLM, never touches system files
//! and never needs administrator rights.

use crate::capability::{Capabilities, Feature, Support};
use crate::theme::{Alignment, Edge, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RegData {
    Dword(u32),
    String(String),
    Binary(Vec<u8>),
}

/// A per-user registry value FRISTY is permitted to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowedValue {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: AllowedKind,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowedKind {
    Bool01,
    DwordAny,
    DwordRange(u32, u32),
    /// String limited to a scheme name or a path inside the FRISTY library.
    SafeString,
    /// Binary value of exactly this many bytes.
    Bytes(usize),
}

pub const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const DWM: &str = r"Software\Microsoft\Windows\DWM";
pub const EXPLORER_ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
pub const EXPLORER_ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
pub const CURSORS: &str = r"Control Panel\Cursors";
pub const SOUND_SCHEMES: &str = r"AppEvents\Schemes";

pub const REGISTRY_ALLOWLIST: &[AllowedValue] = &[
    AllowedValue { key: PERSONALIZE, name: "AppsUseLightTheme", kind: AllowedKind::Bool01, description: "App light/dark mode" },
    AllowedValue { key: PERSONALIZE, name: "SystemUsesLightTheme", kind: AllowedKind::Bool01, description: "Windows light/dark mode" },
    AllowedValue { key: PERSONALIZE, name: "EnableTransparency", kind: AllowedKind::Bool01, description: "Transparency effects" },
    AllowedValue { key: PERSONALIZE, name: "ColorPrevalence", kind: AllowedKind::Bool01, description: "Accent colour on Start and taskbar" },
    AllowedValue { key: DWM, name: "ColorPrevalence", kind: AllowedKind::Bool01, description: "Accent colour on title bars" },
    AllowedValue { key: DWM, name: "AccentColor", kind: AllowedKind::DwordAny, description: "Window accent colour (ABGR)" },
    AllowedValue { key: DWM, name: "ColorizationColor", kind: AllowedKind::DwordAny, description: "Colorization colour (ARGB)" },
    AllowedValue { key: EXPLORER_ACCENT, name: "AccentColorMenu", kind: AllowedKind::DwordAny, description: "Start/taskbar accent colour (ABGR)" },
    AllowedValue { key: EXPLORER_ACCENT, name: "StartColorMenu", kind: AllowedKind::DwordAny, description: "Start/taskbar colour in dark mode (ABGR)" },
    AllowedValue { key: EXPLORER_ACCENT, name: "AccentPalette", kind: AllowedKind::Bytes(32), description: "Accent palette (8 shades) Windows 11 uses to paint Start and the taskbar" },
    AllowedValue { key: EXPLORER_ADV, name: "TaskbarAl", kind: AllowedKind::DwordRange(0, 1), description: "Taskbar alignment (0 left, 1 centre)" },
    AllowedValue { key: EXPLORER_ADV, name: "TaskbarSi", kind: AllowedKind::DwordRange(0, 2), description: "Taskbar size on Windows 11 21H2 (0 small, 1 medium, 2 large)" },
    AllowedValue { key: CURSORS, name: "", kind: AllowedKind::SafeString, description: "Active cursor scheme name" },
    AllowedValue { key: SOUND_SCHEMES, name: "", kind: AllowedKind::SafeString, description: "Active sound scheme name" },
];

/// Cursor role values under `HKCU\Control Panel\Cursors`.
pub const CURSOR_ROLES: &[&str] = &[
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person",
];

/// Windows event sounds FRISTY may change (`AppEvents\Schemes\Apps\.Default\<event>\.Current`).
pub const SOUND_EVENTS: &[&str] = &[
    ".Default", "SystemAsterisk", "SystemExclamation", "SystemHand", "SystemNotification", "Notification.Default", "Notification.IM", "Notification.Mail",
    "Notification.Reminder", "Notification.SMS", "DeviceConnect", "DeviceDisconnect", "DeviceFail", "MailBeep", "WindowsUAC", "CriticalBatteryAlarm",
    "LowBatteryAlarm", "Minimize", "Maximize", "RestoreDown", "RestoreUp", "MenuPopup", "WindowsLogon", "WindowsUnlock",
];

/// A file path FRISTY may point Windows at: a `.cur`/`.ani`/`.wav` inside the
/// Windows media/cursor folders or inside the FRISTY library. Expanded
/// `%SystemRoot%` forms are accepted as Windows writes them.
pub fn is_safe_asset_path(s: &str, exts: &[&str]) -> bool {
    if s.is_empty() {
        return true; // empty = "no sound"/"default cursor"
    }
    let l = s.to_ascii_lowercase();
    // Windows' own cursor/media folders, plus the folder where Windows 11
    // stores its generated coloured/resized accessibility cursors.
    let roots = [r"%systemroot%\cursors\", r"c:\windows\cursors\", r"%systemroot%\media\", r"c:\windows\media\", r"%localappdata%\microsoft\windows\cursors\"];
    let in_lib = l.contains(r"\appdata\local\fristy\library\") && l.len() > 3 && l.as_bytes()[1] == b':';
    (roots.iter().any(|r| l.starts_with(r)) || in_lib)
        && exts.iter().any(|e| l.ends_with(e))
        && !l.contains("..")
        && !s.contains('"')
        && s.len() <= 260
        && !s.chars().any(|c| c.is_control())
}

pub fn is_allowed_write(key: &str, name: &str, data: &RegData) -> bool {
    if key.eq_ignore_ascii_case(CURSORS) {
        if let RegData::String(v) = data {
            if CURSOR_ROLES.iter().any(|r| r.eq_ignore_ascii_case(name)) {
                return is_safe_asset_path(v, &[".cur", ".ani"]);
            }
        }
        if name.eq_ignore_ascii_case("CursorBaseSize") {
            return matches!(data, RegData::Dword(v) if (32..=256).contains(v));
        }
    }
    if let Some(rest) = key.strip_prefix(r"AppEvents\Schemes\Apps\.Default\").or_else(|| key.strip_prefix(r"appevents\schemes\apps\.default\")) {
        if let Some(ev) = rest.strip_suffix(r"\.Current").or_else(|| rest.strip_suffix(r"\.current")) {
            return name.is_empty()
                && SOUND_EVENTS.iter().any(|e| e.eq_ignore_ascii_case(ev))
                && matches!(data, RegData::String(v) if is_safe_asset_path(v, &[".wav"]));
        }
        return false;
    }
    REGISTRY_ALLOWLIST.iter().any(|a| {
        a.key.eq_ignore_ascii_case(key)
            && a.name.eq_ignore_ascii_case(name)
            && match (a.kind, data) {
                (AllowedKind::Bool01, RegData::Dword(v)) => *v <= 1,
                (AllowedKind::DwordAny, RegData::Dword(_)) => true,
                (AllowedKind::DwordRange(lo, hi), RegData::Dword(v)) => (lo..=hi).contains(v),
                (AllowedKind::Bytes(n), RegData::Binary(b)) => b.len() == n,
                (AllowedKind::SafeString, RegData::String(s)) => {
                    s.len() <= 64 && s.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c))
                }
                _ => false,
            }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    Taskbar,
    StartMenu,
    Dock,
    Island,
    Widgets,
    LiveWallpaper,
    /// FRISTY Start button placed over the Windows Start button.
    StartOverlay,
    /// FRISTY clock placed over the Windows clock.
    ClockOverlay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// HKCU registry write. Original value is captured before execution.
    SetRegistry { key: String, name: String, data: RegData },
    /// SHAppBarMessage(ABM_SETSTATE) on the native taskbar.
    SetNativeAutoHide { enabled: bool },
    /// IDesktopWallpaper::SetWallpaper for all monitors (static images only).
    SetWallpaper { resource: String },
    /// SPI_SETCURSORS after scheme registry write.
    ReloadCursors,
    /// WM_SETTINGCHANGE "ImmersiveColorSet" so Explorer picks up colour changes.
    BroadcastColorChange,
    /// WM_SETTINGCHANGE "TraySettings" so Explorer re-reads taskbar settings.
    BroadcastTraySettings,
    StartComponent { component: Component },
    StopComponent { component: Component },
    /// Composition effect on the Windows taskbar (opt-in, reversible).
    SetNativeTaskbarEffect { effect: crate::theme::NativeTaskbarEffect },
    /// Window-region shape (rounded/floating/narrow) on the Windows taskbar.
    SetNativeTaskbarShape { shape: crate::native_taskbar::NativeTaskbarShape },
    /// Hide the native taskbar while the FRISTY taskbar runs (opt-in, reversible).
    HideNativeTaskbar,
    ShowNativeTaskbar,
}

impl Op {
    /// Operations that change Windows state (and therefore need a backup).
    pub fn touches_windows(&self) -> bool {
        matches!(
            self,
            Op::SetRegistry { .. } | Op::SetNativeAutoHide { .. } | Op::SetWallpaper { .. } | Op::HideNativeTaskbar | Op::ReloadCursors | Op::SetNativeTaskbarEffect { .. } | Op::SetNativeTaskbarShape { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skipped {
    pub setting: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ApplyPlan {
    pub ops: Vec<Op>,
    pub skipped: Vec<Skipped>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlanOptions {
    /// The user explicitly allowed hiding the native taskbar while the FRISTY
    /// taskbar is running.
    pub allow_hide_native_taskbar: bool,
    /// The user allowed the unofficial live-wallpaper desktop layer.
    pub allow_live_wallpaper_layer: bool,
    /// The user allowed colour/transparency effects on the Windows taskbar.
    #[serde(default)]
    pub allow_native_taskbar_effect: bool,
}

fn dw(b: bool) -> RegData {
    RegData::Dword(b as u32)
}

/// The 8-shade accent palette Windows 11 stores in `AccentPalette`
/// (3 lighter shades, the base, 3 darker shades, and a deep shade), each
/// as R,G,B,0. The taskbar and Start use the darker shades in dark mode.
pub fn accent_palette(c: crate::color::Color) -> [crate::color::Color; 8] {
    use crate::color::Color;
    let w = Color::WHITE;
    let b = Color::BLACK;
    [c.mix(w, 0.60), c.mix(w, 0.40), c.mix(w, 0.20), c, c.mix(b, 0.25), c.mix(b, 0.45), c.mix(b, 0.65), c.mix(b, 0.80)]
}

pub fn accent_palette_bytes(c: crate::color::Color) -> Vec<u8> {
    accent_palette(c).iter().flat_map(|s| [s.r, s.g, s.b, 0]).collect()
}

/// Native settings actually applied: when the *Windows taskbar* is the target
/// and the user picked a taskbar colour, colour the real taskbar through
/// Windows' official route (accent colour on taskbar + dark Windows mode),
/// which works on every Windows 11 build without any unofficial mechanism.
pub fn effective_native(theme: &Theme) -> crate::theme::NativeSettings {
    let mut n = theme.native.clone();
    let tb = &theme.taskbar;
    let d = crate::theme::TaskbarConfig::default();
    let colour_changed = tb.surface.background != d.surface.background || tb.surface.material != d.surface.material && tb.surface.material == crate::theme::Material::Gradient;
    if !tb.use_fristy_taskbar && colour_changed {
        let c = if tb.surface.material == crate::theme::Material::Gradient { tb.surface.gradient.from } else { tb.surface.background };
        if c.is_dark() || c.luminance() < 0.45 {
            // Windows can colour its taskbar only in dark Windows mode
            n.accent_color = Some(c.with_alpha(255));
            n.accent_on_taskbar = Some(true);
            n.system_dark_mode = Some(true);
        } else {
            // light designs: Windows' own light, translucent taskbar
            n.system_dark_mode = Some(false);
            n.accent_on_taskbar = Some(false);
            n.transparency_effects = Some(true);
        }
    }
    if !tb.use_fristy_taskbar && matches!(tb.surface.material, crate::theme::Material::Transparent | crate::theme::Material::Blur | crate::theme::Material::Acrylic | crate::theme::Material::Mica) && n.transparency_effects.is_none() {
        n.transparency_effects = Some(true);
    }
    n
}

pub fn plan(theme: &Theme, caps: &Capabilities, opts: &PlanOptions) -> ApplyPlan {
    let mut p = ApplyPlan::default();
    let n_eff = effective_native(theme);
    let n = &n_eff;
    let mut color_changed = false;
    let reg = |p: &mut ApplyPlan, key: &str, name: &str, data: RegData| {
        debug_assert!(is_allowed_write(key, name, &data), "planner produced non-allowlisted write {key}\\{name}");
        p.ops.push(Op::SetRegistry { key: key.into(), name: name.into(), data });
    };
    let gate = |p: &mut ApplyPlan, f: Feature, setting: &str| -> bool {
        match caps.get(f) {
            Support::Unsupported { reason } => {
                p.skipped.push(Skipped { setting: setting.into(), reason });
                false
            }
            _ => true,
        }
    };

    if let Some(v) = n.apps_dark_mode {
        if gate(&mut p, Feature::DarkMode, "native.apps_dark_mode") {
            reg(&mut p, PERSONALIZE, "AppsUseLightTheme", dw(!v));
            color_changed = true;
        }
    }
    if let Some(v) = n.system_dark_mode {
        if gate(&mut p, Feature::DarkMode, "native.system_dark_mode") {
            reg(&mut p, PERSONALIZE, "SystemUsesLightTheme", dw(!v));
            color_changed = true;
        }
    }
    if let Some(v) = n.transparency_effects {
        if gate(&mut p, Feature::TransparencyEffects, "native.transparency_effects") {
            reg(&mut p, PERSONALIZE, "EnableTransparency", dw(v));
            color_changed = true;
        }
    }
    if let Some(c) = n.accent_color {
        if gate(&mut p, Feature::AccentColor, "native.accent_color") {
            let opaque = c.with_alpha(0xff);
            reg(&mut p, DWM, "AccentColor", RegData::Dword(opaque.to_abgr_u32()));
            reg(&mut p, EXPLORER_ACCENT, "AccentColorMenu", RegData::Dword(opaque.to_abgr_u32()));
            // ColorizationColor is ARGB with ~0xC4 alpha, as Settings writes it.
            let argb = 0xC4u32 << 24 | (opaque.r as u32) << 16 | (opaque.g as u32) << 8 | opaque.b as u32;
            reg(&mut p, DWM, "ColorizationColor", RegData::Dword(argb));
            // Windows 11 paints Start/taskbar from the palette, not AccentColorMenu alone.
            reg(&mut p, EXPLORER_ACCENT, "AccentPalette", RegData::Binary(accent_palette_bytes(opaque)));
            reg(&mut p, EXPLORER_ACCENT, "StartColorMenu", RegData::Dword(accent_palette(opaque)[5].with_alpha(255).to_abgr_u32()));
            color_changed = true;
        }
    }
    if let Some(v) = n.accent_on_taskbar {
        if v && n.system_dark_mode == Some(false) {
            p.skipped.push(Skipped { setting: "native.accent_on_taskbar".into(), reason: "Windows only shows the accent on Start and taskbar in dark Windows mode".into() });
        } else if gate(&mut p, Feature::AccentColor, "native.accent_on_taskbar") {
            reg(&mut p, PERSONALIZE, "ColorPrevalence", dw(v));
            color_changed = true;
        }
    }
    if let Some(v) = n.accent_on_title_bars {
        if gate(&mut p, Feature::AccentColor, "native.accent_on_title_bars") {
            reg(&mut p, DWM, "ColorPrevalence", dw(v));
            color_changed = true;
        }
    }
    if let Some(a) = n.taskbar_alignment {
        match a {
            Alignment::Right => p.skipped.push(Skipped {
                setting: "native.taskbar_alignment".into(),
                reason: match caps.get(Feature::NativeTaskbarAlignRight) {
                    Support::Unsupported { reason } => reason,
                    _ => "unsupported".into(),
                },
            }),
            _ if gate(&mut p, Feature::NativeTaskbarAlignLeftCenter, "native.taskbar_alignment") => {
                reg(&mut p, EXPLORER_ADV, "TaskbarAl", RegData::Dword((a == Alignment::Center) as u32));
                p.ops.push(Op::BroadcastTraySettings);
            }
            _ => {}
        }
    }
    if let Some(v) = n.taskbar_auto_hide {
        if gate(&mut p, Feature::NativeTaskbarAutoHide, "native.taskbar_auto_hide") {
            p.ops.push(Op::SetNativeAutoHide { enabled: v });
        }
    }
    if let Some(w) = &n.wallpaper {
        if gate(&mut p, Feature::StaticWallpaperPerMonitor, "native.wallpaper") {
            p.ops.push(Op::SetWallpaper { resource: w.clone() });
        }
    }
    if let Some(s) = &n.cursor_scheme {
        if gate(&mut p, Feature::CursorSchemes, "native.cursor_scheme") {
            reg(&mut p, CURSORS, "", RegData::String(s.clone()));
            p.ops.push(Op::ReloadCursors);
        }
    }
    if let Some(s) = &n.sound_scheme {
        if gate(&mut p, Feature::SoundSchemes, "native.sound_scheme") {
            reg(&mut p, SOUND_SCHEMES, "", RegData::String(s.clone()));
        }
    }
    if color_changed {
        p.ops.push(Op::BroadcastColorChange);
    }

    // ---- FRISTY components -------------------------------------------------
    let tb = &theme.taskbar;
    if tb.use_fristy_taskbar && gate(&mut p, Feature::FristyTaskbar, "taskbar.use_fristy_taskbar") {
        p.ops.push(Op::StartComponent { component: Component::Taskbar });
        if opts.allow_hide_native_taskbar && caps.usable(Feature::HideNativeTaskbar) {
            p.ops.push(Op::HideNativeTaskbar);
            p.notes.push("The Windows taskbar is hidden (not removed) while the FRISTY taskbar runs. Press Ctrl+Alt+Shift+F12 to restore it instantly.".into());
        } else if tb.edge == Edge::Bottom {
            p.notes.push("The FRISTY taskbar reserves its own screen edge; the Windows taskbar stays visible. Enable 'Hide Windows taskbar' to show only the FRISTY taskbar.".into());
        }
        // the Windows taskbar keeps its own look while FRISTY's is in use
        native_reset(&mut p);
    } else {
        p.ops.push(Op::StopComponent { component: Component::Taskbar });
        p.ops.push(Op::ShowNativeTaskbar);
        // Customize the real Windows taskbar wherever technically possible.
        let np = crate::native_taskbar::derive(tb, caps.version);
        let customised = np.effect.mode != crate::theme::NativeTaskbarMode::Normal && *tb != crate::theme::TaskbarConfig::default() || !np.shape.is_full() || np.start_overlay || np.clock_overlay;
        let fx = n.taskbar_effect.unwrap_or(np.effect);
        if !caps.usable(Feature::NativeTaskbarComposition) {
            p.skipped.push(Skipped { setting: "taskbar (Windows)".into(), reason: reason_of(caps, Feature::NativeTaskbarComposition) });
        } else if (customised || n.taskbar_effect.is_some()) && !opts.allow_native_taskbar_effect {
            p.skipped.push(Skipped { setting: "taskbar (Windows)".into(), reason: "Turn on 'Customize the Windows taskbar' on the Taskbar page to apply these looks to the real Windows taskbar".into() });
            native_reset(&mut p);
        } else if customised || n.taskbar_effect.is_some() {
            p.ops.push(Op::SetNativeTaskbarEffect { effect: fx });
            p.ops.push(Op::SetNativeTaskbarShape { shape: np.shape });
            p.ops.push(if np.start_overlay { Op::StartComponent { component: Component::StartOverlay } } else { Op::StopComponent { component: Component::StartOverlay } });
            p.ops.push(if np.clock_overlay { Op::StartComponent { component: Component::ClockOverlay } } else { Op::StopComponent { component: Component::ClockOverlay } });
            if let Some(si) = np.legacy_size {
                reg(&mut p, EXPLORER_ADV, "TaskbarSi", RegData::Dword(si));
                p.notes.push("Taskbar size on Windows 11 21H2 takes effect after you restart Explorer (Taskbar page → Restart Explorer) or sign out.".into());
            }
            for (o, why) in np.needs_fristy_taskbar {
                p.skipped.push(Skipped { setting: format!("taskbar.{}", serde_json::to_value(o).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()), reason: format!("{why}. Switch to the FRISTY taskbar to get this.") });
            }
        } else {
            native_reset(&mut p);
        }
    }
    for (on, c, f) in [
        (theme.start_menu.enabled, Component::StartMenu, Feature::StartMenuReplacement),
        (theme.dock.enabled, Component::Dock, Feature::Dock),
        (theme.island.enabled, Component::Island, Feature::DynamicIsland),
        (!theme.widgets.is_empty(), Component::Widgets, Feature::DesktopWidgets),
    ] {
        if on && caps.usable(f) {
            p.ops.push(Op::StartComponent { component: c });
        } else {
            p.ops.push(Op::StopComponent { component: c });
        }
    }
    let live = theme.wallpaper.as_deref().map(|w| w.contains("/live/") || w.ends_with(".mp4") || w.ends_with(".html")).unwrap_or(false);
    if live {
        if opts.allow_live_wallpaper_layer && caps.usable(Feature::LiveWallpaperBehindIcons) {
            p.ops.push(Op::StartComponent { component: Component::LiveWallpaper });
        } else {
            p.skipped.push(Skipped { setting: "wallpaper".into(), reason: "Live wallpapers need the desktop-layer permission in Settings → Wallpapers".into() });
        }
    } else {
        p.ops.push(Op::StopComponent { component: Component::LiveWallpaper });
    }
    p
}

/// Return the Windows taskbar to its own look (effect, shape, overlays).
fn native_reset(p: &mut ApplyPlan) {
    p.ops.push(Op::SetNativeTaskbarEffect { effect: crate::apply::normal_effect() });
    p.ops.push(Op::SetNativeTaskbarShape { shape: crate::native_taskbar::NativeTaskbarShape::FULL });
    p.ops.push(Op::StopComponent { component: Component::StartOverlay });
    p.ops.push(Op::StopComponent { component: Component::ClockOverlay });
}

fn reason_of(caps: &Capabilities, f: Feature) -> String {
    match caps.get(f) {
        Support::Unsupported { reason } => reason,
        Support::Unofficial { note } => note,
        _ => "not applicable".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::{detect, WindowsVersion};
    use crate::presets::builtin_themes;

    fn caps() -> Capabilities {
        detect(WindowsVersion::new(22631), true)
    }

    #[test]
    fn every_preset_plans_only_allowlisted_writes() {
        for t in builtin_themes() {
            let p = plan(&t, &caps(), &PlanOptions { allow_hide_native_taskbar: true, allow_live_wallpaper_layer: true, allow_native_taskbar_effect: true });
            for op in &p.ops {
                if let Op::SetRegistry { key, name, data } = op {
                    assert!(is_allowed_write(key, name, data), "{}: {key}\\{name}", t.id);
                }
            }
        }
    }

    #[test]
    fn allowlist_rejects_everything_else() {
        assert!(!is_allowed_write(r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA", &RegData::Dword(0)));
        assert!(!is_allowed_write(r"Software\Policies\Microsoft\Windows Defender", "DisableAntiSpyware", &RegData::Dword(1)));
        assert!(!is_allowed_write(PERSONALIZE, "AppsUseLightTheme", &RegData::Dword(7)));
        assert!(!is_allowed_write(EXPLORER_ADV, "TaskbarAl", &RegData::Dword(2)));
        assert!(!is_allowed_write(CURSORS, "", &RegData::String("..\\..\\evil;cmd".into())));
        assert!(is_allowed_write(EXPLORER_ADV, "taskbaral", &RegData::Dword(0)));
        assert!(is_allowed_write(CURSORS, "Arrow", &RegData::String(r"%SystemRoot%\cursors\aero_arrow.cur".into())));
        assert!(!is_allowed_write(CURSORS, "Arrow", &RegData::String(r"C:\Users\x\evil.exe".into())));
        assert!(!is_allowed_write(CURSORS, "Arrow", &RegData::String(r"C:\Windows\Cursors\..\System32\x.cur".into())));
        assert!(is_allowed_write(CURSORS, "CursorBaseSize", &RegData::Dword(48)));
        assert!(!is_allowed_write(CURSORS, "CursorBaseSize", &RegData::Dword(4)));
        let ev = r"AppEvents\Schemes\Apps\.Default\Notification.Default\.Current";
        assert!(is_allowed_write(ev, "", &RegData::String(r"C:\Users\me\AppData\Local\FRISTY\library\sounds\p\1.0.0\ding.wav".into())));
        assert!(is_allowed_write(ev, "", &RegData::String(String::new())));
        assert!(!is_allowed_write(ev, "", &RegData::String(r"\\server\x.wav".into())));
        assert!(!is_allowed_write(r"AppEvents\Schemes\Apps\Explorer\Navigating\.Current", "", &RegData::String(String::new())));
    }

    #[test]
    fn right_alignment_is_skipped_with_reason() {
        let mut t = Theme::default();
        t.native.taskbar_alignment = Some(Alignment::Right);
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(p.skipped.iter().any(|s| s.setting == "native.taskbar_alignment"));
        assert!(!p.ops.iter().any(|o| matches!(o, Op::SetRegistry { name, .. } if name == "TaskbarAl")));
    }

    #[test]
    fn dark_mode_inverts_light_flag_and_broadcasts() {
        let mut t = Theme::default();
        t.native.apps_dark_mode = Some(true);
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(p.ops.contains(&Op::SetRegistry { key: PERSONALIZE.into(), name: "AppsUseLightTheme".into(), data: RegData::Dword(0) }));
        assert!(p.ops.contains(&Op::BroadcastColorChange));
    }

    #[test]
    fn native_taskbar_not_hidden_without_consent() {
        let mut t = Theme::default();
        t.taskbar.use_fristy_taskbar = true;
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(!p.ops.contains(&Op::HideNativeTaskbar));
        assert!(p.ops.contains(&Op::StartComponent { component: Component::Taskbar }));
        let p = plan(&t, &caps(), &PlanOptions { allow_hide_native_taskbar: true, ..Default::default() });
        assert!(p.ops.contains(&Op::HideNativeTaskbar));
    }

    #[test]
    fn visual_taskbar_settings_without_fristy_taskbar_are_reported() {
        let mut t = Theme::default();
        t.taskbar.edge = Edge::Top;
        t.taskbar.surface.glow = 10;
        let p = plan(&t, &caps(), &PlanOptions { allow_native_taskbar_effect: true, ..Default::default() });
        assert!(p.skipped.iter().any(|s| s.setting == "taskbar.position"));
        assert!(p.ops.contains(&Op::ShowNativeTaskbar));
    }

    #[test]
    fn windows_taskbar_customisation_requires_consent_and_maps_options() {
        use crate::theme::{Material, NativeTaskbarMode, TaskbarStyle};
        let mut t = Theme::default();
        t.taskbar.surface.material = Material::Acrylic;
        t.taskbar.style = TaskbarStyle::Floating;
        t.taskbar.surface.corner_radius = 12;
        t.taskbar.icon_spacing = 20;
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(p.ops.contains(&Op::SetNativeTaskbarEffect { effect: crate::apply::normal_effect() }), "without consent the Windows taskbar keeps its look");
        assert!(p.skipped.iter().any(|s| s.setting == "taskbar (Windows)"));
        let p = plan(&t, &caps(), &PlanOptions { allow_native_taskbar_effect: true, ..Default::default() });
        assert!(p.ops.iter().any(|o| matches!(o, Op::SetNativeTaskbarEffect { effect } if effect.mode == NativeTaskbarMode::Acrylic)));
        assert!(p.ops.iter().any(|o| matches!(o, Op::SetNativeTaskbarShape { shape } if shape.corner_radius == 12 && shape.margin > 0)));
        assert!(p.skipped.iter().any(|s| s.setting == "taskbar.icon_spacing"));
        // switching to the FRISTY taskbar resets the Windows taskbar's look
        t.taskbar.use_fristy_taskbar = true;
        let p = plan(&t, &caps(), &PlanOptions { allow_native_taskbar_effect: true, ..Default::default() });
        assert!(p.ops.contains(&Op::SetNativeTaskbarShape { shape: crate::native_taskbar::NativeTaskbarShape::FULL }));
    }

    #[test]
    fn taskbar_colour_uses_official_accent_route() {
        let mut t = Theme::default();
        t.taskbar.surface.background = crate::color::Color::rgb(200, 20, 60);
        // works without the unofficial-effects consent
        let p = plan(&t, &caps(), &PlanOptions::default());
        let has = |name: &str| p.ops.iter().any(|o| matches!(o, Op::SetRegistry { name: n, .. } if n == name));
        assert!(has("AccentPalette") && has("AccentColorMenu") && has("StartColorMenu") && has("ColorPrevalence") && has("SystemUsesLightTheme"));
        for o in &p.ops {
            if let Op::SetRegistry { key, name, data } = o {
                assert!(is_allowed_write(key, name, data), "{name}");
            }
        }
        assert!(p.ops.contains(&Op::SetRegistry { key: PERSONALIZE.into(), name: "ColorPrevalence".into(), data: RegData::Dword(1) }));
        // FRISTY taskbar target leaves Windows' accent alone
        t.taskbar.use_fristy_taskbar = true;
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(!p.ops.iter().any(|o| matches!(o, Op::SetRegistry { name, .. } if name == "AccentPalette")));
    }

    #[test]
    fn light_colour_uses_windows_light_taskbar() {
        let mut t = Theme::default();
        t.taskbar.surface.background = crate::color::Color::rgb(235, 235, 240);
        let p = plan(&t, &caps(), &PlanOptions::default());
        assert!(p.ops.contains(&Op::SetRegistry { key: PERSONALIZE.into(), name: "SystemUsesLightTheme".into(), data: RegData::Dword(1) }));
        assert!(!p.ops.iter().any(|o| matches!(o, Op::SetRegistry { name, .. } if name == "AccentPalette")));
    }

    #[test]
    fn palette_bytes_shape() {
        let b = accent_palette_bytes(crate::color::Color::rgb(0, 120, 215));
        assert_eq!(b.len(), 32);
        assert_eq!(&b[12..16], &[0, 120, 215, 0]);
        assert!(!is_allowed_write(EXPLORER_ACCENT, "AccentPalette", &RegData::Binary(vec![0; 31])));
    }

    #[test]
    fn legacy_size_only_on_21h2() {
        let mut t = Theme::default();
        t.taskbar.height = 36;
        t.taskbar.surface.material = crate::theme::Material::Blur;
        let o = PlanOptions { allow_native_taskbar_effect: true, ..Default::default() };
        let p = plan(&t, &detect(WindowsVersion::new(22000), true), &o);
        assert!(p.ops.iter().any(|x| matches!(x, Op::SetRegistry { name, .. } if name == "TaskbarSi")));
        let p = plan(&t, &caps(), &o);
        assert!(!p.ops.iter().any(|x| matches!(x, Op::SetRegistry { name, .. } if name == "TaskbarSi")));
    }

    #[test]
    fn unsupported_os_does_nothing_native() {
        let mut t = Theme::default();
        t.native.apps_dark_mode = Some(true);
        let p = plan(&t, &detect(WindowsVersion::new(19045), true), &PlanOptions::default());
        assert!(!p.ops.iter().any(|o| o.touches_windows()));
        assert!(!p.skipped.is_empty());
    }
}
