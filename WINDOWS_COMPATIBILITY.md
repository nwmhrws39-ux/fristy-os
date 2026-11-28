# Windows compatibility

**Supported:** Windows 11 64-bit, build 22000 (21H2) and later. Earlier Windows and 32-bit are refused at startup without changing anything. FRISTY detects the build from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion` (read-only) and selects compatible implementations (`fristy-core/src/capability.rs`, `native_taskbar.rs`). The live table is in Studio → Compatibility.

Legend: **Native** = documented Windows API/setting · **Unofficial** = undocumented but non-invasive, opt-in, reversible · **FRISTY** = independent FRISTY window · **No** = not possible without modifying Windows/injecting code.

## Windows taskbar (the real one)
| Option | 21H2 (22000) | 22H2+ (22621, 22631, 26100) | Mechanism |
|---|---|---|---|
| Alignment left/centre | Native | Native | `TaskbarAl` (HKCU) + `WM_SETTINGCHANGE` — immediate |
| Auto-hide | Native | Native | `SHAppBarMessage(ABM_SETSTATE)` — immediate |
| Accent colour on taskbar | Native | Native | `ColorPrevalence` (needs dark Windows mode) |
| Full transparency, opacity, tint colour | Unofficial | Unofficial, **partial** | `SetWindowCompositionAttribute` from FRISTY's process. On 22H2+ Explorer's XAML background can cover parts of it |
| Blur, acrylic/glass | Unofficial | Unofficial, **partial** | same |
| Gradient | first colour only | first colour only | → FRISTY taskbar for real gradients |
| Rounded corners | Unofficial | Unofficial | `SetWindowRgn` (clipped, not anti-aliased) |
| Floating / narrower width | Unofficial | Unofficial | `SetWindowRgn` inset; maximised windows still stop at full taskbar height |
| Height / icon size | Native (small/medium/large, after Explorer restart) | **No** → FRISTY taskbar | `TaskbarSi`; removed by Microsoft in 22H2 |
| Icon spacing, running indicators | No → FRISTY taskbar | No → FRISTY taskbar | drawn inside Explorer |
| Top / side position | No → FRISTY taskbar | No → FRISTY taskbar | Windows 11 cannot move its taskbar |
| Custom Start button | FRISTY overlay | FRISTY overlay | topmost FRISTY window over the button, located with UI Automation |
| Custom clock | FRISTY overlay | FRISTY overlay | same |

All of these apply immediately without restarting the PC, except taskbar size on 21H2 (Explorer restart, offered as a button). Explorer resets composition/regions on some events; FRISTY re-applies them every second while enabled. Every one is removed by **Reset taskbar**, **Ctrl+Alt+Shift+F12**, the watchdog, *Restore Windows defaults* and uninstall.

**Why not more?** Tools that fully restyle the 22H2+ taskbar (e.g. ExplorerPatcher, Windhawk, TranslucentTB's XAML helper) inject code into Explorer or patch it. FRISTY's specification forbids that, so FRISTY uses its own taskbar or overlays instead and says so in the UI.

## Other features
| Feature | Support |
|---|---|
| Dark mode, accent colour, transparency, title-bar accent | Native (HKCU Personalize/DWM) |
| Static wallpaper per monitor | Native (`IDesktopWallpaper`) |
| Live wallpaper behind icons | Unofficial (Progman `0x052C` / WorkerW; 24H2 child-WorkerW handled); fallback bottom-most window |
| Mica/Acrylic on FRISTY windows | Native on 22621+ (`DWMWA_SYSTEMBACKDROP_TYPE`); CSS fallback on 21H2 |
| FRISTY taskbar on any edge | Native AppBar (`SHAppBarMessage`) |
| Hide Windows taskbar | Unofficial (`ShowWindow`), opt-in, auto-restored |
| Window list, previews, snapping, always-on-top | Native (`EnumWindows`, `DwmRegisterThumbnail`, `SetWindowPos`) |
| Fullscreen/game detection | Native (`SHQueryUserNotificationState`) |
| Media info/controls (incl. Spotify) | Native (WinRT SMTC) |
| Volume, mic mute, output name | Native (Core Audio) |
| Wi-Fi / Bluetooth toggles | Native (WinRT Radios; Windows may ask for permission) |
| Power plans, lock/sleep/sign-out/restart/shutdown | Native (no forced shutdown) |
| Brightness, night light, focus | No public API for all panels → opens the Windows Settings page |
| Cursor schemes & size, pointer trails | Native (HKCU Cursors + `SPI_SETCURSORS`); size may need sign-out on some builds |
| Event sounds | Native (HKCU AppEvents) |
| Context menu entries | Native classic menu ("Show more options"); top-level Win11 menu needs a packaged shell extension → No |
| Other apps' notifications | No for unpackaged apps (needs MSIX + user consent) |
| Temperatures, FPS | No general API → shown only from a provider (FRISTY PC CHECK / Launcher); otherwise "Unavailable" |
| GPU %, VRAM | Native (PDH GPU counters, DXGI) where the driver reports them |
| Virtual desktops | Query only (public `IVirtualDesktopManager`); no public switching API |
| Desktop icon size/spacing | Not changed (undocumented Explorer state) |
| Other apps' title bars | No (would require injection) |

## Never done
Replacing/patching system files · removing Explorer · disabling Defender, Windows Update or UAC · driver-signature bypass · boot changes · HKLM writes · administrator elevation · code injection.
