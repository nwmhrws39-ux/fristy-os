import { useEffect, useRef, useState } from "react";
import { api, isDesktop, on } from "./api";
import type { Budget, Metrics, NowPlaying, Theme, WindowInfo } from "./types";

/** Live metrics: pushed by the backend at the gaming-policy interval, with a
 *  polling fallback. Values stay null when Windows does not report them. */
export function useMetrics(pollMs = 2000): Metrics | null {
  const [m, setM] = useState<Metrics | null>(null);
  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;
    api.metrics().then((x) => alive && setM(x)).catch(() => {});
    on<Metrics>("metrics", (x) => alive && setM(x)).then((u) => (un = u));
    const t = setInterval(() => !isDesktop && api.metrics().then((x) => alive && setM(x)), pollMs);
    return () => { alive = false; un?.(); clearInterval(t); };
  }, [pollMs]);
  return m;
}

export function useWindows(): WindowInfo[] {
  const [w, setW] = useState<WindowInfo[]>([]);
  useEffect(() => {
    let un: (() => void) | undefined;
    api.windows().then(setW).catch(() => {});
    on<WindowInfo[]>("windows", setW).then((u) => (un = u));
    return () => un?.();
  }, []);
  return w;
}

export function useBudget(): Budget | null {
  const [b, setB] = useState<Budget | null>(null);
  useEffect(() => {
    let un: (() => void) | undefined;
    api.budget().then(setB).catch(() => {});
    on<Budget>("budget", setB).then((u) => (un = u));
    return () => un?.();
  }, []);
  return b;
}

/** The applied theme, kept in sync across all surfaces. */
export function useAppliedTheme(initial?: Theme): Theme | null {
  const [t, setT] = useState<Theme | null>(initial ?? null);
  useEffect(() => {
    let un: (() => void) | undefined;
    if (!initial) api.boot().then((b) => setT(b.theme)).catch(() => {});
    on<Theme>("theme-changed", setT).then((u) => (un = u));
    return () => un?.();
  }, [initial]);
  return t;
}

export function useNowPlaying(enabled = true, ms = 2000): NowPlaying | null {
  const [n, setN] = useState<NowPlaying | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const tick = () => api.nowPlaying().then((x) => alive && setN(x)).catch(() => {});
    tick();
    const t = setInterval(tick, ms);
    return () => { alive = false; clearInterval(t); };
  }, [enabled, ms]);
  return n;
}

export function useClock(seconds = false): Date {
  const [d, setD] = useState(new Date());
  useEffect(() => {
    const t = setInterval(() => setD(new Date()), seconds ? 1000 : 10_000);
    return () => clearInterval(t);
  }, [seconds]);
  return d;
}

const iconCache = new Map<string, Promise<string | null>>();
/** Icon for an executable path or AppsFolder id (cached per session). */
export function useIcon(key: string | null | undefined, kind: "file" | "app" = "file"): string | null {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    if (!key) return;
    const ck = kind + ":" + key;
    if (!iconCache.has(ck)) iconCache.set(ck, (kind === "file" ? api.fileIcon(key) : api.appIcon(key)).catch(() => null));
    let alive = true;
    iconCache.get(ck)!.then((s) => alive && setSrc(s));
    return () => { alive = false; };
  }, [key, kind]);
  return src;
}

export function useInterval(fn: () => void, ms: number | null) {
  const ref = useRef(fn);
  ref.current = fn;
  useEffect(() => {
    if (ms == null) return;
    const t = setInterval(() => ref.current(), ms);
    return () => clearInterval(t);
  }, [ms]);
}
