pub fn can_restart() -> bool {
    !CONFIGURING.load(Relaxed)
        && !DESKTOP_OPEN.load(Relaxed)
        && !roku::busy()
        && (!running() || status().starts_with("Ready for your paired")
            || status().contains("Pairing code   expired"))
}
use super::*;
use harbor_cast::DesktopPage;
#[path = "roku.rs"]
mod roku;
pub unsafe fn periodic(h: HWND) {
    if !DESKTOP_OPEN.load(Relaxed) && running() && status().starts_with("Ready for your paired") {
        roku::launch(h, false)
    }
}
pub unsafe fn ready(h: HWND, mode: usize) {
    if mode == 4 {
        CONFIGURING.store(false, Relaxed);
        let msg = EXT_RESULT.lock().unwrap().clone();
        MessageBoxW(h, wide(&msg).as_ptr(), w!("TV extensions"), MB_OK);
        return;
    }
    if mode == 3 {
        DESKTOP_OPEN.store(false, Relaxed);
        let result = status();
        if result.starts_with("TV window error") {
            details(h);
        }
        if root().join("enabled").exists() {
            start(h, false);
        }
        return;
    }
    if DESKTOP_OPEN.load(Relaxed) {
        return;
    }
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
static DESKTOP_OPEN: AtomicBool = AtomicBool::new(false);
static HOST: Mutex<Option<Host>> = Mutex::new(None);
static STATUS: Mutex<String> = Mutex::new(String::new());
static PAIRING_VISIBLE: AtomicBool = AtomicBool::new(false);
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
unsafe extern "system" fn refresh_pairing(h: HWND, _: u32, _: usize, _: u32) {
    let dialog = GetLastActivePopup(h);
    if dialog == h || GetWindow(dialog, GW_OWNER) != h {
        return;
    }
    let mut label = null_mut();
    loop {
        label = FindWindowExW(dialog, label, w!("Static"), null());
        if label.is_null() {
            return;
        }
        let mut text = [0u16; 1024];
        let len = GetWindowTextW(label, text.as_mut_ptr(), text.len() as i32);
        let old = String::from_utf16_lossy(&text[..len as usize]);
        if old.starts_with("PC address   ") && old.contains("Pairing code   ") {
            let current = format!("{}{}", status(), roku::info());
            if current != old {
                SetWindowTextW(label, wide(&current).as_ptr());
            }
            return;
        }
    }
}
pub unsafe fn details(h: HWND) {
    let mut text = status();
    if text.is_empty() {
        text = "Choose Set up / start TV first.".into()
    }
    let pairing = text.contains("Pairing code   ");
    if pairing {
        if PAIRING_VISIBLE.swap(true, Relaxed) {
            return;
        }
        SetTimer(h, 7, 250, Some(refresh_pairing));
    }
    text.push_str(&roku::info());
    MessageBoxW(
        h,
        wide(&text).as_ptr(),
        w!("Harbor  |  Roku TV"),
        MB_OK | MB_ICONINFORMATION,
    );
    if pairing {
        KillTimer(h, 7);
        PAIRING_VISIBLE.store(false, Relaxed);
    }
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
        if MessageBoxW(h,w!("Enable TV on your trusted home network?\n\nHarbor downloads verified FFmpeg (119 MB) and its private TV runtime (264 MB) if needed. The paired Roku can control the separate TV browser and use its signed-in accounts. Sideloading replaces the current developer channel.\n\nSetup runs in the background. Harbor will search for Roku devices when ready."),w!("Set up Roku TV"),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return}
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
        let result = harbor_cast::serve(&root(), flag.clone(), false, || PAIRING_VISIBLE.load(Relaxed), |line| {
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
unsafe fn desktop(h: HWND, page: DesktopPage) {
    if IsUserAnAdmin() != 0 {
        MessageBoxW(
            h,
            w!("Open Harbor as a standard user to use the TV profile."),
            w!("Harbor"),
            MB_OK,
        );
        return;
    }
    if CONFIGURING.load(Relaxed) {
        MessageBoxW(
            h,
            w!("Harbor is updating a TV extension. Try again when it finishes."),
            w!("Harbor"),
            MB_OK,
        );
        return;
    }
    let (title, mut prompt) = match page {
        DesktopPage::Service(site) if harbor_cast::SERVICES[site] == "YouTube" => ("Sign in to YouTube", "If videos keep stopping, try signing in. Choose OK, then Sign in on YouTube. Close the window when done. You can also cancel and watch signed out.\n\nHarbor uses a separate TV profile. Everyone using your paired Roku can access this account. First use downloads the TV runtime (264 MB).".into()),
        DesktopPage::Service(site) => ("Sign in on this PC",format!("Open {} in Harbor’s TV profile?\n\nAnyone using your paired Roku can use this account. Close the popup after signing in. First use downloads the verified TV runtime (264 MB).",harbor_cast::SERVICES[site])),
        DesktopPage::Store => ("Add to Harbor","The Chrome Web Store opens in Harbor’s separate TV profile. Choose Add to Brave or Add to Chrome and review permissions. Extensions can access signed-in pages. Avoid installing duplicate copies of the built-in options.\n\nClose the store to resume TV access. First use downloads the TV runtime (264 MB).".into()),
        DesktopPage::Manage => ("Manage TV extensions","Manage extensions installed from the store in Harbor’s TV profile. Use the dashboard for Dark Reader and SponsorBlock. Close the window to resume TV access.".into()),
    };
    if running() {
        prompt.push_str("\n\nHarbor will disconnect any active Roku session before opening this window. Close the window to resume TV access.");
    }
    if MessageBoxW(
        h,
        wide(&prompt).as_ptr(),
        wide(title).as_ptr(),
        MB_OKCANCEL | MB_ICONINFORMATION,
    ) != IDOK
        || CONFIGURING.load(Relaxed)
        || DESKTOP_OPEN.swap(true, Relaxed)
    {
        return;
    }
    let host = HOST.lock().unwrap().take();
    if let Some(host) = &host {
        host.stop.store(true, Relaxed);
    }
    *STATUS.lock().unwrap() = "Preparing the desktop window…".into();
    let window = h as usize;
    thread::spawn(move || {
        // The host must release the shared browser profile before a sign-in window opens.
        if let Some(host) = host {
            if host.worker.join().is_err() {
                *STATUS.lock().unwrap() = "TV window error. Harbor could not close the previous TV session. Restart Harbor and try again.".into();
                PostMessageW(window as HWND, READY_MSG, 3, 0);
                return;
            }
        }
        *STATUS.lock().unwrap() = "Opening Harbor’s TV profile…".into();
        let result = harbor_cast::desktop_window(&root(), page, |line| {
            *STATUS.lock().unwrap() = line;
        });
        *STATUS.lock().unwrap() = match result {
            Ok(()) => "TV window closed.".into(),
            Err(e) => format!("TV window error. {e}"),
        };
        PostMessageW(window as HWND, READY_MSG, 3, 0);
    });
}

unsafe fn services() -> HMENU {
    let menu = CreatePopupMenu();
    for (i, name) in harbor_cast::SERVICES.iter().enumerate() {
        AppendMenuW(menu, MF_STRING, 100 + i, wide(name).as_ptr());
    }
    menu
}

pub unsafe fn quick_sign_in(h: HWND) {
    if DESKTOP_OPEN.load(Relaxed) {
        details(h);
        return;
    }
    let mut r = RECT::default();
    GetWindowRect(GetDlgItem(h, 10), &mut r);
    let choice = popup::show(h, services(), r.left, r.bottom, 0);
    if (100..100 + harbor_cast::SERVICES.len()).contains(&(choice as usize)) {
        desktop(h, DesktopPage::Service(choice as usize - 100));
    }
}

static CONFIGURING: AtomicBool = AtomicBool::new(false);
static EXT_RESULT: Mutex<String> = Mutex::new(String::new());
pub unsafe fn extensions(h: HWND) {
    if CONFIGURING.load(Relaxed) || DESKTOP_OPEN.load(Relaxed) || IsUserAnAdmin() != 0 {
        MessageBoxW(
            h,
            w!("Finish sign-in or extension setup and run Harbor as a standard user."),
            w!("TV extensions"),
            MB_OK,
        );
        return;
    }
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, 20, w!("Add to Harbor…  Chrome Web Store"));
    AppendMenuW(menu, MF_STRING, 21, w!("Manage store extensions…"));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for (i, ext) in harbor_cast::EXTENSIONS.iter().enumerate() {
        AppendMenuW(
            menu,
            if ext.enabled(&root()) {
                MF_CHECKED
            } else {
                MF_STRING
            },
            i + 1,
            wide(ext.name).as_ptr(),
        );
    }
    let mut r = RECT::default();
    GetWindowRect(GetDlgItem(h, 11), &mut r);
    let choice = popup::show(h, menu, r.left, r.bottom, 0);
    match choice {
        20 => return desktop(h, DesktopPage::Store),
        21 => return desktop(h, DesktopPage::Manage),
        0 => return,
        _ => {}
    }
    let Some(ext) = harbor_cast::EXTENSIONS.get(choice as usize - 1) else {
        return;
    };
    let on = !ext.enabled(&root());
    let prompt = if on {
        format!("Enable {} for TV playback?\n\n{}\n\nHarbor downloads a verified copy for its private TV browser. Reconnect the Roku after setup.",ext.name,ext.disclosure)
    } else {
        format!("Disable {} starting with the next TV connection?", ext.name)
    };
    if MessageBoxW(
        h,
        wide(&prompt).as_ptr(),
        wide(if on { "Add to Harbor" } else { "TV extensions" }).as_ptr(),
        MB_OKCANCEL | MB_ICONINFORMATION,
    ) != IDOK
    {
        return;
    }
    CONFIGURING.store(true, Relaxed);
    let window = h as usize;
    thread::spawn(move || {
        *EXT_RESULT.lock().unwrap() = match ext.configure(&root(), on) {
            Ok(()) => format!(
                "{} {}. Reconnect the Roku for the change to take effect.",
                ext.name,
                if on { "enabled" } else { "disabled" }
            ),
            Err(e) => format!("Could not change {}. {e}", ext.name),
        };
        PostMessageW(window as HWND, READY_MSG, 4, 0);
    });
}

pub unsafe fn menu(h: HWND) -> bool {
    if DESKTOP_OPEN.load(Relaxed) {
        details(h);
        return true;
    }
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
    let services = services();
    AppendMenuW(m, MF_POPUP, services as usize, w!("Sign in on this PC"));
    AppendMenuW(m, MF_STRING, 8, w!("Find Roku / install or update"));
    AppendMenuW(m, MF_STRING, 12, w!("Open TV view"));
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
    let n = popup::show(h, m, r.left, r.bottom, 0);
    match n {
        id if (100..100 + harbor_cast::SERVICES.len()).contains(&(id as usize)) => {
            desktop(h, DesktopPage::Service(id as usize - 100))
        }
        1 => start(h, true),
        8 => {
            if running() {
                roku::launch(h, true)
            } else {
                start(h, true)
            }
        }
        12 => {
            if !harbor_cast::open_view() {
                MessageBoxW(h,w!("Open Harbor Cast on your Roku and connect first. The TV view follows that session."),w!("Harbor TV view"),MB_OK);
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
