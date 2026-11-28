import { AnimatePresence, motion } from "framer-motion";
import { Cpu, MemoryStick, Mic, MicOff, Monitor, Music, Pause, Play, SkipBack, SkipForward, Smartphone, Timer, Bell, Gauge, Download, Circle } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { useMetrics, useNowPlaying } from "../lib/hooks";
import { fmtPct, hexToRgba, spring } from "../lib/theme";
import type { IslandModule, Metrics, Theme } from "../lib/types";

function useTimer() {
  const [end, setEnd] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!end) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [end]);
  const left = end ? Math.max(0, Math.round((end - now) / 1000)) : null;
  return { left, start: (s: number) => setEnd(Date.now() + s * 1000), stop: () => setEnd(null) };
}

const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

function chip(mod: IslandModule, m: Metrics | null, extra: { mic: boolean | null; unread: number; timer: number | null }) {
  const pct = (v: number | null | undefined) => fmtPct(v) ?? "—";
  switch (mod) {
    case "cpu": return { icon: <Cpu size={13} />, text: pct(m?.cpu_percent), title: "CPU" };
    case "gpu": return { icon: <Monitor size={13} />, text: pct(m?.gpu_percent), title: "GPU" };
    case "ram": return { icon: <MemoryStick size={13} />, text: m?.ram_used_bytes != null && m.ram_total_bytes ? pct((m.ram_used_bytes / m.ram_total_bytes) * 100) : "—", title: "RAM" };
    case "fps": return m?.fps != null ? { icon: <Gauge size={13} />, text: `${Math.round(m.fps)}`, title: "FPS" } : null;
    case "phone_battery": return m?.phone_battery_percent != null ? { icon: <Smartphone size={13} />, text: `${m.phone_battery_percent}%`, title: "Phone" } : null;
    case "microphone": return extra.mic == null ? null : { icon: extra.mic ? <MicOff size={13} /> : <Mic size={13} className="text-emerald-400" />, text: "", title: extra.mic ? "Microphone muted" : "Microphone on" };
    case "notifications": return extra.unread ? { icon: <Bell size={13} />, text: String(extra.unread), title: "Unread notifications" } : null;
    case "timer": return extra.timer != null ? { icon: <Timer size={13} />, text: mmss(extra.timer), title: "Timer" } : null;
    default: return null;
  }
}

