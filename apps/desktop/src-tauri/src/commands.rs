//! Tauri commands. Every command validates its input; none executes
//! arbitrary commands or writes outside the allowlisted locations.

use crate::state::{AppState, Settings};
use crate::surfaces;
use fristy_core::ai;
use fristy_core::apply::{self, ApplyReport, RestoreReport};
use fristy_core::backup::SnapshotMeta;
use fristy_core::capability::Capabilities;
use fristy_core::context_menu::MenuAction;
use fristy_core::metrics::Snapshot;
use fristy_core::notifications::{Filter, Notification};
use fristy_core::package::{self, InstalledPackage, PackageKind};
use fristy_core::plan::{self, ApplyPlan, Component};
use fristy_core::profiles::Profile;
use fristy_core::theme::{Issue, Theme};
use fristy_win::platform::WinPlatform;
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

pub fn platform(app: &AppHandle) -> WinPlatform {
    let a = app.clone();
    let lib = app.state::<AppState>().library.clone();
    WinPlatform::new(lib, Arc::new(move |c, on| surfaces::set_component(&a, c, on)))
}

/// Platform whose component start/stop requests are only *recorded*. Used
/// while the database lock is held: creating windows needs the event loop,
/// which may itself be waiting for that lock (deadlock). Run the recorded
/// requests with `run_deferred` after the lock is released.
pub fn deferred_platform(app: &AppHandle) -> (WinPlatform, Arc<std::sync::Mutex<Vec<(Component, bool)>>>) {
    let q: Arc<std::sync::Mutex<Vec<(Component, bool)>>> = Default::default();
    let q2 = q.clone();
    let lib = app.state::<AppState>().library.clone();
    (WinPlatform::new(lib, Arc::new(move |c, on| { q2.lock().unwrap().push((c, on)); Ok(()) })), q)
}

pub fn run_deferred(app: &AppHandle, q: &std::sync::Mutex<Vec<(Component, bool)>>) -> Vec<String> {
    let reqs = std::mem::take(&mut *q.lock().unwrap());
    let mut errs = Vec::new();
    for (c, on) in reqs {
        if let Err(e) = surfaces::set_component(app, c, on) {
            log::warn!("component {c:?} -> {on}: {e}");
            errs.push(format!("{c:?}: {e}"));
        }
    }
    errs
}

#[derive(Serialize)]
pub struct Boot {
    pub version: String,
    pub windows: String,
    pub caps: Capabilities,
    pub theme: Theme,
    pub settings: Settings,
    pub safe_mode: bool,
    pub start: fristy_core::recovery::StartDecision,
    pub can_undo: bool,
    pub can_redo: bool,
    pub emergency_hotkey: &'static str,
}

#[tauri::command(async)]
pub fn boot(st: State<AppState>) -> R<Boot> {
    let store = st.store.lock().unwrap();
    Ok(Boot {
        version: env!("CARGO_PKG_VERSION").into(),
        windows: format!("{} ({}) build {}.{}", st.caps.version.marketing_name(), fristy_win::version::display_version().unwrap_or_default(), st.caps.version.build, st.caps.version.ubr),
        caps: st.caps.clone(),
        theme: st.theme.lock().unwrap().clone(),
        settings: st.settings.lock().unwrap().clone(),
        safe_mode: *st.safe_mode.lock().unwrap(),
        start: st.start.clone(),
        can_undo: store.can_undo().unwrap_or(false),
        can_redo: store.can_redo().unwrap_or(false),
        emergency_hotkey: fristy_core::recovery::EMERGENCY_HOTKEY,
    })
}

#[tauri::command(async)]
pub fn presets() -> Vec<Theme> {
    fristy_core::presets::builtin_themes()
}

#[derive(Serialize)]
pub struct Validated {
    pub theme: Theme,
    pub issues: Vec<Issue>,
    pub lint: Vec<Issue>,
    pub plan: ApplyPlan,
}

/// Sanitize a candidate theme and compute what applying it would do.
#[tauri::command(async)]
pub fn preview_theme(st: State<AppState>, theme: serde_json::Value) -> R<Validated> {
    let (t, issues) = Theme::from_untrusted_json(&theme.to_string()).map_err(e)?;
    let p = plan::plan(&t, &st.caps, &st.settings.lock().unwrap().plan);
    Ok(Validated { lint: t.lint(), theme: t, issues, plan: p })
}

pub fn apply_inner(app: &AppHandle, t: Theme) -> R<ApplyReport> {
    do_apply(app, t)
}

fn do_apply(app: &AppHandle, t: Theme) -> R<ApplyReport> {
    let st = app.state::<AppState>();
    if *st.safe_mode.lock().unwrap() {
        return Err("Safe mode is active. Leave safe mode in Settings → Recovery first.".into());
    }
    let opts = st.settings.lock().unwrap().plan.clone();
    let p = plan::plan(&t, &st.caps, &opts);
    let prev = st.theme.lock().unwrap().clone();
    // components read the theme from state, so set it before executing
    *st.theme.lock().unwrap() = t.clone();
    let (pf, queue) = deferred_platform(app);
    let res = {
        let store = st.store.lock().unwrap();
        apply::apply(&pf, &store, &t, &p, Some(&prev))
    };
    // database lock released — now it is safe to create/destroy windows
    let surface_errors = if res.is_ok() { run_deferred(app, &queue) } else { Vec::new() };
    if !surface_errors.is_empty() {
        notify(app, "fristy", "FRISTY OS", "Some FRISTY surfaces could not start", &surface_errors.join("\n"), fristy_core::notifications::Priority::High, fristy_core::notifications::Source::Fristy);
    }
    match res {
        Ok(r) => {
            let _ = app.emit("theme-changed", &t);
            Ok(r)
        }
        Err(err) => {
            *st.theme.lock().unwrap() = prev.clone();
            let _ = app.emit("theme-changed", &prev);
            Err(err.to_string())
        }
    }
}

