# Security

See also the policy draft in `docs/legal/*/SECURITY_POLICY.md`.

| Area | Control | Where |
|---|---|---|
| Privilege | Runs as the user; per-user install; never elevates | `tauri.conf.json` (`installMode: currentUser`) |
| Registry | Fixed allowlist of HKCU values checked in planner **and** platform layer; context-menu keys limited to `FRISTY.*` verbs | `plan.rs`, `registry.rs`, `context_menu.rs` |
| Other processes | No injection, hooks or patching; Explorer is only sent window messages / composition / region calls from FRISTY's process | `taskbar.rs` |
| Store | Ed25519-signed catalog (anti-rollback timestamp) and packages; SHA-256 per file; path traversal/device-name/symlink checks; size limits; executables only in `fristy_app` packages and never auto-run | `package.rs`, `catalog.rs`, `store.rs` |
| Downloads | HTTPS only, configured host only, no redirects, size-limited, hash must match signed catalog | `store.rs` |
| Interactive content | HTML/WebGL wallpapers & widgets in `sandbox="allow-scripts"` frames (no same-origin) with a strict CSP; network only to declared hosts | `wallpaper.rs` |
| App CSP | `default-src 'self'`; IPC only; `freezePrototype` | `tauri.conf.json` |
| Local IPC | 127.0.0.1, HMAC-SHA256 over method/path/timestamp/body hash, 30 s window, constant-time compare | `integrations.rs` |
| Phone updates | Off by default; LAN/private addresses only; one-time 128-bit pairing code (burned on wrong guess, 5 min); device key derived from a QR-fragment secret that never crosses the network; per-request HMAC + nonce + ±30 s; view/update scopes; 20 updates/h rate limit; 10 failed auths/IP → 10 min block; audit log; revocation | `remote.rs`, `remote_server.rs`, `mobile/index.html` |
| AI | Output parsed as schema-validated data only; cannot set wallpaper/cursor/sound paths; no commands | `ai.rs` |
| Context menu | Commands generated from fixed action types; shells/interpreters denied; paths re-validated by FRISTY | `context_menu.rs`, `cli.rs` |
| Privacy | No telemetry/analytics code; data stays in `%LOCALAPPDATA%\FRISTY` | — |

**Dependency scanning:** run `cargo audit` and `npm audit` before releases (CI step recommended; not yet automated — see NEXT_STEPS). **Code signing:** installer and binaries are not signed yet; a certificate is required for distribution.

Known limitations: the phone page is served over plain HTTP on the LAN (integrity and authentication are protected by HMAC, but version lists are visible to someone sniffing the local network). See BUGS.md.
