import { CheckSquare, CloudSun, Cpu, HardDrive, Battery, Wifi, Music, Pause, Play, SkipForward, Shield, HeartPulse, Clock, Smartphone, Thermometer, Gauge, Bot, FileText, AppWindow, Timer } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { api } from "../lib/api";
import { useClock, useMetrics, useNowPlaying } from "../lib/hooks";
import { fmtBytes, fmtPct, fmtUptime, hexToRgba, surfaceStyle } from "../lib/theme";
import type { AppStatus, Metrics, RecentFile, Theme, WidgetInstance, WidgetKind } from "../lib/types";

export const WIDGET_CATALOG: { kind: WidgetKind; name: string; w: number; h: number }[] = [
  { kind: "digital_clock", name: "Digital clock", w: 240, h: 110 },
  { kind: "analog_clock", name: "Analog clock", w: 170, h: 170 },
  { kind: "calendar", name: "Calendar", w: 250, h: 230 },
  { kind: "weather", name: "Weather", w: 240, h: 120 },
  { kind: "cpu", name: "CPU usage", w: 220, h: 110 },
  { kind: "gpu", name: "GPU usage", w: 220, h: 110 },
  { kind: "ram", name: "RAM usage", w: 220, h: 110 },
  { kind: "vram", name: "VRAM usage", w: 220, h: 110 },
  { kind: "temperatures", name: "Temperatures", w: 220, h: 130 },
  { kind: "net_speed", name: "Internet speed", w: 220, h: 110 },
  { kind: "net_usage", name: "Network usage", w: 220, h: 110 },
  { kind: "storage", name: "Storage", w: 240, h: 150 },
  { kind: "battery", name: "Battery", w: 200, h: 100 },
  { kind: "phone_battery", name: "Phone battery", w: 200, h: 100 },
  { kind: "music", name: "Music player", w: 280, h: 120 },
  { kind: "todo", name: "To-do list", w: 240, h: 240 },
  { kind: "notes", name: "Notes", w: 240, h: 200 },
  { kind: "countdown", name: "Countdown", w: 220, h: 110 },
  { kind: "fps", name: "FPS", w: 180, h: 100 },
  { kind: "uptime", name: "System uptime", w: 200, h: 90 },
  { kind: "recent_files", name: "Recent files", w: 260, h: 220 },
  { kind: "shortcuts", name: "App shortcuts", w: 260, h: 120 },
  { kind: "ai_assistant", name: "AI assistant", w: 280, h: 150 },
  { kind: "antivirus_status", name: "Antivirus status", w: 240, h: 110 },
  { kind: "health_score", name: "PC health score", w: 240, h: 140 },
];

function Bar({ v, color }: { v: number | null; color: string }) {
  return <div className="h-1.5 rounded-full bg-white/10 overflow-hidden"><div className="h-full rounded-full transition-all duration-500" style={{ width: `${v ?? 0}%`, background: color }} /></div>;
}

function Stat({ icon, label, value, pct, color, note }: { icon: ReactNode; label: string; value: string | null; pct?: number | null; color: string; note?: string }) {
  return (
    <div className="flex flex-col gap-2 h-full justify-center">
      <div className="flex items-center gap-2 text-[12px] opacity-75">{icon}{label}</div>
      <div className="text-2xl font-semibold tabular-nums">{value ?? <span className="text-sm font-normal italic opacity-60" title={note ?? "Windows does not report this on this PC"}>Unavailable</span>}</div>
      {pct !== undefined && <Bar v={pct} color={color} />}
      {value == null && note && <div className="text-[10px] opacity-50">{note}</div>}
    </div>
  );
}

function useLocal<T>(key: string, init: T): [T, (v: T) => void] {
  const [v, setV] = useState<T>(() => {
    try { const s = localStorage.getItem(key); return s ? JSON.parse(s) : init; } catch { return init; }
  });
  return [v, (n: T) => { setV(n); try { localStorage.setItem(key, JSON.stringify(n)); } catch { /* storage unavailable */ } }];
}

function AnalogClock({ color }: { color: string }) {
  const d = useClock(true);
  const a = (v: number, max: number) => (v / max) * 360;
  const hand = (deg: number, len: number, w: number, c = "currentColor") => <line x1="50" y1="50" x2={50 + len * Math.sin((deg * Math.PI) / 180)} y2={50 - len * Math.cos((deg * Math.PI) / 180)} stroke={c} strokeWidth={w} strokeLinecap="round" />;
  return (
    <svg viewBox="0 0 100 100" className="h-full w-full" role="img" aria-label={d.toLocaleTimeString()}>
      <circle cx="50" cy="50" r="46" fill="none" stroke="currentColor" strokeOpacity=".2" strokeWidth="2" />
      {Array.from({ length: 12 }, (_, i) => <line key={i} x1="50" y1="8" x2="50" y2="13" stroke="currentColor" strokeOpacity=".5" strokeWidth="2" transform={`rotate(${i * 30} 50 50)`} />)}
      {hand(a(d.getHours() % 12 + d.getMinutes() / 60, 12), 24, 4)}
      {hand(a(d.getMinutes() + d.getSeconds() / 60, 60), 34, 3)}
      {hand(a(d.getSeconds(), 60), 38, 1.2, color)}
      <circle cx="50" cy="50" r="2.5" fill={color} />
    </svg>
  );
}

