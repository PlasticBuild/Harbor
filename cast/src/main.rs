mod control;
mod media;
mod setup;
use std::{
    env, fs,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*};

fn secret() -> String {
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).unwrap();
    b.iter().map(|v| format!("{v:02x}")).collect()
}
fn asset(path: &str) -> Option<(&'static str, &str)> {
    if path == "live.m3u8" {
        return Some(("application/vnd.apple.mpegurl", path));
    }
    if path == "preview.jpg" {
        return Some(("image/jpeg", path));
    }
    let n = path.strip_prefix("part")?.strip_suffix(".ts")?;
    if n.is_empty() || n.len() > 10 || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(("video/mp2t", path))
}
fn response(r: Request, code: u16, msg: &str) {
    let _ = r.respond(
        Response::from_string(msg)
            .with_status_code(code)
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
    );
}
fn default_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:80").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Harbor Cast stopped. {e}");
        if env::args().len() == 1 {
            println!("Press Enter to close.");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        std::process::exit(1)
    }
}
fn run() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut demo = false;
    let mut ip = None;
    for arg in env::args().skip(1) {
        if arg == "--demo" {
            demo = true
        } else {
            ip = Some(
                arg.parse::<Ipv4Addr>()
                    .map_err(|_| "Supply your private IPv4 address")?,
            )
        }
    }
    let ip = ip
        .or_else(default_ip)
        .ok_or("Specify your PC Wi-Fi IPv4 address")?;
    if !(ip.is_private() || demo && ip.is_loopback()) {
        return Err("Private LAN addresses only".into());
    }
    let exe = setup::encoder()?;
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    ctrlc::set_handler(move || q.store(true, Ordering::Relaxed)).map_err(|e| e.to_string())?;
    let dir = tempfile::Builder::new()
        .prefix("HarborCast-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let server = Server::http((ip, 8796)).map_err(|e| e.to_string())?;
    let token = secret();
    let pin = format!(
        "{:08}",
        u64::from_str_radix(&secret()[..14], 16).unwrap() % 100_000_000
    );
    println!("HARBOR CAST   /   {}\nPC address   {ip}\nPairing code   {pin}\n\nOnly pair on trusted private Wi-Fi. Local traffic is unencrypted.",if demo{"TEST PATTERN"}else{"WINDOWS"});
    if !demo {
        println!("After pairing, maximize your browser on the main screen and press F8.\nThe entire primary screen and PC sound will be shared.\nF9 or Ctrl+C ends sharing. Switching windows ends this session.");
    }
    let mut peer = None;
    let mut approved = std::ptr::null_mut();
    let mut capture = None;
    let mut last = Instant::now();
    let mut last_key = Instant::now();
    let mut attempts = 0;
    let mut old_f8 = control::down(VK_F8);
    let mut pending = Instant::now();
    let mut revision = 0u64;
    let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !quit.load(Ordering::Relaxed) && !control::down(VK_F9) {
        let f8 = control::down(VK_F8);
        if peer.is_some() && capture.is_none() && (demo || f8 && !old_f8) {
            approved = control::focused();
            if demo || control::browser(approved) {
                println!("Session started. F9 stops sharing.");
                capture = Some(media::start(&exe, dir.path(), demo)?);
                last = Instant::now();
            } else {
                println!("Focus a supported browser and press F8 again.")
            }
        }
        old_f8 = f8;
        if let Some(ref mut c) = capture {
            if c.child.try_wait().map_err(|e| e.to_string())?.is_some() {
                return Err("Encoder exited early".into());
            }
            if !demo && control::focused() != approved {
                println!("Window changed. Sharing ended.");
                break;
            }
            if last.elapsed() > Duration::from_secs(20) {
                println!("Roku disconnected.");
                break;
            }
        } else if pending.elapsed() > Duration::from_secs(if peer.is_none() { 300 } else { 120 }) {
            return Err("Pairing timed out. Restart the host.".into());
        }
        let Some(r) = server
            .recv_timeout(Duration::from_millis(40))
            .map_err(|e| e.to_string())?
        else {
            continue;
        };
        let Some(addr) = r.remote_addr().map(|a| a.ip()) else {
            continue;
        };
        let valid_host = r
            .headers()
            .iter()
            .any(|h| h.field.equiv("Host") && h.value.as_str() == format!("{ip}:8796"));
        if !valid_host
            || r.headers().iter().any(|h| h.field.equiv("Origin"))
            || peer.is_some_and(|p| p != addr)
        {
            response(r, 403, "Denied");
            continue;
        }
        let raw = r.url().split('?').next().unwrap_or("").to_string();
        if peer.is_none() {
            if r.method() == &Method::Post && raw == format!("/pair/{pin}") {
                peer = Some(addr);
                pending = Instant::now();
                println!(
                    "Paired with {addr}. {}",
                    if demo {
                        "Demo only."
                    } else {
                        "Press F8 in your browser if this is your Roku."
                    }
                );
                response(r, 200, &token);
            } else {
                if raw.starts_with("/pair/") {
                    attempts += 1
                }
                response(r, 403, "Wrong code");
                if attempts >= 6 {
                    return Err("Too many attempts. Restart for a fresh code.".into());
                }
            }
            continue;
        }
        let Some(path) = raw.strip_prefix(&format!("/{token}/")) else {
            response(r, 403, "Denied");
            continue;
        };
        if r.method() == &Method::Post && path == "stop" {
            response(r, 200, "Stopped");
            break;
        }
        if path == "state" && r.method() == &Method::Get {
            last = Instant::now();
            let status = if capture.is_none() {
                "wait"
            } else if fs::read_to_string(dir.path().join("live.m3u8"))
                .unwrap_or_default()
                .matches("#EXTINF")
                .count()
                >= 5
            {
                "live"
            } else if dir.path().join("preview.jpg").exists() {
                "preview"
            } else {
                "starting"
            };
            response(r, 200, status);
            continue;
        }
        if capture.is_none() {
            response(r, 425, "Not started");
            continue;
        }
        if let Some(k) = path.strip_prefix("key/") {
            let ok = r.method() == &Method::Post
                && last_key.elapsed() >= Duration::from_millis(45)
                && !demo
                && control::send(approved, k);
            if ok {
                last_key = Instant::now();
                last = Instant::now();
                revision += 1
            }
            response(
                r,
                if ok { 200 } else { 403 },
                if ok { "OK" } else { "Ignored" },
            );
            continue;
        }
        if let Some((mime, file)) = asset(path) {
            if !matches!(r.method(), Method::Get | Method::Head) {
                response(r, 405, "GET only");
                continue;
            }
            if sends.load(Ordering::Relaxed) >= 8 {
                response(r, 503, "Busy");
                continue;
            }
            if let Ok(bytes) = fs::read(dir.path().join(file)) {
                last = Instant::now();
                let reply = Response::from_data(bytes)
                    .with_header(Header::from_bytes("Content-Type", mime).unwrap())
                    .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
                let counter = sends.clone();
                counter.fetch_add(1, Ordering::Relaxed);
                std::thread::spawn(move || {
                    let _ = r.respond(reply);
                    counter.fetch_sub(1, Ordering::Relaxed);
                });
                continue;
            }
        }
        response(r, 404, "Missing");
    }
    drop(capture);
    println!("Harbor Cast closed. {revision} remote actions.");
    Ok(())
}
#[test]
fn media_only() {
    for bad in [
        "../part1.ts",
        "part.ts",
        "part/1.ts",
        "part1.ts.tmp",
        "..",
        "preview.jpg.bak",
        "part12345678901.ts",
    ] {
        assert!(asset(bad).is_none())
    }
    for good in ["part0.ts", "live.m3u8", "preview.jpg"] {
        assert!(asset(good).is_some())
    }
}
