//! Workspace profiles (Gaming, Programming, …) and approved automation rules.
//!
//! A profile references a theme and adds behavioural settings. Automation
//! rules can only *switch profiles*; they never run programs. A rule only
//! becomes active once the user approves it (`approved = true`).

use crate::theme::Theme;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationPrefs {
    pub do_not_disturb: bool,
    /// Apps (AppUserModelID or FRISTY app id) still allowed during DND.
    pub allow_list: Vec<String>,
    pub mute_sounds: bool,
    pub show_banners: bool,
}
impl Default for NotificationPrefs {
    fn default() -> Self {
        Self { do_not_disturb: false, allow_list: vec![], mute_sounds: false, show_banners: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSlot {
    /// Executable file name (e.g. `code.exe`) – matched case-insensitively.
    pub exe: String,
    pub monitor: u8,
    /// Rectangle in percent of the monitor work area.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Default for WindowSlot {
    fn default() -> Self {
        Self { exe: String::new(), monitor: 0, x: 0.0, y: 0.0, w: 50.0, h: 100.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub theme: Theme,
    pub pinned_apps: Vec<String>,
    pub window_layout: Vec<WindowSlot>,
    pub notifications: NotificationPrefs,
    pub sound_volume_percent: u8,
    pub gaming_mode: bool,
    pub fristy_integrations: Vec<String>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "default".into(),
            name: "Default".into(),
            icon: "desktop".into(),
            theme: Theme::default(),
            pinned_apps: vec![],
            window_layout: vec![],
            notifications: NotificationPrefs::default(),
            sound_volume_percent: 100,
            gaming_mode: false,
            fristy_integrations: vec![],
        }
    }
}

impl Profile {
    pub fn sanitize(&mut self) {
        self.id.retain(|c| c.is_ascii_alphanumeric() || c == '-');
        if self.id.is_empty() {
            self.id = "profile".into();
        }
        self.name = self.name.chars().filter(|c| !c.is_control()).take(60).collect();
        self.theme.sanitize();
        self.sound_volume_percent = self.sound_volume_percent.min(100);
        self.pinned_apps.truncate(64);
        self.window_layout.truncate(32);
        for s in &mut self.window_layout {
            s.x = s.x.clamp(0.0, 100.0);
            s.y = s.y.clamp(0.0, 100.0);
            s.w = s.w.clamp(5.0, 100.0 - s.x);
            s.h = s.h.clamp(5.0, 100.0 - s.y);
            s.exe.retain(|c| c.is_alphanumeric() || "._- ".contains(c));
        }
    }
}

pub fn builtin_profiles() -> Vec<Profile> {
    use crate::presets::builtin;
    let mk = |id: &str, name: &str, icon: &str, theme: &str| Profile { id: id.into(), name: name.into(), icon: icon.into(), theme: builtin(theme).unwrap(), ..Profile::default() };
    let mut gaming = mk("gaming", "Gaming", "gamepad", "gaming");
    gaming.gaming_mode = true;
    gaming.notifications = NotificationPrefs { do_not_disturb: true, allow_list: vec!["fristy.antivirus".into()], mute_sounds: true, show_banners: false };
    let mut prog = mk("programming", "Programming", "code", "midnight");
    prog.window_layout = vec![
        WindowSlot { exe: "code.exe".into(), x: 0.0, y: 0.0, w: 66.0, h: 100.0, ..Default::default() },
        WindowSlot { exe: "WindowsTerminal.exe".into(), x: 66.0, y: 0.0, w: 34.0, h: 100.0, ..Default::default() },
    ];
    let mut stream = mk("streaming", "Streaming", "broadcast", "neon-blue");
    stream.notifications.do_not_disturb = true;
    vec![
        gaming,
        prog,
        mk("school", "School", "book", "minimal-white"),
        mk("productivity", "Productivity", "check", "clean-professional"),
        stream,
        mk("video-editing", "Video editing", "film", "amoled-black"),
        mk("minimal", "Minimal desktop", "circle", "transparent"),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "when", rename_all = "snake_case")]
pub enum Condition {
    /// A process with this executable name is running in the foreground.
    ForegroundApp { exe: String },
    /// A fullscreen exclusive / D3D app is running.
    FullscreenGame,
    /// Local time window, minutes from midnight; may wrap past midnight.
    TimeOfDay { from_min: u16, to_min: u16 },
    OnBattery,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub condition: Condition,
    pub profile_id: String,
    pub priority: i32,
    /// Rules do nothing until approved by the user in the UI.
    pub approved: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Context {
    pub foreground_exe: Option<String>,
    pub fullscreen: bool,
    pub minutes_since_midnight: u16,
    pub on_battery: bool,
}

impl Condition {
    pub fn matches(&self, c: &Context) -> bool {
        match self {
            Condition::ForegroundApp { exe } => c.foreground_exe.as_deref().map(|f| f.eq_ignore_ascii_case(exe)).unwrap_or(false),
            Condition::FullscreenGame => c.fullscreen,
            Condition::TimeOfDay { from_min, to_min } => {
                let m = c.minutes_since_midnight;
                if from_min <= to_min {
                    (*from_min..*to_min).contains(&m)
                } else {
                    m >= *from_min || m < *to_min
                }
            }
            Condition::OnBattery => c.on_battery,
        }
    }
}

/// Highest-priority approved matching rule's profile, if any.
pub fn evaluate<'a>(rules: &'a [Rule], ctx: &Context) -> Option<&'a str> {
    rules.iter().filter(|r| r.approved && r.condition.matches(ctx)).max_by_key(|r| r.priority).map(|r| r.profile_id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builtins_valid() {
        let p = builtin_profiles();
        assert_eq!(p.len(), 7);
        for mut x in p {
            let before = x.clone();
            x.sanitize();
            assert_eq!(x, before);
        }
    }
    #[test]
    fn rules_require_approval_and_priority() {
        let rules = vec![
            Rule { id: "a".into(), condition: Condition::FullscreenGame, profile_id: "gaming".into(), priority: 10, approved: false },
            Rule { id: "b".into(), condition: Condition::ForegroundApp { exe: "Code.exe".into() }, profile_id: "programming".into(), priority: 5, approved: true },
            Rule { id: "c".into(), condition: Condition::TimeOfDay { from_min: 22 * 60, to_min: 6 * 60 }, profile_id: "minimal".into(), priority: 1, approved: true },
        ];
        let mut ctx = Context { fullscreen: true, foreground_exe: Some("code.exe".into()), minutes_since_midnight: 23 * 60, ..Default::default() };
        assert_eq!(evaluate(&rules, &ctx), Some("programming"));
        ctx.foreground_exe = None;
        assert_eq!(evaluate(&rules, &ctx), Some("minimal"));
        ctx.minutes_since_midnight = 12 * 60;
        assert_eq!(evaluate(&rules, &ctx), None);
    }
    #[test]
    fn layout_clamped() {
        let mut p = Profile { window_layout: vec![WindowSlot { exe: "a.exe;rm".into(), x: 90.0, w: 50.0, ..Default::default() }], ..Default::default() };
        p.sanitize();
        assert_eq!(p.window_layout[0].w, 10.0);
        assert_eq!(p.window_layout[0].exe, "a.exerm");
    }
}
