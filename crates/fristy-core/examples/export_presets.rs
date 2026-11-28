//! Writes built-in themes, the default theme and profiles as JSON for the UI.
fn main() {
    let out = serde_json::json!({
        "default_theme": fristy_core::theme::Theme::default(),
        "presets": fristy_core::presets::builtin_themes(),
        "profiles": fristy_core::profiles::builtin_profiles(),
        "context_menu": fristy_core::context_menu::default_actions(),
        "capabilities_22631": fristy_core::capability::detect(fristy_core::capability::WindowsVersion::new(22631), true),
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
