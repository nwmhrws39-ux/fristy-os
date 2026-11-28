import { AlertTriangle, CheckCircle2, Info } from "lucide-react";
import { Button } from "../components/controls";
import type { ApplyPlan, Op } from "../lib/types";
import { useStudio } from "./ctx";
import { DesktopPreview } from "./DesktopPreview";

export function describeOp(o: Op): string | null {
  switch (o.op) {
    case "set_registry": {
      const v = o.data.value;
      const names: Record<string, (v: any) => string> = {
        AppsUseLightTheme: (v) => `Apps: ${v ? "light" : "dark"} mode`,
        SystemUsesLightTheme: (v) => `Windows: ${v ? "light" : "dark"} mode`,
        EnableTransparency: (v) => `Transparency effects ${v ? "on" : "off"}`,
        ColorPrevalence: (v) => `Accent colour ${v ? "shown" : "hidden"} (${o.key.includes("DWM") ? "title bars" : "Start & taskbar"})`,
        AccentColor: () => "Window accent colour",
        AccentColorMenu: () => "Start/taskbar accent colour",
        AccentPalette: () => "Windows accent palette (colours the taskbar)",
        StartColorMenu: () => "Start/taskbar colour (dark mode)",
        ColorizationColor: () => "Colorization colour",
        TaskbarAl: (v) => `Windows taskbar icons aligned ${v ? "center" : "left"}`,
      };
      return (names[o.name]?.(v) ?? `${o.name || "(default)"} = ${v}`) + "  ·  HKCU\\" + o.key;
    }
    case "set_native_auto_hide": return `Windows taskbar auto-hide ${o.enabled ? "on" : "off"}`;
    case "set_wallpaper": return `Set wallpaper ${o.resource}`;
    case "reload_cursors": return "Reload cursors";
    case "hide_native_taskbar": return "Hide the Windows taskbar while the FRISTY taskbar runs (restorable)";
    case "start_component": return `Start FRISTY ${o.component.replace("_", " ")}`;
    default: return null;
  }
}

export function PlanView({ plan }: { plan: ApplyPlan }) {
  const visible = plan.ops.map(describeOp).filter(Boolean) as string[];
  return (
    <div className="space-y-3 text-[13px]">
      <div>
        <div className="font-semibold mb-1 flex items-center gap-1.5"><CheckCircle2 size={15} className="text-emerald-400" />Will change</div>
        {visible.length ? <ul className="space-y-0.5 pl-5 list-disc text-ink-200">{visible.map((d, i) => <li key={i}>{d}</li>)}</ul> : <p className="text-ink-400">Only FRISTY's own surfaces — no Windows settings.</p>}
      </div>
      {plan.skipped.length > 0 && (
        <div>
          <div className="font-semibold mb-1 flex items-center gap-1.5"><AlertTriangle size={15} className="text-amber-300" />Not possible on this PC</div>
          <ul className="space-y-1 pl-5 list-disc text-ink-300">{plan.skipped.map((s, i) => <li key={i}><code className="text-[11px]">{s.setting}</code> — {s.reason}</li>)}</ul>
        </div>
      )}
      {plan.notes.map((n, i) => <p key={i} className="flex gap-1.5 text-ink-300"><Info size={14} className="shrink-0 mt-0.5" />{n}</p>)}
    </div>
  );
}

export function ReviewDialog() {
  const { review, closeReview, apply } = useStudio();
  if (!review) return null;
  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/60 p-6" role="dialog" aria-modal="true" aria-label="Review changes">
      <div className="w-[880px] max-h-[90vh] overflow-auto rounded-2xl border border-ink-600 bg-ink-850 p-5 shadow-2xl">
        <h2 className="text-lg font-semibold mb-3">Review changes</h2>
        <DesktopPreview theme={review.theme} height={300} />
        <div className="mt-4"><PlanView plan={review.plan} /></div>
        {review.issues.length > 0 && <div className="mt-3 text-[12px] text-amber-200">Adjusted to safe ranges: {review.issues.map((i) => i.path).join(", ")}</div>}
        {review.lint.map((l, i) => <div key={i} className="mt-1 text-[12px] text-amber-200">⚠ {l.message}</div>)}
        <p className="mt-4 text-[12px] text-ink-400">Before anything changes, FRISTY saves the current values and a restore point. If any step fails, every change is rolled back automatically.</p>
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="ghost" onClick={closeReview}>Cancel</Button>
          <Button onClick={() => apply()}>Apply</Button>
        </div>
      </div>
    </div>
  );
}
