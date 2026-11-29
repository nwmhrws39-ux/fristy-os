//! Windows 11 platform layer for FRISTY OS.
//!
//! Everything here uses documented Win32 / Shell / DWM / WinRT APIs, except
//! where a module explicitly says "unofficial" (see WINDOWS_COMPATIBILITY.md).
//! No code is ever injected into other processes, no system files are
//! touched, and all registry writes are HKCU and allowlisted.

#[cfg(not(windows))]
compile_error!("fristy-win targets Windows 11 x64 only. Build with --target x86_64-pc-windows-msvc (on Windows) or x86_64-pc-windows-gnu (cross).");

pub mod registry;
pub mod version;
pub mod dwm;
pub mod fullscreen;
pub mod icons;
pub mod taskbar;
pub mod windows_list;
pub mod audio;
pub mod media;
pub mod metrics;
pub mod wallpaper;
pub mod apps;
pub mod system;
pub mod context_menu;
pub mod ecosystem;
pub mod hotkey;
pub mod platform;
pub mod dialog;
pub mod uia;
pub mod winkey;
pub mod tray;
