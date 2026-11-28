//! FRISTY ecosystem discovery (`%LOCALAPPDATA%\FRISTY\ecosystem\*.json`),
//! status, launching and authenticated local API calls.

use crate::platform::fristy_data_dir;
use fristy_core::integrations::{sign_request, validate_discovery, AppStatus, Discovery, ECOSYSTEM};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub fn discover() -> Vec<(AppStatus, Option<Discovery>)> {
    let dir = fristy_data_dir().join("ecosystem");
    let running: Vec<String> = crate::windows_list::list_windows().into_iter().filter_map(|w| w.exe_path).map(|p| p.to_lowercase()).collect();
    ECOSYSTEM
        .iter()
        .map(|a| {
            let d = std::fs::read(dir.join(format!("{}.json", a.id)))
                .ok()
                .filter(|b| b.len() < 16 * 1024)
                .and_then(|b| serde_json::from_slice::<Discovery>(&b).ok())
                .filter(|d| validate_discovery(d, a.id).is_ok() && std::path::Path::new(&d.exe).is_file());
            let st = AppStatus {
                id: a.id.into(),
                name: a.name.into(),
                description: a.description.into(),
                installed: d.is_some(),
                version: d.as_ref().map(|d| d.version.clone()),
                api: d.as_ref().and_then(|d| d.api_port).is_some(),
                running: d.as_ref().map(|d| running.contains(&d.exe.to_lowercase())),
            };
            (st, d)
        })
        .collect()
}

pub fn launch(app_id: &str) -> Result<(), String> {
    let (_, d) = discover().into_iter().find(|(s, _)| s.id == app_id).ok_or("unknown app")?;
    let d = d.ok_or("not installed")?;
    std::process::Command::new(&d.exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn ipc_secret() -> std::io::Result<Vec<u8>> {
    let p = fristy_data_dir().join("ipc.key");
    if let Ok(b) = std::fs::read(&p) {
        if b.len() == 32 {
            return Ok(b);
        }
    }
    std::fs::create_dir_all(fristy_data_dir())?;
    let k = fristy_core::integrations::generate_secret();
    // %LOCALAPPDATA% is already restricted to the user by its default ACL.
    std::fs::write(&p, k)?;
    Ok(k.to_vec())
}

/// Minimal authenticated GET to an ecosystem app's localhost API.
pub fn api_get(port: u16, path: &str) -> Result<String, String> {
    if !path.starts_with("/v1/") || path.contains("..") || path.len() > 200 {
        return Err("invalid path".into());
    }
    let secret = ipc_secret().map_err(|e| e.to_string())?;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let sig = sign_request(&secret, "GET", path, ts, b"");
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok();
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Fristy-Timestamp: {ts}\r\nX-Fristy-Signature: {sig}\r\nConnection: close\r\n\r\n").map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.take(1024 * 1024).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("malformed response")?;
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return Err(head.lines().next().unwrap_or("error").to_string());
    }
    Ok(body.to_string())
}
