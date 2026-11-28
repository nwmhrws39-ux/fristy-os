# Theme engine

`fristy-core/src/theme.rs` — a `Theme` (schema v1) contains `palette`, `typography`, `motion`, pack references (`icon_pack`, `cursor_pack`, `sound_pack`, `wallpaper` as `fristy://` ids), `taskbar`, `start_menu`, `dock`, `island`, `widgets[]` and `native` (Windows settings, each `null` = leave unchanged).

## Validation
- `Theme::sanitize()` clamps every number to a documented range (e.g. taskbar height 24–96, blur 0–64), strips control characters, truncates text, removes unsafe resource references (only `fristy://` ids inside the FRISTY library), replaces unsafe font-family strings, de-duplicates ids/sections, limits widgets (64) and widget settings (16 KB).
- `Theme::from_untrusted_json` additionally rejects files >512 KB, invalid colours (`#RRGGBB[AA]` only) and unknown enum values.
- `Theme::lint()` warns about poor text contrast (<4.5:1, WCAG AA).
- `apply_patch()` (RFC 7386 merge patch) is used by the UI and the AI Designer, always followed by `sanitize`.

## From theme to Windows
`plan::plan()` turns a theme into an ordered list of operations (registry writes on the allowlist, AppBar/auto-hide, wallpaper, taskbar composition/region, start/stop FRISTY surfaces) plus *skipped* items with human-readable reasons. `apply::apply()` executes it transactionally.

## Built-in themes (original assets)
FRISTY Purple · Cyberpunk · AMOLED Black · Minimal White · Glass · Neon Blue · Gaming · Retro Windows · macOS Inspired · Futuristic · Transparent · Midnight · Clean Professional · RGB Gaming · Custom User Theme. Each ships an original generated wallpaper (`src-tauri/resources/wallpapers`). Tests assert all 15 are valid and readable.

## Sharing
Export → `<id>.fristy-theme.json`. Import validates and sanitizes; corrections are listed. Themes can also be distributed as signed `theme` packages in the FRISTY Store.

## Automatic switching
Settings → `auto_theme`: follow Windows light/dark mode, or a schedule (light-from / dark-from times), choosing any built-in or saved theme for each.
