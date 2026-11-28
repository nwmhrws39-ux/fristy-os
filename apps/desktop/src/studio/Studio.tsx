import { AppWindow, Bell, Bot, Brush, Cable, Gauge, Image, LayoutDashboard, LayoutGrid, LifeBuoy, MousePointer2, Package, PanelBottom, Redo2, Scale, Settings as Cog, ShieldCheck, Smartphone, SlidersHorizontal, Sparkles, SquareMenu, Undo2, Users, Dock as DockIcon, Pill, MenuSquare } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "../components/controls";
import { on } from "../lib/api";
import { dirFor, LangContext, useT } from "../lib/i18n";
import { useStudio } from "./ctx";
import * as D from "./pages/Design";
import * as M from "./pages/Manage";
import * as S from "./pages/System";
import { ReviewDialog } from "./Review";

const NAV: { id: string; label: string; icon: React.ReactNode; group: string }[] = [
  { id: "dashboard", label: "Dashboard", icon: <LayoutDashboard size={16} />, group: "" },
  { id: "theme", label: "Theme studio", icon: <Brush size={16} />, group: "Design" },
  { id: "taskbar", label: "Taskbar", icon: <PanelBottom size={16} />, group: "Design" },
  { id: "start", label: "Start menu", icon: <SquareMenu size={16} />, group: "Design" },
  { id: "desktop", label: "Desktop", icon: <LayoutGrid size={16} />, group: "Design" },
  { id: "dock", label: "Dock", icon: <DockIcon size={16} />, group: "Design" },
  { id: "island", label: "Dynamic Island", icon: <Pill size={16} />, group: "Design" },
  { id: "wallpaper", label: "Wallpapers", icon: <Image size={16} />, group: "Design" },
  { id: "ai", label: "AI designer", icon: <Sparkles size={16} />, group: "Design" },
  { id: "windows", label: "Windows", icon: <AppWindow size={16} />, group: "Desktop" },
  { id: "notifications", label: "Notifications", icon: <Bell size={16} />, group: "Desktop" },
  { id: "quick", label: "Quick settings", icon: <SlidersHorizontal size={16} />, group: "Desktop" },
  { id: "cursor", label: "Cursor & sounds", icon: <MousePointer2 size={16} />, group: "Desktop" },
  { id: "context", label: "Context menu", icon: <MenuSquare size={16} />, group: "Desktop" },
  { id: "profiles", label: "Profiles", icon: <Users size={16} />, group: "Desktop" },
  { id: "store", label: "Store", icon: <Package size={16} />, group: "FRISTY" },
  { id: "integrations", label: "Integrations", icon: <Cable size={16} />, group: "FRISTY" },
  { id: "phone", label: "Phone updates", icon: <Smartphone size={16} />, group: "FRISTY" },
  { id: "recovery", label: "Recovery", icon: <LifeBuoy size={16} />, group: "System" },
  { id: "performance", label: "Performance", icon: <Gauge size={16} />, group: "System" },
  { id: "compat", label: "Compatibility", icon: <ShieldCheck size={16} />, group: "System" },
  { id: "settings", label: "Settings", icon: <Cog size={16} />, group: "System" },
  { id: "legal", label: "Legal", icon: <Scale size={16} />, group: "System" },
];

function Page({ id, go }: { id: string; go: (p: string) => void }) {
  switch (id) {
    case "dashboard": return <S.DashboardPage go={go} />;
    case "theme": return <D.ThemePage />;
    case "taskbar": return <D.TaskbarPage />;
    case "start": return <D.StartPage />;
    case "desktop": return <D.DesktopPage />;
    case "dock": return <D.DockPage />;
    case "island": return <D.IslandPage />;
    case "wallpaper": return <S.WallpaperPage />;
    case "ai": return <M.AiPage />;
    case "windows": return <S.WindowsPage />;
    case "notifications": return <S.NotificationsPage />;
    case "quick": return <S.QuickPage />;
    case "cursor": return <S.CursorSoundPage />;
    case "context": return <S.ContextMenuPage />;
    case "profiles": return <M.ProfilesPage />;
    case "store": return <M.StorePage />;
    case "integrations": return <M.IntegrationsPage />;
    case "phone": return <M.PhonePage />;
    case "recovery": return <M.RecoveryPage />;
    case "performance": return <M.PerformancePage />;
    case "compat": return <M.CompatibilityPage />;
    case "settings": return <M.SettingsPage />;
    case "legal": return <M.LegalPage />;
    default: return null;
  }
}

