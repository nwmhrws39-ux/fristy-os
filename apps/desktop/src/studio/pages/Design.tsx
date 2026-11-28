import { ArrowDown, ArrowUp, Download, Eye, EyeOff, Plus, Trash2, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Badge, Button, ColorInput, Row, Section, Segmented, Select, Slider, Toggle } from "../../components/controls";
import { api } from "../../lib/api";
import { contrast } from "../../lib/theme";
import type { IslandModule, StartSection, Theme, WidgetInstance, WidgetKind } from "../../lib/types";
import { WIDGET_CATALOG, WidgetFrame } from "../../surfaces/Widgets";
import { useStudio } from "../ctx";
import { DesktopPreview, SAMPLE_WINDOWS } from "../DesktopPreview";
import { Taskbar } from "../../surfaces/Taskbar";
import { SurfaceEditor } from "../SurfaceEditor";

const Preview = ({ start, actualTaskbar }: { start?: boolean; actualTaskbar?: boolean }) => {
  const { draft } = useStudio();
  const t = draft.taskbar;
  const vertical = t.edge === "left" || t.edge === "right";
  return (
    <div className="sticky top-0 z-10 -mx-1 mb-4 bg-ink-900/95 pb-3 pt-1 backdrop-blur">
      <DesktopPreview showStart={start} height={actualTaskbar ? 250 : 330} />
      {actualTaskbar && t.use_fristy_taskbar && (
        <div className="mt-3 rounded-xl p-3" style={{ background: `linear-gradient(135deg, ${draft.palette.primary}55, ${draft.palette.background})` }}>
          <div className="text-[10px] text-ink-300 mb-1.5">Actual size</div>
          <div style={vertical ? { width: t.height, height: 360 } : { height: t.height, width: "100%" }}><Taskbar theme={{ ...draft, taskbar: { ...t, style: t.style === "full_width" ? "full_width" : t.style } }} windows={SAMPLE_WINDOWS} pinned={[]} preview /></div>
        </div>
      )}
    </div>
  );
};

