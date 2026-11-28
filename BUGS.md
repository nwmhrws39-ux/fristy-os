# Known issues & limitations

| # | Area | Description | Status |
|---|---|---|---|
| 1 | Testing | Windows-specific code has only been type-checked and cross-compiled, never executed. Expect issues on first run. | open — run self-test & manual plan |
| 2 | Windows taskbar 22H2+ | Composition effects may be partly hidden by Explorer's XAML background; full control would need injection (not allowed). | by design |
| 3 | Windows taskbar shape | `SetWindowRgn` corners are not anti-aliased; maximised windows still respect the full taskbar height when floating. | by design |
| 4 | Overlays | Start/clock overlays need UI Automation to find the elements; identifiers can change between builds (fallback: overlay not shown, notification). Overlay backgrounds are near-opaque to hide the Windows element. | open |
| 5 | Installer | Not code-signed → SmartScreen warning. Cross build uses WebView2 download-if-missing (Windows 11 ships WebView2); official Windows build embeds the offline runtime. | open |
| 6 | Phone page | Served over HTTP on the LAN (authenticated/integrity-protected, not encrypted). | open |
| 7 | Cursor size | Some builds apply `CursorBaseSize` only after sign-out. | open |
| 8 | Click visualiser / cursor highlight | Not implemented (needs a global mouse hook). | open |
| 9 | Store | No public store server exists yet; catalog/updates need a configured host and trusted key. | open |
| 10 | Weather widget | Needs a store widget package with network permission. | open |
| 11 | Notification center | Only FRISTY/ecosystem/phone notifications (other apps need MSIX packaging). | by Windows design |
| 12 | Frontend bundle | 516 KB JS in one chunk (warning) — could be split per surface. | open |
| 13 | Clock overlay | On the CI runner the UI Automation clock match was 32 px wide — may be a tray icon on some builds; verify on Windows 11 and refine the locator. | open |
| 14 | Installer size | Official installer embeds the offline WebView2 runtime (~300 MB) to include all dependencies; a small variant (WebView2 already in Windows 11) is ~5 MB. | by request |
