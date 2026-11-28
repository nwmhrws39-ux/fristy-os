//! Creates, positions and destroys FRISTY surfaces (each a borderless,
//! transparent WebView window). The window label tells the frontend which
//! surface to render: `taskbar-<n>`, `dock`, `island`, `start`, `quick`,
//! `notifications`, `switcher`, `wallpaper`, `widget-<id>`.

use crate::state::AppState;
use fristy_core::layout::{self, Rect};
use fristy_core::plan::Component;
use fristy_core::theme::{Edge, StartLayout, Theme};
use fristy_win::windows_list::{hwnd, monitors, MonitorInfo};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

fn r(m: [i32; 4]) -> Rect {
    Rect::from_ltrb(m[0], m[1], m[2], m[3])
}

fn appbar_msg() -> u32 {
    use windows::core::w;
    unsafe { windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(w!("FristyAppBarMessage")) }
}

fn raw(w: &WebviewWindow) -> Option<isize> {
    w.hwnd().ok().map(|h| h.0 as isize)
}

fn build(app: &AppHandle, label: &str, title: &str, rect: Rect, focus: bool, top: bool) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        place(&w, rect);
        return Ok(w);
    }
    let w = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(title)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(top)
        .focused(focus)
        .visible(false)
        .build()?;
    place(&w, rect);
    if let Some(h) = raw(&w) {
        fristy_win::dwm::exclude_from_peek(hwnd(h));
        fristy_win::dwm::set_border_color(hwnd(h), Some(fristy_core::color::Color::rgba(0, 0, 0, 0)));
    }
    Ok(w)
}

fn place(w: &WebviewWindow, rect: Rect) {
    let _ = w.set_position(PhysicalPosition::new(rect.x, rect.y));
    let _ = w.set_size(PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32));
}

fn targets(theme_all: bool) -> Vec<MonitorInfo> {
    let m = monitors();
    if theme_all { m } else { m.into_iter().filter(|m| m.primary).collect() }
}

pub fn start_taskbar(app: &AppHandle, theme: &Theme) -> tauri::Result<()> {
    log::info!("starting FRISTY taskbar on {} monitor(s)", monitors().len());
    let cfg = &theme.taskbar;
    let mons = targets(cfg.show_on_all_monitors);
    let msg = appbar_msg();
    for (i, m) in mons.iter().enumerate() {
        let label = format!("taskbar-{i}");
        let p = layout::taskbar(cfg, r(m.bounds), m.dpi);
        let w = build(app, &label, "FRISTY Taskbar", p.window, false, true)?;
        if let Some(h) = raw(&w) {
            fristy_win::taskbar::appbar_unregister(hwnd(h));
            if p.reserve > 0 && fristy_win::taskbar::appbar_register(hwnd(h), msg) {
                // reserve the edge so maximised windows do not cover the bar
                let granted = fristy_win::taskbar::appbar_set_pos(hwnd(h), cfg.edge, windows::Win32::Foundation::RECT { left: m.bounds[0], top: m.bounds[1], right: m.bounds[2], bottom: m.bounds[3] }, p.reserve);
                let g = Rect::from_ltrb(granted.left, granted.top, granted.right, granted.bottom);
                // keep the floating offset inside the granted band
                let mut win = p.window;
                match cfg.edge {
                    Edge::Bottom => win.y = g.bottom() - (p.window.h + (p.reserve - p.window.h) / 2),
                    Edge::Top => win.y = g.y + (p.reserve - p.window.h) / 2,
                    Edge::Left => win.x = g.x + (p.reserve - p.window.w) / 2,
                    Edge::Right => win.x = g.right() - (p.window.w + (p.reserve - p.window.w) / 2),
                }
                place(&w, win);
            }
        }
        let _ = w.show();
    }
    // remove bars for monitors that went away
    for i in mons.len()..16 {
        if let Some(w) = app.get_webview_window(&format!("taskbar-{i}")) {
            if let Some(h) = raw(&w) {
                fristy_win::taskbar::appbar_unregister(hwnd(h));
            }
            let _ = w.destroy();
        }
    }
    Ok(())
}

pub fn stop_taskbar(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("taskbar-") {
            if let Some(h) = raw(&w) {
                fristy_win::taskbar::appbar_unregister(hwnd(h));
            }
            let _ = w.destroy();
        }
    }
}

pub fn primary() -> Option<MonitorInfo> {
    monitors().into_iter().find(|m| m.primary).or_else(|| monitors().into_iter().next())
}