export function TaskbarPage() {
  const { draft, set, settings, saveSettings } = useStudio();
  const t = draft.taskbar;
  return (
    <div>
      <Preview actualTaskbar />
      <Section title="Which taskbar?" desc="Windows' own taskbar supports only a few settings. The FRISTY taskbar is an independent window that adds every option below. The Windows taskbar is never removed or modified on disk.">
        <Toggle label="Use the FRISTY taskbar" checked={t.use_fristy_taskbar} onChange={(v) => set("taskbar.use_fristy_taskbar", v)} hint="Supports top/side positions, any colour, blur, floating & segmented styles" />
        {t.use_fristy_taskbar && (
          <Toggle label="Hide the Windows taskbar while FRISTY's is running" checked={settings.plan.allow_hide_native_taskbar} onChange={(v) => saveSettings({ ...settings, plan: { ...settings.plan, allow_hide_native_taskbar: v } })}
            hint="Reversible: it is shown again on exit, on crash (watchdog) and with Ctrl+Alt+Shift+F12" />
        )}
      </Section>
      <Section title="Windows taskbar (native settings)">
        <Segmented label="Icon alignment" value={draft.native.taskbar_alignment ?? "center"} options={[{ value: "left", label: "Left" }, { value: "center", label: "Center" }]} onChange={(v) => set("native.taskbar_alignment", v)} />
        <Toggle label="Automatically hide" checked={!!draft.native.taskbar_auto_hide} onChange={(v) => set("native.taskbar_auto_hide", v)} />
        <Toggle label="Accent colour on Start and taskbar" checked={!!draft.native.accent_on_taskbar} onChange={(v) => set("native.accent_on_taskbar", v)} hint="Windows requires dark Windows mode for this" />
        <Toggle label="Transparency effects" checked={draft.native.transparency_effects ?? true} onChange={(v) => set("native.transparency_effects", v)} />
      </Section>
      {t.use_fristy_taskbar && (
        <>
          <Section title="Layout">
            <Segmented label="Position" value={t.edge} options={[{ value: "bottom", label: "Bottom" }, { value: "top", label: "Top" }, { value: "left", label: "Left" }, { value: "right", label: "Right" }]} onChange={(v) => set("taskbar.edge", v)} />
            <Segmented label="Style" value={t.style} options={[{ value: "full_width", label: "Full width" }, { value: "floating", label: "Floating" }, { value: "segmented", label: "Segmented" }, { value: "compact", label: "Compact" }]} onChange={(v) => set("taskbar.style", v)} />
            <Segmented label="Icon alignment" value={t.alignment} options={[{ value: "left", label: "Left" }, { value: "center", label: "Center" }, { value: "right", label: "Right" }]} onChange={(v) => set("taskbar.alignment", v)} />
            <Slider label="Height (thickness)" value={t.height} min={24} max={96} unit="px" onChange={(v) => set("taskbar.height", v)} />
            {t.style !== "full_width" && <Slider label="Width" value={t.width_percent} min={30} max={100} unit="%" onChange={(v) => set("taskbar.width_percent", v)} />}
            {t.style !== "full_width" && <Slider label="Distance from edge" value={t.margin} min={0} max={48} unit="px" onChange={(v) => set("taskbar.margin", v)} />}
            <Slider label="Icon size" value={t.icon_size} min={16} max={64} unit="px" onChange={(v) => set("taskbar.icon_size", v)} />
            <Slider label="Icon spacing" value={t.icon_spacing} min={0} max={32} unit="px" onChange={(v) => set("taskbar.icon_spacing", v)} />
            <Toggle label="Automatically hide" checked={t.auto_hide} onChange={(v) => set("taskbar.auto_hide", v)} hint="When off, FRISTY reserves the screen edge so maximised windows don't cover the bar" />
            <Toggle label="Show on all monitors" checked={t.show_on_all_monitors} onChange={(v) => set("taskbar.show_on_all_monitors", v)} />
          </Section>
          <SurfaceEditor path="taskbar.surface" />
          <Section title="Buttons & animations">
            <Select label="Hover animation" value={t.hover_animation} options={["none", "lift", "scale", "glow", "bounce"].map((v) => ({ value: v as any, label: v }))} onChange={(v) => set("taskbar.hover_animation", v)} />
            <Select label="App opening animation" value={t.open_animation} options={["none", "pop", "bounce", "fade"].map((v) => ({ value: v as any, label: v }))} onChange={(v) => set("taskbar.open_animation", v)} />
            <Select label="Running indicator" value={t.indicator} options={["none", "dot", "line", "pill"].map((v) => ({ value: v as any, label: v }))} onChange={(v) => set("taskbar.indicator", v)} />
            <ColorInput label="Indicator colour" value={t.indicator_color ?? draft.palette.accent} onChange={(v) => set("taskbar.indicator_color", v)} allowAlpha={false} />
            <Toggle label="Window count badges" checked={t.show_badges} onChange={(v) => set("taskbar.show_badges", v)} />
            <Toggle label="Group windows of the same app" checked={t.group_windows} onChange={(v) => set("taskbar.group_windows", v)} />
            <Toggle label="Show labels" checked={t.show_labels} onChange={(v) => set("taskbar.show_labels", v)} />
          </Section>
          <Section title="Clock & system tray">
            <Toggle label="Show system tray" checked={t.show_tray} onChange={(v) => set("taskbar.show_tray", v)} />
            <Slider label="Tray icon size" value={t.tray_icon_size} min={12} max={32} unit="px" onChange={(v) => set("taskbar.tray_icon_size", v)} />
            <Toggle label="24-hour clock" checked={t.clock.twenty_four_hour} onChange={(v) => set("taskbar.clock.twenty_four_hour", v)} />
            <Toggle label="Show seconds" checked={t.clock.show_seconds} onChange={(v) => set("taskbar.clock.show_seconds", v)} />
            <Toggle label="Show date" checked={t.clock.show_date} onChange={(v) => set("taskbar.clock.show_date", v)} />
            <Slider label="Clock font size" value={t.clock.font_size} min={8} max={32} unit="px" onChange={(v) => set("taskbar.clock.font_size", v)} />
          </Section>
        </>
      )}
    </div>
  );
}

