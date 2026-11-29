//! Command-line entry points that run without the UI:
//!
//! * `--action <name> [--to fmt] [--folder id] <path>` – context-menu actions
//! * `--open-app <fristy-app-id>`
//! * `--uninstall-cleanup` – restore Windows defaults, remove FRISTY menu
//!   verbs and autostart (called by the uninstaller)
//! * `--restore-defaults` / `--emergency-restore` / `--safe-mode`

use fristy_core::backup::Store;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn msg(title: &str, text: &str, error: bool) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

/// HKCU Run entry — the only registry value outside the theme allowlist the
/// app writes, and only when the user turns on "Start with Windows".
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    use windows::Win32::System::Registry::*;
    let exe = std::env::current_exe()?;
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), Some(0), KEY_SET_VALUE, &mut h).is_err() {
            return Err(std::io::Error::other("cannot open Run key"));
        }
        let name = HSTRING::from("FRISTY OS");
        let r = if on {
            let v = format!("\"{}\" --autostart", exe.display());
            let w: Vec<u8> = v.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect();
            RegSetValueExW(h, &name, Some(0), REG_SZ, Some(&w))
        } else {
            RegDeleteValueW(h, &name)
        };
        let _ = RegCloseKey(h);
        if on && r.is_err() {
            return Err(std::io::Error::other("cannot write Run value"));
        }
    }
    Ok(())
}

fn arg_after(args: &[String], k: &str) -> Option<String> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1).cloned())
}

/// Validate a path coming from Explorer (%1): must exist and be absolute.
fn input_path(args: &[String]) -> Result<PathBuf, String> {
    let p = PathBuf::from(args.last().ok_or("no path")?);
    if !p.is_absolute() || !p.exists() {
        return Err(format!("path not found: {}", p.display()));
    }
    Ok(p)
}

fn unique(dest: PathBuf) -> PathBuf {
    if !dest.exists() {
        return dest;
    }
    let stem = dest.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = dest.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 2..1000 {
        let c = dest.with_file_name(format!("{stem} ({i}){ext}"));
        if !c.exists() {
            return c;
        }
    }
    dest
}

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    unsafe {
        OpenClipboard(None).map_err(|e| e.to_string())?;
        let _ = EmptyClipboard();
        let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let h: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2).map_err(|e| e.to_string())?;
        let p = GlobalLock(h) as *mut u16;
        std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
        let _ = GlobalUnlock(h);
        let r = SetClipboardData(13 /* CF_UNICODETEXT */, Some(HANDLE(h.0)));
        let _ = CloseClipboard();
        r.map(|_| ()).map_err(|e| e.to_string())
    }
}

