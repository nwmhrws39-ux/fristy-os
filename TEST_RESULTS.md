# Test results

Environment of record: Linux container (cross-compilation to `x86_64-pc-windows-gnu`). **No Windows machine was available, so nothing below "Not yet tested on Windows" has been executed on Windows.**

## Automated — passed
| Suite | Count | Command | Result |
|---|---|---|---|
| fristy-core unit tests (theme validation, presets, capability matrix per build, planner + registry allowlist, transactional apply/rollback, restore defaults returns exact original registry state, backup store, undo/redo, recovery/safe-mode escalation, AI interpreter EN/HE + LLM output validation, store package signing/integrity/path safety, signed catalog, context-menu validation, profiles & rules, gaming policy, wallpaper scheduling + CSP, notifications/DND, local API HMAC, phone pairing/HMAC/replay/scopes/rate-limit, surface layout per edge/DPI, Windows-taskbar option mapping per build) | 87 | `cargo test -p fristy-core` | ✅ all pass |
| Frontend (taskbar grouping, every edge renders, widgets show "Unavailable" for missing metrics and never a number, theme helpers, preset contrast, Studio navigation + Windows changes refused in preview mode, overlays, taskbar support badges) | 21 | `npm test` | ✅ all pass |
| Phone page crypto (SHA-256 NIST vectors, HMAC RFC 4231, pairing UI) | 4 | `npm test` | ✅ all pass |
| Windows type-check of all Win32/WinRT code | — | `cargo check --target x86_64-pc-windows-gnu` | ✅ no errors, no warnings |
| Cross-built binaries | — | `scripts/build-installer-cross.sh` | ✅ `FristyOS.exe`, `FristyWatchdog.exe` (PE32+ x64 GUI), NSIS installer produced; contents verified with 7-Zip |
| UI screenshots in a browser (preview mode) | — | Playwright | ✅ no console errors |

## Not yet tested on Windows (must be run on a Windows 11 PC)
- `cargo test -p fristy-win --target x86_64-pc-windows-msvc` (read-only integration tests)
- `FristyOS.exe --self-test`
- Installer install/uninstall, WebView2 present, watchdog started
- Every item in `docs/MANUAL_TEST_PLAN.md` (Windows taskbar effects on 21H2/22H2/23H2/24H2, overlays, AppBar, emergency hotkey, crash recovery, restore defaults, phone pairing, live wallpaper, games)

| Date | Windows build | Tester | Self-test | Manual plan | Notes |
|---|---|---|---|---|---|
| | | | | | |
