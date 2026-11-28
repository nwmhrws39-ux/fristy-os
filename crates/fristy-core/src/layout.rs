//! Geometry of FRISTY surfaces on a monitor (physical pixels). Pure, so the
//! placement of every surface is unit-tested for each edge/style/DPI.

use crate::theme::{DockConfig, Edge, IslandConfig, StartMenuConfig, TaskbarConfig, TaskbarStyle};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn from_ltrb(l: i32, t: i32, r: i32, b: i32) -> Self {
        Self { x: l, y: t, w: r - l, h: b - t }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
}

pub fn scale(px: u32, dpi: u32) -> i32 {
    ((px as u64 * dpi.max(96) as u64 + 48) / 96) as i32
}

fn vertical(e: Edge) -> bool {
    matches!(e, Edge::Left | Edge::Right)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BarPlacement {
    /// Where the window goes.
    pub window: Rect,
    /// Thickness to reserve as an AppBar (0 = don't reserve: auto-hide).
    pub reserve: i32,
}

/// Taskbar window rect. `area` is the region left for us on that edge (the
/// monitor rect, or the AppBar rect Windows granted).
pub fn taskbar(cfg: &TaskbarConfig, monitor: Rect, dpi: u32) -> BarPlacement {
    let t = scale(cfg.height as u32, dpi);
    let floating = matches!(cfg.style, TaskbarStyle::Floating | TaskbarStyle::Segmented | TaskbarStyle::Compact);
    let m = if floating { scale(cfg.margin as u32, dpi) } else { 0 };
    let along = if vertical(cfg.edge) { monitor.h } else { monitor.w };
    let len = match cfg.style {
        TaskbarStyle::FullWidth => along,
        TaskbarStyle::Segmented => along - 2 * m,
        TaskbarStyle::Floating => (along as i64 * cfg.width_percent as i64 / 100) as i32,
        TaskbarStyle::Compact => ((along as i64 * cfg.width_percent as i64 / 100) as i32).min(scale(900, dpi)),
    }
    .clamp(t, along);
    let offset = (along - len) / 2;
    let window = match cfg.edge {
        Edge::Bottom => Rect { x: monitor.x + offset, y: monitor.bottom() - t - m, w: len, h: t },
        Edge::Top => Rect { x: monitor.x + offset, y: monitor.y + m, w: len, h: t },
        Edge::Left => Rect { x: monitor.x + m, y: monitor.y + offset, w: t, h: len },
        Edge::Right => Rect { x: monitor.right() - t - m, y: monitor.y + offset, w: t, h: len },
    };
    BarPlacement { window, reserve: if cfg.auto_hide { 0 } else { t + m * 2 } }
}

/// Dock: centred on its edge inside the work area, sized for `n` icons.
pub fn dock(cfg: &DockConfig, work: Rect, dpi: u32, n: usize) -> Rect {
    let icon = scale(cfg.icon_size as u32, dpi);
    let gap = scale(cfg.spacing as u32, dpi);
    let pad = scale(12, dpi);
    // room for magnified icons above the bar
    let mag = (icon as i64 * cfg.magnification as i64 / 100) as i32;
    let n = n.max(1) as i32;
    let along_len = (n * icon + (n - 1) * gap + 2 * pad).min(if vertical(cfg.edge) { work.h } else { work.w });
    let thick = mag + pad * 2;
    let m = scale(8, dpi);
    match cfg.edge {
        Edge::Bottom => Rect { x: work.x + (work.w - along_len) / 2, y: work.bottom() - thick - m, w: along_len, h: thick },
        Edge::Top => Rect { x: work.x + (work.w - along_len) / 2, y: work.y + m, w: along_len, h: thick },
        Edge::Left => Rect { x: work.x + m, y: work.y + (work.h - along_len) / 2, w: thick, h: along_len },
        Edge::Right => Rect { x: work.right() - thick - m, y: work.y + (work.h - along_len) / 2, w: thick, h: along_len },
    }
}

/// Dynamic Island window: sized for the *expanded* state so expansion is a
/// pure CSS animation (no window resize flicker); the transparent area is
/// click-through via the frontend's hit-testing.
pub fn island(cfg: &IslandConfig, monitor: Rect, dpi: u32) -> Rect {
    let w = scale(cfg.expanded_width as u32, dpi);
    let h = scale(180, dpi);
    let cx = monitor.x + monitor.w / 2 + (monitor.w as i64 * cfg.offset_percent as i64 / 100) as i32;
    let x = (cx - w / 2).clamp(monitor.x, monitor.right() - w);
    let y = if cfg.edge == Edge::Bottom { monitor.bottom() - h - scale(8, dpi) } else { monitor.y + scale(6, dpi) };
    Rect { x, y, w, h }
}

/// Start menu, anchored to the Start button of a taskbar placement.
pub fn start_menu(cfg: &StartMenuConfig, bar: &BarPlacement, edge: Edge, work: Rect, dpi: u32, start_button_at_start: bool) -> Rect {
    use crate::theme::StartLayout;
    if matches!(cfg.layout, StartLayout::Fullscreen | StartLayout::Launcher) {
        return work;
    }
    let w = scale(cfg.width as u32, dpi).min(work.w);
    let h = scale(cfg.height as u32, dpi).min(work.h);
    let gap = scale(8, dpi);
    let b = bar.window;
    let (mut x, mut y) = match edge {
        Edge::Bottom => (if start_button_at_start { b.x } else { b.x + (b.w - w) / 2 }, b.y - h - gap),
        Edge::Top => (if start_button_at_start { b.x } else { b.x + (b.w - w) / 2 }, b.bottom() + gap),
        Edge::Left => (b.right() + gap, b.y),
        Edge::Right => (b.x - w - gap, b.y),
    };
    x = x.clamp(work.x, work.right() - w);
    y = y.clamp(work.y, work.bottom() - h);
    Rect { x, y, w, h }
}

/// Panels (quick settings, notification center) open at the far end of the bar.
pub fn panel(bar: &BarPlacement, edge: Edge, work: Rect, dpi: u32, w_dip: u32, h_dip: u32) -> Rect {
    let w = scale(w_dip, dpi).min(work.w);
    let h = scale(h_dip, dpi).min(work.h);
    let gap = scale(8, dpi);
    let b = bar.window;
    let (x, y) = match edge {
        Edge::Bottom => (b.right() - w, b.y - h - gap),
        Edge::Top => (b.right() - w, b.bottom() + gap),
        Edge::Left => (b.right() + gap, b.bottom() - h),
        Edge::Right => (b.x - w - gap, b.bottom() - h),
    };
    Rect { x: x.clamp(work.x, work.right() - w), y: y.clamp(work.y, work.bottom() - h), w, h }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MON: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };

    #[test]
    fn full_width_bottom_at_100_and_150_percent() {
        let c = TaskbarConfig::default();
        let p = taskbar(&c, MON, 96);
        assert_eq!(p.window, Rect { x: 0, y: 1032, w: 1920, h: 48 });
        assert_eq!(p.reserve, 48);
        let p = taskbar(&c, Rect { x: 0, y: 0, w: 2880, h: 1620 }, 144);
        assert_eq!(p.window.h, 72);
        assert_eq!(p.window.bottom(), 1620);
    }

    #[test]
    fn all_edges_stay_on_monitor_including_secondary() {
        let second = Rect { x: -1280, y: 200, w: 1280, h: 1024 };
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            for style in [TaskbarStyle::FullWidth, TaskbarStyle::Floating, TaskbarStyle::Segmented, TaskbarStyle::Compact] {
                let c = TaskbarConfig { edge, style, ..Default::default() };
                for (m, dpi) in [(MON, 96), (second, 120)] {
                    let p = taskbar(&c, m, dpi);
                    assert!(m.contains(&p.window), "{edge:?} {style:?} {:?} not in {m:?}", p.window);
                }
            }
        }
    }

    #[test]
    fn floating_is_centered_with_margin_and_autohide_reserves_nothing() {
        let c = TaskbarConfig { style: TaskbarStyle::Floating, width_percent: 50, margin: 10, auto_hide: true, ..Default::default() };
        let p = taskbar(&c, MON, 96);
        assert_eq!(p.window, Rect { x: 480, y: 1080 - 48 - 10, w: 960, h: 48 });
        assert_eq!(p.reserve, 0);
    }

    #[test]
    fn dock_and_island_and_start() {
        let work = Rect { x: 0, y: 0, w: 1920, h: 1032 };
        let d = dock(&DockConfig::default(), work, 96, 8);
        assert!(work.contains(&d));
        assert_eq!(d.x + d.w / 2, 960);
        let i = island(&IslandConfig::default(), MON, 96);
        assert!(MON.contains(&i) && i.y == 6);
        let bar = taskbar(&TaskbarConfig::default(), MON, 96);
        let s = start_menu(&StartMenuConfig::default(), &bar, Edge::Bottom, work, 96, false);
        assert!(work.contains(&s));
        assert!(s.bottom() <= bar.window.y);
        let p = panel(&bar, Edge::Bottom, work, 96, 360, 520);
        assert!(work.contains(&p) && p.right() == 1920);
    }
}