function Calendar({ color }: { color: string }) {
  const d = useClock();
  const y = d.getFullYear(), mo = d.getMonth();
  const first = (new Date(y, mo, 1).getDay() + 6) % 7;
  const days = new Date(y, mo + 1, 0).getDate();
  return (
    <div className="h-full text-[11px]">
      <div className="font-semibold text-[13px] mb-1">{d.toLocaleDateString([], { month: "long", year: "numeric" })}</div>
      <div className="grid grid-cols-7 gap-0.5 text-center">
        {["M", "T", "W", "T", "F", "S", "S"].map((x, i) => <div key={i} className="opacity-50">{x}</div>)}
        {Array.from({ length: first }, (_, i) => <div key={"e" + i} />)}
        {Array.from({ length: days }, (_, i) => <div key={i} className="rounded py-0.5" style={i + 1 === d.getDate() ? { background: color, color: "#fff" } : undefined}>{i + 1}</div>)}
      </div>
    </div>
  );
}

function Todo({ id }: { id: string }) {
  const [items, setItems] = useLocal<{ t: string; done: boolean }[]>(`fristy.todo.${id}`, []);
  const [txt, setTxt] = useState("");
  return (
    <div className="h-full flex flex-col text-[12px]">
      <div className="flex items-center gap-1.5 font-semibold mb-1"><CheckSquare size={14} />To-do</div>
      <div className="flex-1 overflow-auto space-y-1">{items.map((it, i) => (
        <label key={i} className="flex items-center gap-2"><input type="checkbox" checked={it.done} onChange={() => setItems(items.map((x, j) => (j === i ? { ...x, done: !x.done } : x)))} /><span className={it.done ? "line-through opacity-50" : ""}>{it.t}</span>
          <button className="ml-auto opacity-40 hover:opacity-100" aria-label="Remove" onClick={() => setItems(items.filter((_, j) => j !== i))}>×</button></label>
      ))}</div>
      <form onSubmit={(e) => { e.preventDefault(); if (txt.trim()) { setItems([...items, { t: txt.trim().slice(0, 200), done: false }]); setTxt(""); } }}>
        <input value={txt} onChange={(e) => setTxt(e.target.value)} placeholder="Add a task" className="w-full rounded-md bg-white/10 px-2 py-1 outline-none" />
      </form>
    </div>
  );
}

function Notes({ id }: { id: string }) {
  const [t, setT] = useLocal(`fristy.notes.${id}`, "");
  return <textarea value={t} onChange={(e) => setT(e.target.value.slice(0, 20000))} placeholder="Notes…" className="h-full w-full resize-none bg-transparent text-[12px] outline-none" />;
}

function Countdown({ w }: { w: WidgetInstance }) {
  const target = String(w.settings.target ?? "");
  const label = String(w.settings.label ?? "Countdown");
  const now = useClock(true);
  const t = target ? new Date(target).getTime() - now.getTime() : NaN;
  const txt = isNaN(t) ? "Set a date in Studio → Desktop" : t <= 0 ? "Done!" : `${Math.floor(t / 86400000)}d ${Math.floor((t % 86400000) / 3600000)}h ${Math.floor((t % 3600000) / 60000)}m`;
  return <Stat icon={<Timer size={14} />} label={label} value={txt} color="" />;
}

function MusicW({ color, preview }: { color: string; preview?: boolean }) {
  const n = useNowPlaying(!preview);
  if (!n) return <Stat icon={<Music size={14} />} label="Now playing" value={null} color={color} note="Nothing is playing (works with Spotify and any app that uses Windows media controls)" />;
  return (
    <div className="h-full flex flex-col justify-center gap-1">
      <div className="text-[11px] opacity-60 flex items-center gap-1"><Music size={12} />{n.app_id.split("!")[0].split(".").slice(-1)[0]}</div>
      <div className="text-sm font-semibold truncate">{n.title}</div>
      <div className="text-xs opacity-70 truncate">{n.artist}</div>
      <div className="flex gap-3 mt-1">
        <button aria-label="Play/pause" onClick={() => api.media("play_pause")}>{n.playing ? <Pause size={18} /> : <Play size={18} />}</button>
        <button aria-label="Next" disabled={!n.can_next} onClick={() => api.media("next")} className="disabled:opacity-30"><SkipForward size={18} /></button>
      </div>
    </div>
  );
}

