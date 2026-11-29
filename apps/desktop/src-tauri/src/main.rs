//! FRISTY OS — desktop customization suite for Windows 11 (x64).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;
mod extras;
mod logger;
mod remote_server;
mod runtime;
mod state;
mod store;
mod surfaces;

use fristy_core::backup::Store;
use fristy_core::notifications::History;
use fristy_core::recovery::{self, StartMode};
use fristy_core::remote::UpdateStatus;
use state::AppState;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;

pub fn open_studio(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("studio") {
        let _ = w.unminimize();
        w.show()?;
        w.set_focus()?;
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(app, "studio", WebviewUrl::App("index.html".into()))
        .title("FRISTY OS Studio")
        .inner_size(1360.0, 860.0)
        .min_inner_size(980.0, 640.0)
        .decorations(true)
        .visible(true)
        .build()?;
    if let Ok(h) = w.hwnd() {
        let build = app.state::<AppState>().caps.version.build;
        fristy_win::dwm::set_dark(fristy_win::windows_list::hwnd(h.0 as isize), true);
        fristy_win::dwm::apply_material(fristy_win::windows_list::hwnd(h.0 as isize), fristy_core::theme::Material::Mica, build);
    }
    Ok(())
}

/// Orderly exit: stop surfaces (release AppBars, show native taskbar), mark
/// clean exit for the watchdog.
pub fn shutdown(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        surfaces::stop_all(&a);
        let dir = a.state::<AppState>().data_dir.clone();
        let _ = std::fs::write(dir.join("clean-exit"), b"1");
        a.exit(0);
    });
}

/// `--ci-surface-test` (CI only): apply a theme that uses the FRISTY taskbar,
/// verify the taskbar window exists and the AppBar was registered, write
/// %LOCALAPPDATA%\FRISTY\ci-surface-test.txt, restore defaults and quit.
fn ci_surface_test(app: AppHandle) {
    std::thread::spawn(move || {
        use windows::core::{w, PCWSTR};
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect, IsWindowVisible};
        let mut out = Vec::new();
        std::thread::sleep(std::time::Duration::from_secs(6));
        let mut t = fristy_core::presets::builtin("fristy-purple").unwrap();
        t.taskbar.use_fristy_taskbar = true;
        let started = std::time::Instant::now();
        log::info!("ci: applying theme with FRISTY taskbar");
        let r = commands::apply_inner(&app, t);
        log::info!("ci: apply returned {:?}", r.as_ref().map(|x| x.executed));
        out.push(format!("apply: {:?} in {} ms", r.as_ref().map(|x| x.executed), started.elapsed().as_millis()));
        std::thread::sleep(std::time::Duration::from_secs(4));
        let h = unsafe { FindWindowW(PCWSTR::null(), w!("FRISTY Taskbar")) };
        match h {
            Ok(h) if !h.is_invalid() => {
                let mut rc = windows::Win32::Foundation::RECT::default();
                unsafe { let _ = GetWindowRect(h, &mut rc); }
                let vis = unsafe { IsWindowVisible(h).as_bool() };
                out.push(format!("PASS FRISTY taskbar window: visible={vis} rect=({}, {}, {}, {})", rc.left, rc.top, rc.right, rc.bottom));
            }
            _ => out.push("FAIL FRISTY taskbar window not found".into()),
        }
        out.push(format!("Windows taskbar visible: {}", fristy_win::taskbar::native_visible()));
        let dir = app.state::<AppState>().data_dir.clone();
        let _ = std::fs::write(dir.join("ci-surface-test.txt"), out.join("\n"));
        // leave the screen as it is for the screenshot step, then restore
        std::thread::sleep(std::time::Duration::from_secs(8));
        let st = app.state::<AppState>();
        let pf = commands::platform(&app);
        let _ = fristy_core::apply::restore_windows_defaults(&pf, &st.store.lock().unwrap());
        surfaces::stop_all(&app);
        shutdown(&app);
    });
}

