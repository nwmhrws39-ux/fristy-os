//! FRISTY notification center model: history, filtering, search, grouping
//! and Do-Not-Disturb profiles. Sources are FRISTY itself, FRISTY ecosystem
//! apps (via the authenticated local API) and FRISTY Remote. Reading other
//! Windows apps' notifications needs the packaged-app listener capability —
//! see WINDOWS_COMPATIBILITY.md.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
    /// Security alerts (e.g. FRISTY Antivirus). Always shown, even in DND.
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub id: u64,
    pub app_id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub timestamp_ms: i64,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Fristy,
    Ecosystem,
    Remote,
    Windows,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DndProfile {
    pub name: String,
    pub enabled: bool,
    pub allow_apps: Vec<String>,
    pub allow_priority_at_least: Option<Priority>,
    /// Optional schedule (minutes from midnight) – wraps past midnight.
    pub schedule: Option<(u16, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Delivery {
    /// Show a banner and play sound.
    Banner,
    /// Store silently in history.
    Silent,
}

impl DndProfile {
    fn active(&self, now_min: u16) -> bool {
        self.enabled
            && match self.schedule {
                None => true,
                Some((a, b)) if a <= b => (a..b).contains(&now_min),
                Some((a, b)) => now_min >= a || now_min < b,
            }
    }
}

pub fn delivery(n: &Notification, profiles: &[DndProfile], now_min: u16) -> Delivery {
    if n.priority == Priority::Critical {
        return Delivery::Banner;
    }
    for p in profiles.iter().filter(|p| p.active(now_min)) {
        let allowed = p.allow_apps.iter().any(|a| a.eq_ignore_ascii_case(&n.app_id)) || p.allow_priority_at_least.map(|min| n.priority >= min).unwrap_or(false);
        if !allowed {
            return Delivery::Silent;
        }
    }
    Delivery::Banner
}

pub struct History {
    items: VecDeque<Notification>,
    cap: usize,
    next_id: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub app_ids: Vec<String>,
    pub query: String,
    pub unread_only: bool,
    pub min_priority: Option<Priority>,
}

impl History {
    pub fn new(cap: usize) -> Self {
        Self { items: VecDeque::new(), cap, next_id: 1 }
    }
    pub fn push(&mut self, mut n: Notification) -> u64 {
        n.title = n.title.chars().filter(|c| !c.is_control()).take(200).collect();
        n.body = n.body.chars().filter(|c| !c.is_control() || *c == '\n').take(2000).collect();
        n.id = self.next_id;
        self.next_id += 1;
        self.items.push_front(n);
        while self.items.len() > self.cap {
            self.items.pop_back();
        }
        self.next_id - 1
    }
    pub fn mark_read(&mut self, id: u64) {
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            n.read = true;
        }
    }
    pub fn clear_app(&mut self, app: &str) {
        self.items.retain(|n| n.app_id != app);
    }
    pub fn query(&self, f: &Filter) -> Vec<&Notification> {
        let q = f.query.to_lowercase();
        self.items
            .iter()
            .filter(|n| f.app_ids.is_empty() || f.app_ids.contains(&n.app_id))
            .filter(|n| !f.unread_only || !n.read)
            .filter(|n| f.min_priority.map(|m| n.priority >= m).unwrap_or(true))
            .filter(|n| q.is_empty() || n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q) || n.app_name.to_lowercase().contains(&q))
            .collect()
    }
    pub fn grouped(&self, f: &Filter) -> BTreeMap<String, Vec<&Notification>> {
        let mut m: BTreeMap<String, Vec<&Notification>> = BTreeMap::new();
        for n in self.query(f) {
            m.entry(n.app_name.clone()).or_default().push(n);
        }
        m
    }
    pub fn unread(&self) -> usize {
        self.items.iter().filter(|n| !n.read).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(app: &str, title: &str, p: Priority) -> Notification {
        Notification { id: 0, app_id: app.into(), app_name: app.to_uppercase(), title: title.into(), body: String::new(), timestamp_ms: 0, priority: p, read: false, source: Source::Fristy }
    }
    #[test]
    fn dnd_rules() {
        let gaming = DndProfile { name: "Gaming".into(), enabled: true, allow_apps: vec!["remote".into()], allow_priority_at_least: Some(Priority::High), schedule: None };
        assert_eq!(delivery(&n("x", "", Priority::Normal), &[gaming.clone()], 0), Delivery::Silent);
        assert_eq!(delivery(&n("remote", "", Priority::Low), &[gaming.clone()], 0), Delivery::Banner);
        assert_eq!(delivery(&n("x", "", Priority::High), &[gaming.clone()], 0), Delivery::Banner);
        assert_eq!(delivery(&n("x", "", Priority::Critical), &[DndProfile { enabled: true, ..Default::default() }], 0), Delivery::Banner);
        let night = DndProfile { enabled: true, schedule: Some((22 * 60, 7 * 60)), ..Default::default() };
        assert_eq!(delivery(&n("x", "", Priority::Normal), &[night.clone()], 23 * 60), Delivery::Silent);
        assert_eq!(delivery(&n("x", "", Priority::Normal), &[night], 12 * 60), Delivery::Banner);
    }
    #[test]
    fn history_search_group_cap() {
        let mut h = History::new(3);
        h.push(n("a", "Hello world", Priority::Normal));
        let id = h.push(n("b", "Update ready", Priority::High));
        h.push(n("a", "Scan done", Priority::Normal));
        h.push(n("a", "Third", Priority::Low));
        assert_eq!(h.query(&Filter::default()).len(), 3);
        assert_eq!(h.query(&Filter { query: "update".into(), ..Default::default() }).len(), 1);
        h.mark_read(id);
        assert_eq!(h.unread(), 2);
        assert_eq!(h.grouped(&Filter::default())["A"].len(), 2);
        h.clear_app("a");
        assert_eq!(h.query(&Filter::default()).len(), 1);
    }
}
