// Typed bridge to the Rust backend. Outside the Tauri runtime (plain browser
// preview / unit tests) a *preview backend* answers instead: it never
// fabricates system data — every hardware value is null ("Unavailable") and
// every Windows-changing call is rejected.

import type * as T from "./types";
import builtin from "../generated/builtin.json";

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Listener<P> = (payload: P) => void;

async function tauriInvoke<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<R>(cmd, args);
}

const PREVIEW_ERR = "Preview mode: this action needs the FRISTY OS desktop app on Windows 11.";

const previewState = {
  theme: structuredClone(builtin.default_theme) as unknown as T.Theme,
  history: [] as T.Theme[],
  cursor: -1,
};

const nullMetrics = (): T.Metrics => ({
  timestamp_ms: Date.now(), cpu_percent: null, ram_used_bytes: null, ram_total_bytes: null, gpu_percent: null, vram_used_bytes: null,
  vram_total_bytes: null, uptime_secs: null, battery_percent: null, on_ac: null, net_rx_bytes_per_sec: null, net_tx_bytes_per_sec: null,
  disks: [], temperatures: [], fps: null, phone_battery_percent: null, self_cpu_percent: null, self_ram_bytes: null,
});

const defaultSettings = (): T.Settings => ({
  language: "en", plan: { allow_hide_native_taskbar: false, allow_live_wallpaper_layer: false, allow_native_taskbar_effect: false },
  gaming: { pause_wallpaper_in_fullscreen: true, pause_animations_in_fullscreen: true, hide_widgets_in_fullscreen: true, low_memory_mode: false, low_power_mode: false, battery_saver_threshold: 20, game_exes: [] },
  autostart: false, store_host: null, trust: { publishers: {} }, remote_port: 47820,
  context_menu: (builtin.context_menu as unknown as T.MenuAction[]).map((a) => ({ ...a, enabled: false })), rules: [], active_profile: null,
  dnd: [{ name: "Gaming", enabled: false, allow_apps: [], allow_priority_at_least: "high", schedule: null }], playlists: [], monitors: [], live_wallpaper: null,
  pointer_trails: 0, click_visualizer: false, cursor_highlight: false, switcher_hotkey: true, pinned_apps: [], dock_apps: [], start_pins: [], win_key_opens_fristy_start: true, auto_theme: { enabled: false, follow_windows: true, light_theme: "minimal-white", dark_theme: "fristy-purple", light_at_min: 420, dark_at_min: 1140 }, ai_provider: "offline", analytics: false,
  last_catalog_generated_at: 0,
});
let previewSettings = defaultSettings();

async function previewInvoke<R>(cmd: string, args: Record<string, unknown> = {}): Promise<R> {
  const r = (v: unknown) => Promise.resolve(v as R);
  switch (cmd) {
    case "boot":
      return r({
        version: "0.1.0 (preview)", windows: "Browser preview — not running on Windows", caps: builtin.capabilities_22631 as unknown as T.Capabilities, theme: previewState.theme,
        settings: previewSettings, safe_mode: false, start: { mode: "normal", consecutive_failed_starts: 0, forced_by_user: false },
        can_undo: previewState.cursor > 0, can_redo: previewState.cursor < previewState.history.length - 1, emergency_hotkey: "Ctrl+Alt+Shift+F12",
      } satisfies T.Boot);
    case "presets": return r(builtin.presets);
    case "profiles": return r(builtin.profiles);
    case "preview_theme": return r({ theme: args.theme, issues: [], lint: [], plan: { ops: [], skipped: [], notes: ["Preview mode: no Windows changes are planned or made."] } });
    case "import_theme": return r({ theme: JSON.parse(String(args.json)), issues: [], lint: [], plan: { ops: [], skipped: [], notes: [] } });
    case "set_settings": previewSettings = args.settings as T.Settings; return r(previewSettings);
    case "metrics": return r(nullMetrics());
    case "health": return r({ score: null, factors: [], unknown: ["Antivirus protection", "Pending restart", "Free disk space", "Memory pressure", "Temperatures"] });
    case "list_windows": case "monitors": case "list_apps": case "recent_files": case "search_files": case "notifications": case "snapshots":
    case "user_themes": case "installed_packages": case "originals": case "capture_layout": case "package_versions":
      return r([]);
    case "ecosystem": case "tray_items": return r([]);
    case "native_taskbar_support": return r(previewSupport());
    case "budget": case "now_playing": case "app_icon": case "file_icon": case "known_folder": case "store_catalog": return r(null);
    case "remote_info": return r({ enabled: false, running: false, address: null, devices: [], audit: [] } satisfies T.RemoteInfo);
    case "update_action": return r({ fristy_os_version: "0.1.0", fristy_os_update: null, packages: [], checked_at: null, busy: false, last_result: PREVIEW_ERR } satisfies T.UpdateStatus);
    case "quick_state": return r({ audio: { volume_percent: null, muted: null, mic_muted: null, output_device: null }, radios: null, power_plans: [], dark_mode: null, battery: null, gaming: false, dnd: false } satisfies T.QuickState);
    case "resource_usage": return r({ self_cpu_percent: null, self_ram_bytes: null, surfaces: [], budget: null });
    case "ai_design": return Promise.reject(new Error("The AI Designer runs inside the desktop app (offline interpreter in Rust)."));
    default: return Promise.reject(new Error(PREVIEW_ERR));
  }
}

