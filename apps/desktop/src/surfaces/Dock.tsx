import { motion, useMotionValue, useSpring, useTransform, type MotionValue } from "framer-motion";
import { useMemo, useRef, useState } from "react";
import { api } from "../lib/api";
import { useIcon } from "../lib/hooks";
import { surfaceStyle } from "../lib/theme";
import type { Theme, WindowInfo } from "../lib/types";
import { buildGroups, type Group } from "./Taskbar";

function DockIcon({ g, mouse, size, mag, vertical, animations, preview, accent }: { g: Group; mouse: MotionValue<number>; size: number; mag: number; vertical: boolean; animations: boolean; preview?: boolean; accent: string }) {
  const ref = useRef<HTMLButtonElement>(null);
  const src = useIcon(g.exe, "file");
  const dist = useTransform(mouse, (m) => {
    const r = ref.current?.getBoundingClientRect();
    if (!r || m === Infinity) return Infinity;
    return m - (vertical ? r.y + r.height / 2 : r.x + r.width / 2);
  });
  const target = useTransform(dist, [-size * 2.5, 0, size * 2.5], [size, size * (mag / 100), size], { clamp: true });
  const s = useSpring(target, { stiffness: 380, damping: 26, mass: 0.2 });
  const running = g.windows.length > 0;
  const click = () => {
    if (preview) return;
    if (!running && g.exe) api.launch(g.exe);
    else if (g.windows[0]) api.windowAction(g.windows[0].hwnd, "toggle");
  };
  return (
    <div className="relative flex flex-col items-center" style={{ flexDirection: vertical ? "row" : "column" }}>
      <motion.button ref={ref} onClick={click} aria-label={g.name} title={g.name} style={{ width: animations ? s : size, height: animations ? s : size }} whileTap={animations ? { scale: 0.85 } : undefined} className="grid place-items-center">
        {src ? <img src={src} alt="" className="h-full w-full" draggable={false} /> : <div className="h-full w-full rounded-[22%] bg-white/15 grid place-items-center text-lg font-semibold">{g.name.slice(0, 1)}</div>}
      </motion.button>
      {running && <span className="mt-1 h-1 w-1 rounded-full" style={{ background: accent }} />}
    </div>
  );
}

export function Dock({ theme, windows, apps, preview, animations = true }: { theme: Theme; windows: WindowInfo[]; apps: string[]; preview?: boolean; animations?: boolean }) {
  const d = theme.dock;
  const vertical = d.edge === "left" || d.edge === "right";
  const mouse = useMotionValue(Infinity);
  const [hidden, setHidden] = useState(d.auto_hide);
  const groups = useMemo(() => buildGroups(d.show_running ? windows : [], apps, true), [windows, apps, d.show_running]);
  const placeholder: Group[] = groups.length ? groups : [{ key: "x", exe: null, name: "Pin apps in Studio → Dock", windows: [], pinned: true }];
  const align = d.edge === "bottom" ? "items-end" : d.edge === "top" ? "items-start" : "items-center";
  return (
    <div className={`flex h-full w-full justify-center ${align}`} onMouseEnter={() => setHidden(false)} onMouseLeave={() => { mouse.set(Infinity); d.auto_hide && setHidden(true); }}>
      <motion.div
        data-testid="dock"
        onMouseMove={(e) => mouse.set(vertical ? e.clientY : e.clientX)}
        animate={{ opacity: hidden ? 0.02 : 1, y: hidden && d.edge === "bottom" ? 40 : 0 }}
        style={{ ...(surfaceStyle(d.surface, theme.palette) as any), display: "flex", flexDirection: vertical ? "column" : "row", alignItems: "flex-end", gap: d.spacing, padding: 10 }}
      >
        {placeholder.map((g) => <DockIcon key={g.key} g={g} mouse={mouse} size={d.icon_size} mag={d.magnification} vertical={vertical} animations={animations} preview={preview} accent={theme.palette.accent} />)}
      </motion.div>
    </div>
  );
}
