//! FRISTY Store client and the update engine shared by the PC UI and the
//! phone (FRISTY Remote). Every install/update is: signed catalog →
//! download over HTTPS from the configured store host only → SHA-256 must
//! match the catalog → package signature verified against trusted publishers
//! → atomic install. FRISTY OS self-updates are the `fristy-os` package; its
//! signed NSIS installer is launched with `/S /UPDATE` only after all checks.

use crate::commands::notify;
use crate::state::AppState;
use fristy_core::catalog::{self, Catalog, SELF_PACKAGE_ID};
use fristy_core::notifications::{Priority, Source};
use fristy_core::package::{self, InstalledPackage};
use fristy_core::remote::{pending_updates, PackageUpdate, RemoteAction, UpdateStatus};
use std::io::Read;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};

const MAX_DOWNLOAD: u64 = package::MAX_PACKAGE_BYTES;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(10)).timeout(std::time::Duration::from_secs(300)).redirects(0).build()
}

fn https_get(host: &str, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let ok = url.strip_prefix("https://").and_then(|r| r.split('/').next()).map(|h| h.eq_ignore_ascii_case(host)).unwrap_or(false);
    if !ok {
        return Err("download refused: not the configured store host".into());
    }
    let resp = agent().get(url).set("User-Agent", "FRISTY-OS").call().map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    resp.into_reader().take(limit + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.len() as u64 > limit {
        return Err("download larger than allowed".into());
    }
    Ok(buf)
}

pub fn catalog(app: &AppHandle, refresh: bool) -> Result<Option<Catalog>, String> {
    let st = app.state::<AppState>();
    if !refresh {
        if let Some(c) = st.catalog.lock().unwrap().clone() {
            return Ok(Some(c));
        }
    }
    let (host, trust, min) = {
        let s = st.settings.lock().unwrap();
        (s.store_host.clone(), s.trust.clone(), s.last_catalog_generated_at)
    };
    let Some(host) = host else { return Ok(None) };
    let body = https_get(&host, &format!("https://{host}/v1/catalog.json"), 8 * 1024 * 1024)?;
    let sig = https_get(&host, &format!("https://{host}/v1/catalog.sig"), 1024)?;
    let c = catalog::verify(&body, &String::from_utf8_lossy(&sig), &trust, &host, min).map_err(|e| e.to_string())?;
    st.settings.lock().unwrap().last_catalog_generated_at = c.generated_at;
    st.save_settings();
    *st.catalog.lock().unwrap() = Some(c.clone());
    Ok(Some(c))
}

pub fn install_local(app: &AppHandle, path: &Path) -> Result<InstalledPackage, String> {
    let st = app.state::<AppState>();
    let trust = st.settings.lock().unwrap().trust.clone();
    let i = package::install(path, &st.library, &trust).map_err(|e| e.to_string())?;
    notify(app, "fristy.store", "FRISTY Store", &format!("Installed {} {}", i.name, i.version), "", Priority::Normal, Source::Fristy);
    let _ = app.emit("packages-changed", ());
    Ok(i)
}

pub fn install_from_catalog(app: &AppHandle, id: &str) -> Result<InstalledPackage, String> {
    let c = catalog(app, false)?.ok_or("no store server configured")?;
    let entry = c.latest(id).ok_or("package not in catalog")?.clone();
    let host = app.state::<AppState>().settings.lock().unwrap().store_host.clone().ok_or("no store host")?;
    let _ = app.emit("store-progress", serde_json::json!({ "id": id, "stage": "downloading" }));
    let bytes = https_get(&host, &entry.url, MAX_DOWNLOAD.min(entry.size))?;
    if package::sha256_hex(&bytes) != entry.sha256.to_ascii_lowercase() || bytes.len() as u64 != entry.size {
        return Err("downloaded file does not match the signed catalog".into());
    }
    let _ = app.emit("store-progress", serde_json::json!({ "id": id, "stage": "verifying" }));
    let dir = app.state::<AppState>().data_dir.join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}-{}.fpkg", entry.id, entry.version));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let r = install_local(app, &tmp);
    let _ = std::fs::remove_file(&tmp);
    let _ = app.emit("store-progress", serde_json::json!({ "id": id, "stage": if r.is_ok() { "done" } else { "failed" } }));
    r
}

