//! The narrow interface between FRISTY logic and Windows. `fristy-win`
//! implements it with Win32; tests use [`FakePlatform`].

use crate::plan::{Component, RegData};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("registry write refused: {0}")]
    NotAllowed(String),
    #[error("Windows API error: {0}")]
    Api(String),
    #[error("not supported: {0}")]
    Unsupported(String),
}

pub trait Platform: Send + Sync {
    fn reg_read(&self, key: &str, name: &str) -> Result<Option<RegData>, PlatformError>;
    fn reg_write(&self, key: &str, name: &str, data: &RegData) -> Result<(), PlatformError>;
    fn reg_delete(&self, key: &str, name: &str) -> Result<(), PlatformError>;
    fn native_auto_hide(&self) -> Result<bool, PlatformError>;
    fn set_native_auto_hide(&self, enabled: bool) -> Result<(), PlatformError>;
    /// Returns the current wallpaper path for every monitor (for backup).
    fn wallpapers(&self) -> Result<Vec<(String, String)>, PlatformError>;
    fn set_wallpaper(&self, monitor_id: Option<&str>, path: &str) -> Result<(), PlatformError>;
    fn reload_cursors(&self) -> Result<(), PlatformError>;
    fn broadcast_setting_change(&self, area: &str) -> Result<(), PlatformError>;
    fn set_native_taskbar_visible(&self, visible: bool) -> Result<(), PlatformError>;
    /// Apply (or with mode Normal, remove) an effect on the Windows taskbar.
    fn set_native_taskbar_effect(&self, fx: crate::theme::NativeTaskbarEffect) -> Result<(), PlatformError>;
    /// Apply a window-region shape to the Windows taskbar (FULL removes it).
    fn set_native_taskbar_shape(&self, s: crate::native_taskbar::NativeTaskbarShape) -> Result<(), PlatformError>;
    fn set_component(&self, c: Component, running: bool) -> Result<(), PlatformError>;
    /// Resolve a `fristy://` resource to an absolute file path inside the
    /// FRISTY library. Must refuse anything outside it.
    fn resolve_resource(&self, r: &str) -> Result<String, PlatformError>;
}

/// In-memory platform used by unit tests and the UI preview.
#[derive(Default)]
pub struct FakePlatform {
    pub reg: Mutex<HashMap<(String, String), RegData>>,
    pub auto_hide: Mutex<bool>,
    pub wallpaper: Mutex<String>,
    pub taskbar_visible: Mutex<bool>,
    pub taskbar_effect: Mutex<crate::theme::NativeTaskbarMode>,
    pub taskbar_shape: Mutex<Option<crate::native_taskbar::NativeTaskbarShape>>,
    pub components: Mutex<HashMap<Component, bool>>,
    pub log: Mutex<Vec<String>>,
    /// Make the N-th mutating call fail (1-based) to exercise rollback.
    pub fail_on_call: Mutex<Option<usize>>,
    calls: Mutex<usize>,
}

impl FakePlatform {
    pub fn new() -> Self {
        let p = Self::default();
        *p.taskbar_visible.lock().unwrap() = true;
        *p.wallpaper.lock().unwrap() = r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into();
        p
    }
    fn k(key: &str, name: &str) -> (String, String) {
        (key.to_ascii_lowercase(), name.to_ascii_lowercase())
    }
    pub fn get(&self, key: &str, name: &str) -> Option<RegData> {
        self.reg.lock().unwrap().get(&Self::k(key, name)).cloned()
    }
    pub fn seed(&self, key: &str, name: &str, d: RegData) {
        self.reg.lock().unwrap().insert(Self::k(key, name), d);
    }
    fn tick(&self, what: String) -> Result<(), PlatformError> {
        let mut c = self.calls.lock().unwrap();
        *c += 1;
        if *self.fail_on_call.lock().unwrap() == Some(*c) {
            return Err(PlatformError::Api(format!("injected failure at {what}")));
        }
        self.log.lock().unwrap().push(what);
        Ok(())
    }
}

impl Platform for FakePlatform {
    fn reg_read(&self, key: &str, name: &str) -> Result<Option<RegData>, PlatformError> {
        Ok(self.get(key, name))
    }
    fn reg_write(&self, key: &str, name: &str, data: &RegData) -> Result<(), PlatformError> {
        if !crate::plan::is_allowed_write(key, name, data) {
            return Err(PlatformError::NotAllowed(format!("{key}\\{name}")));
        }
        self.tick(format!("write {key}\\{name}"))?;
        self.reg.lock().unwrap().insert(Self::k(key, name), data.clone());
        Ok(())
    }
    fn reg_delete(&self, key: &str, name: &str) -> Result<(), PlatformError> {
        self.tick(format!("delete {key}\\{name}"))?;
        self.reg.lock().unwrap().remove(&Self::k(key, name));
        Ok(())
    }
    fn native_auto_hide(&self) -> Result<bool, PlatformError> {
        Ok(*self.auto_hide.lock().unwrap())
    }
    fn set_native_auto_hide(&self, enabled: bool) -> Result<(), PlatformError> {
        self.tick(format!("autohide {enabled}"))?;
        *self.auto_hide.lock().unwrap() = enabled;
        Ok(())
    }
    fn wallpapers(&self) -> Result<Vec<(String, String)>, PlatformError> {
        Ok(vec![("MONITOR0".into(), self.wallpaper.lock().unwrap().clone())])
    }
    fn set_wallpaper(&self, _m: Option<&str>, path: &str) -> Result<(), PlatformError> {
        self.tick(format!("wallpaper {path}"))?;
        *self.wallpaper.lock().unwrap() = path.into();
        Ok(())
    }
    fn reload_cursors(&self) -> Result<(), PlatformError> {
        self.tick("reload cursors".into())
    }
    fn broadcast_setting_change(&self, area: &str) -> Result<(), PlatformError> {
        self.tick(format!("broadcast {area}"))
    }
    fn set_native_taskbar_visible(&self, visible: bool) -> Result<(), PlatformError> {
        self.tick(format!("taskbar visible {visible}"))?;
        *self.taskbar_visible.lock().unwrap() = visible;
        Ok(())
    }
    fn set_native_taskbar_effect(&self, fx: crate::theme::NativeTaskbarEffect) -> Result<(), PlatformError> {
        self.tick(format!("taskbar effect {:?}", fx.mode))?;
        *self.taskbar_effect.lock().unwrap() = fx.mode;
        Ok(())
    }
    fn set_native_taskbar_shape(&self, s: crate::native_taskbar::NativeTaskbarShape) -> Result<(), PlatformError> {
        self.tick(format!("taskbar shape {s:?}"))?;
        *self.taskbar_shape.lock().unwrap() = if s.is_full() { None } else { Some(s) };
        Ok(())
    }
    fn set_component(&self, c: Component, running: bool) -> Result<(), PlatformError> {
        self.tick(format!("component {c:?} {running}"))?;
        self.components.lock().unwrap().insert(c, running);
        Ok(())
    }
    fn resolve_resource(&self, r: &str) -> Result<String, PlatformError> {
        if !crate::theme::is_safe_resource_ref(r) {
            return Err(PlatformError::NotAllowed(r.into()));
        }
        Ok(format!(r"C:\Users\test\AppData\Local\FRISTY\library\{}", r.trim_start_matches("fristy://").replace('/', "\\")))
    }
}
