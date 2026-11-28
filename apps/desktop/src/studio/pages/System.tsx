import { AlertTriangle, Bell, Columns2, Grid2x2, Image, Maximize2, MousePointer2, Pin, Play, Rows2, Square, Volume2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Badge, Button, Row, Section, Select, Slider, Toggle, Val } from "../../components/controls";
import { api } from "../../lib/api";
import { ext } from "../../lib/ext";
import { useMetrics, useWindows } from "../../lib/hooks";
import { fmtBytes, fmtPct, fmtUptime } from "../../lib/theme";
import type { MenuAction, MonitorInfo, Theme } from "../../lib/types";
import { QuickSettings } from "../../surfaces/Panels";
import { useStudio } from "../ctx";
import { DesktopPreview } from "../DesktopPreview";

export function DashboardPage({ go }: { go: (p: string) => void }) {
  const { boot, applied } = useStudio();
  const m = useMetrics(2000);
  const [usage, setUsage] = useState<{ self_cpu_percent: number | null; self_ram_bytes: number | null; surfaces: string[] } | null>(null);
  useEffect(() => { const f = () => api.resourceUsage().then(setUsage).catch(() => {}); f(); const t = setInterval(f, 3000); return () => clearInterval(t); }, []);
  const native = boot.caps.entries.filter((e) => e.support.kind === "native").length;
  const fristy = boot.caps.entries.filter((e) => e.support.kind === "fristy_component").length;
  const unsupported = boot.caps.entries.filter((e) => e.support.kind === "unsupported").length;
  return (
    <div>
      {boot.safe_mode && (
        <div className="mb-4 rounded-2xl border border-amber-500/40 bg-amber-500/10 p-4 flex gap-3">
          <AlertTriangle className="text-amber-300 shrink-0" />
          <div className="text-sm"><b>Safe mode.</b> {boot.start.mode === "rolled_back" ? "FRISTY failed to start several times, so your original Windows settings were restored automatically." : boot.start.forced_by_user ? "Safe mode was requested." : `FRISTY did not start cleanly ${boot.start.consecutive_failed_starts} times in a row.`} All FRISTY surfaces are off. <button className="underline" onClick={() => go("recovery")}>Open Recovery</button></div>
        </div>
      )}
      <div className="grid grid-cols-3 gap-4 mb-4">
        <div className="col-span-2"><DesktopPreview theme={applied} height={300} /></div>
        <Section title="This PC">
          <Row label="Windows"><span className="text-xs text-ink-200 text-right max-w-[220px]">{boot.windows}</span></Row>
          <Row label="FRISTY OS"><span className="text-xs">{boot.version}</span></Row>
          <Row label="Active theme"><span className="text-xs">{applied.name}</span></Row>
          <Row label="Capabilities"><span className="flex gap-1"><Badge tone="ok">{native} native</Badge><Badge tone="brand">{fristy} FRISTY</Badge><Badge tone="warn">{unsupported} n/a</Badge></span></Row>
          <Row label="Emergency restore"><kbd className="rounded bg-ink-700 px-1.5 py-0.5 text-[11px]">{boot.emergency_hotkey}</kbd></Row>
        </Section>
      </div>
      <div className="grid grid-cols-4 gap-3 mb-4">
        {[["CPU", fmtPct(m?.cpu_percent)], ["RAM", m?.ram_used_bytes != null ? `${fmtBytes(m.ram_used_bytes)} / ${fmtBytes(m.ram_total_bytes)}` : null], ["GPU", fmtPct(m?.gpu_percent)], ["Uptime", fmtUptime(m?.uptime_secs)],
          ["Network ↓", m?.net_rx_bytes_per_sec != null ? `${fmtBytes(m.net_rx_bytes_per_sec)}/s` : null], ["Battery", m?.battery_percent != null ? `${m.battery_percent}%` : null],
          ["FRISTY CPU", fmtPct(usage?.self_cpu_percent)], ["FRISTY RAM", usage?.self_ram_bytes != null ? fmtBytes(usage.self_ram_bytes) : null]].map(([k, v]) => (
          <div key={k} className="rounded-xl border border-ink-700 bg-ink-850 p-3"><div className="text-[11px] text-ink-300">{k}</div><div className="text-lg font-semibold"><Val v={v} /></div></div>
        ))}
      </div>
      <Section title="Get started">
        <div className="grid grid-cols-4 gap-2">
          {[["theme", "Pick a theme"], ["taskbar", "Design the taskbar"], ["desktop", "Place widgets"], ["ai", "Ask the AI Designer"], ["start", "Customize Start"], ["dock", "Add a dock"], ["phone", "Update from your phone"], ["recovery", "Backups & recovery"]].map(([p, l]) => (
            <Button key={p} variant="ghost" onClick={() => go(p)}>{l}</Button>
          ))}
        </div>
      </Section>
    </div>
  );
}