#[tauri::command]
pub async fn apply_theme(app: AppHandle, theme: serde_json::Value) -> R<ApplyReport> {
    let (t, _) = Theme::from_untrusted_json(&theme.to_string()).map_err(e)?;
    do_apply(&app, t)
}

#[tauri::command]
pub async fn undo(app: AppHandle) -> R<Option<Theme>> {
    let st = app.state::<AppState>();
    let t = st.store.lock().unwrap().undo().map_err(e)?;
    if let Some(t) = &t {
        reapply_without_history(&app, t.clone())?;
    }
    Ok(t)
}

#[tauri::command]
pub async fn redo(app: AppHandle) -> R<Option<Theme>> {
    let st = app.state::<AppState>();
    let t = st.store.lock().unwrap().redo().map_err(e)?;
    if let Some(t) = &t {
        reapply_without_history(&app, t.clone())?;
    }
    Ok(t)
}

/// Apply for undo/redo: executes the plan but keeps the history cursor.
fn reapply_without_history(app: &AppHandle, t: Theme) -> R<()> {
    let st = app.state::<AppState>();
    let opts = st.settings.lock().unwrap().plan.clone();
    let p = plan::plan(&t, &st.caps, &opts);
    *st.theme.lock().unwrap() = t.clone();
    let pf = platform(app);
    for op in &p.ops {
        let r = match op {
            plan::Op::SetRegistry { key, name, data } => fristy_core::platform::Platform::reg_write(&pf, key, name, data),
            plan::Op::SetNativeAutoHide { enabled } => fristy_core::platform::Platform::set_native_auto_hide(&pf, *enabled),
            plan::Op::BroadcastColorChange => fristy_core::platform::Platform::broadcast_setting_change(&pf, apply::COLOR_AREA),
            plan::Op::BroadcastTraySettings => fristy_core::platform::Platform::broadcast_setting_change(&pf, apply::TRAY_AREA),
            plan::Op::StartComponent { component } => fristy_core::platform::Platform::set_component(&pf, *component, true),
            plan::Op::StopComponent { component } => fristy_core::platform::Platform::set_component(&pf, *component, false),
            plan::Op::HideNativeTaskbar => fristy_core::platform::Platform::set_native_taskbar_visible(&pf, false),
            plan::Op::SetNativeTaskbarEffect { effect } => fristy_core::platform::Platform::set_native_taskbar_effect(&pf, *effect),
            plan::Op::SetNativeTaskbarShape { shape } => fristy_core::platform::Platform::set_native_taskbar_shape(&pf, *shape),
            plan::Op::ShowNativeTaskbar => fristy_core::platform::Platform::set_native_taskbar_visible(&pf, true),
            plan::Op::ReloadCursors => fristy_core::platform::Platform::reload_cursors(&pf),
            plan::Op::SetWallpaper { resource } => fristy_core::platform::Platform::resolve_resource(&pf, resource).and_then(|p| fristy_core::platform::Platform::set_wallpaper(&pf, None, &p)),
        };
        if let Err(err) = r {
            log::warn!("undo/redo step failed: {err}");
        }
    }
    let _ = app.emit("theme-changed", &t);
    Ok(())
}

#[tauri::command]
pub async fn restore_windows_defaults(app: AppHandle) -> R<RestoreReport> {
    let st = app.state::<AppState>();
    let (pf, queue) = deferred_platform(&app);
    let rep = {
        let store = st.store.lock().unwrap();
        apply::restore_windows_defaults(&pf, &store).map_err(e)?
    };
    run_deferred(&app, &queue);
    surfaces::stop_all(&app);
    for a in &st.settings.lock().unwrap().context_menu {
        let _ = fristy_win::context_menu::unregister(a);
    }
    let _ = fristy_win::system::set_mouse_trails(0);
    let mut t = st.theme.lock().unwrap();
    *t = Theme::default();
    let _ = app.emit("theme-changed", &*t);
    Ok(rep)
}

#[tauri::command(async)]
pub fn restore_setting(app: AppHandle, key: String, name: String) -> R<bool> {
    let st = app.state::<AppState>();
    let store = st.store.lock().unwrap();
    apply::restore_one(&platform(&app), &store, &key, &name).map_err(e)
}

#[tauri::command(async)]
pub fn originals(st: State<AppState>) -> R<Vec<fristy_core::backup::OriginalValue>> {
    st.store.lock().unwrap().originals().map_err(e)
}

#[tauri::command(async)]
pub fn snapshots(st: State<AppState>) -> R<Vec<SnapshotMeta>> {
    st.store.lock().unwrap().snapshots().map_err(e)
}

