//! Background loops: heartbeat (UI-thread liveness for the watchdog),
//! emergency flag, gaming/resource policy, window list events, metrics
//! events and profile automation rules.

use crate::state::AppState;
use fristy_core::gaming;
use fristy_core::recovery;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub fn spawn_all(app: &AppHandle) {
    heartbeat(app.clone());
    emergency(app.clone());
    policy(app.clone());
    windows_events(app.clone());
    healthy_marker(app.clone());
}

/// The heartbeat is written *from the main (UI) thread*, so a frozen UI
/// stops it and the watchdog restores the desktop.
fn heartbeat(app: AppHandle) {
    std::thread::spawn(move || loop {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let p = a.state::<AppState>().data_dir.join("heartbeat");
            let _ = std::fs::write(p, b"1");
        });
        std::thread::sleep(Duration::from_secs(2));
    });
}

fn emergency(app: AppHandle) {
    std::thread::spawn(move || {
        let st = app.state::<AppState>();
        let flag = st.data_dir.join("emergency.flag");
        let quit = st.data_dir.join("quit.flag");
        loop {
            if flag.exists() {
                let a = app.clone();
                let _ = app.run_on_main_thread(move || crate::surfaces::stop_all(&a));
                let _ = std::fs::remove_file(&flag);
                crate::commands::notify(&app, "fristy", "FRISTY OS", "Emergency restore", "All FRISTY surfaces were closed and the Windows taskbar was restored.", fristy_core::notifications::Priority::Critical, fristy_core::notifications::Source::Fristy);
            }
            if quit.exists() {
                let _ = std::fs::remove_file(&quit);
                crate::shutdown(&app);
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    });
}

fn healthy_marker(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(recovery::HEALTHY_AFTER_SECS));
        let st = app.state::<AppState>();
        let _ = recovery::mark_healthy(&st.store.lock().unwrap());
    });
}

/// Gaming / power policy and profile automation, once per second.
fn policy(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Option<gaming::Budget> = None;
        let mut last_metrics = Instant::now() - Duration::from_secs(10);
        let mut last_rule_profile: Option<String> = None;
        loop {
            let st = app.state::<AppState>();
            let sig = fristy_win::fullscreen::signals();
            let cfg = st.settings.lock().unwrap().gaming.clone();
            let b = gaming::budget(&sig, &cfg);
            if last.as_ref() != Some(&b) {
                *st.budget.lock().unwrap() = Some(b.clone());
                let _ = app.emit("budget", &b);
                // hide/show widgets with the budget
                let theme = st.theme.lock().unwrap().clone();
                if !theme.widgets.is_empty() && st.running.lock().unwrap().contains(&fristy_core::plan::Component::Widgets) {
                    let a = app.clone();
                    let vis = b.widgets_visible;
                    let _ = app.run_on_main_thread(move || {
                        let _ = crate::surfaces::sync_widgets(&a, &theme, vis);
                    });
                }
                last = Some(b.clone());
            }
            // metrics push at the budgeted interval
            if b.metrics_interval_ms > 0 && last_metrics.elapsed() >= Duration::from_millis(b.metrics_interval_ms as u64) {
                let snap = st.sampler.lock().unwrap().sample();
                let _ = app.emit("metrics", &snap);
                last_metrics = Instant::now();
            }
            // approved automation rules
            let rules = st.settings.lock().unwrap().rules.clone();
            if rules.iter().any(|r| r.approved) {
                let now = chrono::Local::now();
                let ctx = fristy_core::profiles::Context {
                    foreground_exe: sig.foreground_exe.clone(),
                    fullscreen: matches!(sig.user_state, gaming::UserState::D3dFullscreen),
                    minutes_since_midnight: (chrono::Timelike::hour(&now) * 60 + chrono::Timelike::minute(&now)) as u16,
                    on_battery: matches!(sig.power, gaming::PowerSource::Battery { .. }),
                };
                let want = fristy_core::profiles::evaluate(&rules, &ctx).map(String::from);
                if want.is_some() && want != last_rule_profile && want != st.settings.lock().unwrap().active_profile {
                    let id = want.clone().unwrap();
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if let Err(e) = crate::commands::activate_profile_inner(&a, &id) {
                            log::warn!("rule profile switch failed: {e}");
                        }
                    });
                }
                last_rule_profile = want;
            }
            // Explorer resets composition on Start/hover/theme events
            fristy_win::platform::reapply_native_effect();
            {
                let a = app.clone();
                let _ = app.run_on_main_thread(move || crate::surfaces::follow_overlays(&a));
            }
            auto_theme(&app);
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

/// Automatic light/dark theme switching (by schedule or following Windows).
fn auto_theme(app: &AppHandle) {
    let st = app.state::<AppState>();
    let at = st.settings.lock().unwrap().auto_theme.clone();
    if !at.enabled {
        return;
    }
    let dark = if at.follow_windows {
        match fristy_win::registry::read_hkcu(fristy_core::plan::PERSONALIZE, "AppsUseLightTheme") {
            Ok(Some(fristy_core::plan::RegData::Dword(v))) => v == 0,
            _ => return,
        }
    } else {
        let now = chrono::Local::now();
        let m = (chrono::Timelike::hour(&now) * 60 + chrono::Timelike::minute(&now)) as u16;
        let (l, d) = (at.light_at_min, at.dark_at_min);
        if l <= d { !(l..d).contains(&m) } else { (d..l).contains(&m) }
    };
    let want = if dark { &at.dark_theme } else { &at.light_theme };
    if st.theme.lock().unwrap().id == *want {
        return;
    }
    let Some(t) = fristy_core::presets::builtin(want).or_else(|| st.store.lock().unwrap().user_themes().ok()?.into_iter().find(|t| &t.id == want)) else { return };
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(e) = crate::commands::apply_inner(&a, t) {
            log::warn!("auto theme: {e}");
        }
    });
}

/// Push the window list to taskbar/dock surfaces when it changes.
fn windows_events(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = String::new();
        let mut last_mons = String::new();
        loop {
            let st = app.state::<AppState>();
            let running = st.running.lock().unwrap().clone();
            let needed = running.contains(&fristy_core::plan::Component::Taskbar) || running.contains(&fristy_core::plan::Component::Dock) || app.get_webview_window("switcher").is_some();
            if needed {
                let w = fristy_win::windows_list::list_windows();
                let s = serde_json::to_string(&w).unwrap_or_default();
                if s != last {
                    let _ = app.emit("windows", &w);
                    last = s;
                }
            }
            // monitor layout changes → re-place taskbars
            let mons = serde_json::to_string(&fristy_win::windows_list::monitors()).unwrap_or_default();
            if mons != last_mons {
                if !last_mons.is_empty() && running.contains(&fristy_core::plan::Component::Taskbar) {
                    let a = app.clone();
                    let theme = st.theme.lock().unwrap().clone();
                    let _ = app.run_on_main_thread(move || {
                        let _ = crate::surfaces::start_taskbar(&a, &theme);
                    });
                }
                last_mons = mons;
            }
            let busy = st.budget.lock().unwrap().as_ref().map(|b| b.gaming).unwrap_or(false);
            std::thread::sleep(Duration::from_millis(if busy { 2000 } else { 500 }));
        }
    });
}