const ZONES: { label: string; icon: React.ReactNode; r: [number, number, number, number] }[] = [
  { label: "Left half", icon: <Columns2 size={14} />, r: [0, 0, 50, 100] }, { label: "Right half", icon: <Columns2 size={14} />, r: [50, 0, 50, 100] },
  { label: "Top half", icon: <Rows2 size={14} />, r: [0, 0, 100, 50] }, { label: "Bottom half", icon: <Rows2 size={14} />, r: [0, 50, 100, 50] },
  { label: "Left third", icon: <Grid2x2 size={14} />, r: [0, 0, 33.34, 100] }, { label: "Center third", icon: <Grid2x2 size={14} />, r: [33.33, 0, 33.34, 100] }, { label: "Right third", icon: <Grid2x2 size={14} />, r: [66.66, 0, 33.34, 100] },
  { label: "Top-left", icon: <Square size={14} />, r: [0, 0, 50, 50] }, { label: "Top-right", icon: <Square size={14} />, r: [50, 0, 50, 50] }, { label: "Bottom-left", icon: <Square size={14} />, r: [0, 50, 50, 50] }, { label: "Bottom-right", icon: <Square size={14} />, r: [50, 50, 50, 50] },
];

export function WindowsPage() {
  const wins = useWindows();
  const [mons, setMons] = useState<MonitorInfo[]>([]);
  const { toast } = useStudio();
  useEffect(() => { api.monitors().then(setMons).catch(() => {}); }, []);
  const snap = (hwnd: number, r: number[], mon = 0) => api.snapWindow(hwnd, mon, r[0], r[1], r[2], r[3]).catch((e) => toast(String(e), "bad"));
  return (
    <div>
      <Section title="Window switcher" desc="An alternative window switcher with search. Open it from the FRISTY taskbar or here.">
        <Button onClick={() => api.toggleSurface("switcher").catch((e) => toast(String(e), "bad"))}>Open window switcher</Button>
      </Section>
      <Section title="Monitors">{mons.length ? mons.map((m, i) => <Row key={m.handle} label={`${i + 1}. ${m.device}${m.primary ? " (primary)" : ""}`}><span className="text-xs text-ink-300">{m.bounds[2] - m.bounds[0]}×{m.bounds[3] - m.bounds[1]} · {Math.round((m.dpi / 96) * 100)}%</span></Row>) : <p className="text-xs text-ink-400">Monitor information is available in the desktop app.</p>}</Section>
      <Section title="Open windows" desc="Snap to layouts, keep on top, minimise or restore. FRISTY moves windows with standard Windows APIs; it never injects code into other apps.">
        {wins.length === 0 && <p className="text-xs text-ink-400">No windows (or running in browser preview).</p>}
        {wins.map((w) => (
          <div key={w.hwnd} className="rounded-xl bg-ink-800 p-2.5">
            <div className="flex items-center justify-between gap-2">
              <div className="min-w-0"><div className="text-[13px] truncate">{w.title}</div><div className="text-[11px] text-ink-400">{w.exe_name}{w.topmost ? " · always on top" : ""}{w.minimized ? " · minimized" : ""}</div></div>
              <div className="flex gap-1 shrink-0">
                <Button small variant="ghost" title="Always on top" onClick={() => api.windowAction(w.hwnd, w.topmost ? "topmost_off" : "topmost_on")}><Pin size={12} /></Button>
                <Button small variant="ghost" title="Maximize" onClick={() => api.windowAction(w.hwnd, "maximize")}><Maximize2 size={12} /></Button>
                <Button small variant="ghost" onClick={() => api.windowAction(w.hwnd, w.minimized ? "restore" : "minimize")}>{w.minimized ? "Restore" : "Minimize"}</Button>
              </div>
            </div>
            <div className="flex flex-wrap gap-1 mt-2">{ZONES.map((z) => <button key={z.label} onClick={() => snap(w.hwnd, z.r, Math.max(0, mons.findIndex((m) => m.handle === w.monitor)))} className="flex items-center gap-1 rounded-md bg-ink-700 px-2 py-0.5 text-[11px] hover:bg-ink-600">{z.icon}{z.label}</button>)}</div>
          </div>
        ))}
      </Section>
      <Section title="Title bars" desc="Windows supports the accent colour on title bars (Theme studio → Colours). Custom colours or shapes for other apps' title bars would require injecting code into them, which FRISTY never does.">
        <Badge tone="warn">Per-app title bar styling: not supported by Windows</Badge>
      </Section>
    </div>
  );
}