#[tauri::command(async)]
pub fn save_snapshot(app: AppHandle, label: String) -> R<i64> {
    let st = app.state::<AppState>();
    let t = st.theme.lock().unwrap().clone();
    let p = plan::plan(&t, &st.caps, &st.settings.lock().unwrap().plan);
    let pf = platform(&app);
    let mut reg = Vec::new();
    for op in &p.ops {
        if let plan::Op::SetRegistry { key, name, .. } = op {
            reg.push((key.clone(), name.clone(), fristy_core::platform::Platform::reg_read(&pf, key, name).ok().flatten()));
        }
    }
    let ns = fristy_core::backup::NativeState { registry: reg, auto_hide: Some(fristy_win::taskbar::native_auto_hide()), wallpapers: fristy_win::wallpaper::current().unwrap_or_default() };
    let id = st.store.lock().unwrap().save_snapshot(&label, false, &t, &ns).map_err(e)?;
    Ok(id)
}

#[tauri::command]
pub async fn restore_snapshot(app: AppHandle, id: i64) -> R<ApplyReport> {
    let (t, _ns) = app.state::<AppState>().store.lock().unwrap().snapshot(id).map_err(e)?;
    do_apply(&app, t)
}

#[tauri::command(async)]
pub fn delete_snapshot(st: State<AppState>, id: i64) -> R<()> {
    st.store.lock().unwrap().delete_snapshot(id).map_err(e)
}

#[tauri::command(async)]
pub fn user_themes(st: State<AppState>) -> R<Vec<Theme>> {
    st.store.lock().unwrap().user_themes().map_err(e)
}

#[tauri::command(async)]
pub fn save_user_theme(st: State<AppState>, theme: serde_json::Value) -> R<Theme> {
    let (t, _) = Theme::from_untrusted_json(&theme.to_string()).map_err(e)?;
    st.store.lock().unwrap().save_user_theme(&t).map_err(e)?;
    Ok(t)
}

#[tauri::command(async)]
pub fn delete_user_theme(st: State<AppState>, id: String) -> R<()> {
    st.store.lock().unwrap().delete_user_theme(&id).map_err(e)
}

/// Import theme JSON (from a file the user picked in the UI).
#[tauri::command(async)]
pub fn import_theme(json: String) -> R<Validated> {
    let (t, issues) = Theme::from_untrusted_json(&json).map_err(e)?;
    Ok(Validated { lint: t.lint(), plan: ApplyPlan::default(), theme: t, issues })
}

#[tauri::command(async)]
pub fn set_settings(app: AppHandle, settings: Settings) -> R<Settings> {
    let st = app.state::<AppState>();
    let mut s = settings;
    s.analytics = false;
    if let Some(h) = &s.store_host {
        if h.contains('/') || h.contains(':') || !h.contains('.') || h.len() > 253 {
            return Err("store host must be a plain host name".into());
        }
    }
    let old_autostart = st.settings.lock().unwrap().autostart;
    if s.autostart != old_autostart {
        crate::cli::set_autostart(s.autostart).map_err(e)?;
    }
    let _ = fristy_win::system::set_mouse_trails(s.pointer_trails);
    *st.settings.lock().unwrap() = s.clone();
    st.save_settings();
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

// ---- AI designer --------------------------------------------------------------

#[derive(Serialize)]
pub struct AiResult {
    pub proposal: ai::AiProposal,
    pub preview: Option<Theme>,
    pub plan: Option<ApplyPlan>,
    pub undo: bool,
    pub issues: Vec<Issue>,
}

#[tauri::command(async)]
pub fn ai_design(st: State<AppState>, request: String) -> R<AiResult> {
    if request.len() > 2000 {
        return Err("request too long".into());
    }
    let proposal = ai::interpret(&request);
    let cur = st.theme.lock().unwrap().clone();
    let pv = ai::preview(&cur, &proposal).map_err(e)?;
    let p = plan::plan(&pv.theme, &st.caps, &st.settings.lock().unwrap().plan);
    Ok(AiResult { undo: pv.undo_requested, issues: pv.issues, plan: Some(p), preview: Some(pv.theme), proposal })
}

// ---- metrics / budget -------------------------------------------------------

#[tauri::command(async)]
pub fn metrics(st: State<AppState>) -> Snapshot {
    st.sampler.lock().unwrap().sample()
}

#[tauri::command(async)]
pub fn budget(st: State<AppState>) -> Option<fristy_core::gaming::Budget> {
    st.budget.lock().unwrap().clone()
}

#[tauri::command(async)]
pub fn health(st: State<AppState>) -> fristy_core::metrics::HealthScore {
    let s = st.sampler.lock().unwrap().sample();
    let min_free = s.disks.iter().map(|d| d.free_bytes as f32 / d.total_bytes.max(1) as f32 * 100.0).fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.min(v))));
    let av = fristy_win::ecosystem::discover().into_iter().find(|(s, _)| s.id == "antivirus").and_then(|(s, d)| if s.installed { d.and_then(|d| d.api_port).and_then(|p| fristy_win::ecosystem::api_get(p, "/v1/status").ok()).and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok()).and_then(|v| v.get("protected").and_then(|x| x.as_bool())) } else { None });
    fristy_core::metrics::health_score(&fristy_core::metrics::HealthInputs {
        antivirus_ok: av,
        pending_reboot: None,
        min_disk_free_percent: min_free,
        ram_percent: s.ram_used_bytes.zip(s.ram_total_bytes).map(|(u, t)| u as f32 / t.max(1) as f32 * 100.0),
        max_temperature_c: s.temperatures.iter().map(|t| t.celsius).fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.max(v)))),
    })
}

