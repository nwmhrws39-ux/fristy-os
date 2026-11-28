//! Installed applications (for the Start menu, dock and taskbar pins),
//! launching, recent files and known folders.
//!
//! Apps are enumerated from the Shell's `AppsFolder` (FOLDERID_AppsFolder),
//! which is exactly what the Windows Start menu's "All apps" list shows,
//! including Store/MSIX apps. Launching goes through `ShellExecuteW` on the
//! item's `shell:AppsFolder\<id>` parsing name, so Windows handles
//! activation, elevation prompts and file associations itself.

use fristy_core::platform::PlatformError;
use serde::Serialize;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Debug, Clone, Serialize)]
pub struct App {
    /// AppUserModelID or file path (parsing name relative to AppsFolder)
    pub id: String,
    pub name: String,
    /// `shell:AppsFolder\<id>`
    pub launch: String,
}

unsafe fn display(item: &IShellItem, sigdn: SIGDN) -> Option<String> {
    let p = item.GetDisplayName(sigdn).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

pub fn list_apps() -> Result<Vec<App>, PlatformError> {
    crate::wallpaper::ensure_com();
    let mut out = Vec::new();
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).map_err(|e| PlatformError::Api(e.message().to_string()))?;
        let en: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).map_err(|e| PlatformError::Api(e.message().to_string()))?;
        loop {
            let mut items = [None];
            let mut fetched = 0u32;
            if en.Next(&mut items, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            if let Some(it) = items[0].take() {
                let (Some(name), Some(id)) = (display(&it, SIGDN_NORMALDISPLAY), display(&it, SIGDN_PARENTRELATIVEPARSING)) else { continue };
                // hide uninstallers and documentation links, as Start does
                let l = name.to_lowercase();
                if l.starts_with("uninstall") || l.contains("readme") {
                    continue;
                }
                out.push(App { launch: format!(r"shell:AppsFolder\{id}"), id, name });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.id == b.id);
    Ok(out)
}

pub fn app_icon(app_id: &str, size: i32) -> Option<String> {
    crate::wallpaper::ensure_com();
    crate::icons::shell_item_icon(&format!(r"shell:AppsFolder\{app_id}"), size)
}

/// Launch an app or open a file/folder with its default handler. Accepts
/// only `shell:AppsFolder\…` names, existing absolute paths, or `ms-settings:`
/// URIs — never command lines.
pub fn launch(target: &str) -> Result<(), PlatformError> {
    let ok = target.starts_with(r"shell:AppsFolder\")
        || target.starts_with("ms-settings:")
        || target == "ms-screenclip:"
        || target.starts_with("ms-screenclip:?")
        || (std::path::Path::new(target).is_absolute() && std::path::Path::new(target).exists());
    if !ok || target.contains('"') || target.chars().any(|c| c.is_control()) {
        return Err(PlatformError::NotAllowed(format!("not a launchable target: {target}")));
    }
    let r = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        return Err(PlatformError::Api(format!("ShellExecute failed ({})", r.0 as isize)));
    }
    Ok(())
}

/// Reveal a file in Explorer with it selected.
pub fn reveal(path: &str) -> Result<(), PlatformError> {
    let p = std::path::Path::new(path);
    if !p.is_absolute() || !p.exists() {
        return Err(PlatformError::NotAllowed(path.into()));
    }
    std::process::Command::new("explorer.exe").arg(format!("/select,{path}")).spawn().map(|_| ()).map_err(|e| PlatformError::Api(e.to_string()))
}

#[derive(Debug, Clone, Serialize)]
pub struct RecentFile {
    pub name: String,
    pub path: String,
    pub modified_ms: i64,
}

/// Recent items from the user's Recent folder (the `.lnk` files Windows
/// maintains). Link targets are resolved through IShellLinkW.
pub fn recent_files(limit: usize) -> Vec<RecentFile> {
    let Some(dir) = known_folder(&FOLDERID_Recent) else { return vec![] };
    let Ok(rd) = std::fs::read_dir(&dir) else { return vec![] };
    let mut v: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false))
        .filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok()).map(|t| (t, e.path())))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    crate::wallpaper::ensure_com();
    v.into_iter()
        .filter_map(|(t, lnk)| {
            let target = resolve_link(&lnk.to_string_lossy())?;
            let tp = std::path::Path::new(&target);
            if !tp.is_file() {
                return None;
            }
            Some(RecentFile {
                name: tp.file_name()?.to_string_lossy().into_owned(),
                path: target,
                modified_ms: t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0),
            })
        })
        .take(limit)
        .collect()
}

pub fn resolve_link(lnk: &str) -> Option<String> {
    unsafe {
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = windows::core::Interface::cast(&sl).ok()?;
        pf.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        sl.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let s = String::from_utf16_lossy(&buf);
        let s = s.trim_end_matches('\0').to_string();
        (!s.is_empty()).then_some(s)
    }
}

pub fn known_folder(id: &windows::core::GUID) -> Option<String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

pub fn known_folder_by_name(name: &str) -> Option<String> {
    let id = match name.to_ascii_lowercase().as_str() {
        "documents" => FOLDERID_Documents,
        "downloads" => FOLDERID_Downloads,
        "pictures" => FOLDERID_Pictures,
        "videos" => FOLDERID_Videos,
        "music" => FOLDERID_Music,
        "desktop" => FOLDERID_Desktop,
        "home" | "profile" => FOLDERID_Profile,
        _ => return None,
    };
    known_folder(&id)
}

/// Simple file search over the user's libraries (name contains query).
/// Bounded in depth and result count; skips hidden/system folders.
pub fn search_files(query: &str, limit: usize) -> Vec<RecentFile> {
    let q = query.trim().to_lowercase();
    if q.len() < 2 {
        return vec![];
    }
    let mut out = Vec::new();
    let roots: Vec<String> = ["desktop", "documents", "downloads", "pictures", "videos", "music"].iter().filter_map(|n| known_folder_by_name(n)).collect();
    let mut stack: Vec<(std::path::PathBuf, u8)> = roots.into_iter().map(|r| (r.into(), 0)).collect();
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            visited += 1;
            if visited > 50_000 || out.len() >= limit {
                return out;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('$') || name.eq_ignore_ascii_case("node_modules") {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && depth < 5 {
                stack.push((e.path(), depth + 1));
            } else if ft.is_file() && name.to_lowercase().contains(&q) {
                let modified_ms = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
                out.push(RecentFile { name, path: e.path().to_string_lossy().into_owned(), modified_ms });
            }
        }
    }
    out
}
