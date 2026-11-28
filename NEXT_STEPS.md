# Next steps (priority order)
1. **Run on Windows 11**: `scripts/test-windows.ps1`, `cargo test -p fristy-win`, manual plan; fix issues; fill TEST_RESULTS.md (21H2, 23H2, 24H2; single + multi-monitor; 100/150 % DPI).
2. Code-signing certificate; sign `FristyOS.exe`, watchdog and installer (`bundle.windows.signCommand`).
3. CI: add `cargo audit`, `npm audit`, `cargo clippy`, license report generation.
4. Release server for the FRISTY Store + signing key ceremony (`fristy-pack` CLI to build/sign packages and catalogs).
5. Windows taskbar: per-build tuning of overlay locators; measure flicker of re-apply loop; optional anti-aliased corner mask overlay.
6. Click visualiser & cursor highlight (low-level mouse hook in watchdog-like helper).
7. MSIX packaging option (enables notification listener and top-level Windows 11 context menu).
8. Split frontend bundle per surface to reduce memory per WebView.
9. HTTPS for the phone page (self-signed cert pinned via QR fingerprint).
10. Legal review of EN/HE drafts.