const ALL_SECTIONS: { id: StartSection; label: string }[] = [
  { id: "search", label: "Search" }, { id: "ai_search", label: "AI search" }, { id: "pinned", label: "Pinned apps" }, { id: "all_apps", label: "All apps" },
  { id: "categories", label: "App categories" }, { id: "recent", label: "Recently opened" }, { id: "recent_files", label: "Recent files" }, { id: "folders", label: "Folders" },
  { id: "fristy_apps", label: "FRISTY apps" }, { id: "system_info", label: "System information" }, { id: "profile", label: "User profile" }, { id: "power", label: "Power controls" },
];

export function StartPage() {
  const { draft, set } = useStudio();
  const s = draft.start_menu;
  const move = (i: number, d: number) => {
    const a = [...s.sections];
    const j = i + d;
    if (j < 0 || j >= a.length) return;
    [a[i], a[j]] = [a[j], a[i]];
    set("start_menu.sections", a);
  };
  return (
    <div>
      <Preview start />
      <Section title="FRISTY Start menu" desc="An independent launcher opened from the FRISTY taskbar's Start button. The Windows Start menu stays available (Win key).">
        <Toggle label="Enable FRISTY Start menu" checked={s.enabled} onChange={(v) => set("start_menu.enabled", v)} />
        <Select label="Style" value={s.layout} options={[{ value: "windows11", label: "Windows 11 style" }, { value: "windows10", label: "Windows 10 style" }, { value: "launcher", label: "macOS-inspired launcher" }, { value: "fullscreen", label: "Fullscreen" }, { value: "compact", label: "Compact" }]} onChange={(v) => set("start_menu.layout", v)} />
        <Segmented label="Layout" value={s.grid ? "grid" : "list"} options={[{ value: "grid", label: "Grid" }, { value: "list", label: "List" }]} onChange={(v) => set("start_menu.grid", v === "grid")} />
        {s.grid && <Slider label="Columns" value={s.columns} min={3} max={10} onChange={(v) => set("start_menu.columns", v)} />}
        <Slider label="Width" value={s.width} min={320} max={1600} unit="px" step={10} onChange={(v) => set("start_menu.width", v)} />
        <Slider label="Height" value={s.height} min={320} max={1200} unit="px" step={10} onChange={(v) => set("start_menu.height", v)} />
      </Section>
      <Section title="Components" desc="Show, hide and reorder what appears in the menu.">
        {s.sections.map((id, i) => (
          <Row key={id} label={ALL_SECTIONS.find((x) => x.id === id)?.label ?? id}>
            <Button small variant="ghost" onClick={() => move(i, -1)} title="Move up"><ArrowUp size={14} /></Button>
            <Button small variant="ghost" onClick={() => move(i, 1)} title="Move down"><ArrowDown size={14} /></Button>
            <Button small variant="ghost" onClick={() => set("start_menu.sections", s.sections.filter((x) => x !== id))} title="Hide"><EyeOff size={14} /></Button>
          </Row>
        ))}
        <div className="flex flex-wrap gap-1 pt-2">{ALL_SECTIONS.filter((x) => !s.sections.includes(x.id)).map((x) => (
          <Button key={x.id} small variant="ghost" onClick={() => set("start_menu.sections", [...s.sections, x.id])}><Eye size={12} className="inline mr-1" />{x.label}</Button>
        ))}</div>
        <Row label="Folders" hint="Known folders shown as shortcuts">
          <input className="rounded-lg bg-ink-700 px-2 py-1 text-xs w-64" value={s.folders.join(", ")} onChange={(e) => set("start_menu.folders", e.target.value.split(",").map((x) => x.trim()).filter(Boolean))} />
        </Row>
      </Section>
      <SurfaceEditor path="start_menu.surface" />
    </div>
  );
}