pub fn start_dock(app: &AppHandle, theme: &Theme, n_icons: usize) -> tauri::Result<()> {
    let Some(m) = primary() else { return Ok(()) };
    let rect = layout::dock(&theme.dock, r(m.work), m.dpi, n_icons.max(4));
    let w = build(app, "dock", "FRISTY Dock", rect, false, true)?;
    let _ = w.show();
    Ok(())
}

pub fn start_island(app: &AppHandle, theme: &Theme) -> tauri::Result<()> {
    let Some(m) = primary() else { return Ok(()) };
    let rect = layout::island(&theme.island, r(m.bounds), m.dpi);
    let w = build(app, "island", "FRISTY Dynamic Island", rect, false, true)?;
    let _ = w.show();
    Ok(())
}

fn bar_for_primary(theme: &Theme) -> Option<(MonitorInfo, layout::BarPlacement)> {
    let m = primary()?;
    let p = if theme.taskbar.use_fristy_taskbar {
        layout::taskbar(&theme.taskbar, r(m.bounds), m.dpi)
    } else {
        // native taskbar: bottom, full width, 48 px
        layout::taskbar(&fristy_core::theme::TaskbarConfig::default(), r(m.bounds), m.dpi)
    };
    Some((m, p))
}

/// Show/hide the Start menu (toggle). Created lazily, hidden on blur by the frontend.
pub fn toggle_start(app: &AppHandle, theme: &Theme) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("start") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            return Ok(());
        }
    }
    let Some((m, bar)) = bar_for_primary(theme) else { return Ok(()) };
    let edge = if theme.taskbar.use_fristy_taskbar { theme.taskbar.edge } else { Edge::Bottom };
    let left = theme.taskbar.alignment == fristy_core::theme::Alignment::Left || matches!(theme.start_menu.layout, StartLayout::Windows10);
    let rect = layout::start_menu(&theme.start_menu, &bar, edge, r(m.work), m.dpi, left);
    let w = build(app, "start", "FRISTY Start", rect, true, true)?;
    let _ = w.show();
    let _ = w.set_focus();
    Ok(())
}

pub fn toggle_panel(app: &AppHandle, theme: &Theme, label: &str) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(label) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            return Ok(());
        }
    }
    let Some((m, bar)) = bar_for_primary(theme) else { return Ok(()) };
    let edge = if theme.taskbar.use_fristy_taskbar { theme.taskbar.edge } else { Edge::Bottom };
    let (wd, hd) = if label == "quick" { (380, 560) } else { (400, 640) };
    let rect = layout::panel(&bar, edge, r(m.work), m.dpi, wd, hd);
    let w = build(app, label, if label == "quick" { "FRISTY Quick Settings" } else { "FRISTY Notifications" }, rect, true, true)?;
    let _ = w.show();
    let _ = w.set_focus();
    Ok(())
}

pub fn toggle_switcher(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("switcher") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            return Ok(());
        }
    }
    let Some(m) = primary() else { return Ok(()) };
    let work = r(m.work);
    let (w, h) = (layout::scale(960, m.dpi).min(work.w), layout::scale(420, m.dpi).min(work.h));
    let rect = Rect { x: work.x + (work.w - w) / 2, y: work.y + (work.h - h) / 2, w, h };
    let win = build(app, "switcher", "FRISTY Window Switcher", rect, true, true)?;
    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

pub fn sync_widgets(app: &AppHandle, theme: &Theme, visible: bool) -> tauri::Result<()> {
    let mons = monitors();
    let ids: Vec<String> = theme.widgets.iter().map(|w| format!("widget-{}", w.id)).collect();
    for (label, w) in app.webview_windows() {
        if label.starts_with("widget-") && !ids.contains(&label) {
            let _ = w.destroy();
        }
    }
    for wi in &theme.widgets {
        let Some(m) = mons.get(wi.monitor as usize).or(mons.first()) else { continue };
        let rect = Rect {
            x: m.work[0] + layout::scale(wi.x.max(0) as u32, m.dpi),
            y: m.work[1] + layout::scale(wi.y.max(0) as u32, m.dpi),
            w: layout::scale(wi.width as u32, m.dpi),
            h: layout::scale(wi.height as u32, m.dpi),
        };
        let w = build(app, &format!("widget-{}", wi.id), "FRISTY Widget", rect, false, false)?;
        if visible {
            let _ = w.show();
            if let Some(h) = raw(&w) {
                send_to_bottom(h);
            }
        } else {
            let _ = w.hide();
        }
    }
    Ok(())
}

