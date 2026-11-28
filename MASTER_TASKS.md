# Master task list
Legend: ✅ implemented & automated-tested · 🟡 implemented, compiled, **not yet run on Windows** · ⛔ blocked by Windows (alternative provided) · ⬜ not started

| # | Area | Status |
|---|---|---|
| 1 | Safe architecture: allowlist, originals, transactional apply, rollback, snapshots, undo/redo | ✅ logic / 🟡 Windows calls |
| 2 | Taskbar designer (live preview, all visual options) | ✅ UI / 🟡 |
| 2a | Real Windows taskbar: transparency, opacity, colour, blur, acrylic | 🟡 (partial on 22H2+) |
| 2b | Real Windows taskbar: rounded, floating, width | 🟡 |
| 2c | Real Windows taskbar: height/icon size | 🟡 21H2 / ⛔ 22H2+ → FRISTY taskbar |
| 2d | Gradient, spacing, indicators, top/side | ⛔ → FRISTY taskbar |
| 2e | Custom Start button & clock on Windows taskbar | 🟡 overlays |
| 2f | Live preview on the real taskbar, Apply, Reset | 🟡 |
| 2g | Automatic theme switching | 🟡 |
| 3 | Independent FRISTY taskbar (AppBar, grouping, pins, previews*, context menu, multi-monitor) | 🟡 (*thumbnail command present, hover UI not wired) |
| 4 | Start menu (5 layouts, search, categories, recent, folders, power, profile, sys info, AI search, FRISTY apps, reorder) | 🟡 |
| 5 | Desktop studio (widgets placement, snapping, auto-arrange) | ✅ UI / 🟡 |
| 5a | Explorer desktop icon size/spacing | ⛔ not modified |
| 6 | Dynamic Island | 🟡 (downloads/recording/Claude Code need providers) |
| 7 | Dock | 🟡 |
| 8 | Widgets (25) | 🟡 |
| 9 | Live wallpapers, playlists logic, pause in games | 🟡 (playlist UI minimal) |
| 10 | Window snapping, topmost, switcher, layouts | 🟡 |
| 11 | Notification center, DND | 🟡 (FRISTY sources only) |
| 12 | Quick settings | 🟡 |
| 13 | Cursors (schemes/size/trails) | 🟡 · click visualiser ⬜ |
| 14 | Sounds | 🟡 |
| 15 | Context menu | 🟡 |
| 16 | Theme studio + import/export | ✅ |
| 17 | 15 built-in themes + original wallpapers | ✅ |
| 18 | Profiles + rules | 🟡 |
| 19 | Store (signed packages/catalog, versions, rollback, permissions) | ✅ logic / 🟡 · server ⬜ · reviews ⬜ |
| 20 | Ecosystem integration | 🟡 |
| 21 | AI designer | ✅ |
| 22 | Backup & recovery, watchdog, hotkey, safe mode, uninstall cleanup | ✅ logic / 🟡 |
| 23 | Gaming performance policy, resource dashboard | ✅ logic / 🟡 |
| 24 | Windows compatibility detection | ✅ |
| 25 | Privacy & security; EN/HE legal drafts | ✅ drafts (legal review needed) |
| 26 | Phone updates (QR pairing, signed requests) | ✅ logic / 🟡 |
| 27 | Installer (NSIS, EN/HE), build & test scripts, CI | 🟡 cross-built; Windows build untested |
