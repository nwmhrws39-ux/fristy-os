//! FRISTY Watchdog
//!
//! Started by FristyOS.exe with `--pid <pid> --dir <data dir>`. It:
//! 1. owns the emergency hotkey (Ctrl+Alt+Shift+F12) so it works even when
//!    the main UI is frozen or crashed;
//! 2. watches the main process and its heartbeat file;
//! 3. if FRISTY exits without writing `clean-exit`, or the heartbeat goes
//!    stale, restores a working desktop: shows the native taskbar on every
//!    monitor and starts Explorer if its shell is missing.
//!
//! It never modifies settings itself beyond showing the native taskbar,
//! so it is always safe to run.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use fristy_core::recovery::HEARTBEAT_TIMEOUT_SECS;
use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};

fn log(dir: &PathBuf, msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("watchdog.log")) {
        let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {msg}");
    }
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn heartbeat_age(p: &PathBuf) -> Option<Duration> {
    std::fs::metadata(p).ok()?.modified().ok()?.elapsed().ok()
}

fn main() {
    let Some(pid) = arg("--pid").and_then(|p| p.parse::<u32>().ok()) else { return };
    let dir = arg("--dir").map(PathBuf::from).unwrap_or_else(fristy_win::platform::fristy_data_dir);
    let hb = dir.join("heartbeat");
    let clean = dir.join("clean-exit");
    let emergency_flag = dir.join("emergency.flag");
    let _ = std::fs::remove_file(&clean);
    log(&dir, &format!("watching pid {pid}"));

    let pressed = Arc::new(AtomicBool::new(false));
    {
        let pressed = pressed.clone();
        fristy_win::hotkey::spawn_emergency_listener(move || {
            fristy_win::platform::emergency_show_desktop();
            pressed.store(true, Ordering::SeqCst);
        });
    }

    let proc = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) };
    let Ok(proc) = proc else {
        log(&dir, "cannot open main process; restoring desktop and exiting");
        fristy_win::platform::emergency_show_desktop();
        return;
    };

    let mut restored_for_hang = false;
    let mut emergency_since: Option<SystemTime> = None;
    loop {
        let exited = unsafe { WaitForSingleObject(proc, 1000) } != WAIT_TIMEOUT;
        if exited {
            if clean.exists() {
                log(&dir, "main process exited cleanly");
            } else {
                log(&dir, "main process ended unexpectedly — restoring Windows desktop");
                fristy_win::platform::emergency_show_desktop();
            }
            break;
        }
        // Hung UI: heartbeat stale while process still alive.
        match heartbeat_age(&hb) {
            Some(age) if age > Duration::from_secs(HEARTBEAT_TIMEOUT_SECS) => {
                if !restored_for_hang {
                    log(&dir, &format!("heartbeat stale ({}s) — showing Windows taskbar", age.as_secs()));
                    fristy_win::platform::emergency_show_desktop();
                    restored_for_hang = true;
                }
            }
            Some(_) => restored_for_hang = false,
            None => {}
        }
        // Emergency hotkey: tell FRISTY to stop all surfaces; if it does not
        // acknowledge (delete the flag) within 3 s, end FRISTY's own process.
        if pressed.swap(false, Ordering::SeqCst) {
            log(&dir, "emergency hotkey pressed");
            let _ = std::fs::write(&emergency_flag, b"1");
            emergency_since = Some(SystemTime::now());
        }
        if let Some(t) = emergency_since {
            if !emergency_flag.exists() {
                emergency_since = None;
            } else if t.elapsed().unwrap_or_default() > Duration::from_secs(3) {
                log(&dir, "FRISTY did not acknowledge emergency restore — terminating FRISTY OS process");
                unsafe {
                    let _ = TerminateProcess(proc, 0xE11);
                }
                fristy_win::platform::emergency_show_desktop();
                let _ = std::fs::remove_file(&emergency_flag);
                emergency_since = None;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(proc);
    }
}