function RecentW() {
  const [f, setF] = useState<RecentFile[]>([]);
  useEffect(() => { api.recentFiles().then(setF).catch(() => {}); }, []);
  return (
    <div className="h-full overflow-auto text-[12px]"><div className="font-semibold mb-1 flex items-center gap-1.5"><FileText size={14} />Recent files</div>
      {f.slice(0, 8).map((x) => <button key={x.path} onClick={() => api.launch(x.path)} className="block w-full truncate text-left rounded px-1 py-0.5 hover:bg-white/10">{x.name}</button>)}
      {f.length === 0 && <div className="opacity-50">No recent files.</div>}
    </div>
  );
}

function Eco({ id, label, icon }: { id: string; label: string; icon: ReactNode }) {
  const [s, setS] = useState<AppStatus | null>(null);
  useEffect(() => { api.ecosystem().then((e) => setS(e.find((x) => x.id === id) ?? null)).catch(() => {}); }, [id]);
  return <Stat icon={icon} label={label} value={s?.installed ? (s.running ? "Running" : "Installed") : null} color="" note={s?.installed ? undefined : `${label.replace(" status", "")} not installed`} />;
}

function Health({ color }: { color: string }) {
  const [h, setH] = useState<{ score: number | null; factors: [string, number][]; unknown: string[] } | null>(null);
  useEffect(() => { api.health().then(setH).catch(() => {}); const t = setInterval(() => api.health().then(setH).catch(() => {}), 60000); return () => clearInterval(t); }, []);
  return (
    <div className="h-full flex flex-col gap-1 justify-center">
      <Stat icon={<HeartPulse size={14} />} label="PC health" value={h?.score != null ? `${h.score}/100` : null} pct={h?.score ?? null} color={color} note="Not enough real data for a score yet" />
      {h?.factors.slice(0, 2).map(([n, v]) => <div key={n} className="text-[10px] opacity-60">{n}: {v}</div>)}
    </div>
  );
}

