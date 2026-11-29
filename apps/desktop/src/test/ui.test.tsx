import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import builtin from "../generated/builtin.json";
import { buildGroups, Taskbar } from "../surfaces/Taskbar";
import { WidgetFrame, WIDGET_CATALOG } from "../surfaces/Widgets";
import { StudioProvider } from "../studio/ctx";
import { Studio } from "../studio/Studio";
import { api } from "../lib/api";
import { contrast, setPath, surfaceStyle } from "../lib/theme";
import type { Metrics, Theme, WindowInfo } from "../lib/types";

const theme = builtin.default_theme as unknown as Theme;
const win = (hwnd: number, exe: string | null, fg = false): WindowInfo => ({ hwnd, title: `W${hwnd}`, pid: hwnd, exe_path: exe, exe_name: exe?.split("\\").pop() ?? null, minimized: false, maximized: false, foreground: fg, topmost: false, monitor: 0, flashing: false });

describe("taskbar grouping", () => {
  it("puts pinned apps first and groups windows by exe", () => {
    const g = buildGroups([win(1, "C:\\a\\x.exe"), win(2, "C:\\b\\y.exe"), win(3, "C:\\a\\X.EXE")], ["C:\\b\\y.exe"], true);
    expect(g.map((x) => x.key)).toEqual(["c:\\b\\y.exe", "c:\\a\\x.exe"]);
    expect(g[1].windows).toHaveLength(2);
    expect(g[0].pinned).toBe(true);
  });
  it("ungrouped mode gives each window a button", () => {
    expect(buildGroups([win(1, "C:\\a\\x.exe"), win(3, "C:\\a\\x.exe")], [], false)).toHaveLength(2);
  });
  it("renders every edge without crashing", () => {
    for (const edge of ["top", "bottom", "left", "right"] as const) {
      const { unmount } = render(<Taskbar theme={{ ...theme, taskbar: { ...theme.taskbar, edge, use_fristy_taskbar: true } }} windows={[win(1, null, true)]} pinned={[]} preview />);
      expect(screen.getByTestId("taskbar")).toBeInTheDocument();
      expect(screen.getByLabelText("Start")).toBeInTheDocument();
      unmount();
    }
  });
});

describe("honest widgets", () => {
  const nulls: Metrics = { timestamp_ms: 0, cpu_percent: null, ram_used_bytes: null, ram_total_bytes: null, gpu_percent: null, vram_used_bytes: null, vram_total_bytes: null, uptime_secs: null, battery_percent: null, on_ac: null, net_rx_bytes_per_sec: null, net_tx_bytes_per_sec: null, disks: [], temperatures: [], fps: null, phone_battery_percent: null, self_cpu_percent: null, self_ram_bytes: null };
  for (const kind of ["cpu", "gpu", "ram", "vram", "temperatures", "fps", "battery", "phone_battery", "net_speed", "uptime"] as const) {
    it(`${kind} shows Unavailable, never a number, when Windows reports nothing`, () => {
      const { container } = render(<WidgetFrame w={{ id: "x", kind, monitor: 0, x: 0, y: 0, width: 200, height: 100, accent: null, surface: null, settings: {} }} theme={theme} metrics={nulls} preview />);
      expect(container.textContent).toMatch(/Unavailable/);
      expect(container.textContent).not.toMatch(/\d+\s?%/);
    });
  }
  it("shows real values when present", () => {
    const { container } = render(<WidgetFrame w={{ id: "x", kind: "cpu", monitor: 0, x: 0, y: 0, width: 200, height: 100, accent: null, surface: null, settings: {} }} theme={theme} metrics={{ ...nulls, cpu_percent: 42.4 }} preview />);
    expect(container.textContent).toContain("42%");
  });
  it("catalog covers all 25 widget kinds", () => expect(new Set(WIDGET_CATALOG.map((w) => w.kind)).size).toBe(25));
});

describe("theme helpers", () => {
  it("surfaceStyle maps materials", () => {
    const s = surfaceStyle({ ...theme.taskbar.surface, material: "transparent", opacity: 0, blur: 30 }, theme.palette);
    expect(s.background).toBe("rgba(20, 16, 36, 0)");
    expect(s.backdropFilter).toBeUndefined();
    expect(surfaceStyle({ ...theme.taskbar.surface, material: "acrylic", blur: 30 }, theme.palette).backdropFilter).toContain("blur(30px)");
  });
  it("setPath is immutable", () => {
    const t2 = setPath(theme, "taskbar.surface.opacity", 5);
    expect(t2.taskbar.surface.opacity).toBe(5);
    expect(theme.taskbar.surface.opacity).not.toBe(5);
  });
  it("all presets have readable text", () => {
    for (const p of builtin.presets as unknown as Theme[]) expect(contrast(p.palette.foreground, p.palette.background)).toBeGreaterThanOrEqual(4.5);
  });
});

describe("studio (browser preview mode)", () => {
  it("boots, navigates and refuses Windows changes honestly", async () => {
    const boot = await api.boot();
    render(<StudioProvider boot={boot}><Studio /></StudioProvider>);
    expect(screen.getAllByText("FRISTY OS").length).toBeGreaterThan(0);
    for (const page of ["Taskbar", "Start menu", "Desktop", "Theme studio", "Recovery", "Compatibility", "Phone updates", "Store"]) {
      await act(async () => { fireEvent.click(screen.getAllByText(page)[0]); });
    }
    await act(async () => { fireEvent.click(screen.getAllByText("Taskbar")[0]); });
    await act(async () => { fireEvent.click(screen.getByRole("radio", { name: "FRISTY taskbar" })); });
    await act(async () => { fireEvent.click(screen.getByText("Review changes")); });
    await waitFor(() => expect(screen.getByRole("dialog")).toBeInTheDocument());
    await act(async () => { fireEvent.click(screen.getAllByText("Apply").slice(-1)[0]); });
    await waitFor(() => expect(screen.getByText(/Not applied: .*Preview mode/)).toBeInTheDocument());
  });
});

describe("windows taskbar overlays", () => {
  it("renders start button and clock overlays", async () => {
    const { StartButtonOverlay, ClockOverlay } = await import("../surfaces/Overlays");
    const t = { ...theme, taskbar: { ...theme.taskbar, start_button_icon: "fristy://builtin/start/orb", clock: { ...theme.taskbar.clock, show_seconds: true } } };
    render(<><StartButtonOverlay theme={t} /><ClockOverlay theme={t} /></>);
    expect(screen.getByTestId("start-overlay")).toBeInTheDocument();
    expect(screen.getByTestId("clock-overlay").textContent).toMatch(/\d{1,2}:\d{2}:\d{2}/);
  });
  it("taskbar page shows where each option works", async () => {
    const boot = await api.boot();
    render(<StudioProvider boot={boot}><Studio /></StudioProvider>);
    await act(async () => { fireEvent.click(screen.getAllByText("Taskbar")[0]); });
    await waitFor(() => expect(screen.getAllByText(/Windows taskbar · partial/).length).toBeGreaterThan(0));
    expect(screen.getAllByText(/via FRISTY taskbar/).length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Reset taskbar" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Floating · rounded · light" })).toBeInTheDocument();
  });
});
