pub const CHANNEL: &str = env!("CARGO_PKG_VERSION");
static PACKAGE: std::sync::Mutex<Option<(Ipv4Addr, String)>> = std::sync::Mutex::new(None);
pub fn package() -> Option<(Ipv4Addr, String)> {
    PACKAGE.lock().unwrap().clone()
}
mod control;
mod extensions;
pub use extensions::EXTENSIONS;
mod media;
mod remote;
pub use remote::open_view;
mod qr;
mod setup;
mod tls;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{
    fs,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const SERVICES: [&str; control::SITES.len()] = [
    "Hulu",
    "Netflix",
    "Disney+",
    "Prime Video",
    "HBO Max",
    "YouTube",
    "Peacock",
    "Paramount+",
    "Apple TV",
    "ESPN",
    "Crunchyroll",
    "Twitch",
    "Tubi",
    "Pluto TV",
    "Plex",
    "Roku Channel",
];

#[derive(Clone, Copy)]
pub enum DesktopPage {
    Service(usize),
    Store,
    Manage,
}

pub fn desktop_window(
    root: &Path,
    page: DesktopPage,
    report: impl Fn(String),
) -> Result<(), String> {
    let url = match page {
        DesktopPage::Service(site) => Some(*control::SITES.get(site).ok_or("Unknown service")?),
        DesktopPage::Store => Some("https://chromewebstore.google.com/category/extensions"),
        DesktopPage::Manage => None,
    };
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    setup::prepare_browser(root, &report)?;
    let mut command = control::launch(&root.join("TVBrowser"))?;
    if matches!(page, DesktopPage::Service(_)) {
        command.arg("--disable-extensions");
    }
    report("Close the Harbor popup and any other TV profile windows to resume TV access.".into());
    let status = if let Some(url) = url {
        command
            .arg(format!("--app={url}"))
            .arg("--window-size=1060,780")
            .status()
            .map_err(|e| e.to_string())?
    } else {
        control::Browser::manage(command)?
    };
    if !status.success() {
        return Err(
            "The Harbor window closed unexpectedly. Check your session before using the TV.".into(),
        );
    }
    Ok(())
}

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
// Opening FFmpeg's playlist during its Windows rename can stall publication.
fn last_segment(dir: &Path) -> std::io::Result<Option<u32>> {
    let mut newest = None;
    for item in fs::read_dir(dir)? {
        let name = item?.file_name();
        if let Some(n) = name.to_str().and_then(|s| s.strip_prefix("part")?.strip_suffix(".ts")?.parse::<u32>().ok()) {
            newest = newest.max(Some(n));
        }
    }
    Ok(newest)
}
fn playlist(dir: &Path) -> std::io::Result<Vec<u8>> {
    use std::fmt::Write;
    let end = last_segment(dir)?.ok_or(std::io::ErrorKind::NotFound)?;
    let start = end.saturating_sub(47);
    let mut list = format!("#EXTM3U\n#EXT-X-START:TIME-OFFSET=-0.1,PRECISE=YES\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:{start}\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    // The encoder publishes a complete, fixed three-frame GOP at 30 fps per file.
    for i in start..=end {
        writeln!(list, "#EXTINF:0.100000,\npart{i}.ts").unwrap();
    }
    Ok(list.into_bytes())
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
const PIN_LIFETIME: Duration = Duration::from_secs(300);
struct PairingCode {
    value: String,
    issued: Instant,
    wall: std::time::SystemTime,
    expired: bool,
}
impl PairingCode {
    fn new(previous: &str) -> Self {
        let mut value = previous.to_owned();
        while value == previous {
            let n = u64::from_str_radix(&secret()[..14], 16).unwrap() % 100_000_000;
            value = format!("{n:08}");
        }
        Self { value, issued: Instant::now(), wall: std::time::SystemTime::now(), expired: false }
    }
    fn valid(&self) -> bool {
        !self.expired && self.issued.elapsed() < PIN_LIFETIME
            && self.wall.elapsed().is_ok_and(|age| age < PIN_LIFETIME)
    }
    fn refresh(&mut self, visible: bool) -> bool {
        if self.valid() || (self.expired && !visible) {
            return false;
        }
        if visible {
            *self = Self::new(&self.value);
        } else {
            self.expired = true;
        }
        true
    }
    fn message(&self, ip: Ipv4Addr) -> String {
        if self.expired {
            return format!("PC address   {ip}\nPairing code   expired\n\nOpen TV status and pairing code to get a new code.");
        }
        format!("PC address   {ip}\nPairing code   {}\n\nUse the current code. It refreshes every five minutes.", self.value)
    }
}
pub fn serve(
    root: &Path,
    quit: Arc<AtomicBool>,
    test: bool,
    pairing_visible: impl Fn() -> bool,
    report: impl Fn(String),
) -> Result<(), String> {
    *PACKAGE.lock().unwrap() = None;
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let profile = root.join("TVBrowser");
    let path = root.join("tv-pairing.dpapi");
    let ip = if test {
        Ipv4Addr::LOCALHOST
    } else {
        let mut addr = default_ip();
        for _ in 0..30 {
            if addr.is_some() || quit.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
            addr = default_ip()
        }
        addr.ok_or("Join your home network, then restart TV.")?
    };
    let exe = setup::prepare(root, &report)?;
    if quit.load(Ordering::Relaxed) {
        return Ok(());
    }
    let config = tls::config(root, ip).map_err(|e| e.to_string())?;
    let server = Server::https((ip, 8796), config).map_err(|e| e.to_string())?;
    let mut key = if path.exists() {
        Some(
            String::from_utf8(tls::protect(
                &fs::read(&path).map_err(|e| e.to_string())?,
                false,
            )?)
            .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let mut pin = PairingCode::new("");
    let mut pairing = key.is_none();
    if pairing {
        report(pin.message(ip))
    } else {
        report(format!("Ready for your paired Roku at {ip}."))
    }
    let mut peer = None;
    let mut remote = remote::Remote::new();
    let mut test_stops = 0;
    let mut token = String::new();
    let mut capture: Option<media::Capture> = None;
    let mut directory = None;
    let mut last = Instant::now();
    let mut attempts = 0;
    let mut challenge = None;
    let mut failed = false;
    let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !quit.load(Ordering::Relaxed) && unsafe { GetAsyncKeyState(VK_F9 as i32) } >= 0 {
        if let Err(e) = remote.tick(root, capture.as_ref()) { report(format!("Could not open TV view. {e}")); }
        if pairing && pin.refresh(pairing_visible()) {
            report(pin.message(ip));
        }
        if key.is_some() && !path.exists() {
            break;
        }
        if peer.is_some() && last.elapsed() > Duration::from_secs(18) {
            remote.end();
            capture.take();
            directory.take();
            peer = None;
            token.clear();
            report(format!("Ready for your paired Roku at {ip}."));
        }
        if capture.as_mut().is_some_and(|c| !c.alive()) {
            failed = true;
            remote.end();
            capture.take();
        }
        let Some(mut r) = server
            .recv_timeout(Duration::from_millis(if remote.viewing() { 4 } else { 60 }))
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
        if valid_host && matches!(r.url(), "/" | "/remote" | "/pair-phone" | "/control") {
            remote.phone(r, addr, ip, capture.as_ref());
            continue;
        }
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
            if !pin.valid() {
                response(r, 403, "Code expired");
                continue;
            }
            if raw != format!("/pair/{}", pin.value) {
                attempts += 1;
                response(r, 403, "Wrong code");
                if attempts >= 6 {
                    return Err("Too many attempts. Restart Harbor Cast.".into());
                }
                continue;
            }
            let value = secret();
            fs::write(&path, tls::protect(value.as_bytes(), true)?).map_err(|e| e.to_string())?;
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
            remote.end();
            report(format!("Connected to Roku at {addr}. Starting Brave…"));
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
                        report(format!("Brave is running for {addr}."))
                    }
                    Err(e) => {
                        report(format!("Could not start Brave. {e}"));
                        failed = true
                    }
                }
                last = Instant::now();
            } else if let Some(c) = &capture {
                let _ = c.commands.try_send(("home".into(), None));
            }
            if capture.is_some() {remote.begin()}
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
            remote.end();
            response(r, 200, "Stopped");
            report(format!("Ready for your paired Roku at {ip}."));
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
        if matches!(path, "state" | "sync") && r.method() == &Method::Get {
            last = Instant::now();
            let state = if matches!(last_segment(dir.path()), Ok(Some(2..))) {
                "live"
            } else if !cap.frames.lock().unwrap().is_empty() {
                "preview"
            } else {
                "starting"
            };
            if path == "sync" {
                response(r, 200, &remote.sync(state, cap.audio_failed.load(Ordering::Relaxed)));
            } else {
                response(r, 200, state);
            }
            continue;
        }
        if path == "phone.png" && matches!(r.method(), Method::Get | Method::Head) {
            if let Some(png) = qr::phone(ip) {
                let _ = r.respond(Response::from_data(png)
                    .with_header(Header::from_bytes("Content-Type", "image/png").unwrap()));
            } else {
                response(r, 500, "Use the displayed address")
            }
            continue;
        }
        if path == "qr.png" && matches!(r.method(), Method::Get | Method::Head) {
            let frame = cap.frames.lock().unwrap().clone();
            if let Some(png) = qr::enlarge(&frame) {
                let _ = r.respond(
                    Response::from_data(png)
                        .with_header(Header::from_bytes("Content-Type", "image/png").unwrap())
                        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
                );
            } else {
                response(r, 404, "No single QR code found")
            }
            continue;
        }
        if post && matches!(path, "press" | "field" | "qr" | "back") {
            let mut b = [match path { "qr" => 1u8, "back" => 2, _ => 0 }];
            if path == "press"
                && (r.body_length() != Some(1)
                    || r.as_reader().read_exact(&mut b).is_err()
                    || !(b[0] == 8 || (32..=126).contains(&b[0])))
            {
                response(r, 400, "Invalid");
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            if cap.keys.try_send((b[0], tx)).is_err() {
                response(r, 429, "Busy");
                continue;
            }
            let reply = rx
                .recv_timeout(Duration::from_secs(3))
                .unwrap_or_else(|_| "blocked".into());
            response(r, 200, &reply);
            continue;
        }
        if post {
            if let Some(k) = path.strip_prefix("key/") {
                if control::allowed(k) && cap.commands.try_send((k.to_string(), None)).is_ok() {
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
            } else if file == "live.m3u8" {
                playlist(dir.path())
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
fn pairing_expiration() {
    let mut code = PairingCode::new("");
    let old = code.value.clone();
    assert!(!code.refresh(true));
    code.wall -= PIN_LIFETIME;
    assert!(!code.valid());
    assert!(code.refresh(false));
    assert!(!code.refresh(false));
    assert!(!code.message(Ipv4Addr::LOCALHOST).contains(&old));
    assert!(code.refresh(true) && code.valid() && code.value != old);
    let previous = code.value.clone();
    code.issued -= PIN_LIFETIME;
    assert!(code.refresh(true) && code.valid() && code.value != previous);
    assert!(code.value.len() == 8 && code.value.bytes().all(|b| b.is_ascii_digit()));
}
#[test]
fn media_only() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..50 {
        fs::write(dir.path().join(format!("part{i}.ts")), []).unwrap();
    }
    fs::write(dir.path().join("part50.ts.tmp"), []).unwrap();
    let list = String::from_utf8(playlist(dir.path()).unwrap()).unwrap();
    assert_eq!(list.matches("#EXTINF").count(), 48);
    assert!(list.contains("#EXT-X-MEDIA-SEQUENCE:2\n") && list.ends_with("part49.ts\n"));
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
