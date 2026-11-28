//! Cursor schemes, system sounds, wallpaper library, native file picking
//! and bundled legal documents.

use crate::state::AppState;
use fristy_core::plan::{RegData, CURSORS, CURSOR_ROLES, SOUND_EVENTS};
use fristy_core::platform::Platform;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

type R<T> = Result<T, String>;
fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

#[tauri::command]
pub async fn pick_file(kind: String) -> Option<String> {
    let (title, name, pat) = match kind.as_str() {
        "wav" => ("Choose a sound", "Wave sounds", "*.wav"),
        "exe" => ("Choose an application", "Applications", "*.exe"),
        "wallpaper" => ("Import wallpaper", "Images, videos, HTML", "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp;*.mp4;*.webm;*.html;*.htm"),
        "package" => ("Install FRISTY package", "FRISTY packages", "*.fpkg"),
        "image" => ("Choose an image", "Images", "*.jpg;*.jpeg;*.png;*.bmp;*.webp"),
        _ => return None,
    };
    tauri::async_runtime::spawn_blocking(move || fristy_win::dialog::pick_file(title, name, pat)).await.ok().flatten()
}

// ---- cursors -----------------------------------------------------------------

const SYS_SCHEMES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes";
const USER_SCHEMES: &str = r"Control Panel\Cursors\Schemes";

#[tauri::command(async)]
pub fn cursor_schemes() -> Vec<String> {
    let mut v = fristy_win::registry::list_value_names_hklm(SYS_SCHEMES).unwrap_or_default();
    v.extend(fristy_win::registry::list_value_names_hkcu(USER_SCHEMES).unwrap_or_default());
    v.retain(|s| !s.is_empty() && s.len() <= 64);
    v.sort();
    v.dedup();
    v
}

fn scheme_def(name: &str) -> Option<String> {
    let read = |r: Result<Option<RegData>, _>| match r {
        Ok(Some(RegData::String(s))) => Some(s),
        _ => None,
    };
    read(fristy_win::registry::read_hkcu(USER_SCHEMES, name)).or_else(|| read(fristy_win::registry::read_hklm(SYS_SCHEMES, name)))
}

fn write_tracked(app: &AppHandle, key: &str, name: &str, data: &RegData) -> R<()> {
    let st = app.state::<AppState>();
    let pf = crate::commands::platform(app);
    let cur = pf.reg_read(key, name).map_err(e)?;
    st.store.lock().unwrap().capture_original(key, name, cur.as_ref()).map_err(e)?;
    pf.reg_write(key, name, data).map_err(e)
}

