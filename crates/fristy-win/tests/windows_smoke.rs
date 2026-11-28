//! Read-only integration tests that must run ON Windows 11
//! (`cargo test -p fristy-win --target x86_64-pc-windows-msvc`).
//! They never change any setting.

#[test]
fn detects_windows_11_and_capabilities() {
    let v = fristy_win::version::windows_version();
    assert!(v.build > 0, "build number read from registry");
    assert!(!fristy_win::version::capabilities().entries.is_empty());
}

#[test]
fn registry_reads_hkcu() {
    fristy_win::registry::read_hkcu(fristy_core::plan::PERSONALIZE, "AppsUseLightTheme").unwrap();
}

#[test]
fn registry_refuses_non_allowlisted_write() {
    let r = fristy_win::registry::write_hkcu(r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA", &fristy_core::plan::RegData::Dword(0));
    assert!(matches!(r, Err(fristy_core::platform::PlatformError::NotAllowed(_))));
}

#[test]
fn monitors_and_metrics() {
    assert!(!fristy_win::windows_list::monitors().is_empty());
    let mut s = fristy_win::metrics::Sampler::new();
    let _ = s.sample();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let m = s.sample();
    assert!(m.ram_total_bytes.unwrap_or(0) > 0);
    assert!(m.uptime_secs.is_some());
}

#[test]
fn windows_enumeration_does_not_panic() {
    let _ = fristy_win::windows_list::list_windows();
}
