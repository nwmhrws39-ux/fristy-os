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

## Run on Windows (GitHub Actions, run 46190346783, 2026-11-28)
Machine: GitHub-hosted runner `windows-2025` — **Windows Server 2025, build 26100** (same code base as Windows 11 24H2), MSVC toolchain, non-interactive session. This is the first execution of FRISTY's Windows code.

| Check | Result |
|---|---|
| Full MSVC build (core, fristy-win, watchdog, app) | ✅ |
| `cargo test -p fristy-core` | ✅ 87/87 |
| `cargo test -p fristy-win` (read-only Windows integration: version/capabilities, HKCU read, allowlist refuses unsafe write, monitors + metrics, window enumeration) | ✅ 5/5 |
| Frontend tests on Windows | ✅ 25/25 |
| NSIS installer with embedded offline WebView2 runtime | ✅ built (≈300 MB) |
| `FristyOS.exe --self-test` | ✅ 0 failures — Windows detected (26100), Explorer taskbar found & visible, HKCU read, allowlist refusal, monitors, windows, CPU/RAM/GPU metrics, Start button and clock located via UI Automation, wallpaper API, 170 Start apps |

**Run 46192896948 (end-to-end, changes then restores the real registry on the disposable VM):** applied a theme with a custom Windows-taskbar colour + acrylic + rounded corners → 20 operations executed, 8 original values captured; verified `ColorPrevalence=1`, `SystemUsesLightTheme=0`, `AccentPalette` contains the chosen colour, Windows taskbar still visible; *Restore Windows defaults* returned all six checked values to exactly their previous state. ✅

**Run 46195985105 (surface test on the CI desktop session):** fixed a deadlock that prevented FRISTY windows from being created (reported by the user on Windows 11 25H2). After the fix: applying a theme with the FRISTY taskbar → 19 operations, the `FRISTY Taskbar` window exists and is visible at the expected floating position (205,600)–(819,648) on the 1024×768 runner screen. ✅ Apply took 12.9 s on the cold CI VM (WebView2 first start) — to be measured on a real PC.

**Run 46252821722 (tray):** Windows' own hidden-icons panel opened through FRISTY with the Windows taskbar visible ✅ and with it hidden as when FRISTY's taskbar replaces it ✅ (panel `TopLevelWindowForOverflowXamlIsland` visible); left-click passed to a tray icon (Azure Arc) ✅; Windows taskbar restored ✅; clock overlay locator now finds the clock (`SystemTray.OmniButtonLeft`) ✅. Apply with FRISTY taskbar: 1.4–2.7 s.

Caveats: a server SKU in a CI session is not a Windows 11 desktop — visual results (taskbar effects, overlays, AppBars, hotkey, crash recovery) still need the manual plan on a real PC. The clock element found by UI Automation was 32 px wide, which may be a tray icon rather than the clock on client builds (BUGS #13).

## Not yet tested on a Windows 11 desktop (must be run on a Windows 11 PC)
- `cargo test -p fristy-win --target x86_64-pc-windows-msvc` (read-only integration tests)
- `FristyOS.exe --self-test`
- Installer install/uninstall, WebView2 present, watchdog started
- Every item in `docs/MANUAL_TEST_PLAN.md` (Windows taskbar effects on 21H2/22H2/23H2/24H2, overlays, AppBar, emergency hotkey, crash recovery, restore defaults, phone pairing, live wallpaper, games)

| Date | Windows build | Tester | Self-test | Manual plan | Notes |
|---|---|---|---|---|---|
| | | | | | |
