import { ColorInput, Section, Select, Slider } from "../components/controls";
import { getPath } from "../lib/theme";
import type { Material } from "../lib/types";
import { useStudio } from "./ctx";

const MATERIALS: { value: Material; label: string }[] = [
  { value: "solid", label: "Solid" },
  { value: "transparent", label: "Transparent" },
  { value: "blur", label: "Blur" },
  { value: "acrylic", label: "Acrylic" },
  { value: "mica", label: "Mica (Win 11 22H2+)" },
  { value: "gradient", label: "Gradient" },
];

/** Edits a `Surface` at `path` inside the draft theme. */
export function SurfaceEditor({ path, title = "Appearance" }: { path: string; title?: string }) {
  const { draft, set, boot } = useStudio();
  const s = getPath(draft, path);
  const p = (k: string) => `${path}.${k}`;
  const micaOk = boot.caps.version.build >= 22621;
  return (
    <Section title={title} desc={s.material === "mica" && !micaOk ? "Mica needs Windows 11 22H2 (build 22621). FRISTY falls back to a tinted CSS backdrop on this PC." : "Blur, acrylic and mica are rendered by FRISTY's own windows; Windows' own surfaces are not modified."}>
      <Select label="Material" value={s.material} options={MATERIALS} onChange={(v) => set(p("material"), v)} />
      {s.material === "gradient" ? (
        <>
          <ColorInput label="Gradient from" value={s.gradient.from} onChange={(v) => set(p("gradient.from"), v)} />
          <ColorInput label="Gradient to" value={s.gradient.to} onChange={(v) => set(p("gradient.to"), v)} />
          <Slider label="Gradient angle" value={s.gradient.angle} min={0} max={359} unit="°" onChange={(v) => set(p("gradient.angle"), v)} />
        </>
      ) : (
        <ColorInput label="Background colour" value={s.background} onChange={(v) => set(p("background"), v)} allowAlpha={false} />
      )}
      <Slider label="Opacity" value={s.opacity} min={0} max={100} unit="%" onChange={(v) => set(p("opacity"), v)} />
      <Slider label="Blur" value={s.blur} min={0} max={64} unit="px" onChange={(v) => set(p("blur"), v)} />
      <Slider label="Corner radius" value={s.corner_radius} min={0} max={32} unit="px" onChange={(v) => set(p("corner_radius"), v)} />
      <ColorInput label="Border colour" value={s.border_color} onChange={(v) => set(p("border_color"), v)} />
      <Slider label="Border thickness" value={s.border_width} min={0} max={8} unit="px" onChange={(v) => set(p("border_width"), v)} />
      <Slider label="Shadow" value={s.shadow} min={0} max={64} unit="px" onChange={(v) => set(p("shadow"), v)} />
      <Slider label="Glow" value={s.glow} min={0} max={64} unit="px" onChange={(v) => set(p("glow"), v)} />
      {s.glow > 0 && <ColorInput label="Glow colour" value={s.glow_color} onChange={(v) => set(p("glow_color"), v)} allowAlpha={false} />}
    </Section>
  );
}
