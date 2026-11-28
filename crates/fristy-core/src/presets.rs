//! Built-in themes. All assets referenced here are original FRISTY assets
//! (generated gradients / bundled originals under `fristy://builtin/...`).

use crate::color::Color;
use crate::theme::*;

fn c(s: &str) -> Color {
    s.parse().expect("preset colour")
}

fn base(id: &str, name: &str, desc: &str) -> Theme {
    Theme {
        id: id.into(),
        name: name.into(),
        author: "FRISTY".into(),
        description: desc.into(),
        wallpaper: Some(format!("fristy://builtin/wallpapers/{id}")),
        native: crate::theme::NativeSettings { wallpaper: Some(format!("fristy://builtin/wallpapers/{id}")), ..Default::default() },
        ..Theme::default()
    }
}

fn palette(t: &mut Theme, primary: &str, secondary: &str, accent: &str, bg: &str, fg: &str, dark: bool) {
    t.palette = Palette { primary: c(primary), secondary: c(secondary), accent: c(accent), background: c(bg), foreground: c(fg), dark_mode: dark };
    t.native.apps_dark_mode = Some(dark);
    t.native.system_dark_mode = Some(dark);
    t.native.accent_color = Some(c(primary));
}

fn surface_all(t: &mut Theme, f: impl Fn(&mut Surface)) {
    f(&mut t.taskbar.surface);
    f(&mut t.start_menu.surface);
    f(&mut t.dock.surface);
}

