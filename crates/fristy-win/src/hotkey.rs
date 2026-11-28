//! Global emergency hotkey (Ctrl+Alt+Shift+F12) using `RegisterHotKey`.
//! Runs its own message-only thread so it keeps working even if the WebView
//! UI is frozen.

use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const EMERGENCY_ID: i32 = 0x0F12;

/// Spawn a thread that calls `on_press` whenever the emergency hotkey is
/// pressed. Returns false if another program already owns the combination.
pub fn spawn_emergency_listener(on_press: impl Fn() + Send + 'static) -> std::thread::JoinHandle<bool> {
    std::thread::Builder::new()
        .name("fristy-emergency-hotkey".into())
        .spawn(move || unsafe {
            if RegisterHotKey(None, EMERGENCY_ID, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_F12.0 as u32).is_err() {
                log::error!("emergency hotkey already registered by another program");
                return false;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == EMERGENCY_ID {
                    on_press();
                }
            }
            let _ = UnregisterHotKey(None, EMERGENCY_ID);
            true
        })
        .expect("spawn hotkey thread")
}