export function Island({ theme, preview, animations = true }: { theme: Theme; preview?: boolean; animations?: boolean }) {
  const c = theme.island;
  const [open, setOpen] = useState(false);
  const metrics = useMetrics();
  const media = useNowPlaying(c.modules.includes("media") && !preview);
  const timer = useTimer();
  const [mic, setMic] = useState<boolean | null>(null);
  const [unread, setUnread] = useState(0);
  useEffect(() => {
    if (preview) return;
    const t = setInterval(() => {
      api.quickState().then((q) => setMic(q.audio.mic_muted)).catch(() => {});
      api.notifications({ unread_only: true }).then((n) => setUnread(n.length)).catch(() => {});
    }, 3000);
    return () => clearInterval(t);
  }, [preview]);
  const sp = spring(theme.motion, animations);
  const chips = c.modules.map((m) => [m, chip(m, metrics, { mic, unread, timer: timer.left })] as const).filter(([, x]) => x);
  const w = open ? c.expanded_width : c.collapsed_width;
  const bg = hexToRgba(c.surface.background, c.surface.opacity / 100);

  return (
    <div className={`flex w-full ${c.edge === "bottom" ? "items-end h-full" : "items-start"} justify-center`}>
      <motion.div
        data-testid="island"
        layout={animations}
        transition={sp}
        onMouseEnter={() => c.expand_on_hover && setOpen(true)}
        onMouseLeave={() => setOpen(false)}
        onClick={() => setOpen((o) => !o)}
        style={{ width: w, background: bg, borderRadius: open ? Math.max(c.surface.corner_radius, 24) : c.surface.corner_radius + 8, color: theme.palette.foreground, boxShadow: c.surface.glow ? `0 0 ${c.surface.glow}px ${hexToRgba(c.surface.glow_color, 0.6)}` : "0 8px 30px rgba(0,0,0,.4)" }}
        className="overflow-hidden cursor-default"
      >
        <motion.div layout="position" className="flex items-center gap-3 px-4 h-9 text-[12px]">
          {media && c.modules.includes("media") ? (
            <span className="flex items-center gap-2 min-w-0 flex-1"><Music size={13} style={{ color: theme.palette.accent }} /><span className="truncate">{media.title}{media.artist ? ` — ${media.artist}` : ""}</span>{media.playing && <Equalizer color={theme.palette.accent} on={animations} />}</span>
          ) : (
            <span className="flex-1 font-medium opacity-80">FRISTY</span>
          )}
          {chips.slice(0, open ? 0 : 3).map(([k, x]) => <span key={k} title={x!.title} className="flex items-center gap-1 tabular-nums opacity-90">{x!.icon}{x!.text}</span>)}
        </motion.div>
        <AnimatePresence>
          {open && (
            <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={sp} className="px-4 pb-4" onClick={(e) => e.stopPropagation()}>
              {media && (
                <div className="mb-3">
                  <div className="text-sm font-semibold truncate">{media.title || "Unknown title"}</div>
                  <div className="text-xs opacity-70 truncate">{media.artist}{media.album ? ` · ${media.album}` : ""}</div>
                  {media.duration_secs && media.position_secs != null && (
                    <div className="mt-2 h-1 rounded bg-white/15"><div className="h-1 rounded" style={{ width: `${(media.position_secs / media.duration_secs) * 100}%`, background: theme.palette.accent }} /></div>
                  )}
                  <div className="mt-2 flex justify-center gap-4">
                    <button aria-label="Previous" disabled={!media.can_prev} onClick={() => api.media("previous")} className="disabled:opacity-30"><SkipBack size={18} /></button>
                    <button aria-label="Play/pause" onClick={() => api.media("play_pause")}>{media.playing ? <Pause size={22} /> : <Play size={22} />}</button>
                    <button aria-label="Next" disabled={!media.can_next} onClick={() => api.media("next")} className="disabled:opacity-30"><SkipForward size={18} /></button>
                  </div>
                </div>
              )}
              <div className="grid grid-cols-3 gap-2">
                {chips.map(([k, x]) => (
                  <div key={k} className="rounded-xl bg-white/5 px-2 py-1.5 text-[11px]"><div className="flex items-center gap-1 opacity-70">{x!.icon}{x!.title}</div><div className="text-sm font-semibold tabular-nums">{x!.text || "●"}</div></div>
                ))}
              </div>
              {c.modules.includes("timer") && (
                <div className="mt-3 flex items-center gap-2 text-xs">
                  <Timer size={13} /> {timer.left != null ? <><span className="tabular-nums">{mmss(timer.left)}</span><button className="underline" onClick={timer.stop}>stop</button></> : [5, 15, 25].map((m) => <button key={m} className="rounded-md bg-white/10 px-2 py-0.5" onClick={() => timer.start(m * 60)}>{m}m</button>)}
                </div>
              )}
              {(c.modules.includes("downloads") || c.modules.includes("transfers") || c.modules.includes("recording") || c.modules.includes("claude_code") || c.modules.includes("remote_status")) && (
                <div className="mt-3 text-[11px] opacity-60 flex items-center gap-1"><Download size={12} />Downloads, recording, Claude Code and FRISTY Remote status appear here when a supported provider reports them.</div>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </motion.div>
    </div>
  );
}

function Equalizer({ color, on }: { color: string; on: boolean }) {
  if (!on) return <Circle size={6} fill={color} stroke="none" />;
  return (
    <span className="flex items-end gap-[2px] h-3" aria-hidden>
      {[0, 1, 2].map((i) => <motion.span key={i} className="w-[3px] rounded-sm" style={{ background: color }} animate={{ height: ["30%", "100%", "50%", "80%", "30%"] }} transition={{ repeat: Infinity, duration: 1.1, delay: i * 0.15 }} />)}
    </span>
  );
}
