//! Windows build detection results → what FRISTY can do on this machine and
//! *how* (native supported API, independent FRISTY component, unofficial
//! mechanism, or not at all). This drives both the UI ("why is this greyed
//! out?") and the apply planner.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    /// Update build revision, 0 if unknown.
    pub ubr: u32,
}

impl WindowsVersion {
    pub const fn new(build: u32) -> Self {
        Self { major: 10, minor: 0, build, ubr: 0 }
    }
    pub fn is_windows11(&self) -> bool {
        self.major == 10 && self.build >= 22000
    }
    pub fn marketing_name(&self) -> &'static str {
        match self.build {
            b if b >= 26200 => "Windows 11 25H2 or later",
            b if b >= 26100 => "Windows 11 24H2",
            b if b >= 22631 => "Windows 11 23H2",
            b if b >= 22621 => "Windows 11 22H2",
            b if b >= 22000 => "Windows 11 21H2",
            _ => "Unsupported (not Windows 11)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Support {
    /// Documented Windows API or per-user setting.
    Native,
    /// Provided by an independent FRISTY window; Windows itself is untouched.
    FristyComponent,
    /// Works through an undocumented but non-invasive mechanism; may break
    /// with Windows updates. Always opt-in, always reversible.
    Unofficial { note: String },
    Unsupported { reason: String },
}

impl Support {
    pub fn usable(&self) -> bool {
        !matches!(self, Support::Unsupported { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    DarkMode,
    AccentColor,
    TransparencyEffects,
    NativeTaskbarAlignLeftCenter,
    NativeTaskbarAlignRight,
    NativeTaskbarAutoHide,
    NativeTaskbarTopOrSide,
    NativeTaskbarCustomColor,
    NativeTaskbarSize,
    NativeTaskbarComposition,
    FristyTaskbar,
    FristyTaskbarAppBar,
    HideNativeTaskbar,
    MicaOnFristyWindows,
    AcrylicOnFristyWindows,
    RoundedCornersOnFristyWindows,
    StartMenuReplacement,
    Dock,
    DynamicIsland,
    DesktopWidgets,
    StaticWallpaperPerMonitor,
    LiveWallpaperBehindIcons,
    FullscreenDetection,
    WindowEnumeration,
    WindowThumbnails,
    VirtualDesktopEnumeration,
    MediaSessions,
    NotificationListener,
    CursorSchemes,
    SoundSchemes,
    ContextMenuClassic,
    ContextMenuModern,
    GpuUsage,
    Temperatures,
    Fps,
    ThirdPartyTitleBarColors,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityEntry {
    pub feature: Feature,
    pub support: Support,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub version: WindowsVersion,
    pub is_64bit: bool,
    pub entries: Vec<CapabilityEntry>,
}

impl Capabilities {
    pub fn get(&self, f: Feature) -> Support {
        self.entries
            .iter()
            .find(|e| e.feature == f)
            .map(|e| e.support.clone())
            .unwrap_or(Support::Unsupported { reason: "unknown feature".into() })
    }
    pub fn usable(&self, f: Feature) -> bool {
        self.get(f).usable()
    }
}

fn uns(r: &str) -> Support {
    Support::Unsupported { reason: r.into() }
}
fn unofficial(n: &str) -> Support {
    Support::Unofficial { note: n.into() }
}

/// Pure mapping from OS version to the capability matrix. Kept separate from
/// detection so it can be unit-tested for every relevant build.
pub fn detect(version: WindowsVersion, is_64bit: bool) -> Capabilities {
    use Feature::*;
    use Support::*;
    let w11 = version.is_windows11();
    let b = version.build;
    let mut e = vec![
        (DarkMode, Native),
        (AccentColor, Native),
        (TransparencyEffects, Native),
        (NativeTaskbarAlignLeftCenter, Native),
        (NativeTaskbarAlignRight, uns("Windows offers only left or centre alignment; use the FRISTY taskbar for right alignment")),
        (NativeTaskbarAutoHide, Native),
        (NativeTaskbarTopOrSide, uns("Windows 11 does not support moving its taskbar; the FRISTY taskbar provides top and side positions")),
        (
            NativeTaskbarCustomColor,
            unofficial("Colour, opacity, blur and acrylic are applied to the Windows taskbar through window composition (see NativeTaskbarComposition); gradients need the FRISTY taskbar"),
        ),
        (NativeTaskbarSize, uns("Windows 11 removed taskbar size settings; the FRISTY taskbar supports 24–96 px")),
        (
            NativeTaskbarComposition,
            unofficial("Applies transparency/blur/acrylic/tint to the Windows taskbar window with SetWindowCompositionAttribute (undocumented, no code injection). On Windows 11 22H2+ Explorer's XAML layer can partly cover the effect; FRISTY re-applies it when Explorer resets it, and removing it restores Windows' look"),
        ),
        (FristyTaskbar, FristyComponent),
        (FristyTaskbarAppBar, Native),
        (
            HideNativeTaskbar,
            unofficial("Hides the Explorer taskbar window with ShowWindow; Explorer keeps running and the watchdog shows it again on exit or crash"),
        ),
        (MicaOnFristyWindows, if b >= 22621 { Native } else { uns("DWMWA_SYSTEMBACKDROP_TYPE requires Windows 11 22H2 (build 22621)") }),
        (AcrylicOnFristyWindows, if b >= 22621 { Native } else { FristyComponent }),
        (RoundedCornersOnFristyWindows, Native),
        (StartMenuReplacement, FristyComponent),
        (Dock, FristyComponent),
        (DynamicIsland, FristyComponent),
        (DesktopWidgets, FristyComponent),
        (StaticWallpaperPerMonitor, Native),
        (
            LiveWallpaperBehindIcons,
            unofficial("Uses the Progman/WorkerW desktop layer (message 0x052C), as other wallpaper tools do. If it is unavailable FRISTY falls back to a bottom-most window"),
        ),
        (FullscreenDetection, Native),
        (WindowEnumeration, Native),
        (WindowThumbnails, Native),
        (
            VirtualDesktopEnumeration,
            unofficial("Windows has no public API to list or switch virtual desktops; FRISTY only uses IVirtualDesktopManager (public) to query/move windows"),
        ),
        (MediaSessions, Native),
        (
            NotificationListener,
            uns("UserNotificationListener requires a packaged (MSIX) app with the userNotificationListener capability and user consent; the unpackaged build shows FRISTY and FRISTY Remote notifications only"),
        ),
        (CursorSchemes, Native),
        (SoundSchemes, Native),
        (ContextMenuClassic, Native),
        (
            ContextMenuModern,
            uns("Top-level Windows 11 context menu entries require a packaged app with a signed IExplorerCommand handler; FRISTY entries appear under 'Show more options'"),
        ),
        (GpuUsage, Native),
        (Temperatures, uns("Windows exposes no general, unprivileged temperature API; FRISTY shows temperatures only when a supported sensor provider (e.g. FRISTY PC CHECK) reports them")),
        (Fps, uns("Measuring another application's FPS requires ETW tracing with administrator rights; FRISTY shows FPS only from a supported provider")),
        (ThirdPartyTitleBarColors, uns("Changing other applications' title bars would require code injection, which FRISTY never does; the system accent colour on title bars is supported")),
    ];
    let blocker = if !is_64bit {
        Some("FRISTY OS requires 64-bit Windows 11")
    } else if !w11 {
        Some("FRISTY OS supports Windows 11 (build 22000 or later) only")
    } else {
        None
    };
    if let Some(r) = blocker {
        for x in e.iter_mut() {
            x.1 = uns(r);
        }
    }
    Capabilities {
        version,
        is_64bit,
        entries: e.drain(..).map(|(feature, support)| CapabilityEntry { feature, support }).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn win11_22h2() {
        let c = detect(WindowsVersion::new(22621), true);
        assert_eq!(c.get(Feature::MicaOnFristyWindows), Support::Native);
        assert_eq!(c.get(Feature::NativeTaskbarAlignLeftCenter), Support::Native);
        assert!(!c.usable(Feature::NativeTaskbarTopOrSide));
        assert!(c.usable(Feature::FristyTaskbar));
        assert!(!c.usable(Feature::Temperatures));
    }
    #[test]
    fn win11_21h2_no_mica() {
        let c = detect(WindowsVersion::new(22000), true);
        assert!(!c.usable(Feature::MicaOnFristyWindows));
        assert_eq!(c.get(Feature::AcrylicOnFristyWindows), Support::FristyComponent);
    }
    #[test]
    fn pre_windows11_blocked() {
        let c = detect(WindowsVersion::new(19045), true);
        assert!(c.entries.iter().all(|e| !e.support.usable()));
    }
    #[test]
    fn x86_rejected() {
        let c = detect(WindowsVersion::new(22631), false);
        assert!(c.entries.iter().all(|e| !e.support.usable()));
    }
    #[test]
    fn every_feature_listed_once() {
        let c = detect(WindowsVersion::new(26100), true);
        let mut f: Vec<_> = c.entries.iter().map(|e| e.feature).collect();
        let n = f.len();
        f.sort();
        f.dedup();
        assert_eq!(n, f.len());
    }
}
