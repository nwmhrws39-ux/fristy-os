//! `fristy_core::platform::Platform` implemented with real Windows APIs.

use crate::{registry, system, taskbar, wallpaper};
use fristy_core::plan::{Component, RegData};
use fristy_core::platform::{Platform, PlatformError};
use std::path::PathBuf;
use std::sync::Arc;

/// The effect currently requested for the Windows taskbar (re-applied
/// periodically because Explorer resets it).
pub static ACTIVE_EFFECT: std::sync::Mutex<Option<fristy_core::theme::NativeTaskbarEffect>> = std::sync::Mutex::new(None);

pub fn reapply_native_effect() {
    if let Some(fx) = *ACTIVE_EFFECT.lock().unwrap() {
        let _ = taskbar::set_native_effect(fx);
    }
    taskbar::reapply_native_shape();
    taskbar::keep_native_hidden();
}

pub type ComponentHook = Arc<dyn Fn(Component, bool) -> Result<(), String> + Send + Sync>;

pub struct WinPlatform {
    library: PathBuf,
    components: ComponentHook,
}

impl WinPlatform {
    /// `components` starts/stops FRISTY surfaces (implemented by the app).
    pub fn new(library: PathBuf, components: ComponentHook) -> Self {
        Self { library, components }
    }
}

pub fn fristy_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\AppData\Local"));
    base.join("FRISTY")
}

impl Platform for WinPlatform {
    fn reg_read(&self, key: &str, name: &str) -> Result<Option<RegData>, PlatformError> {
        registry::read_hkcu(key, name)
    }
    fn reg_write(&self, key: &str, name: &str, data: &RegData) -> Result<(), PlatformError> {
        registry::write_hkcu(key, name, data)
    }
    fn reg_delete(&self, key: &str, name: &str) -> Result<(), PlatformError> {
        registry::delete_hkcu_value(key, name)
    }
    fn native_auto_hide(&self) -> Result<bool, PlatformError> {
        Ok(taskbar::native_auto_hide())
    }
    fn set_native_auto_hide(&self, enabled: bool) -> Result<(), PlatformError> {
        taskbar::set_native_auto_hide(enabled)
    }
    fn wallpapers(&self) -> Result<Vec<(String, String)>, PlatformError> {
        wallpaper::current()
    }
    fn set_wallpaper(&self, monitor_id: Option<&str>, path: &str) -> Result<(), PlatformError> {
        wallpaper::set(monitor_id, path, None)
    }
    fn reload_cursors(&self) -> Result<(), PlatformError> {
        system::reload_cursors()
    }
    fn broadcast_setting_change(&self, area: &str) -> Result<(), PlatformError> {
        taskbar::broadcast_setting_change(area);
        Ok(())
    }
    fn set_native_taskbar_visible(&self, visible: bool) -> Result<(), PlatformError> {
        taskbar::set_native_visible(visible)
    }
    fn set_native_taskbar_effect(&self, fx: fristy_core::theme::NativeTaskbarEffect) -> Result<(), PlatformError> {
        let r = taskbar::set_native_effect(fx);
        *ACTIVE_EFFECT.lock().unwrap() = if fx.mode == fristy_core::theme::NativeTaskbarMode::Normal { None } else { Some(fx) };
        r
    }
    fn set_native_taskbar_shape(&self, s: fristy_core::native_taskbar::NativeTaskbarShape) -> Result<(), PlatformError> {
        taskbar::set_native_shape(s)
    }
    fn set_component(&self, c: Component, running: bool) -> Result<(), PlatformError> {
        (self.components)(c, running).map_err(PlatformError::Api)
    }
    fn resolve_resource(&self, r: &str) -> Result<String, PlatformError> {
        if !fristy_core::theme::is_safe_resource_ref(r) {
            return Err(PlatformError::NotAllowed(r.into()));
        }
        let rel = r.trim_start_matches("fristy://");
        let mut p = self.library.clone();
        for seg in rel.split('/') {
            p.push(seg);
        }
        // Built-in wallpapers resolve to `<id>.jpg`/`.png` inside the library.
        if !p.exists() {
            for ext in ["jpg", "png", "jpeg"] {
                let c = p.with_extension(ext);
                if c.exists() {
                    return Ok(c.to_string_lossy().into_owned());
                }
            }
            return Err(PlatformError::NotAllowed(format!("resource not installed: {r}")));
        }
        let canon = p.canonicalize().map_err(|e| PlatformError::Api(e.to_string()))?;
        let lib = self.library.canonicalize().map_err(|e| PlatformError::Api(e.to_string()))?;
        if !canon.starts_with(&lib) {
            return Err(PlatformError::NotAllowed("resource escapes the FRISTY library".into()));
        }
        Ok(p.to_string_lossy().into_owned())
    }
}

/// Emergency restore that needs no database, no WebView and no UI: shows
/// the native taskbar (all monitors), detaches nothing else. Used by the
/// watchdog, the hotkey and `FristyOS.exe --emergency-restore`.
pub fn emergency_show_desktop() {
    let _ = taskbar::set_native_visible(true);
    *ACTIVE_EFFECT.lock().unwrap() = None;
    let _ = taskbar::set_native_effect(fristy_core::apply::normal_effect());
    taskbar::clear_native_shape();
    taskbar::restart_explorer_if_missing();
    taskbar::broadcast_setting_change("TraySettings");
}
