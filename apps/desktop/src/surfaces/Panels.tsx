import { Bluetooth, Camera, Gamepad2, Mic, MicOff, Moon, MonitorSmartphone, Search, Shield, Sliders, Sun, Video, Volume2, VolumeX, Wifi, BellOff, Zap, Headphones, Smartphone, Trash2, Focus } from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api, on } from "../lib/api";
import { useInterval } from "../lib/hooks";
import { surfaceStyle } from "../lib/theme";
import type { NotificationItem, QuickState, Theme, WindowInfo } from "../lib/types";

function Tile({ icon, label, active, onClick, unavailable, sub }: { icon: ReactNode; label: string; active?: boolean; onClick?: () => void; unavailable?: string; sub?: string }) {
  return (
    <button onClick={onClick} disabled={!!unavailable} title={unavailable ?? label}
      className={`flex flex-col items-start gap-1 rounded-xl px-3 py-2.5 text-left text-[12px] transition ${active ? "bg-[var(--f-primary)] text-white" : "bg-white/10 hover:bg-white/15"} ${unavailable ? "opacity-40" : ""}`}>
      {icon}<span className="font-medium leading-tight">{label}</span>{(sub || unavailable) && <span className="text-[10px] opacity-70 leading-tight">{unavailable ? "Unavailable" : sub}</span>}
    </button>
  );
}

export function QuickSettings({ theme }: { theme: Theme }) {
  const [q, setQ] = useState<QuickState | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const refresh = () => api.quickState().then(setQ).catch((e) => setErr(String(e)));
  useEffect(() => { refresh(); }, []);
  useInterval(refresh, 3000);
  const set = (c: string, v: unknown) => api.quickSet(c, v).then(refresh).catch((e) => setErr(String(e)));
  const radio = (k: string) => q?.radios?.find((r) => r.kind === k);
  const wifi = radio("wifi"), bt = radio("bluetooth");
  const activePlan = q?.power_plans.find((p) => p.active);
  return (
    <div data-testid="quick-settings" className="h-full w-full p-4 flex flex-col gap-3 overflow-auto" style={surfaceStyle(theme.start_menu.surface, theme.palette)}>
      <div className="grid grid-cols-3 gap-2">
        <Tile icon={<Wifi size={18} />} label="Wi-Fi" active={wifi?.on} unavailable={q && !wifi ? "No Wi-Fi radio or access denied" : undefined} onClick={() => wifi && set("wifi", !wifi.on)} />
        <Tile icon={<Bluetooth size={18} />} label="Bluetooth" active={bt?.on} unavailable={q && !bt ? "No Bluetooth radio" : undefined} onClick={() => bt && set("bluetooth", !bt.on)} />
        <Tile icon={q?.dark_mode ? <Moon size={18} /> : <Sun size={18} />} label="Dark mode" active={!!q?.dark_mode} onClick={() => set("dark_mode", !q?.dark_mode)} />
        <Tile icon={<Gamepad2 size={18} />} label="Gaming mode" active={q?.gaming} sub="Automatic in fullscreen games" />
        <Tile icon={<BellOff size={18} />} label="Do not disturb" active={q?.dnd} onClick={() => set("dnd", !q?.dnd)} />
        <Tile icon={<Focus size={18} />} label="Focus" sub="Windows Focus settings" onClick={() => set("focus", true)} />
        <Tile icon={<Sun size={18} />} label="Night light" sub="Opens Windows Settings" onClick={() => set("night_light", true)} />
        <Tile icon={<Camera size={18} />} label="Screenshot" onClick={() => set("screenshot", true)} />
        <Tile icon={<Video size={18} />} label="Record screen" sub="Snipping Tool" onClick={() => set("screen_record", true)} />
        <Tile icon={<Smartphone size={18} />} label="FRISTY Remote" sub="Phone updates" onClick={() => api.toggleSurface("studio")} />
        <Tile icon={<Shield size={18} />} label="Antivirus" onClick={() => api.ecosystemLaunch("antivirus").catch((e) => setErr(String(e)))} />
        <Tile icon={<Sliders size={18} />} label="FRISTY Tweaks" onClick={() => api.ecosystemLaunch("tweaks").catch((e) => setErr(String(e)))} />
      </div>
      <div className="rounded-xl bg-white/5 p-3 space-y-3">
        <div className="flex items-center gap-3">
          <button aria-label="Mute" onClick={() => set("mute", !q?.audio.muted)}>{q?.audio.muted ? <VolumeX size={18} /> : <Volume2 size={18} />}</button>
          {q?.audio.volume_percent != null ? (
            <input aria-label="Volume" type="range" min={0} max={100} value={q.audio.volume_percent} onChange={(e) => { const v = Number(e.target.value); setQ({ ...q, audio: { ...q.audio, volume_percent: v } }); api.quickSet("volume", v); }} className="flex-1" />
          ) : <span className="text-xs opacity-60 italic">No audio output device</span>}
          <span className="w-9 text-right text-xs tabular-nums">{q?.audio.volume_percent ?? "—"}</span>
        </div>
        <div className="flex items-center gap-3 text-[12px]">
          <button aria-label="Microphone" onClick={() => set("mic_mute", !q?.audio.mic_muted)} disabled={q?.audio.mic_muted == null} className="disabled:opacity-40">{q?.audio.mic_muted ? <MicOff size={18} /> : <Mic size={18} />}</button>
          <span className="opacity-80">{q?.audio.mic_muted == null ? "No microphone" : q.audio.mic_muted ? "Microphone muted" : "Microphone on"}</span>
        </div>
        <button onClick={() => set("audio_output", true)} className="flex items-center gap-2 text-[12px] opacity-80 hover:opacity-100"><Headphones size={16} />{q?.audio.output_device ?? "Audio output"} ›</button>
        <button onClick={() => set("brightness", true)} className="flex items-center gap-2 text-[12px] opacity-80 hover:opacity-100"><MonitorSmartphone size={16} />Display brightness ›</button>
      </div>
      {q && q.power_plans.length > 0 && (
        <div className="rounded-xl bg-white/5 p-3">
          <div className="flex items-center gap-2 text-[12px] mb-2"><Zap size={14} />Power plan</div>
          <div className="flex flex-wrap gap-1">{q.power_plans.map((p) => (
            <button key={p.guid} onClick={() => set("power_plan", p.guid)} className={`rounded-lg px-2.5 py-1 text-[12px] ${p.active ? "bg-[var(--f-primary)] text-white" : "bg-white/10"}`}>{p.name}</button>
          ))}</div>
          {!activePlan && <div className="text-[10px] opacity-60 mt-1">Active plan unknown</div>}
        </div>
      )}
      <div className="mt-auto flex justify-between text-[11px] opacity-70">
        <span>{q?.battery != null ? `Battery ${q.battery}%` : "No battery"}</span>
        {err && <span className="text-red-300 truncate max-w-[60%]" title={err}>{err}</span>}
      </div>
    </div>
  );
}

