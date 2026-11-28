import { call } from "./api";

/** Native file dialog (IFileOpenDialog) — returns an absolute path or null. */
export const ext = {
  pickFile: (kind: "wav" | "exe" | "wallpaper" | "package" | "image") => call<string | null>("pick_file", { kind }),
  cursorSchemes: () => call<string[]>("cursor_schemes"),
  applyCursorScheme: (name: string) => call("apply_cursor_scheme", { name }),
  cursorSize: () => call<number | null>("cursor_size"),
  setCursorSize: (size: number) => call("set_cursor_size", { size }),
  restoreCursors: () => call("restore_cursors"),
  soundEvents: () => call<{ event: string; label: string; path: string | null }[]>("sound_events"),
  setEventSound: (event: string, path: string) => call("set_event_sound", { event, path }),
  playSound: (path: string) => call("play_sound", { path }),
  wallpapers: () => call<{ resource: string; name: string; kind: string }[]>("wallpaper_library"),
  importWallpaper: (path: string) => call<string>("import_wallpaper", { path }),
  wallpaperUrl: (resource: string) => call<string | null>("wallpaper_url", { resource }),
  legalDoc: (name: string, lang: string) => call<string>("legal_doc", { name, lang }),
};
