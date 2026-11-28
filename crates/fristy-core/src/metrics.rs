//! Honest system metrics. Every value is `Option`: `None` means "this
//! machine/API does not report it" and the UI shows *Unavailable* — FRISTY
//! never estimates, interpolates or invents hardware readings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub timestamp_ms: i64,
    pub cpu_percent: Option<f32>,
    pub ram_used_bytes: Option<u64>,
    pub ram_total_bytes: Option<u64>,
    pub gpu_percent: Option<f32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub uptime_secs: Option<u64>,
    pub battery_percent: Option<u8>,
    pub on_ac: Option<bool>,
    pub net_rx_bytes_per_sec: Option<u64>,
    pub net_tx_bytes_per_sec: Option<u64>,
    pub disks: Vec<Disk>,
    /// Only from a sensor provider such as FRISTY PC CHECK.
    pub temperatures: Vec<Temperature>,
    /// Only from a provider that measures it.
    pub fps: Option<f32>,
    pub phone_battery_percent: Option<u8>,
    /// FRISTY OS's own process usage (for the resource dashboard).
    pub self_cpu_percent: Option<f32>,
    pub self_ram_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Disk {
    pub mount: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Temperature {
    pub sensor: String,
    pub celsius: f32,
    pub provider: String,
}

/// CPU usage from two GetSystemTimes samples (idle, kernel, user), where
/// kernel time includes idle time as documented by Win32.
pub fn cpu_percent(prev: (u64, u64, u64), cur: (u64, u64, u64)) -> Option<f32> {
    let idle = cur.0.checked_sub(prev.0)?;
    let kernel = cur.1.checked_sub(prev.1)?;
    let user = cur.2.checked_sub(prev.2)?;
    let total = kernel + user;
    if total == 0 {
        return None;
    }
    Some((((total - idle.min(total)) as f64 / total as f64) * 100.0) as f32)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HealthScore {
    /// 0..100, computed only from factors that are actually known.
    pub score: Option<u8>,
    pub factors: Vec<(String, i32)>,
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct HealthInputs {
    pub antivirus_ok: Option<bool>,
    pub pending_reboot: Option<bool>,
    pub min_disk_free_percent: Option<f32>,
    pub ram_percent: Option<f32>,
    pub max_temperature_c: Option<f32>,
}

/// Transparent PC health score: starts at 100 and subtracts for each known
/// problem. If fewer than two inputs are known, no score is produced.
pub fn health_score(i: &HealthInputs) -> HealthScore {
    let mut f = Vec::new();
    let mut unknown = Vec::new();
    let mut known = 0;
    macro_rules! check {
        ($opt:expr, $name:literal, |$v:ident| $pen:expr) => {
            match $opt {
                Some($v) => {
                    known += 1;
                    let p: i32 = $pen;
                    if p != 0 {
                        f.push(($name.to_string(), -p));
                    }
                }
                None => unknown.push($name.to_string()),
            }
        };
    }
    check!(i.antivirus_ok, "Antivirus protection", |v| if v { 0 } else { 35 });
    check!(i.pending_reboot, "Pending restart", |v| if v { 5 } else { 0 });
    check!(i.min_disk_free_percent, "Free disk space", |v| if v < 5.0 { 25 } else if v < 15.0 { 10 } else { 0 });
    check!(i.ram_percent, "Memory pressure", |v| if v > 92.0 { 15 } else if v > 80.0 { 5 } else { 0 });
    check!(i.max_temperature_c, "Temperatures", |v| if v > 95.0 { 25 } else if v > 85.0 { 10 } else { 0 });
    let score = if known >= 2 { Some((100 + f.iter().map(|x| x.1).sum::<i32>()).clamp(0, 100) as u8) } else { None };
    HealthScore { score, factors: f, unknown }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_math() {
        assert_eq!(cpu_percent((0, 0, 0), (50, 100, 100)), Some(75.0));
        assert_eq!(cpu_percent((0, 0, 0), (0, 0, 0)), None);
        assert_eq!(cpu_percent((10, 10, 10), (5, 20, 20)), None, "counter wrap → unknown, not invented");
    }
    #[test]
    fn health_only_from_known_inputs() {
        assert_eq!(health_score(&HealthInputs::default()).score, None);
        let h = health_score(&HealthInputs { antivirus_ok: Some(true), min_disk_free_percent: Some(3.0), ..Default::default() });
        assert_eq!(h.score, Some(75));
        assert_eq!(h.unknown.len(), 3);
    }
}