// ---- windows / apps -----------------------------------------------------------

#[tauri::command(async)]
pub fn list_windows() -> Vec<fristy_win::windows_list::WindowInfo> {
    fristy_win::windows_list::list_windows()
}

#[tauri::command(async)]
pub fn monitors() -> Vec<fristy_win::windows_list::MonitorInfo> {
    fristy_win::windows_list::monitors()
}

#[tauri::command(async)]
pub fn window_action(hwnd: isize, action: String) -> R<()> {
    use fristy_win::windows_list as wl;
    let h = wl::hwnd(hwnd);
    if !wl::is_taskbar_window(h) && action != "restore" {
        return Err("not a taskbar window".into());
    }
    match action.as_str() {
        "toggle" => wl::toggle(h).map_err(e)?,
        "activate" => wl::activate(h).map_err(e)?,
        "minimize" => wl::minimize(h),
        "maximize" => wl::maximize(h),
        "restore" => wl::restore(h),
        "close" => wl::close(h),
        "topmost_on" => wl::set_topmost(h, true),
        "topmost_off" => wl::set_topmost(h, false),
        _ => return Err("unknown action".into()),
    }
    Ok(())
}

#[tauri::command(async)]
pub fn snap_window(hwnd: isize, monitor: usize, x: f32, y: f32, w: f32, h: f32) -> R<()> {
    let m = fristy_win::windows_list::monitors();
    let m = m.get(monitor).ok_or("no such monitor")?;
    let hw = fristy_win::windows_list::hwnd(hwnd);
    if !fristy_win::windows_list::is_taskbar_window(hw) {
        return Err("not an application window".into());
    }
    fristy_win::windows_list::place_percent(hw, m, x.clamp(0.0, 100.0), y.clamp(0.0, 100.0), w.clamp(5.0, 100.0), h.clamp(5.0, 100.0));
    Ok(())
}

#[tauri::command(async)]
pub fn thumbnail(window: tauri::WebviewWindow, src: isize, rect: [i32; 4]) -> R<isize> {
    let dest = window.hwnd().map_err(e)?.0 as isize;
    fristy_win::windows_list::thumbnail_register(fristy_win::windows_list::hwnd(dest), fristy_win::windows_list::hwnd(src), rect, 255).map_err(e)
}

#[tauri::command(async)]
pub fn thumbnail_close(id: isize) {
    fristy_win::windows_list::thumbnail_unregister(id)
}

#[tauri::command]
pub async fn list_apps() -> R<Vec<fristy_win::apps::App>> {
    tauri::async_runtime::spawn_blocking(fristy_win::apps::list_apps).await.map_err(e)?.map_err(e)
}

#[tauri::command]
pub async fn app_icon(id: String, size: Option<i32>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || fristy_win::apps::app_icon(&id, size.unwrap_or(48).clamp(16, 256))).await.ok().flatten()
}

#[tauri::command]
pub async fn file_icon(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        fristy_win::wallpaper::ensure_com();
        fristy_win::icons::shell_item_icon(&path, 48)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command(async)]
pub fn launch(target: String) -> R<()> {
    fristy_win::apps::launch(&target).map_err(e)
}

#[tauri::command(async)]
pub fn reveal(path: String) -> R<()> {
    fristy_win::apps::reveal(&path).map_err(e)
}