export function WidgetBody({ w, theme, metrics, preview }: { w: WidgetInstance; theme: Theme; metrics: Metrics | null; preview?: boolean }) {
  const color = w.accent ?? theme.palette.accent;
  const m = metrics;
  const now = useClock(w.kind === "digital_clock" && Boolean(w.settings.seconds));
  const ram = m?.ram_used_bytes != null && m.ram_total_bytes ? (m.ram_used_bytes / m.ram_total_bytes) * 100 : null;
  const vram = m?.vram_used_bytes != null && m.vram_total_bytes ? (m.vram_used_bytes / m.vram_total_bytes) * 100 : null;
  switch (w.kind) {
    case "digital_clock":
      return <div className="h-full flex flex-col justify-center"><div className="text-4xl font-semibold tabular-nums tracking-tight">{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: w.settings.seconds ? "2-digit" : undefined })}</div><div className="text-xs opacity-70">{now.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}</div></div>;
    case "analog_clock": return <div className="h-full grid place-items-center"><AnalogClock color={color} /></div>;
    case "calendar": return <Calendar color={color} />;
    case "weather": return <Stat icon={<CloudSun size={14} />} label="Weather" value={null} color={color} note="Install a weather widget package from the FRISTY Store (needs network permission)" />;
    case "cpu": return <Stat icon={<Cpu size={14} />} label="CPU" value={fmtPct(m?.cpu_percent)} pct={m?.cpu_percent ?? null} color={color} />;
    case "gpu": return <Stat icon={<Gauge size={14} />} label="GPU" value={fmtPct(m?.gpu_percent)} pct={m?.gpu_percent ?? null} color={color} note="GPU counters not available on this driver" />;
    case "ram": return <Stat icon={<Cpu size={14} />} label={`RAM ${m?.ram_total_bytes ? fmtBytes(m.ram_total_bytes) : ""}`} value={m?.ram_used_bytes != null ? fmtBytes(m.ram_used_bytes) : null} pct={ram} color={color} />;
    case "vram": return <Stat icon={<Gauge size={14} />} label={`VRAM ${m?.vram_total_bytes ? fmtBytes(m.vram_total_bytes) : ""}`} value={m?.vram_used_bytes != null ? fmtBytes(m.vram_used_bytes) : null} pct={vram} color={color} />;
    case "temperatures":
      return m?.temperatures.length ? <div className="text-[12px] space-y-1"><div className="flex items-center gap-1.5 opacity-75"><Thermometer size={14} />Temperatures</div>{m.temperatures.map((t) => <div key={t.sensor} className="flex justify-between"><span>{t.sensor}</span><span className="tabular-nums">{t.celsius.toFixed(0)}°C</span></div>)}</div>
        : <Stat icon={<Thermometer size={14} />} label="Temperatures" value={null} color={color} note="Windows has no general temperature API; install FRISTY PC CHECK to provide sensor data" />;
    case "net_speed": return <Stat icon={<Wifi size={14} />} label="Internet speed" value={m?.net_rx_bytes_per_sec != null ? `↓ ${fmtBytes(m.net_rx_bytes_per_sec)}/s` : null} color={color} note="Current throughput, not a speed test" />;
    case "net_usage": return <Stat icon={<Wifi size={14} />} label="Network" value={m?.net_tx_bytes_per_sec != null ? `↑ ${fmtBytes(m.net_tx_bytes_per_sec)}/s  ↓ ${fmtBytes(m.net_rx_bytes_per_sec)}/s` : null} color={color} />;
    case "storage":
      return <div className="h-full flex flex-col gap-2 text-[12px]"><div className="flex items-center gap-1.5 opacity-75"><HardDrive size={14} />Storage</div>{m?.disks.length ? m.disks.map((d) => (
        <div key={d.mount}><div className="flex justify-between"><span>{d.mount}</span><span className="tabular-nums opacity-70">{fmtBytes(d.free_bytes)} free</span></div><Bar v={((d.total_bytes - d.free_bytes) / d.total_bytes) * 100} color={color} /></div>
      )) : <span className="italic opacity-60">Unavailable</span>}</div>;
    case "battery": return <Stat icon={<Battery size={14} />} label={m?.on_ac ? "Battery (charging)" : "Battery"} value={m?.battery_percent != null ? `${m.battery_percent}%` : null} pct={m?.battery_percent ?? null} color={color} note="No battery detected" />;
    case "phone_battery": return <Stat icon={<Smartphone size={14} />} label="Phone battery" value={m?.phone_battery_percent != null ? `${m.phone_battery_percent}%` : null} color={color} note="Pair a phone with FRISTY PC Remote" />;
    case "music": return <MusicW color={color} preview={preview} />;
    case "todo": return <Todo id={w.id} />;
    case "notes": return <Notes id={w.id} />;
    case "countdown": return <Countdown w={w} />;
    case "fps": return <Stat icon={<Gauge size={14} />} label="FPS" value={m?.fps != null ? String(Math.round(m.fps)) : null} color={color} note="FPS needs a measuring provider (e.g. FRISTY Launcher)" />;
    case "uptime": return <Stat icon={<Clock size={14} />} label="Uptime" value={fmtUptime(m?.uptime_secs)} color={color} />;
    case "recent_files": return <RecentW />;
    case "shortcuts": {
      const items = (w.settings.apps as { name: string; target: string }[] | undefined) ?? [];
      return <div className="h-full"><div className="text-[12px] opacity-75 mb-1 flex items-center gap-1.5"><AppWindow size={14} />Shortcuts</div><div className="flex flex-wrap gap-1.5">{items.length ? items.map((a) => <button key={a.target} onClick={() => api.launch(a.target)} className="rounded-lg bg-white/10 px-2 py-1 text-[12px]">{a.name}</button>) : <span className="text-[11px] opacity-50">Add shortcuts in Studio → Desktop</span>}</div></div>;
    }
    case "ai_assistant": return <div className="h-full flex flex-col gap-2 text-[12px]"><div className="flex items-center gap-1.5 opacity-75"><Bot size={14} />AI assistant</div><button onClick={() => api.toggleSurface("studio")} className="rounded-lg bg-white/10 px-2 py-2 text-left">“Make my desktop look futuristic” → open AI Designer</button></div>;
    case "antivirus_status": return <Eco id="antivirus" label="FRISTY Antivirus status" icon={<Shield size={14} />} />;
    case "health_score": return <Health color={color} />;
  }
}

export function WidgetFrame({ w, theme, metrics, preview, style }: { w: WidgetInstance; theme: Theme; metrics: Metrics | null; preview?: boolean; style?: React.CSSProperties }) {
  const s = w.surface ?? { ...theme.dock.surface, corner_radius: Math.max(theme.dock.surface.corner_radius, 14) };
  return (
    <div data-testid={`widget-${w.kind}`} className="h-full w-full overflow-hidden" style={{ ...surfaceStyle(s, theme.palette), padding: 14, borderColor: w.accent ? hexToRgba(w.accent, 0.4) : undefined, ...style }}>
      <WidgetBody w={w} theme={theme} metrics={metrics} preview={preview} />
    </div>
  );
}

/** Live widget surface: one window per widget. */
export function WidgetSurface({ theme, id }: { theme: Theme; id: string }) {
  const metrics = useMetrics();
  const w = theme.widgets.find((x) => x.id === id);
  useEffect(() => {
    const f = () => api.widgetToBottom().catch(() => {});
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, []);
  if (!w) return null;
  return <WidgetFrame w={w} theme={theme} metrics={metrics} />;
}
