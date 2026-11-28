//! Crash recovery and safe mode.
//!
//! * **Startup guard** – every start increments a counter that is reset once
//!   FRISTY has been healthy for [`HEALTHY_AFTER_SECS`]. If
//!   [`FAILED_STARTS_FOR_SAFE_MODE`] starts in a row never became healthy, the
//!   next start enters safe mode: no FRISTY surfaces, native taskbar shown,
//!   and (after two more failures) Windows defaults are restored.
//! * **Heartbeat** – the main process writes a heartbeat file; the watchdog
//!   process restores the desktop if the heartbeat stops (see `fristy-watchdog`).

use crate::backup::{Result, Store};
use serde::{Deserialize, Serialize};

pub const FAILED_STARTS_FOR_SAFE_MODE: u32 = 3;
pub const FAILED_STARTS_FOR_ROLLBACK: u32 = 5;
pub const HEALTHY_AFTER_SECS: u64 = 30;
/// The watchdog considers the main process dead if no heartbeat for this long.
pub const HEARTBEAT_TIMEOUT_SECS: u64 = 10;
pub const EMERGENCY_HOTKEY: &str = "Ctrl+Alt+Shift+F12";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartMode {
    Normal,
    /// Components disabled; the UI explains why and offers restore options.
    SafeMode,
    /// Safe mode + automatic restore of Windows defaults was performed.
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartDecision {
    pub mode: StartMode,
    pub consecutive_failed_starts: u32,
    pub forced_by_user: bool,
}

const K_PENDING: &str = "startup_pending";
const K_FORCE_SAFE: &str = "force_safe_mode";

/// Call once, as early as possible during startup. `previous_exit_clean`
/// is true when the last run ended normally (user quit, update, sign-out);
/// such runs are never counted as failed starts, however short they were.
pub fn begin_startup_after(store: &Store, safe_mode_flag: bool, previous_exit_clean: bool) -> Result<StartDecision> {
    if previous_exit_clean {
        store.kv_set(K_PENDING, "0")?;
    }
    begin_startup(store, safe_mode_flag)
}

pub fn begin_startup(store: &Store, safe_mode_flag: bool) -> Result<StartDecision> {
    let failed: u32 = store.kv_get(K_PENDING)?.and_then(|v| v.parse().ok()).unwrap_or(0);
    store.kv_set(K_PENDING, &(failed + 1).to_string())?;
    let forced = safe_mode_flag || store.kv_get(K_FORCE_SAFE)?.as_deref() == Some("1");
    let mode = if failed >= FAILED_STARTS_FOR_ROLLBACK {
        StartMode::RolledBack
    } else if forced || failed >= FAILED_STARTS_FOR_SAFE_MODE {
        StartMode::SafeMode
    } else {
        StartMode::Normal
    };
    Ok(StartDecision { mode, consecutive_failed_starts: failed, forced_by_user: forced })
}

/// Call after FRISTY has run stably for `HEALTHY_AFTER_SECS`.
pub fn mark_healthy(store: &Store) -> Result<()> {
    store.kv_set(K_PENDING, "0")
}

/// Ask for safe mode on next start (e.g. from the tray menu).
pub fn request_safe_mode(store: &Store, on: bool) -> Result<()> {
    store.kv_set(K_FORCE_SAFE, if on { "1" } else { "0" })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escalates_after_repeated_failures_and_recovers() {
        let s = Store::open_in_memory().unwrap();
        for _ in 0..3 {
            assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::Normal);
        }
        assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::SafeMode);
        assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::SafeMode);
        assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::RolledBack);
        mark_healthy(&s).unwrap();
        assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::Normal);
    }
    #[test]
    fn quick_but_clean_exits_never_trigger_safe_mode() {
        let s = Store::open_in_memory().unwrap();
        for _ in 0..10 {
            assert_eq!(begin_startup_after(&s, false, true).unwrap().mode, StartMode::Normal);
        }
        // crashes still count
        for _ in 0..3 {
            begin_startup_after(&s, false, false).unwrap();
        }
        assert_eq!(begin_startup_after(&s, false, false).unwrap().mode, StartMode::SafeMode);
    }

    #[test]
    fn user_can_force_safe_mode() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(begin_startup(&s, true).unwrap().mode, StartMode::SafeMode);
        mark_healthy(&s).unwrap();
        request_safe_mode(&s, true).unwrap();
        let d = begin_startup(&s, false).unwrap();
        assert!(d.forced_by_user && d.mode == StartMode::SafeMode);
        request_safe_mode(&s, false).unwrap();
        mark_healthy(&s).unwrap();
        assert_eq!(begin_startup(&s, false).unwrap().mode, StartMode::Normal);
    }
}
