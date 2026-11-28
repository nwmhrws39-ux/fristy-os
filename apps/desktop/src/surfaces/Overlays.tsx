import { motion } from "framer-motion";
import { api } from "../lib/api";
import { useClock } from "../lib/hooks";
import { hexToRgba } from "../lib/theme";
import type { Theme } from "../lib/types";

/** Custom Start button drawn over the Windows Start button. */
export function StartButtonOverlay({ theme, animations = true }: { theme: Theme; animations?: boolean }) {
  const p = theme.palette;
  const kind = theme.taskbar.start_button_icon ?? "fristy://builtin/start/orb";
  const icon = kind.endsWith("/tiles") ? (
    <svg viewBox="0 0 24 24" width="62%" height="62%" aria-hidden><rect x="3" y="3" width="8" height="8" rx="2" fill={p.primary} /><rect x="13" y="3" width="8" height="8" rx="2" fill={p.accent} /><rect x="3" y="13" width="8" height="8" rx="2" fill={p.accent} /><rect x="13" y="13" width="8" height="8" rx="2" fill={p.primary} /></svg>
  ) : kind.endsWith("/logo") ? (
    <svg viewBox="0 0 24 24" width="62%" height="62%" aria-hidden><rect x="2" y="2" width="20" height="20" rx="6" fill={p.primary} /><path d="M8 6h8v2.2h-5.6v2.4H15v2.2h-4.6V18H8z" fill="#fff" /></svg>
  ) : (
    <svg viewBox="0 0 24 24" width="70%" height="70%" aria-hidden><defs><radialGradient id="o" cx="35%" cy="30%"><stop offset="0" stopColor="#fff" stopOpacity=".9" /><stop offset=".35" stopColor={p.accent} /><stop offset="1" stopColor={p.primary} /></radialGradient></defs><circle cx="12" cy="12" r="10" fill="url(#o)" /><circle cx="12" cy="12" r="10" fill="none" stroke="#fff" strokeOpacity=".35" /></svg>
  );
  // An opaque-enough backing hides the Windows button underneath.
  const back = hexToRgba(theme.taskbar.surface.background, Math.max(0.92, theme.taskbar.surface.opacity / 100));
  return (
    <motion.button aria-label="Start" onClick={() => api.overlayStartClick()} whileHover={animations ? { scale: 1.06 } : undefined} whileTap={animations ? { scale: 0.92 } : undefined}
      className="h-full w-full grid place-items-center rounded-md" style={{ background: back }} data-testid="start-overlay">
      {icon}
    </motion.button>
  );
}

/** Custom clock drawn over the Windows clock. */
export function ClockOverlay({ theme }: { theme: Theme }) {
  const c = theme.taskbar.clock;
  const now = useClock(c.show_seconds);
  const back = hexToRgba(theme.taskbar.surface.background, Math.max(0.92, theme.taskbar.surface.opacity / 100));
  return (
    <button onClick={() => api.toggleSurface("notifications")} data-testid="clock-overlay" className="h-full w-full flex flex-col items-end justify-center px-2 leading-tight rounded-md" style={{ background: back, color: c.color ?? theme.palette.foreground, fontSize: c.font_size }}>
      <span className="tabular-nums">{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: c.show_seconds ? "2-digit" : undefined, hour12: !c.twenty_four_hour })}</span>
      {c.show_date && <span className="tabular-nums opacity-80">{now.toLocaleDateString()}</span>}
    </button>
  );
}