function Shell() {
  const st = useStudio();
  const t = useT();
  const [page, setPage] = useState(() => new URLSearchParams(location.search).get("page") ?? "dashboard");
  useEffect(() => { let un: (() => void) | undefined; on<string>("navigate", setPage).then((u) => (un = u)); return () => un?.(); }, []);
  const groups = [...new Set(NAV.map((n) => n.group))];
  const current = NAV.find((n) => n.id === page);
  return (
    <div className="flex h-full" dir={dirFor(st.settings.language)}>
      <aside className="w-56 shrink-0 border-e border-ink-700 bg-ink-950/60 flex flex-col">
        <div className="flex items-center gap-2 px-4 py-4">
          <div className="h-8 w-8 rounded-xl bg-gradient-to-br from-brand-600 to-sky-500 grid place-items-center text-white font-bold">F</div>
          <div><div className="font-semibold leading-tight">FRISTY OS</div><div className="text-[10px] text-ink-400">Studio</div></div>
        </div>
        <nav className="flex-1 overflow-auto px-2 pb-4">
          {groups.map((g) => (
            <div key={g} className="mb-2">
              {g && <div className="px-2 pt-2 pb-1 text-[10px] uppercase tracking-wider text-ink-400">{g}</div>}
              {NAV.filter((n) => n.group === g).map((n) => (
                <button key={n.id} onClick={() => setPage(n.id)} aria-current={page === n.id ? "page" : undefined}
                  className={`focus-ring flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] transition ${page === n.id ? "bg-brand-600/20 text-white" : "text-ink-200 hover:bg-ink-800"}`}>
                  {n.icon}{t(n.label)}
                </button>
              ))}
            </div>
          ))}
        </nav>
        {st.boot.safe_mode && <div className="m-2 rounded-lg bg-amber-500/15 px-2 py-1.5 text-[11px] text-amber-200">{t("Safe mode")}</div>}
      </aside>
      <main className="flex-1 min-w-0 flex flex-col">
        <header className="flex items-center justify-between gap-3 border-b border-ink-700 px-6 py-3">
          <h1 className="text-lg font-semibold flex items-center gap-2">{current?.icon}{t(current?.label ?? "")}</h1>
          <div className="flex items-center gap-2">
            {st.dirty && <span className="text-[11px] text-amber-300">Unapplied changes</span>}
            <Button variant="ghost" small onClick={st.undo} disabled={!st.boot.can_undo} title={t("Undo")}><Undo2 size={14} /></Button>
            <Button variant="ghost" small onClick={st.redo} disabled={!st.boot.can_redo} title={t("Redo")}><Redo2 size={14} /></Button>
            {st.dirty && <Button variant="ghost" small onClick={st.resetDraft}>Discard</Button>}
            <Button onClick={st.openReview} disabled={!st.dirty || st.boot.safe_mode}><Bot size={14} className="hidden" />{t("Review changes")}</Button>
          </div>
        </header>
        <div className="flex-1 overflow-auto px-6 py-5"><div className="mx-auto max-w-5xl"><Page id={page} go={setPage} /></div></div>
      </main>
      <ReviewDialog />
      <div className="fixed bottom-4 end-4 z-[60] space-y-2">
        {st.toasts.map((x) => (
          <div key={x.id} role="status" className={`max-w-sm rounded-xl px-4 py-2.5 text-[13px] shadow-xl border ${x.tone === "ok" ? "bg-emerald-950 border-emerald-700" : x.tone === "bad" ? "bg-red-950 border-red-700" : "bg-ink-800 border-ink-600"}`}>{x.text}</div>
        ))}
      </div>
    </div>
  );
}

export function Studio() {
  const { settings } = useStudio();
  return <LangContext.Provider value={settings.language}><Shell /></LangContext.Provider>;
}
