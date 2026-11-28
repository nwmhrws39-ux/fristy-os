import { motion } from "framer-motion";
import { Bot, FileText, Folder, Lock, LogOut, Moon, Power, RotateCcw, Search, Settings2, Sparkles, User } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { useIcon, useMetrics } from "../lib/hooks";
import { fmtBytes, fmtPct, spring, surfaceStyle } from "../lib/theme";
import type { AppEntry, AppStatus, RecentFile, Settings, StartSection, Theme } from "../lib/types";

const CATEGORY_RULES: [string, RegExp][] = [
  ["Games", /game|steam|epic|xbox|battle\.net|riot|ubisoft|minecraft/i],
  ["Development", /code|visual studio|terminal|git|python|node|powershell|jetbrains|android studio|docker/i],
  ["Internet", /chrome|edge|firefox|opera|brave|discord|teams|zoom|slack|telegram|whatsapp|outlook|mail/i],
  ["Media", /spotify|vlc|media|photos|camera|music|video|obs|audacity|adobe|davinci|paint/i],
  ["Office", /word|excel|powerpoint|onenote|notepad|office|pdf|acrobat|calculator/i],
  ["System", /settings|control panel|task manager|fristy|explorer|device|disk|registry|defender|security/i],
];
export const categoryOf = (name: string) => CATEGORY_RULES.find(([, r]) => r.test(name))?.[0] ?? "Other";

function Tile({ app, size, list, onPin, pinned }: { app: AppEntry; size: number; list?: boolean; onPin?: () => void; pinned?: boolean }) {
  const icon = useIcon(app.id, "app");
  return (
    <button
      onClick={() => api.launch(app.launch).then(() => api.toggleSurface("start"))}
      onContextMenu={(e) => { e.preventDefault(); onPin?.(); }}
      title={`${app.name}${onPin ? `\nRight-click to ${pinned ? "unpin" : "pin"}` : ""}`}
      className={`group rounded-xl hover:bg-white/10 transition ${list ? "flex items-center gap-3 px-3 py-1.5 text-left w-full" : "flex flex-col items-center gap-1.5 p-2"}`}
    >
      {icon ? <img src={icon} width={size} height={size} alt="" draggable={false} /> : <div style={{ width: size, height: size }} className="rounded-lg bg-white/10 grid place-items-center text-sm">{app.name[0]}</div>}
      <span className={`${list ? "text-[13px]" : "text-[11px] text-center line-clamp-2 w-[84px]"} truncate`}>{app.name}</span>
    </button>
  );
}

