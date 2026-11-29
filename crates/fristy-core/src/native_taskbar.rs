//! Translate the taskbar designer's settings onto the **real Windows 11
//! taskbar** wherever technically possible, build by build, and report every
//! option that needs FRISTY's alternative implementation (and why).
//!
//! Mechanisms (none modify system files or inject code into Explorer):
//!
//! | Option | Mechanism on the Windows taskbar |
//! |---|---|
//! | transparency, opacity, colour, blur, acrylic/glass | `SetWindowCompositionAttribute` accent policy (unofficial) |
//! | rounded corners, floating, narrower width | window region (`SetWindowRgn`, unofficial) |
//! | alignment, auto-hide | documented settings (`TaskbarAl`, `ABM_SETSTATE`) |
//! | custom Start button, custom clock | FRISTY overlay windows placed over the native element (located with UI Automation) |
//! | height / small icons on 21H2 | `TaskbarSi` (applies after Explorer restart) |
//! | gradients, height & icon size on 22H2+, icon spacing | not possible natively → FRISTY taskbar |

use crate::capability::{Capabilities, Feature, WindowsVersion};
use crate::color::Color;
use crate::theme::{Alignment, Edge, Material, NativeTaskbarEffect, NativeTaskbarMode, TaskbarConfig, TaskbarStyle, Theme};
use serde::{Deserialize, Serialize};

/// Region-based shape for the Windows taskbar window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeTaskbarShape {
    /// px (logical) corner radius; 0 = square
    pub corner_radius: u8,
    /// px gap to the screen edges (floating look); 0 = docked
    pub margin: u8,
    /// visible width in % of the monitor (100 = full)
    pub width_percent: u8,
}