#[tauri::command]
pub async fn recent_files() -> Vec<fristy_win::apps::RecentFile> {
    tauri::async_runtime::spawn_blocking(|| fristy_win::apps::recent_files(20)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn search_files(query: String) -> Vec<fristy_win::apps::RecentFile> {
    tauri::async_runtime::spawn_blocking(move || fristy_win::apps::search_files(&query, 30)).await.unwrap_or_default()
}

#[tauri::command(async)]
pub fn known_folder(name: String) -> Option<String> {
    fristy_win::apps::known_folder_by_name(&name)
}

// ---- surfaces -------------------------------------------------------------------

#[tauri::command]
pub async fn toggle_surface(app: AppHandle, name: String) -> R<()> {
    let t = app.state::<AppState>().theme.lock().unwrap().clone();
    match name.as_str() {
        "start" => surfaces::toggle_start(&app, &t).map_err(e),
        "quick" | "notifications" => surfaces::toggle_panel(&app, &t, &name).map_err(e),
        "switcher" => surfaces::toggle_switcher(&app).map_err(e),
        "studio" => crate::open_studio(&app).map_err(e),
        _ => Err("unknown surface".into()),
    }
}

#[tauri::command]
pub async fn component(app: AppHandle, name: Component, on: bool) -> R<()> {
    surfaces::set_component(&app, name, on)
}

#[tauri::command(async)]
pub fn widget_to_bottom(window: tauri::WebviewWindow) {
    if let Ok(h) = window.hwnd() {
        surfaces::send_to_bottom(h.0 as isize);
    }
}

// ---- media / audio / power / quick settings -----------------------------------

#[tauri::command]
pub async fn now_playing() -> Option<fristy_win::media::NowPlaying> {
    tauri::async_runtime::spawn_blocking(fristy_win::media::now_playing).await.ok().flatten()
}

#[tauri::command]
pub async fn media_command(cmd: fristy_win::media::MediaCommand) -> bool {
    tauri::async_runtime::spawn_blocking(move || fristy_win::media::command(cmd)).await.unwrap_or(false)
}

#[derive(Serialize)]
pub struct QuickState {
    pub audio: fristy_win::audio::AudioState,
    pub radios: Option<Vec<fristy_win::system::Radio>>,
    pub power_plans: Vec<fristy_win::system::PowerPlan>,
    pub dark_mode: Option<bool>,
    pub battery: Option<u8>,
    pub gaming: bool,
    pub dnd: bool,
}

#[tauri::command]
pub async fn quick_state(app: AppHandle) -> QuickState {
    let st = app.state::<AppState>();
    let gaming = st.budget.lock().unwrap().as_ref().map(|b| b.gaming).unwrap_or(false);
    let dnd = st.settings.lock().unwrap().dnd.iter().any(|d| d.enabled && d.schedule.is_none());
    let (audio, radios, plans) = tauri::async_runtime::spawn_blocking(|| {
        fristy_win::wallpaper::ensure_com();
        (fristy_win::audio::state(), fristy_win::system::radios(), fristy_win::system::power_plans())
    })
    .await
    .unwrap_or((fristy_win::audio::AudioState { volume_percent: None, muted: None, mic_muted: None, output_device: None }, None, vec![]));
    let dark = match fristy_win::registry::read_hkcu(fristy_core::plan::PERSONALIZE, "AppsUseLightTheme") {
        Ok(Some(fristy_core::plan::RegData::Dword(v))) => Some(v == 0),
        _ => None,
    };
    let battery = st.sampler.lock().unwrap().sample().battery_percent;
    QuickState { audio, radios, power_plans: plans, dark_mode: dark, battery, gaming, dnd }
}

#[tauri::command]
pub async fn quick_set(app: AppHandle, control: String, value: serde_json::Value) -> R<()> {
    let r: R<()> = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || -> R<()> {
            fristy_win::wallpaper::ensure_com();
            match control.as_str() {
                "volume" => fristy_win::audio::set_volume(value.as_u64().ok_or("number")? as u8).map_err(e),
                "mute" => fristy_win::audio::set_muted(value.as_bool().ok_or("bool")?).map_err(e),
                "mic_mute" => fristy_win::audio::set_mic_muted(value.as_bool().ok_or("bool")?).map_err(e),
                "wifi" | "bluetooth" => fristy_win::system::set_radio(&control, value.as_bool().ok_or("bool")?).map_err(e),
                "power_plan" => fristy_win::system::set_power_plan(value.as_str().ok_or("guid")?).map_err(e),
                "dark_mode" => {
                    let dark = value.as_bool().ok_or("bool")?;
                    let mut t = app.state::<AppState>().theme.lock().unwrap().clone();
                    t.native.apps_dark_mode = Some(dark);
                    t.native.system_dark_mode = Some(dark);
                    do_apply(&app, t).map(|_| ())
                }
                "dnd" => {
                    let on = value.as_bool().ok_or("bool")?;
                    let st = app.state::<AppState>();
                    {
                        let mut s = st.settings.lock().unwrap();
                        if let Some(d) = s.dnd.iter_mut().find(|d| d.schedule.is_none()) {
                            d.enabled = on;
                        }
                    }
                    st.save_settings();
                    Ok(())
                }
                // Windows offers no public API for these; open the official page.
                "night_light" => fristy_win::apps::launch("ms-settings:nightlight").map_err(e),
                "focus" => fristy_win::apps::launch("ms-settings:quiethours").map_err(e),
                "brightness" => fristy_win::apps::launch("ms-settings:display").map_err(e),
                "audio_output" => fristy_win::apps::launch("ms-settings:sound").map_err(e),
                "screenshot" => fristy_win::apps::launch("ms-screenclip:").map_err(e),
                "screen_record" => fristy_win::apps::launch("ms-screenclip:?type=recording").map_err(e),
                _ => Err("unknown control".into()),
            }
        }
    })
    .await
    .map_err(e)?;
    r
}

#[tauri::command(async)]
pub fn power_action(action: fristy_win::system::PowerAction) -> R<()> {
    fristy_win::system::power(action).map_err(e)
}

// ---- notifications --------------------------------------------------------------

#[tauri::command(async)]
pub fn notifications(st: State<AppState>, filter: Option<Filter>) -> Vec<Notification> {
    st.notifications.lock().unwrap().query(&filter.unwrap_or_default()).into_iter().cloned().collect()
}

#[tauri::command(async)]
pub fn notification_read(st: State<AppState>, id: u64) {
    st.notifications.lock().unwrap().mark_read(id)
}

#[tauri::command(async)]
pub fn notifications_clear(st: State<AppState>, app_id: String) {
    st.notifications.lock().unwrap().clear_app(&app_id)
}

pub fn notify(app: &AppHandle, app_id: &str, app_name: &str, title: &str, body: &str, priority: fristy_core::notifications::Priority, source: fristy_core::notifications::Source) {
    let st = app.state::<AppState>();
    let n = Notification { id: 0, app_id: app_id.into(), app_name: app_name.into(), title: title.into(), body: body.into(), timestamp_ms: chrono::Utc::now().timestamp_millis(), priority, read: false, source };
    let now_min = { let t = chrono::Local::now(); (chrono::Timelike::hour(&t) * 60 + chrono::Timelike::minute(&t)) as u16 };
    let delivery = fristy_core::notifications::delivery(&n, &st.settings.lock().unwrap().dnd, now_min);
    let id = st.notifications.lock().unwrap().push(n.clone());
    let _ = app.emit("notification", serde_json::json!({ "id": id, "n": n, "banner": delivery == fristy_core::notifications::Delivery::Banner }));
}

