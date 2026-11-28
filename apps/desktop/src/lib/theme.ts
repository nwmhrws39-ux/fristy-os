// Theme → CSS. Used identically by the live preview in the Studio and by the
// real surfaces, so what you preview is what you get.

import type { CSSProperties } from "react";
import type { Palette, Surface, Theme, Motion } from "./types";

export function hexToRgba(hex: string, alphaMul = 1): string {
  const h = hex.replace("#", "");
  const r = parseInt(h.slice(0, 2), 16), g = parseInt(h.slice(2, 4), 16), b = parseInt(h.slice(4, 6), 16);
  const a = h.length === 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1;
  return `rgba(${r}, ${g}, ${b}, ${+(a * alphaMul).toFixed(3)})`;
}

export function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const ch = (i: number) => {
    const c = parseInt(h.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * ch(0) + 0.7152 * ch(2) + 0.0722 * ch(4);
}

export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** Visual style for any FRISTY surface. `fallbackBlur` adds CSS backdrop
 *  blur when the OS backdrop (Mica/Acrylic) is not applied to the window. */
export function surfaceStyle(s: Surface, p: Palette, opts: { fallbackBlur?: boolean } = {}): CSSProperties {
  const op = s.opacity / 100;
  let background: string;
  switch (s.material) {
    case "transparent": background = hexToRgba(s.background, op); break;
    case "gradient": background = `linear-gradient(${s.gradient.angle}deg, ${hexToRgba(s.gradient.from)}, ${hexToRgba(s.gradient.to)})`; break;
    case "mica": background = hexToRgba(s.background, Math.min(op, 0.85)); break;
    default: background = hexToRgba(s.background, op);
  }
  const blurPx = s.material === "blur" || s.material === "acrylic" || s.material === "mica" ? s.blur : 0;
  const shadows: string[] = [];
  if (s.shadow > 0) shadows.push(`0 ${Math.round(s.shadow / 3)}px ${s.shadow}px rgba(0,0,0,0.35)`);
  if (s.glow > 0) shadows.push(`0 0 ${s.glow}px ${hexToRgba(s.glow_color, 0.6)}`);
  return {
    background,
    borderRadius: s.corner_radius,
    border: s.border_width > 0 ? `${s.border_width}px solid ${hexToRgba(s.border_color)}` : "none",
    boxShadow: shadows.join(", ") || "none",
    backdropFilter: opts.fallbackBlur !== false && blurPx > 0 ? `blur(${blurPx}px) saturate(1.4)` : undefined,
    WebkitBackdropFilter: opts.fallbackBlur !== false && blurPx > 0 ? `blur(${blurPx}px) saturate(1.4)` : undefined,
    color: p.foreground,
  };
}

export function themeVars(t: Theme): CSSProperties {
  return {
    "--f-primary": t.palette.primary,
    "--f-secondary": t.palette.secondary,
    "--f-accent": t.palette.accent,
    "--f-bg": t.palette.background,
    "--f-fg": t.palette.foreground,
    fontFamily: t.typography.family,
    fontSize: t.typography.base_size,
    fontWeight: t.typography.weight,
  } as CSSProperties;
}

/** Framer-motion duration scale; 0 disables animation. */
export function motionScale(m: Motion, budgetAnimations = true): number {
  if (!budgetAnimations || m.reduce_motion || m.speed_percent === 0) return 0;
  return 100 / m.speed_percent;
}

export function spring(m: Motion, budgetAnimations = true) {
  const s = motionScale(m, budgetAnimations);
  return s === 0 ? { duration: 0 } : { type: "spring" as const, stiffness: 420 / s, damping: 28, mass: 0.8 };
}

export const fmtBytes = (n: number | null | undefined) => {
  if (n == null) return "—";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 100 || i === 0 ? 0 : 1)} ${u[i]}`;
};
export const fmtPct = (n: number | null | undefined) => (n == null ? null : `${Math.round(n)}%`);
export const fmtUptime = (s: number | null | undefined) => {
  if (s == null) return null;
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  return d ? `${d}d ${h}h` : h ? `${h}h ${m}m` : `${m}m`;
};

/** Deep set by dotted path, returning a new object (immutable updates). */
export function setPath<T>(obj: T, path: string, value: unknown): T {
  const keys = path.split(".");
  const clone: any = Array.isArray(obj) ? [...(obj as any)] : { ...(obj as any) };
  let cur = clone;
  for (let i = 0; i < keys.length - 1; i++) {
    const k = keys[i];
    cur[k] = Array.isArray(cur[k]) ? [...cur[k]] : { ...cur[k] };
    cur = cur[k];
  }
  cur[keys[keys.length - 1]] = value;
  return clone;
}

export function getPath(obj: unknown, path: string): any {
  return path.split(".").reduce((o: any, k) => (o == null ? o : o[k]), obj);
}
