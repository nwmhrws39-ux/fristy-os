//! Gaming / resource policy: decides how hard each FRISTY component may work
//! given what the user is doing. Pure function, evaluated ~once per second by
//! the runtime from real Windows signals (SHQueryUserNotificationState,
//! foreground window, power status).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UserState {
    #[default]
    Normal,
    /// QUNS_RUNNING_D3D_FULL_SCREEN – exclusive fullscreen game
    D3dFullscreen,
    /// QUNS_BUSY – fullscreen (borderless) app or presentation
    Busy,
    /// QUNS_PRESENTATION_MODE
    Presentation,
    /// Workstation locked / screensaver
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    #[default]
    Ac,
    Battery { percent: u8 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GamingSettings {
    pub pause_wallpaper_in_fullscreen: bool,
    pub pause_animations_in_fullscreen: bool,
    pub hide_widgets_in_fullscreen: bool,
    pub low_memory_mode: bool,
    pub low_power_mode: bool,
    /// Enter low-power automatically below this battery percentage.
    pub battery_saver_threshold: u8,
    /// Executables always treated as games even when windowed.
    pub game_exes: Vec<String>,
}
impl Default for GamingSettings {
    fn default() -> Self {
        Self {
            pause_wallpaper_in_fullscreen: true,
            pause_animations_in_fullscreen: true,
            hide_widgets_in_fullscreen: true,
            low_memory_mode: false,
            low_power_mode: false,
            battery_saver_threshold: 20,
            game_exes: vec![],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Signals {
    pub user_state: UserState,
    pub power: PowerSource,
    pub foreground_exe: Option<String>,
    /// Foreground window covers its whole monitor (borderless fullscreen).
    pub foreground_covers_monitor: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    pub gaming: bool,
    pub wallpaper_running: bool,
    /// 0 = static frame, else target fps for live wallpapers
    pub wallpaper_fps: u8,
    pub animations: bool,
    pub widgets_visible: bool,
    /// Metric polling interval in milliseconds.
    pub metrics_interval_ms: u32,
    pub island_visible: bool,
    /// Suspend non-essential background work (store update checks, thumbnails).
    pub suspend_background: bool,
}

pub fn budget(s: &Signals, cfg: &GamingSettings) -> Budget {
    let listed = s.foreground_exe.as_deref().map(|e| cfg.game_exes.iter().any(|g| g.eq_ignore_ascii_case(e))).unwrap_or(false);
    let fullscreen = matches!(s.user_state, UserState::D3dFullscreen | UserState::Busy | UserState::Presentation) || s.foreground_covers_monitor;
    let gaming = listed || s.user_state == UserState::D3dFullscreen || (fullscreen && listed);
    let locked = s.user_state == UserState::Locked;
    let on_low_battery = matches!(s.power, PowerSource::Battery { percent } if percent <= cfg.battery_saver_threshold);
    let low_power = cfg.low_power_mode || on_low_battery;
    let on_battery = matches!(s.power, PowerSource::Battery { .. });

    let pause_wp = locked || (fullscreen || gaming) && cfg.pause_wallpaper_in_fullscreen;
    let anims = !locked && !low_power && !((fullscreen || gaming) && cfg.pause_animations_in_fullscreen);
    Budget {
        gaming,
        wallpaper_running: !pause_wp && !cfg.low_memory_mode,
        wallpaper_fps: if pause_wp || cfg.low_memory_mode { 0 } else if low_power { 15 } else if on_battery { 30 } else { 60 },
        animations: anims,
        widgets_visible: !locked && !((fullscreen || gaming) && cfg.hide_widgets_in_fullscreen),
        metrics_interval_ms: if locked { 0 } else if gaming || fullscreen { 5000 } else if low_power { 3000 } else { 1000 },
        island_visible: !locked && !(s.user_state == UserState::Presentation),
        suspend_background: gaming || fullscreen || low_power || locked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_desktop_runs_everything() {
        let b = budget(&Signals::default(), &GamingSettings::default());
        assert!(b.wallpaper_running && b.animations && b.widgets_visible && !b.gaming);
        assert_eq!(b.wallpaper_fps, 60);
        assert_eq!(b.metrics_interval_ms, 1000);
    }
    #[test]
    fn exclusive_fullscreen_pauses() {
        let b = budget(&Signals { user_state: UserState::D3dFullscreen, ..Default::default() }, &GamingSettings::default());
        assert!(b.gaming && !b.wallpaper_running && !b.animations && !b.widgets_visible && b.suspend_background);
        assert_eq!(b.wallpaper_fps, 0);
        assert_eq!(b.metrics_interval_ms, 5000);
    }
    #[test]
    fn borderless_and_listed_games() {
        let cfg = GamingSettings { game_exes: vec!["Game.exe".into()], ..Default::default() };
        let b = budget(&Signals { foreground_exe: Some("game.exe".into()), ..Default::default() }, &cfg);
        assert!(b.gaming && !b.wallpaper_running);
        let b = budget(&Signals { foreground_covers_monitor: true, ..Default::default() }, &cfg);
        assert!(!b.gaming && !b.wallpaper_running, "fullscreen video pauses wallpaper but isn't 'gaming'");
    }
    #[test]
    fn battery_and_lock() {
        let b = budget(&Signals { power: PowerSource::Battery { percent: 10 }, ..Default::default() }, &GamingSettings::default());
        assert!(!b.animations && b.wallpaper_fps == 15);
        let b = budget(&Signals { user_state: UserState::Locked, ..Default::default() }, &GamingSettings::default());
        assert_eq!(b.metrics_interval_ms, 0);
        assert!(!b.wallpaper_running);
    }
}