export function DockPage() {
  const { draft, set, settings, saveSettings, toast } = useStudio();
  const d = draft.dock;
  const [path, setPath] = useState("");
  return (
    <div>
      <Preview />
      <Section title="FRISTY Dock" desc="A macOS-inspired dock that works alongside the Windows taskbar or the FRISTY taskbar.">
        <Toggle label="Enable dock" checked={d.enabled} onChange={(v) => set("dock.enabled", v)} />
        <Segmented label="Position" value={d.edge} options={[{ value: "bottom", label: "Bottom" }, { value: "top", label: "Top" }, { value: "left", label: "Left" }, { value: "right", label: "Right" }]} onChange={(v) => set("dock.edge", v)} />
        <Slider label="Icon size" value={d.icon_size} min={24} max={128} unit="px" onChange={(v) => set("dock.icon_size", v)} />
        <Slider label="Magnification" value={d.magnification} min={100} max={250} unit="%" onChange={(v) => set("dock.magnification", v)} />
        <Slider label="Spacing" value={d.spacing} min={0} max={48} unit="px" onChange={(v) => set("dock.spacing", v)} />
        <Toggle label="Automatically hide" checked={d.auto_hide} onChange={(v) => set("dock.auto_hide", v)} />
        <Toggle label="Show running apps" checked={d.show_running} onChange={(v) => set("dock.show_running", v)} />
      </Section>
      <Section title="Dock apps" desc="Drag order is the order shown. Add an app by its .exe path or pick from running windows.">
        {settings.dock_apps.map((a, i) => (
          <Row key={a} label={a.split("\\").pop() ?? a} hint={a}>
            <Button small variant="ghost" onClick={() => { const x = [...settings.dock_apps]; if (i > 0) [x[i - 1], x[i]] = [x[i], x[i - 1]]; saveSettings({ ...settings, dock_apps: x }); }}><ArrowUp size={14} /></Button>
            <Button small variant="ghost" onClick={() => saveSettings({ ...settings, dock_apps: settings.dock_apps.filter((x) => x !== a) })}><Trash2 size={14} /></Button>
          </Row>
        ))}
        <div className="flex gap-2">
          <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="C:\\Program Files\\App\\app.exe" className="flex-1 rounded-lg bg-ink-700 px-2 py-1.5 text-xs" />
          <Button small onClick={() => { if (!/^[a-z]:\\.+\.exe$/i.test(path)) return toast("Enter a full path to an .exe", "bad"); saveSettings({ ...settings, dock_apps: [...settings.dock_apps, path] }); setPath(""); }}><Plus size={14} /></Button>
          <Button small variant="ghost" onClick={async () => { const w = await api.windows(); const exes = [...new Set(w.map((x) => x.exe_path).filter(Boolean) as string[])]; saveSettings({ ...settings, dock_apps: [...new Set([...settings.dock_apps, ...exes])].slice(0, 30) }); }}>Add running apps</Button>
        </div>
      </Section>
      <SurfaceEditor path="dock.surface" />
    </div>
  );
}

const MODULES: { id: IslandModule; label: string; note?: string }[] = [
  { id: "media", label: "Now playing & media controls" }, { id: "cpu", label: "CPU usage" }, { id: "gpu", label: "GPU usage" }, { id: "ram", label: "RAM usage" },
  { id: "fps", label: "FPS", note: "needs a provider" }, { id: "microphone", label: "Microphone status" }, { id: "timer", label: "Timers" }, { id: "notifications", label: "Notifications" },
  { id: "phone_battery", label: "Phone battery", note: "FRISTY PC Remote" }, { id: "downloads", label: "Active downloads", note: "provider" }, { id: "transfers", label: "File transfers", note: "provider" },
  { id: "recording", label: "Screen recording", note: "provider" }, { id: "claude_code", label: "Claude Code activity", note: "provider" }, { id: "remote_status", label: "FRISTY Remote status" },
];

export function IslandPage() {
  const { draft, set } = useStudio();
  const c = draft.island;
  return (
    <div>
      <Preview />
      <Section title="Dynamic Island" desc="A floating pill that expands to show live activity. Modules only show real data; a module without a data source stays hidden.">
        <Toggle label="Enable Dynamic Island" checked={c.enabled} onChange={(v) => set("island.enabled", v)} />
        <Segmented label="Position" value={c.edge === "bottom" ? "bottom" : "top"} options={[{ value: "top", label: "Top" }, { value: "bottom", label: "Bottom" }]} onChange={(v) => set("island.edge", v)} />
        <Slider label="Horizontal offset" value={c.offset_percent} min={-50} max={50} unit="%" onChange={(v) => set("island.offset_percent", v)} />
        <Slider label="Collapsed width" value={c.collapsed_width} min={120} max={600} unit="px" onChange={(v) => set("island.collapsed_width", v)} />
        <Slider label="Expanded width" value={c.expanded_width} min={200} max={900} unit="px" onChange={(v) => set("island.expanded_width", v)} />
        <Toggle label="Expand on hover" checked={c.expand_on_hover} onChange={(v) => set("island.expand_on_hover", v)} />
      </Section>
      <Section title="Displayed information">
        {MODULES.map((m) => (
          <Toggle key={m.id} label={m.label} hint={m.note} checked={c.modules.includes(m.id)} onChange={(on) => set("island.modules", on ? [...c.modules, m.id] : c.modules.filter((x) => x !== m.id))} />
        ))}
      </Section>
      <SurfaceEditor path="island.surface" />
    </div>
  );
}