// ---- profiles -------------------------------------------------------------------

#[tauri::command(async)]
pub fn profiles(st: State<AppState>) -> Vec<Profile> {
    st.profiles()
}

#[tauri::command(async)]
pub fn save_profile(st: State<AppState>, profile: Profile) -> R<Profile> {
    let mut p = profile;
    p.sanitize();
    let store = st.store.lock().unwrap();
    if store.profiles_raw().map_err(e)?.is_empty() {
        for b in fristy_core::profiles::builtin_profiles() {
            store.put_profile(&b.id, &serde_json::to_string(&b).map_err(e)?).map_err(e)?;
        }
    }
    store.put_profile(&p.id, &serde_json::to_string(&p).map_err(e)?).map_err(e)?;
    Ok(p)
}

#[tauri::command(async)]
pub fn delete_profile(st: State<AppState>, id: String) -> R<()> {
    st.store.lock().unwrap().delete_profile(&id).map_err(e)
}

pub fn activate_profile_inner(app: &AppHandle, id: &str) -> R<()> {
    let st = app.state::<AppState>();
    let p = st.profiles().into_iter().find(|p| p.id == id).ok_or("unknown profile")?;
    {
        let mut s = st.settings.lock().unwrap();
        s.active_profile = Some(p.id.clone());
        if !p.pinned_apps.is_empty() {
            s.pinned_apps = p.pinned_apps.clone();
        }
        s.gaming.low_power_mode = false;
        if let Some(d) = s.dnd.iter_mut().find(|d| d.schedule.is_none()) {
            d.enabled = p.notifications.do_not_disturb;
            d.allow_apps = p.notifications.allow_list.clone();
        }
    }
    st.save_settings();
    do_apply(app, p.theme.clone())?;
    // window layout
    let mons = fristy_win::windows_list::monitors();
    let wins = fristy_win::windows_list::list_windows();
    for slot in &p.window_layout {
        if let (Some(w), Some(m)) = (wins.iter().find(|w| w.exe_name.as_deref().map(|n| n.eq_ignore_ascii_case(&slot.exe)).unwrap_or(false)), mons.get(slot.monitor as usize)) {
            fristy_win::windows_list::place_percent(fristy_win::windows_list::hwnd(w.hwnd), m, slot.x, slot.y, slot.w, slot.h);
        }
    }
    let _ = fristy_win::audio::set_volume(p.sound_volume_percent);
    let _ = app.emit("profile-changed", &p.id);
    Ok(())
}

#[tauri::command]
/// Window-creating commands are async: on Windows, creating a webview from a
/// synchronous command (which runs on the main thread) deadlocks (wry#583).
pub async fn activate_profile(app: AppHandle, id: String) -> R<()> {
    activate_profile_inner(&app, &id)
}

/// Capture the current window positions into a profile layout.
#[tauri::command(async)]
pub fn capture_layout() -> Vec<fristy_core::profiles::WindowSlot> {
    let mons = fristy_win::windows_list::monitors();
    fristy_win::windows_list::list_windows()
        .into_iter()
        .filter(|w| !w.minimized)
        .filter_map(|w| {
            let (mi, m) = mons.iter().enumerate().find(|(_, m)| m.handle == w.monitor)?;
            let mut rc = windows::Win32::Foundation::RECT::default();
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(fristy_win::windows_list::hwnd(w.hwnd), &mut rc).ok()? };
            let [l, t, r, b] = m.work;
            let (mw, mh) = ((r - l) as f32, (b - t) as f32);
            Some(fristy_core::profiles::WindowSlot {
                exe: w.exe_name?,
                monitor: mi as u8,
                x: ((rc.left - l) as f32 / mw * 100.0).clamp(0.0, 100.0),
                y: ((rc.top - t) as f32 / mh * 100.0).clamp(0.0, 100.0),
                w: ((rc.right - rc.left) as f32 / mw * 100.0).clamp(5.0, 100.0),
                h: ((rc.bottom - rc.top) as f32 / mh * 100.0).clamp(5.0, 100.0),
            })
        })
        .collect()
}

// ---- context menu -----------------------------------------------------------------

#[tauri::command(async)]
pub fn context_menu_save(app: AppHandle, actions: Vec<MenuAction>) -> R<Vec<MenuAction>> {
    let exe = std::env::current_exe().map_err(e)?.to_string_lossy().into_owned();
    for a in &actions {
        a.validate().map_err(|x| format!("{}: {x}", a.id))?;
    }
    let st = app.state::<AppState>();
    // unregister removed ones
    let old = st.settings.lock().unwrap().context_menu.clone();
    for o in old.iter().filter(|o| !actions.iter().any(|a| a.id == o.id)) {
        fristy_win::context_menu::unregister(o).map_err(e)?;
    }
    for a in &actions {
        fristy_win::context_menu::register(a, &exe).map_err(e)?;
    }
    st.settings.lock().unwrap().context_menu = actions.clone();
    st.save_settings();
    Ok(actions)
}

// ---- store -------------------------------------------------------------------------

#[tauri::command(async)]
pub fn installed_packages(st: State<AppState>) -> Vec<InstalledPackage> {
    package::installed(&st.library)
}

#[tauri::command(async)]
pub fn package_versions(st: State<AppState>, kind: PackageKind, id: String) -> Vec<String> {
    package::versions(&st.library, kind, &id)
}

