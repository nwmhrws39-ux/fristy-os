# Backup & recovery

| Layer | What it does |
|---|---|
| **Original values** | Before FRISTY first changes any Windows value, the existing value (or "did not exist") is stored once in `original_values`. Never overwritten until a full restore. |
| **Automatic snapshot** | Every apply saves the previous theme + current native state (50 most recent kept). Manual snapshots are kept until deleted. |
| **Transactional apply** | Each step is journaled; if any step fails, all executed steps are undone in reverse order. |
| **Undo / redo** | Linear history of applied themes (200 entries). |
| **Restore one setting** | Studio → Recovery → Original Windows values → Restore. |
| **Restore Windows defaults** | Shows the Windows taskbar, removes taskbar effect/shape/overlays, stops all FRISTY surfaces, writes back every original value (deleting values that did not exist), restores auto-hide and wallpapers, removes FRISTY context-menu entries, resets pointer trails. |
| **Reset taskbar** | Taskbar page button: only the Windows taskbar (effect, shape, overlays, alignment, auto-hide, size). |
| **Emergency hotkey** | **Ctrl+Alt+Shift+F12** (owned by the watchdog, so it works when the UI is frozen): closes all FRISTY surfaces, restores the taskbar's visibility and look. If FRISTY doesn't acknowledge within 3 s, the watchdog ends FRISTY's own process. |
| **Watchdog** | `FristyWatchdog.exe` watches the main process and a heartbeat written from the UI thread every 2 s. Crash or >10 s hang → desktop restored (and Explorer started if it is not running). |
| **Safe mode** | 3 starts in a row that never reached 30 s of healthy running → safe mode (no surfaces). 5 → Windows defaults restored automatically. Also `--safe-mode` or tray menu. |
| **CLI** | `FristyOS.exe --emergency-restore` · `--restore-defaults` · `--safe-mode` · `--self-test` |
| **Uninstall** | NSIS pre-uninstall hook runs `--uninstall-cleanup` (full restore + context menu + autostart removal) before files are deleted. |

Everything FRISTY changes is per-user (HKCU) or a window property of Explorer's taskbar that disappears when Explorer restarts. Signing out and back in, or restarting Explorer, always returns the Windows taskbar to Windows' own look.