pub fn builtin_themes() -> Vec<Theme> {
    let mut out = Vec::new();

    let mut t = base("fristy-purple", "FRISTY Purple", "The signature FRISTY look: deep violet acrylic with soft glow.");
    palette(&mut t, "#7C3AED", "#0EA5E9", "#A855F7", "#0B0814", "#F5F3FF", true);
    surface_all(&mut t, |s| { s.background = c("#1A1030"); s.glow = 12; s.glow_color = c("#8B5CF6"); });
    t.taskbar.style = TaskbarStyle::Floating;
    t.taskbar.surface.corner_radius = 14;
    t.island.enabled = true;
    out.push(t);

    let mut t = base("cyberpunk", "Cyberpunk", "Neon yellow and magenta on near-black, hard edges.");
    palette(&mut t, "#FCEE0A", "#FF2A6D", "#05D9E8", "#0D0221", "#F8F8F2", true);
    surface_all(&mut t, |s| { s.material = Material::Solid; s.background = c("#120428"); s.corner_radius = 2; s.border_color = c("#FF2A6D"); s.border_width = 2; s.glow = 18; s.glow_color = c("#FF2A6D"); });
    t.typography.family = "\"Cascadia Code\", Consolas, monospace".into();
    t.taskbar.indicator = Indicator::Line;
    t.taskbar.hover_animation = HoverAnimation::Glow;
    out.push(t);

    let mut t = base("amoled-black", "AMOLED Black", "Pure black surfaces for OLED panels and minimal power draw.");
    palette(&mut t, "#FFFFFF", "#9CA3AF", "#22D3EE", "#000000", "#FFFFFF", true);
    surface_all(&mut t, |s| { s.material = Material::Solid; s.background = Color::BLACK; s.opacity = 100; s.blur = 0; s.shadow = 0; s.border_color = c("#1F1F1F"); });
    t.motion.speed_percent = 80;
    out.push(t);

    let mut t = base("minimal-white", "Minimal White", "Bright, quiet and uncluttered.");
    palette(&mut t, "#111827", "#6B7280", "#2563EB", "#FAFAFA", "#111827", false);
    surface_all(&mut t, |s| { s.background = c("#FFFFFF"); s.opacity = 88; s.border_color = c("#00000014"); s.shadow = 10; });
    t.taskbar.indicator = Indicator::Dot;
    out.push(t);

    let mut t = base("glass", "Glass", "Heavy blur and thin highlights, like frosted glass.");
    palette(&mut t, "#60A5FA", "#A78BFA", "#F472B6", "#0F172A", "#F8FAFC", true);
    surface_all(&mut t, |s| { s.material = Material::Blur; s.background = c("#FFFFFF"); s.opacity = 14; s.blur = 40; s.border_color = c("#FFFFFF40"); s.corner_radius = 18; });
    t.taskbar.style = TaskbarStyle::Floating;
    t.native.transparency_effects = Some(true);
    out.push(t);

    let mut t = base("neon-blue", "Neon Blue", "Electric blue glow on midnight navy.");
    palette(&mut t, "#3B82F6", "#06B6D4", "#22D3EE", "#030712", "#E0F2FE", true);
    surface_all(&mut t, |s| { s.background = c("#071330"); s.glow = 20; s.glow_color = c("#3B82F6"); s.border_color = c("#3B82F680"); });
    out.push(t);

    let mut t = base("gaming", "Gaming", "Low-distraction red/black layout tuned for play; animations trimmed.");
    palette(&mut t, "#EF4444", "#F97316", "#FACC15", "#09090B", "#FAFAFA", true);
    surface_all(&mut t, |s| { s.material = Material::Solid; s.background = c("#111113"); s.corner_radius = 6; s.border_color = c("#EF444455"); });
    t.motion.speed_percent = 150;
    t.taskbar.auto_hide = true;
    t.island.enabled = true;
    t.island.modules = vec![IslandModule::Fps, IslandModule::Cpu, IslandModule::Gpu, IslandModule::Ram, IslandModule::Microphone];
    out.push(t);

    let mut t = base("retro-windows", "Retro Windows", "Grey bevels and teal desktop, an original homage to 90s desktops.");
    palette(&mut t, "#000080", "#008080", "#C0C0C0", "#008080", "#000000", false);
    surface_all(&mut t, |s| { s.material = Material::Solid; s.background = c("#C0C0C0"); s.opacity = 100; s.corner_radius = 0; s.blur = 0; s.shadow = 0; s.border_color = c("#FFFFFF"); s.border_width = 2; });
    t.typography.family = "Tahoma, \"MS Sans Serif\", sans-serif".into();
    t.taskbar.alignment = Alignment::Left;
    t.taskbar.show_labels = true;
    t.taskbar.hover_animation = HoverAnimation::None;
    t.taskbar.open_animation = OpenAnimation::None;
    t.start_menu.layout = StartLayout::Windows10;
    t.start_menu.grid = false;
    t.motion.speed_percent = 0;
    t.palette.foreground = c("#000000");
    t.palette.background = c("#C0C0C0");
    out.push(t);

    let mut t = base("mac-inspired", "macOS Inspired", "Top bar, bottom dock with magnification and a launcher grid.");
    palette(&mut t, "#0A84FF", "#5E5CE6", "#FF9F0A", "#1C1C1E", "#F2F2F7", true);
    t.taskbar.use_fristy_taskbar = true;
    t.taskbar.edge = Edge::Top;
    t.taskbar.height = 28;
    t.taskbar.icon_size = 16;
    t.taskbar.alignment = Alignment::Left;
    t.taskbar.surface.material = Material::Blur;
    t.taskbar.surface.opacity = 55;
    t.dock.enabled = true;
    t.dock.surface.material = Material::Blur;
    t.dock.surface.opacity = 40;
    t.start_menu.layout = StartLayout::Launcher;
    t.start_menu.enabled = true;
    t.native.taskbar_auto_hide = Some(true);
    out.push(t);

    let mut t = base("futuristic", "Futuristic", "Cyan holographic panels with segmented taskbar.");
    palette(&mut t, "#22D3EE", "#818CF8", "#F0ABFC", "#020617", "#ECFEFF", true);
    surface_all(&mut t, |s| { s.background = c("#0B1E33"); s.opacity = 70; s.glow = 14; s.glow_color = c("#22D3EE"); s.border_color = c("#22D3EE66"); s.corner_radius = 10; });
    t.taskbar.style = TaskbarStyle::Segmented;
    t.island.enabled = true;
    out.push(t);

    let mut t = base("transparent", "Transparent", "As little chrome as possible; wallpaper shows through.");
    palette(&mut t, "#FFFFFF", "#E5E7EB", "#38BDF8", "#111827", "#FFFFFF", true);
    surface_all(&mut t, |s| { s.material = Material::Transparent; s.opacity = 0; s.blur = 0; s.shadow = 0; s.border_width = 0; });
    t.native.transparency_effects = Some(true);
    out.push(t);

    let mut t = base("midnight", "Midnight", "Deep indigo for late-night work.");
    palette(&mut t, "#6366F1", "#8B5CF6", "#38BDF8", "#0B1020", "#E0E7FF", true);
    surface_all(&mut t, |s| { s.background = c("#12172E"); s.opacity = 90; });
    out.push(t);

    let mut t = base("clean-professional", "Clean Professional", "Neutral greys, left-aligned taskbar, no glow.");
    palette(&mut t, "#2563EB", "#475569", "#0EA5E9", "#F1F5F9", "#0F172A", false);
    surface_all(&mut t, |s| { s.material = Material::Mica; s.background = c("#F8FAFC"); s.opacity = 92; s.glow = 0; s.corner_radius = 8; s.border_color = c("#0F172A1A"); });
    t.taskbar.alignment = Alignment::Left;
    t.native.taskbar_alignment = Some(Alignment::Left);
    out.push(t);

    let mut t = base("rgb-gaming", "RGB Gaming", "Animated rainbow accents. Animations pause in games automatically.");
    palette(&mut t, "#FF0080", "#00FFFF", "#80FF00", "#050505", "#FFFFFF", true);
    surface_all(&mut t, |s| { s.material = Material::Gradient; s.gradient = Gradient { from: c("#FF008055"), to: c("#00FFFF55"), angle: 90 }; s.glow = 24; s.glow_color = c("#FF0080"); });
    t.taskbar.hover_animation = HoverAnimation::Bounce;
    t.island.enabled = true;
    t.island.modules = vec![IslandModule::Fps, IslandModule::Gpu, IslandModule::Media];
    out.push(t);

    let t = base("custom", "Custom User Theme", "Start from sensible defaults and make it yours.");
    out.push(t);

    for t in &mut out {
        let issues = t.sanitize();
        debug_assert!(issues.is_empty(), "preset {} has issues: {:?}", t.id, issues);
    }
    out
}

pub fn builtin(id: &str) -> Option<Theme> {
    builtin_themes().into_iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fifteen_presets_all_valid_and_readable() {
        let all = builtin_themes();
        assert_eq!(all.len(), 15);
        let mut ids: Vec<_> = all.iter().map(|t| t.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 15, "unique ids");
        for mut t in all {
            assert!(t.sanitize().is_empty(), "{} needs sanitising", t.id);
            assert!(t.lint().iter().all(|i| !i.path.starts_with("palette")), "{} has poor contrast: {:?}", t.id, t.lint());
        }
    }
}
