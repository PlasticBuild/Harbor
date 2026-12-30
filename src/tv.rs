pub fn can_restart() -> bool {
    !roku::busy() && (!running() || status().starts_with("Ready for your paired"))
}
use super::*;
#[path = "roku.rs"]
mod roku;
pub unsafe fn periodic(h: HWND) {
    if running() && status().starts_with("Ready for your paired") {
        roku::launch(h, false)
    }
}
pub unsafe fn ready(h: HWND, mode: usize) {
    match mode {
        1 => roku::launch(h, true),
        2 => periodic(h),
        _ => details(h),
    }
}
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
};
struct Host {
    stop: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}
static HOST: Mutex<Option<Host>> = Mutex::new(None);
static STATUS: Mutex<String> = Mutex::new(String::new());
pub const READY_MSG: u32 = WM_APP + 94;
fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Windows local profile"))
        .join("HarborCast")
}
fn running() -> bool {
    HOST.lock()
        .unwrap()
        .as_ref()
        .is_some_and(|v| !v.worker.is_finished())
}
fn status() -> String {
    STATUS.lock().unwrap().clone()
}
pub unsafe fn details(h: HWND) {
    let mut text = status();
    if text.is_empty() {
        text = "Choose Set up / start TV first.".into()
    }
    text.push_str(&roku::info());
    MessageBoxW(
        h,
        wide(&text).as_ptr(),
        w!("Harbor  |  Roku TV"),
        MB_OK | MB_ICONINFORMATION,
    );
}
unsafe fn start(h: HWND, interactive: bool) {
    if running() {
        details(h);
        return;
    }
    if IsUserAnAdmin() != 0 {
        if interactive {
            MessageBoxW(
                h,
                w!("Open Harbor as a standard user to run Brave safely."),
                w!("Roku TV"),
                MB_OK,
            );
        }
        return;
    }
    if interactive {
        if MessageBoxW(h,w!("Enable TV on your trusted home network?\n\nHarbor downloads verified FFmpeg (119 MB) and, only if needed, Brave (264 MB). The paired Roku can control the separate TV browser and use its signed-in accounts. Sideloading replaces the current developer channel.\n\nSetup runs in the background. Harbor will search for Roku devices when ready."),w!("Set up Roku TV"),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return}
        if let Err(e) =
            fs::create_dir_all(root()).and_then(|_| fs::write(root().join("enabled"), "1"))
        {
            MessageBoxW(h, wide(&e.to_string()).as_ptr(), w!("Roku TV"), MB_OK);
            return;
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let window = h as usize;
    *STATUS.lock().unwrap() = "Preparing the TV browser…".into();
    let worker = thread::spawn(move || {
        let mut_once = AtomicBool::new(true);
        let result = harbor_cast::serve(&root(), flag.clone(), false, |line| {
            let show = line.contains("Pairing code") || line.starts_with("Ready for your paired");
            *STATUS.lock().unwrap() = line;
            if show && mut_once.swap(false, Relaxed) && !flag.load(Relaxed) {
                PostMessageW(
                    window as HWND,
                    READY_MSG,
                    if interactive { 1 } else { 2 },
                    0,
                );
            }
        });
        let failed = result.is_err();
        *STATUS.lock().unwrap() = result.err().unwrap_or_else(|| "TV is off.".into());
        if failed && !flag.load(Relaxed) {
            PostMessageW(window as HWND, READY_MSG, 0, 0);
        }
    });
    *HOST.lock().unwrap() = Some(Host { stop, worker });
}
pub unsafe fn resume(h: HWND) {
    if root().join("enabled").exists() {
        start(h, false)
    }
}
pub fn shutdown() {
    if let Some(host) = HOST.lock().unwrap().take() {
        host.stop.store(true, Relaxed);
        if !status().starts_with("Setting up") {
            let _ = host.worker.join();
        }
    }
}
pub unsafe fn folder(h: HWND) {
    let p = root().join("Roku");
    if p.is_dir() {
        ShellExecuteW(
            h,
            w!("open"),
            wide(&p.to_string_lossy()).as_ptr(),
            null(),
            null(),
            SW_SHOW,
        );
    } else {
        details(h)
    }
}
pub unsafe fn menu(h: HWND) -> bool {
    let m = CreatePopupMenu();
    AppendMenuW(
        m,
        MF_STRING,
        1,
        if running() {
            w!("TV status and pairing code")
        } else {
            w!("Set up / start TV")
        },
    );
    AppendMenuW(m, MF_STRING, 8, w!("Find Roku / install or update"));
    if roku::saved() {
        AppendMenuW(m, MF_STRING, 9, w!("Disable automatic Roku updates…"));
    }
    AppendMenuW(m, MF_STRING, 2, w!("Open Roku ZIP folder"));
    AppendMenuW(m, MF_STRING, 3, w!("Setup and remote guide"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(
        m,
        if tray::enabled() { MF_CHECKED } else { 0 },
        4,
        w!("Start Harbor at Windows sign-in"),
    );
    AppendMenuW(m, MF_STRING, 5, w!("Turn off TV host"));
    AppendMenuW(m, MF_STRING, 6, w!("Forget paired Roku"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 7, w!("Existing LAN DNS guide"));
    let mut r = RECT::default();
    GetWindowRect(GetDlgItem(h, 2), &mut r);
    let n = TrackPopupMenu(m, TPM_RETURNCMD, r.left, r.bottom, 0, h, null());
    DestroyMenu(m);
    match n {
        1 => start(h, true),
        8 => {
            if running() {
                roku::launch(h, true)
            } else {
                start(h, true)
            }
        }
        9 => roku::forget(h),
        2 => folder(h),
        3 => {
            ShellExecuteW(
                h,
                w!("open"),
                w!("https://github.com/PlasticBuild/Harbor-DNS/blob/main/TV-GUIDE.md"),
                null(),
                null(),
                SW_SHOW,
            );
        }
        4 => tray::toggle(h),
        5 | 6 => {
            if n==6&&MessageBoxW(h,w!("Revoke the Roku pairing, remove the saved developer password and stop TV? Brave’s TV profile and its website logins will remain."),w!("Harbor"),MB_OKCANCEL)!=IDOK{return true}
            if let Some(host) = HOST.lock().unwrap().as_ref() {
                host.stop.store(true, Relaxed);
            }
            for name in if n == 6 {
                vec!["enabled", "tv-pairing.dpapi", "roku-install.json"]
            } else {
                vec!["enabled"]
            } {
                if let Err(e) = fs::remove_file(root().join(name)) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        MessageBoxW(h, wide(&e.to_string()).as_ptr(), w!("Roku TV"), MB_OK);
                    }
                }
            }
        }
        7 => return false,
        _ => {}
    }
    true
}
