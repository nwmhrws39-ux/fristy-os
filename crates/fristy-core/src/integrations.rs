//! FRISTY ecosystem integration and the authenticated local API.
//!
//! Each FRISTY app, when installed, writes a small discovery file to
//! `%LOCALAPPDATA%\FRISTY\ecosystem\<app-id>.json` describing its executable
//! and (optionally) a localhost API port. FRISTY OS never launches anything
//! not described by such a file, and validates every field.
//!
//! Local API authentication: every request carries
//! `X-Fristy-Timestamp` and `X-Fristy-Signature = HMAC-SHA256(secret,
//! "<method>\n<path>\n<timestamp>\n<sha256(body)>")`. The 32-byte secret is
//! generated per user and stored in `%LOCALAPPDATA%\FRISTY\ipc.key`, readable
//! only by the user. Requests older than 30 s are rejected (replay window),
//! and servers bind to 127.0.0.1 only.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub struct AppInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const ECOSYSTEM: &[AppInfo] = &[
    AppInfo { id: "antivirus", name: "FRISTY Antivirus", description: "Real-time protection and on-demand scans" },
    AppInfo { id: "pc-check", name: "FRISTY PC CHECK", description: "Hardware diagnostics and sensor readings" },
    AppInfo { id: "tweaks", name: "FRISTY Tweaks", description: "Safe, reversible Windows tweaks" },
    AppInfo { id: "cleaner", name: "FRISTY Cleaner", description: "Disk and junk-file cleanup" },
    AppInfo { id: "pc-remote", name: "FRISTY PC Remote", description: "Control the PC from your phone" },
    AppInfo { id: "task-manager", name: "FRISTY Task Manager", description: "Processes and performance" },
    AppInfo { id: "launcher", name: "FRISTY Launcher", description: "Game and app launcher" },
    AppInfo { id: "ai", name: "FRISTY AI", description: "Desktop AI assistant" },
    AppInfo { id: "game-translator", name: "FRISTY Game Translator", description: "On-screen game translation" },
    AppInfo { id: "pc-manager", name: "FRISTY PC Manager", description: "All-in-one PC management" },
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Discovery {
    pub id: String,
    pub version: String,
    pub exe: String,
    #[serde(default)]
    pub api_port: Option<u16>,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub id: String,
    pub name: String,
    pub description: String,
    pub installed: bool,
    pub version: Option<String>,
    pub api: bool,
    pub running: Option<bool>,
}

pub fn validate_discovery(d: &Discovery, expected_id: &str) -> Result<(), String> {
    if d.id != expected_id || !ECOSYSTEM.iter().any(|a| a.id == d.id) {
        return Err("unknown or mismatched app id".into());
    }
    if crate::package::parse_version(&d.version).is_none() {
        return Err("invalid version".into());
    }
    let lower = d.exe.to_ascii_lowercase().replace('/', "\\");
    let ok_root = ["c:\\program files\\", "c:\\program files (x86)\\"].iter().any(|r| lower.starts_with(r)) || lower.contains("\\appdata\\local\\programs\\");
    if !ok_root || !lower.ends_with(".exe") || lower.contains("..") || d.exe.contains('"') || d.exe.contains('%') {
        return Err("executable must be an .exe under Program Files or the per-user Programs folder".into());
    }
    if let Some(p) = d.api_port {
        if p < 1024 {
            return Err("API port must be >= 1024".into());
        }
    }
    Ok(())
}

type HmacSha256 = Hmac<Sha256>;
pub const REPLAY_WINDOW_SECS: i64 = 30;

pub fn sign_request(secret: &[u8], method: &str, path: &str, ts: i64, body: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("hmac key");
    mac.update(format!("{}\n{}\n{}\n{}", method.to_ascii_uppercase(), path, ts, hex::encode(Sha256::digest(body))).as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn verify_request(secret: &[u8], method: &str, path: &str, ts: i64, body: &[u8], sig_hex: &str, now: i64) -> bool {
    if (now - ts).abs() > REPLAY_WINDOW_SECS {
        return false;
    }
    let Ok(sig) = hex::decode(sig_hex) else { return false };
    let mut mac = HmacSha256::new_from_slice(secret).expect("hmac key");
    mac.update(format!("{}\n{}\n{}\n{}", method.to_ascii_uppercase(), path, ts, hex::encode(Sha256::digest(body))).as_bytes());
    mac.verify_slice(&sig).is_ok() // constant-time
}

pub fn generate_secret() -> [u8; 32] {
    use rand::RngCore;
    let mut k = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut k);
    k
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_validation() {
        let mut d = Discovery { id: "antivirus".into(), version: "2.1.0".into(), exe: r"C:\Program Files\FRISTY\Antivirus\FristyAV.exe".into(), api_port: Some(47801), capabilities: vec![] };
        assert!(validate_discovery(&d, "antivirus").is_ok());
        assert!(validate_discovery(&d, "cleaner").is_err());
        d.exe = r"C:\Users\x\Downloads\evil.exe".into();
        assert!(validate_discovery(&d, "antivirus").is_err());
        d.exe = r"C:\Users\x\AppData\Local\Programs\FRISTY Cleaner\cleaner.exe".into();
        assert!(validate_discovery(&d, "antivirus").is_ok());
        d.api_port = Some(80);
        assert!(validate_discovery(&d, "antivirus").is_err());
    }
    #[test]
    fn hmac_auth() {
        let k = generate_secret();
        let s = sign_request(&k, "get", "/v1/status", 1000, b"");
        assert!(verify_request(&k, "GET", "/v1/status", 1000, b"", &s, 1010));
        assert!(!verify_request(&k, "GET", "/v1/status", 1000, b"", &s, 1100), "replay window");
        assert!(!verify_request(&k, "GET", "/v1/other", 1000, b"", &s, 1000));
        assert!(!verify_request(&k, "GET", "/v1/status", 1000, b"x", &s, 1000));
        assert!(!verify_request(&[0u8; 32], "GET", "/v1/status", 1000, b"", &s, 1000));
        assert!(!verify_request(&k, "GET", "/v1/status", 1000, b"", "zz", 1000));
    }
}
