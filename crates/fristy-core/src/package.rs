//! FRISTY Store packages (`.fpkg`).
//!
//! A package is a ZIP archive containing:
//! * `manifest.json` – id, version, kind, publisher, declared permissions and
//!   the SHA-256 + size of every other file.
//! * `manifest.sig`  – hex Ed25519 signature over the exact bytes of
//!   `manifest.json`, made with a key in the user's trusted-publisher list.
//! * the payload files.
//!
//! Verification rejects: unsigned or untrusted packages, any file not listed
//! in the manifest (or listed but missing / altered), path traversal, absolute
//! paths, symlinks, oversized archives (zip bombs), and executable content in
//! anything but a `fristy_app` package. Executables are never run by the
//! installer; `fristy_app` packages only stage a signed installer that the
//! user must launch explicitly.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_FILES: usize = 4096;
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PackageKind {
    FristyApp,
    Theme,
    Wallpaper,
    Widget,
    IconPack,
    CursorPack,
    SoundPack,
    TaskbarLayout,
    StartLayout,
    Extension,
}

impl PackageKind {
    pub fn dir(&self) -> &'static str {
        match self {
            PackageKind::FristyApp => "apps",
            PackageKind::Theme => "themes",
            PackageKind::Wallpaper => "wallpapers",
            PackageKind::Widget => "widgets",
            PackageKind::IconPack => "icons",
            PackageKind::CursorPack => "cursors",
            PackageKind::SoundPack => "sounds",
            PackageKind::TaskbarLayout => "taskbar-layouts",
            PackageKind::StartLayout => "start-layouts",
            PackageKind::Extension => "extensions",
        }
    }
}

/// Permissions a package may declare. Anything undeclared is denied at
/// runtime by the extension host / wallpaper sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Read system metrics (CPU/RAM/GPU…) through the FRISTY metrics API.
    SystemMetrics,
    /// Read now-playing media information.
    MediaInfo,
    /// Network access limited to the hosts in `network_hosts`.
    Network,
    /// Receive audio spectrum data (audio-reactive wallpapers).
    AudioSpectrum,
    /// Store data in its own sandboxed storage.
    Storage,
    /// Show FRISTY notifications.
    Notifications,
    /// Read the current theme palette.
    ThemeRead,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: PackageKind,
    pub publisher: String,
    /// hex Ed25519 public key of the publisher (must be trusted locally)
    pub publisher_key: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub network_hosts: Vec<String>,
    #[serde(default)]
    pub min_fristy_version: Option<String>,
    /// Entry point relative path (e.g. `index.html` or `theme.json`).
    pub entry: String,
    pub files: BTreeMap<String, FileEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("manifest: {0}")]
    Json(#[from] serde_json::Error),
    #[error("signature invalid")]
    BadSignature,
    #[error("publisher key not trusted: {0}")]
    UntrustedPublisher(String),
    #[error("integrity check failed for {0}")]
    Integrity(String),
    #[error("unsafe path in package: {0}")]
    UnsafePath(String),
    #[error("package rejected: {0}")]
    Rejected(String),
}

const EXECUTABLE_EXT: &[&str] = &[
    "exe", "dll", "sys", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "ps1", "psm1", "vbs", "vbe", "wsf", "wsh", "hta", "jar", "lnk", "reg", "cpl", "inf", "drv", "ocx", "pif", "msc",
];

pub fn is_executable_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.rsplit('.').next().map(|e| EXECUTABLE_EXT.contains(&e)).unwrap_or(false)
}

fn validate_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        && !s.starts_with('.') && !s.contains("..")
}

/// Semver-ish `MAJOR.MINOR.PATCH` with numeric parts.
pub fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.split('.').map(|p| p.parse::<u32>().ok());
    let r = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some(r)
}

