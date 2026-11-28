//! The FRISTY theme model. A `Theme` fully describes the look of every FRISTY
//! surface plus the subset of native Windows settings FRISTY may change.
//!
//! Every numeric field has a documented, enforced range. `Theme::sanitize`
//! clamps values into range and `Theme::validate` reports problems; both are
//! applied to every theme that enters the system (presets, imports, store
//! packages and AI-generated patches).

use crate::color::Color;
use serde::{Deserialize, Serialize};

pub const THEME_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    #[default]
    Solid,
    Transparent,
    Blur,
    Acrylic,
    /// Requires Windows 11 22H2 (build 22621) for FRISTY-owned windows.
    Mica,
    Gradient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarStyle {
    #[default]
    FullWidth,
    Floating,
    Segmented,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HoverAnimation {
    None,
    #[default]
    Lift,
    Scale,
    Glow,
    Bounce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OpenAnimation {
    None,
    #[default]
    Pop,
    Bounce,
    Fade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Indicator {
    None,
    #[default]
    Dot,
    Line,
    Pill,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gradient {
    pub from: Color,
    pub to: Color,
    /// degrees, 0..360
    pub angle: u16,
}
impl Default for Gradient {
    fn default() -> Self {
        Self { from: Color::rgb(0x2e, 0x10, 0x65), to: Color::rgb(0x0f, 0x0a, 0x1e), angle: 135 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Surface {
    pub material: Material,
    pub background: Color,
    pub gradient: Gradient,
    /// 0..100 percent opacity of the background colour
    pub opacity: u8,
    /// 0..64 px blur radius (FRISTY-rendered surfaces)
    pub blur: u8,
    /// 0..32 px
    pub corner_radius: u8,
    pub border_color: Color,
    /// 0..8 px
    pub border_width: u8,
    /// 0..64 px
    pub shadow: u8,
    /// 0..64 px; 0 disables glow
    pub glow: u8,
    pub glow_color: Color,
}
impl Default for Surface {
    fn default() -> Self {
        Self {
            material: Material::Acrylic,
            background: Color::rgb(0x14, 0x10, 0x24),
            gradient: Gradient::default(),
            opacity: 80,
            blur: 24,
            corner_radius: 12,
            border_color: Color::rgba(255, 255, 255, 0x22),
            border_width: 1,
            shadow: 16,
            glow: 0,
            glow_color: Color::rgb(0x8b, 0x5c, 0xf6),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockStyle {
    pub show_seconds: bool,
    pub show_date: bool,
    pub twenty_four_hour: bool,
    pub color: Option<Color>,
    /// 8..32 px
    pub font_size: u8,
}
impl Default for ClockStyle {
    fn default() -> Self {
        Self { show_seconds: false, show_date: true, twenty_four_hour: true, color: None, font_size: 12 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarConfig {
    /// Use the independent FRISTY taskbar. When false only native, supported
    /// Windows taskbar settings are applied.
    pub use_fristy_taskbar: bool,
    pub edge: Edge,
    pub alignment: Alignment,
    pub style: TaskbarStyle,
    pub surface: Surface,
    /// 24..96 px (thickness across the edge)
    pub height: u16,
    /// 30..100 % of the monitor length (ignored for FullWidth)
    pub width_percent: u8,
    /// 16..64 px
    pub icon_size: u8,
    /// 0..32 px
    pub icon_spacing: u8,
    /// 0..48 px gap from the screen edge for floating/segmented styles
    pub margin: u8,
    pub auto_hide: bool,
    pub hover_animation: HoverAnimation,
    pub open_animation: OpenAnimation,
    pub indicator: Indicator,
    pub indicator_color: Option<Color>,
    pub show_badges: bool,
    pub group_windows: bool,
    pub show_labels: bool,
    pub start_button_icon: Option<String>,
    pub clock: ClockStyle,
    pub show_tray: bool,
    pub tray_icon_size: u8,
    pub show_on_all_monitors: bool,
}
impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            use_fristy_taskbar: false,
            edge: Edge::Bottom,
            alignment: Alignment::Center,
            style: TaskbarStyle::FullWidth,
            surface: Surface { corner_radius: 0, ..Surface::default() },
            height: 48,
            width_percent: 60,
            icon_size: 24,
            icon_spacing: 6,
            margin: 8,
            auto_hide: false,
            hover_animation: HoverAnimation::Lift,
            open_animation: OpenAnimation::Pop,
            indicator: Indicator::Pill,
            indicator_color: None,
            show_badges: true,
            group_windows: true,
            show_labels: false,
            start_button_icon: None,
            clock: ClockStyle::default(),
            show_tray: true,
            tray_icon_size: 16,
            show_on_all_monitors: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StartLayout {
    Windows10,
    #[default]
    Windows11,
    Launcher,
    Fullscreen,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartSection {
    Search,
    Pinned,
    AllApps,
    Recent,
    RecentFiles,
    Folders,
    Categories,
    Profile,
    Power,
    SystemInfo,
    FristyApps,
    AiSearch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartMenuConfig {
    pub enabled: bool,
    pub layout: StartLayout,
    pub grid: bool,
    /// 3..10 columns for grid layout
    pub columns: u8,
    pub surface: Surface,
    pub background_image: Option<String>,
    /// Ordered list of visible sections; order is the on-screen order.
    pub sections: Vec<StartSection>,
    pub folders: Vec<String>,
    pub width: u16,
    pub height: u16,
}
impl Default for StartMenuConfig {
    fn default() -> Self {
        use StartSection::*;
        Self {
            enabled: false,
            layout: StartLayout::Windows11,
            grid: true,
            columns: 6,
            surface: Surface { corner_radius: 16, ..Surface::default() },
            background_image: None,
            sections: vec![Search, Pinned, Recent, FristyApps, Profile, Power],
            folders: vec!["Documents".into(), "Downloads".into(), "Pictures".into()],
            width: 640,
            height: 720,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    pub enabled: bool,
    pub edge: Edge,
    pub surface: Surface,
    /// 24..128 px
    pub icon_size: u8,
    /// 100..250 % magnification at the cursor
    pub magnification: u16,
    pub spacing: u8,
    pub auto_hide: bool,
    pub show_running: bool,
    pub show_on_all_monitors: bool,
}
impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            edge: Edge::Bottom,
            surface: Surface { corner_radius: 20, ..Surface::default() },
            icon_size: 48,
            magnification: 160,
            spacing: 8,
            auto_hide: false,
            show_running: true,
            show_on_all_monitors: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum IslandModule {
    Media,
    Downloads,
    Transfers,
    PhoneBattery,
    Cpu,
    Gpu,
    Ram,
    Fps,
    Microphone,
    Recording,
    Timer,
    Notifications,
    ClaudeCode,
    RemoteStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandConfig {
    pub enabled: bool,
    pub edge: Edge,
    /// horizontal offset from centre, -50..50 %
    pub offset_percent: i8,
    pub surface: Surface,
    pub collapsed_width: u16,
    pub expanded_width: u16,
    pub modules: Vec<IslandModule>,
    pub expand_on_hover: bool,
}
impl Default for IslandConfig {
    fn default() -> Self {
        use IslandModule::*;
        Self {
            enabled: false,
            edge: Edge::Top,
            offset_percent: 0,
            surface: Surface {
                material: Material::Solid,
                background: Color::BLACK,
                opacity: 100,
                corner_radius: 24,
                ..Surface::default()
            },
            collapsed_width: 200,
            expanded_width: 420,
            modules: vec![Media, Cpu, Ram, Microphone, Timer, Notifications],
            expand_on_hover: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    DigitalClock,
    AnalogClock,
    Calendar,
    Weather,
    Cpu,
    Gpu,
    Ram,
    Vram,
    Temperatures,
    NetSpeed,
    NetUsage,
    Storage,
    Battery,
    PhoneBattery,
    Music,
    Todo,
    Notes,
    Countdown,
    Fps,
    Uptime,
    RecentFiles,
    Shortcuts,
    AiAssistant,
    AntivirusStatus,
    HealthScore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetInstance {
    pub id: String,
    pub kind: WidgetKind,
    pub monitor: u8,
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
    pub accent: Option<Color>,
    pub surface: Option<Surface>,
    /// Widget-specific settings (validated by the widget itself; never executed).
    pub settings: serde_json::Map<String, serde_json::Value>,
}
impl Default for WidgetInstance {
    fn default() -> Self {
        Self {
            id: "widget".into(),
            kind: WidgetKind::DigitalClock,
            monitor: 0,
            x: 40,
            y: 40,
            width: 240,
            height: 120,
            accent: None,
            surface: None,
            settings: Default::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Palette {
    pub primary: Color,
    pub secondary: Color,
    pub accent: Color,
    pub background: Color,
    pub foreground: Color,
    pub dark_mode: bool,
}
impl Default for Palette {
    fn default() -> Self {
        Self {
            primary: Color::rgb(0x7c, 0x3a, 0xed),
            secondary: Color::rgb(0x0e, 0xa5, 0xe9),
            accent: Color::rgb(0xa8, 0x55, 0xf7),
            background: Color::rgb(0x0b, 0x08, 0x14),
            foreground: Color::rgb(0xf5, 0xf3, 0xff),
            dark_mode: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    /// A CSS font-family list. Validated to contain only safe characters.
    pub family: String,
    /// 10..20 px
    pub base_size: u8,
    pub weight: u16,
}
impl Default for Typography {
    fn default() -> Self {
        Self { family: "\"Segoe UI Variable\", \"Segoe UI\", Inter, system-ui, sans-serif".into(), base_size: 13, weight: 400 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    /// 0..300 %; 0 disables animations
    pub speed_percent: u16,
    pub reduce_motion: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self { speed_percent: 100, reduce_motion: false }
    }
}

/// Effect applied directly to the Windows (Explorer) taskbar window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NativeTaskbarMode {
    /// Windows' own look (effect removed).
    #[default]
    Normal,
    Clear,
    Blur,
    Acrylic,
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NativeTaskbarEffect {
    pub mode: NativeTaskbarMode,
    /// Tint colour; alpha controls strength.
    pub color: Color,
}

/// Native Windows settings FRISTY may change through supported, per-user
/// mechanisms. `None` means "leave as is".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NativeSettings {
    pub apps_dark_mode: Option<bool>,
    pub system_dark_mode: Option<bool>,
    pub transparency_effects: Option<bool>,
    pub accent_color: Option<Color>,
    pub accent_on_taskbar: Option<bool>,
    pub accent_on_title_bars: Option<bool>,
    pub taskbar_alignment: Option<Alignment>,
    pub taskbar_auto_hide: Option<bool>,
    pub wallpaper: Option<String>,
    pub cursor_scheme: Option<String>,
    pub sound_scheme: Option<String>,
    /// Colour/transparency effect on the Windows taskbar itself (unofficial, opt-in).
    pub taskbar_effect: Option<NativeTaskbarEffect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub palette: Palette,
    pub typography: Typography,
    pub motion: Motion,
    pub icon_pack: Option<String>,
    pub wallpaper: Option<String>,
    pub sound_pack: Option<String>,
    pub cursor_pack: Option<String>,
    pub taskbar: TaskbarConfig,
    pub start_menu: StartMenuConfig,
    pub dock: DockConfig,
    pub island: IslandConfig,
    pub widgets: Vec<WidgetInstance>,
    pub native: NativeSettings,
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            schema: THEME_SCHEMA_VERSION,
            id: "custom".into(),
            name: "Custom User Theme".into(),
            author: "You".into(),
            description: String::new(),
            palette: Palette::default(),
            typography: Typography::default(),
            motion: Motion::default(),
            icon_pack: None,
            wallpaper: None,
            sound_pack: None,
            cursor_pack: None,
            taskbar: TaskbarConfig::default(),
            start_menu: StartMenuConfig::default(),
            dock: DockConfig::default(),
            island: IslandConfig::default(),
            widgets: Vec::new(),
            native: NativeSettings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

pub const MAX_WIDGETS: usize = 64;
pub const MAX_TEXT: usize = 256;

fn clamp<T: PartialOrd + Copy>(v: &mut T, lo: T, hi: T, path: &str, issues: &mut Vec<Issue>) {
    if *v < lo || *v > hi {
        issues.push(Issue { path: path.into(), message: "value out of range; clamped".into() });
        *v = if *v < lo { lo } else { hi };
    }
}

fn safe_text(s: &mut String, path: &str, issues: &mut Vec<Issue>) {
    if s.chars().any(|c| c.is_control()) {
        issues.push(Issue { path: path.into(), message: "control characters removed".into() });
        s.retain(|c| !c.is_control());
    }
    if s.chars().count() > MAX_TEXT {
        issues.push(Issue { path: path.into(), message: "text truncated".into() });
        *s = s.chars().take(MAX_TEXT).collect();
    }
}

/// Resource references (wallpaper, icon packs, …) must be package-relative
/// identifiers or `fristy://` URIs — never arbitrary paths or remote URLs, so
/// a shared theme cannot reference files outside the user's FRISTY library.
pub fn is_safe_resource_ref(s: &str) -> bool {
    let body = s.strip_prefix("fristy://").unwrap_or(s);
    !body.is_empty()
        && body.len() <= 200
        && !body.contains("..")
        && !body.starts_with('/')
        && !body.contains('\\')
        && !body.contains(':')
        && body.chars().all(|c| c.is_ascii_alphanumeric() || "-_./ ".contains(c))
}

fn check_ref(r: &mut Option<String>, path: &str, issues: &mut Vec<Issue>) {
    if let Some(v) = r {
        if !is_safe_resource_ref(v) {
            issues.push(Issue { path: path.into(), message: "unsafe resource reference removed".into() });
            *r = None;
        }
    }
}

impl Surface {
    fn sanitize(&mut self, p: &str, i: &mut Vec<Issue>) {
        clamp(&mut self.opacity, 0, 100, &format!("{p}.opacity"), i);
        clamp(&mut self.blur, 0, 64, &format!("{p}.blur"), i);
        clamp(&mut self.corner_radius, 0, 32, &format!("{p}.corner_radius"), i);
        clamp(&mut self.border_width, 0, 8, &format!("{p}.border_width"), i);
        clamp(&mut self.shadow, 0, 64, &format!("{p}.shadow"), i);
        clamp(&mut self.glow, 0, 64, &format!("{p}.glow"), i);
        if self.gradient.angle >= 360 {
            self.gradient.angle %= 360;
        }
    }
}

impl Theme {
    /// Clamp every value into its permitted range and strip unsafe content.
    /// Returns the list of corrections made. A sanitized theme is always
    /// safe to render and to translate into an apply plan.
    pub fn sanitize(&mut self) -> Vec<Issue> {
        let mut i = Vec::new();
        let iv = &mut i;
        if self.schema == 0 || self.schema > THEME_SCHEMA_VERSION {
            iv.push(Issue { path: "schema".into(), message: format!("unsupported schema {}; treated as {}", self.schema, THEME_SCHEMA_VERSION) });
            self.schema = THEME_SCHEMA_VERSION;
        }
        safe_text(&mut self.name, "name", iv);
        safe_text(&mut self.author, "author", iv);
        safe_text(&mut self.description, "description", iv);
        self.id.retain(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if self.id.is_empty() {
            self.id = "custom".into();
        }
        self.id.truncate(64);

        let fam_ok = self.typography.family.chars().all(|c| c.is_alphanumeric() || " ,-\"'".contains(c));
        if !fam_ok || self.typography.family.len() > 200 {
            iv.push(Issue { path: "typography.family".into(), message: "unsafe font family replaced".into() });
            self.typography.family = Typography::default().family;
        }
        clamp(&mut self.typography.base_size, 10, 20, "typography.base_size", iv);
        clamp(&mut self.typography.weight, 100, 900, "typography.weight", iv);
        clamp(&mut self.motion.speed_percent, 0, 300, "motion.speed_percent", iv);

        for (r, p) in [
            (&mut self.icon_pack, "icon_pack"),
            (&mut self.wallpaper, "wallpaper"),
            (&mut self.sound_pack, "sound_pack"),
            (&mut self.cursor_pack, "cursor_pack"),
            (&mut self.taskbar.start_button_icon, "taskbar.start_button_icon"),
            (&mut self.start_menu.background_image, "start_menu.background_image"),
            (&mut self.native.wallpaper, "native.wallpaper"),
        ] {
            check_ref(r, p, iv);
        }
        for (s, p) in [(&mut self.native.cursor_scheme, "native.cursor_scheme"), (&mut self.native.sound_scheme, "native.sound_scheme")] {
            if let Some(v) = s {
                if v.len() > 64 || !v.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) {
                    iv.push(Issue { path: p.into(), message: "invalid scheme name removed".into() });
                    *s = None;
                }
            }
        }

        let t = &mut self.taskbar;
        t.surface.sanitize("taskbar.surface", iv);
        clamp(&mut t.height, 24, 96, "taskbar.height", iv);
        clamp(&mut t.width_percent, 30, 100, "taskbar.width_percent", iv);
        clamp(&mut t.icon_size, 16, 64, "taskbar.icon_size", iv);
        clamp(&mut t.icon_spacing, 0, 32, "taskbar.icon_spacing", iv);
        clamp(&mut t.margin, 0, 48, "taskbar.margin", iv);
        clamp(&mut t.tray_icon_size, 12, 32, "taskbar.tray_icon_size", iv);
        clamp(&mut t.clock.font_size, 8, 32, "taskbar.clock.font_size", iv);
        if (t.icon_size as u16) + 4 > t.height {
            iv.push(Issue { path: "taskbar.icon_size".into(), message: "icon larger than taskbar; reduced".into() });
            t.icon_size = (t.height - 4).min(64) as u8;
        }

        let s = &mut self.start_menu;
        s.surface.sanitize("start_menu.surface", iv);
        clamp(&mut s.columns, 3, 10, "start_menu.columns", iv);
        clamp(&mut s.width, 320, 1600, "start_menu.width", iv);
        clamp(&mut s.height, 320, 1200, "start_menu.height", iv);
        let mut seen = Vec::new();
        s.sections.retain(|x| if seen.contains(x) { false } else { seen.push(*x); true });
        s.folders.truncate(16);
        for f in &mut s.folders {
            safe_text(f, "start_menu.folders", iv);
        }

        let d = &mut self.dock;
        d.surface.sanitize("dock.surface", iv);
        clamp(&mut d.icon_size, 24, 128, "dock.icon_size", iv);
        clamp(&mut d.magnification, 100, 250, "dock.magnification", iv);
        clamp(&mut d.spacing, 0, 48, "dock.spacing", iv);

        let isl = &mut self.island;
        isl.surface.sanitize("island.surface", iv);
        clamp(&mut isl.offset_percent, -50, 50, "island.offset_percent", iv);
        clamp(&mut isl.collapsed_width, 120, 600, "island.collapsed_width", iv);
        clamp(&mut isl.expanded_width, 200, 900, "island.expanded_width", iv);
        if isl.expanded_width < isl.collapsed_width {
            isl.expanded_width = isl.collapsed_width;
        }
        let mut seen = Vec::new();
        isl.modules.retain(|x| if seen.contains(x) { false } else { seen.push(*x); true });

        if self.widgets.len() > MAX_WIDGETS {
            iv.push(Issue { path: "widgets".into(), message: format!("more than {MAX_WIDGETS} widgets; truncated") });
            self.widgets.truncate(MAX_WIDGETS);
        }
        let mut ids: Vec<String> = Vec::new();
        for (n, w) in self.widgets.iter_mut().enumerate() {
            let p = format!("widgets[{n}]");
            w.id.retain(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if w.id.is_empty() || ids.contains(&w.id) {
                w.id = format!("w{n}");
            }
            ids.push(w.id.clone());
            clamp(&mut w.x, -10_000, 20_000, &format!("{p}.x"), iv);
            clamp(&mut w.y, -10_000, 20_000, &format!("{p}.y"), iv);
            clamp(&mut w.width, 80, 1200, &format!("{p}.width"), iv);
            clamp(&mut w.height, 60, 1200, &format!("{p}.height"), iv);
            clamp(&mut w.monitor, 0, 15, &format!("{p}.monitor"), iv);
            if let Some(s) = &mut w.surface {
                s.sanitize(&format!("{p}.surface"), iv);
            }
            if serde_json::to_string(&w.settings).map(|s| s.len()).unwrap_or(0) > 16 * 1024 {
                iv.push(Issue { path: format!("{p}.settings"), message: "settings too large; cleared".into() });
                w.settings.clear();
            }
        }
        i
    }

    /// Non-mutating checks for things sanitize cannot fix silently
    /// (e.g. unreadable colour combinations). Returned as warnings.
    pub fn lint(&self) -> Vec<Issue> {
        let mut v = Vec::new();
        let c = self.palette.foreground.contrast(self.palette.background);
        if c < 4.5 {
            v.push(Issue { path: "palette.foreground".into(), message: format!("low text contrast {:.1}:1 (WCAG AA needs 4.5:1)", c) });
        }
        if self.taskbar.surface.material == Material::Transparent && self.taskbar.surface.opacity < 10 && !self.palette.dark_mode {
            v.push(Issue { path: "taskbar.surface".into(), message: "fully transparent taskbar on light wallpapers may be unreadable".into() });
        }
        v
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("theme serialises")
    }

    /// Parse untrusted JSON (imports, store packages, AI output) and sanitize.
    pub fn from_untrusted_json(s: &str) -> Result<(Theme, Vec<Issue>), serde_json::Error> {
        if s.len() > 512 * 1024 {
            return Err(serde::de::Error::custom("theme file larger than 512 KiB"));
        }
        let mut t: Theme = serde_json::from_str(s)?;
        let issues = t.sanitize();
        Ok((t, issues))
    }
}

/// Apply a JSON merge-patch (RFC 7386) to a theme, then sanitize. Used for
/// AI-generated and UI-generated partial changes so that every change goes
/// through the same validation path.
pub fn apply_patch(theme: &Theme, patch: &serde_json::Value) -> Result<(Theme, Vec<Issue>), serde_json::Error> {
    fn merge(t: &mut serde_json::Value, p: &serde_json::Value) {
        if let serde_json::Value::Object(pm) = p {
            if !t.is_object() {
                *t = serde_json::Value::Object(Default::default());
            }
            let tm = t.as_object_mut().unwrap();
            for (k, v) in pm {
                if v.is_null() {
                    tm.remove(k);
                } else {
                    merge(tm.entry(k.clone()).or_insert(serde_json::Value::Null), v);
                }
            }
        } else {
            *t = p.clone();
        }
    }
    let mut v = serde_json::to_value(theme)?;
    merge(&mut v, patch);
    let mut t: Theme = serde_json::from_value(v)?;
    let issues = t.sanitize();
    Ok((t, issues))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_is_clean() {
        let mut t = Theme::default();
        assert!(t.sanitize().is_empty());
        assert!(t.lint().is_empty());
    }

    #[test]
    fn roundtrip_json() {
        let t = Theme::default();
        let (back, issues) = Theme::from_untrusted_json(&t.to_json()).unwrap();
        assert_eq!(t, back);
        assert!(issues.is_empty());
    }

    #[test]
    fn clamps_out_of_range() {
        let (t, issues) = Theme::from_untrusted_json(r#"{"taskbar":{"height":5000,"icon_size":200,"surface":{"blur":255}}}"#).unwrap();
        assert_eq!(t.taskbar.height, 96);
        assert_eq!(t.taskbar.icon_size, 64);
        assert_eq!(t.taskbar.surface.blur, 64);
        assert!(issues.len() >= 3);
    }

    #[test]
    fn rejects_bad_colour_and_unknown_enum() {
        assert!(Theme::from_untrusted_json(r##"{"palette":{"primary":"javascript:alert(1)"}}"##).is_err());
        assert!(Theme::from_untrusted_json(r#"{"taskbar":{"edge":"diagonal"}}"#).is_err());
    }

    #[test]
    fn strips_unsafe_refs() {
        let (t, issues) = Theme::from_untrusted_json(r#"{"wallpaper":"C:\\Windows\\System32\\x.dll","icon_pack":"../../etc","cursor_pack":"fristy://cursors/neon"}"#).unwrap();
        assert_eq!(t.wallpaper, None);
        assert_eq!(t.icon_pack, None);
        assert_eq!(t.cursor_pack.as_deref(), Some("fristy://cursors/neon"));
        assert_eq!(issues.len(), 2);
        assert!(!is_safe_resource_ref("https://evil.example/x"));
    }

    #[test]
    fn unsafe_font_family_replaced() {
        let (t, _) = Theme::from_untrusted_json(r#"{"typography":{"family":"x; } body { background:url(http://e)"}}"#).unwrap();
        assert_eq!(t.typography.family, Typography::default().family);
    }

    #[test]
    fn patch_merges_and_validates() {
        let base = Theme::default();
        let (t, _) = apply_patch(&base, &json!({"taskbar":{"surface":{"opacity":0,"material":"transparent"}}})).unwrap();
        assert_eq!(t.taskbar.surface.material, Material::Transparent);
        assert_eq!(t.taskbar.surface.opacity, 0);
        assert_eq!(t.taskbar.height, base.taskbar.height);
        let (t, issues) = apply_patch(&base, &json!({"dock":{"magnification":9999}})).unwrap();
        assert_eq!(t.dock.magnification, 250);
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn duplicate_widget_ids_fixed() {
        let mut t = Theme::default();
        t.widgets = vec![WidgetInstance { id: "a".into(), ..Default::default() }, WidgetInstance { id: "a".into(), ..Default::default() }];
        t.sanitize();
        assert_ne!(t.widgets[0].id, t.widgets[1].id);
    }

    #[test]
    fn lint_low_contrast() {
        let mut t = Theme::default();
        t.palette.foreground = Color::rgb(30, 30, 30);
        t.palette.background = Color::rgb(20, 20, 20);
        assert_eq!(t.lint().len(), 1);
    }

    #[test]
    fn oversized_input_rejected() {
        let big = format!("{{\"description\":\"{}\"}}", "a".repeat(600 * 1024));
        assert!(Theme::from_untrusted_json(&big).is_err());
    }
}