/// Desktop widgets live at the bottom of the Z-order, above the wallpaper.
pub fn send_to_bottom(h: isize) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn start_live_wallpaper(app: &AppHandle) -> tauri::Result<()> {
    let x = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_XVIRTUALSCREEN) };
    let y = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_YVIRTUALSCREEN) };
    let cx = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXVIRTUALSCREEN) };
    let cy = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYVIRTUALSCREEN) };
    let w = build(app, "wallpaper", "FRISTY Wallpaper", Rect { x, y, w: cx, h: cy }, false, false)?;
    if let Some(h) = raw(&w) {
        if let Err(e) = fristy_win::wallpaper::attach(hwnd(h)) {
            log::warn!("desktop layer unavailable ({e}); using bottom-most window");
            send_to_bottom(h);
        }
    }
    let _ = w.show();
    Ok(())
}

pub fn stop_live_wallpaper(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("wallpaper") {
        if let Some(h) = raw(&w) {
            fristy_win::wallpaper::detach(hwnd(h));
        }
        let _ = w.destroy();
    }
}

fn rect_of(r: windows::Win32::Foundation::RECT) -> Rect {
    Rect::from_ltrb(r.left, r.top, r.right, r.bottom)
}

/// Place (or re-place) the FRISTY Start button / clock overlays over the
/// native elements found with UI Automation. Returns false if not found.
pub fn place_overlay(app: &AppHandle, which: Component) -> tauri::Result<bool> {
    let (label, title, found) = match which {
        Component::StartOverlay => ("startbtn", "FRISTY Start button", fristy_win::uia::start_button_rect()),
        _ => ("clockov", "FRISTY Clock", fristy_win::uia::clock_rect()),
    };
    let Some(r) = found else { return Ok(false) };
    let w = build(app, label, title, rect_of(r), false, true)?;
    let _ = w.show();
    Ok(true)
}

/// Called every second while overlays run: follow taskbar moves/resizes.
pub fn follow_overlays(app: &AppHandle) {
    let running = app.state::<AppState>().running.lock().unwrap().clone();
    for c in [Component::StartOverlay, Component::ClockOverlay] {
        if running.contains(&c) {
            let _ = place_overlay(app, c);
        }
    }
}

/// Start/stop one component. Called by the apply executor via WinPlatform.
pub fn set_component(app: &AppHandle, c: Component, on: bool) -> Result<(), String> {
    log::info!("component {c:?} -> {on}");
    let st = app.state::<AppState>();
    if on && *st.safe_mode.lock().unwrap() {
        return Err("FRISTY is in safe mode; surfaces are disabled".into());
    }
    let theme = st.theme.lock().unwrap().clone();
    let dock_n = st.settings.lock().unwrap().dock_apps.len();
    let res = match (c, on) {
        (Component::Taskbar, true) => start_taskbar(app, &theme),
        (Component::Taskbar, false) => {
            stop_taskbar(app);
            Ok(())
        }
        (Component::Dock, true) => start_dock(app, &theme, dock_n),
        (Component::Island, true) => start_island(app, &theme),
        (Component::Widgets, true) => sync_widgets(app, &theme, true),
        (Component::LiveWallpaper, true) => start_live_wallpaper(app),
        (Component::LiveWallpaper, false) => {
            stop_live_wallpaper(app);
            Ok(())
        }
        (Component::StartMenu, true) => Ok(()), // created on demand
        (Component::StartOverlay, true) | (Component::ClockOverlay, true) => match place_overlay(app, c) {
            Ok(true) => Ok(()),
            Ok(false) => {
                crate::commands::notify(app, "fristy", "FRISTY OS", "Overlay not placed", "FRISTY could not locate this element of the Windows taskbar on this build. The Windows original stays visible.", fristy_core::notifications::Priority::Normal, fristy_core::notifications::Source::Fristy);
                Ok(())
            }
            Err(e) => Err(e),
        },
        (other, false) => {
            let prefix = match other {
                Component::Dock => "dock",
                Component::Island => "island",
                Component::Widgets => "widget-",
                Component::StartMenu => "start",
                Component::StartOverlay => "startbtn",
                Component::ClockOverlay => "clockov",
                _ => "",
            };
            for (label, w) in app.webview_windows() {
                if !prefix.is_empty() && label.starts_with(prefix) {
                    let _ = w.destroy();
                }
            }
            Ok(())
        }
    };
    let mut running = st.running.lock().unwrap();
    if on {
        running.insert(c);
    } else {
        running.remove(&c);
    }
    res.map_err(|e| e.to_string())
}

/// Emergency: destroy every surface, release AppBars, show native taskbar.
pub fn stop_all(app: &AppHandle) {
    fristy_win::winkey::set_active(false);
    stop_taskbar(app);
    stop_live_wallpaper(app);
    for (label, w) in app.webview_windows() {
        if label != "studio" {
            let _ = w.destroy();
        }
    }
    app.state::<AppState>().running.lock().unwrap().clear();
    fristy_win::platform::emergency_show_desktop();
}