/** Desktop designer: drag widgets on a scaled monitor with grid snapping. */
export function DesktopPage() {
  const { draft, set } = useStudio();
  const [grid, setGrid] = useState(20);
  const [sel, setSel] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);
  const W = 1920, H = 1080, scale = 0.42;
  const widgets = draft.widgets;
  const upd = (id: string, patch: Partial<WidgetInstance>) => set("widgets", widgets.map((w) => (w.id === id ? { ...w, ...patch } : w)));
  const snap = (v: number) => (grid > 0 ? Math.round(v / grid) * grid : Math.round(v));
  const startDrag = (e: React.PointerEvent, w: WidgetInstance, mode: "move" | "resize") => {
    e.preventDefault();
    setSel(w.id);
    const sx = e.clientX, sy = e.clientY, ox = mode === "move" ? w.x : w.width, oy = mode === "move" ? w.y : w.height;
    const mv = (ev: PointerEvent) => {
      const dx = (ev.clientX - sx) / scale, dy = (ev.clientY - sy) / scale;
      if (mode === "move") upd(w.id, { x: Math.max(0, Math.min(W - w.width, snap(ox + dx))), y: Math.max(0, Math.min(H - w.height, snap(oy + dy))) });
      else upd(w.id, { width: Math.max(80, Math.min(1200, snap(ox + dx))), height: Math.max(60, Math.min(1200, snap(oy + dy))) });
    };
    const upf = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", upf); };
    window.addEventListener("pointermove", mv);
    window.addEventListener("pointerup", upf);
  };
  const add = (k: WidgetKind) => {
    const c = WIDGET_CATALOG.find((x) => x.kind === k)!;
    const id = `${k.replace(/_/g, "-")}-${Date.now().toString(36)}`;
    set("widgets", [...widgets, { id, kind: k, monitor: 0, x: snap(60 + (widgets.length % 6) * 40), y: snap(60 + (widgets.length % 6) * 30), width: c.w, height: c.h, accent: null, surface: null, settings: {} }]);
    setSel(id);
  };
  const autoArrange = () => {
    let x = 40, y = 40, row = 0;
    set("widgets", widgets.map((w) => {
      if (x + w.width > W - 40) { x = 40; y += row + grid; row = 0; }
      const r = { ...w, x: snap(x), y: snap(y) };
      x += w.width + grid; row = Math.max(row, w.height);
      return r;
    }));
  };
  const s = widgets.find((w) => w.id === sel);
  const metrics = null;
  return (
    <div>
      <Section title="Desktop studio" desc="Drag widgets to position them, drag the corner to resize. Changes are previewed here and applied with Review & apply." right={<div className="flex gap-2"><Button small variant="ghost" onClick={autoArrange}>Auto-arrange</Button></div>}>
        <Slider label="Grid snapping" value={grid} min={0} max={80} step={5} unit="px" onChange={setGrid} hint="0 disables snapping" />
        <div ref={ref} className="relative overflow-hidden rounded-xl border border-ink-600" style={{ width: W * scale, height: H * scale, background: `linear-gradient(160deg, ${draft.palette.background}, #000)`, backgroundImage: grid ? `linear-gradient(${draft.palette.foreground}10 1px, transparent 1px), linear-gradient(90deg, ${draft.palette.foreground}10 1px, transparent 1px)` : undefined, backgroundSize: grid ? `${grid * scale}px ${grid * scale}px` : undefined }} onPointerDown={() => setSel(null)}>
          {widgets.map((w) => (
            <div key={w.id} className={`absolute ${sel === w.id ? "ring-2 ring-brand-400" : ""}`} style={{ left: w.x * scale, top: w.y * scale, width: w.width * scale, height: w.height * scale, cursor: "move" }} onPointerDown={(e) => { e.stopPropagation(); startDrag(e, w, "move"); }}>
              <div style={{ width: w.width, height: w.height, transform: `scale(${scale})`, transformOrigin: "0 0", pointerEvents: "none", color: draft.palette.foreground }}><WidgetFrame w={w} theme={draft} metrics={metrics} preview /></div>
              <div className="absolute -right-1 -bottom-1 h-3 w-3 rounded-sm bg-brand-500 cursor-se-resize" onPointerDown={(e) => { e.stopPropagation(); startDrag(e, w, "resize"); }} />
            </div>
          ))}
          {widgets.length === 0 && <div className="absolute inset-0 grid place-items-center text-sm text-ink-300">Add widgets from the list below</div>}
        </div>
      </Section>
      {s && (
        <Section title={`Selected: ${WIDGET_CATALOG.find((c) => c.kind === s.kind)?.name}`} right={<Button small variant="danger" onClick={() => { set("widgets", widgets.filter((w) => w.id !== s.id)); setSel(null); }}><Trash2 size={14} /></Button>}>
          <Row label="Position"><span className="text-xs tabular-nums text-ink-300">{s.x}, {s.y} · {s.width}×{s.height}</span></Row>
          <Slider label="Monitor" value={s.monitor} min={0} max={3} onChange={(v) => upd(s.id, { monitor: v })} />
          <ColorInput label="Accent colour" value={s.accent ?? draft.palette.accent} onChange={(v) => upd(s.id, { accent: v })} allowAlpha={false} />
          {s.kind === "countdown" && (<>
            <Row label="Label"><input className="rounded bg-ink-700 px-2 py-1 text-xs" value={String(s.settings.label ?? "")} onChange={(e) => upd(s.id, { settings: { ...s.settings, label: e.target.value.slice(0, 60) } })} /></Row>
            <Row label="Target date"><input type="datetime-local" className="rounded bg-ink-700 px-2 py-1 text-xs" value={String(s.settings.target ?? "")} onChange={(e) => upd(s.id, { settings: { ...s.settings, target: e.target.value } })} /></Row>
          </>)}
          {s.kind === "digital_clock" && <Toggle label="Show seconds" checked={!!s.settings.seconds} onChange={(v) => upd(s.id, { settings: { ...s.settings, seconds: v } })} />}
        </Section>
      )}
      <Section title="Add widgets" desc="Every hardware widget shows only values Windows actually reports; anything unavailable is labelled as such.">
        <div className="grid grid-cols-3 gap-2">
          {WIDGET_CATALOG.map((c) => <button key={c.kind} onClick={() => add(c.kind)} className="rounded-lg bg-ink-700 hover:bg-ink-600 px-3 py-2 text-left text-xs flex items-center gap-2"><Plus size={12} />{c.name}</button>)}
        </div>
      </Section>
      <Section title="Windows desktop icons" desc="Icon size and spacing of Explorer's own desktop are stored in undocumented Explorer state that only takes effect after Explorer restarts; FRISTY does not change them. Use View → Icon size on the desktop, or hide desktop icons and use FRISTY shortcut widgets.">
        <Badge tone="warn">Not modified by FRISTY — see WINDOWS_COMPATIBILITY.md</Badge>
      </Section>
    </div>
  );
}

