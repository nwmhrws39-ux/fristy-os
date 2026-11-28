import { useState, type CSSProperties } from "react";
import { useMetrics } from "../lib/hooks";
import { themeVars } from "../lib/theme";
import type { Theme, WindowInfo } from "../lib/types";
import { Dock } from "../surfaces/Dock";
import { Island } from "../surfaces/Island";
import { StartMenu } from "../surfaces/StartMenu";
import { Taskbar } from "../surfaces/Taskbar";
import { WidgetFrame } from "../surfaces/Widgets";
import { useStudio } from "./ctx";

export const SAMPLE_WINDOWS: WindowInfo[] = [
  { hwnd: 1, title: "Documents — File Explorer", pid: 1, exe_path: null, exe_name: "explorer.exe", minimized: false, maximized: false, foreground: true, topmost: false, monitor: 0, flashing: false },
  { hwnd: 2, title: "Browser", pid: 2, exe_path: null, exe_name: "browser.exe", minimized: false, maximized: false, foreground: false, topmost: false, monitor: 0, flashing: false },
  { hwnd: 3, title: "Browser — second window", pid: 2, exe_path: null, exe_name: "browser.exe", minimized: true, maximized: false, foreground: false, topmost: false, monitor: 0, flashing: false },
  { hwnd: 4, title: "Music", pid: 4, exe_path: null, exe_name: "music.exe", minimized: false, maximized: false, foreground: false, topmost: false, monitor: 0, flashing: false },
];

function wallpaperFor(t: Theme): CSSProperties {
  const p = t.palette;
  return { background: `radial-gradient(1200px 600px at 20% 10%, ${p.primary}55, transparent 60%), radial-gradient(900px 500px at 90% 80%, ${p.secondary}44, transparent 60%), linear-gradient(160deg, ${p.background}, #000)` };
}

/** A scaled 1920×1080 virtual monitor rendering the draft theme with the
 *  same components used by the real surfaces. Sample windows are clearly
 *  labelled sample data (no real windows are shown in the preview). */
export function DesktopPreview({ theme, showStart, height = 300 }: { theme?: Theme; showStart?: boolean; height?: number }) {
  const { draft, settings } = useStudio();
  const t = theme ?? draft;
  const m = useMetrics(4000);
  const [start, setStart] = useState(!!showStart);
  const W = 1920, H = 1080;
  const scale = height / H;
  const tb = t.taskbar;
  const thick = tb.height;
  const floating = tb.style !== "full_width";
  const mg = floating ? tb.margin : 0;
  const along = tb.edge === "left" || tb.edge === "right" ? H : W;
  const len = tb.style === "full_width" ? along : tb.style === "segmented" ? along - mg * 2 : Math.min(along, (along * tb.width_percent) / 100);
  const off = (along - len) / 2;
  const bar: CSSProperties = tb.edge === "bottom" ? { left: off, bottom: mg, width: len, height: thick } : tb.edge === "top" ? { left: off, top: mg, width: len, height: thick } : tb.edge === "left" ? { top: off, left: mg, height: len, width: thick } : { top: off, right: mg, height: len, width: thick };
  const nativeBar: CSSProperties = { left: 0, bottom: 0, width: W, height: 48 };

  return (
    <div className="relative overflow-hidden rounded-xl border border-ink-600 shadow-2xl" style={{ width: W * scale, height }} data-testid="desktop-preview">
      <div style={{ width: W, height: H, transform: `scale(${scale})`, transformOrigin: "0 0", ...wallpaperFor(t), ...themeVars(t) }} className="relative">
        {t.widgets.map((w) => (
          <div key={w.id} className="absolute" style={{ left: w.x, top: w.y + (tb.use_fristy_taskbar && tb.edge === "top" ? thick + mg * 2 : 0), width: w.width, height: w.height, color: t.palette.foreground }}>
            <WidgetFrame w={w} theme={t} metrics={m} preview />
          </div>
        ))}
        {t.island.enabled && <div className="absolute" style={{ left: W / 2 - t.island.expanded_width / 2 + (W * t.island.offset_percent) / 100, top: t.island.edge === "top" ? 8 + (tb.use_fristy_taskbar && tb.edge === "top" ? thick + mg : 0) : undefined, bottom: t.island.edge === "bottom" ? 70 : undefined, width: t.island.expanded_width }}><Island theme={t} preview /></div>}
        {t.dock.enabled && <div className="absolute" style={{ left: 0, right: 0, bottom: t.dock.edge === "bottom" ? (tb.edge === "bottom" ? thick + mg * 2 + 8 : 8) : undefined, top: t.dock.edge === "top" ? 8 : undefined, height: t.dock.icon_size * (t.dock.magnification / 100) + 30 }}><Dock theme={t} windows={SAMPLE_WINDOWS} apps={settings.dock_apps} preview /></div>}
        {start && (
          <div className="absolute" style={{ left: tb.alignment === "left" ? 12 : W / 2 - t.start_menu.width / 2, bottom: tb.edge === "bottom" ? thick + mg * 2 + 12 : undefined, top: tb.edge === "top" ? thick + mg * 2 + 12 : undefined, width: t.start_menu.width, height: Math.min(t.start_menu.height, H - thick - 40) }}>
            <StartMenu theme={t} settings={settings} preview />
          </div>
        )}
        <div className="absolute" style={tb.use_fristy_taskbar ? bar : nativeBar} onClickCapture={(e) => { if ((e.target as HTMLElement).closest("[aria-label=Start]")) { e.stopPropagation(); setStart((s) => !s); } }}>
          {tb.use_fristy_taskbar ? <Taskbar theme={t} windows={SAMPLE_WINDOWS} pinned={[]} preview /> : (
            <div className="h-full w-full flex items-center justify-center gap-2 text-white/70 text-[15px]" style={{ background: t.palette.dark_mode ? "#202020e6" : "#f3f3f3e6", color: t.palette.dark_mode ? "#fff" : "#000" }}>
              Windows taskbar (native) — {t.native.taskbar_alignment ?? "unchanged"} alignment{t.native.accent_on_taskbar ? ", accent colour" : ""}
            </div>
          )}
        </div>
      </div>
      <div className="absolute top-2 right-2 rounded-md bg-black/60 px-2 py-0.5 text-[10px] text-white/80">Live preview · sample windows</div>
    </div>
  );
}
