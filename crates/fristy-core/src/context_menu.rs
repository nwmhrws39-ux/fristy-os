//! Custom Explorer context-menu actions.
//!
//! Actions are declarative. They are registered per-user under
//! `HKCU\Software\Classes\<target>\shell\FRISTY.<id>` (classic menu, shown
//! under "Show more options" on Windows 11). The command line is *generated*
//! from a validated action type — users never type a raw command, and the
//! built-in actions all route through `FristyOS.exe --action <name> "<path>"`,
//! where FRISTY re-validates the path before doing anything.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Any file (`*`)
    Files,
    /// Folders (`Directory`)
    Folders,
    /// Folder background (`Directory\Background`)
    Background,
}

impl Target {
    pub fn class_key(&self) -> &'static str {
        match self {
            Target::Files => r"Software\Classes\*\shell",
            Target::Folders => r"Software\Classes\Directory\shell",
            Target::Background => r"Software\Classes\Directory\Background\shell",
        }
    }
    /// Explorer placeholder: %1 = selected item, %V = folder for background.
    fn placeholder(&self) -> &'static str {
        match self {
            Target::Background => "%V",
            _ => "%1",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionKind {
    OpenFristyApp { app: String },
    OpenTerminal,
    CopyPath,
    ConvertImage { to: ImageFormat },
    ScanWithAntivirus,
    Analyze,
    Compress,
    MoveTo { folder_id: KnownFolder },
    /// Open the item with a user-selected application.
    OpenWith { exe_path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    Png,
    Jpg,
    Webp,
    Bmp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum KnownFolder {
    Documents,
    Downloads,
    Pictures,
    Videos,
    Music,
    Desktop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuAction {
    pub id: String,
    pub label: String,
    pub targets: Vec<Target>,
    pub kind: ActionKind,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}
fn yes() -> bool {
    true
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum MenuError {
    #[error("invalid id")]
    Id,
    #[error("invalid label")]
    Label,
    #[error("no targets")]
    Targets,
    #[error("application not allowed: {0}")]
    App(String),
    #[error("action not valid for target {0:?}")]
    TargetMismatch(Target),
}

pub const FRISTY_APPS: &[&str] = &[
    "antivirus", "pc-check", "tweaks", "cleaner", "pc-remote", "task-manager", "launcher", "ai", "game-translator", "pc-manager",
];

/// Interpreters and shells that could turn a menu entry into arbitrary code
/// execution; never allowed for `OpenWith`.
const DENIED_EXES: &[&str] = &[
    "cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe", "cscript.exe", "mshta.exe", "rundll32.exe", "regsvr32.exe", "msiexec.exe",
    "reg.exe", "regedit.exe", "bash.exe", "wsl.exe", "certutil.exe", "bitsadmin.exe", "schtasks.exe", "sc.exe", "net.exe", "msbuild.exe",
    "installutil.exe", "forfiles.exe", "conhost.exe", "python.exe", "pythonw.exe", "node.exe", "java.exe", "javaw.exe",
];

fn validate_exe_path(p: &str) -> Result<(), MenuError> {
    let err = || MenuError::App(p.chars().take(120).collect());
    let lower = p.to_ascii_lowercase().replace('/', "\\");
    let file = lower.rsplit('\\').next().unwrap_or("");
    let drive_abs = lower.len() > 3 && lower.as_bytes()[1] == b':' && lower.as_bytes()[2] == b'\\' && lower.as_bytes()[0].is_ascii_alphabetic();
    if !drive_abs || !file.ends_with(".exe") || p.contains('"') || p.contains('%') || p.contains("..") || p.chars().any(|c| c.is_control()) || p.len() > 260 {
        return Err(err());
    }
    if DENIED_EXES.contains(&file) {
        return Err(err());
    }
    for bad in ["\\temp\\", "\\appdata\\local\\temp\\", "\\downloads\\", "\\$recycle.bin\\"] {
        if lower.contains(bad) {
            return Err(err());
        }
    }
    Ok(())
}

impl MenuAction {
    pub fn validate(&self) -> Result<(), MenuError> {
        if self.id.is_empty() || self.id.len() > 40 || !self.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(MenuError::Id);
        }
        if self.label.trim().is_empty() || self.label.len() > 80 || self.label.chars().any(|c| c.is_control() || c == '"') {
            return Err(MenuError::Label);
        }
        if self.targets.is_empty() {
            return Err(MenuError::Targets);
        }
        match &self.kind {
            ActionKind::OpenFristyApp { app } if !FRISTY_APPS.contains(&app.as_str()) => return Err(MenuError::App(app.clone())),
            ActionKind::OpenWith { exe_path } => validate_exe_path(exe_path)?,
            ActionKind::ConvertImage { .. } | ActionKind::Analyze | ActionKind::ScanWithAntivirus => {
                if let Some(t) = self.targets.iter().find(|t| **t == Target::Background) {
                    return Err(MenuError::TargetMismatch(*t));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Generate the exact `command` default value for a target. `fristy_exe`
    /// is FRISTY's own install path (resolved at runtime, never user input).
    pub fn command_line(&self, target: Target, fristy_exe: &str) -> Result<String, MenuError> {
        self.validate()?;
        let ph = target.placeholder();
        let fx = |action: &str| format!("\"{fristy_exe}\" --action {action} \"{ph}\"");
        Ok(match &self.kind {
            ActionKind::OpenFristyApp { app } => format!("\"{fristy_exe}\" --open-app {app}"),
            ActionKind::OpenTerminal => {
                let dir = if target == Target::Files { "%W" } else { ph };
                format!("wt.exe -d \"{dir}\"")
            }
            ActionKind::CopyPath => fx("copy-path"),
            ActionKind::ConvertImage { to } => format!("\"{fristy_exe}\" --action convert-image --to {} \"{ph}\"", serde_json::to_value(to).unwrap().as_str().unwrap()),
            ActionKind::ScanWithAntivirus => fx("scan"),
            ActionKind::Analyze => fx("analyze"),
            ActionKind::Compress => fx("compress"),
            ActionKind::MoveTo { folder_id } => format!("\"{fristy_exe}\" --action move --folder {} \"{ph}\"", serde_json::to_value(folder_id).unwrap().as_str().unwrap()),
            ActionKind::OpenWith { exe_path } => format!("\"{exe_path}\" \"{ph}\""),
        })
    }

    pub fn registry_key(&self, target: Target) -> String {
        format!(r"{}\FRISTY.{}", target.class_key(), self.id)
    }
}

/// Context-menu registry keys FRISTY may create/delete: only `FRISTY.*`
/// verbs under the three per-user class keys.
pub fn is_allowed_menu_key(key: &str) -> bool {
    [Target::Files, Target::Folders, Target::Background].iter().any(|t| {
        let prefix = format!(r"{}\FRISTY.", t.class_key());
        key.len() > prefix.len()
            && key[..prefix.len()].eq_ignore_ascii_case(&prefix)
            && key[prefix.len()..].split('\\').next().map(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).unwrap_or(false)
            && key[prefix.len()..].split('\\').skip(1).all(|seg| seg.eq_ignore_ascii_case("command"))
    })
}

pub fn default_actions() -> Vec<MenuAction> {
    use ActionKind::*;
    let m = |id: &str, label: &str, targets: Vec<Target>, kind| MenuAction { id: id.into(), label: label.into(), targets, kind, icon: None, enabled: true };
    vec![
        m("open-terminal", "Open terminal here", vec![Target::Folders, Target::Background], OpenTerminal),
        m("copy-path", "Copy full path", vec![Target::Files, Target::Folders], CopyPath),
        m("scan", "Scan with FRISTY Antivirus", vec![Target::Files, Target::Folders], ScanWithAntivirus),
        m("analyze", "Analyze with FRISTY", vec![Target::Files], Analyze),
        m("compress", "Compress to ZIP", vec![Target::Files, Target::Folders], Compress),
        m("to-png", "Convert image to PNG", vec![Target::Files], ConvertImage { to: ImageFormat::Png }),
        m("move-docs", "Move to Documents", vec![Target::Files], MoveTo { folder_id: KnownFolder::Documents }),
        m("open-fristy", "Open FRISTY PC Manager", vec![Target::Background], OpenFristyApp { app: "pc-manager".into() }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXE: &str = r"C:\Program Files\FRISTY OS\FristyOS.exe";

    #[test]
    fn defaults_valid_and_commands_quoted() {
        for a in default_actions() {
            a.validate().unwrap();
            for t in &a.targets {
                let c = a.command_line(*t, EXE).unwrap();
                assert!(!c.contains("cmd") && !c.contains("powershell"), "{c}");
                assert!(is_allowed_menu_key(&a.registry_key(*t)));
                assert!(is_allowed_menu_key(&format!(r"{}\command", a.registry_key(*t))));
            }
        }
        let a = &default_actions()[1];
        assert_eq!(a.command_line(Target::Files, EXE).unwrap(), format!("\"{EXE}\" --action copy-path \"%1\""));
    }

    #[test]
    fn rejects_dangerous_open_with() {
        for p in [r"C:\Windows\System32\cmd.exe", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", r"C:\Users\a\Downloads\x.exe", r"C:\Users\a\AppData\Local\Temp\x.exe", r"notepad.exe", r"C:\a\b.bat", "C:\\a\\\"b.exe", r"\\server\share\x.exe", r"C:\x\%TEMP%\a.exe"] {
            let a = MenuAction { id: "x".into(), label: "X".into(), targets: vec![Target::Files], kind: ActionKind::OpenWith { exe_path: p.into() }, icon: None, enabled: true };
            assert!(a.validate().is_err(), "{p}");
        }
        let ok = MenuAction { id: "code".into(), label: "Open in editor".into(), targets: vec![Target::Files], kind: ActionKind::OpenWith { exe_path: r"C:\Program Files\Editor\editor.exe".into() }, icon: None, enabled: true };
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn rejects_bad_ids_labels_and_keys() {
        let mut a = default_actions()[0].clone();
        a.id = "a\\..\\b".into();
        assert_eq!(a.validate(), Err(MenuError::Id));
        let mut a = default_actions()[0].clone();
        a.label = "x\" & calc".into();
        assert_eq!(a.validate(), Err(MenuError::Label));
        assert!(!is_allowed_menu_key(r"Software\Classes\*\shell\open\command"));
        assert!(!is_allowed_menu_key(r"Software\Classes\exefile\shell\FRISTY.x"));
        assert!(!is_allowed_menu_key(r"Software\Classes\*\shell\FRISTY."));
        assert!(!is_allowed_menu_key(r"Software\Classes\*\shell\FRISTY.x\other"));
        let mut a = default_actions()[3].clone();
        a.targets = vec![Target::Background];
        assert!(a.validate().is_err());
    }
}
