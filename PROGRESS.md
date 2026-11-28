# Progress log
- Core crate: theme engine, presets, capabilities, planner/allowlist, transactional apply, backup store — 35 tests.
- AI designer, store packages, context menu, profiles, gaming, wallpapers, notifications, integrations, metrics, recovery — 69 tests.
- fristy-win Win32/Shell/DWM/WinRT layer — type-checked for Windows.
- Watchdog; Tauri backend (commands, surfaces/AppBars, runtime, CLI, store/updates).
- User request: phone-based updates → remote protocol (QR pairing, key never on network), LAN server, mobile page.
- React Studio (23 pages) + all surfaces; 23 UI tests; screenshots verified.
- User request: Windows-only focus → removed Windows 10 paths; cross-compilation only.
- User request: change the real Windows taskbar → composition effects, region shapes, Start/clock overlays, live preview on real taskbar, Apply/Reset, auto theme — 87 core tests, 25 UI tests.
- NSIS installer cross-built (EN/HE), WebView2Loader fix, self-test, Windows scripts, CI, documentation.
