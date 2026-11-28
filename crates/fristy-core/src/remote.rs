//! FRISTY Remote — manage updates from a phone.
//!
//! Flow:
//! 1. On the PC the user enables **Settings → Phone updates** and clicks
//!    *Pair phone*. FRISTY shows a QR code containing
//!    `http://<pc-lan-ip>:<port>/m/#pair=<one-time code>` (valid 5 minutes,
//!    single use).
//! 2. The phone opens the page (served by FRISTY itself — no app needed, or
//!    the FRISTY PC Remote app uses the same API). The QR URL fragment also
//!    carries a 256-bit pairing secret. URL fragments are never transmitted,
//!    so the secret never crosses the network: the phone sends only the
//!    one-time code, the PC replies with a device id, and both sides derive
//!    the device key as `HMAC-SHA256(secret, "fristy-remote-device-key:" + id)`.
//! 3. Every later request is signed with that key
//!    (`HMAC-SHA256(method\npath\ntimestamp\nnonce\nsha256(body))`), checked
//!    for a ±30 s timestamp window and a never-reused nonce. The key itself is
//!    never sent again.
//! 4. A device has scopes. `view` lists installed versions and available
//!    updates; `update` may start updates. Updates go through exactly the
//!    same signature/integrity verification as updates started on the PC,
//!    so a phone can only install packages signed by a trusted publisher,
//!    and FRISTY OS itself only via its signed updater.
//! 5. Every action is written to an audit log and shown as a notification
//!    on the PC. Devices can be revoked at any time.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};

pub const PAIRING_TTL_SECS: i64 = 300;
pub const MAX_DEVICES: usize = 8;
pub const REPLAY_WINDOW_SECS: i64 = 30;
/// Max update-starting requests per device per hour.
pub const UPDATE_RATE_PER_HOUR: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    View,
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// hex key; stored only in FRISTY's local database
    pub key_hex: String,
    pub scopes: Vec<Scope>,
    pub paired_at: i64,
    pub last_seen: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DevicePublic {
    pub id: String,
    pub name: String,
    pub scopes: Vec<Scope>,
    pub paired_at: i64,
    pub last_seen: Option<i64>,
}

