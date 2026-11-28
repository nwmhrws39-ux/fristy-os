//! LAN server for phone-based update management (FRISTY Remote).
//!
//! * Off by default; runs only while the user enables "Phone updates".
//! * Accepts connections from private LAN / link-local addresses only.
//! * Serves a self-contained mobile page at `/m/` and a JSON API:
//!   `POST /api/pair` (one-time code → device id) and `POST /api/action`
//!   (HMAC-signed, see `fristy_core::remote`).
//! * Windows Defender Firewall will ask the user whether to allow FRISTY OS
//!   on private networks the first time it is enabled — that prompt is the
//!   normal, expected Windows behaviour.

use crate::state::AppState;
use fristy_core::remote::{RemoteAction, Scope, SignedRequest};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const MOBILE_HTML: &str = include_str!("../mobile/index.html");

static RUNNING: OnceLock<Arc<AtomicBool>> = OnceLock::new();
fn flag() -> Arc<AtomicBool> {
    RUNNING.get_or_init(|| Arc::new(AtomicBool::new(false))).clone()
}

pub fn lan_ip() -> Option<IpAddr> {
    // No packet is sent: connecting a UDP socket only selects the route.
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

pub fn is_lan(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_link_local() || v.is_loopback(),
        IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80,
    }
}

pub fn info(app: &AppHandle) -> serde_json::Value {
    let st = app.state::<AppState>();
    let r = st.remote.lock().unwrap();
    let port = st.settings.lock().unwrap().remote_port;
    serde_json::json!({
        "enabled": r.enabled,
        "running": flag().load(Ordering::SeqCst),
        "address": lan_ip().map(|ip| format!("http://{ip}:{port}/m/")),
        "devices": r.devices_public(),
        "audit": r.audit.iter().take(50).collect::<Vec<_>>(),
    })
}

pub fn set_enabled(app: &AppHandle, on: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    st.remote.lock().unwrap().enabled = on;
    st.save_remote();
    if on {
        start(app)
    } else {
        flag().store(false, Ordering::SeqCst);
        Ok(())
    }
}

pub fn begin_pairing(app: &AppHandle, allow_updates: bool) -> Result<serde_json::Value, String> {
    let st = app.state::<AppState>();
    let scopes = if allow_updates { vec![Scope::View, Scope::Update] } else { vec![Scope::View] };
    let offer = st.remote.lock().unwrap().begin_pairing(chrono::Utc::now().timestamp(), scopes).map_err(|e| e.to_string())?;
    let port = st.settings.lock().unwrap().remote_port;
    let ip = lan_ip().ok_or("no LAN connection found")?;
    // the secret lives only in the fragment, which browsers never send
    let url = format!("http://{ip}:{port}/m/#pair={}&s={}", offer.code, offer.secret);
    let svg = qrcode::QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build();
    Ok(serde_json::json!({ "url": url, "qr_svg": svg, "expires_at": offer.expires_at }))
}