#[tauri::command(async)]
pub fn apply_cursor_scheme(app: AppHandle, name: String) -> R<()> {
    if !cursor_schemes().contains(&name) {
        return Err("unknown cursor scheme".into());
    }
    let def = scheme_def(&name).ok_or("scheme has no definition")?;
    let parts: Vec<&str> = def.split(',').collect();
    let mut skipped = 0;
    for (role, path) in CURSOR_ROLES.iter().zip(parts.iter()) {
        let d = RegData::String(path.trim().to_string());
        if write_tracked(&app, CURSORS, role, &d).is_err() {
            skipped += 1; // path outside the allowed cursor folders
        }
    }
    write_tracked(&app, CURSORS, "", &RegData::String(name.clone()))?;
    fristy_win::system::reload_cursors().map_err(e)?;
    if skipped > 0 {
        return Err(format!("Applied, but {skipped} cursor(s) use files outside Windows' cursor folders and were left unchanged"));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn cursor_size() -> Option<u32> {
    match fristy_win::registry::read_hkcu(CURSORS, "CursorBaseSize") {
        Ok(Some(RegData::Dword(v))) => Some(v),
        _ => None,
    }
}

/// Windows reads CursorBaseSize when cursors are reloaded; some builds only
/// pick it up after sign-out (documented in WINDOWS_COMPATIBILITY.md).
#[tauri::command(async)]
pub fn set_cursor_size(app: AppHandle, size: u32) -> R<()> {
    let s = (size.clamp(32, 256) / 16) * 16;
    write_tracked(&app, CURSORS, "CursorBaseSize", &RegData::Dword(s))?;
    fristy_win::system::reload_cursors().map_err(e)
}

#[tauri::command(async)]
pub fn restore_cursors(app: AppHandle) -> R<()> {
    let st = app.state::<AppState>();
    let pf = crate::commands::platform(&app);
    let store = st.store.lock().unwrap();
    let mut n = 0;
    for name in CURSOR_ROLES.iter().copied().chain(["", "CursorBaseSize"]) {
        if fristy_core::apply::restore_one(&pf, &store, CURSORS, name).map_err(e)? {
            n += 1;
        }
    }
    drop(store);
    fristy_win::system::reload_cursors().map_err(e)?;
    if n == 0 {
        return Err("FRISTY has not changed your cursors".into());
    }
    Ok(())
}

// ---- sounds -------------------------------------------------------------------

#[derive(Serialize)]
pub struct SoundEvent {
    event: String,
    label: String,
    path: Option<String>,
}

fn sound_key(ev: &str) -> String {
    format!(r"AppEvents\Schemes\Apps\.Default\{ev}\.Current")
}

fn label(ev: &str) -> String {
    match ev {
        ".Default" => "Default beep".into(),
        "SystemAsterisk" => "Asterisk".into(),
        "SystemExclamation" => "Exclamation".into(),
        "SystemHand" => "Critical stop".into(),
        "SystemNotification" => "System notification".into(),
        "WindowsUAC" => "User Account Control".into(),
        "DeviceConnect" => "Device connect".into(),
        "DeviceDisconnect" => "Device disconnect".into(),
        "DeviceFail" => "Device failed to connect".into(),
        "MailBeep" => "New mail".into(),
        "CriticalBatteryAlarm" => "Critical battery".into(),
        "LowBatteryAlarm" => "Low battery".into(),
        "WindowsLogon" => "Windows logon".into(),
        "WindowsUnlock" => "Windows unlock".into(),
        "MenuPopup" => "Menu pop-up".into(),
        "RestoreDown" => "Restore down".into(),
        "RestoreUp" => "Restore up".into(),
        other => other.replace("Notification.", "Notification: "),
    }
}

#[tauri::command(async)]
pub fn sound_events() -> Vec<SoundEvent> {
    SOUND_EVENTS
        .iter()
        .map(|ev| SoundEvent {
            event: ev.to_string(),
            label: label(ev),
            path: match fristy_win::registry::read_hkcu(&sound_key(ev), "") {
                Ok(Some(RegData::String(s))) if !s.is_empty() => Some(s),
                _ => None,
            },
        })
        .collect()
}

#[tauri::command(async)]
pub fn set_event_sound(app: AppHandle, event: String, path: String) -> R<()> {
    if !SOUND_EVENTS.contains(&event.as_str()) {
        return Err("unknown sound event".into());
    }
    if !path.is_empty() && !Path::new(&expand(&path)).is_file() {
        return Err("sound file not found".into());
    }
    write_tracked(&app, &sound_key(&event), "", &RegData::String(path)).map_err(|x| if x.contains("refused") { "Choose a .wav from C:\\Windows\\Media or an installed FRISTY sound pack".into() } else { x })
}

fn expand(p: &str) -> String {
    let mut s = p.to_string();
    for (var, val) in [("%SystemRoot%", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())), ("%LOCALAPPDATA%", std::env::var("LOCALAPPDATA").unwrap_or_default())] {
        if s.to_ascii_lowercase().starts_with(&var.to_ascii_lowercase()) {
            s = format!("{val}{}", &s[var.len()..]);
        }
    }
    s
}

#[tauri::command(async)]
pub fn play_sound(path: String) -> R<()> {
    let p = expand(&path);
    if !p.to_ascii_lowercase().ends_with(".wav") || !Path::new(&p).is_file() {
        return Err("not a .wav file".into());
    }
    fristy_win::dialog::play_wav(&p);
    Ok(())
}

// ---- wallpapers -------------------------------------------------------------------

#[derive(Serialize)]
pub struct WallpaperItem {
    resource: String,
    name: String,
    kind: &'static str,
}

fn kind_of(p: &Path) -> Option<&'static str> {
    use fristy_core::wallpaper::WallpaperKind::*;
    Some(match fristy_core::wallpaper::WallpaperKind::from_extension(p.extension()?.to_str()?)? {
        Image => "image",
        Video => "video",
        Animated => "animated",
        Html | WebGl => "html",
    })
}