function previewSupport(): T.NativeSupport {
  const n = (mechanism: string): T.OptionSupport => ({ how: "native", mechanism });
  const p = (mechanism: string, caveat: string): T.OptionSupport => ({ how: "partial", mechanism, caveat });
  const alt = (alternative: string, reason: string): T.OptionSupport => ({ how: "alternative", alternative, reason });
  const xaml = "On Windows 11 22H2+ Explorer's XAML background can partly cover the effect.";
  return { build: 22631, windows: "Windows 11 23H2 (preview assumption)", options: [
    ["transparency", p("Window composition", xaml)], ["opacity", p("Window composition", xaml)], ["blur", p("Window composition", xaml)], ["acrylic", p("Window composition", xaml)], ["color", n("Windows accent colour on taskbar (official)")],
    ["gradient", alt("FRISTY taskbar", "One tint colour only on the Windows taskbar")], ["rounded_corners", p("Window region", "Corners are clipped, not anti-aliased")], ["floating", p("Window region", "Maximised windows stop at full taskbar height")],
    ["width", p("Window region", "Use centre alignment")], ["height", alt("FRISTY taskbar", "Windows 11 22H2+ removed size settings")], ["icon_size", alt("FRISTY taskbar", "Windows 11 22H2+ removed size settings")],
    ["icon_spacing", alt("FRISTY taskbar", "No Windows setting")], ["alignment", n("TaskbarAl")], ["auto_hide", n("ABM_SETSTATE")], ["start_button", alt("FRISTY Start button overlay", "Drawn inside Explorer")],
    ["clock", alt("FRISTY clock overlay", "Drawn inside Explorer")], ["position", alt("FRISTY taskbar", "Windows 11 cannot move its taskbar")], ["indicators", alt("FRISTY taskbar", "Drawn inside Explorer")],
  ] };
}

export function call<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  return isDesktop ? tauriInvoke<R>(cmd, args) : previewInvoke<R>(cmd, args);
}

export async function on<P>(event: string, cb: Listener<P>): Promise<() => void> {
  if (!isDesktop) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<P>(event, (e) => cb(e.payload));
}

export async function windowLabel(): Promise<string> {
  if (!isDesktop) {
    const q = new URLSearchParams(location.search).get("surface");
    return q ?? "studio";
  }
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow().label;
}