export function ThemePage() {
  const { draft, set, replaceDraft, toast, applied } = useStudio();
  const [presets, setPresets] = useState<Theme[]>([]);
  const [mine, setMine] = useState<Theme[]>([]);
  const fileRef = useRef<HTMLInputElement>(null);
  useEffect(() => { api.presets().then(setPresets); api.userThemes().then(setMine).catch(() => {}); }, []);
  const pal = draft.palette;
  const c = contrast(pal.foreground, pal.background);
  const allSurfaces = (k: string, v: unknown) => ["taskbar", "start_menu", "dock"].forEach((s) => set(`${s}.surface.${k}`, v));
  const exportTheme = () => {
    const blob = new Blob([JSON.stringify(draft, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = `${draft.id || "theme"}.fristy-theme.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  };
  const importTheme = async (f: File) => {
    if (f.size > 512 * 1024) return toast("Theme files are limited to 512 KB", "bad");
    try {
      const v = await api.importTheme(await f.text());
      replaceDraft(v.theme);
      toast(v.issues.length ? `Imported with ${v.issues.length} correction(s)` : "Theme imported — review and apply", v.issues.length ? "info" : "ok");
    } catch (e) { toast(`Import failed: ${e}`, "bad"); }
  };
  const card = (t: Theme) => (
    <button key={t.id} onClick={() => replaceDraft({ ...t, widgets: draft.widgets.length ? draft.widgets : t.widgets })} className={`rounded-xl border p-2 text-left transition hover:border-brand-400 ${draft.id === t.id ? "border-brand-400" : "border-ink-600"}`}>
      <div className="h-14 rounded-lg mb-1.5 relative overflow-hidden" style={{ background: `linear-gradient(135deg, ${t.palette.primary}, ${t.palette.background})` }}>
        <div className="absolute bottom-1 left-1 right-1 h-2.5 rounded" style={{ background: t.taskbar.surface.background, opacity: Math.max(0.3, t.taskbar.surface.opacity / 100) }} />
      </div>
      <div className="text-xs font-medium truncate">{t.name}</div>
    </button>
  );
  return (
    <div>
      <Preview />
      <Section title="Built-in themes" desc="Pick a starting point. All built-in themes use original FRISTY artwork.">
        <div className="grid grid-cols-5 gap-2">{presets.map(card)}</div>
      </Section>
      {mine.length > 0 && <Section title="My themes"><div className="grid grid-cols-5 gap-2">{mine.map(card)}</div></Section>}
      <Section title="Theme details" right={<div className="flex gap-2">
        <Button small variant="ghost" onClick={() => fileRef.current?.click()}><Upload size={12} className="inline mr-1" />Import</Button>
        <Button small variant="ghost" onClick={exportTheme}><Download size={12} className="inline mr-1" />Export</Button>
        <Button small onClick={() => api.saveUserTheme({ ...draft, id: draft.id === applied.id && draft.author === "FRISTY" ? `my-${draft.id}` : draft.id, author: draft.author === "FRISTY" ? "You" : draft.author }).then((t) => { setMine((m) => [t, ...m.filter((x) => x.id !== t.id)]); toast("Saved to My themes", "ok"); }).catch((e) => toast(String(e), "bad"))}>Save theme</Button>
        <input ref={fileRef} type="file" accept=".json,application/json" hidden onChange={(e) => e.target.files?.[0] && importTheme(e.target.files[0])} />
      </div>}>
        <Row label="Name"><input value={draft.name} onChange={(e) => set("name", e.target.value)} className="rounded-lg bg-ink-700 px-2 py-1 text-xs w-56" /></Row>
        <Row label="Theme id" hint="letters, digits, - and _"><input value={draft.id} onChange={(e) => set("id", e.target.value.replace(/[^a-z0-9_-]/gi, "").slice(0, 64))} className="rounded-lg bg-ink-700 px-2 py-1 text-xs w-56" /></Row>
      </Section>
      <Section title="Colours" desc={<>Text contrast {c.toFixed(1)}:1 {c < 4.5 ? <Badge tone="warn">below WCAG AA 4.5:1</Badge> : <Badge tone="ok">readable</Badge>}</>}>
        <ColorInput label="Primary" value={pal.primary} onChange={(v) => set("palette.primary", v)} allowAlpha={false} />
        <ColorInput label="Secondary" value={pal.secondary} onChange={(v) => set("palette.secondary", v)} allowAlpha={false} />
        <ColorInput label="Accent" value={pal.accent} onChange={(v) => set("palette.accent", v)} allowAlpha={false} />
        <ColorInput label="Background" value={pal.background} onChange={(v) => set("palette.background", v)} allowAlpha={false} />
        <ColorInput label="Text" value={pal.foreground} onChange={(v) => set("palette.foreground", v)} allowAlpha={false} />
        <Toggle label="Dark mode (FRISTY surfaces)" checked={pal.dark_mode} onChange={(v) => set("palette.dark_mode", v)} />
        <Toggle label="Use primary as Windows accent colour" checked={draft.native.accent_color != null} onChange={(v) => set("native.accent_color", v ? pal.primary : null)} />
        <Segmented label="Windows app mode" value={draft.native.apps_dark_mode == null ? "keep" : draft.native.apps_dark_mode ? "dark" : "light"} options={[{ value: "keep", label: "Keep" }, { value: "dark", label: "Dark" }, { value: "light", label: "Light" }]} onChange={(v) => set("native.apps_dark_mode", v === "keep" ? null : v === "dark")} />
        <Segmented label="Windows system mode" value={draft.native.system_dark_mode == null ? "keep" : draft.native.system_dark_mode ? "dark" : "light"} options={[{ value: "keep", label: "Keep" }, { value: "dark", label: "Dark" }, { value: "light", label: "Light" }]} onChange={(v) => set("native.system_dark_mode", v === "keep" ? null : v === "dark")} />
        <Toggle label="Accent colour on title bars" checked={!!draft.native.accent_on_title_bars} onChange={(v) => set("native.accent_on_title_bars", v)} />
      </Section>
      <Section title="All FRISTY surfaces" desc="Adjust taskbar, Start menu and dock together.">
        <Slider label="Transparency" value={draft.taskbar.surface.opacity} min={0} max={100} unit="%" onChange={(v) => allSurfaces("opacity", v)} />
        <Slider label="Blur intensity" value={draft.taskbar.surface.blur} min={0} max={64} unit="px" onChange={(v) => allSurfaces("blur", v)} />
        <Slider label="Corner radius" value={draft.start_menu.surface.corner_radius} min={0} max={32} unit="px" onChange={(v) => allSurfaces("corner_radius", v)} />
        <Slider label="Border thickness" value={draft.taskbar.surface.border_width} min={0} max={8} unit="px" onChange={(v) => allSurfaces("border_width", v)} />
        <Slider label="Shadows" value={draft.taskbar.surface.shadow} min={0} max={64} unit="px" onChange={(v) => allSurfaces("shadow", v)} />
        <Slider label="Glow" value={draft.taskbar.surface.glow} min={0} max={64} unit="px" onChange={(v) => allSurfaces("glow", v)} />
      </Section>
      <Section title="Typography & motion">
        <Select label="Font" value={draft.typography.family} options={[
          { value: '"Segoe UI Variable", "Segoe UI", Inter, system-ui, sans-serif', label: "Segoe UI Variable" },
          { value: '"Cascadia Code", Consolas, monospace', label: "Cascadia Code" },
          { value: "Bahnschrift, \"Segoe UI\", sans-serif", label: "Bahnschrift" },
          { value: "Tahoma, \"MS Sans Serif\", sans-serif", label: "Tahoma" },
          { value: "Georgia, serif", label: "Georgia" },
        ]} onChange={(v) => set("typography.family", v)} />
        <Slider label="Base size" value={draft.typography.base_size} min={10} max={20} unit="px" onChange={(v) => set("typography.base_size", v)} />
        <Slider label="Weight" value={draft.typography.weight} min={100} max={900} step={100} onChange={(v) => set("typography.weight", v)} />
        <Slider label="Animation speed" value={draft.motion.speed_percent} min={0} max={300} step={10} unit="%" onChange={(v) => set("motion.speed_percent", v)} hint="0% disables animations" />
        <Toggle label="Reduce motion" checked={draft.motion.reduce_motion} onChange={(v) => set("motion.reduce_motion", v)} />
      </Section>
      <Section title="Packs" desc="Installed icon, cursor and sound packs from the FRISTY Store can be referenced by id.">
        {(["icon_pack", "cursor_pack", "sound_pack", "wallpaper"] as const).map((k) => (
          <Row key={k} label={k.replace("_", " ")}><input value={draft[k] ?? ""} placeholder="fristy://…" onChange={(e) => set(k, e.target.value || null)} className="rounded-lg bg-ink-700 px-2 py-1 text-xs w-64" /></Row>
        ))}
      </Section>
    </div>
  );
}