#[tauri::command(async)]
pub fn verify_package(st: State<AppState>, path: String) -> R<package::Verified> {
    package::verify(std::path::Path::new(&path), &st.settings.lock().unwrap().trust).map_err(e)
}

#[tauri::command(async)]
pub fn install_package(app: AppHandle, path: String) -> R<InstalledPackage> {
    crate::store::install_local(&app, std::path::Path::new(&path))
}

#[tauri::command(async)]
pub fn uninstall_package(st: State<AppState>, kind: PackageKind, id: String) -> R<()> {
    package::uninstall(&st.library, kind, &id).map_err(e)
}

#[tauri::command(async)]
pub fn set_package_version(st: State<AppState>, kind: PackageKind, id: String, version: String) -> R<()> {
    package::set_current_version(&st.library, kind, &id, &version).map_err(e)
}

#[tauri::command]
pub async fn store_catalog(app: AppHandle, refresh: bool) -> R<Option<fristy_core::catalog::Catalog>> {
    tauri::async_runtime::spawn_blocking(move || crate::store::catalog(&app, refresh)).await.map_err(e)?
}

#[tauri::command]
pub async fn store_install(app: AppHandle, id: String) -> R<InstalledPackage> {
    tauri::async_runtime::spawn_blocking(move || crate::store::install_from_catalog(&app, &id)).await.map_err(e)?
}

/// Launch a staged FRISTY application installer, only on explicit user request.
#[tauri::command(async)]
pub fn run_staged_installer(st: State<AppState>, path: String) -> R<()> {
    let p = std::path::Path::new(&path).canonicalize().map_err(e)?;
    let lib = st.library.canonicalize().map_err(e)?;
    if !p.starts_with(lib.join("apps")) || !path.to_ascii_lowercase().ends_with(".exe") && !path.to_ascii_lowercase().ends_with(".msi") {
        return Err("not a staged FRISTY installer".into());
    }
    fristy_win::apps::launch(&p.to_string_lossy()).map_err(e)
}

// ---- ecosystem ------------------------------------------------------------------------

#[tauri::command(async)]
pub fn ecosystem() -> Vec<fristy_core::integrations::AppStatus> {
    fristy_win::ecosystem::discover().into_iter().map(|(s, _)| s).collect()
}

#[tauri::command(async)]
pub fn ecosystem_launch(id: String) -> R<()> {
    fristy_win::ecosystem::launch(&id)
}

// ---- remote (phone updates) -----------------------------------------------------------

#[tauri::command(async)]
pub fn remote_info(app: AppHandle) -> serde_json::Value {
    crate::remote_server::info(&app)
}

#[tauri::command(async)]
pub fn remote_enable(app: AppHandle, on: bool) -> R<serde_json::Value> {
    crate::remote_server::set_enabled(&app, on)?;
    Ok(crate::remote_server::info(&app))
}

#[tauri::command(async)]
pub fn remote_pair(app: AppHandle, allow_updates: bool) -> R<serde_json::Value> {
    crate::remote_server::begin_pairing(&app, allow_updates)
}

#[tauri::command(async)]
pub fn remote_revoke(app: AppHandle, device_id: String) -> R<()> {
    let st = app.state::<AppState>();
    st.remote.lock().unwrap().revoke(&device_id, chrono::Utc::now().timestamp());
    st.save_remote();
    Ok(())
}

#[tauri::command]
pub async fn update_action(app: AppHandle, action: fristy_core::remote::RemoteAction) -> R<fristy_core::remote::UpdateStatus> {
    tauri::async_runtime::spawn_blocking(move || crate::store::run_update_action(&app, &action, "This PC")).await.map_err(e)?
}

// ---- recovery ----------------------------------------------------------------------------

