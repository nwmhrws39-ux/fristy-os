import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import "./index.css";
import { api, on, windowLabel } from "./lib/api";
import { useAppliedTheme, useBudget, useWindows } from "./lib/hooks";
import { themeVars } from "./lib/theme";
import type { Boot, Settings, Theme } from "./lib/types";
import { Dock } from "./surfaces/Dock";
import { Island } from "./surfaces/Island";
import { LiveWallpaper, NotificationCenter, QuickSettings, Switcher } from "./surfaces/Panels";
import { StartMenu } from "./surfaces/StartMenu";
import { Taskbar } from "./surfaces/Taskbar";
import { WidgetSurface } from "./surfaces/Widgets";
import { ClockOverlay, StartButtonOverlay } from "./surfaces/Overlays";
import { StudioProvider } from "./studio/ctx";
import { Studio } from "./studio/Studio";

/** Renders one FRISTY surface according to the window label. */
function SurfaceHost({ label, boot }: { label: string; boot: Boot }) {
  const theme = useAppliedTheme(boot.theme) as Theme;
  const [settings, setSettings] = useState<Settings>(boot.settings);
  const budget = useBudget();
  const windows = useWindows();
  const [unread, setUnread] = useState(0);
  useEffect(() => {
    let un: (() => void) | undefined;
    on<Settings>("settings-changed", setSettings).then((u) => (un = u));
    return () => un?.();
  }, []);
  useEffect(() => {
    if (!label.startsWith("taskbar")) return;
    const f = () => api.notifications({ unread_only: true }).then((n) => setUnread(n.length)).catch(() => {});
    f();
    let un: (() => void) | undefined;
    on("notification", f).then((u) => (un = u));
    return () => un?.();
  }, [label]);
  const anims = budget?.animations ?? true;
  const saveSettings = (s: Settings) => api.setSettings(s).then(setSettings).catch(console.warn);
  let node: React.ReactNode = null;
  if (label.startsWith("taskbar")) node = <Taskbar theme={theme} windows={windows} pinned={settings.pinned_apps} animations={anims} unread={unread} onPinnedChange={(p) => saveSettings({ ...settings, pinned_apps: p })} />;
  else if (label === "dock") node = <Dock theme={theme} windows={windows} apps={settings.dock_apps} animations={anims} />;
  else if (label === "island") node = budget && !budget.island_visible ? null : <Island theme={theme} animations={anims} />;
  else if (label === "start") node = <StartMenu theme={theme} settings={settings} onSettings={saveSettings} />;
  else if (label === "quick") node = <QuickSettings theme={theme} />;
  else if (label === "notifications") node = <NotificationCenter theme={theme} />;
  else if (label === "switcher") node = <Switcher theme={theme} windows={windows} />;
  else if (label.startsWith("widget-")) node = <WidgetSurface theme={theme} id={label.slice(7)} />;
  else if (label === "startbtn") node = <StartButtonOverlay theme={theme} animations={anims} />;
  else if (label === "clockov") node = <ClockOverlay theme={theme} />;
  else if (label === "wallpaper") node = <WallpaperHost theme={theme} paused={budget ? !budget.wallpaper_running : false} />;
  return <div className="h-full w-full" style={{ ...themeVars(theme), color: theme.palette.foreground }}>{node}</div>;
}

function WallpaperHost({ theme, paused }: { theme: Theme; paused: boolean }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => { if (theme.wallpaper) import("./lib/ext").then(({ ext }) => ext.wallpaperUrl(theme.wallpaper!).then(setSrc).catch(() => {})); }, [theme.wallpaper]);
  if (!src) return <div className="h-full w-full bg-black" />;
  const kind = /\.(mp4|webm|mkv|mov)$/i.test(src) ? "video" : /\.html?$/i.test(src) ? "html" : "animated";
  return <LiveWallpaper src={src} kind={kind} fit="cover" paused={paused} />;
}

function App() {
  const [label, setLabel] = useState<string | null>(null);
  const [boot, setBoot] = useState<Boot | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    windowLabel().then((l) => {
      setLabel(l);
      document.body.classList.add(l === "studio" ? "studio" : "surface");
    });
    api.boot().then(setBoot).catch((e) => setErr(String(e)));
  }, []);
  if (err) return <div className="p-6 text-red-300 text-sm">FRISTY could not start: {err}</div>;
  if (!label || !boot) return null;
  if (label === "studio") return <StudioProvider boot={boot}><Studio /></StudioProvider>;
  return <SurfaceHost label={label} boot={boot} />;
}

ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode><App /></React.StrictMode>);