export function NotificationsPage() {
  const { settings, saveSettings, toast } = useStudio();
  const upd = (i: number, patch: Record<string, unknown>) => saveSettings({ ...settings, dnd: settings.dnd.map((d, j) => (j === i ? { ...d, ...patch } : d)) });
  const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  const parse = (s: string) => { const [h, m] = s.split(":").map(Number); return (h || 0) * 60 + (m || 0); };
  return (
    <div>
      <Section title="Notification center" desc="FRISTY's notification dashboard collects FRISTY, FRISTY ecosystem and FRISTY Remote (phone) notifications with history, search, filtering and grouping.">
        <div className="flex gap-2"><Button onClick={() => api.toggleSurface("notifications").catch((e) => toast(String(e), "bad"))}><Bell size={14} className="inline mr-1" />Open notification center</Button></div>
        <p className="text-[11px] text-ink-400">Other Windows apps' notifications: Windows only exposes them to packaged (MSIX) apps that the user grants notification access. This build is unpackaged, so those stay in the Windows notification center.</p>
      </Section>
      <Section title="Do Not Disturb profiles" desc="Critical security alerts (e.g. FRISTY Antivirus) always show.">
        {settings.dnd.map((d, i) => (
          <div key={i} className="rounded-xl bg-ink-800 p-3 space-y-2">
            <Toggle label={d.name} checked={d.enabled} onChange={(v) => upd(i, { enabled: v })} hint={d.schedule ? `Scheduled ${hm(d.schedule[0])}–${hm(d.schedule[1])}` : "Manual / gaming"} />
            {d.schedule && <Row label="Schedule"><input type="time" value={hm(d.schedule[0])} onChange={(e) => upd(i, { schedule: [parse(e.target.value), d.schedule![1]] })} className="rounded bg-ink-700 px-1 text-xs" /><input type="time" value={hm(d.schedule[1])} onChange={(e) => upd(i, { schedule: [d.schedule![0], parse(e.target.value)] })} className="rounded bg-ink-700 px-1 text-xs" /></Row>}
            <Select label="Still allow priority" value={(d.allow_priority_at_least ?? "none") as string} options={[{ value: "none", label: "Critical only" }, { value: "high", label: "High and above" }, { value: "normal", label: "Normal and above" }]} onChange={(v) => upd(i, { allow_priority_at_least: v === "none" ? null : v })} />
            <Row label="Allowed apps" hint="App ids, comma separated"><input className="rounded bg-ink-700 px-2 py-1 text-xs w-56" value={d.allow_apps.join(", ")} onChange={(e) => upd(i, { allow_apps: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} /></Row>
          </div>
        ))}
        <Button small variant="ghost" onClick={() => saveSettings({ ...settings, dnd: [...settings.dnd, { name: `Profile ${settings.dnd.length + 1}`, enabled: false, allow_apps: [], allow_priority_at_least: null, schedule: [9 * 60, 17 * 60] }] })}>Add scheduled profile</Button>
      </Section>
      <Section title="Notification sounds" desc="Set the Windows notification sound in Cursor & sounds."><span /></Section>
    </div>
  );
}

export function QuickPage() {
  const { applied } = useStudio();
  return (
    <div>
      <Section title="Quick settings" desc="Real system state. Controls Windows does not expose publicly (night light, brightness on laptop panels, focus) open the matching Windows Settings page instead of pretending.">
        <div className="h-[560px] w-[380px]" style={{ color: applied.palette.foreground }}><QuickSettings theme={applied} /></div>
      </Section>
    </div>
  );
}

export function CursorSoundPage() {
  const { settings, saveSettings, toast } = useStudio();
  const [schemes, setSchemes] = useState<string[]>([]);
  const [events, setEvents] = useState<{ event: string; label: string; path: string | null }[]>([]);
  const [size, setSize] = useState(32);
  const load = () => { ext.cursorSchemes().then(setSchemes).catch(() => {}); ext.soundEvents().then(setEvents).catch(() => {}); ext.cursorSize().then((s) => s && setSize(s)).catch(() => {}); };
  useEffect(load, []);
  return (
    <div>
      <Section title="Cursors" desc="Applies installed Windows cursor schemes per user. Your original cursors are backed up and can be restored in Recovery.">
        <Select label="Cursor scheme" value={""} options={[{ value: "", label: "Choose a scheme…" }, ...schemes.map((s) => ({ value: s, label: s }))]} onChange={(v) => v && ext.applyCursorScheme(v).then(() => toast(`Cursor scheme “${v}” applied`, "ok")).catch((e) => toast(String(e), "bad"))} />
        <Slider label="Cursor size" value={size} min={32} max={256} step={16} unit="px" onChange={setSize} />
        <Row label=""><Button small onClick={() => ext.setCursorSize(size).then(() => toast("Cursor size applied", "ok")).catch((e) => toast(String(e), "bad"))}><MousePointer2 size={12} className="inline mr-1" />Apply size</Button>
          <Button small variant="ghost" onClick={() => ext.restoreCursors().then(() => { toast("Windows default cursors restored", "ok"); load(); }).catch((e) => toast(String(e), "bad"))}>Restore Windows cursors</Button></Row>
        <Slider label="Pointer trails" value={settings.pointer_trails} min={0} max={16} onChange={(v) => saveSettings({ ...settings, pointer_trails: v })} hint="0 = off (Windows setting)" />
        <Toggle label="Cursor highlight & click visualisation" checked={settings.click_visualizer} onChange={(v) => saveSettings({ ...settings, click_visualizer: v, cursor_highlight: v })} hint="Not available yet — needs a global mouse hook; tracked in NEXT_STEPS.md" disabled />
        <p className="text-[11px] text-ink-400">Animated cursors (.ani) are supported when a scheme uses them. Cursor colour on Windows 11 is set in Settings → Accessibility → Mouse pointer.</p>
        <Button small variant="ghost" onClick={() => api.launch("ms-settings:easeofaccess-mousepointer")}>Open Windows pointer colour settings</Button>
      </Section>
      <Section title="System sounds" desc="Per-user Windows event sounds. Choose a .wav from Windows\\Media or an installed FRISTY sound pack.">
        {events.map((e) => (
          <Row key={e.event} label={e.label} hint={e.path ? e.path.split("\\").pop() : "(none)"}>
            {e.path && <Button small variant="ghost" title="Preview" onClick={() => ext.playSound(e.path!).catch((x) => toast(String(x), "bad"))}><Play size={12} /></Button>}
            <Button small variant="ghost" onClick={async () => { const p = await ext.pickFile("wav"); if (p) ext.setEventSound(e.event, p).then(() => { toast("Sound set", "ok"); load(); }).catch((x) => toast(String(x), "bad")); }}><Volume2 size={12} className="inline mr-1" />Choose</Button>
            <Button small variant="ghost" onClick={() => ext.setEventSound(e.event, "").then(load).catch((x) => toast(String(x), "bad"))}>None</Button>
          </Row>
        ))}
        {events.length === 0 && <p className="text-xs text-ink-400">Sound events are listed in the desktop app.</p>}
      </Section>
    </div>
  );
}

export function ContextMenuPage() {
  const { settings, saveSettings, toast } = useStudio();
  const [acts, setActs] = useState<MenuAction[]>(settings.context_menu);
  const save = async () => {
    try { const r = await api.saveContextMenu(acts); await saveSettings({ ...settings, context_menu: r }); toast("Context menu updated", "ok"); } catch (e) { toast(String(e), "bad"); }
  };
  const addOpenWith = async () => {
    const p = await ext.pickFile("exe");
    if (!p) return;
    const name = p.split("\\").pop()!.replace(/\.exe$/i, "");
    setActs([...acts, { id: `open-${name.toLowerCase().replace(/[^a-z0-9]/g, "").slice(0, 30) || "app"}`, label: `Open with ${name}`, targets: ["files"], kind: { type: "open_with", exe_path: p }, icon: null, enabled: true }]);
  };
  return (
    <div>
      <Section title="Explorer context menu" desc="Entries appear under “Show more options” on Windows 11 (the top-level menu requires a packaged shell extension). Commands are generated from fixed action types — no custom command lines, no shells, no admin rights." right={<Button onClick={save}>Save</Button>}>
        {acts.map((a, i) => (
          <div key={a.id} className="rounded-xl bg-ink-800 p-2.5">
            <Toggle label={a.label} checked={a.enabled} onChange={(v) => setActs(acts.map((x, j) => (j === i ? { ...x, enabled: v } : x)))} hint={`${a.kind.type.replace(/_/g, " ")} · ${a.targets.join(", ")}`} />
            <div className="flex gap-2 mt-1">
              <input aria-label="Label" className="rounded bg-ink-700 px-2 py-1 text-xs flex-1" value={a.label} onChange={(e) => setActs(acts.map((x, j) => (j === i ? { ...x, label: e.target.value.replace(/"/g, "").slice(0, 80) } : x)))} />
              {a.kind.type === "open_with" && <Button small variant="ghost" onClick={() => setActs(acts.filter((_, j) => j !== i))}>Remove</Button>}
            </div>
          </div>
        ))}
        <Button small variant="ghost" onClick={addOpenWith}>Add “Open with…” for an app</Button>
      </Section>
    </div>
  );
}

export function WallpaperPage() {
  const { draft, set, settings, saveSettings, toast } = useStudio();
  const [lib, setLib] = useState<{ resource: string; name: string; kind: string }[]>([]);
  const load = () => ext.wallpapers().then(setLib).catch(() => {});
  useEffect(() => { load(); }, []);
  const imp = async () => {
    const p = await ext.pickFile("wallpaper");
    if (!p) return;
    try { await ext.importWallpaper(p); toast("Imported into your FRISTY library", "ok"); load(); } catch (e) { toast(String(e), "bad"); }
  };
  const choose = (w: { resource: string; kind: string }) => {
    if (w.kind === "image") { set("native.wallpaper", w.resource); set("wallpaper", w.resource); }
    else set("wallpaper", w.resource);
  };
  return (
    <div>
      <DesktopPreview height={220} />
      <Section title="Library" desc="Static images are set through Windows' own per-monitor wallpaper API. Video, animated and HTML/WebGL wallpapers are rendered by FRISTY behind the desktop icons." right={<Button small onClick={imp}><Image size={12} className="inline mr-1" />Import</Button>}>
        <div className="grid grid-cols-4 gap-2">
          {lib.map((w) => (
            <button key={w.resource} onClick={() => choose(w)} className={`rounded-xl border p-2 text-left text-xs ${draft.wallpaper === w.resource ? "border-brand-400" : "border-ink-600"}`}>
              <div className="font-medium truncate">{w.name}</div><Badge>{w.kind}</Badge>
            </button>
          ))}
          {lib.length === 0 && <p className="col-span-4 text-xs text-ink-400">Import images, videos (.mp4/.webm), animated images or HTML wallpaper packages.</p>}
        </div>
      </Section>
      <Section title="Live wallpapers">
        <Toggle label="Allow FRISTY to draw behind desktop icons" checked={settings.plan.allow_live_wallpaper_layer} onChange={(v) => saveSettings({ ...settings, plan: { ...settings.plan, allow_live_wallpaper_layer: v } })} hint="Uses the desktop layer technique other wallpaper tools use (undocumented, non-invasive). Turn off to stop instantly." />
        <Toggle label="Pause in fullscreen apps and games" checked={settings.gaming.pause_wallpaper_in_fullscreen} onChange={(v) => saveSettings({ ...settings, gaming: { ...settings.gaming, pause_wallpaper_in_fullscreen: v } })} />
        <p className="text-[11px] text-ink-400">Interactive (HTML/WebGL) wallpapers run in a sandboxed frame with no access to FRISTY, your files or the network unless the package declares specific hosts.</p>
      </Section>
    </div>
  );
}

export type { Theme };