fn zip_path(src: &Path) -> Result<PathBuf, String> {
    use std::io::Write;
    let name = src.file_name().ok_or("no name")?.to_string_lossy().into_owned();
    let dest = unique(src.with_file_name(format!("{name}.zip")));
    let f = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let base = src.parent().unwrap_or(src);
    let mut stack = vec![src.to_path_buf()];
    while let Some(p) = stack.pop() {
        let rel = p.strip_prefix(base).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            z.add_directory(format!("{rel}/"), opt).map_err(|e| e.to_string())?;
            for e in std::fs::read_dir(&p).map_err(|e| e.to_string())?.flatten() {
                stack.push(e.path());
            }
        } else {
            z.start_file(rel, opt).map_err(|e| e.to_string())?;
            z.write_all(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(dest)
}

fn convert_image(src: &Path, to: &str) -> Result<PathBuf, String> {
    let fmt = match to {
        "png" => image::ImageFormat::Png,
        "jpg" => image::ImageFormat::Jpeg,
        "webp" => image::ImageFormat::WebP,
        "bmp" => image::ImageFormat::Bmp,
        _ => return Err("unsupported format".into()),
    };
    let img = image::open(src).map_err(|e| format!("not a supported image: {e}"))?;
    let dest = unique(src.with_extension(to));
    let img = if fmt == image::ImageFormat::Jpeg { image::DynamicImage::ImageRgb8(img.to_rgb8()) } else { img };
    img.save_with_format(&dest, fmt).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn analyze(p: &Path) -> String {
    let md = std::fs::metadata(p).ok();
    let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
    let mut s = format!("{}\n\nSize: {} bytes", p.display(), size);
    if p.is_file() && size <= 512 * 1024 * 1024 {
        if let Ok(b) = std::fs::read(p) {
            s += &format!("\nSHA-256: {}", fristy_core::package::sha256_hex(&b));
            let kind = match b.get(..4) {
                Some([0x4d, 0x5a, ..]) => "Windows executable (PE)",
                Some([0x89, b'P', b'N', b'G']) => "PNG image",
                Some([0xff, 0xd8, ..]) => "JPEG image",
                Some([b'P', b'K', 3, 4]) => "ZIP archive (or Office document)",
                Some([b'%', b'P', b'D', b'F']) => "PDF document",
                _ => "unknown / text",
            };
            s += &format!("\nDetected type: {kind}");
            if fristy_core::package::is_executable_name(&p.to_string_lossy()) {
                s += "\n\nThis is an executable file type. Scan it with FRISTY Antivirus before running it if you don't trust its source.";
            }
        }
    }
    s
}

/// Returns Some(exit code) if a CLI action was handled.
pub fn run(args: &[String]) -> Option<i32> {
    if args.iter().any(|a| a == "--tray-test") {
        // CI only: hides the Windows taskbar briefly, then restores it.
        let mut out = Vec::new();
        let items = fristy_win::tray::items();
        out.push(format!("tray items: {}", items.iter().map(|i| format!("{} [{}]", i.name.lines().next().unwrap_or(""), i.exe_path.clone().unwrap_or_default())).collect::<Vec<_>>().join(" | ")));
        let visible_open = fristy_win::tray::open_overflow();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        out.push(format!("{} open overflow with Windows taskbar visible: invoked={visible_open} panel_visible={}", if fristy_win::tray::overflow_open() { "PASS" } else { "FAIL" }, fristy_win::tray::overflow_open()));
        // close Windows' panel with Escape
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::*;
            let k = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
            unsafe { SendInput(&[k(false), k(true)], std::mem::size_of::<INPUT>() as i32) };
        }
        std::thread::sleep(std::time::Duration::from_millis(800));
        let _ = fristy_win::taskbar::set_native_visible(false);
        std::thread::sleep(std::time::Duration::from_millis(800));
        let opened = fristy_win::tray::open_overflow();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        out.push(format!("{} open overflow with Windows taskbar hidden: invoked={opened} panel_visible={}", if fristy_win::tray::overflow_open() { "PASS" } else { "FAIL" }, fristy_win::tray::overflow_open()));
        if let Some(first) = items.first() {
            out.push(format!("click '{}': {}", first.name.lines().next().unwrap_or(""), fristy_win::tray::click(&first.name)));
        }
        let _ = fristy_win::taskbar::set_native_visible(true);
        out.push(format!("Windows taskbar restored visible: {}", fristy_win::taskbar::native_visible()));
        out.push(format!("clock located at: {:?}", fristy_win::uia::clock_rect().map(|r| (r.left, r.top, r.right, r.bottom))));
        let dir = fristy_win::platform::fristy_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("tray-test.txt"), out.join("\n"));
        return Some(0);
    }
    if args.iter().any(|a| a == "--dump-taskbar-uia") {
        let mut txt = String::new();
        for cls in ["Shell_TrayWnd", "TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"] {
            txt += &format!("=== {cls}\n");
            for n in fristy_win::uia::dump(cls, 400) {
                txt += &format!("{}{} | id={} | class={} | type={} | {:?}\n", "  ".repeat(n.depth), n.name, n.automation_id, n.class, n.control_type, n.rect);
            }
        }
        let dir = fristy_win::platform::fristy_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("taskbar-uia.txt"), txt);
        return Some(0);
    }
    if args.iter().any(|a| a == "--self-test") {
        return Some(self_test());
    }
    if args.iter().any(|a| a == "--emergency-restore") {
        fristy_win::platform::emergency_show_desktop();
        return Some(0);
    }
    if args.iter().any(|a| a == "--uninstall-cleanup" || a == "--restore-defaults") {
        let dir = fristy_win::platform::fristy_data_dir();
        fristy_win::platform::emergency_show_desktop();
        if let Ok(store) = Store::open(&dir.join("fristy.db")) {
            let pf = WinPlatformNoUi::new(dir.join("library"));
            let _ = fristy_core::apply::restore_windows_defaults(&pf.0, &store);
        }
        for a in fristy_core::context_menu::default_actions() {
            let _ = fristy_win::context_menu::unregister(&a);
        }
        let _ = fristy_win::system::set_mouse_trails(0);
        if args.iter().any(|a| a == "--uninstall-cleanup") {
            let _ = set_autostart(false);
        }
        return Some(0);
    }
    if let Some(app) = arg_after(args, "--open-app") {
        return Some(match fristy_win::ecosystem::launch(&app) {
            Ok(()) => 0,
            Err(e) => {
                msg("FRISTY OS", &format!("{app} is not installed or could not be started: {e}"), true);
                1
            }
        });
    }
    let action = arg_after(args, "--action")?;
    let res: Result<String, String> = (|| {
        let p = input_path(args)?;
        Ok(match action.as_str() {
            "copy-path" => {
                copy_to_clipboard(&p.to_string_lossy())?;
                return Ok(String::new());
            }
            "compress" => format!("Created {}", zip_path(&p)?.display()),
            "convert-image" => format!("Saved {}", convert_image(&p, &arg_after(args, "--to").unwrap_or_default())?.display()),
            "move" => {
                let folder = arg_after(args, "--folder").unwrap_or_default();
                let dir = fristy_win::apps::known_folder_by_name(&folder).ok_or("unknown folder")?;
                let dest = unique(Path::new(&dir).join(p.file_name().ok_or("no name")?));
                std::fs::rename(&p, &dest).map_err(|e| e.to_string())?;
                return Ok(String::new());
            }
            "analyze" => analyze(&p),
            "scan" => {
                let (_, d) = fristy_win::ecosystem::discover().into_iter().find(|(s, _)| s.id == "antivirus").ok_or("FRISTY Antivirus not found")?;
                let d = d.ok_or("FRISTY Antivirus is not installed")?;
                // path passed as a single argument; no shell involved
                std::process::Command::new(&d.exe).arg("--scan").arg(&p).spawn().map_err(|e| e.to_string())?;
                return Ok(String::new());
            }
            _ => return Err("unknown action".into()),
        })
    })();
    match res {
        Ok(m) if !m.is_empty() => msg("FRISTY OS", &m, false),
        Ok(_) => {}
        Err(e) => msg("FRISTY OS", &e, true),
    }
    Some(0)
}