#[tauri::command]
pub async fn set_safe_mode(app: AppHandle, on: bool, next_start_only: bool) -> R<()> {
    let st = app.state::<AppState>();
    if next_start_only {
        fristy_core::recovery::request_safe_mode(&st.store.lock().unwrap(), on).map_err(e)?;
        return Ok(());
    }
    *st.safe_mode.lock().unwrap() = on;
    fristy_core::recovery::request_safe_mode(&st.store.lock().unwrap(), on).map_err(e)?;
    if !on {
        // leaving safe mode: forget earlier failed-start counts
        fristy_core::recovery::mark_healthy(&st.store.lock().unwrap()).map_err(e)?;
    }
    if on {
        surfaces::stop_all(&app);
    } else {
        let t = st.theme.lock().unwrap().clone();
        do_apply(&app, t)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn emergency_restore(app: AppHandle) {
    surfaces::stop_all(&app);
}

#[tauri::command(async)]
pub fn resource_usage(st: State<AppState>) -> serde_json::Value {
    let s = st.sampler.lock().unwrap().sample();
    serde_json::json!({
        "self_cpu_percent": s.self_cpu_percent,
        "self_ram_bytes": s.self_ram_bytes,
        "surfaces": st.running.lock().unwrap().iter().collect::<Vec<_>>(),
        "budget": *st.budget.lock().unwrap(),
    })
}

// ---- Windows taskbar (native) ---------------------------------------------------

#[derive(Serialize)]
pub struct NativeSupport {
    pub build: u32,
    pub windows: String,
    pub options: Vec<(fristy_core::native_taskbar::NativeOption, fristy_core::native_taskbar::OptionSupport)>,
}

#[tauri::command(async)]
pub fn native_taskbar_support(st: State<AppState>) -> NativeSupport {
    NativeSupport { build: st.caps.version.build, windows: st.caps.version.marketing_name().into(), options: fristy_core::native_taskbar::support_table(st.caps.version) }
}

/// Live preview on the real Windows taskbar (not saved, no history). Ends
/// with `native_taskbar_preview_end`, which restores the applied look.
#[tauri::command]
pub async fn native_taskbar_preview(app: AppHandle, taskbar: fristy_core::theme::TaskbarConfig) -> R<fristy_core::native_taskbar::NativeTaskbarPlan> {
    let st = app.state::<AppState>();
    if !st.settings.lock().unwrap().plan.allow_native_taskbar_effect {
        return Err("Turn on 'Customize the Windows taskbar' first".into());
    }
    if *st.safe_mode.lock().unwrap() {
        return Err("Safe mode is active".into());
    }
    let mut t = Theme::default();
    t.taskbar = taskbar;
    t.sanitize();
    let np = fristy_core::native_taskbar::derive(&t.taskbar, st.caps.version);
    let pf = platform(&app);
    fristy_core::platform::Platform::set_native_taskbar_effect(&pf, np.effect).map_err(e)?;
    fristy_core::platform::Platform::set_native_taskbar_shape(&pf, np.shape).map_err(e)?;
    Ok(np)
}

#[tauri::command]
pub async fn native_taskbar_preview_end(app: AppHandle) -> R<()> {
    let st = app.state::<AppState>();
    let t = st.theme.lock().unwrap().clone();
    let p = plan::plan(&t, &st.caps, &st.settings.lock().unwrap().plan);
    let pf = platform(&app);
    for op in p.ops {
        match op {
            plan::Op::SetNativeTaskbarEffect { effect } => fristy_core::platform::Platform::set_native_taskbar_effect(&pf, effect).map_err(e)?,
            plan::Op::SetNativeTaskbarShape { shape } => fristy_core::platform::Platform::set_native_taskbar_shape(&pf, shape).map_err(e)?,
            _ => {}
        }
    }
    Ok(())
}

/// Reset only the Windows taskbar: remove effect/shape/overlays and restore
/// its original alignment, auto-hide and size values.
#[tauri::command]
pub async fn reset_windows_taskbar(app: AppHandle) -> R<Theme> {
    let st = app.state::<AppState>();
    let pf = platform(&app);
    fristy_core::platform::Platform::set_native_taskbar_effect(&pf, apply::normal_effect()).map_err(e)?;
    fristy_core::platform::Platform::set_native_taskbar_shape(&pf, fristy_core::native_taskbar::NativeTaskbarShape::FULL).map_err(e)?;
    let _ = surfaces::set_component(&app, Component::StartOverlay, false);
    let _ = surfaces::set_component(&app, Component::ClockOverlay, false);
    {
        let store = st.store.lock().unwrap();
        for n in ["TaskbarAl", "TaskbarSi"] {
            let _ = apply::restore_one(&pf, &store, plan::EXPLORER_ADV, n);
        }
        if let Ok(Some(v)) = store.original_misc("native_auto_hide") {
            let _ = fristy_win::taskbar::set_native_auto_hide(v == "true");
        }
    }
    fristy_win::taskbar::broadcast_setting_change("TraySettings");
    // keep the rest of the theme; reset its taskbar section
    let mut t = st.theme.lock().unwrap().clone();
    t.taskbar = fristy_core::theme::TaskbarConfig::default();
    t.native.taskbar_alignment = None;
    t.native.taskbar_auto_hide = None;
    t.native.taskbar_effect = None;
    st.store.lock().unwrap().push_history(&t).map_err(e)?;
    *st.theme.lock().unwrap() = t.clone();
    let _ = app.emit("theme-changed", &t);
    Ok(t)
}

#[tauri::command(async)]
pub fn restart_explorer() -> R<()> {
    fristy_win::taskbar::restart_explorer().map_err(e)
}

/// Start button overlay click: FRISTY Start menu if enabled, else Windows Start.
#[tauri::command]
pub async fn overlay_start_click(app: AppHandle) -> R<()> {
    let t = app.state::<AppState>().theme.lock().unwrap().clone();
    if t.start_menu.enabled {
        surfaces::toggle_start(&app, &t).map_err(e)
    } else {
        fristy_win::taskbar::press_win_key();
        Ok(())
    }
}

// ---- notification area (tray) --------------------------------------------------

#[tauri::command]
pub async fn tray_items() -> Vec<fristy_win::tray::TrayItem> {
    tauri::async_runtime::spawn_blocking(fristy_win::tray::items).await.unwrap_or_default()
}

#[tauri::command]
pub async fn tray_click(name: String) -> R<()> {
    let ok = tauri::async_runtime::spawn_blocking(move || fristy_win::tray::click(&name)).await.map_err(e)?;
    if ok { Ok(()) } else { Err("That icon is no longer in the notification area".into()) }
}

/// Open Windows' own hidden-icons panel (real icons and right-click menus).
#[tauri::command]
pub async fn tray_overflow() -> R<()> {
    let ok = tauri::async_runtime::spawn_blocking(fristy_win::tray::open_overflow).await.map_err(e)?;
    if ok { Ok(()) } else { Err("Windows' hidden-icons panel could not be opened".into()) }
}