fn spawn_watchdog(dir: &std::path::Path) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let wd = exe.with_file_name("FristyWatchdog.exe");
    if !wd.is_file() {
        return false;
    }
    std::process::Command::new(wd).arg("--pid").arg(std::process::id().to_string()).arg("--dir").arg(dir).spawn().is_ok()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let dir = fristy_win::platform::fristy_data_dir();
    let _ = std::fs::create_dir_all(dir.join("library"));
    if args.iter().any(|a| a == "--quit") {
        let _ = std::fs::write(dir.join("quit.flag"), b"1");
        return;
    }

    logger::init(&dir);
    log::info!("FRISTY OS {} starting, args {:?}", env!("CARGO_PKG_VERSION"), &args[1..]);
    // single instance (per user session)
    let _mutex = unsafe { CreateMutexW(None, true, &HSTRING::from("Local\\FRISTY_OS_SINGLE_INSTANCE")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let _ = std::fs::write(dir.join("show.flag"), b"1");
        return;
    }

    let store = match Store::open(&dir.join("fristy.db")) {
        Ok(s) => s,
        Err(e) => {
            cli::msg("FRISTY OS", &format!("Cannot open the FRISTY database ({e}). Windows has not been modified."), true);
            return;
        }
    };
    let previous_clean = dir.join("clean-exit").exists();
    let start = recovery::begin_startup_after(&store, args.iter().any(|a| a == "--safe-mode"), previous_clean).unwrap_or(recovery::StartDecision { mode: StartMode::SafeMode, consecutive_failed_starts: 0, forced_by_user: false });
    let caps = fristy_win::version::capabilities();
    if !caps.version.is_windows11() {
        cli::msg("FRISTY OS", "FRISTY OS requires Windows 11 (64-bit). No changes were made.", true);
        return;
    }
    let settings = AppState::load_settings(&store);
    let remote = AppState::load_remote(&store);
    let theme = store.current_theme().ok().flatten().unwrap_or_default();
    let safe = start.mode != StartMode::Normal;
    if start.mode == StartMode::RolledBack {
        let pf = fristy_win::platform::WinPlatform::new(dir.join("library"), std::sync::Arc::new(|_, _| Ok(())));
        let _ = fristy_core::apply::restore_windows_defaults(&pf, &store);
    }
    let _ = std::fs::remove_file(dir.join("clean-exit"));
    let watchdog = spawn_watchdog(&dir);
    if !watchdog {
        // no watchdog → this process owns the emergency hotkey itself
        fristy_win::hotkey::spawn_emergency_listener(fristy_win::platform::emergency_show_desktop);
    }

    let state = AppState {
        data_dir: dir.clone(),
        library: dir.join("library"),
        store: Mutex::new(store),
        theme: Mutex::new(theme.clone()),
        caps,
        settings: Mutex::new(settings),
        remote: Mutex::new(remote),
        update_status: Mutex::new(UpdateStatus { fristy_os_version: env!("CARGO_PKG_VERSION").into(), fristy_os_update: None, packages: vec![], checked_at: None, busy: false, last_result: None }),
        notifications: Mutex::new(History::new(500)),
        sampler: Mutex::new(fristy_win::metrics::Sampler::new()),
        budget: Mutex::new(None),
        start: start.clone(),
        safe_mode: Mutex::new(safe),
        running: Mutex::new(Default::default()),
        catalog: Mutex::new(None),
    };

    let autostart = args.iter().any(|a| a == "--autostart");
    let args_ci = args.iter().any(|a| a == "--ci-surface-test");
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::boot, commands::presets, commands::preview_theme, commands::apply_theme, commands::undo, commands::redo,
            commands::restore_windows_defaults, commands::restore_setting, commands::originals, commands::snapshots, commands::save_snapshot,
            commands::restore_snapshot, commands::delete_snapshot, commands::user_themes, commands::save_user_theme, commands::delete_user_theme,
            commands::import_theme, commands::set_settings, commands::ai_design, commands::metrics, commands::budget, commands::health,
            commands::list_windows, commands::monitors, commands::window_action, commands::snap_window, commands::thumbnail, commands::thumbnail_close,
            commands::list_apps, commands::app_icon, commands::file_icon, commands::launch, commands::reveal, commands::recent_files, commands::search_files,
            commands::known_folder, commands::toggle_surface, commands::component, commands::widget_to_bottom, commands::now_playing, commands::media_command,
            commands::quick_state, commands::quick_set, commands::power_action, commands::notifications, commands::notification_read,
            commands::notifications_clear, commands::profiles, commands::save_profile, commands::delete_profile, commands::activate_profile,
            commands::capture_layout, commands::context_menu_save, commands::installed_packages, commands::package_versions, commands::verify_package,
            commands::install_package, commands::uninstall_package, commands::set_package_version, commands::store_catalog, commands::store_install,
            commands::run_staged_installer, commands::ecosystem, commands::ecosystem_launch, commands::remote_info, commands::remote_enable,
            commands::remote_pair, commands::remote_revoke, commands::update_action, commands::set_safe_mode, commands::emergency_restore,
            commands::resource_usage,
            extras::pick_file, extras::cursor_schemes, extras::apply_cursor_scheme, extras::cursor_size, extras::set_cursor_size, extras::restore_cursors,
            extras::sound_events, extras::set_event_sound, extras::play_sound, extras::wallpaper_library, extras::import_wallpaper, extras::wallpaper_url,
            extras::legal_doc,
            commands::native_taskbar_support, commands::native_taskbar_preview, commands::native_taskbar_preview_end, commands::reset_windows_taskbar,
            commands::restart_explorer, commands::overlay_start_click, commands::tray_items, commands::tray_click, commands::tray_overflow,
        ])
        .setup(move |app| {
            let h = app.handle().clone();
            let quit = MenuItem::with_id(app, "quit", "Quit FRISTY OS", true, None::<&str>)?;
            let studio = MenuItem::with_id(app, "studio", "Open FRISTY Studio", true, None::<&str>)?;
            let emergency = MenuItem::with_id(app, "emergency", "Emergency restore (Ctrl+Alt+Shift+F12)", true, None::<&str>)?;
            let defaults = MenuItem::with_id(app, "defaults", "Restore Windows defaults…", true, None::<&str>)?;
            let safe_next = MenuItem::with_id(app, "safe", "Start in safe mode next time", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&studio, &PredefinedMenuItem::separator(app)?, &emergency, &defaults, &safe_next, &PredefinedMenuItem::separator(app)?, &quit])?;
            TrayIconBuilder::with_id("fristy")
                .icon(app.default_window_icon().cloned().expect("icon"))
                .tooltip("FRISTY OS")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "quit" => shutdown(app),
                    "studio" => {
                        let _ = open_studio(app);
                    }
                    "emergency" => surfaces::stop_all(app),
                    "defaults" => {
                        let _ = open_studio(app);
                        let _ = tauri::Emitter::emit(app, "navigate", "recovery");
                    }
                    "safe" => {
                        let _ = recovery::request_safe_mode(&app.state::<AppState>().store.lock().unwrap(), true);
                    }
                    _ => {}
                })
                .build(app)?;

            extras::install_builtin_wallpapers(&h);
            {
                let h3 = h.clone();
                fristy_win::winkey::install(move || {
                    let t = h3.state::<AppState>().theme.lock().unwrap().clone();
                    if let Err(e) = surfaces::toggle_start(&h3, &t) {
                        log::warn!("Win key → Start: {e}");
                    }
                });
            }
            runtime::spawn_all(&h);
            if args_ci {
                ci_surface_test(h.clone());
            }
            // show-request from a second instance
            {
                let h2 = h.clone();
                let flag = dir.join("show.flag");
                std::thread::spawn(move || loop {
                    if flag.exists() {
                        let _ = std::fs::remove_file(&flag);
                        let _ = open_studio(&h2);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                });
            }
            if !autostart || safe {
                open_studio(&h)?;
            }
            if !safe {
                // re-apply the last theme's FRISTY surfaces (native settings persist in Windows already)
                let t = h.state::<AppState>().theme.lock().unwrap().clone();
                let opts = h.state::<AppState>().settings.lock().unwrap().plan.clone();
                let p = fristy_core::plan::plan(&t, &h.state::<AppState>().caps, &opts);
                for op in p.ops {
                    match op {
                        fristy_core::plan::Op::StartComponent { component } => {
                            let _ = surfaces::set_component(&h, component, true);
                        }
                        fristy_core::plan::Op::HideNativeTaskbar => {
                            let _ = fristy_win::taskbar::set_native_visible(false);
                        }
                        _ => {}
                    }
                }
                if h.state::<AppState>().remote.lock().unwrap().enabled {
                    if let Err(e) = remote_server::start(&h) {
                        log::warn!("phone updates server: {e}");
                    }
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building FRISTY OS")
        .run(|app, ev| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = &ev {
                // closing the Studio window must not quit: FRISTY lives in the tray
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            if let tauri::RunEvent::Exit = ev {
                surfaces::stop_all(app);
                let _ = std::fs::write(app.state::<AppState>().data_dir.join("clean-exit"), b"1");
            }
        });
}
