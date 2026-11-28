//! Make the Windows key open the FRISTY Start menu (opt-in).
//!
//! Uses a low-level keyboard hook (`WH_KEYBOARD_LL`) — a documented API whose
//! callback runs in FRISTY's own process; nothing is injected anywhere.
//! Only a *lone* Win press is redirected: Win+E, Win+D, Win+Shift+S and every
//! other shortcut keep working, because as soon as another key is pressed
//! while Win is held, FRISTY replays the Win key-down to Windows first.
//! Ctrl+Esc still opens the Windows Start menu. When FRISTY exits, Windows
//! removes the hook automatically.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static USED: AtomicBool = AtomicBool::new(false);
static WHICH: Mutex<u16> = Mutex::new(0);
static TX: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
/// Marks key events FRISTY injects itself so the hook lets them through.
const FRISTY_TAG: usize = 0x46525354; // "FRST"

fn send_key(vk: u16, up: bool) {
    let i = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: FRISTY_TAG, ..Default::default() } },
    };
    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
}

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && ACTIVE.load(Ordering::SeqCst) {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != FRISTY_TAG {
            let vk = k.vkCode as u16;
            let is_win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
            let down = wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN;
            let up = wp.0 as u32 == WM_KEYUP || wp.0 as u32 == WM_SYSKEYUP;
            if is_win && down {
                if !WIN_DOWN.swap(true, Ordering::SeqCst) {
                    USED.store(false, Ordering::SeqCst);
                    *WHICH.lock().unwrap() = vk;
                }
                return LRESULT(1); // swallow (auto-repeat too)
            }
            if is_win && up && WIN_DOWN.swap(false, Ordering::SeqCst) {
                if USED.load(Ordering::SeqCst) {
                    send_key(vk, true); // finish the Windows shortcut
                } else if let Some(tx) = TX.get() {
                    let _ = tx.lock().unwrap().send(()); // lone Win → FRISTY Start
                }
                return LRESULT(1);
            }
            if down && WIN_DOWN.load(Ordering::SeqCst) && !USED.swap(true, Ordering::SeqCst) {
                // a shortcut: give Windows the Win key-down before this key
                send_key(*WHICH.lock().unwrap(), false);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

/// Install the hook once (own message thread). `on_win` runs on a separate
/// worker thread so the hook callback always returns immediately.
pub fn install(on_win: impl Fn() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    if TX.set(Mutex::new(tx)).is_err() {
        return; // already installed
    }
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            on_win();
        }
    });
    std::thread::Builder::new()
        .name("fristy-winkey".into())
        .spawn(|| unsafe {
            let h = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
                Ok(h) => h,
                Err(e) => {
                    log::error!("Win key hook failed: {e}");
                    return;
                }
            };
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            let _ = UnhookWindowsHookEx(h);
        })
        .ok();
}

/// Turn redirection on/off (e.g. off in safe mode or when the FRISTY Start
/// menu is disabled). Off = Windows behaves exactly as normal.
pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::SeqCst);
    if !on && WIN_DOWN.swap(false, Ordering::SeqCst) {
        // never leave Windows thinking Win is stuck
        send_key(*WHICH.lock().unwrap(), true);
    }
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}
