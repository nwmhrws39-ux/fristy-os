// TypeScript mirror of the Rust models in fristy-core. Keep in sync with
// crates/fristy-core/src/theme.rs (verified by src/lib/types.test.ts against
// the generated builtin.json).

export type Material = "solid" | "transparent" | "blur" | "acrylic" | "mica" | "gradient";
export type Edge = "top" | "bottom" | "left" | "right";
export type Alignment = "left" | "center" | "right";
export type TaskbarStyle = "full_width" | "floating" | "segmented" | "compact";
export type HoverAnimation = "none" | "lift" | "scale" | "glow" | "bounce";
export type OpenAnimation = "none" | "pop" | "bounce" | "fade";
export type Indicator = "none" | "dot" | "line" | "pill";
export type StartLayout = "windows10" | "windows11" | "launcher" | "fullscreen" | "compact";
export type StartSection = "search" | "pinned" | "all_apps" | "recent" | "recent_files" | "folders" | "categories" | "profile" | "power" | "system_info" | "fristy_apps" | "ai_search";
export type IslandModule = "media" | "downloads" | "transfers" | "phone_battery" | "cpu" | "gpu" | "ram" | "fps" | "microphone" | "recording" | "timer" | "notifications" | "claude_code" | "remote_status";
export type WidgetKind =
  | "digital_clock" | "analog_clock" | "calendar" | "weather" | "cpu" | "gpu" | "ram" | "vram" | "temperatures" | "net_speed" | "net_usage"
  | "storage" | "battery" | "phone_battery" | "music" | "todo" | "notes" | "countdown" | "fps" | "uptime" | "recent_files" | "shortcuts"
  | "ai_assistant" | "antivirus_status" | "health_score";

export interface Gradient { from: string; to: string; angle: number }
export interface Surface {
  material: Material; background: string; gradient: Gradient; opacity: number; blur: number; corner_radius: number;
  border_color: string; border_width: number; shadow: number; glow: number; glow_color: string;
}
export interface ClockStyle { show_seconds: boolean; show_date: boolean; twenty_four_hour: boolean; color: string | null; font_size: number }
export interface TaskbarConfig {
  use_fristy_taskbar: boolean; edge: Edge; alignment: Alignment; style: TaskbarStyle; surface: Surface; height: number; width_percent: number;
  icon_size: number; icon_spacing: number; margin: number; auto_hide: boolean; hover_animation: HoverAnimation; open_animation: OpenAnimation;
  indicator: Indicator; indicator_color: string | null; show_badges: boolean; group_windows: boolean; show_labels: boolean;
  start_button_icon: string | null; clock: ClockStyle; show_tray: boolean; tray_icon_size: number; show_on_all_monitors: boolean;
}
export interface StartMenuConfig {
  enabled: boolean; layout: StartLayout; grid: boolean; columns: number; surface: Surface; background_image: string | null;
  sections: StartSection[]; folders: string[]; width: number; height: number;
}
export interface DockConfig { enabled: boolean; edge: Edge; surface: Surface; icon_size: number; magnification: number; spacing: number; auto_hide: boolean; show_running: boolean; show_on_all_monitors: boolean }
export interface IslandConfig { enabled: boolean; edge: Edge; offset_percent: number; surface: Surface; collapsed_width: number; expanded_width: number; modules: IslandModule[]; expand_on_hover: boolean }
export interface WidgetInstance { id: string; kind: WidgetKind; monitor: number; x: number; y: number; width: number; height: number; accent: string | null; surface: Surface | null; settings: Record<string, unknown> }
export interface Palette { primary: string; secondary: string; accent: string; background: string; foreground: string; dark_mode: boolean }
export interface Typography { family: string; base_size: number; weight: number }
export interface Motion { speed_percent: number; reduce_motion: boolean }
export interface NativeSettings {
  apps_dark_mode: boolean | null; system_dark_mode: boolean | null; transparency_effects: boolean | null; accent_color: string | null;
  accent_on_taskbar: boolean | null; accent_on_title_bars: boolean | null; taskbar_alignment: Alignment | null; taskbar_auto_hide: boolean | null;
  wallpaper: string | null; cursor_scheme: string | null; sound_scheme: string | null;
  taskbar_effect: { mode: "normal" | "clear" | "blur" | "acrylic" | "opaque"; color: string } | null;
}
export interface Theme {
  schema: number; id: string; name: string; author: string; description: string; palette: Palette; typography: Typography; motion: Motion;
  icon_pack: string | null; wallpaper: string | null; sound_pack: string | null; cursor_pack: string | null;
  taskbar: TaskbarConfig; start_menu: StartMenuConfig; dock: DockConfig; island: IslandConfig; widgets: WidgetInstance[]; native: NativeSettings;
}

