import { AnimatePresence, motion } from "framer-motion";
import { Bell, ChevronUp, Pin, PinOff, Volume2, Wifi, X, Minus, ArrowUpToLine, Square } from "lucide-react";
import { useEffect, useMemo, useState, type CSSProperties, type DragEvent } from "react";
import { api } from "../lib/api";
import { useClock, useIcon } from "../lib/hooks";
import { hexToRgba, spring, surfaceStyle } from "../lib/theme";
import type { Theme, WindowInfo } from "../lib/types";

export interface Group {
  key: string;
  exe: string | null;
  name: string;
  windows: WindowInfo[];
  pinned: boolean;
}

/** Pinned apps (exe paths) first in pinned order, then running groups. */
export function buildGroups(windows: WindowInfo[], pinned: string[], group: boolean): Group[] {
  const out: Group[] = pinned.map((p) => ({ key: p.toLowerCase(), exe: p, name: p.split("\\").pop()?.replace(/\.exe$/i, "") ?? p, windows: [], pinned: true }));
  for (const w of windows) {
    const k = (w.exe_path ?? `pid:${w.pid}`).toLowerCase();
    const existing = group ? out.find((g) => g.key === k) : out.find((g) => g.key === k && g.windows.length === 0 && g.pinned);
    if (existing) existing.windows.push(w);
    else out.push({ key: group ? k : `${k}#${w.hwnd}`, exe: w.exe_path, name: w.title || w.exe_name || "Window", windows: [w], pinned: false });
  }
  return out;
}

function StartGlyph({ color }: { color: string }) {
  return (
    <svg viewBox="0 0 24 24" width="60%" height="60%" aria-hidden>
      <rect x="3" y="3" width="8" height="8" rx="2" fill={color} />
      <rect x="13" y="3" width="8" height="8" rx="2" fill={color} opacity=".85" />
      <rect x="3" y="13" width="8" height="8" rx="2" fill={color} opacity=".85" />
      <rect x="13" y="13" width="8" height="8" rx="2" fill={color} opacity=".7" />
    </svg>
  );
}

function AppIcon({ exe, size, fallback }: { exe: string | null; size: number; fallback: string }) {
  const src = useIcon(exe, "file");
  if (src) return <img src={src} width={size} height={size} alt="" draggable={false} style={{ imageRendering: "auto" }} />;
  return (
    <div style={{ width: size, height: size, fontSize: size * 0.5 }} className="rounded-md bg-white/15 grid place-items-center font-semibold uppercase">
      {fallback.slice(0, 1)}
    </div>
  );
}

interface Props {
  theme: Theme;
  windows: WindowInfo[];
  pinned: string[];
  preview?: boolean;
  animations?: boolean;
  unread?: number;
  onPinnedChange?: (p: string[]) => void;
}

