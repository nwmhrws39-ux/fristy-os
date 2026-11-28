# FRISTY OS — Security Policy (DRAFT)

> **Draft. Must be reviewed before public distribution.**

## Design principles
- **Least privilege:** FRISTY OS runs as a normal user, never requests administrator rights, and writes only to the current user's registry hive (`HKCU`) and `%LOCALAPPDATA%\FRISTY`.
- **Allowlisted changes:** every registry write is checked against a fixed allowlist of appearance settings; all others are refused in code.
- **No code injection:** FRISTY never injects code into, hooks, or patches other processes, including Explorer.
- **Reversibility:** original values are recorded before the first change; an independent watchdog process restores the desktop if FRISTY crashes or freezes.
- **Signed content:** store catalogs and packages must be Ed25519-signed by a publisher key you trust; downloads must match the catalog hash; executables are never run automatically.
- **Sandboxed content:** HTML/WebGL wallpapers and widgets run in sandboxed frames with a strict Content Security Policy and no access to FRISTY's IPC.
- **Authenticated IPC:** local APIs between FRISTY apps bind to 127.0.0.1 and require HMAC-SHA256 signatures with a 30-second replay window.
- **Phone updates:** off by default; LAN-only; per-device keys derived from a QR-code secret that never crosses the network; nonce + timestamp replay protection; scopes (view/update); rate limiting; full audit log; revocable.
- **AI:** AI output is parsed as data against a schema; it cannot produce commands.

## Supported versions
Only the latest released version receives security fixes.

## Reporting a vulnerability
See VULNERABILITY_DISCLOSURE.
