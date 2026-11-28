//! Signed FRISTY Store catalog (`catalog.json` + `catalog.sig`).
//!
//! The catalog lists the latest version of every package with its download
//! URL, size and SHA-256. It is signed with a trusted publisher key, so a
//! compromised mirror cannot point FRISTY at a different file: the
//! downloaded package must match the catalog hash *and* carry its own valid
//! package signature. FRISTY OS itself is distributed as the `fristy-os`
//! package of kind `fristy_app` through the same mechanism.

use crate::package::{parse_version, PackageKind, Permission, TrustStore};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

pub const SELF_PACKAGE_ID: &str = "fristy-os";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub kind: PackageKind,
    pub version: String,
    pub publisher: String,
    #[serde(default)]
    pub description: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub changelog: String,
    #[serde(default)]
    pub rating: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub format: u32,
    pub generated_at: i64,
    /// Public key (hex) that signed this catalog; must be trusted.
    pub signer_key: String,
    pub packages: Vec<CatalogEntry>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CatalogError {
    #[error("catalog JSON invalid: {0}")]
    Json(String),
    #[error("catalog signature invalid")]
    Signature,
    #[error("catalog signer not trusted")]
    Untrusted,
    #[error("catalog entry {0} invalid: {1}")]
    Entry(String, String),
    #[error("catalog is older than the one already accepted")]
    Rollback,
}

/// Verify catalog bytes + hex signature. `min_generated_at` prevents a
/// mirror from replaying an old (validly signed) catalog to block updates.
pub fn verify(bytes: &[u8], sig_hex: &str, trust: &TrustStore, store_host: &str, min_generated_at: i64) -> Result<Catalog, CatalogError> {
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(CatalogError::Json("too large".into()));
    }
    let c: Catalog = serde_json::from_slice(bytes).map_err(|e| CatalogError::Json(e.to_string()))?;
    if !trust.is_trusted(&c.signer_key) {
        return Err(CatalogError::Untrusted);
    }
    let k: [u8; 32] = hex::decode(&c.signer_key).ok().and_then(|v| v.try_into().ok()).ok_or(CatalogError::Signature)?;
    let s: [u8; 64] = hex::decode(sig_hex.trim()).ok().and_then(|v| v.try_into().ok()).ok_or(CatalogError::Signature)?;
    VerifyingKey::from_bytes(&k).map_err(|_| CatalogError::Signature)?.verify(bytes, &Signature::from_bytes(&s)).map_err(|_| CatalogError::Signature)?;
    if c.format != 1 {
        return Err(CatalogError::Json("unsupported format".into()));
    }
    if c.generated_at < min_generated_at {
        return Err(CatalogError::Rollback);
    }
    for e in &c.packages {
        let bad = |m: &str| CatalogError::Entry(e.id.clone(), m.into());
        if parse_version(&e.version).is_none() {
            return Err(bad("version"));
        }
        if e.sha256.len() != 64 || !e.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad("sha256"));
        }
        let host_ok = e.url.strip_prefix("https://").and_then(|r| r.split('/').next()).map(|h| h.eq_ignore_ascii_case(store_host)).unwrap_or(false);
        if !host_ok {
            return Err(bad("download URL must be https on the configured store host"));
        }
        if e.size == 0 || e.size > crate::package::MAX_PACKAGE_BYTES {
            return Err(bad("size"));
        }
    }
    Ok(c)
}

pub fn sign_catalog(c: &Catalog, key: &SigningKey) -> (Vec<u8>, String) {
    let mut c = c.clone();
    c.signer_key = hex::encode(key.verifying_key().to_bytes());
    let bytes = serde_json::to_vec_pretty(&c).expect("catalog json");
    let sig = hex::encode(key.sign(&bytes).to_bytes());
    (bytes, sig)
}

impl Catalog {
    pub fn latest(&self, id: &str) -> Option<&CatalogEntry> {
        self.packages.iter().filter(|p| p.id == id).max_by_key(|p| parse_version(&p.version))
    }
    pub fn search(&self, q: &str, kind: Option<PackageKind>) -> Vec<&CatalogEntry> {
        let q = q.to_lowercase();
        self.packages
            .iter()
            .filter(|p| kind.map(|k| k == p.kind).unwrap_or(true))
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.description.to_lowercase().contains(&q) || p.id.contains(&q))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key() -> SigningKey {
        SigningKey::from_bytes(&[3u8; 32])
    }
    fn trust() -> TrustStore {
        let mut t = TrustStore::default();
        t.publishers.insert("FRISTY".into(), hex::encode(key().verifying_key().to_bytes()));
        t
    }
    fn entry(v: &str, url: &str) -> CatalogEntry {
        CatalogEntry { id: "neon".into(), name: "Neon".into(), kind: PackageKind::Theme, version: v.into(), publisher: "FRISTY".into(), description: "".into(), url: url.into(), sha256: "a".repeat(64), size: 10, permissions: vec![], changelog: "".into(), rating: None }
    }
    #[test]
    fn verify_ok_and_latest() {
        let c = Catalog { format: 1, generated_at: 100, signer_key: String::new(), packages: vec![entry("1.0.0", "https://store.fristy.app/p/1"), entry("1.10.0", "https://store.fristy.app/p/2")] };
        let (b, s) = sign_catalog(&c, &key());
        let v = verify(&b, &s, &trust(), "store.fristy.app", 0).unwrap();
        assert_eq!(v.latest("neon").unwrap().version, "1.10.0");
        assert_eq!(verify(&b, &s, &trust(), "store.fristy.app", 101).unwrap_err(), CatalogError::Rollback);
        assert_eq!(verify(&b, &s, &TrustStore::default(), "store.fristy.app", 0).unwrap_err(), CatalogError::Untrusted);
        let mut t = b.clone();
        t[10] ^= 1;
        assert!(verify(&t, &s, &trust(), "store.fristy.app", 0).is_err());
    }
    #[test]
    fn rejects_foreign_or_plain_http_urls() {
        for u in ["http://store.fristy.app/x", "https://evil.example/x", "https://store.fristy.app.evil.example/x"] {
            let c = Catalog { format: 1, generated_at: 1, signer_key: String::new(), packages: vec![entry("1.0.0", u)] };
            let (b, s) = sign_catalog(&c, &key());
            assert!(matches!(verify(&b, &s, &trust(), "store.fristy.app", 0), Err(CatalogError::Entry(..))), "{u}");
        }
    }
}