pub fn start(app: &AppHandle) -> Result<(), String> {
    let f = flag();
    if f.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let port = app.state::<AppState>().settings.lock().unwrap().remote_port;
    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            f.store(false, Ordering::SeqCst);
            return Err(format!("cannot listen on port {port}: {e}"));
        }
    };
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let app = app.clone();
    std::thread::Builder::new()
        .name("fristy-remote".into())
        .spawn(move || {
            let failures: Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>> = Default::default();
            while f.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((s, addr)) => {
                        if !is_lan(&addr.ip()) {
                            continue;
                        }
                        let app = app.clone();
                        let failures = failures.clone();
                        std::thread::spawn(move || {
                            let _ = handle(&app, s, addr.ip(), &failures);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(150)),
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn respond(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        _ => "Error",
    };
    write!(
        s,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src data:\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)
}

fn json_err(s: &mut TcpStream, code: u16, msg: &str) -> std::io::Result<()> {
    respond(s, code, "application/json", serde_json::json!({ "error": msg }).to_string().as_bytes())
}

fn handle(app: &AppHandle, mut s: TcpStream, ip: IpAddr, failures: &Mutex<HashMap<IpAddr, (u32, Instant)>>) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.set_nonblocking(false)?;
    let mut r = BufReader::new(s.try_clone()?.take(16 * 1024));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
        if headers.len() > 40 {
            return json_err(&mut s, 400, "too many headers");
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > 4096 {
        return json_err(&mut s, 400, "body too large");
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;

    // brute-force protection per source IP
    {
        let f = failures.lock().unwrap();
        if let Some((n, t)) = f.get(&ip) {
            if *n >= 10 && t.elapsed() < Duration::from_secs(600) {
                return json_err(&mut s, 429, "too many failed attempts; try again later");
            }
        }
    }
    let fail = |f: &Mutex<HashMap<IpAddr, (u32, Instant)>>| {
        let mut f = f.lock().unwrap();
        let e = f.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
        e.1 = Instant::now();
    };

    let st = app.state::<AppState>();
    let now = chrono::Utc::now().timestamp();
    match (method.as_str(), path.as_str()) {
        ("GET", "/m/") | ("GET", "/m") | ("GET", "/") => respond(&mut s, 200, "text/html; charset=utf-8", MOBILE_HTML.as_bytes()),
        ("POST", "/api/pair") => {
            #[derive(serde::Deserialize)]
            struct Pair {
                code: String,
                name: String,
            }
            let Ok(p) = serde_json::from_slice::<Pair>(&body) else { return json_err(&mut s, 400, "bad request") };
            let res = st.remote.lock().unwrap().redeem(&p.code, &p.name, now);
            match res {
                Ok(r) => {
                    st.save_remote();
                    crate::commands::notify(app, "fristy.remote", "FRISTY Remote", "Phone paired", &format!("{} can now manage updates", p.name), fristy_core::notifications::Priority::High, fristy_core::notifications::Source::Remote);
                    respond(&mut s, 200, "application/json", serde_json::to_string(&r).unwrap_or_default().as_bytes())
                }
                Err(e) => {
                    fail(failures);
                    json_err(&mut s, 401, &e.to_string())
                }
            }
        }
        ("POST", "/api/action") => {
            let h = |k: &str| headers.get(k).cloned().unwrap_or_default();
            let (dev, ts, nonce, sig) = (h("x-fristy-device"), h("x-fristy-ts"), h("x-fristy-nonce"), h("x-fristy-sig"));
            let req = SignedRequest { device_id: &dev, method: "POST", path: "/api/action", ts: ts.parse().unwrap_or(0), nonce: &nonce, body: &body, signature: &sig };
            let auth = st.remote.lock().unwrap().authorize(&req, now);
            st.save_remote();
            match auth {
                Ok((action, device)) => {
                    let res = run(app, &action, &device.name);
                    match res {
                        Ok(v) => respond(&mut s, 200, "application/json", v.to_string().as_bytes()),
                        Err(e) => json_err(&mut s, 400, &e),
                    }
                }
                Err(e) => {
                    use fristy_core::remote::RemoteError::*;
                    let code = match e {
                        Forbidden => 403,
                        RateLimited => 429,
                        BadRequest(_) => 400,
                        _ => {
                            fail(failures);
                            401
                        }
                    };
                    json_err(&mut s, code, &e.to_string())
                }
            }
        }
        _ => json_err(&mut s, 404, "not found"),
    }
}

fn run(app: &AppHandle, action: &RemoteAction, who: &str) -> Result<serde_json::Value, String> {
    // long-running updates continue in the background; the phone polls status
    match action {
        RemoteAction::Status | RemoteAction::CheckUpdates | RemoteAction::Rollback { .. } => crate::store::run_update_action(app, action, who).map(|s| serde_json::to_value(s).unwrap_or_default()),
        _ => {
            let (app2, a, w) = (app.clone(), action.clone(), who.to_string());
            std::thread::spawn(move || {
                let _ = crate::store::run_update_action(&app2, &a, &w);
            });
            let mut st = crate::store::status(app);
            st.busy = true;
            Ok(serde_json::to_value(st).unwrap_or_default())
        }
    }
}
