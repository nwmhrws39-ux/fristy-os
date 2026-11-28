//! Register / unregister FRISTY context-menu verbs (HKCU, classic menu).

use crate::registry;
use fristy_core::context_menu::{MenuAction, Target};
use fristy_core::platform::PlatformError;

const ALL: [Target; 3] = [Target::Files, Target::Folders, Target::Background];

pub fn register(a: &MenuAction, fristy_exe: &str) -> Result<(), PlatformError> {
    a.validate().map_err(|e| PlatformError::NotAllowed(e.to_string()))?;
    // remove stale registrations for targets no longer selected
    for t in ALL {
        if !a.targets.contains(&t) {
            registry::delete_menu_verb(&a.registry_key(t))?;
        }
    }
    if !a.enabled {
        return unregister(a);
    }
    for t in &a.targets {
        let cmd = a.command_line(*t, fristy_exe).map_err(|e| PlatformError::NotAllowed(e.to_string()))?;
        let icon = a.icon.clone().unwrap_or_else(|| format!("\"{fristy_exe}\",0"));
        registry::write_menu_verb(&a.registry_key(*t), &a.label, Some(&icon), &cmd)?;
    }
    notify_assoc_changed();
    Ok(())
}

pub fn unregister(a: &MenuAction) -> Result<(), PlatformError> {
    for t in ALL {
        registry::delete_menu_verb(&a.registry_key(t))?;
    }
    notify_assoc_changed();
    Ok(())
}

fn notify_assoc_changed() {
    unsafe { windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None) };
}