impl From<&Device> for DevicePublic {
    fn from(d: &Device) -> Self {
        Self { id: d.id.clone(), name: d.name.clone(), scopes: d.scopes.clone(), paired_at: d.paired_at, last_seen: d.last_seen }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RemoteAction {
    /// List FRISTY OS version, installed packages and pending updates.
    Status,
    /// Re-check the update feed.
    CheckUpdates,
    /// Update one store package to the latest signed version.
    UpdatePackage { id: String },
    /// Update every package with an available update.
    UpdateAll,
    /// Download + install a signed FRISTY OS update (restarts FRISTY OS).
    UpdateFristyOs,
    /// Roll a package back to an installed earlier version.
    Rollback { id: String, version: String },
}

impl RemoteAction {
    pub fn required_scope(&self) -> Scope {
        match self {
            RemoteAction::Status | RemoteAction::CheckUpdates => Scope::View,
            _ => Scope::Update,
        }
    }
    pub fn validate(&self) -> Result<(), RemoteError> {
        let id_ok = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
        match self {
            RemoteAction::UpdatePackage { id } if !id_ok(id) => Err(RemoteError::BadRequest("invalid package id".into())),
            RemoteAction::Rollback { id, version } if !id_ok(id) || crate::package::parse_version(version).is_none() => Err(RemoteError::BadRequest("invalid rollback target".into())),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RemoteError {
    #[error("phone updates are disabled on this PC")]
    Disabled,
    #[error("pairing code invalid or expired")]
    BadPairing,
    #[error("too many paired devices (max {MAX_DEVICES})")]
    TooManyDevices,
    #[error("unknown device")]
    UnknownDevice,
    #[error("authentication failed")]
    BadSignature,
    #[error("request expired or replayed")]
    Replay,
    #[error("device lacks permission for this action")]
    Forbidden,
    #[error("rate limit exceeded")]
    RateLimited,
    #[error("bad request: {0}")]
    BadRequest(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub at: i64,
    pub device_id: String,
    pub device_name: String,
    pub action: String,
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteState {
    pub enabled: bool,
    pub devices: Vec<Device>,
    pub audit: VecDeque<AuditEntry>,
    #[serde(skip)]
    pairing: Option<(String, String, i64, Vec<Scope>)>,
    #[serde(skip)]
    nonces: BTreeMap<String, i64>,
    #[serde(skip)]
    update_times: BTreeMap<String, VecDeque<i64>>,
}

type HmacSha256 = Hmac<Sha256>;

pub fn canonical(method: &str, path: &str, ts: i64, nonce: &str, body: &[u8]) -> String {
    format!("{}\n{}\n{}\n{}\n{}", method.to_ascii_uppercase(), path, ts, nonce, hex::encode(Sha256::digest(body)))
}

pub fn sign(key: &[u8], method: &str, path: &str, ts: i64, nonce: &str, body: &[u8]) -> String {
    let mut m = HmacSha256::new_from_slice(key).expect("key");
    m.update(canonical(method, path, ts, nonce, body).as_bytes());
    hex::encode(m.finalize().into_bytes())
}

fn random_hex(n: usize) -> String {
    use rand::RngCore;
    let mut b = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut b);
    hex::encode(b)
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingOffer {
    pub code: String,
    /// Goes only into the QR code's URL fragment.
    pub secret: String,
    pub expires_at: i64,
}

/// Returned to the phone. Contains no key material.
#[derive(Debug, Clone, Serialize)]
pub struct PairingResult {
    pub device_id: String,
    pub scopes: Vec<Scope>,
}

pub fn derive_device_key(secret_hex: &str, device_id: &str) -> String {
    let mut m = HmacSha256::new_from_slice(secret_hex.as_bytes()).expect("key");
    m.update(format!("fristy-remote-device-key:{device_id}").as_bytes());
    hex::encode(m.finalize().into_bytes())
}

pub struct SignedRequest<'a> {
    pub device_id: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub ts: i64,
    pub nonce: &'a str,
    pub body: &'a [u8],
    pub signature: &'a str,
}

impl RemoteState {
    /// Start pairing; replaces any previous unredeemed code.
    pub fn begin_pairing(&mut self, now: i64, scopes: Vec<Scope>) -> Result<PairingOffer, RemoteError> {
        if !self.enabled {
            return Err(RemoteError::Disabled);
        }
        if self.devices.len() >= MAX_DEVICES {
            return Err(RemoteError::TooManyDevices);
        }
        // 128-bit code: unguessable within its 5-minute lifetime
        let code = random_hex(16);
        let secret = random_hex(32);
        self.pairing = Some((code.clone(), secret.clone(), now + PAIRING_TTL_SECS, scopes));
        Ok(PairingOffer { code, secret, expires_at: now + PAIRING_TTL_SECS })
    }

    pub fn redeem(&mut self, code: &str, device_name: &str, now: i64) -> Result<PairingResult, RemoteError> {
        if !self.enabled {
            return Err(RemoteError::Disabled);
        }
        let Some((c, secret, exp, scopes)) = self.pairing.take() else { return Err(RemoteError::BadPairing) };
        let ok = c.len() == code.len() && c.bytes().zip(code.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
        if !ok || now > exp {
            // a wrong guess burns the code: brute force is impossible
            return Err(RemoteError::BadPairing);
        }
        let name: String = device_name.chars().filter(|c| !c.is_control()).take(40).collect();
        let id = random_hex(8);
        let d = Device {
            key_hex: derive_device_key(&secret, &id),
            id,
            name: if name.trim().is_empty() { "Phone".into() } else { name },
            scopes: scopes.clone(),
            paired_at: now,
            last_seen: Some(now),
        };
        let r = PairingResult { device_id: d.id.clone(), scopes };
        self.audit(now, &d.id, &d.name, "pair", "ok");
        self.devices.push(d);
        Ok(r)
    }

    pub fn revoke(&mut self, device_id: &str, now: i64) -> bool {
        let before = self.devices.len();
        if let Some(d) = self.devices.iter().find(|d| d.id == device_id).cloned() {
            self.audit(now, &d.id, &d.name, "revoke", "ok");
        }
        self.devices.retain(|d| d.id != device_id);
        self.update_times.remove(device_id);
        before != self.devices.len()
    }

    /// Authenticate and authorise a request. Returns the parsed action.
    pub fn authorize(&mut self, r: &SignedRequest, now: i64) -> Result<(RemoteAction, DevicePublic), RemoteError> {
        if !self.enabled {
            return Err(RemoteError::Disabled);
        }
        if r.body.len() > 4096 || r.nonce.len() < 16 || r.nonce.len() > 64 || !r.nonce.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(RemoteError::BadRequest("malformed request".into()));
        }
        let idx = self.devices.iter().position(|d| d.id == r.device_id).ok_or(RemoteError::UnknownDevice)?;
        let key = hex::decode(&self.devices[idx].key_hex).map_err(|_| RemoteError::BadSignature)?;
        let sig = hex::decode(r.signature).map_err(|_| RemoteError::BadSignature)?;
        let mut m = HmacSha256::new_from_slice(&key).expect("key");
        m.update(canonical(r.method, r.path, r.ts, r.nonce, r.body).as_bytes());
        m.verify_slice(&sig).map_err(|_| RemoteError::BadSignature)?;
        if (now - r.ts).abs() > REPLAY_WINDOW_SECS {
            return Err(RemoteError::Replay);
        }
        self.nonces.retain(|_, t| now - *t <= REPLAY_WINDOW_SECS * 2);
        let nk = format!("{}:{}", r.device_id, r.nonce);
        if self.nonces.contains_key(&nk) {
            return Err(RemoteError::Replay);
        }
        self.nonces.insert(nk, now);

        let action: RemoteAction = serde_json::from_slice(r.body).map_err(|e| RemoteError::BadRequest(e.to_string()))?;
        action.validate()?;
        let dev = self.devices[idx].clone();
        let tag = serde_json::to_value(&action).ok().and_then(|v| v.get("action").and_then(|a| a.as_str()).map(String::from)).unwrap_or_default();
        if !dev.scopes.contains(&action.required_scope()) {
            self.audit(now, &dev.id, &dev.name, &tag, "forbidden");
            return Err(RemoteError::Forbidden);
        }
        if action.required_scope() == Scope::Update {
            let q = self.update_times.entry(dev.id.clone()).or_default();
            while q.front().map(|t| now - *t > 3600).unwrap_or(false) {
                q.pop_front();
            }
            if q.len() >= UPDATE_RATE_PER_HOUR {
                self.audit(now, &dev.id, &dev.name, &tag, "rate-limited");
                return Err(RemoteError::RateLimited);
            }
            q.push_back(now);
        }
        self.devices[idx].last_seen = Some(now);
        self.audit(now, &dev.id, &dev.name, &tag, "accepted");
        Ok((action, (&self.devices[idx]).into()))
    }

    pub fn audit(&mut self, at: i64, device_id: &str, device_name: &str, action: &str, outcome: &str) {
        self.audit.push_front(AuditEntry { at, device_id: device_id.into(), device_name: device_name.into(), action: action.into(), outcome: outcome.into() });
        self.audit.truncate(200);
    }

    pub fn devices_public(&self) -> Vec<DevicePublic> {
        self.devices.iter().map(Into::into).collect()
    }
}

/// Status payload returned to the phone.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateStatus {
    pub fristy_os_version: String,
    pub fristy_os_update: Option<String>,
    pub packages: Vec<PackageUpdate>,
    pub checked_at: Option<i64>,
    pub busy: bool,
    pub last_result: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackageUpdate {
    pub id: String,
    pub name: String,
    pub installed: String,
    pub latest: Option<String>,
    pub versions: Vec<String>,
}

/// Compare installed packages with a (verified) catalog: which need updates.
pub fn pending_updates(installed: &[(String, String, String)], catalog_latest: &BTreeMap<String, String>) -> Vec<PackageUpdate> {
    installed
        .iter()
        .map(|(id, name, ver)| {
            let latest = catalog_latest
                .get(id)
                .filter(|l| crate::package::parse_version(l) > crate::package::parse_version(ver))
                .cloned();
            PackageUpdate { id: id.clone(), name: name.clone(), installed: ver.clone(), latest, versions: vec![] }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct P {
        device_id: String,
        key_hex: String,
    }
    fn paired() -> (RemoteState, P) {
        let mut s = RemoteState { enabled: true, ..Default::default() };
        let o = s.begin_pairing(1000, vec![Scope::View, Scope::Update]).unwrap();
        let r = s.redeem(&o.code, "Pixel", 1010).unwrap();
        // phone derives the key locally from the QR secret
        let key_hex = derive_device_key(&o.secret, &r.device_id);
        assert_eq!(s.devices[0].key_hex, key_hex);
        (s, P { device_id: r.device_id, key_hex })
    }

    fn req<'a>(p: &'a P, body: &'a [u8], ts: i64, nonce: &'a str, sig: &'a str) -> SignedRequest<'a> {
        SignedRequest { device_id: &p.device_id, method: "POST", path: "/api/action", ts, nonce, body, signature: sig }
    }

    #[test]
    fn pairing_is_single_use_and_expires() {
        let mut s = RemoteState::default();
        assert_eq!(s.begin_pairing(0, vec![Scope::View]).unwrap_err(), RemoteError::Disabled);
        s.enabled = true;
        let o = s.begin_pairing(0, vec![Scope::View]).unwrap();
        assert_eq!(s.redeem("wrong", "x", 1).unwrap_err(), RemoteError::BadPairing);
        assert_eq!(s.redeem(&o.code, "x", 2).unwrap_err(), RemoteError::BadPairing, "wrong guess burned the code");
        let o = s.begin_pairing(0, vec![Scope::View]).unwrap();
        assert_eq!(s.redeem(&o.code, "x", PAIRING_TTL_SECS + 1).unwrap_err(), RemoteError::BadPairing);
        let o = s.begin_pairing(0, vec![Scope::View]).unwrap();
        assert!(s.redeem(&o.code, "x", 5).is_ok());
        assert!(s.redeem(&o.code, "y", 6).is_err());
    }

    #[test]
    fn signed_update_request_accepted_once() {
        let (mut s, p) = paired();
        let key = hex::decode(&p.key_hex).unwrap();
        let body = br#"{"action":"update_package","id":"neon-pack"}"#;
        let nonce = "0123456789abcdef0123";
        let sig = sign(&key, "POST", "/api/action", 2000, nonce, body);
        let (a, d) = s.authorize(&req(&p, body, 2000, nonce, &sig), 2005).unwrap();
        assert_eq!(a, RemoteAction::UpdatePackage { id: "neon-pack".into() });
        assert_eq!(d.name, "Pixel");
        assert_eq!(s.authorize(&req(&p, body, 2000, nonce, &sig), 2006).unwrap_err(), RemoteError::Replay);
    }

    #[test]
    fn rejects_tampering_staleness_scope_and_revoked() {
        let (mut s, p) = paired();
        let key = hex::decode(&p.key_hex).unwrap();
        let body = br#"{"action":"update_all"}"#;
        let n = "aaaaaaaaaaaaaaaaaaaa";
        let sig = sign(&key, "POST", "/api/action", 2000, n, body);
        assert_eq!(s.authorize(&req(&p, br#"{"action":"update_fristy_os"}"#, 2000, n, &sig), 2000).unwrap_err(), RemoteError::BadSignature);
        assert_eq!(s.authorize(&req(&p, body, 2000, n, &sig), 2100).unwrap_err(), RemoteError::Replay);
        // view-only device cannot update
        let o = s.begin_pairing(0, vec![Scope::View]).unwrap();
        let v = s.redeem(&o.code, "Tablet", 1).unwrap();
        let vk = hex::decode(derive_device_key(&o.secret, &v.device_id)).unwrap();
        let sig2 = sign(&vk, "POST", "/api/action", 2000, n, body);
        let r = SignedRequest { device_id: &v.device_id, method: "POST", path: "/api/action", ts: 2000, nonce: n, body, signature: &sig2 };
        assert_eq!(s.authorize(&r, 2000).unwrap_err(), RemoteError::Forbidden);
        // revoked device
        assert!(s.revoke(&p.device_id, 2001));
        let sig3 = sign(&key, "POST", "/api/action", 2002, "bbbbbbbbbbbbbbbbbbbb", body);
        assert_eq!(s.authorize(&req(&p, body, 2002, "bbbbbbbbbbbbbbbbbbbb", &sig3), 2002).unwrap_err(), RemoteError::UnknownDevice);
    }

    #[test]
    fn invalid_actions_and_rate_limit() {
        let (mut s, p) = paired();
        let key = hex::decode(&p.key_hex).unwrap();
        let bad = br#"{"action":"run_command","cmd":"calc"}"#;
        let sig = sign(&key, "POST", "/api/action", 0, "cccccccccccccccccccc", bad);
        assert!(matches!(s.authorize(&req(&p, bad, 0, "cccccccccccccccccccc", &sig), 0), Err(RemoteError::BadRequest(_))));
        let bad = br#"{"action":"update_package","id":"../../x"}"#;
        let sig = sign(&key, "POST", "/api/action", 0, "dddddddddddddddddddd", bad);
        assert!(matches!(s.authorize(&req(&p, bad, 0, "dddddddddddddddddddd", &sig), 0), Err(RemoteError::BadRequest(_))));
        let body = br#"{"action":"update_all"}"#;
        for i in 0..UPDATE_RATE_PER_HOUR + 1 {
            let n = format!("{:020x}", i + 100);
            let sig = sign(&key, "POST", "/api/action", 10, &n, body);
            let r = s.authorize(&req(&p, body, 10, &n, &sig), 10);
            if i < UPDATE_RATE_PER_HOUR { assert!(r.is_ok()) } else { assert_eq!(r.unwrap_err(), RemoteError::RateLimited) }
        }
        assert!(!s.audit.is_empty());
    }

    #[test]
    fn pending_updates_semver() {
        let inst = vec![("a".into(), "A".into(), "1.2.0".into()), ("b".into(), "B".into(), "2.0.0".into())];
        let mut cat = BTreeMap::new();
        cat.insert("a".to_string(), "1.10.0".to_string());
        cat.insert("b".to_string(), "1.9.9".to_string());
        let u = pending_updates(&inst, &cat);
        assert_eq!(u[0].latest.as_deref(), Some("1.10.0"));
        assert_eq!(u[1].latest, None);
    }
}