export function Taskbar({ theme, windows, pinned, preview, animations = true, unread = 0, onPinnedChange }: Props) {
  const c = theme.taskbar;
  const p = theme.palette;
  const vertical = c.edge === "left" || c.edge === "right";
  const groups = useMemo(() => buildGroups(windows, pinned, c.group_windows), [windows, pinned, c.group_windows]);
  const [menu, setMenu] = useState<{ g: Group; x: number; y: number } | null>(null);
  const [drag, setDrag] = useState<string | null>(null);
  const [trayItems, setTrayItems] = useState<{ name: string; exe_path: string | null }[]>([]);
  useEffect(() => {
    if (preview || !c.show_tray) return;
    const f = () => api.trayItems().then(setTrayItems).catch(() => {});
    f();
    const t = setInterval(f, 5000);
    return () => clearInterval(t);
  }, [preview, c.show_tray]);
  const now = useClock(c.clock.show_seconds);
  const sp = spring(theme.motion, animations);
  const indicatorColor = c.indicator_color ?? p.accent;
  const btn = Math.min(c.height - 6, c.icon_size + 16);
  const surface: CSSProperties = {
    ...surfaceStyle(c.surface, p),
    display: "flex",
    flexDirection: vertical ? "column" : "row",
    alignItems: "center",
    width: "100%",
    height: "100%",
    padding: vertical ? "8px 0" : "0 8px",
    gap: 4,
  };
  const justify = c.alignment === "left" ? "flex-start" : c.alignment === "right" ? "flex-end" : "center";

  const click = (g: Group) => {
    if (preview) return;
    if (g.windows.length === 0 && g.exe) api.launch(g.exe).catch(console.warn);
    else if (g.windows.length === 1) api.windowAction(g.windows[0].hwnd, "toggle");
    else {
      // cycle through grouped windows
      const fg = g.windows.findIndex((w) => w.foreground);
      api.windowAction(g.windows[(fg + 1) % g.windows.length].hwnd, "activate");
    }
  };

  const togglePin = (g: Group) => {
    if (!g.exe || !onPinnedChange) return;
    onPinnedChange(g.pinned ? pinned.filter((x) => x.toLowerCase() !== g.key) : [...pinned, g.exe]);
  };

  const onDrop = (e: DragEvent, target: Group) => {
    e.preventDefault();
    if (!drag || !onPinnedChange) return;
    const order = groups.filter((g) => g.pinned || g.key === drag).map((g) => g.exe!).filter(Boolean);
    const from = order.findIndex((x) => x.toLowerCase() === drag);
    let to = order.findIndex((x) => x.toLowerCase() === target.key);
    if (from < 0) return;
    const [m] = order.splice(from, 1);
    if (to < 0) to = order.length;
    order.splice(to, 0, m);
    onPinnedChange(order);
    setDrag(null);
  };

  const hover = c.hover_animation;
  const whileHover = hover === "lift" ? { y: vertical ? 0 : c.edge === "top" ? 2 : -3, x: c.edge === "left" ? 3 : c.edge === "right" ? -3 : 0 } : hover === "scale" ? { scale: 1.12 } : hover === "bounce" ? { y: [0, -6, 0] } : {};
  const open = c.open_animation;
  const initial = open === "pop" ? { scale: 0.4, opacity: 0 } : open === "bounce" ? { y: 20, opacity: 0 } : open === "fade" ? { opacity: 0 } : false;

  const timeStr = now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: c.clock.show_seconds ? "2-digit" : undefined, hour12: !c.clock.twenty_four_hour });
  const dateStr = now.toLocaleDateString([], { day: "2-digit", month: "2-digit", year: "numeric" });

  const segmented = c.style === "segmented";
  const seg = (children: React.ReactNode, key: string, grow = false) =>
    segmented ? (
      <div key={key} style={{ ...surfaceStyle(c.surface, p), display: "flex", flexDirection: vertical ? "column" : "row", alignItems: "center", gap: 4, padding: 4, flex: grow ? 1 : undefined, justifyContent: grow ? justify : undefined }}>{children}</div>
    ) : (
      <div key={key} style={{ display: "contents" }}>{children}</div>
    );

  const startBtn = (
    <motion.button
      aria-label="Start"
      whileHover={animations ? { scale: 1.06 } : undefined}
      whileTap={animations ? { scale: 0.92 } : undefined}
      onClick={() => !preview && api.toggleSurface("start")}
      style={{ width: btn, height: btn, borderRadius: Math.min(10, c.surface.corner_radius || 8) }}
      className="grid place-items-center hover:bg-white/10 shrink-0"
    >
      <StartGlyph color={p.primary} />
    </motion.button>
  );

  const apps = (
    <div style={{ display: "flex", flexDirection: vertical ? "column" : "row", gap: c.icon_spacing, justifyContent: justify, alignItems: "center", flex: 1, minWidth: 0, minHeight: 0, overflow: "hidden" }}>
      {c.alignment === "center" && !segmented && <div style={{ width: 0 }} />}
      <AnimatePresence initial={false}>
        {groups.map((g) => {
          const running = g.windows.length > 0;
          const active = g.windows.some((w) => w.foreground);
          return (
            <motion.button
              key={g.key}
              layout={animations}
              initial={initial || undefined}
              animate={{ scale: 1, opacity: 1, y: 0 }}
              exit={animations ? { scale: 0.4, opacity: 0 } : undefined}
              transition={sp}
              whileHover={animations ? whileHover : undefined}
              whileTap={animations ? { scale: 0.9 } : undefined}
              title={g.windows.map((w) => w.title).join("\n") || g.name}
              aria-label={g.name}
              draggable={!!g.exe && !preview}
              onDragStart={() => setDrag(g.key)}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => onDrop(e, g)}
              onClick={() => click(g)}
              onContextMenu={(e) => { e.preventDefault(); if (!preview) setMenu({ g, x: e.clientX, y: e.clientY }); }}
              onAuxClick={(e) => { if (e.button === 1 && g.exe && !preview) api.launch(g.exe); }}
              className="relative grid place-items-center shrink-0 rounded-lg"
              style={{
                height: vertical ? btn : btn,
                width: c.show_labels && !vertical ? undefined : btn,
                padding: c.show_labels && !vertical ? "0 10px" : 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 8,
                background: active ? hexToRgba("#FFFFFF", 0.14) : running ? hexToRgba("#FFFFFF", 0.06) : "transparent",
                boxShadow: active && hover === "glow" ? `0 0 14px ${hexToRgba(p.accent, 0.7)}` : undefined,
              }}
            >
              <AppIcon exe={g.exe} size={c.icon_size} fallback={g.name} />
              {c.show_labels && !vertical && <span className="max-w-[140px] truncate text-[12px]">{g.windows[0]?.title ?? g.name}</span>}
              {c.show_badges && g.windows.length > 1 && (
                <span className="absolute -top-0.5 -right-0.5 min-w-[16px] h-4 px-1 rounded-full text-[10px] leading-4 font-semibold text-white" style={{ background: p.primary }}>{g.windows.length}</span>
              )}
              {running && c.indicator !== "none" && (
                <motion.span
                  layout={animations}
                  transition={sp}
                  className="absolute rounded-full"
                  style={{
                    background: indicatorColor,
                    ...(vertical
                      ? { [c.edge === "left" ? "left" : "right"]: 1, width: c.indicator === "line" ? 2 : 3, height: c.indicator === "dot" ? 4 : active ? 16 : 8 }
                      : { [c.edge === "top" ? "top" : "bottom"]: 1, height: c.indicator === "line" ? 2 : 3, width: c.indicator === "dot" ? 4 : c.indicator === "line" ? "70%" : active ? 16 : 8 }),
                    opacity: active ? 1 : 0.6,
                  }}
                />
              )}
            </motion.button>
          );
        })}
      </AnimatePresence>
    </div>
  );

  const tray = c.show_tray && (
    <div style={{ display: "flex", flexDirection: vertical ? "column" : "row", alignItems: "center", gap: 2 }} className="shrink-0">
      <button aria-label="Show hidden icons" title="Show hidden icons" onClick={() => !preview && api.trayOverflow().catch(console.warn)} className="rounded-md p-1.5 hover:bg-white/10"><ChevronUp size={c.tray_icon_size} /></button>
      {trayItems.map((t) => <TrayIcon key={t.name} name={t.name} exe={t.exe_path} size={c.tray_icon_size} preview={preview} />)}
      <button aria-label="Quick settings" onClick={() => !preview && api.toggleSurface("quick")} className="flex items-center gap-1.5 rounded-md px-2 py-1.5 hover:bg-white/10" style={{ flexDirection: vertical ? "column" : "row" }}>
        <Wifi size={c.tray_icon_size} /> <Volume2 size={c.tray_icon_size} />
      </button>
      <button aria-label="Notifications" onClick={() => !preview && api.toggleSurface("notifications")} className="relative rounded-md p-1.5 hover:bg-white/10">
        <Bell size={c.tray_icon_size} />
        {unread > 0 && <span className="absolute top-0.5 right-0.5 h-2 w-2 rounded-full" style={{ background: p.accent }} />}
      </button>
    </div>
  );

  const clock = (
    <button onClick={() => !preview && api.toggleSurface("notifications")} className="shrink-0 rounded-md px-2 py-1 hover:bg-white/10 text-right leading-tight" style={{ color: c.clock.color ?? p.foreground, fontSize: c.clock.font_size, textAlign: vertical ? "center" : "right" }}>
      <div className="tabular-nums">{timeStr}</div>
      {c.clock.show_date && !vertical && <div className="tabular-nums opacity-80">{dateStr}</div>}
    </button>
  );

  return (
    <div style={segmented ? { display: "flex", flexDirection: vertical ? "column" : "row", gap: 8, width: "100%", height: "100%", color: p.foreground } : surface} data-testid="taskbar">
      {seg(startBtn, "s")}
      {seg(apps, "a", true)}
      {seg(<>{tray}{clock}</>, "t")}
      {menu && (
        <div className="fixed inset-0 z-50" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }}>
          <div className="absolute min-w-[200px] rounded-xl border border-white/10 bg-[#1b1530f0] p-1 text-[13px] shadow-2xl" style={{ left: Math.min(menu.x, innerWidth - 210), bottom: 4 }}>
            {menu.g.exe && <MenuItem icon={menu.g.pinned ? <PinOff size={14} /> : <Pin size={14} />} label={menu.g.pinned ? "Unpin from taskbar" : "Pin to taskbar"} onClick={() => togglePin(menu.g)} />}
            {menu.g.exe && <MenuItem icon={<Square size={14} />} label="New window" onClick={() => api.launch(menu.g.exe!)} />}
            {menu.g.windows.map((w) => (
              <div key={w.hwnd} className="border-t border-white/5 mt-1 pt-1">
                <div className="px-2 py-1 text-[11px] text-white/50 truncate max-w-[260px]">{w.title}</div>
                <MenuItem icon={<Minus size={14} />} label={w.minimized ? "Restore" : "Minimize"} onClick={() => api.windowAction(w.hwnd, w.minimized ? "restore" : "minimize")} />
                <MenuItem icon={<ArrowUpToLine size={14} />} label={w.topmost ? "Stop keeping on top" : "Always on top"} onClick={() => api.windowAction(w.hwnd, w.topmost ? "topmost_off" : "topmost_on")} />
                <MenuItem icon={<X size={14} />} label="Close window" onClick={() => api.windowAction(w.hwnd, "close")} />
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

/** A Windows notification-area icon shown in the FRISTY taskbar. Left
 *  click is passed to the real icon; right click opens Windows' own panel
 *  where the app's native menu is available. */
function TrayIcon({ name, exe, size, preview }: { name: string; exe: string | null; size: number; preview?: boolean }) {
  const src = useIcon(exe, "file");
  return (
    <button title={name} aria-label={name.split("\n")[0]} className="rounded-md p-1 hover:bg-white/10"
      onClick={() => !preview && api.trayClick(name).catch(console.warn)}
      onContextMenu={(e) => { e.preventDefault(); if (!preview) api.trayOverflow().catch(console.warn); }}>
      {src ? <img src={src} width={size} height={size} alt="" draggable={false} /> : <span className="grid place-items-center rounded bg-white/15 text-[9px] font-semibold" style={{ width: size, height: size }}>{name.slice(0, 1)}</span>}
    </button>
  );
}

function MenuItem({ icon, label, onClick }: { icon: React.ReactNode; label: string; onClick: () => void }) {
  return (
    <button onClick={onClick} className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left hover:bg-white/10">
      {icon} {label}
    </button>
  );
}
