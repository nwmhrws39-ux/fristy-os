# Manual test plan (Windows 11)

Before starting: note your build (`winver`). Create a Windows restore point if you like (FRISTY doesn't need one — it changes only per-user settings).

## A. Install & start
1. Run the installer (per-user). ☐ No admin prompt. ☐ Installs to `%LOCALAPPDATA%\FRISTY OS`. ☐ `FristyWatchdog.exe` and (cross build) `WebView2Loader.dll` present.
2. Start FRISTY OS. ☐ Studio opens. ☐ Tray icon present. ☐ Dashboard shows real CPU/RAM. ☐ `FristyWatchdog.exe` running (Task Manager).
3. `FristyOS.exe --self-test` ☐ 0 failures (record report).

## B. Windows taskbar (real)
1. Taskbar page → Customize: *Windows taskbar* → turn on *Customize the Windows taskbar* → *Live preview on my taskbar*.
2. ☐ Make fully transparent. ☐ Opacity slider changes tint. ☐ Blur. ☐ Acrylic. ☐ Colour picker. Note on 22H2+ whether the effect is fully, partly or not visible.
3. ☐ Corner radius 16 → corners clipped. ☐ Floating on, margin 10, width 60 % → taskbar visually narrower and lifted. Icons still clickable.
4. ☐ Turn live preview off → returns to applied look. ☐ Apply now → persists; Start menu, hover, jump lists still work.
5. ☐ Alignment left/centre applies immediately. ☐ Auto-hide works.
6. ☐ Custom Start button → overlay covers Windows Start; click opens Start. ☐ Custom clock (seconds) → overlay covers clock; position follows when taskbar moves/auto-hides.
7. ☐ Reset taskbar → Windows look fully back. ☐ Sign out/in → original look.
8. 21H2 only: ☐ Height 36 → Restart Explorer → small taskbar.

## C. FRISTY taskbar & surfaces
☐ Each edge (top/bottom/left/right); maximised windows don't cover it. ☐ Multi-monitor. ☐ Click/minimise/restore, grouping, pin/unpin, drag reorder, context menu, badges. ☐ Hide Windows taskbar option, then quit FRISTY → Windows taskbar visible again. ☐ Start menu layouts, search apps/files, power buttons (confirm dialog). ☐ Dock magnification. ☐ Dynamic Island with music playing (Spotify). ☐ Widgets (values match Task Manager; "Unavailable" where Windows doesn't report). ☐ Quick settings toggles. ☐ Notification center.

## D. Recovery
1. ☐ Ctrl+Alt+Shift+F12 with FRISTY taskbar + effects active → everything restored within ~3 s.
2. ☐ Kill `FristyOS.exe` in Task Manager → watchdog restores the Windows taskbar within ~2 s.
3. ☐ Studio → Recovery → Restore Windows defaults → registry values and look identical to before installing (compare `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced /v TaskbarAl` etc.).
4. ☐ Undo / redo. ☐ Snapshot save/restore. ☐ `--safe-mode`.
5. ☐ Uninstall → Windows look restored, context-menu entries gone, autostart gone.

## E. Gaming & performance
☐ Fullscreen game → live wallpaper paused, widgets hidden (Performance page shows "gaming"). ☐ Record FRISTY CPU/RAM idle and with 3 surfaces.

## F. Phone updates
☐ Enable, pair by QR on the same Wi-Fi, firewall prompt → allow on private. ☐ Phone shows versions. ☐ Revoke → phone gets "unknown device".

Record results in TEST_RESULTS.md.
