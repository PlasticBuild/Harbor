mod control;
mod media;
mod setup;
use hmac::{Hmac, Mac};
use sha2::Sha256;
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
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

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
fn verify(key: &str, challenge: &str, proof: &str) -> bool {
    if proof.len() != 64 || !proof.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let bytes: Vec<_> = (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&proof[i..i + 2], 16).unwrap())
        .collect();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(challenge.as_bytes());
    mac.verify_slice(&bytes).is_ok()
}
fn run() -> Result<(), String> {
    let mut test = false;
    let mut signin = false;
    let mut forget = false;
    let mut ip = None;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--demo" => test = true,
            "--sign-in" => signin = true,
            "--forget" => forget = true,
            _ => {
                ip = Some(
                    arg.parse::<Ipv4Addr>()
                        .map_err(|_| "Use a private IPv4 address")?,
                )
            }
        }
    }
    let tmp = if test {
        Some(tempfile::tempdir().map_err(|e| e.to_string())?)
    } else {
        None
    };
    let root = if let Some(d) = &tmp {
        d.path().to_owned()
    } else {
        std::path::PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Local storage unavailable")?)
            .join("HarborCast")
    };
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let profile = root.join("TVBrowser");
    if signin {
        return control::signin(&profile);
    }
    let path = root.join("paired-device");
    if forget {
        if path.exists() {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        println!("Pairing revoked. Browser data retained.");
        return Ok(());
    }
    let mut ip = ip;
    if ip.is_none() && path.exists() {
        for _ in 0..30 {
            ip = default_ip();
            if ip.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    let ip = ip
        .or_else(default_ip)
        .ok_or("Connect to a private LAN, then restart the host")?;
    if !(ip.is_private() || test && ip.is_loopback()) {
        return Err("Private LAN addresses only".into());
    }
    let exe = setup::encoder()?;
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    ctrlc::set_handler(move || q.store(true, Ordering::Relaxed)).map_err(|e| e.to_string())?;
    let server = Server::http((ip, 8796)).map_err(|e| e.to_string())?;
    let mut key = if path.exists() {
        Some(fs::read_to_string(&path).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let pin = format!(
        "{:08}",
        u64::from_str_radix(&secret()[..14], 16).unwrap() % 100_000_000
    );
    println!("HARBOR CAST TV   /   {ip}\nTrusted private networks only. HTTP video and initial pairing are unencrypted.");
    let mut pairing = key.is_none();
    if pairing {
        println!("Pairing code   {pin}\nValid for five minutes. Restart to get a new code.")
    } else {
        println!("Ready for your saved Roku.")
    }
    println!("F9 exits the host. Only the dedicated Brave TV profile is shared.");
    let mut peer = None;
    let mut test_stops = 0;
    let mut token = String::new();
    let mut capture: Option<media::Capture> = None;
    let mut directory = None;
    let mut last = Instant::now();
    let mut attempts = 0;
    let begin = Instant::now();
    let mut challenge = None;
    let mut failed = false;
    let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !quit.load(Ordering::Relaxed) && unsafe { GetAsyncKeyState(VK_F9 as i32) } >= 0 {
        if pairing && begin.elapsed() > Duration::from_secs(300) {
            return Err("Code expired. Restart Harbor Cast.".into());
        }
        if key.is_some() && !path.exists() {
            break;
        }
        if peer.is_some() && last.elapsed() > Duration::from_secs(18) {
            capture.take();
            directory.take();
            peer = None;
            token.clear();
            println!("Roku disconnected. Waiting for reconnect.");
        }
        if capture.as_mut().is_some_and(|c| !c.alive()) {
            failed = true;
            capture.take();
        }
        let Some(r) = server
            .recv_timeout(Duration::from_millis(60))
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
        if !valid_host || r.headers().iter().any(|h| h.field.equiv("Origin")) {
            response(r, 403, "Denied");
            continue;
        }
        let raw = r.url().split('?').next().unwrap_or("").to_string();
        let post = r.method() == &Method::Post;
        if raw == "/challenge" && r.method() == &Method::Get && key.is_some() {
            let nonce = secret();
            challenge = Some((nonce.clone(), addr, Instant::now()));
            response(r, 200, &nonce);
            continue;
        }
        let mut newkey = None;
        let mut accepted = false;
        if pairing && post && raw.starts_with("/pair/") {
            if raw != format!("/pair/{pin}") {
                attempts += 1;
                response(r, 403, "Wrong code");
                if attempts >= 6 {
                    return Err("Too many attempts. Restart Harbor Cast.".into());
                }
                continue;
            }
            let value = secret();
            fs::write(&path, &value).map_err(|e| e.to_string())?;
            key = Some(value.clone());
            newkey = Some(value);
            pairing = false;
            accepted = true
        } else if post && raw.starts_with("/resume/") {
            if let (Some(k), Some((nonce, ip, time))) = (&key, challenge.take()) {
                accepted = ip == addr
                    && time.elapsed() < Duration::from_secs(10)
                    && verify(k, &nonce, &raw[8..]);
            }
        }
        if accepted {
            if !test {
                unsafe {
                    let w = windows_sys::Win32::System::Console::GetConsoleWindow();
                    if !w.is_null() {
                        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(w, 6);
                    }
                }
            }
            token = secret();
            peer = Some(addr);
            last = Instant::now();
            failed = false;
            let reply = if let Some(k) = newkey {
                format!("{token}:{k}")
            } else {
                token.clone()
            };
            response(r, 200, &reply);
            if capture.is_none() {
                let dir = tempfile::Builder::new()
                    .prefix("HarborCast-")
                    .tempdir()
                    .map_err(|e| e.to_string())?;
                match control::Browser::new(&profile)
                    .and_then(|b| media::start(&exe, dir.path(), b, test))
                {
                    Ok(c) => {
                        capture = Some(c);
                        directory = Some(dir);
                        println!("Brave ready for {addr}")
                    }
                    Err(e) => {
                        eprintln!("Brave: {e}");
                        failed = true
                    }
                }
                last = Instant::now();
            } else if let Some(c) = &capture {
                let _ = c.commands.try_send("home".into());
            }
            continue;
        }
        if peer != Some(addr) {
            response(r, 403, "Denied");
            continue;
        }
        let Some(path) = raw.strip_prefix(&format!("/{token}/")) else {
            response(r, 403, "Denied");
            continue;
        };
        if post && path == "stop" {
            response(r, 200, "Stopped");
            capture.take();
            directory.take();
            peer = None;
            token.clear();
            if test {
                test_stops += 1;
                if test_stops == 2 {
                    break;
                }
            }
            continue;
        }
        if failed {
            response(r, 200, "error");
            continue;
        }
        let Some(cap) = capture.as_ref() else {
            response(r, 503, "Unavailable");
            continue;
        };
        let dir = directory.as_ref().unwrap();
        if path == "state" && r.method() == &Method::Get {
            last = Instant::now();
            let state = if fs::read_to_string(dir.path().join("live.m3u8"))
                .unwrap_or_default()
                .matches("#EXTINF")
                .count()
                >= 5
            {
                "live"
            } else if !cap.frames.lock().unwrap().is_empty() {
                "preview"
            } else {
                "starting"
            };
            response(r, 200, state);
            continue;
        }
        if post {
            if let Some(k) = path.strip_prefix("key/") {
                if control::allowed(k) && cap.commands.try_send(k.to_string()).is_ok() {
                    response(r, 200, "OK")
                } else {
                    response(r, 400, "Rejected")
                }
                continue;
            }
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
            let bytes = if file == "preview.jpg" {
                Ok(cap.frames.lock().unwrap().clone())
            } else {
                fs::read(dir.path().join(file))
            };
            if let Ok(bytes) = bytes {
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
