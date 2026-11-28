import { ReactNode, useId } from "react";

export function Section({ title, desc, children, right }: { title: string; desc?: ReactNode; children: ReactNode; right?: ReactNode }) {
  return (
    <section className="rounded-2xl border border-ink-700 bg-ink-850/80 p-4 mb-4">
      <div className="flex items-start justify-between gap-4 mb-3">
        <div>
          <h3 className="text-[15px] font-semibold text-ink-100">{title}</h3>
          {desc && <p className="text-xs text-ink-300 mt-0.5 max-w-prose">{desc}</p>}
        </div>
        {right}
      </div>
      <div className="space-y-3">{children}</div>
    </section>
  );
}

export function Row({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 min-h-[34px]">
      <div className="min-w-0">
        <div className="text-[13px] text-ink-100">{label}</div>
        {hint && <div className="text-[11px] text-ink-400">{hint}</div>}
      </div>
      <div className="shrink-0 flex items-center gap-2">{children}</div>
    </div>
  );
}

export function Slider({ label, value, min, max, step = 1, unit = "", onChange, hint }: { label: string; value: number; min: number; max: number; step?: number; unit?: string; onChange: (v: number) => void; hint?: ReactNode }) {
  const id = useId();
  return (
    <Row label={label} hint={hint}>
      <input id={id} aria-label={label} type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} className="w-44" />
      <span className="w-14 text-right tabular-nums text-xs text-ink-200">{value}{unit}</span>
    </Row>
  );
}

export function Toggle({ label, checked, onChange, hint, disabled }: { label: string; checked: boolean; onChange: (v: boolean) => void; hint?: ReactNode; disabled?: boolean }) {
  return (
    <Row label={label} hint={hint}>
      <button
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={`focus-ring relative h-6 w-11 rounded-full transition ${checked ? "bg-brand-600" : "bg-ink-600"} ${disabled ? "opacity-40" : ""}`}
      >
        <span className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${checked ? "left-[22px]" : "left-0.5"}`} />
      </button>
    </Row>
  );
}

export function Select<T extends string>({ label, value, options, onChange, hint }: { label: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; hint?: ReactNode }) {
  return (
    <Row label={label} hint={hint}>
      <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value as T)} className="focus-ring rounded-lg bg-ink-700 border border-ink-600 px-2 py-1.5 text-[13px] text-ink-100">
        {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    </Row>
  );
}

export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <Row label={label}>
      <div role="radiogroup" aria-label={label} className="flex rounded-lg bg-ink-700 p-0.5">
        {options.map((o) => (
          <button key={o.value} role="radio" aria-checked={value === o.value} onClick={() => onChange(o.value)}
            className={`focus-ring px-2.5 py-1 text-xs rounded-md transition ${value === o.value ? "bg-brand-600 text-white" : "text-ink-200 hover:text-white"}`}>{o.label}</button>
        ))}
      </div>
    </Row>
  );
}

export function ColorInput({ label, value, onChange, allowAlpha = true }: { label: string; value: string; onChange: (v: string) => void; allowAlpha?: boolean }) {
  const rgb = value.slice(0, 7);
  const alpha = value.length === 9 ? parseInt(value.slice(7, 9), 16) : 255;
  const set = (hex: string, a: number) => onChange(a >= 255 || !allowAlpha ? hex.toUpperCase() : (hex + Math.round(a).toString(16).padStart(2, "0")).toUpperCase());
  return (
    <Row label={label}>
      <input aria-label={label} type="color" value={rgb} onChange={(e) => set(e.target.value, alpha)} className="h-7 w-9 rounded border border-ink-600 bg-transparent" />
      {allowAlpha && <input aria-label={`${label} opacity`} type="range" min={0} max={255} value={alpha} onChange={(e) => set(rgb, Number(e.target.value))} className="w-20" />}
      <code className="text-[11px] text-ink-300 w-20">{value}</code>
    </Row>
  );
}

export function Button({ children, onClick, variant = "primary", disabled, title, small }: { children: ReactNode; onClick?: () => void; variant?: "primary" | "ghost" | "danger"; disabled?: boolean; title?: string; small?: boolean }) {
  const v = variant === "primary" ? "bg-brand-600 hover:bg-brand-500 text-white" : variant === "danger" ? "bg-red-600/90 hover:bg-red-500 text-white" : "bg-ink-700 hover:bg-ink-600 text-ink-100 border border-ink-600";
  return (
    <button title={title} disabled={disabled} onClick={onClick} className={`focus-ring ${small ? "px-2.5 py-1 text-xs" : "px-3.5 py-2 text-[13px]"} rounded-lg font-medium transition disabled:opacity-40 ${v}`}>
      {children}
    </button>
  );
}

export function Badge({ children, tone = "neutral" }: { children: ReactNode; tone?: "neutral" | "ok" | "warn" | "bad" | "brand" }) {
  const c = { neutral: "bg-ink-700 text-ink-200", ok: "bg-emerald-500/15 text-emerald-300", warn: "bg-amber-500/15 text-amber-300", bad: "bg-red-500/15 text-red-300", brand: "bg-brand-600/20 text-brand-400" }[tone];
  return <span className={`inline-flex items-center rounded-full px-2 py-0.5 text-[11px] font-medium ${c}`}>{children}</span>;
}

/** Shows a value or an explicit "Unavailable" — never a made-up number. */
export function Val({ v, unit = "" }: { v: string | number | null | undefined; unit?: string }) {
  if (v == null) return <span className="text-ink-400 italic" title="Windows does not report this value on this PC">Unavailable</span>;
  return <span className="tabular-nums">{v}{unit}</span>;
}
