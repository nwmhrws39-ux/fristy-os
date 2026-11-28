//! Transactional execution of an [`ApplyPlan`] with automatic backup and
//! rollback, plus full / per-setting restoration of Windows defaults.

use crate::backup::{NativeState, Store, StoreError};
use crate::plan::{ApplyPlan, Component, Op, RegData};
use crate::platform::{Platform, PlatformError};
use crate::theme::Theme;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error("store: {0}")]
    Store(#[from] StoreError),
    #[error("step {step} failed: {source}; {rolled_back} change(s) rolled back")]
    Failed { step: usize, source: PlatformError, rolled_back: usize, rollback_errors: Vec<String> },
    #[error("platform: {0}")]
    Platform(#[from] PlatformError),
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplyReport {
    pub executed: usize,
    pub snapshot_id: i64,
    pub originals_captured: usize,
}

enum Undo {
    Reg { key: String, name: String, prev: Option<RegData> },
    AutoHide(bool),
    Wallpaper(String),
    TaskbarVisible(bool),
    TaskbarEffectOff,
    TaskbarShapeOff,
    Component(Component, bool),
}

pub const COLOR_AREA: &str = "ImmersiveColorSet";
pub const TRAY_AREA: &str = "TraySettings";

/// Current values of everything a plan would touch (for snapshots).
fn native_state(p: &dyn Platform, plan: &ApplyPlan) -> Result<NativeState, PlatformError> {
    let mut registry = Vec::new();
    for op in &plan.ops {
        if let Op::SetRegistry { key, name, .. } = op {
            registry.push((key.clone(), name.clone(), p.reg_read(key, name)?));
        }
    }
    Ok(NativeState { registry, auto_hide: p.native_auto_hide().ok(), wallpapers: p.wallpapers().unwrap_or_default() })
}

pub fn apply(p: &dyn Platform, store: &Store, theme: &Theme, plan: &ApplyPlan, previous: Option<&Theme>) -> Result<ApplyReport, ApplyError> {
    // 1. Preserve originals (write-once) before anything changes.
    let mut captured = 0;
    for op in &plan.ops {
        match op {
            Op::SetRegistry { key, name, .. } => {
                let cur = p.reg_read(key, name)?;
                captured += store.capture_original(key, name, cur.as_ref())? as usize;
            }
            Op::SetNativeAutoHide { .. } => {
                captured += store.capture_original_misc("native_auto_hide", &p.native_auto_hide()?.to_string())? as usize;
            }
            Op::SetWallpaper { .. } => {
                let w = serde_json::to_string(&p.wallpapers()?).map_err(|e| StoreError::Other(e.to_string()))?;
                captured += store.capture_original_misc("wallpapers", &w)? as usize;
            }
            _ => {}
        }
    }
    // 2. Automatic snapshot of the state we are about to leave.
    let snap = store.save_snapshot("Before applying theme", true, previous.unwrap_or(&Theme::default()), &native_state(p, plan)?)?;

    // 3. Execute with an undo journal.
    let mut journal: Vec<Undo> = Vec::new();
    for (i, op) in plan.ops.iter().enumerate() {
        let r: Result<(), PlatformError> = (|| {
            match op {
                Op::SetRegistry { key, name, data } => {
                    let prev = p.reg_read(key, name)?;
                    p.reg_write(key, name, data)?;
                    journal.push(Undo::Reg { key: key.clone(), name: name.clone(), prev });
                }
                Op::SetNativeAutoHide { enabled } => {
                    let prev = p.native_auto_hide()?;
                    p.set_native_auto_hide(*enabled)?;
                    journal.push(Undo::AutoHide(prev));
                }
                Op::SetWallpaper { resource } => {
                    let path = p.resolve_resource(resource)?;
                    let prev = p.wallpapers()?.into_iter().next().map(|w| w.1).unwrap_or_default();
                    p.set_wallpaper(None, &path)?;
                    journal.push(Undo::Wallpaper(prev));
                }
                Op::ReloadCursors => p.reload_cursors()?,
                Op::BroadcastColorChange => p.broadcast_setting_change(COLOR_AREA)?,
                Op::BroadcastTraySettings => p.broadcast_setting_change(TRAY_AREA)?,
                Op::StartComponent { component } => {
                    p.set_component(*component, true)?;
                    journal.push(Undo::Component(*component, false));
                }
                Op::StopComponent { component } => {
                    p.set_component(*component, false)?;
                }
                Op::SetNativeTaskbarEffect { effect } => {
                    p.set_native_taskbar_effect(*effect)?;
                    journal.push(Undo::TaskbarEffectOff);
                }
                Op::SetNativeTaskbarShape { shape } => {
                    p.set_native_taskbar_shape(*shape)?;
                    journal.push(Undo::TaskbarShapeOff);
                }
                Op::HideNativeTaskbar => {
                    p.set_native_taskbar_visible(false)?;
                    journal.push(Undo::TaskbarVisible(true));
                }
                Op::ShowNativeTaskbar => p.set_native_taskbar_visible(true)?,
            }
            Ok(())
        })();
        if let Err(e) = r {
            let n = journal.len();
            let errs = rollback(p, journal);
            return Err(ApplyError::Failed { step: i, source: e, rolled_back: n, rollback_errors: errs });
        }
    }
    store.push_history(theme)?;
    Ok(ApplyReport { executed: plan.ops.len(), snapshot_id: snap, originals_captured: captured })
}

fn rollback(p: &dyn Platform, journal: Vec<Undo>) -> Vec<String> {
    let mut errs = Vec::new();
    for u in journal.into_iter().rev() {
        let r = match u {
            Undo::Reg { key, name, prev: Some(d) } => p.reg_write(&key, &name, &d),
            Undo::Reg { key, name, prev: None } => p.reg_delete(&key, &name),
            Undo::AutoHide(v) => p.set_native_auto_hide(v),
            Undo::Wallpaper(w) => p.set_wallpaper(None, &w),
            Undo::TaskbarVisible(v) => p.set_native_taskbar_visible(v),
            Undo::TaskbarEffectOff => p.set_native_taskbar_effect(normal_effect()),
            Undo::TaskbarShapeOff => p.set_native_taskbar_shape(crate::native_taskbar::NativeTaskbarShape::FULL),
            Undo::Component(c, v) => p.set_component(c, v),
        };
        if let Err(e) = r {
            errs.push(e.to_string());
        }
    }
    let _ = p.broadcast_setting_change(COLOR_AREA);
    errs
}

pub fn normal_effect() -> crate::theme::NativeTaskbarEffect {
    crate::theme::NativeTaskbarEffect { mode: crate::theme::NativeTaskbarMode::Normal, color: crate::color::Color::rgba(0, 0, 0, 0) }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RestoreReport {
    pub restored: Vec<String>,
    pub errors: Vec<String>,
}

/// Restore every Windows setting FRISTY ever changed to its pre-FRISTY value,
/// stop all FRISTY surfaces and show the native taskbar. Best effort: keeps
/// going after individual failures and reports them.
pub fn restore_windows_defaults(p: &dyn Platform, store: &Store) -> Result<RestoreReport, StoreError> {
    let mut rep = RestoreReport::default();
    // Visibility first: the user must get a working taskbar even if
    // everything else fails.
    if let Err(e) = p.set_native_taskbar_visible(true) {
        rep.errors.push(format!("show taskbar: {e}"));
    }
    if let Err(e) = p.set_native_taskbar_effect(normal_effect()) {
        rep.errors.push(format!("taskbar effect: {e}"));
    }
    if let Err(e) = p.set_native_taskbar_shape(crate::native_taskbar::NativeTaskbarShape::FULL) {
        rep.errors.push(format!("taskbar shape: {e}"));
    }
    for c in [Component::Taskbar, Component::StartMenu, Component::Dock, Component::Island, Component::Widgets, Component::LiveWallpaper, Component::StartOverlay, Component::ClockOverlay] {
        let _ = p.set_component(c, false);
    }
    for o in store.originals()? {
        let r = match &o.data {
            Some(d) => p.reg_write(&o.key, &o.name, d),
            None => p.reg_delete(&o.key, &o.name),
        };
        match r {
            Ok(()) => rep.restored.push(format!("{}\\{}", o.key, o.name)),
            Err(e) => rep.errors.push(format!("{}\\{}: {e}", o.key, o.name)),
        }
    }
    if let Some(v) = store.original_misc("native_auto_hide")? {
        match p.set_native_auto_hide(v == "true") {
            Ok(()) => rep.restored.push("taskbar auto-hide".into()),
            Err(e) => rep.errors.push(format!("auto-hide: {e}")),
        }
    }
    if let Some(w) = store.original_misc("wallpapers")? {
        if let Ok(list) = serde_json::from_str::<Vec<(String, String)>>(&w) {
            for (mon, path) in list {
                match p.set_wallpaper(Some(&mon), &path) {
                    Ok(()) => rep.restored.push(format!("wallpaper {mon}")),
                    Err(e) => rep.errors.push(format!("wallpaper {mon}: {e}")),
                }
            }
        }
    }
    let _ = p.reload_cursors();
    let _ = p.broadcast_setting_change(COLOR_AREA);
    let _ = p.broadcast_setting_change(TRAY_AREA);
    if rep.errors.is_empty() {
        store.clear_originals()?;
    }
    Ok(rep)
}

/// Restore a single registry-backed setting to its original value.
pub fn restore_one(p: &dyn Platform, store: &Store, key: &str, name: &str) -> Result<bool, ApplyError> {
    let Some(o) = store.original(key, name)? else { return Ok(false) };
    match &o.data {
        Some(d) => p.reg_write(&o.key, &o.name, d)?,
        None => p.reg_delete(&o.key, &o.name)?,
    }
    p.broadcast_setting_change(COLOR_AREA)?;
    store.forget_original(&o.key, &o.name)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::{detect, WindowsVersion};
    use crate::plan::{plan, PlanOptions, EXPLORER_ADV, PERSONALIZE};
    use crate::platform::FakePlatform;
    use crate::presets::builtin;

    fn setup() -> (FakePlatform, Store) {
        let p = FakePlatform::new();
        p.seed(PERSONALIZE, "AppsUseLightTheme", RegData::Dword(1));
        p.seed(EXPLORER_ADV, "TaskbarAl", RegData::Dword(1));
        (p, Store::open_in_memory().unwrap())
    }

    #[test]
    fn apply_then_restore_defaults_returns_exact_original_state() {
        let (p, s) = setup();
        let before = p.reg.lock().unwrap().clone();
        let caps = detect(WindowsVersion::new(22631), true);
        let t = builtin("clean-professional").unwrap();
        let pl = plan(&t, &caps, &PlanOptions { allow_hide_native_taskbar: true, ..Default::default() });
        let rep = apply(&p, &s, &t, &pl, None).unwrap();
        assert!(rep.originals_captured > 0);
        assert_eq!(p.get(EXPLORER_ADV, "TaskbarAl"), Some(RegData::Dword(0)));
        assert_eq!(p.get(PERSONALIZE, "AppsUseLightTheme"), Some(RegData::Dword(1)));

        // apply a second theme: originals must still be the pre-FRISTY ones
        let t2 = builtin("amoled-black").unwrap();
        apply(&p, &s, &t2, &plan(&t2, &caps, &PlanOptions::default()), Some(&t)).unwrap();
        assert_eq!(p.get(PERSONALIZE, "AppsUseLightTheme"), Some(RegData::Dword(0)));

        let r = restore_windows_defaults(&p, &s).unwrap();
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert_eq!(*p.reg.lock().unwrap(), before, "registry identical to pre-FRISTY state");
        assert!(*p.taskbar_visible.lock().unwrap());
        assert_eq!(*p.taskbar_effect.lock().unwrap(), crate::theme::NativeTaskbarMode::Normal);
        assert_eq!(*p.taskbar_shape.lock().unwrap(), None);
        assert!(p.components.lock().unwrap().values().all(|v| !v));
    }

    #[test]
    fn failure_rolls_back_everything() {
        let (p, s) = setup();
        let before = p.reg.lock().unwrap().clone();
        let caps = detect(WindowsVersion::new(22631), true);
        let t = builtin("fristy-purple").unwrap();
        let pl = plan(&t, &caps, &PlanOptions::default());
        *p.fail_on_call.lock().unwrap() = Some(4);
        let e = apply(&p, &s, &t, &pl, None).unwrap_err();
        assert!(matches!(e, ApplyError::Failed { rolled_back: 3, .. }), "{e}");
        assert_eq!(*p.reg.lock().unwrap(), before);
        assert!(!s.can_undo().unwrap() && s.current_theme().unwrap().is_none(), "failed apply not recorded in history");
    }

    #[test]
    fn restore_single_setting() {
        let (p, s) = setup();
        let caps = detect(WindowsVersion::new(22631), true);
        let t = builtin("clean-professional").unwrap();
        apply(&p, &s, &t, &plan(&t, &caps, &PlanOptions::default()), None).unwrap();
        assert!(restore_one(&p, &s, EXPLORER_ADV, "TaskbarAl").unwrap());
        assert_eq!(p.get(EXPLORER_ADV, "TaskbarAl"), Some(RegData::Dword(1)));
        assert!(!restore_one(&p, &s, EXPLORER_ADV, "TaskbarAl").unwrap());
    }

    #[test]
    fn values_that_did_not_exist_are_deleted_on_restore() {
        let (p, s) = setup();
        let caps = detect(WindowsVersion::new(22631), true);
        let t = builtin("glass").unwrap(); // sets EnableTransparency, not seeded
        apply(&p, &s, &t, &plan(&t, &caps, &PlanOptions::default()), None).unwrap();
        assert!(p.get(PERSONALIZE, "EnableTransparency").is_some());
        restore_windows_defaults(&p, &s).unwrap();
        assert!(p.get(PERSONALIZE, "EnableTransparency").is_none());
    }
}
