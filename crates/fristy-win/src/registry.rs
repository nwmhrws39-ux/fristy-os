//! HKCU registry access, gated by the FRISTY allowlists. HKLM is only ever
//! opened read-only (Windows version detection).

use fristy_core::context_menu::is_allowed_menu_key;
use fristy_core::plan::{is_allowed_write, RegData};
use fristy_core::platform::PlatformError;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::*;

fn api(e: WIN32_ERROR, what: &str) -> PlatformError {
    PlatformError::Api(format!("{what}: Win32 error {}", e.0))
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open(root: HKEY, key: &str, access: REG_SAM_FLAGS) -> Result<Option<Key>, PlatformError> {
    let mut h = HKEY::default();
    let r = unsafe { RegOpenKeyExW(root, &HSTRING::from(key), Some(0), access, &mut h) };
    if r == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if r.is_err() {
        return Err(api(r, &format!("open {key}")));
    }
    Ok(Some(Key(h)))
}

fn read_value(k: &Key, name: &str) -> Result<Option<RegData>, PlatformError> {
    let n = HSTRING::from(name);
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let r = unsafe { RegQueryValueExW(k.0, &n, None, Some(&mut ty), None, Some(&mut size)) };
    if r == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if r.is_err() {
        return Err(api(r, &format!("query {name}")));
    }
    let mut buf = vec![0u8; size as usize + 2];
    let r = unsafe { RegQueryValueExW(k.0, &n, None, Some(&mut ty), Some(buf.as_mut_ptr()), Some(&mut size)) };
    if r.is_err() {
        return Err(api(r, &format!("query {name}")));
    }
    buf.truncate(size as usize);
    Ok(match ty {
        REG_DWORD if buf.len() >= 4 => Some(RegData::Dword(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))),
        REG_SZ | REG_EXPAND_SZ => {
            let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let s = String::from_utf16_lossy(&w);
            Some(RegData::String(s.trim_end_matches('\0').to_string()))
        }
        REG_BINARY => Some(RegData::Binary(buf)),
        // Other types are never written by FRISTY; treat as opaque/absent.
        _ => None,
    })
}

pub fn read_hkcu(key: &str, name: &str) -> Result<Option<RegData>, PlatformError> {
    match open(HKEY_CURRENT_USER, key, KEY_READ)? {
        Some(k) => read_value(&k, name),
        None => Ok(None),
    }
}

pub fn read_hklm(key: &str, name: &str) -> Result<Option<RegData>, PlatformError> {
    match open(HKEY_LOCAL_MACHINE, key, KEY_READ)? {
        Some(k) => read_value(&k, name),
        None => Ok(None),
    }
}

fn write_raw(key: &str, name: &str, data: &RegData) -> Result<(), PlatformError> {
    let mut h = HKEY::default();
    let r = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), Some(0), PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut h, None) };
    if r.is_err() {
        return Err(api(r, &format!("create {key}")));
    }
    let k = Key(h);
    let n = HSTRING::from(name);
    let r = match data {
        RegData::Dword(v) => unsafe { RegSetValueExW(k.0, &n, Some(0), REG_DWORD, Some(&v.to_le_bytes())) },
        RegData::String(s) => {
            let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes: Vec<u8> = w.iter().flat_map(|c| c.to_le_bytes()).collect();
            unsafe { RegSetValueExW(k.0, &n, Some(0), REG_SZ, Some(&bytes)) }
        }
        RegData::Binary(b) => unsafe { RegSetValueExW(k.0, &n, Some(0), REG_BINARY, Some(b)) },
    };
    if r.is_err() {
        return Err(api(r, &format!("set {key}\\{name}")));
    }
    Ok(())
}

/// Write a value under HKCU. Refuses anything not on the allowlist.
pub fn write_hkcu(key: &str, name: &str, data: &RegData) -> Result<(), PlatformError> {
    if !is_allowed_write(key, name, data) {
        log::warn!("refused registry write {key}\\{name}");
        return Err(PlatformError::NotAllowed(format!("{key}\\{name}")));
    }
    write_raw(key, name, data)
}

pub fn delete_hkcu_value(key: &str, name: &str) -> Result<(), PlatformError> {
    // Deleting is only allowed for values FRISTY is allowed to write.
    let probe_ok = is_allowed_write(key, name, &RegData::Dword(0)) || is_allowed_write(key, name, &RegData::Dword(32)) || is_allowed_write(key, name, &RegData::String(String::new())) || is_allowed_write(key, name, &RegData::Binary(vec![0; 32]));
    if !probe_ok {
        return Err(PlatformError::NotAllowed(format!("delete {key}\\{name}")));
    }
    let Some(k) = open(HKEY_CURRENT_USER, key, KEY_SET_VALUE)? else { return Ok(()) };
    let r = unsafe { RegDeleteValueW(k.0, &HSTRING::from(name)) };
    if r.is_err() && r != ERROR_FILE_NOT_FOUND {
        return Err(api(r, &format!("delete {key}\\{name}")));
    }
    Ok(())
}

/// Context-menu verb keys: create `...\shell\FRISTY.<id>` with label/icon
/// and its `command` subkey. Only keys passing `is_allowed_menu_key`.
pub fn write_menu_verb(verb_key: &str, label: &str, icon: Option<&str>, command: &str) -> Result<(), PlatformError> {
    let cmd_key = format!("{verb_key}\\command");
    if !is_allowed_menu_key(verb_key) || !is_allowed_menu_key(&cmd_key) {
        return Err(PlatformError::NotAllowed(verb_key.into()));
    }
    write_raw(verb_key, "", &RegData::String(label.into()))?;
    if let Some(i) = icon {
        write_raw(verb_key, "Icon", &RegData::String(i.into()))?;
    }
    write_raw(&cmd_key, "", &RegData::String(command.into()))
}

pub fn delete_menu_verb(verb_key: &str) -> Result<(), PlatformError> {
    if !is_allowed_menu_key(verb_key) {
        return Err(PlatformError::NotAllowed(verb_key.into()));
    }
    let r = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(verb_key)) };
    if r.is_err() && r != ERROR_FILE_NOT_FOUND {
        return Err(api(r, &format!("delete {verb_key}")));
    }
    Ok(())
}

/// List value names (read-only), e.g. installed cursor schemes.
pub fn list_value_names_hkcu(key: &str) -> Result<Vec<String>, PlatformError> {
    list_value_names(HKEY_CURRENT_USER, key)
}
pub fn list_value_names_hklm(key: &str) -> Result<Vec<String>, PlatformError> {
    list_value_names(HKEY_LOCAL_MACHINE, key)
}
fn list_value_names(root: HKEY, key: &str) -> Result<Vec<String>, PlatformError> {
    let Some(k) = open(root, key, KEY_READ)? else { return Ok(vec![]) };
    let mut out = Vec::new();
    for i in 0.. {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let r = unsafe { RegEnumValueW(k.0, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
        if r.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    Ok(out)
}

/// List subkey names under an HKCU key (read-only).
pub fn list_subkeys_hkcu(key: &str) -> Result<Vec<String>, PlatformError> {
    let Some(k) = open(HKEY_CURRENT_USER, key, KEY_READ)? else { return Ok(vec![]) };
    let mut out = Vec::new();
    for i in 0.. {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let r = unsafe { RegEnumKeyExW(k.0, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
        if r.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        if out.len() > 512 {
            break;
        }
    }
    Ok(out)
}
