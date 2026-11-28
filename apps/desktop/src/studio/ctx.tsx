import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api, on } from "../lib/api";
import { setPath } from "../lib/theme";
import type { Boot, Settings, Theme, Validated } from "../lib/types";

interface Toast { id: number; text: string; tone: "ok" | "bad" | "info" }

interface Ctx {
  boot: Boot;
  draft: Theme;
  applied: Theme;
  dirty: boolean;
  settings: Settings;
  set: (path: string, value: unknown) => void;
  replaceDraft: (t: Theme) => void;
  resetDraft: () => void;
  review: Validated | null;
  openReview: () => Promise<void>;
  closeReview: () => void;
  apply: (t?: Theme) => Promise<boolean>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  saveSettings: (s: Settings) => Promise<void>;
  toast: (text: string, tone?: Toast["tone"]) => void;
  toasts: Toast[];
  reloadBoot: () => Promise<void>;
}

const C = createContext<Ctx | null>(null);
export const useStudio = () => {
  const c = useContext(C);
  if (!c) throw new Error("useStudio outside provider");
  return c;
};

export function StudioProvider({ boot: initial, children }: { boot: Boot; children: ReactNode }) {
  const [boot, setBoot] = useState(initial);
  const [applied, setApplied] = useState(initial.theme);
  const [draft, setDraft] = useState(initial.theme);
  const [settings, setSettings] = useState(initial.settings);
  const [review, setReview] = useState<Validated | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const toast = useCallback((text: string, tone: Toast["tone"] = "info") => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, text, tone }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 5000);
  }, []);

  useEffect(() => {
    let un: (() => void) | undefined;
    on<Theme>("theme-changed", (t) => { setApplied(t); }).then((u) => (un = u));
    return () => un?.();
  }, []);

  const reloadBoot = async () => {
    const b = await api.boot();
    setBoot(b);
    setSettings(b.settings);
  };

  const value: Ctx = {
    boot, draft, applied, settings, review, toasts, toast, reloadBoot,
    dirty: JSON.stringify(draft) !== JSON.stringify(applied),
    set: (path, v) => setDraft((d) => setPath(d, path, v)),
    replaceDraft: (t) => setDraft(t),
    resetDraft: () => setDraft(applied),
    openReview: async () => {
      try { setReview(await api.previewTheme(draft)); } catch (e) { toast(String(e), "bad"); }
    },
    closeReview: () => setReview(null),
    apply: async (t) => {
      const theme = t ?? review?.theme ?? draft;
      try {
        toast("Applying…");
        const r = await api.applyTheme(theme);
        setApplied(theme);
        setDraft(theme);
        setReview(null);
        toast(`Applied — ${r.executed} step(s). A restore point was saved automatically.`, "ok");
        reloadBoot().catch(() => {});
        return true;
      } catch (e) {
        toast(`Not applied: ${e}. Any partial change was rolled back.`, "bad");
        return false;
      }
    },
    undo: async () => {
      try { const t = await api.undo(); if (t) { setApplied(t); setDraft(t); toast("Undone", "ok"); } else toast("Nothing to undo"); reloadBoot(); } catch (e) { toast(String(e), "bad"); }
    },
    redo: async () => {
      try { const t = await api.redo(); if (t) { setApplied(t); setDraft(t); toast("Redone", "ok"); } else toast("Nothing to redo"); reloadBoot(); } catch (e) { toast(String(e), "bad"); }
    },
    saveSettings: async (s) => {
      try { setSettings(await api.setSettings(s)); } catch (e) { toast(String(e), "bad"); }
    },
  };
  return <C.Provider value={value}>{children}</C.Provider>;
}