impl NativeTaskbarShape {
    pub const FULL: NativeTaskbarShape = NativeTaskbarShape { corner_radius: 0, margin: 0, width_percent: 100 };
    pub fn is_full(&self) -> bool {
        *self == Self::FULL
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum NativeOption {
    Transparency,
    Opacity,
    Blur,
    Acrylic,
    Color,
    Gradient,
    RoundedCorners,
    Floating,
    Width,
    Height,
    IconSize,
    IconSpacing,
    Alignment,
    AutoHide,
    StartButton,
    Clock,
    Position,
    Indicators,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum OptionSupport {
    /// Applied to the Windows taskbar immediately.
    Native { mechanism: String },
    /// Applied to the Windows taskbar, with a caveat.
    Partial { mechanism: String, caveat: String },
    /// Applied to the Windows taskbar but needs Explorer to restart.
    NeedsExplorerRestart { mechanism: String },
    /// Only through a FRISTY alternative (overlay or FRISTY taskbar).
    Alternative { alternative: String, reason: String },
}

pub fn option_support(o: NativeOption, v: WindowsVersion) -> OptionSupport {
    use NativeOption::*;
    use OptionSupport::*;
    let xaml = v.build >= 22621; // 22H2+: XAML taskbar draws its own background
    let comp = |what: &str| {
        if xaml {
            Partial {
                mechanism: format!("{what} via window composition"),
                caveat: "On Windows 11 22H2 and later Explorer's own XAML background can partly cover the effect. Covering it fully would require injecting code into Explorer, which FRISTY does not do. Choose 'FRISTY taskbar' for a guaranteed result.".into(),
            }
        } else {
            Native { mechanism: format!("{what} via window composition") }
        }
    };
    let fristy = |r: &str| Alternative { alternative: "FRISTY taskbar".into(), reason: r.into() };
    match o {
        Transparency => if xaml {
            Partial { mechanism: "Windows transparency effects + window composition".into(), caveat: "On Windows 11 22H2 and later the taskbar stays mostly opaque: Explorer draws its own background over the effect, and removing it would require injecting code into Explorer. For a fully transparent taskbar use the FRISTY taskbar (it can hide the Windows one).".into() }
        } else {
            Native { mechanism: "Window composition".into() }
        },
        Opacity => comp("Opacity"),
        Blur => comp("Background blur"),
        Acrylic => comp("Acrylic/glass"),
        Color => Native { mechanism: "Windows accent colour on Start and taskbar (official; switches Windows to dark mode, which Windows requires for a coloured taskbar)".into() },
        Gradient => fristy("Windows can tint its taskbar with one colour only; gradients use the first colour natively"),
        RoundedCorners => Partial { mechanism: "Window region".into(), caveat: "Corners are clipped, not anti-aliased; jump lists and previews are unaffected".into() },
        Floating => Partial { mechanism: "Window region (inset from the screen edges)".into(), caveat: "Maximised windows still stop at the full taskbar height".into() },
        Width => fristy("Windows keeps the tray and clock at the right edge of the screen, so its taskbar can't be made narrower without cutting them off"),
        Height | IconSize => {
            if v.build >= 22000 && v.build < 22621 {
                NeedsExplorerRestart { mechanism: "TaskbarSi setting (small / medium / large)".into() }
            } else {
                fristy("Windows 11 22H2+ removed taskbar size settings")
            }
        }
        IconSpacing => fristy("Windows has no icon spacing setting"),
        Alignment => Native { mechanism: "Windows setting TaskbarAl (left / centre)".into() },
        AutoHide => Native { mechanism: "SHAppBarMessage(ABM_SETSTATE)".into() },
        StartButton => Alternative { alternative: "FRISTY Start button overlay".into(), reason: "The Start button is drawn inside Explorer; FRISTY places its own button over it instead of modifying Explorer".into() },
        Clock => Alternative { alternative: "FRISTY clock overlay".into(), reason: "The clock is drawn inside Explorer; FRISTY places its own clock over it".into() },
        Position => fristy("Windows 11 does not support moving its taskbar to the top or sides"),
        Indicators => fristy("Running-app indicators are drawn inside Explorer"),
    }
}

pub fn support_table(v: WindowsVersion) -> Vec<(NativeOption, OptionSupport)> {
    use NativeOption::*;
    [Transparency, Opacity, Blur, Acrylic, Color, Gradient, RoundedCorners, Floating, Width, Height, IconSize, IconSpacing, Alignment, AutoHide, StartButton, Clock, Position, Indicators]
        .into_iter()
        .map(|o| (o, option_support(o, v)))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeTaskbarPlan {
    pub effect: NativeTaskbarEffect,
    pub shape: NativeTaskbarShape,
    pub start_overlay: bool,
    pub clock_overlay: bool,
    /// TaskbarSi value for 21H2 (0 small, 1 medium, 2 large)
    pub legacy_size: Option<u32>,
    /// Options the user changed that the Windows taskbar cannot show.
    pub needs_fristy_taskbar: Vec<(NativeOption, String)>,
}

/// Derive what to apply to the Windows taskbar from the designer settings.
pub fn derive(t: &TaskbarConfig, v: WindowsVersion) -> NativeTaskbarPlan {
    let d = TaskbarConfig::default();
    let s = &t.surface;
    let alpha = ((s.opacity as u32 * 255) / 100) as u8;
    let mut needs = Vec::new();
    let mut note = |o: NativeOption| {
        if let OptionSupport::Alternative { reason, .. } = option_support(o, v) {
            needs.push((o, reason));
        }
    };
    let mode = match s.material {
        Material::Transparent if s.opacity == 0 => NativeTaskbarMode::Clear,
        Material::Transparent => NativeTaskbarMode::Clear,
        Material::Blur => NativeTaskbarMode::Blur,
        Material::Acrylic | Material::Mica => NativeTaskbarMode::Acrylic,
        Material::Solid if s.opacity >= 100 => NativeTaskbarMode::Opaque,
        Material::Solid => NativeTaskbarMode::Clear,
        Material::Gradient => {
            note(NativeOption::Gradient);
            NativeTaskbarMode::Acrylic
        }
    };
    let base = if s.material == Material::Gradient { s.gradient.from } else { s.background };
    let color = Color { a: if s.material == Material::Gradient { base.a.min(alpha.max(1)) } else { alpha }, ..base };
    let floating = matches!(t.style, TaskbarStyle::Floating | TaskbarStyle::Compact | TaskbarStyle::Segmented);
    let shape = NativeTaskbarShape {
        corner_radius: s.corner_radius,
        margin: if floating { t.margin } else { 0 },
        // Windows keeps the tray and clock at the screen edge, so a narrower
        // region would cut them off: the Windows taskbar always keeps its width.
        width_percent: 100,
    };
    if t.edge != Edge::Bottom {
        note(NativeOption::Position);
    }
    let legacy_size = if (t.height != d.height || t.icon_size != d.icon_size) && v.build >= 22000 && v.build < 22621 {
        Some(if t.height <= 40 || t.icon_size <= 18 { 0 } else if t.height <= 56 { 1 } else { 2 })
    } else {
        if t.height != d.height {
            note(NativeOption::Height);
        }
        if t.icon_size != d.icon_size {
            note(NativeOption::IconSize);
        }
        None
    };
    if t.icon_spacing != d.icon_spacing {
        note(NativeOption::IconSpacing);
    }
    if t.indicator != d.indicator || t.indicator_color.is_some() {
        note(NativeOption::Indicators);
    }
    let _ = Alignment::Center;
    NativeTaskbarPlan {
        effect: NativeTaskbarEffect { mode, color },
        shape,
        start_overlay: t.start_button_icon.is_some(),
        clock_overlay: t.clock != d.clock,
        legacy_size,
        needs_fristy_taskbar: needs,
    }
}

/// Convenience for the theme: is there anything to do on the native taskbar?
pub fn wants_native_changes(theme: &Theme) -> bool {
    let p = derive(&theme.taskbar, WindowsVersion::new(22631));
    p.effect.mode != NativeTaskbarMode::Normal || !p.shape.is_full() || p.start_overlay || p.clock_overlay
}

pub fn usable(caps: &Capabilities) -> bool {
    caps.usable(Feature::NativeTaskbarComposition)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Surface;

    #[test]
    fn transparent_and_acrylic_map_to_composition() {
        let mut t = TaskbarConfig::default();
        t.surface = Surface { material: Material::Transparent, opacity: 0, ..Surface::default() };
        let p = derive(&t, WindowsVersion::new(22631));
        assert_eq!(p.effect.mode, NativeTaskbarMode::Clear);
        assert_eq!(p.effect.color.a, 0);
        t.surface = Surface { material: Material::Acrylic, opacity: 60, background: Color::rgb(10, 0, 30), ..Surface::default() };
        let p = derive(&t, WindowsVersion::new(22631));
        assert_eq!(p.effect.mode, NativeTaskbarMode::Acrylic);
        assert_eq!(p.effect.color, Color::rgba(10, 0, 30, 153));
    }

    #[test]
    fn floating_maps_to_region_and_gradient_is_reported() {
        let mut t = TaskbarConfig { style: TaskbarStyle::Floating, margin: 10, width_percent: 60, ..Default::default() };
        t.surface.corner_radius = 14;
        t.surface.material = Material::Gradient;
        let p = derive(&t, WindowsVersion::new(22631));
        assert_eq!(p.shape, NativeTaskbarShape { corner_radius: 14, margin: 10, width_percent: 100 });
        assert!(p.needs_fristy_taskbar.iter().any(|(o, _)| *o == NativeOption::Gradient));
    }

    #[test]
    fn height_depends_on_build() {
        let t = TaskbarConfig { height: 36, icon_size: 16, ..Default::default() };
        let p21 = derive(&t, WindowsVersion::new(22000));
        assert_eq!(p21.legacy_size, Some(0));
        assert!(p21.needs_fristy_taskbar.is_empty());
        let p23 = derive(&t, WindowsVersion::new(22631));
        assert_eq!(p23.legacy_size, None);
        assert!(p23.needs_fristy_taskbar.iter().any(|(o, _)| *o == NativeOption::Height));
        assert!(matches!(option_support(NativeOption::Blur, WindowsVersion::new(22000)), OptionSupport::Native { .. }));
        assert!(matches!(option_support(NativeOption::Blur, WindowsVersion::new(26100)), OptionSupport::Partial { .. }));
    }

    #[test]
    fn overlays_only_when_customised() {
        let mut t = TaskbarConfig::default();
        assert!(!derive(&t, WindowsVersion::new(22631)).start_overlay);
        t.start_button_icon = Some("fristy://icons/start/orb".into());
        t.clock.show_seconds = true;
        let p = derive(&t, WindowsVersion::new(22631));
        assert!(p.start_overlay && p.clock_overlay);
    }

    #[test]
    fn table_covers_all_options() {
        assert_eq!(support_table(WindowsVersion::new(22631)).len(), 18);
    }
}