export async function currentWindow() {
  if (!isDesktop) return null;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

export const api = {
  boot: () => call<T.Boot>("boot"),
  presets: () => call<T.Theme[]>("presets"),
  previewTheme: (theme: T.Theme) => call<T.Validated>("preview_theme", { theme }),
  applyTheme: (theme: T.Theme) => call<{ executed: number; snapshot_id: number; originals_captured: number }>("apply_theme", { theme }),
  undo: () => call<T.Theme | null>("undo"),
  redo: () => call<T.Theme | null>("redo"),
  restoreDefaults: () => call<{ restored: string[]; errors: string[] }>("restore_windows_defaults"),
  restoreSetting: (key: string, name: string) => call<boolean>("restore_setting", { key, name }),
  originals: () => call<T.OriginalValue[]>("originals"),
  snapshots: () => call<T.SnapshotMeta[]>("snapshots"),
  saveSnapshot: (label: string) => call<number>("save_snapshot", { label }),
  restoreSnapshot: (id: number) => call("restore_snapshot", { id }),
  deleteSnapshot: (id: number) => call("delete_snapshot", { id }),
  userThemes: () => call<T.Theme[]>("user_themes"),
  saveUserTheme: (theme: T.Theme) => call<T.Theme>("save_user_theme", { theme }),
  deleteUserTheme: (id: string) => call("delete_user_theme", { id }),
  importTheme: (json: string) => call<T.Validated>("import_theme", { json }),
  setSettings: (settings: T.Settings) => call<T.Settings>("set_settings", { settings }),
  ai: (request: string) => call<T.AiResult>("ai_design", { request }),
  metrics: () => call<T.Metrics>("metrics"),
  budget: () => call<T.Budget | null>("budget"),
  health: () => call<{ score: number | null; factors: [string, number][]; unknown: string[] }>("health"),
  windows: () => call<T.WindowInfo[]>("list_windows"),
  monitors: () => call<T.MonitorInfo[]>("monitors"),
  windowAction: (hwnd: number, action: string) => call("window_action", { hwnd, action }),
  snapWindow: (hwnd: number, monitor: number, x: number, y: number, w: number, h: number) => call("snap_window", { hwnd, monitor, x, y, w, h }),
  thumbnail: (src: number, rect: [number, number, number, number]) => call<number>("thumbnail", { src, rect }),
  thumbnailClose: (id: number) => call("thumbnail_close", { id }),
  apps: () => call<T.AppEntry[]>("list_apps"),
  appIcon: (id: string, size = 48) => call<string | null>("app_icon", { id, size }),
  fileIcon: (path: string) => call<string | null>("file_icon", { path }),
  launch: (target: string) => call("launch", { target }),
  reveal: (path: string) => call("reveal", { path }),
  recentFiles: () => call<T.RecentFile[]>("recent_files"),
  searchFiles: (query: string) => call<T.RecentFile[]>("search_files", { query }),
  knownFolder: (name: string) => call<string | null>("known_folder", { name }),
  toggleSurface: (name: string) => call("toggle_surface", { name }),
  component: (name: string, on: boolean) => call("component", { name, on }),
  widgetToBottom: () => call("widget_to_bottom"),
  nowPlaying: () => call<T.NowPlaying | null>("now_playing"),
  media: (cmd: "play_pause" | "next" | "previous" | "stop") => call<boolean>("media_command", { cmd }),
  quickState: () => call<T.QuickState>("quick_state"),
  quickSet: (control: string, value: unknown) => call("quick_set", { control, value }),
  power: (action: "lock" | "sleep" | "sign_out" | "restart" | "shutdown") => call("power_action", { action }),
  notifications: (filter?: Record<string, unknown>) => call<T.NotificationItem[]>("notifications", { filter }),
  notificationRead: (id: number) => call("notification_read", { id }),
  notificationsClear: (appId: string) => call("notifications_clear", { appId }),
  profiles: () => call<T.Profile[]>("profiles"),
  saveProfile: (profile: T.Profile) => call<T.Profile>("save_profile", { profile }),
  deleteProfile: (id: string) => call("delete_profile", { id }),
  activateProfile: (id: string) => call("activate_profile", { id }),
  captureLayout: () => call<T.Profile["window_layout"]>("capture_layout"),
  saveContextMenu: (actions: T.MenuAction[]) => call<T.MenuAction[]>("context_menu_save", { actions }),
  installed: () => call<T.InstalledPackage[]>("installed_packages"),
  versions: (kind: string, id: string) => call<string[]>("package_versions", { kind, id }),
  installPackage: (path: string) => call<T.InstalledPackage>("install_package", { path }),
  uninstallPackage: (kind: string, id: string) => call("uninstall_package", { kind, id }),
  setPackageVersion: (kind: string, id: string, version: string) => call("set_package_version", { kind, id, version }),
  catalog: (refresh = false) => call<T.Catalog | null>("store_catalog", { refresh }),
  storeInstall: (id: string) => call<T.InstalledPackage>("store_install", { id }),
  runStagedInstaller: (path: string) => call("run_staged_installer", { path }),
  ecosystem: () => call<T.AppStatus[]>("ecosystem"),
  ecosystemLaunch: (id: string) => call("ecosystem_launch", { id }),
  remoteInfo: () => call<T.RemoteInfo>("remote_info"),
  remoteEnable: (on: boolean) => call<T.RemoteInfo>("remote_enable", { on }),
  remotePair: (allowUpdates: boolean) => call<{ url: string; qr_svg: string; expires_at: number }>("remote_pair", { allowUpdates }),
  remoteRevoke: (deviceId: string) => call("remote_revoke", { deviceId }),
  updateAction: (action: Record<string, unknown>) => call<T.UpdateStatus>("update_action", { action }),
  setSafeMode: (on: boolean, nextStartOnly: boolean) => call("set_safe_mode", { on, nextStartOnly }),
  emergency: () => call("emergency_restore"),
  nativeSupport: () => call<T.NativeSupport>("native_taskbar_support"),
  nativePreview: (taskbar: T.TaskbarConfig) => call("native_taskbar_preview", { taskbar }),
  nativePreviewEnd: () => call("native_taskbar_preview_end"),
  resetWindowsTaskbar: () => call<T.Theme>("reset_windows_taskbar"),
  restartExplorer: () => call("restart_explorer"),
  overlayStartClick: () => call("overlay_start_click"),
  trayItems: () => call<{ name: string; exe_path: string | null; promoted: boolean }[]>("tray_items"),
  trayClick: (name: string) => call("tray_click", { name }),
  trayOverflow: () => call("tray_overflow"),
  resourceUsage: () => call<{ self_cpu_percent: number | null; self_ram_bytes: number | null; surfaces: string[]; budget: T.Budget | null }>("resource_usage"),
};
