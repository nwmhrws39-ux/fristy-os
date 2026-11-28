//! AI Desktop Designer.
//!
//! Natural-language requests are turned into an [`AiProposal`]: a list of
//! *declarative* actions (theme patches, preset choices, widget additions,
//! undo). Proposals can never contain commands — only data that flows through
//! the same `apply_patch` → `sanitize` → planner → allowlist path as any
//! manual change, and the UI always shows a preview before anything is applied.
//!
//! Two front-ends produce proposals:
//! * [`interpret`] – an offline, deterministic keyword interpreter (English
//!   and Hebrew). Always available, no network.
//! * an optional LLM (e.g. Claude) whose raw output must pass
//!   [`parse_llm_output`], which rejects anything outside the schema.

use crate::color::Color;
use crate::presets;
use crate::theme::{apply_patch, Issue, Theme, WidgetInstance, WidgetKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AiAction {
    UsePreset { id: String },
    Patch { patch: Value },
    AddWidgets { kinds: Vec<WidgetKind> },
    Undo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProposal {
    pub actions: Vec<AiAction>,
    pub explanation: Vec<String>,
}

const NAMED: &[(&[&str], &str)] = &[
    (&["purple", "violet", "סגול"], "#7C3AED"),
    (&["black", "שחור"], "#000000"),
    (&["white", "לבן"], "#FFFFFF"),
    (&["red", "אדום"], "#EF4444"),
    (&["orange", "כתום"], "#F97316"),
    (&["yellow", "צהוב"], "#FACC15"),
    (&["green", "ירוק"], "#22C55E"),
    (&["teal", "טורקיז"], "#14B8A6"),
    (&["cyan", "תכלת"], "#06B6D4"),
    (&["blue", "כחול"], "#3B82F6"),
    (&["pink", "ורוד"], "#EC4899"),
    (&["gold", "זהב"], "#EAB308"),
    (&["grey", "gray", "אפור"], "#6B7280"),
];

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

fn colors_in(text: &str) -> Vec<Color> {
    let mut found: Vec<(usize, Color)> = Vec::new();
    for (names, hex) in NAMED {
        for n in *names {
            if let Some(pos) = text.find(n) {
                // avoid matching "black" inside "amoled black" twice etc.
                if !found.iter().any(|(_, c)| c.to_string() == *hex) {
                    found.push((pos, hex.parse().unwrap()));
                }
            }
        }
    }
    // explicit #hex colours
    for (i, _) in text.match_indices('#') {
        if let Some(h) = text.get(i..i + 7) {
            if let Ok(c) = h.parse::<Color>() {
                found.push((i, c));
            }
        }
    }
    found.sort_by_key(|(p, _)| *p);
    found.into_iter().map(|(_, c)| c).collect()
}

/// Deterministic offline interpreter.
pub fn interpret(request: &str) -> AiProposal {
    let t = request.to_lowercase();
    let mut actions = Vec::new();
    let mut ex = Vec::new();

    if has(&t, &["restore", "undo", "previous", "go back", "שחזר", "בטל", "הקודם"]) {
        return AiProposal { actions: vec![AiAction::Undo], explanation: vec!["Restore the previously applied design (undo).".into()] };
    }

    let presets: &[(&[&str], &str, &str)] = &[
        (&["gaming", "gamer", "גיימינג", "משחק"], "gaming", "Gaming"),
        (&["futuristic", "future", "עתידני"], "futuristic", "Futuristic"),
        (&["minimal", "clean", "מינימלי", "נקי"], "minimal-white", "Minimal White"),
        (&["macos", "mac os", "mac", "apple", "מק"], "mac-inspired", "macOS Inspired"),
        (&["cyberpunk", "סייברפאנק"], "cyberpunk", "Cyberpunk"),
        (&["amoled", "oled"], "amoled-black", "AMOLED Black"),
        (&["retro", "90s", "רטרו"], "retro-windows", "Retro Windows"),
        (&["glass", "frosted", "זכוכית"], "glass", "Glass"),
        (&["professional", "work", "office", "מקצועי"], "clean-professional", "Clean Professional"),
        (&["rgb", "rainbow"], "rgb-gaming", "RGB Gaming"),
        (&["midnight", "night", "לילה"], "midnight", "Midnight"),
    ];
    let mut preset_chosen = false;
    for (words, id, name) in presets {
        if has(&t, words) {
            // "rgb gaming" should win over plain "gaming"
            if *id == "gaming" && has(&t, &["rgb"]) {
                continue;
            }
            actions.push(AiAction::UsePreset { id: (*id).into() });
            ex.push(format!("Start from the built-in \"{name}\" theme."));
            preset_chosen = true;
            break;
        }
    }

    let cols = colors_in(&t);
    let wants_colour = !preset_chosen || cols.len() >= 2 || has(&t, &["color", "colour", "צבע"]);
    if !cols.is_empty() && wants_colour {
        let primary = cols[0];
        let dark = cols.iter().any(|c| c.is_dark()) || has(&t, &["dark", "כהה"]);
        let bg = cols.iter().copied().find(|c| c.is_dark() && *c != primary).unwrap_or(if dark { Color::rgb(0x0b, 0x08, 0x14) } else { Color::rgb(0xfa, 0xfa, 0xfa) });
        let accent = cols.get(1).copied().filter(|c| *c != bg).unwrap_or(primary.mix(Color::WHITE, 0.25));
        let primary = if primary == bg { accent } else { primary };
        let fg = bg.readable_on();
        let surface_bg = bg.mix(primary, 0.12);
        actions.push(AiAction::Patch {
            patch: json!({
                "palette": {"primary": primary, "accent": accent, "background": bg, "foreground": fg, "dark_mode": bg.is_dark()},
                "taskbar": {"surface": {"background": surface_bg, "glow_color": primary}},
                "start_menu": {"surface": {"background": surface_bg}},
                "dock": {"surface": {"background": surface_bg}},
                "native": {"accent_color": primary, "apps_dark_mode": bg.is_dark(), "system_dark_mode": bg.is_dark()}
            }),
        });
        ex.push(format!("Use {primary} as the primary colour on a {bg} background, with readable {fg} text."));
    }

    if has(&t, &["transparent", "see-through", "שקוף", "שקופה"]) {
        let target = if has(&t, &["dock", "דוק"]) { "dock" } else if has(&t, &["start", "התחל"]) { "start_menu" } else { "taskbar" };
        let mut p = json!({});
        p[target] = json!({"surface": {"material": "transparent", "opacity": 0, "blur": 0, "shadow": 0, "border_width": 0}});
        if target == "taskbar" {
            p["taskbar"]["use_fristy_taskbar"] = json!(true);
            ex.push("Make the taskbar fully transparent. The Windows taskbar only supports accent tints, so this uses the FRISTY taskbar.".into());
        } else {
            ex.push(format!("Make the {} fully transparent.", target.replace('_', " ")));
        }
        p["native"] = json!({"transparency_effects": true});
        actions.push(AiAction::Patch { patch: p });
    }
    if has(&t, &["blur", "acrylic", "טשטוש"]) {
        actions.push(AiAction::Patch { patch: json!({"taskbar": {"use_fristy_taskbar": true, "surface": {"material": "acrylic", "blur": 32}}}) });
        ex.push("Use an acrylic blur on the taskbar.".into());
    }
    if has(&t, &["floating", "צף"]) {
        actions.push(AiAction::Patch { patch: json!({"taskbar": {"use_fristy_taskbar": true, "style": "floating", "surface": {"corner_radius": 16}}}) });
        ex.push("Use a floating, rounded taskbar.".into());
    }
    for (words, edge) in [(&["top", "למעלה"][..], "top"), (&["left side", "שמאל"][..], "left"), (&["right side", "ימין"][..], "right")] {
        if has(&t, words) && has(&t, &["taskbar", "שורת המשימות", "bar"]) {
            actions.push(AiAction::Patch { patch: json!({"taskbar": {"use_fristy_taskbar": true, "edge": edge}}) });
            ex.push(format!("Move the FRISTY taskbar to the {edge} edge."));
        }
    }
    if has(&t, &["left align", "align left", "aligned left", "לשמאל"]) {
        actions.push(AiAction::Patch { patch: json!({"taskbar": {"alignment": "left"}, "native": {"taskbar_alignment": "left"}}) });
        ex.push("Left-align taskbar icons.".into());
    }
    if has(&t, &["dock", "דוק"]) && !has(&t, &["transparent", "שקוף"]) {
        actions.push(AiAction::Patch { patch: json!({"dock": {"enabled": true}}) });
        ex.push("Enable the FRISTY dock.".into());
    }
    if has(&t, &["island", "dynamic island", "אי דינמי"]) {
        actions.push(AiAction::Patch { patch: json!({"island": {"enabled": true}}) });
        ex.push("Enable the Dynamic Island.".into());
    }

    let widget_words: &[(&[&str], WidgetKind)] = &[
        (&["cpu", "מעבד"], WidgetKind::Cpu),
        (&["gpu", "graphics", "כרטיס מסך"], WidgetKind::Gpu),
        (&["ram", "memory", "זיכרון"], WidgetKind::Ram),
        (&["clock", "time", "שעון"], WidgetKind::DigitalClock),
        (&["calendar", "לוח שנה"], WidgetKind::Calendar),
        (&["weather", "מזג אוויר"], WidgetKind::Weather),
        (&["battery", "סוללה"], WidgetKind::Battery),
        (&["network", "internet", "רשת"], WidgetKind::NetSpeed),
        (&["storage", "disk", "אחסון"], WidgetKind::Storage),
        (&["music", "spotify", "מוזיקה"], WidgetKind::Music),
        (&["todo", "to-do", "משימות"], WidgetKind::Todo),
        (&["notes", "הערות"], WidgetKind::Notes),
    ];
    if has(&t, &["widget", "ווידג", "וידג"]) || has(&t, &["add", "הוסף"]) {
        let kinds: Vec<_> = widget_words.iter().filter(|(w, _)| has(&t, w)).map(|(_, k)| *k).collect();
        if !kinds.is_empty() {
            ex.push(format!("Add {} widget(s): {:?}.", kinds.len(), kinds));
            actions.push(AiAction::AddWidgets { kinds });
        }
    }

    if actions.is_empty() {
        ex.push("I couldn't map that to a design change. Try naming colours, a style (gaming, minimal, futuristic, macOS), a component (taskbar, dock, widgets) or 'restore'.".into());
    }
    AiProposal { actions, explanation: ex }
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("AI output is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("AI output rejected: {0}")]
    Rejected(String),
}

/// Top-level theme keys an AI patch may touch.
const PATCHABLE: &[&str] = &["palette", "typography", "motion", "taskbar", "start_menu", "dock", "island", "native", "name", "description"];

/// Validate raw LLM output. Accepts only `{"actions":[...], "explanation":[...]}`
/// with known action types, known patch keys and bounded size.
pub fn parse_llm_output(raw: &str) -> Result<AiProposal, AiError> {
    if raw.len() > 64 * 1024 {
        return Err(AiError::Rejected("response too large".into()));
    }
    // tolerate ```json fences
    let s = raw.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    let p: AiProposal = serde_json::from_str(s)?;
    if p.actions.len() > 16 {
        return Err(AiError::Rejected("too many actions".into()));
    }
    for a in &p.actions {
        match a {
            AiAction::Patch { patch } => {
                let obj = patch.as_object().ok_or_else(|| AiError::Rejected("patch must be an object".into()))?;
                for k in obj.keys() {
                    if !PATCHABLE.contains(&k.as_str()) {
                        return Err(AiError::Rejected(format!("patch may not change '{k}'")));
                    }
                }
                if let Some(n) = obj.get("native").and_then(|n| n.as_object()) {
                    for k in ["wallpaper", "cursor_scheme", "sound_scheme"] {
                        if n.contains_key(k) {
                            return Err(AiError::Rejected(format!("AI may not set native.{k}; choose it in the UI")));
                        }
                    }
                }
            }
            AiAction::UsePreset { id } => {
                if presets::builtin(id).is_none() {
                    return Err(AiError::Rejected(format!("unknown preset '{id}'")));
                }
            }
            AiAction::AddWidgets { kinds } if kinds.len() > 12 => return Err(AiError::Rejected("too many widgets".into())),
            _ => {}
        }
    }
    Ok(p)
}

/// The system prompt given to an optional LLM. It describes only the data
/// schema; the model is never offered tools or command execution.
pub fn llm_system_prompt() -> String {
    format!(
        "You convert desktop design requests into JSON for FRISTY OS. Reply with ONLY a JSON object \
{{\"actions\":[...],\"explanation\":[\"...\"]}}. Allowed actions: \
{{\"action\":\"use_preset\",\"id\":<one of {:?}>}}, \
{{\"action\":\"patch\",\"patch\":<JSON merge patch over the theme; allowed top-level keys {:?}>}}, \
{{\"action\":\"add_widgets\",\"kinds\":[...]}}, {{\"action\":\"undo\"}}. \
Colours are \"#RRGGBB\" or \"#RRGGBBAA\". Never output commands, scripts, file paths or URLs.",
        presets::builtin_themes().iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
        PATCHABLE
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub theme: Theme,
    pub issues: Vec<Issue>,
    pub undo_requested: bool,
}

/// Turn a proposal into a concrete preview theme (nothing is applied).
pub fn preview(current: &Theme, p: &AiProposal) -> Result<Preview, serde_json::Error> {
    let mut theme = current.clone();
    let mut issues = Vec::new();
    let mut undo = false;
    for a in &p.actions {
        match a {
            AiAction::UsePreset { id } => {
                if let Some(t) = presets::builtin(id) {
                    let widgets = std::mem::take(&mut theme.widgets);
                    theme = t;
                    theme.widgets = widgets;
                }
            }
            AiAction::Patch { patch } => {
                let (t, mut i) = apply_patch(&theme, patch)?;
                theme = t;
                issues.append(&mut i);
            }
            AiAction::AddWidgets { kinds } => {
                let start = theme.widgets.len();
                for (n, k) in kinds.iter().enumerate() {
                    if theme.widgets.iter().any(|w| w.kind == *k) {
                        continue;
                    }
                    let idx = start + n;
                    theme.widgets.push(WidgetInstance {
                        id: format!("ai-{}-{idx}", serde_json::to_value(k).unwrap().as_str().unwrap_or("w")),
                        kind: *k,
                        x: 40 + (idx as i32 % 4) * 260,
                        y: 60 + (idx as i32 / 4) * 160,
                        ..Default::default()
                    });
                }
                issues.extend(theme.sanitize());
            }
            AiAction::Undo => undo = true,
        }
    }
    theme.id = if theme.id == "custom" || theme.id.starts_with("ai-") { theme.id } else { format!("ai-{}", theme.id) };
    Ok(Preview { theme, issues, undo_requested: undo })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Material;

    #[test]
    fn purple_and_black() {
        let p = interpret("Make my desktop purple and black.");
        let pv = preview(&Theme::default(), &p).unwrap();
        assert_eq!(pv.theme.palette.primary.to_string(), "#7C3AED");
        assert_eq!(pv.theme.palette.background, Color::BLACK);
        assert_eq!(pv.theme.palette.foreground, Color::WHITE);
        assert!(pv.theme.palette.dark_mode);
    }

    #[test]
    fn transparent_taskbar_uses_fristy_taskbar() {
        let pv = preview(&Theme::default(), &interpret("Make my taskbar transparent")).unwrap();
        assert!(pv.theme.taskbar.use_fristy_taskbar);
        assert_eq!(pv.theme.taskbar.surface.material, Material::Transparent);
    }

    #[test]
    fn presets_and_widgets() {
        assert_eq!(interpret("Create a gaming desktop").actions[0], AiAction::UsePreset { id: "gaming".into() });
        assert_eq!(interpret("make it look like macOS").actions[0], AiAction::UsePreset { id: "mac-inspired".into() });
        assert_eq!(interpret("Create a minimal workspace").actions[0], AiAction::UsePreset { id: "minimal-white".into() });
        assert_eq!(interpret("Make my desktop look futuristic").actions[0], AiAction::UsePreset { id: "futuristic".into() });
        let pv = preview(&Theme::default(), &interpret("Add CPU and GPU widgets")).unwrap();
        let kinds: Vec<_> = pv.theme.widgets.iter().map(|w| w.kind).collect();
        assert_eq!(kinds, vec![WidgetKind::Cpu, WidgetKind::Gpu]);
        assert_eq!(interpret("Restore my previous desktop design").actions, vec![AiAction::Undo]);
    }

    #[test]
    fn hebrew() {
        let pv = preview(&Theme::default(), &interpret("תעשה לי שולחן עבודה סגול ושחור")).unwrap();
        assert_eq!(pv.theme.palette.primary.to_string(), "#7C3AED");
        assert_eq!(interpret("שחזר את העיצוב הקודם").actions, vec![AiAction::Undo]);
    }

    #[test]
    fn llm_output_is_constrained() {
        assert!(parse_llm_output(r#"{"actions":[{"action":"run","cmd":"del C:\\"}],"explanation":[]}"#).is_err());
        assert!(parse_llm_output(r#"{"actions":[{"action":"patch","patch":{"widgets":[]}}],"explanation":[]}"#).is_err());
        assert!(parse_llm_output(r#"{"actions":[{"action":"patch","patch":{"native":{"wallpaper":"x"}}}],"explanation":[]}"#).is_err());
        assert!(parse_llm_output(r#"{"actions":[{"action":"use_preset","id":"nope"}],"explanation":[]}"#).is_err());
        let ok = parse_llm_output("```json\n{\"actions\":[{\"action\":\"patch\",\"patch\":{\"taskbar\":{\"height\":9999}}}],\"explanation\":[\"tall\"]}\n```").unwrap();
        let pv = preview(&Theme::default(), &ok).unwrap();
        assert_eq!(pv.theme.taskbar.height, 96, "still clamped by sanitize");
    }

    #[test]
    fn nonsense_produces_no_actions() {
        assert!(interpret("qwertyuiop").actions.is_empty());
    }
}
