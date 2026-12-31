//! Only operate the page created in the dedicated Cast browser.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};

pub const SITES: [&str; 16] = [
    "https://www.hulu.com/",
    "https://www.netflix.com/",
    "https://www.disneyplus.com/",
    "https://www.primevideo.com/",
    "https://www.hbomax.com/",
    "https://www.youtube.com/",
    "https://www.peacocktv.com/",
    "https://www.paramountplus.com/",
    "https://tv.apple.com/",
    "https://www.espn.com/watch/",
    "https://www.crunchyroll.com/",
    "https://www.twitch.tv/",
    "https://tubitv.com/",
    "https://pluto.tv/",
    "https://watch.plex.tv/",
    "https://therokuchannel.roku.com/",
];
pub fn brave(root: &Path) -> Result<PathBuf, String> {
    let bundled = root.join("Brave-1.101.68/brave.exe");
    if bundled.is_file() {
        return Ok(bundled);
    }
    Err("Harbor TV component missing. Restart TV setup.".into())
}
pub(crate) fn launch(profile: &Path) -> Result<Command, String> {
    let mut c = Command::new(brave(profile.parent().ok_or("Invalid profile")?)?);
    if !profile.try_exists().map_err(|e| e.to_string())? {
        seed_profile(profile).map_err(|e| format!("Could not prepare TV settings. {e}"))?;
    }
    c.arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-mode",
        ]);
    Ok(c)
}
fn seed_profile(profile: &Path) -> std::io::Result<()> {
    let parent = profile.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let temp = tempfile::tempdir_in(parent)?;
    let root = temp.path();
    std::fs::create_dir(root.join("Default"))?;
    std::fs::write(root.join("Local State"), include_bytes!("tv-local.json"))?;
    std::fs::write(
        root.join("Default/Preferences"),
        include_bytes!("tv-profile.json"),
    )?;
    std::fs::rename(root, profile)
}
pub fn allowed(k: &str) -> bool {
    if matches!(
        k,
        "backspace"
            | "next"
            | "ok"
            | "home"
            | "up"
            | "down"
            | "left"
            | "right"
            | "tab"
            | "escape"
            | "play"
    ) {
        return true;
    }
    if let Some(n) = k.strip_prefix("site/") {
        return n.parse::<usize>().is_ok_and(|i| i < SITES.len());
    }
    if let Some(p) = k
        .strip_prefix("pointer/")
        .or_else(|| k.strip_prefix("click/"))
    {
        if let Some((x, y)) = p.split_once('/') {
            return x.parse::<u16>().is_ok_and(|i| i < 1280)
                && y.parse::<u16>().is_ok_and(|i| i < 720);
        }
    }
    false
}
#[test]
fn buttons_only() {
    for k in ["site/0", "site/15", "click/1279/719", "tab", "play"] {
        assert!(allowed(k))
    }
    for k in [
        "stop",
        "click/5/720",
        "pointer/-1/0",
        "site/16",
        "site/https://example.com",
        "text",
        "ctrl",
    ] {
        assert!(!allowed(k))
    }
}
type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
pub struct Browser {
    child: Child,
    ws: Option<Socket>,
    session: String,
    id: u64,
    point: (i32, i32),
    floor: Option<i64>,
}
impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(socket) = self.ws.as_mut() {
            let _ = socket.send(Message::Text(
                json!({"id":self.id+1,"method":"Browser.close"})
                    .to_string()
                    .into(),
            ));
        }
        for _ in 0..30 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Browser {
    fn connect(mut cmd: Command) -> Result<Self, String> {
        cmd.args([
            "--remote-debugging-address=127.0.0.1",
            "--remote-debugging-port=0",
            "about:blank",
        ])
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .stdin(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let log = child.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(log).lines().map_while(Result::ok) {
                if let Some(s) = line
                    .trim()
                    .strip_prefix("DevTools listening on ws://127.0.0.1:")
                {
                    let _ = tx.send(format!("ws://127.0.0.1:{s}"));
                }
            }
        });
        let mut b = Self {
            child,
            ws: None,
            session: String::new(),
            id: 0,
            point: (640, 360),
            floor: None,
        };
        let url = rx
            .recv_timeout(Duration::from_secs(12))
            .map_err(|_| "Close the Cast sign-in browser and try again.")?;
        let (mut sock, _) = tungstenite::connect(url.as_str()).map_err(|e| e.to_string())?;
        if let MaybeTlsStream::Plain(s) = sock.get_mut() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(6)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
            s.set_nodelay(true).ok();
        }
        b.ws = Some(sock);
        Ok(b)
    }
    pub(crate) fn manage(mut cmd: Command) -> Result<std::process::ExitStatus, String> {
        cmd.arg("--window-size=1060,780");
        let mut b = Self::connect(cmd)?;
        let tabs = b.call("Target.getTargets", json!({}))?;
        let blank = tabs["targetInfos"]
            .as_array()
            .and_then(|tabs| {
                tabs.iter()
                    .find(|t| t["type"] == "page" && t["url"] == "about:blank")
            })
            .and_then(|t| t["targetId"].as_str());
        b.call("Target.createTarget", json!({"url":"chrome://extensions/"}))?;
        if let Some(id) = blank {
            b.call("Target.closeTarget", json!({"targetId":id}))?;
        }
        b.ws.take();
        b.child.wait().map_err(|e| e.to_string())
    }
    pub fn new(profile: &Path) -> Result<Self, String> {
        let mut cmd = launch(profile)?;
        crate::extensions::apply(&mut cmd, profile.parent().ok_or("Invalid TV profile")?)?;
        cmd.args([
            "--headless",
            "--window-size=1280,720",
            "--autoplay-policy=no-user-gesture-required",
        ]);
        let mut b = Self::connect(cmd)?;
        let target = b.call(
            "Target.createTarget",
            json!({"url":"about:blank","width":1280,"height":720,"newWindow":true}),
        )?;
        let result = b.call(
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
        )?;
        b.session = result["sessionId"]
            .as_str()
            .ok_or("Unable to create TV tab")?
            .to_owned();
        b.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":1280,"height":720,"deviceScaleFactor":1,"mobile":false}),
        )?;
        b.call("Page.bringToFront", json!({}))?;
        b.call("Page.enable", json!({}))?;
        b.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"worldName":"Harbor TV","source":include_str!("youtube.js")}),
        )?;
        Ok(b)
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let mut request = json!({"id":self.id,"method":method,"params":params});
        if !self.session.is_empty() {
            request["sessionId"] = json!(&self.session);
        }
        let socket = self.ws.as_mut().unwrap();
        socket
            .send(Message::Text(request.to_string().into()))
            .map_err(|e| e.to_string())?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(7) {
            let msg = socket.read().map_err(|e| e.to_string())?;
            if let Message::Text(text) = msg {
                let mut v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                // A screenshot of a discarded page can stay pending until the socket timeout.
                if method == "Page.captureScreenshot" && v["method"] == "Page.frameNavigated"
                    && v["params"]["frame"]["parentId"].is_null()
                {
                    return Err("TV page changed".into());
                }
                if v["id"] == self.id {
                    if v.get("error").is_some() {
                        return Err(format!("Browser refused {method}"));
                    }
                    return Ok(v["result"].take());
                }
            }
        }
        Err("Browser response timed out".into())
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.call("Page.navigate", json!({"url":url}))?;
        Ok(())
    }
    fn back(&mut self) -> Result<&'static str, String> {
        let exit = r#"document.fullscreenElement && Promise.race([
            document.exitFullscreen().then(() => !document.fullscreenElement, () => false),
            new Promise(resolve => setTimeout(() => resolve(false), 500))
        ])"#;
        if self.call("Runtime.evaluate", json!({"expression":exit,"awaitPromise":true,"returnByValue":true}))?["result"]["value"] == true {
            return Ok("page");
        }
        let history = self.call("Page.getNavigationHistory", json!({}))?;
        let index = history["currentIndex"].as_u64().ok_or("No history")? as usize;
        if let Some(i) = index.checked_sub(1) {
            let previous = &history["entries"][i];
            if previous["id"].as_i64() != self.floor && previous["url"].as_str().is_some_and(|s| s.starts_with("https://")) {
                self.call("Page.navigateToHistoryEntry", json!({"entryId":previous["id"]}))?;
                return Ok("page");
            }
        }
        self.navigate("about:blank")?;
        Ok("apps")
    }
    fn restore_youtube(&mut self) {
        let script = r#"(() => {
            if (location.origin !== 'https://www.youtube.com' || location.pathname !== '/watch') return;
            const key = 'harbor.restore';
            const saved = sessionStorage.getItem(key);
            if (!saved) return;
            const [id, time] = JSON.parse(saved);
            const player = document.querySelector('#movie_player');
            if (new URL(location.href).searchParams.get('v') !== id ||
                !(Date.now() - time >= 0 && Date.now() - time < 45000) || document.fullscreenElement) {
                sessionStorage.removeItem(key);
            } else if (player?.querySelector('video') && player.getBoundingClientRect().width > 0) {
                sessionStorage.removeItem(key);
                return true;
            }
        })()"#;
        let ready = self.call("Runtime.evaluate", json!({"expression":script,"returnByValue":true}));
        if ready.is_ok_and(|v| v["result"]["value"] == true) {
            let restore = r#"if (location.origin === 'https://www.youtube.com' && location.pathname === '/watch') document.querySelector('#movie_player')?.requestFullscreen().catch(() => {})"#;
            let _ = self.call("Runtime.evaluate", json!({"expression":restore,"userGesture":true}));
        }
    }
    fn audio_processes(&mut self) -> Result<Vec<u32>, String> {
        let session = std::mem::take(&mut self.session);
        let info = self.call("SystemInfo.getProcessInfo", json!({}));
        self.session = session;
        Ok(info?["processInfo"].as_array().ok_or("Missing browser processes")?
            .iter().filter_map(|p| u32::try_from(p["id"].as_u64()?).ok())
            .filter(|id| *id != 0).collect())
    }
    fn frame(&mut self) -> Result<Vec<u8>, String> {
        let set_timeout = |ws: &mut WebSocket<MaybeTlsStream<TcpStream>>, duration| {
            if let MaybeTlsStream::Plain(s) = ws.get_mut() {
                s.set_read_timeout(Some(duration)).map_err(|e| e.to_string())?;
            }
            Ok::<(), String>(())
        };
        set_timeout(self.ws.as_mut().unwrap(), Duration::from_millis(400))?;
        let frame = self.call(
            "Page.captureScreenshot",
            json!({"format":"jpeg","quality":76,"optimizeForSpeed":true}),
        );
        set_timeout(self.ws.as_mut().unwrap(), Duration::from_secs(6))?;
        let v = frame?;
        STANDARD
            .decode(v["data"].as_str().ok_or("Missing frame")?)
            .map_err(|e| e.to_string())
    }
    fn input(&mut self, k: &str) -> Result<(), String> {
        if matches!(k, "left" | "right" | "down" | "up" | "ok") {
            let expr = format!("({})('{}')", include_str!("navigation.js"), k);
            let result = self.call(
                "Runtime.evaluate",
                json!({"expression":expr,"returnByValue":true}),
            )?;
            if result["result"]["value"] == true {
                return Ok(());
            }
        }
        if let Some(text) = k.strip_prefix("text/") {
            if self.field(false,false).is_none() {return Err("Select a secure field".into())}
            self.call("Input.insertText", json!({"text":text}))?;
            return Ok(())
        }
        if let Some(v) = k.strip_prefix("scroll/") {
            let dy = v.parse::<i32>().map_err(|_|"Bad scroll")?.clamp(-900,900);
            let (x,y) = self.point;
            self.call("Input.dispatchMouseEvent",json!({"type":"mouseWheel","x":x,"y":y,"deltaX":0,"deltaY":dy}))?;
            return Ok(())
        }
        if k == "home" {
            return self.navigate("about:blank");
        }
        if let Some(site) = k.strip_prefix("site/") {
            let i = site.parse::<usize>().map_err(|_| "Bad site")?;
            self.call("Page.bringToFront", json!({}))?;
            let history = self.call("Page.getNavigationHistory", json!({}))?;
            let index = history["currentIndex"].as_u64().ok_or("No history")? as usize;
            self.floor = history["entries"][index]["id"].as_i64();
            return self.navigate(SITES.get(i).ok_or("Unknown site")?);
        }
        if let Some(coords) = k
            .strip_prefix("pointer/")
            .or_else(|| k.strip_prefix("click/"))
        {
            let (x, y) = coords.split_once('/').ok_or("Point required")?;
            self.point = (
                x.parse::<i32>().map_err(|_| "Bad X")?.clamp(0, 1279),
                y.parse::<i32>().map_err(|_| "Bad Y")?.clamp(0, 719),
            );
            let (x, y) = self.point;
            self.call(
                "Input.dispatchMouseEvent",
                json!({"type":"mouseMoved","x":x,"y":y}),
            )?;
            if k.starts_with("click/") {
                for t in ["mousePressed", "mouseReleased"] {
                    self.call(
                        "Input.dispatchMouseEvent",
                        json!({"type":t,"x":x,"y":y,"button":"left","clickCount":1}),
                    )?;
                }
            }
            return Ok(());
        }
        let (key, code, vk) = match k {
            "up" => ("ArrowUp", "ArrowUp", 38),
            "down" => ("ArrowDown", "ArrowDown", 40),
            "left" => ("ArrowLeft", "ArrowLeft", 37),
            "right" => ("ArrowRight", "ArrowRight", 39),
            "play" => (" ", "Space", 32),
            "ok" => ("Enter", "Enter", 13),
            "escape" => ("Escape", "Escape", 27),
            "backspace" => ("Backspace", "Backspace", 8),
            "tab" | "next" => ("Tab", "Tab", 9),
            _ => return Err("Unknown button".into()),
        };
        for t in ["keyDown", "keyUp"] {
            let mut data = json!({"type":t,"key":key,"code":code,"windowsVirtualKeyCode":vk});
            if t == "keyDown" && k == "play" {
                data["text"] = json!(" ")
            }
            if t == "keyDown" && k == "ok" {
                data["text"] = json!("\r")
            }
            self.call("Input.dispatchKeyEvent", data)?;
        }
        Ok(())
    }
    fn field(&mut self, test: bool, qr: bool) -> Option<(String, String)> {
        let tree = self.call("Page.getFrameTree", json!({})).ok()?;
        let frame = &tree["frameTree"]["frame"];
        let origin = frame["securityOrigin"].as_str().unwrap_or("");
        let host = if test && frame["url"].as_str()?.starts_with("data:") {
            "local.test"
        } else {
            origin.strip_prefix("https://")?
        };
        if host.len() > 47
            || host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        {
            return None;
        }
        if qr {
            return Some((host.to_owned(), frame["loaderId"].as_str()?.to_string()));
        }
        let valid=self.call("Runtime.evaluate",json!({"expression":"!!document.activeElement?.matches('input:not([disabled]):not([readonly]),textarea:not([disabled]):not([readonly]),[contenteditable=true]')","returnByValue":true})).ok()?;
        if valid["result"]["value"] != true {
            return None;
        }
        Some((host.to_owned(), frame["loaderId"].as_str()?.to_string()))
    }
    pub fn drive(
        mut self,
        rx: mpsc::Receiver<(String, Option<mpsc::Sender<bool>>)>,
        keys: mpsc::Receiver<(u8, mpsc::Sender<String>)>,
        frames: Arc<Mutex<Vec<u8>>>,
        processes: Arc<Mutex<Vec<u32>>>,
        test: bool,
    ) {
        let mut last_frame = Instant::now();
        let mut field = None;
        let mut refresh = Instant::now();
        loop {
            let start = Instant::now();
            if start >= refresh {
                self.restore_youtube();
                if let Ok(ids) = self.audio_processes() {
                    *processes.lock().unwrap() = ids;
                }
                refresh = start + Duration::from_secs(1);
            }
            if let Ok((byte, reply)) = keys.try_recv() {
                if byte == 2 {
                    field = None;
                    let _ = reply.send(self.back().unwrap_or("blocked").into());
                    continue;
                }
                let current = self.field(test, byte == 1);
                let mut out = "blocked".to_string();
                if byte == 1 {
                    field = None;
                    if let Some((host, _)) = current {
                        out = format!("qr:{host}")
                    }
                } else if byte == 0 {
                    field = current;
                    if let Some((host, _)) = &field {
                        out = format!("site:{host}")
                    }
                } else if current.is_some() && current == field {
                    let result = if byte == 8 {
                        self.input("backspace")
                    } else {
                        self.call(
                            "Input.insertText",
                            json!({"text":(byte as char).to_string()}),
                        )
                        .map(|_| ())
                    };
                    if result.is_ok() {
                        out = "OK".into()
                    }
                }
                let _ = reply.send(out);
            }
            for _ in 0..12 {
                match rx.try_recv() {
                    Ok((k, ack)) => {
                        field = None;
                        if k == "stop" {
                            return;
                        }
                        if !test || (!k.starts_with("site/") && k != "home") {
                            let ok = self.input(&k).is_ok();
                            if let Some(tx) = ack {let _ = tx.send(ok);}
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => return,
                }
            }
            match self.frame() {
                Ok(jpeg) => {
                    last_frame = Instant::now();
                    *frames.lock().unwrap() = jpeg
                }
                Err(_) => {
                    if last_frame.elapsed() > Duration::from_secs(8) {
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_millis(24).saturating_sub(start.elapsed()));
        }
    }
    pub fn check(&mut self) -> Result<(), String> {
        self.navigate("data:text/html,<body style='background:%230d2830;color:white;font:36px system-ui'><button style='width:500px;height:160px;font-size:30px' onclick='document.title=%22Clicked%22'>Harbor Cast test</button><h1>Brave background display</h1><script>document.onkeydown=e=>document.title=e.key</script>")?;
        thread::sleep(Duration::from_millis(500));
        for (cmd, want) in [("click/80/80", "Clicked"), ("right", "ArrowRight")] {
            self.input(cmd)?;
            let v = self.call("Page.getFrameTree", json!({}))?;
            if !v["frameTree"]["frame"]["url"]
                .as_str()
                .unwrap_or("")
                .starts_with("data:")
            {
                return Err("Unexpected test page".into());
            }
            let title = self.call(
                "Runtime.evaluate",
                json!({"expression":"document.title","returnByValue":true}),
            )?;
            if title["result"]["value"] != want {
                return Err(format!("Test input failed for {cmd}"));
            }
        }
        self.call("Runtime.evaluate",json!({"expression":"(()=>{const t=document.createElement('input');t.placeholder='Remote typing test';t.style.fontSize='36px';t.oninput=()=>document.body.style.backgroundColor='teal';document.body.appendChild(t);t.focus()})()"}))?;
        self.call(
            "Runtime.evaluate",
            json!({"expression":include_str!("test-pattern.js")}),
        )?;
        if self.frame()?.len() < 1024 {
            return Err("Empty rendering".into());
        }
        self.call("Runtime.evaluate",json!({"expression":"(()=>{const a=new AudioContext(),o=a.createOscillator(),g=a.createGain();g.gain.value=0.008;o.connect(g).connect(a.destination);o.start();o.stop(15);window.checkTone=a;})()"}))?;
        println!("Local Brave keyboard, click and rendering checks passed.");
        Ok(())
    }
}
#[test]
fn fixed_sites() {
    assert!(SITES.iter().all(|s| s.starts_with("https://")));
}
