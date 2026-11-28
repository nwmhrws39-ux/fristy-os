//! Process-wide application state.

use fristy_core::backup::Store;
use fristy_core::capability::Capabilities;
use fristy_core::context_menu::{default_actions, MenuAction};
use fristy_core::gaming::{Budget, GamingSettings};
use fristy_core::notifications::{DndProfile, History};
use fristy_core::package::TrustStore;
use fristy_core::plan::PlanOptions;
use fristy_core::profiles::{Profile, Rule};
use fristy_core::recovery::StartDecision;
use fristy_core::remote::{RemoteState, UpdateStatus};
use fristy_core::theme::Theme;
use fristy_core::wallpaper::{MonitorAssignment, Playlist};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub plan: PlanOptions,
    pub gaming: GamingSettings,
    pub autostart: bool,
    /// HTTPS host of the FRISTY Store server (None = offline, local packages only)
    pub store_host: Option<String>,
    pub trust: TrustStore,
    pub remote_port: u16,
    pub context_menu: Vec<MenuAction>,
    pub rules: Vec<Rule>,
    pub active_profile: Option<String>,
    pub dnd: Vec<DndProfile>,
    pub playlists: Vec<Playlist>,
    pub monitors: Vec<MonitorAssignment>,
    pub live_wallpaper: Option<String>,
    pub pointer_trails: u32,
    pub click_visualizer: bool,
    pub cursor_highlight: bool,
    pub switcher_hotkey: bool,
    pub pinned_apps: Vec<String>,
    pub dock_apps: Vec<String>,
    /// AppsFolder ids pinned in the FRISTY Start menu
    pub start_pins: Vec<String>,
    pub auto_theme: AutoTheme,
    /// Lone Win key opens the FRISTY Start menu (while it is enabled).
    pub win_key_opens_fristy_start: bool,
    pub ai_provider: AiProvider,
    /// Always false; FRISTY ships without analytics. Kept so the setting is explicit.
    pub analytics: bool,
    pub last_catalog_generated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoTheme {
    pub enabled: bool,
    /// Follow Windows light/dark mode instead of the schedule.
    pub follow_windows: bool,
    pub light_theme: String,
    pub dark_theme: String,
    pub light_at_min: u16,
    pub dark_at_min: u16,
}
impl Default for AutoTheme {
    fn default() -> Self {
        Self { enabled: false, follow_windows: true, light_theme: "minimal-white".into(), dark_theme: "fristy-purple".into(), light_at_min: 7 * 60, dark_at_min: 19 * 60 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    /// Offline keyword interpreter (default; nothing leaves the PC)
    #[default]
    Offline,
    /// FRISTY AI app via the authenticated local API, if installed
    FristyAi,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            plan: PlanOptions::default(),
            gaming: GamingSettings::default(),
            autostart: false,
            store_host: None,
            trust: TrustStore::default(),
            remote_port: 47820,
            context_menu: default_actions().into_iter().map(|mut a| { a.enabled = false; a }).collect(),
            rules: vec![],
            active_profile: None,
            dnd: vec![
                DndProfile { name: "Gaming".into(), enabled: false, allow_apps: vec!["fristy.antivirus".into()], allow_priority_at_least: Some(fristy_core::notifications::Priority::High), schedule: None },
                DndProfile { name: "Night".into(), enabled: false, allow_apps: vec![], allow_priority_at_least: None, schedule: Some((22 * 60, 7 * 60)) },
            ],
            playlists: vec![],
            monitors: vec![],
            live_wallpaper: None,
            pointer_trails: 0,
            click_visualizer: false,
            cursor_highlight: false,
            switcher_hotkey: true,
            pinned_apps: vec![],
            dock_apps: vec![],
            start_pins: vec![],
            auto_theme: AutoTheme::default(),
            win_key_opens_fristy_start: true,
            ai_provider: AiProvider::Offline,
            analytics: false,
            last_catalog_generated_at: 0,
        }
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub library: PathBuf,
    pub store: Mutex<Store>,
    pub theme: Mutex<Theme>,
    pub caps: Capabilities,
    pub settings: Mutex<Settings>,
    pub remote: Mutex<RemoteState>,
    pub update_status: Mutex<UpdateStatus>,
    pub notifications: Mutex<History>,
    pub sampler: Mutex<fristy_win::metrics::Sampler>,
    pub budget: Mutex<Option<Budget>>,
    pub start: StartDecision,
    pub safe_mode: Mutex<bool>,
    pub running: Mutex<std::collections::HashSet<fristy_core::plan::Component>>,
    pub catalog: Mutex<Option<fristy_core::catalog::Catalog>>,
}

const K_SETTINGS: &str = "settings";
const K_REMOTE: &str = "remote";

impl AppState {
    pub fn load_settings(store: &Store) -> Settings {
        store.kv_get(K_SETTINGS).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save_settings(&self) {
        let s = self.settings.lock().unwrap().clone();
        let _ = self.store.lock().unwrap().kv_set(K_SETTINGS, &serde_json::to_string(&s).unwrap_or_default());
    }
    pub fn load_remote(store: &Store) -> RemoteState {
        store.kv_get(K_REMOTE).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save_remote(&self) {
        let r = serde_json::to_string(&*self.remote.lock().unwrap()).unwrap_or_default();
        let _ = self.store.lock().unwrap().kv_set(K_REMOTE, &r);
    }
    pub fn profiles(&self) -> Vec<Profile> {
        let raw = self.store.lock().unwrap().profiles_raw().unwrap_or_default();
        let mut v: Vec<Profile> = raw.iter().filter_map(|s| serde_json::from_str::<Profile>(s).ok()).map(|mut p| { p.sanitize(); p }).collect();
        if v.is_empty() {
            v = fristy_core::profiles::builtin_profiles();
        }
        v
    }
}
