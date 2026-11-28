# Architecture

```
┌────────────────────── FristyOS.exe (Tauri 2, one process) ──────────────────────┐
│  WebView2 windows (React + TS + Tailwind + Framer Motion), one per surface:       │
│  studio · taskbar-N · start · dock · island · widget-<id> · quick · notifications │
│  switcher · wallpaper · startbtn (overlay) · clockov (overlay)                    │
│                     │  invoke() / events (Tauri IPC, capability-restricted)        │
│  src-tauri: commands · surfaces (window placement, AppBars) · runtime loops        │
│            store/updates · remote_server (phone) · cli (context-menu actions)      │
│                     │                                                              │
│  fristy-core (pure Rust, unit-tested)      fristy-win (Win32/Shell/DWM/WinRT/UIA)  │
│  theme · presets · capability · plan       registry(allowlist) · taskbar(AppBar,   │
│  apply(transactional) · backup(SQLite)     composition, region) · windows_list ·   │
│  native_taskbar · layout · ai · package    dwm · wallpaper · metrics(PDH/DXGI) ·   │
│  catalog · remote · profiles · gaming      media(SMTC) · audio · apps(AppsFolder)  │
│  wallpaper · notifications · metrics ...   uia · dialog · hotkey · ecosystem       │
└───────────────────────────────────────────────────────────────────────────────────┘
FristyWatchdog.exe — separate tiny process: emergency hotkey, crash/hang detection
(heartbeat written from the UI thread), restores the Windows desktop.
```

## Data flow for a change
1. UI edits a *draft* `Theme` (live preview renders the same React components the real surfaces use).
2. `preview_theme` → `Theme::sanitize` (clamps/strips unsafe values) → `plan::plan(theme, capabilities, options)` → list of `Op`s + skipped items with reasons.
3. User reviews, clicks Apply → `apply::apply`: capture **original values** (write-once) → automatic snapshot → execute ops with an undo journal → on any failure, roll back every executed op → push to undo history.
4. Every registry write passes `plan::is_allowed_write` twice (planner and `fristy-win::registry`).

## Windows taskbar customization pipeline
`native_taskbar::derive(TaskbarConfig, build)` → effect (composition accent policy), shape (window region), overlays (Start/clock, placed with UI Automation), legacy size (21H2) + list of options needing the FRISTY taskbar. The runtime re-applies effect/shape when Explorer resets them and moves overlays when the taskbar moves.

## Storage
`%LOCALAPPDATA%\FRISTY\fristy.db` (SQLite): originals, snapshots, history, settings, profiles, user themes. `library\` holds packages and wallpapers. `heartbeat`, `clean-exit`, `emergency.flag`, `watchdog.log`, `self-test.txt`.

## Crates
| crate | target | tests |
|---|---|---|
| `fristy-core` | any (logic only) | 87 unit tests |
| `fristy-win` | Windows only (`compile_error!` elsewhere) | read-only integration tests in `tests/` (run on Windows) |
| `fristy-watchdog` | Windows | — |
| `apps/desktop/src-tauri` (`FristyOS.exe`) | Windows | — |
| `apps/desktop` (frontend) | WebView2 | 25 vitest tests |