export interface Issue { path: string; message: string }
export type Op =
  | { op: "set_registry"; key: string; name: string; data: { type: "dword" | "string" | "binary"; value: number | string | number[] } }
  | { op: "set_native_auto_hide"; enabled: boolean }
  | { op: "set_wallpaper"; resource: string }
  | { op: "reload_cursors" } | { op: "broadcast_color_change" } | { op: "broadcast_tray_settings" }
  | { op: "start_component"; component: string } | { op: "stop_component"; component: string }
  | { op: "hide_native_taskbar" } | { op: "show_native_taskbar" };
export interface ApplyPlan { ops: Op[]; skipped: { setting: string; reason: string }[]; notes: string[] }
export interface Validated { theme: Theme; issues: Issue[]; lint: Issue[]; plan: ApplyPlan }

export type Support = { kind: "native" } | { kind: "fristy_component" } | { kind: "unofficial"; note: string } | { kind: "unsupported"; reason: string };
export interface Capabilities { version: { major: number; minor: number; build: number; ubr: number }; is_64bit: boolean; entries: { feature: string; support: Support }[] }

export interface PlanOptions { allow_hide_native_taskbar: boolean; allow_live_wallpaper_layer: boolean; allow_native_taskbar_effect: boolean }
export interface AutoTheme { enabled: boolean; follow_windows: boolean; light_theme: string; dark_theme: string; light_at_min: number; dark_at_min: number }
export type OptionSupport =
  | { how: "native"; mechanism: string }
  | { how: "partial"; mechanism: string; caveat: string }
  | { how: "needs_explorer_restart"; mechanism: string }
  | { how: "alternative"; alternative: string; reason: string };