export function StartMenu({ theme, settings, preview, onSettings }: { theme: Theme; settings: Settings; preview?: boolean; onSettings?: (s: Settings) => void }) {
  const c = theme.start_menu;
  const [apps, setApps] = useState<AppEntry[]>([]);
  const [recent, setRecent] = useState<RecentFile[]>([]);
  const [eco, setEco] = useState<AppStatus[]>([]);
  const [q, setQ] = useState("");
  const [files, setFiles] = useState<RecentFile[]>([]);
  const [all, setAll] = useState(c.layout === "launcher" || c.layout === "fullscreen");
  const [confirm, setConfirm] = useState<null | "restart" | "shutdown">(null);
  const m = useMetrics(5000);
  useEffect(() => {
    api.apps().then(setApps).catch(() => {});
    if (c.sections.includes("recent_files") || c.sections.includes("recent")) api.recentFiles().then(setRecent).catch(() => {});
    if (c.sections.includes("fristy_apps")) api.ecosystem().then(setEco).catch(() => {});
  }, [c.sections]);
  useEffect(() => {
    if (q.trim().length < 2) { setFiles([]); return; }
    const t = setTimeout(() => api.searchFiles(q).then(setFiles).catch(() => {}), 250);
    return () => clearTimeout(t);
  }, [q]);
  useEffect(() => {
    if (preview) return;
    const blur = () => api.toggleSurface("start").catch(() => {});
    const key = (e: KeyboardEvent) => e.key === "Escape" && blur();
    window.addEventListener("blur", blur);
    window.addEventListener("keydown", key);
    return () => { window.removeEventListener("blur", blur); window.removeEventListener("keydown", key); };
  }, [preview]);

  const pins = settings.start_pins;
  const pinnedApps = useMemo(() => {
    const byId = new Map(apps.map((a) => [a.id, a]));
    const p = pins.map((id) => byId.get(id)).filter(Boolean) as AppEntry[];
    return p.length ? p : apps.filter((a) => /edge|explorer|settings|terminal|notepad|store|photos|calculator|code|spotify|steam/i.test(a.name)).slice(0, 18);
  }, [apps, pins]);
  const togglePin = (a: AppEntry) => onSettings?.({ ...settings, start_pins: pins.includes(a.id) ? pins.filter((x) => x !== a.id) : [...pins, a.id] });
  const results = q ? apps.filter((a) => a.name.toLowerCase().includes(q.toLowerCase())).slice(0, 24) : [];
  const designIntent = /\b(make|create|add|change|transparent|theme|desktop|taskbar|dock|widget|color|colour)\b|תעשה|שנה|הוסף/i.test(q);
  const grouped = useMemo(() => {
    const g: Record<string, AppEntry[]> = {};
    for (const a of apps) (g[categoryOf(a.name)] ??= []).push(a);
    return Object.entries(g).sort(([a], [b]) => (a === "Other" ? 1 : b === "Other" ? -1 : a.localeCompare(b)));
  }, [apps]);

  const icon = c.layout === "compact" ? 28 : c.layout === "launcher" || c.layout === "fullscreen" ? 56 : 36;
  const list = !c.grid || c.layout === "compact";
  const full = c.layout === "launcher" || c.layout === "fullscreen";
  const style = { ...surfaceStyle(c.surface, theme.palette), backgroundImage: c.background_image ? `url(${c.background_image})` : undefined, backgroundSize: "cover" };

  const section = (s: StartSection) => {
    switch (s) {
      case "search":
        return (
          <div key={s} className="relative">
            <Search size={16} className="absolute left-3 top-1/2 -translate-y-1/2 opacity-60" />
            <input autoFocus={!preview} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search apps, files and settings" aria-label="Search"
              className="w-full rounded-full bg-white/10 border border-white/10 py-2.5 pl-9 pr-4 text-[13px] outline-none focus:border-white/30 placeholder:text-white/50" />
          </div>
        );
      case "pinned":
        return q ? null : (
          <div key={s}>
            <Header title="Pinned" action={<button className="text-[11px] rounded-md bg-white/10 px-2 py-0.5" onClick={() => setAll((x) => !x)}>{all ? "Pinned" : "All apps ›"}</button>} />
            <div className={list ? "space-y-0.5" : "grid"} style={list ? undefined : { gridTemplateColumns: `repeat(${c.columns}, minmax(0, 1fr))` }}>
              {(all ? apps : pinnedApps).map((a) => <Tile key={a.id} app={a} size={icon} list={list} pinned={pins.includes(a.id)} onPin={() => togglePin(a)} />)}
              {apps.length === 0 && <p className="text-xs opacity-60 col-span-full">{preview ? "Your installed apps appear here." : "Loading apps…"}</p>}
            </div>
          </div>
        );
      case "all_apps":
        return q || c.sections.includes("pinned") ? null : (
          <div key={s}><Header title="All apps" /><div className="space-y-0.5 max-h-80 overflow-auto">{apps.map((a) => <Tile key={a.id} app={a} size={24} list />)}</div></div>
        );
      case "categories":
        return q ? null : (
          <div key={s}><Header title="Categories" />
            <div className="grid grid-cols-2 gap-2">{grouped.map(([cat, list]) => (
              <details key={cat} className="rounded-xl bg-white/5 px-3 py-2"><summary className="cursor-pointer text-[13px]">{cat} <span className="opacity-50">{list.length}</span></summary>
                <div className="mt-1 space-y-0.5 max-h-48 overflow-auto">{list.map((a) => <Tile key={a.id} app={a} size={20} list />)}</div></details>
            ))}</div>
          </div>
        );
      case "recent":
      case "recent_files":
        return q || (s === "recent" && c.sections.includes("recent_files")) ? null : (
          <div key={s}><Header title="Recommended" />
            <div className="grid grid-cols-2 gap-1">{recent.slice(0, 6).map((f) => (
              <button key={f.path} onClick={() => api.launch(f.path)} className="flex items-center gap-2 rounded-lg px-2 py-1.5 hover:bg-white/10 text-left"><FileText size={18} className="opacity-70 shrink-0" /><div className="min-w-0"><div className="text-[12px] truncate">{f.name}</div><div className="text-[10px] opacity-50">{new Date(f.modified_ms).toLocaleDateString()}</div></div></button>
            ))}{recent.length === 0 && <p className="text-xs opacity-60">Recently opened files appear here.</p>}</div>
          </div>
        );
      case "folders":
        return q ? null : (
          <div key={s} className="flex flex-wrap gap-1">{c.folders.map((f) => (
            <button key={f} onClick={() => api.knownFolder(f).then((p) => p && api.launch(p))} className="flex items-center gap-1.5 rounded-lg bg-white/5 px-2.5 py-1.5 text-[12px] hover:bg-white/10"><Folder size={14} />{f}</button>
          ))}</div>
        );
      case "fristy_apps":
        return q ? null : (
          <div key={s}><Header title="FRISTY apps" /><div className="flex flex-wrap gap-1">{eco.filter((e) => e.installed).map((e) => (
            <button key={e.id} onClick={() => api.ecosystemLaunch(e.id)} className="rounded-lg bg-white/5 px-2.5 py-1.5 text-[12px] hover:bg-white/10">{e.name.replace("FRISTY ", "")}</button>
          ))}<button onClick={() => api.toggleSurface("studio")} className="rounded-lg px-2.5 py-1.5 text-[12px] hover:bg-white/10 flex items-center gap-1" style={{ color: theme.palette.accent }}><Settings2 size={13} /> FRISTY Studio</button></div></div>
        );
      case "system_info":
        return q ? null : (
          <div key={s} className="text-[11px] opacity-70 flex gap-3">
            <span>CPU {fmtPct(m?.cpu_percent) ?? "—"}</span>
            <span>RAM {m?.ram_used_bytes != null ? `${fmtBytes(m.ram_used_bytes)} / ${fmtBytes(m.ram_total_bytes)}` : "—"}</span>
            {m?.battery_percent != null && <span>Battery {m.battery_percent}%</span>}
          </div>
        );
      case "ai_search":
        return q && designIntent ? (
          <button key={s} onClick={() => api.toggleSurface("studio")} className="flex items-center gap-2 rounded-xl bg-white/10 px-3 py-2 text-[13px] text-left"><Sparkles size={16} style={{ color: theme.palette.accent }} />Ask the AI Designer: “{q}”</button>
        ) : null;
      default:
        return null;
    }
  };

  const footer = (c.sections.includes("profile") || c.sections.includes("power")) && (
    <div className="flex items-center justify-between border-t border-white/10 pt-2 mt-auto">
      {c.sections.includes("profile") ? <div className="flex items-center gap-2 text-[13px]"><div className="h-8 w-8 rounded-full bg-white/15 grid place-items-center"><User size={16} /></div>{getUser()}</div> : <span />}
      {c.sections.includes("power") && (
        <div className="flex gap-1">
          <PBtn label="Lock" icon={<Lock size={16} />} onClick={() => api.power("lock")} />
          <PBtn label="Sign out" icon={<LogOut size={16} />} onClick={() => api.power("sign_out")} />
          <PBtn label="Sleep" icon={<Moon size={16} />} onClick={() => api.power("sleep")} />
          <PBtn label="Restart" icon={<RotateCcw size={16} />} onClick={() => setConfirm("restart")} />
          <PBtn label="Shut down" icon={<Power size={16} />} onClick={() => setConfirm("shutdown")} />
        </div>
      )}
    </div>
  );

  const searchResults = q && (
    <div className="space-y-2 overflow-auto">
      {results.length > 0 && <div><Header title="Apps" /><div className="space-y-0.5">{results.map((a) => <Tile key={a.id} app={a} size={24} list />)}</div></div>}
      {files.length > 0 && <div><Header title="Files" />{files.slice(0, 10).map((f) => (
        <button key={f.path} onClick={() => api.launch(f.path)} onContextMenu={(e) => { e.preventDefault(); api.reveal(f.path); }} className="flex w-full items-center gap-2 rounded-lg px-3 py-1.5 hover:bg-white/10 text-left"><FileText size={16} className="opacity-70" /><span className="text-[12px] truncate">{f.name}</span><span className="text-[10px] opacity-40 truncate ml-auto max-w-[40%]">{f.path}</span></button>
      ))}</div>}
      {/settings|הגדרות|display|sound|wifi|bluetooth|update/i.test(q) && <button onClick={() => api.launch("ms-settings:")} className="flex items-center gap-2 rounded-lg px-3 py-1.5 hover:bg-white/10 text-[12px]"><Settings2 size={16} />Open Windows Settings</button>}
      {results.length === 0 && files.length === 0 && <p className="text-xs opacity-60 px-1">No results for “{q}”.</p>}
    </div>
  );

  const body = c.layout === "windows10" ? (
    <div className="flex gap-3 h-full min-h-0">
      <div className="w-1/2 overflow-auto space-y-0.5 pr-1">{apps.map((a) => <Tile key={a.id} app={a} size={22} list />)}</div>
      <div className="w-1/2 overflow-auto space-y-3">{c.sections.filter((x) => x !== "all_apps").map(section)}{searchResults}</div>
    </div>
  ) : (
    <div className={`flex flex-col gap-4 h-full min-h-0 ${full ? "max-w-5xl mx-auto w-full" : ""}`}>
      {c.sections.filter((s) => s !== "profile" && s !== "power").map(section)}
      {searchResults}
    </div>
  );

  return (
    <motion.div data-testid="start-menu" initial={preview ? false : { opacity: 0, y: 24, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} transition={spring(theme.motion)}
      className="h-full w-full flex flex-col overflow-hidden" style={{ ...(style as any), padding: full ? 48 : 20 }}>
      <div className="flex-1 min-h-0 overflow-auto">{body}</div>
      {footer}
      {confirm && (
        <div className="absolute inset-0 grid place-items-center bg-black/50 rounded-[inherit]">
          <div className="rounded-2xl bg-[#1b1530] border border-white/10 p-5 w-72 text-center">
            <p className="text-sm mb-1">{confirm === "restart" ? "Restart the PC?" : "Shut down the PC?"}</p>
            <p className="text-xs opacity-60 mb-4">Open apps will be asked to save their work.</p>
            <div className="flex gap-2 justify-center">
              <button className="rounded-lg bg-white/10 px-3 py-1.5 text-sm" onClick={() => setConfirm(null)}>Cancel</button>
              <button className="rounded-lg bg-red-600 px-3 py-1.5 text-sm" onClick={() => api.power(confirm)}>{confirm === "restart" ? "Restart" : "Shut down"}</button>
            </div>
          </div>
        </div>
      )}
      {!preview && settings.ai_provider === "fristy_ai" && <Bot className="hidden" />}
    </motion.div>
  );
}

function getUser() {
  return "You";
}
function Header({ title, action }: { title: string; action?: React.ReactNode }) {
  return <div className="flex items-center justify-between mb-1.5 px-1"><h4 className="text-[13px] font-semibold">{title}</h4>{action}</div>;
}
function PBtn({ label, icon, onClick }: { label: string; icon: React.ReactNode; onClick: () => void }) {
  return <button aria-label={label} title={label} onClick={onClick} className="rounded-lg p-2 hover:bg-white/10">{icon}</button>;
}
