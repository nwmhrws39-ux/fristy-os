# FRISTY OS

**Desktop customization suite for Windows 11 (64-bit).** FRISTY OS is not an operating system: it runs on top of Windows and customizes the taskbar, Start menu, desktop, widgets, wallpapers, sounds and cursors through supported, reversible mechanisms, while keeping Explorer, your apps, games and Windows security intact.

> **Status: pre-release (0.1.0).** All code compiles for Windows x64 and the platform-independent logic and UI are covered by automated tests. **Windows-specific behaviour has not yet been run on a real Windows machine** — see [TEST_RESULTS.md](TEST_RESULTS.md) and run `scripts/test-windows.ps1` on your PC.

## Highlights
- **Customizes the real Windows 11 taskbar** wherever the build allows: transparency, opacity, tint colour, blur, acrylic/glass, rounded corners, floating/narrow shape, alignment, auto-hide, custom Start button and clock (FRISTY overlays). Live preview *on the real taskbar*, Apply and Reset buttons. Options Windows can't do natively (gradients, top/side position, height on 22H2+, icon spacing) are offered through the independent **FRISTY taskbar** and clearly labelled.
- Independent **FRISTY taskbar** (AppBar on any edge, multi-monitor, grouping, pinning, drag-reorder, context menus), **Start menu** (5 layouts, search, categories, recent files, power), **Dock** with magnification, **Dynamic Island**, **25 desktop widgets** (honest metrics only — never fabricated), **live wallpapers** (paused in games), **notification center**, **quick settings**, **window switcher & snapping**.
- **Theme Studio** with 15 original built-in themes, import/export, **AI Designer** (offline, English & Hebrew; produces validated themes, never commands), **workspace profiles** with approved automation rules, **automatic light/dark theme switching**.
- **FRISTY Store**: Ed25519-signed catalogs and packages, integrity checks, permission declarations, version history and rollback; executables are never run automatically.
- **Update from your phone**: pair by QR code, then view versions and start signed updates over the local network.
- **Safety first**: HKCU-only allowlisted changes, original values saved before the first change, transactional apply with rollback, undo/redo, snapshots, **emergency hotkey Ctrl+Alt+Shift+F12**, watchdog process that restores the desktop on crash/hang, automatic safe mode, clean uninstall that restores Windows defaults.

## Install
Run `FRISTY-OS_0.1.0_x64-setup.exe` (per-user install, no administrator rights). Windows SmartScreen will warn because the installer is not code-signed yet.

## Build
| Where | Command | Output |
|---|---|---|
| Windows 11 (official) | `powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1` | NSIS installer with offline WebView2 runtime |
| Linux (cross) | `scripts/build-installer-cross.sh` | NSIS installer (WebView2 download-if-missing) |
| CI | `.github/workflows/windows.yml` | installer artifact + self-test log |

## Test on your PC
```
powershell -ExecutionPolicy Bypass -File scripts\test-windows.ps1
```
Runs `FristyOS.exe --self-test` (read-only) and points to `docs/MANUAL_TEST_PLAN.md`.

## Recovery
- **Ctrl+Alt+Shift+F12** — close all FRISTY surfaces, restore the Windows taskbar's look and visibility (works even if FRISTY is frozen).
- `FristyOS.exe --emergency-restore`, `FristyOS.exe --restore-defaults`, `FristyOS.exe --safe-mode`.
- Studio → Recovery → *Restore Windows defaults*. See [RECOVERY.md](RECOVERY.md).

## Documentation
[ARCHITECTURE](ARCHITECTURE.md) · [WINDOWS_COMPATIBILITY](WINDOWS_COMPATIBILITY.md) · [THEME_ENGINE](THEME_ENGINE.md) · [RECOVERY](RECOVERY.md) · [SECURITY](SECURITY.md) · [PERFORMANCE](PERFORMANCE.md) · [TEST_RESULTS](TEST_RESULTS.md) · [CHANGELOG](CHANGELOG.md) · [BUGS](BUGS.md) · [NEXT_STEPS](NEXT_STEPS.md) · [MASTER_TASKS](MASTER_TASKS.md) · [PROGRESS](PROGRESS.md) · [Legal drafts](docs/legal) (EN/HE — require legal review)