export function NotificationCenter({ theme }: { theme: Theme }) {
  const [items, setItems] = useState<NotificationItem[]>([]);
  const [q, setQ] = useState("");
  const [app, setApp] = useState<string | null>(null);
  const load = () => api.notifications({ query: q, app_ids: app ? [app] : [] }).then(setItems).catch(() => {});
  useEffect(() => { load(); }, [q, app]);
  useEffect(() => { let un: (() => void) | undefined; on("notification", load).then((u) => (un = u)); return () => un?.(); }, [q, app]);
  const apps = useMemo(() => Array.from(new Map(items.map((i) => [i.app_id, i.app_name])).entries()), [items]);
  const groups = useMemo(() => {
    const g = new Map<string, NotificationItem[]>();
    for (const i of items) g.set(i.app_name, [...(g.get(i.app_name) ?? []), i]);
    return [...g.entries()];
  }, [items]);
  return (
    <div data-testid="notification-center" className="h-full w-full p-4 flex flex-col gap-3" style={surfaceStyle(theme.start_menu.surface, theme.palette)}>
      <div className="flex items-center justify-between"><h2 className="font-semibold">Notifications</h2><span className="text-[11px] opacity-60">{new Date().toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}</span></div>
      <div className="relative"><Search size={14} className="absolute left-2.5 top-1/2 -translate-y-1/2 opacity-60" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search notifications" className="w-full rounded-lg bg-white/10 py-1.5 pl-8 pr-2 text-[12px] outline-none" /></div>
      {apps.length > 1 && <div className="flex flex-wrap gap-1">{[[null, "All"] as const, ...apps].map(([id, name]) => <button key={String(id)} onClick={() => setApp(id)} className={`rounded-full px-2 py-0.5 text-[11px] ${app === id ? "bg-[var(--f-primary)] text-white" : "bg-white/10"}`}>{name}</button>)}</div>}
      <div className="flex-1 overflow-auto space-y-3">
        {groups.map(([name, list]) => (
          <div key={name}>
            <div className="flex justify-between text-[11px] opacity-70 mb-1"><span>{name}</span><button aria-label={`Clear ${name}`} onClick={() => api.notificationsClear(list[0].app_id).then(load)}><Trash2 size={12} /></button></div>
            {list.map((n) => (
              <button key={n.id} onClick={() => api.notificationRead(n.id).then(load)} className={`block w-full text-left rounded-xl p-2.5 mb-1 ${n.read ? "bg-white/5" : "bg-white/10"} ${n.priority === "critical" ? "ring-1 ring-red-400" : ""}`}>
                <div className="text-[12px] font-semibold">{n.title}</div>
                {n.body && <div className="text-[11px] opacity-80 whitespace-pre-wrap">{n.body}</div>}
                <div className="text-[10px] opacity-50 mt-0.5">{new Date(n.timestamp_ms).toLocaleTimeString()}</div>
              </button>
            ))}
          </div>
        ))}
        {items.length === 0 && <p className="text-[12px] opacity-60">No notifications. FRISTY, FRISTY apps and FRISTY Remote notifications appear here. Other Windows apps' notifications stay in the Windows notification center (Windows restricts access to them — see the Compatibility page).</p>}
      </div>
    </div>
  );
}

export function Switcher({ theme, windows }: { theme: Theme; windows: WindowInfo[] }) {
  const [i, setI] = useState(0);
  const [q, setQ] = useState("");
  const list = windows.filter((w) => !q || w.title.toLowerCase().includes(q.toLowerCase()) || (w.exe_name ?? "").toLowerCase().includes(q.toLowerCase()));
  const pick = (w?: WindowInfo) => { if (w) api.windowAction(w.hwnd, "activate"); api.toggleSurface("switcher"); };
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight" || e.key === "Tab") { e.preventDefault(); setI((x) => (x + 1) % Math.max(1, list.length)); }
      else if (e.key === "ArrowLeft") setI((x) => (x - 1 + list.length) % Math.max(1, list.length));
      else if (e.key === "Enter") pick(list[i]);
      else if (e.key === "Escape") api.toggleSurface("switcher");
    };
    const blur = () => api.toggleSurface("switcher").catch(() => {});
    window.addEventListener("keydown", k);
    window.addEventListener("blur", blur);
    return () => { window.removeEventListener("keydown", k); window.removeEventListener("blur", blur); };
  }, [list, i]);
  return (
    <div className="h-full w-full p-5 flex flex-col gap-3" style={surfaceStyle(theme.start_menu.surface, theme.palette)}>
      <input autoFocus value={q} onChange={(e) => { setQ(e.target.value); setI(0); }} placeholder="Type to filter windows…" className="rounded-lg bg-white/10 px-3 py-2 text-[13px] outline-none" />
      <div className="grid grid-cols-4 gap-2 overflow-auto">
        {list.map((w, n) => (
          <button key={w.hwnd} onClick={() => pick(w)} className={`rounded-xl p-3 text-left ${n === i ? "bg-[var(--f-primary)] text-white" : "bg-white/5 hover:bg-white/10"}`}>
            <div className="text-[12px] font-semibold truncate">{w.title}</div>
            <div className="text-[10px] opacity-70 truncate">{w.exe_name}{w.minimized ? " · minimized" : ""}</div>
          </button>
        ))}
      </div>
    </div>
  );
}

/** Live wallpaper renderer (video / animated image / sandboxed HTML). */
export function LiveWallpaper({ src, kind, fit, paused }: { src: string; kind: "video" | "animated" | "html"; fit: string; paused: boolean }) {
  if (kind === "html")
    // sandbox without allow-same-origin: the page cannot reach FRISTY's IPC or storage
    return paused ? <div className="h-full w-full bg-black" /> : <iframe title="wallpaper" src={src} sandbox="allow-scripts" className="h-full w-full border-0" />;
  if (kind === "video")
    return <video src={src} className="h-full w-full" style={{ objectFit: fit as any }} autoPlay={!paused} loop muted playsInline ref={(v) => { if (v) paused ? v.pause() : v.play().catch(() => {}); }} />;
  return <img src={src} alt="" className="h-full w-full" style={{ objectFit: fit as any, visibility: paused ? "hidden" : "visible" }} />;
}