export interface NativeSupport { build: number; windows: string; options: [string, OptionSupport][] }
export interface GamingSettings { pause_wallpaper_in_fullscreen: boolean; pause_animations_in_fullscreen: boolean; hide_widgets_in_fullscreen: boolean; low_memory_mode: boolean; low_power_mode: boolean; battery_saver_threshold: number; game_exes: string[] }
export type MenuTarget = "files" | "folders" | "background";
export interface MenuAction { id: string; label: string; targets: MenuTarget[]; kind: { type: string; [k: string]: unknown }; icon: string | null; enabled: boolean }
export interface DndProfile { name: string; enabled: boolean; allow_apps: string[]; allow_priority_at_least: string | null; schedule: [number, number] | null }
export interface Rule { id: string; condition: { when: string; [k: string]: unknown }; profile_id: string; priority: number; approved: boolean }
export interface Settings {
  language: "en" | "he"; plan: PlanOptions; gaming: GamingSettings; autostart: boolean; store_host: string | null;
  trust: { publishers: Record<string, string> }; remote_port: number; context_menu: MenuAction[]; rules: Rule[]; active_profile: string | null;
  dnd: DndProfile[]; playlists: unknown[]; monitors: unknown[]; live_wallpaper: string | null; pointer_trails: number; click_visualizer: boolean;
  cursor_highlight: boolean; switcher_hotkey: boolean; pinned_apps: string[]; dock_apps: string[]; start_pins: string[]; auto_theme: AutoTheme; win_key_opens_fristy_start: boolean; ai_provider: "offline" | "fristy_ai"; analytics: boolean;
  last_catalog_generated_at: number;
}
export interface Boot {
  version: string; windows: string; caps: Capabilities; theme: Theme; settings: Settings; safe_mode: boolean;
  start: { mode: "normal" | "safe_mode" | "rolled_back"; consecutive_failed_starts: number; forced_by_user: boolean };
  can_undo: boolean; can_redo: boolean; emergency_hotkey: string;
}
export interface Metrics {
  timestamp_ms: number; cpu_percent: number | null; ram_used_bytes: number | null; ram_total_bytes: number | null; gpu_percent: number | null;
  vram_used_bytes: number | null; vram_total_bytes: number | null; uptime_secs: number | null; battery_percent: number | null; on_ac: boolean | null;
  net_rx_bytes_per_sec: number | null; net_tx_bytes_per_sec: number | null; disks: { mount: string; total_bytes: number; free_bytes: number }[];
  temperatures: { sensor: string; celsius: number; provider: string }[]; fps: number | null; phone_battery_percent: number | null;
  self_cpu_percent: number | null; self_ram_bytes: number | null;
}
export interface WindowInfo { hwnd: number; title: string; pid: number; exe_path: string | null; exe_name: string | null; minimized: boolean; maximized: boolean; foreground: boolean; topmost: boolean; monitor: number; flashing: boolean }
export interface MonitorInfo { handle: number; device: string; primary: boolean; bounds: [number, number, number, number]; work: [number, number, number, number]; dpi: number }
export interface AppEntry { id: string; name: string; launch: string }
export interface RecentFile { name: string; path: string; modified_ms: number }
export interface NowPlaying { app_id: string; title: string; artist: string; album: string; playing: boolean; position_secs: number | null; duration_secs: number | null; can_next: boolean; can_prev: boolean }
export interface Budget { gaming: boolean; wallpaper_running: boolean; wallpaper_fps: number; animations: boolean; widgets_visible: boolean; metrics_interval_ms: number; island_visible: boolean; suspend_background: boolean }
export interface NotificationItem { id: number; app_id: string; app_name: string; title: string; body: string; timestamp_ms: number; priority: "low" | "normal" | "high" | "critical"; read: boolean; source: string }
export interface Profile { id: string; name: string; icon: string; theme: Theme; pinned_apps: string[]; window_layout: { exe: string; monitor: number; x: number; y: number; w: number; h: number }[]; notifications: { do_not_disturb: boolean; allow_list: string[]; mute_sounds: boolean; show_banners: boolean }; sound_volume_percent: number; gaming_mode: boolean; fristy_integrations: string[] }
export interface QuickState {
  audio: { volume_percent: number | null; muted: boolean | null; mic_muted: boolean | null; output_device: string | null };
  radios: { kind: string; name: string; on: boolean }[] | null; power_plans: { guid: string; name: string; active: boolean }[];
  dark_mode: boolean | null; battery: number | null; gaming: boolean; dnd: boolean;
}
export interface InstalledPackage { id: string; version: string; kind: string; name: string; path: string; permissions: string[]; pending_user_install: string | null }
export interface CatalogEntry { id: string; name: string; kind: string; version: string; publisher: string; description: string; url: string; sha256: string; size: number; permissions: string[]; changelog: string; rating: number | null }
export interface Catalog { format: number; generated_at: number; signer_key: string; packages: CatalogEntry[] }
export interface AppStatus { id: string; name: string; description: string; installed: boolean; version: string | null; api: boolean; running: boolean | null }
export interface UpdateStatus { fristy_os_version: string; fristy_os_update: string | null; packages: { id: string; name: string; installed: string; latest: string | null; versions: string[] }[]; checked_at: number | null; busy: boolean; last_result: string | null }
export interface RemoteInfo { enabled: boolean; running: boolean; address: string | null; devices: { id: string; name: string; scopes: string[]; paired_at: number; last_seen: number | null }[]; audit: { at: number; device_name: string; action: string; outcome: string }[] }
export interface AiResult { proposal: { actions: unknown[]; explanation: string[] }; preview: Theme | null; plan: ApplyPlan | null; undo: boolean; issues: Issue[] }
export interface SnapshotMeta { id: number; label: string; created_at: string; automatic: boolean }
export interface OriginalValue { key: string; name: string; data: { type: string; value: number | string } | null; captured_at: string }