/// Normalise a path inside an archive; rejects traversal, absolute and
/// drive-qualified paths, NTFS alternate streams and reserved device names.
pub fn safe_relative_path(p: &str) -> Result<PathBuf, PackageError> {
    let bad = || PackageError::UnsafePath(p.chars().take(120).collect());
    if p.is_empty() || p.len() > 240 || p.contains('\\') || p.contains(':') || p.starts_with('/') || p.contains('\0') {
        return Err(bad());
    }
    let mut out = PathBuf::new();
    for c in Path::new(p).components() {
        match c {
            Component::Normal(s) => {
                let s = s.to_str().ok_or_else(bad)?;
                let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
                let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
                    || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4);
                if reserved || s.ends_with('.') || s.ends_with(' ') {
                    return Err(bad());
                }
                out.push(s);
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrustStore {
    /// publisher name → hex public key
    pub publishers: BTreeMap<String, String>,
}

impl TrustStore {
    pub fn is_trusted(&self, key_hex: &str) -> bool {
        self.publishers.values().any(|k| k.eq_ignore_ascii_case(key_hex))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Verified {
    pub manifest: Manifest,
    pub contains_executables: bool,
}

/// Fully verify a package archive without extracting it.
pub fn verify(pkg: &Path, trust: &TrustStore) -> Result<Verified, PackageError> {
    let meta = fs::metadata(pkg)?;
    if meta.len() > MAX_PACKAGE_BYTES {
        return Err(PackageError::Rejected("package exceeds 512 MiB".into()));
    }
    let mut zip = zip::ZipArchive::new(fs::File::open(pkg)?)?;
    if zip.len() > MAX_FILES + 2 {
        return Err(PackageError::Rejected("too many files".into()));
    }
    let read_small = |zip: &mut zip::ZipArchive<fs::File>, name: &str| -> Result<Vec<u8>, PackageError> {
        let f = zip.by_name(name).map_err(|_| PackageError::Rejected(format!("missing {name}")))?;
        let mut v = Vec::new();
        f.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut v)?;
        if v.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(PackageError::Rejected(format!("{name} too large")));
        }
        Ok(v)
    };
    let manifest_bytes = read_small(&mut zip, "manifest.json")?;
    let sig_hex = String::from_utf8(read_small(&mut zip, "manifest.sig")?).map_err(|_| PackageError::BadSignature)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;

    // signature
    let key_bytes: [u8; 32] = hex::decode(&manifest.publisher_key).ok().and_then(|v| v.try_into().ok()).ok_or(PackageError::BadSignature)?;
    if !trust.is_trusted(&manifest.publisher_key) {
        return Err(PackageError::UntrustedPublisher(manifest.publisher.clone()));
    }
    let vk = VerifyingKey::from_bytes(&key_bytes).map_err(|_| PackageError::BadSignature)?;
    let sig_bytes: [u8; 64] = hex::decode(sig_hex.trim()).ok().and_then(|v| v.try_into().ok()).ok_or(PackageError::BadSignature)?;
    vk.verify(&manifest_bytes, &Signature::from_bytes(&sig_bytes)).map_err(|_| PackageError::BadSignature)?;

    // manifest sanity
    if manifest.format != 1 {
        return Err(PackageError::Rejected(format!("unsupported format {}", manifest.format)));
    }
    if !validate_id(&manifest.id) {
        return Err(PackageError::Rejected("invalid package id".into()));
    }
    if parse_version(&manifest.version).is_none() {
        return Err(PackageError::Rejected("version must be MAJOR.MINOR.PATCH".into()));
    }
    if !manifest.files.contains_key(&manifest.entry) {
        return Err(PackageError::Rejected("entry file not in manifest".into()));
    }
    if manifest.permissions.contains(&Permission::Network) && manifest.network_hosts.is_empty() {
        return Err(PackageError::Rejected("network permission requires explicit hosts".into()));
    }
    for h in &manifest.network_hosts {
        if h.contains('*') || h.contains('/') || h.len() > 253 || !h.contains('.') {
            return Err(PackageError::Rejected(format!("invalid network host '{h}'")));
        }
    }
    let total: u64 = manifest.files.values().map(|f| f.size).sum();
    if total > MAX_PACKAGE_BYTES * 2 {
        return Err(PackageError::Rejected("declared size too large".into()));
    }

    // every archive entry must be declared and match
    let mut seen = HashSet::new();
    let mut exec = false;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name().to_string();
        if name == "manifest.json" || name == "manifest.sig" {
            continue;
        }
        if f.is_dir() {
            safe_relative_path(name.trim_end_matches('/'))?;
            continue;
        }
        if f.unix_mode().map(|m| m & 0o170000 == 0o120000).unwrap_or(false) {
            return Err(PackageError::UnsafePath(format!("symlink {name}")));
        }
        safe_relative_path(&name)?;
        let entry = manifest.files.get(&name).ok_or_else(|| PackageError::Rejected(format!("undeclared file {name}")))?;
        let mut h = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut n_total = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            n_total += n as u64;
            if n_total > entry.size {
                return Err(PackageError::Integrity(name));
            }
            h.update(&buf[..n]);
        }
        if n_total != entry.size || !hex::encode(h.finalize()).eq_ignore_ascii_case(&entry.sha256) {
            return Err(PackageError::Integrity(name));
        }
        if is_executable_name(&name) {
            exec = true;
        }
        seen.insert(name);
    }
    for k in manifest.files.keys() {
        if !seen.contains(k) {
            return Err(PackageError::Integrity(format!("{k} (missing)")));
        }
    }
    if exec && manifest.kind != PackageKind::FristyApp {
        return Err(PackageError::Rejected("executable files are only allowed in signed FRISTY application packages".into()));
    }
    Ok(Verified { manifest, contains_executables: exec })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPackage {
    pub id: String,
    pub version: String,
    pub kind: PackageKind,
    pub name: String,
    pub path: String,
    pub permissions: Vec<Permission>,
    /// For `fristy_app`: path to the staged installer awaiting user action.
    pub pending_user_install: Option<String>,
}

/// Verify, then extract to `library/<kind>/<id>/<version>` atomically via a
/// staging directory. Older versions are kept for rollback (version history).
pub fn install(pkg: &Path, library: &Path, trust: &TrustStore) -> Result<InstalledPackage, PackageError> {
    let v = verify(pkg, trust)?;
    let m = &v.manifest;
    let base = library.join(m.kind.dir()).join(&m.id);
    let target = base.join(&m.version);
    let staging = base.join(format!(".staging-{}", m.version));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;
    let mut zip = zip::ZipArchive::new(fs::File::open(pkg)?)?;
    let result: Result<(), PackageError> = (|| {
        for name in m.files.keys() {
            let rel = safe_relative_path(name)?;
            let dest = staging.join(&rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut f = zip.by_name(name)?;
            let mut data = Vec::with_capacity(m.files[name].size as usize);
            (&mut f).take(m.files[name].size + 1).read_to_end(&mut data)?;
            // re-check after extraction: archive could differ from what we verified (TOCTOU)
            if sha256_hex(&data) != m.files[name].sha256.to_ascii_lowercase() {
                return Err(PackageError::Integrity(name.clone()));
            }
            fs::File::create(&dest)?.write_all(&data)?;
        }
        fs::write(staging.join("manifest.json"), serde_json::to_vec_pretty(m)?)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::rename(&staging, &target)?;
    fs::write(base.join("current"), &m.version)?;
    let pending = if v.contains_executables {
        m.files.keys().find(|k| k.to_ascii_lowercase().ends_with(".exe") || k.to_ascii_lowercase().ends_with(".msi")).map(|k| target.join(k).to_string_lossy().into_owned())
    } else {
        None
    };
    Ok(InstalledPackage {
        id: m.id.clone(),
        version: m.version.clone(),
        kind: m.kind,
        name: m.name.clone(),
        path: target.to_string_lossy().into_owned(),
        permissions: m.permissions.clone(),
        pending_user_install: pending,
    })
}

pub fn installed(library: &Path) -> Vec<InstalledPackage> {
    let mut out = Vec::new();
    let Ok(kinds) = fs::read_dir(library) else { return out };
    for kd in kinds.flatten() {
        let Ok(ids) = fs::read_dir(kd.path()) else { continue };
        for idd in ids.flatten() {
            let Ok(cur) = fs::read_to_string(idd.path().join("current")) else { continue };
            let dir = idd.path().join(cur.trim());
            if let Ok(b) = fs::read(dir.join("manifest.json")) {
                if let Ok(m) = serde_json::from_slice::<Manifest>(&b) {
                    out.push(InstalledPackage { id: m.id, version: m.version, kind: m.kind, name: m.name, path: dir.to_string_lossy().into_owned(), permissions: m.permissions, pending_user_install: None });
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn versions(library: &Path, kind: PackageKind, id: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(library.join(kind.dir()).join(id))
        .map(|r| r.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect())
        .unwrap_or_default();
    v.sort_by_key(|s| parse_version(s));
    v
}

pub fn set_current_version(library: &Path, kind: PackageKind, id: &str, version: &str) -> Result<(), PackageError> {
    if !validate_id(id) || parse_version(version).is_none() {
        return Err(PackageError::Rejected("invalid id/version".into()));
    }
    let base = library.join(kind.dir()).join(id);
    if !base.join(version).is_dir() {
        return Err(PackageError::Rejected("version not installed".into()));
    }
    fs::write(base.join("current"), version)?;
    Ok(())
}

pub fn uninstall(library: &Path, kind: PackageKind, id: &str) -> Result<(), PackageError> {
    if !validate_id(id) {
        return Err(PackageError::Rejected("invalid id".into()));
    }
    let p = library.join(kind.dir()).join(id);
    if p.exists() {
        fs::remove_dir_all(p)?;
    }
    Ok(())
}

/// Build and sign a package (used by the FRISTY packaging tool and tests).
pub fn build_package(out: &Path, mut manifest: Manifest, files: &[(&str, &[u8])], key: &SigningKey) -> Result<(), PackageError> {
    manifest.files.clear();
    for (n, d) in files {
        safe_relative_path(n)?;
        manifest.files.insert((*n).into(), FileEntry { sha256: sha256_hex(d), size: d.len() as u64 });
    }
    manifest.publisher_key = hex::encode(key.verifying_key().to_bytes());
    let mbytes = serde_json::to_vec_pretty(&manifest)?;
    let sig = key.sign(&mbytes);
    let mut z = zip::ZipWriter::new(fs::File::create(out)?);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file("manifest.json", opt)?;
    z.write_all(&mbytes)?;
    z.start_file("manifest.sig", opt)?;
    z.write_all(hex::encode(sig.to_bytes()).as_bytes())?;
    for (n, d) in files {
        z.start_file(*n, opt)?;
        z.write_all(d)?;
    }
    z.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }
    fn trust() -> TrustStore {
        let mut t = TrustStore::default();
        t.publishers.insert("FRISTY".into(), hex::encode(key().verifying_key().to_bytes()));
        t
    }
    fn manifest(kind: PackageKind, entry: &str) -> Manifest {
        Manifest {
            format: 1,
            id: "neon-pack".into(),
            name: "Neon".into(),
            version: "1.0.0".into(),
            kind,
            publisher: "FRISTY".into(),
            publisher_key: String::new(),
            description: String::new(),
            permissions: vec![],
            network_hosts: vec![],
            min_fristy_version: None,
            entry: entry.into(),
            files: BTreeMap::new(),
        }
    }

    #[test]
    fn roundtrip_install_versions_uninstall() {
        let d = tempfile::tempdir().unwrap();
        let pkg = d.path().join("a.fpkg");
        build_package(&pkg, manifest(PackageKind::Theme, "theme.json"), &[("theme.json", b"{}"), ("img/bg.png", b"PNG")], &key()).unwrap();
        let lib = d.path().join("lib");
        let i = install(&pkg, &lib, &trust()).unwrap();
        assert_eq!(fs::read(Path::new(&i.path).join("img/bg.png")).unwrap(), b"PNG");
        let mut m2 = manifest(PackageKind::Theme, "theme.json");
        m2.version = "1.2.0".into();
        build_package(&pkg, m2, &[("theme.json", b"{\"v\":2}")], &key()).unwrap();
        install(&pkg, &lib, &trust()).unwrap();
        assert_eq!(versions(&lib, PackageKind::Theme, "neon-pack"), vec!["1.0.0", "1.2.0"]);
        assert_eq!(installed(&lib)[0].version, "1.2.0");
        set_current_version(&lib, PackageKind::Theme, "neon-pack", "1.0.0").unwrap();
        assert_eq!(installed(&lib)[0].version, "1.0.0");
        uninstall(&lib, PackageKind::Theme, "neon-pack").unwrap();
        assert!(installed(&lib).is_empty());
    }

    #[test]
    fn untrusted_and_tampered_rejected() {
        let d = tempfile::tempdir().unwrap();
        let pkg = d.path().join("a.fpkg");
        build_package(&pkg, manifest(PackageKind::Theme, "theme.json"), &[("theme.json", b"{}")], &key()).unwrap();
        assert!(matches!(verify(&pkg, &TrustStore::default()), Err(PackageError::UntrustedPublisher(_))));
        let other = SigningKey::from_bytes(&[9u8; 32]);
        build_package(&pkg, manifest(PackageKind::Theme, "theme.json"), &[("theme.json", b"{}")], &other).unwrap();
        assert!(verify(&pkg, &trust()).is_err());

        // tamper: valid signature from trusted key, but file content differs from manifest
        let mut m = manifest(PackageKind::Theme, "theme.json");
        m.files.insert("theme.json".into(), FileEntry { sha256: sha256_hex(b"{}"), size: 2 });
        m.publisher_key = hex::encode(key().verifying_key().to_bytes());
        let mb = serde_json::to_vec(&m).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(&pkg).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("manifest.json", o).unwrap();
        z.write_all(&mb).unwrap();
        z.start_file("manifest.sig", o).unwrap();
        z.write_all(hex::encode(key().sign(&mb).to_bytes()).as_bytes()).unwrap();
        z.start_file("theme.json", o).unwrap();
        z.write_all(b"{\"evil\":1}").unwrap();
        z.start_file("extra.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert!(matches!(verify(&pkg, &trust()), Err(PackageError::Integrity(_))));
    }

    #[test]
    fn executables_only_in_app_packages() {
        let d = tempfile::tempdir().unwrap();
        let pkg = d.path().join("a.fpkg");
        build_package(&pkg, manifest(PackageKind::Wallpaper, "index.html"), &[("index.html", b"<p>"), ("run.exe", b"MZ")], &key()).unwrap();
        assert!(matches!(verify(&pkg, &trust()), Err(PackageError::Rejected(_))));
        build_package(&pkg, manifest(PackageKind::FristyApp, "setup.exe"), &[("setup.exe", b"MZ")], &key()).unwrap();
        let i = install(&pkg, &d.path().join("lib"), &trust()).unwrap();
        assert!(i.pending_user_install.is_some(), "staged for explicit user action, never auto-run");
    }

    #[test]
    fn path_safety() {
        for p in ["../x", "/abs", "C:/x", "a\\b", "a/../../b", "CON", "nul.txt", "com1.png", "x.", "a/b:stream", ""] {
            assert!(safe_relative_path(p).is_err(), "{p}");
        }
        assert!(safe_relative_path("img/bg.png").is_ok());
        assert!(safe_relative_path("component.png").is_ok());
    }

    #[test]
    fn network_requires_hosts() {
        let d = tempfile::tempdir().unwrap();
        let pkg = d.path().join("a.fpkg");
        let mut m = manifest(PackageKind::Widget, "index.html");
        m.permissions = vec![Permission::Network];
        build_package(&pkg, m.clone(), &[("index.html", b"")], &key()).unwrap();
        assert!(verify(&pkg, &trust()).is_err());
        m.network_hosts = vec!["*.evil.com".into()];
        build_package(&pkg, m.clone(), &[("index.html", b"")], &key()).unwrap();
        assert!(verify(&pkg, &trust()).is_err());
        m.network_hosts = vec!["api.open-meteo.com".into()];
        build_package(&pkg, m, &[("index.html", b"")], &key()).unwrap();
        assert!(verify(&pkg, &trust()).is_ok());
    }

    #[test]
    fn versions_parse() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert!(parse_version("1.2").is_none() && parse_version("1.2.3.4").is_none() && parse_version("a.b.c").is_none());
    }
}
