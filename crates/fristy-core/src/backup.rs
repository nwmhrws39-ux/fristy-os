//! Persistent backup & history store (SQLite, local only).
//!
//! * `original_values` – the value of every Windows setting **the first time**
//!   FRISTY touched it. Never overwritten. "Restore Windows defaults" restores
//!   exactly these, so the user always gets back what they had before FRISTY.
//! * `snapshots` – named, full configuration snapshots (theme + native state).
//! * `history` – linear undo/redo stack of applied themes.
//! * `kv` – small settings (startup guard counters, flags).

use crate::plan::RegData;
use crate::theme::Theme;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("serialisation: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OriginalValue {
    pub key: String,
    pub name: String,
    /// `None` means the value did not exist; restore = delete it.
    pub data: Option<RegData>,
    pub captured_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeState {
    pub registry: Vec<(String, String, Option<RegData>)>,
    pub auto_hide: Option<bool>,
    pub wallpapers: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: i64,
    pub label: String,
    pub created_at: String,
    pub automatic: bool,
}

pub struct Store {
    conn: Connection,
    history_limit: usize,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS original_values(
    key TEXT NOT NULL COLLATE NOCASE, name TEXT NOT NULL COLLATE NOCASE,
    data TEXT, captured_at TEXT NOT NULL, PRIMARY KEY(key, name));
CREATE TABLE IF NOT EXISTS original_misc(k TEXT PRIMARY KEY, v TEXT NOT NULL, captured_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS snapshots(
    id INTEGER PRIMARY KEY AUTOINCREMENT, label TEXT NOT NULL, created_at TEXT NOT NULL,
    automatic INTEGER NOT NULL, theme TEXT NOT NULL, native TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY AUTOINCREMENT, theme TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY, body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS user_themes(id TEXT PRIMARY KEY, body TEXT NOT NULL, updated_at TEXT NOT NULL);
"#;

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        conn.execute("INSERT OR IGNORE INTO meta(k,v) VALUES('schema','1')", [])?;
        Ok(Self { conn, history_limit: 200 })
    }

    // ---- originals ---------------------------------------------------------

    /// Record the pre-FRISTY value; a no-op if one is already recorded.
    pub fn capture_original(&self, key: &str, name: &str, data: Option<&RegData>) -> Result<bool> {
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO original_values(key,name,data,captured_at) VALUES(?1,?2,?3,?4)",
            params![key, name, data.map(serde_json::to_string).transpose()?, now()],
        )?;
        Ok(n > 0)
    }
    pub fn capture_original_misc(&self, k: &str, v: &str) -> Result<bool> {
        Ok(self.conn.execute("INSERT OR IGNORE INTO original_misc(k,v,captured_at) VALUES(?1,?2,?3)", params![k, v, now()])? > 0)
    }
    pub fn original_misc(&self, k: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT v FROM original_misc WHERE k=?1", [k], |r| r.get(0)).optional()?)
    }
    pub fn originals(&self) -> Result<Vec<OriginalValue>> {
        let mut st = self.conn.prepare("SELECT key,name,data,captured_at FROM original_values ORDER BY key,name")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (key, name, data, captured_at) = row?;
            out.push(OriginalValue { key, name, data: data.map(|d| serde_json::from_str(&d)).transpose()?, captured_at });
        }
        Ok(out)
    }
    pub fn original(&self, key: &str, name: &str) -> Result<Option<OriginalValue>> {
        Ok(self.originals()?.into_iter().find(|o| o.key.eq_ignore_ascii_case(key) && o.name.eq_ignore_ascii_case(name)))
    }
    /// After a full restore, originals are forgotten so the next change
    /// captures fresh values.
    pub fn clear_originals(&self) -> Result<()> {
        self.conn.execute_batch("DELETE FROM original_values; DELETE FROM original_misc;")?;
        Ok(())
    }
    pub fn forget_original(&self, key: &str, name: &str) -> Result<()> {
        self.conn.execute("DELETE FROM original_values WHERE key=?1 AND name=?2", params![key, name])?;
        Ok(())
    }

    // ---- snapshots ---------------------------------------------------------

    pub fn save_snapshot(&self, label: &str, automatic: bool, theme: &Theme, native: &NativeState) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO snapshots(label,created_at,automatic,theme,native) VALUES(?1,?2,?3,?4,?5)",
            params![label.chars().take(120).collect::<String>(), now(), automatic as i32, serde_json::to_string(theme)?, serde_json::to_string(native)?],
        )?;
        let id = self.conn.last_insert_rowid();
        // keep the 50 newest automatic snapshots
        self.conn.execute(
            "DELETE FROM snapshots WHERE automatic=1 AND id NOT IN (SELECT id FROM snapshots WHERE automatic=1 ORDER BY id DESC LIMIT 50)",
            [],
        )?;
        Ok(id)
    }
    pub fn snapshots(&self) -> Result<Vec<SnapshotMeta>> {
        let mut st = self.conn.prepare("SELECT id,label,created_at,automatic FROM snapshots ORDER BY id DESC")?;
        let v = st
            .query_map([], |r| Ok(SnapshotMeta { id: r.get(0)?, label: r.get(1)?, created_at: r.get(2)?, automatic: r.get::<_, i32>(3)? != 0 }))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    }
    pub fn snapshot(&self, id: i64) -> Result<(Theme, NativeState)> {
        let (t, n): (String, String) = self.conn.query_row("SELECT theme,native FROM snapshots WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (theme, _) = Theme::from_untrusted_json(&t)?;
        Ok((theme, serde_json::from_str(&n)?))
    }
    pub fn delete_snapshot(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM snapshots WHERE id=?1", [id])?;
        Ok(())
    }

    // ---- undo / redo -------------------------------------------------------

    fn cursor(&self) -> Result<Option<i64>> {
        Ok(self.kv_get("history_cursor")?.and_then(|s| s.parse().ok()))
    }

    /// Push a newly applied theme. Discards any redo entries.
    pub fn push_history(&self, theme: &Theme) -> Result<()> {
        if let Some(c) = self.cursor()? {
            self.conn.execute("DELETE FROM history WHERE id > ?1", [c])?;
        }
        self.conn.execute("INSERT INTO history(theme,created_at) VALUES(?1,?2)", params![serde_json::to_string(theme)?, now()])?;
        let id = self.conn.last_insert_rowid();
        self.conn.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            [self.history_limit as i64],
        )?;
        self.kv_set("history_cursor", &id.to_string())
    }
    fn load_history(&self, id: i64) -> Result<Theme> {
        let s: String = self.conn.query_row("SELECT theme FROM history WHERE id=?1", [id], |r| r.get(0))?;
        Ok(Theme::from_untrusted_json(&s)?.0)
    }
    pub fn can_undo(&self) -> Result<bool> {
        let Some(c) = self.cursor()? else { return Ok(false) };
        Ok(self.conn.query_row("SELECT COUNT(*) FROM history WHERE id < ?1", [c], |r| r.get::<_, i64>(0))? > 0)
    }
    pub fn can_redo(&self) -> Result<bool> {
        let Some(c) = self.cursor()? else { return Ok(false) };
        Ok(self.conn.query_row("SELECT COUNT(*) FROM history WHERE id > ?1", [c], |r| r.get::<_, i64>(0))? > 0)
    }
    pub fn undo(&self) -> Result<Option<Theme>> {
        let Some(c) = self.cursor()? else { return Ok(None) };
        let prev: Option<i64> = self.conn.query_row("SELECT MAX(id) FROM history WHERE id < ?1", [c], |r| r.get(0))?;
        match prev {
            Some(p) => {
                self.kv_set("history_cursor", &p.to_string())?;
                Ok(Some(self.load_history(p)?))
            }
            None => Ok(None),
        }
    }
    pub fn redo(&self) -> Result<Option<Theme>> {
        let Some(c) = self.cursor()? else { return Ok(None) };
        let next: Option<i64> = self.conn.query_row("SELECT MIN(id) FROM history WHERE id > ?1", [c], |r| r.get(0))?;
        match next {
            Some(n) => {
                self.kv_set("history_cursor", &n.to_string())?;
                Ok(Some(self.load_history(n)?))
            }
            None => Ok(None),
        }
    }
    pub fn current_theme(&self) -> Result<Option<Theme>> {
        match self.cursor()? {
            Some(c) => Ok(Some(self.load_history(c)?)),
            None => Ok(None),
        }
    }

    // ---- user themes & profiles -------------------------------------------

    pub fn save_user_theme(&self, t: &Theme) -> Result<()> {
        self.conn.execute(
            "INSERT INTO user_themes(id,body,updated_at) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET body=excluded.body, updated_at=excluded.updated_at",
            params![t.id, serde_json::to_string(t)?, now()],
        )?;
        Ok(())
    }
    pub fn user_themes(&self) -> Result<Vec<Theme>> {
        let mut st = self.conn.prepare("SELECT body FROM user_themes ORDER BY updated_at DESC")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        let mut v = Vec::new();
        for r in rows {
            if let Ok((t, _)) = Theme::from_untrusted_json(&r?) {
                v.push(t);
            }
        }
        Ok(v)
    }
    pub fn delete_user_theme(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM user_themes WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn put_profile(&self, id: &str, body: &str) -> Result<()> {
        self.conn.execute("INSERT INTO profiles(id,body) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET body=excluded.body", params![id, body])?;
        Ok(())
    }
    pub fn profiles_raw(&self) -> Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT body FROM profiles ORDER BY id")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(v)
    }
    pub fn delete_profile(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM profiles WHERE id=?1", [id])?;
        Ok(())
    }

    // ---- kv ------------------------------------------------------------------

    pub fn kv_get(&self, k: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT v FROM kv WHERE k=?1", [k], |r| r.get(0)).optional()?)
    }
    pub fn kv_set(&self, k: &str, v: &str) -> Result<()> {
        self.conn.execute("INSERT INTO kv(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", params![k, v])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn originals_are_write_once() {
        let s = Store::open_in_memory().unwrap();
        assert!(s.capture_original("K", "N", Some(&RegData::Dword(1))).unwrap());
        assert!(!s.capture_original("k", "n", Some(&RegData::Dword(0))).unwrap());
        assert_eq!(s.originals().unwrap()[0].data, Some(RegData::Dword(1)));
        s.capture_original("K", "Missing", None).unwrap();
        assert_eq!(s.original("k", "missing").unwrap().unwrap().data, None);
    }

    #[test]
    fn undo_redo_linear() {
        let s = Store::open_in_memory().unwrap();
        let mut t = Theme::default();
        assert!(!s.can_undo().unwrap());
        for i in 0..3 {
            t.name = format!("v{i}");
            s.push_history(&t).unwrap();
        }
        assert_eq!(s.undo().unwrap().unwrap().name, "v1");
        assert_eq!(s.undo().unwrap().unwrap().name, "v0");
        assert!(s.undo().unwrap().is_none());
        assert_eq!(s.redo().unwrap().unwrap().name, "v1");
        // branching discards redo
        t.name = "branch".into();
        s.push_history(&t).unwrap();
        assert!(!s.can_redo().unwrap());
        assert_eq!(s.undo().unwrap().unwrap().name, "v1");
        assert_eq!(s.current_theme().unwrap().unwrap().name, "v1");
    }

    #[test]
    fn snapshots_roundtrip_and_prune() {
        let s = Store::open_in_memory().unwrap();
        let ns = NativeState { registry: vec![("a".into(), "b".into(), Some(RegData::Dword(3)))], auto_hide: Some(false), wallpapers: vec![] };
        for i in 0..55 {
            s.save_snapshot(&format!("auto {i}"), true, &Theme::default(), &ns).unwrap();
        }
        let manual = s.save_snapshot("mine", false, &Theme::default(), &ns).unwrap();
        let list = s.snapshots().unwrap();
        assert_eq!(list.iter().filter(|m| m.automatic).count(), 50);
        let (_, n) = s.snapshot(manual).unwrap();
        assert_eq!(n, ns);
    }

    #[test]
    fn persists_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f.db");
        {
            let s = Store::open(&p).unwrap();
            s.kv_set("x", "1").unwrap();
            s.capture_original("K", "N", None).unwrap();
        }
        let s = Store::open(&p).unwrap();
        assert_eq!(s.kv_get("x").unwrap().as_deref(), Some("1"));
        assert_eq!(s.originals().unwrap().len(), 1);
    }
}