pub fn status(app: &AppHandle) -> UpdateStatus {
    let st = app.state::<AppState>();
    let cat = st.catalog.lock().unwrap().clone();
    let installed: Vec<(String, String, String)> = package::installed(&st.library).into_iter().map(|p| (p.id, p.name, p.version)).collect();
    let latest = cat.as_ref().map(|c| c.packages.iter().map(|p| (p.id.clone(), c.latest(&p.id).map(|e| e.version.clone()).unwrap_or_default())).collect()).unwrap_or_default();
    let mut pk: Vec<PackageUpdate> = pending_updates(&installed, &latest);
    for p in &mut pk {
        if let Some(i) = package::installed(&st.library).into_iter().find(|i| i.id == p.id) {
            p.versions = package::versions(&st.library, i.kind, &i.id);
        }
    }
    let me = env!("CARGO_PKG_VERSION").to_string();
    let self_update = cat.as_ref().and_then(|c| c.latest(SELF_PACKAGE_ID)).filter(|e| package::parse_version(&e.version) > package::parse_version(&me)).map(|e| e.version.clone());
    let prev = st.update_status.lock().unwrap().clone();
    UpdateStatus { fristy_os_version: me, fristy_os_update: self_update, packages: pk, checked_at: cat.map(|c| c.generated_at), busy: prev.busy, last_result: prev.last_result }
}

fn set_busy(app: &AppHandle, busy: bool, result: Option<String>) {
    let st = app.state::<AppState>();
    let mut s = st.update_status.lock().unwrap();
    s.busy = busy;
    if result.is_some() {
        s.last_result = result;
    }
}

fn self_update(app: &AppHandle) -> Result<String, String> {
    let st = app.state::<AppState>();
    let c = catalog(app, true)?.ok_or("no store server configured")?;
    let e = c.latest(SELF_PACKAGE_ID).ok_or("no FRISTY OS release in catalog")?.clone();
    if package::parse_version(&e.version) <= package::parse_version(env!("CARGO_PKG_VERSION")) {
        return Ok("FRISTY OS is up to date".into());
    }
    let i = install_from_catalog(app, SELF_PACKAGE_ID)?;
    let installer = i.pending_user_install.ok_or("release package has no installer")?;
    // Verified + signed; started deliberately by the user (PC or paired phone).
    let _ = std::fs::write(st.data_dir.join("clean-exit"), b"update");
    std::process::Command::new(&installer).args(["/S", "/UPDATE"]).spawn().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(format!("Installing FRISTY OS {}", e.version))
}

/// Execute an update action from the PC UI or a paired phone.
pub fn run_update_action(app: &AppHandle, action: &RemoteAction, who: &str) -> Result<UpdateStatus, String> {
    action.validate().map_err(|e| e.to_string())?;
    if app.state::<AppState>().update_status.lock().unwrap().busy && !matches!(action, RemoteAction::Status) {
        return Err("another update is running".into());
    }
    let res: Result<String, String> = match action {
        RemoteAction::Status => return Ok(status(app)),
        RemoteAction::CheckUpdates => catalog(app, true).map(|c| if c.is_some() { "Checked for updates".into() } else { "No store server configured".into() }),
        RemoteAction::UpdatePackage { id } => {
            set_busy(app, true, None);
            install_from_catalog(app, id).map(|i| format!("Updated {} to {}", i.name, i.version))
        }
        RemoteAction::UpdateAll => {
            set_busy(app, true, None);
            let pending: Vec<String> = status(app).packages.into_iter().filter(|p| p.latest.is_some()).map(|p| p.id).collect();
            let mut done = 0;
            let mut errs = vec![];
            for id in &pending {
                match install_from_catalog(app, id) {
                    Ok(_) => done += 1,
                    Err(e) => errs.push(format!("{id}: {e}")),
                }
            }
            if errs.is_empty() { Ok(format!("Updated {done} package(s)")) } else { Err(errs.join("; ")) }
        }
        RemoteAction::Rollback { id, version } => {
            let st = app.state::<AppState>();
            let p = package::installed(&st.library).into_iter().find(|p| &p.id == id).ok_or("not installed")?;
            package::set_current_version(&st.library, p.kind, id, version).map(|_| format!("{id} rolled back to {version}")).map_err(|e| e.to_string())
        }
        RemoteAction::UpdateFristyOs => {
            set_busy(app, true, None);
            self_update(app)
        }
    };
    let msg = match &res {
        Ok(m) => m.clone(),
        Err(e) => format!("Failed: {e}"),
    };
    set_busy(app, false, Some(msg.clone()));
    notify(app, "fristy.remote", "FRISTY Updates", &msg, &format!("Requested from {who}"), if res.is_ok() { Priority::Normal } else { Priority::High }, Source::Remote);
    let _ = app.emit("update-status", status(app));
    res.map(|_| status(app))
}