/// Platform for headless restore: no surfaces to stop.
struct WinPlatformNoUi(fristy_win::platform::WinPlatform);
impl WinPlatformNoUi {
    fn new(lib: PathBuf) -> Self {
        Self(fristy_win::platform::WinPlatform::new(lib, std::sync::Arc::new(|_, _| Ok(()))))
    }
}

/// `FristyOS.exe --self-test`: read-only checks of every Windows integration,
/// written to %LOCALAPPDATA%\FRISTY\self-test.txt. Changes nothing.
pub fn self_test() -> i32 {
    let mut out = Vec::<String>::new();
    let mut info = Vec::<String>::new();
    let mut fails = 0;
    let mut check = |name: &str, r: Result<String, String>| {
        match r {
            Ok(s) => out.push(format!("PASS  {name}: {s}")),
            Err(e) => {
                fails += 1;
                out.push(format!("FAIL  {name}: {e}"));
            }
        }
    };
    let v = fristy_win::version::windows_version();
    check("Windows 11 x64", if v.is_windows11() { Ok(format!("{} build {}.{}", v.marketing_name(), v.build, v.ubr)) } else { Err(format!("build {}", v.build)) });
    check("Explorer taskbar found", if fristy_win::taskbar::native_present() { Ok("Shell_TrayWnd present".into()) } else { Err("not found".into()) });
    check("Taskbar visible", if fristy_win::taskbar::native_visible() { Ok("yes".into()) } else { Err("hidden — run --emergency-restore".into()) });
    check("Registry read (HKCU)", fristy_win::registry::read_hkcu(fristy_core::plan::EXPLORER_ADV, "TaskbarAl").map(|v| format!("TaskbarAl = {v:?}")).map_err(|e| e.to_string()));
    check("Allowlist blocks unsafe writes", match fristy_win::registry::write_hkcu(r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA", &RegDataAlias::Dword(0)) {
        Err(fristy_core::platform::PlatformError::NotAllowed(_)) => Ok("refused as expected".into()),
        other => Err(format!("unexpected: {other:?}")),
    });
    check("Monitors", { let m = fristy_win::windows_list::monitors(); if m.is_empty() { Err("none".into()) } else { Ok(format!("{} monitor(s)", m.len())) } });
    check("Window list", Ok(format!("{} taskbar window(s)", fristy_win::windows_list::list_windows().len())));
    let mut s = fristy_win::metrics::Sampler::new();
    let _ = s.sample();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let m = s.sample();
    check("CPU metric", m.cpu_percent.map(|c| format!("{c:.0}%")).ok_or_else(|| "unavailable".into()));
    check("RAM metric", m.ram_total_bytes.map(|t| format!("{} MB total", t / 1048576)).ok_or_else(|| "unavailable".into()));
    info.push(format!("INFO  GPU metric: {}", m.gpu_percent.map(|g| format!("{g:.0}%")).unwrap_or("unavailable on this driver".into())));
    check("Start button located (UI Automation)", fristy_win::uia::start_button_rect().map(|r| format!("{:?}", (r.left, r.top, r.right, r.bottom))).ok_or_else(|| "not found — Start overlay will be unavailable".into()));
    check("Clock located (UI Automation)", fristy_win::uia::clock_rect().map(|r| format!("{:?}", (r.left, r.top, r.right, r.bottom))).ok_or_else(|| "not found — clock overlay will be unavailable".into()));
    check("Wallpaper API", fristy_win::wallpaper::current().map(|w| format!("{} monitor(s)", w.len())).map_err(|e| e.to_string()));
    info.push(format!("INFO  Media session: {}", fristy_win::media::now_playing().map(|n| n.title).unwrap_or("none playing".into())));
    let a = fristy_win::audio::state();
    info.push(format!("INFO  Audio: volume {:?}, mic muted {:?}", a.volume_percent, a.mic_muted));
    info.push(format!("INFO  Apps in Start: {}", fristy_win::apps::list_apps().map(|a| a.len()).unwrap_or(0)));
    drop(check);
    out.extend(info);
    let report = format!("FRISTY OS self test — {}\n\n{}\n\n{} failure(s)\n", env!("CARGO_PKG_VERSION"), out.join("\n"), fails);
    let dir = fristy_win::platform::fristy_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("self-test.txt"), &report);
    if !std::env::args().any(|a| a == "--quiet") {
        msg("FRISTY OS self test", &report, fails > 0);
    }
    if fails > 0 { 1 } else { 0 }
}

use fristy_core::plan::RegData as RegDataAlias;
