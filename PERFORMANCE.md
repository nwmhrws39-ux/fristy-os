# Performance

## Design
- One process (Tauri/Rust) + one WebView2 per visible surface. Hidden surfaces (Start, panels, switcher) are created on demand.
- Release build: `opt-level=s`, LTO, single codegen unit, stripped. Main exe ≈ 9 MB, watchdog ≈ 0.3 MB, installer ≈ 4.5 MB (cross build).
- **Gaming policy** (`gaming.rs`, evaluated once a second from real signals): in exclusive fullscreen or listed games → live wallpaper paused (0 fps), animations off, widgets hidden, metrics polling 5 s, background work suspended. On battery: wallpaper 30 fps; low battery/low-power: 15 fps, animations off, 3 s polling. Locked: everything paused.
- Window list polling 500 ms (2 s while gaming) and only while the taskbar/dock/switcher is running; events are sent only when something changed.
- Native taskbar effect re-apply costs one `SetWindowCompositionAttribute` call per taskbar per second; region re-applied only if Explorer changed it.

## Measuring (real numbers only)
Studio → Performance shows FRISTY's own CPU % and working set from `GetProcessTimes` / `GetProcessMemoryInfo` (main process). WebView2 helper processes are separate; view them in Task Manager under *FRISTY OS*.

## Measured results
No measurements yet — FRISTY has not been run on Windows in this development environment. Record them in TEST_RESULTS.md (idle, 3 surfaces, live wallpaper, during a fullscreen game).
