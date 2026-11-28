//! Wallpaper library model, playlists, time-of-day selection and the sandbox
//! policy for interactive (HTML/WebGL) wallpapers.

use crate::package::Permission;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperKind {
    Image,
    Video,
    /// Animated GIF / APNG / WebP
    Animated,
    Html,
    WebGl,
}

impl WallpaperKind {
    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "bmp" | "jxr" | "heic" => Self::Image,
            "mp4" | "webm" | "mkv" | "mov" => Self::Video,
            "gif" | "apng" | "webp" => Self::Animated,
            "html" | "htm" => Self::Html,
            _ => return None,
        })
    }
    pub fn is_live(&self) -> bool {
        !matches!(self, Self::Image)
    }
    pub fn is_interactive(&self) -> bool {
        matches!(self, Self::Html | Self::WebGl)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
    Span,
}

impl Fit {
    /// IDesktopWallpaper DESKTOP_WALLPAPER_POSITION value.
    pub fn dwpos(&self) -> i32 {
        match self {
            Fit::Center => 0,
            Fit::Tile => 1,
            Fit::Stretch => 2,
            Fit::Fit => 3,
            Fit::Fill => 4,
            Fit::Span => 5,
        }
    }
    /// CSS object-fit for FRISTY-rendered (live) wallpapers.
    pub fn css(&self) -> &'static str {
        match self {
            Fit::Fill | Fit::Span => "cover",
            Fit::Fit => "contain",
            Fit::Stretch => "fill",
            Fit::Center | Fit::Tile => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wallpaper {
    pub id: String,
    pub name: String,
    pub kind: WallpaperKind,
    /// `fristy://` resource inside the library
    pub resource: String,
    #[serde(default)]
    pub audio_reactive: bool,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub network_hosts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Schedule {
    /// Rotate every `minutes`.
    Interval { minutes: u32, shuffle: bool },
    /// Each entry starts at `start_min` minutes after midnight (local time).
    TimeOfDay { slots: Vec<(u16, String)> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub items: Vec<String>,
    pub schedule: Schedule,
}

/// Which wallpaper id is active at `now_min` (minutes since midnight) and
/// `epoch_min` (minutes since an arbitrary fixed epoch, for intervals).
pub fn select(p: &Playlist, now_min: u16, epoch_min: u64, seed: u64) -> Option<&str> {
    match &p.schedule {
        Schedule::Interval { minutes, shuffle } => {
            if p.items.is_empty() {
                return None;
            }
            let slot = epoch_min / (*minutes).max(1) as u64;
            let idx = if *shuffle {
                // deterministic shuffle: splitmix64 of (slot, seed)
                let mut z = slot.wrapping_add(seed).wrapping_add(0x9E3779B97F4A7C15);
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
                (z ^ (z >> 31)) as usize % p.items.len()
            } else {
                slot as usize % p.items.len()
            };
            p.items.get(idx).map(|s| s.as_str())
        }
        Schedule::TimeOfDay { slots } => {
            let mut s: Vec<_> = slots.iter().collect();
            s.sort_by_key(|(m, _)| *m);
            s.iter().rev().find(|(m, _)| *m <= now_min).or(s.last()).map(|(_, id)| id.as_str())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorAssignment {
    /// IDesktopWallpaper monitor device path
    pub monitor_id: String,
    pub wallpaper_id: Option<String>,
    pub playlist_id: Option<String>,
    pub fit: Fit,
}

/// Content-Security-Policy applied to every HTML/WebGL wallpaper and widget.
/// Scripts may only come from the package itself; no remote code, no
/// navigation, no plugins; network limited to declared hosts.
pub fn sandbox_csp(network_hosts: &[String], perms: &[Permission]) -> String {
    let connect = if perms.contains(&Permission::Network) && !network_hosts.is_empty() {
        let hosts: Vec<String> = network_hosts.iter().filter(|h| h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).map(|h| format!("https://{h}")).collect();
        format!("connect-src {}", hosts.join(" "))
    } else {
        "connect-src 'none'".into()
    };
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; {connect}; worker-src 'self' blob:; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; navigate-to 'none'"
    )
}

/// iframe `sandbox` attribute for interactive content (no same-origin, so it
/// cannot reach FRISTY's IPC bridge or storage).
pub const IFRAME_SANDBOX: &str = "allow-scripts";

#[cfg(test)]
mod tests {
    use super::*;
    fn pl(schedule: Schedule) -> Playlist {
        Playlist { id: "p".into(), name: "P".into(), items: vec!["a".into(), "b".into(), "c".into()], schedule }
    }
    #[test]
    fn interval_rotation() {
        let p = pl(Schedule::Interval { minutes: 30, shuffle: false });
        assert_eq!(select(&p, 0, 0, 0), Some("a"));
        assert_eq!(select(&p, 0, 30, 0), Some("b"));
        assert_eq!(select(&p, 0, 95, 0), Some("a"));
        let s = pl(Schedule::Interval { minutes: 30, shuffle: true });
        let picks: Vec<_> = (0..30).map(|i| select(&s, 0, i * 30, 42).unwrap()).collect();
        assert!(picks.contains(&"a") && picks.contains(&"b") && picks.contains(&"c"));
        assert_eq!(select(&s, 0, 60, 42), select(&s, 0, 60, 42));
    }
    #[test]
    fn time_of_day_wraps() {
        let p = pl(Schedule::TimeOfDay { slots: vec![(7 * 60, "day".into()), (19 * 60, "night".into())] });
        assert_eq!(select(&p, 12 * 60, 0, 0), Some("day"));
        assert_eq!(select(&p, 23 * 60, 0, 0), Some("night"));
        assert_eq!(select(&p, 3 * 60, 0, 0), Some("night"));
    }
    #[test]
    fn csp_is_locked_down() {
        let c = sandbox_csp(&[], &[]);
        assert!(c.contains("connect-src 'none'") && c.contains("frame-src 'none'") && !c.contains(" 'unsafe-eval'"));
        let c = sandbox_csp(&["api.open-meteo.com".into(), "bad host/x".into()], &[Permission::Network]);
        assert!(c.contains("connect-src https://api.open-meteo.com;"));
        assert!(!c.contains("bad"));
        let c = sandbox_csp(&["api.example.com".into()], &[]);
        assert!(c.contains("connect-src 'none'"), "hosts without permission are ignored");
        assert!(!IFRAME_SANDBOX.contains("same-origin"));
    }
    #[test]
    fn kinds() {
        assert_eq!(WallpaperKind::from_extension("MP4"), Some(WallpaperKind::Video));
        assert_eq!(WallpaperKind::from_extension("exe"), None);
        assert_eq!(Fit::Fill.dwpos(), 4);
    }
}
