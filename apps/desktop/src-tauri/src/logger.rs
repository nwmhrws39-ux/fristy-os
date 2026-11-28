//! Minimal file logger: %LOCALAPPDATA%\FRISTY\fristy.log (rotated at 1 MB).

use std::io::Write;
use std::sync::Mutex;

struct FileLog(Mutex<Option<std::fs::File>>);

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) || !r.target().to_ascii_lowercase().starts_with("fristy") {
            return;
        }
        if let Some(f) = self.0.lock().unwrap().as_mut() {
            let _ = writeln!(f, "{} {:5} {}: {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"), r.level(), r.target(), r.args());
        }
    }
    fn flush(&self) {}
}

pub fn init(dir: &std::path::Path) {
    let p = dir.join("fristy.log");
    if std::fs::metadata(&p).map(|m| m.len() > 1024 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&p, dir.join("fristy.old.log"));
    }
    let f = std::fs::OpenOptions::new().create(true).append(true).open(p).ok();
    let _ = log::set_logger(Box::leak(Box::new(FileLog(Mutex::new(f)))));
    log::set_max_level(log::LevelFilter::Info);
}