#[tauri::command(async)]
pub fn wallpaper_library(st: State<AppState>) -> Vec<WallpaperItem> {
    let mut out = Vec::new();
    for (dir, prefix) in [(st.library.join("builtin").join("wallpapers"), "fristy://builtin/wallpapers/"), (st.library.join("wallpapers").join("user"), "fristy://wallpapers/user/")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            let p = f.path();
            let (Some(k), Some(n)) = (kind_of(&p), p.file_name().and_then(|n| n.to_str()).map(String::from)) else { continue };
            out.push(WallpaperItem { resource: format!("{prefix}{n}"), name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(n), kind: k });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[tauri::command(async)]
pub fn import_wallpaper(st: State<AppState>, path: String) -> R<String> {
    let src = PathBuf::from(&path);
    let kind = kind_of(&src).ok_or("unsupported file type")?;
    let meta = std::fs::metadata(&src).map_err(e)?;
    if !meta.is_file() || meta.len() > 1024 * 1024 * 1024 {
        return Err("file missing or larger than 1 GB".into());
    }
    let stem: String = src.file_stem().and_then(|s| s.to_str()).unwrap_or("wallpaper").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).take(60).collect();
    let ext = src.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    let dir = st.library.join("wallpapers").join("user");
    std::fs::create_dir_all(&dir).map_err(e)?;
    let mut name = format!("{stem}.{ext}");
    let mut i = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}-{i}.{ext}");
        i += 1;
    }
    // HTML wallpapers are copied as a single file; multi-file interactive
    // wallpapers must be installed as signed store packages.
    std::fs::copy(&src, dir.join(&name)).map_err(e)?;
    let _ = kind;
    Ok(format!("fristy://wallpapers/user/{name}"))
}

/// URL the wallpaper/surface WebView can load (asset protocol, library-scoped).
#[tauri::command(async)]
pub fn wallpaper_url(app: AppHandle, resource: String) -> R<String> {
    let p = crate::commands::platform(&app).resolve_resource(&resource).map_err(e)?;
    let enc: String = p.replace('\\', "/").bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_./~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Ok(format!("http://asset.localhost/{enc}"))
}

/// Copy bundled original wallpapers into the library on first start.
pub fn install_builtin_wallpapers(app: &AppHandle) {
    let st = app.state::<AppState>();
    let dest = st.library.join("builtin").join("wallpapers");
    let Ok(res) = app.path().resource_dir() else { return };
    let src = res.join("resources").join("wallpapers");
    let Ok(rd) = std::fs::read_dir(&src) else { return };
    let _ = std::fs::create_dir_all(&dest);
    for f in rd.flatten() {
        let t = dest.join(f.file_name());
        if !t.exists() {
            let _ = std::fs::copy(f.path(), t);
        }
    }
}

// ---- legal -------------------------------------------------------------------

macro_rules! docs {
    ($($n:literal),*) => {
        fn doc(name: &str, lang: &str) -> Option<&'static str> {
            match (name, lang) {
                $(($n, "he") => Some(include_str!(concat!("../../../../docs/legal/he/", $n, ".md"))),
                  ($n, _) => Some(include_str!(concat!("../../../../docs/legal/en/", $n, ".md"))),)*
                _ => None,
            }
        }
    };
}
docs!("PRIVACY_POLICY", "TERMS_OF_SERVICE", "EULA", "SECURITY_POLICY", "THIRD_PARTY_LICENSES", "VULNERABILITY_DISCLOSURE");

#[tauri::command(async)]
pub fn legal_doc(name: String, lang: String) -> R<String> {
    doc(&name, &lang).map(String::from).ok_or_else(|| "unknown document".into())
}
