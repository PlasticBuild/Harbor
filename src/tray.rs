use super::*;
use std::sync::atomic::AtomicU32;
use windows_sys::Win32::System::Registry::*;
pub const EVENT: u32 = WM_APP + 70;
pub const QUIT: u32 = WM_APP + 71;
static CREATED: AtomicU32 = AtomicU32::new(0);
static PRESENT: AtomicBool = AtomicBool::new(false);
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: *const u16 = w!("HarborDNS");
fn command_for(provider: Option<usize>) -> Option<Vec<u16>> {
    let exe = std::env::current_exe().ok()?;
    let extra = provider.map(|i| format!(" --auto {i}")).unwrap_or_default();
    Some(wide(&format!("\"{}\" --tray{}", exe.to_str()?, extra)))
}
fn registered(cmd: Vec<u16>) -> bool {
    unsafe {
        let mut buf = vec![0u16; cmd.len()];
        let mut size = (buf.len() * 2) as u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        ) == 0
            && buf == cmd
    }
}
pub fn automatic() -> Option<usize> {
    (0..dns::PROVIDERS.len()).find(|&i| command_for(Some(i)).is_some_and(registered))
}
pub fn enabled() -> bool {
    automatic().is_some() || command_for(None).is_some_and(registered)
}
pub fn startup(provider: Option<usize>) -> bool {
    unsafe {
        let Some(cmd) = command_for(provider) else {
            return false;
        };
        cmd.len() <= 260
            && RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            ) == 0
    }
}
pub unsafe fn toggle(h: HWND) {
    if automatic().is_some() {
        MessageBoxW(
            h,
            w!("Stop automatic filtering first to restore DNS, then disable sign-in startup."),
            w!("Harbor"),
            MB_OK,
        );
        return;
    }
    let Some(cmd) = command_for(None) else { return };
    let err = if enabled() {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
    } else if cmd.len() > 260 {
        ERROR_FILENAME_EXCED_RANGE
    } else {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ,
            cmd.as_ptr().cast(),
            (cmd.len() * 2) as u32,
        )
    };
    if err != 0 {
        MessageBoxW(h,w!("Unable to change sign-in startup. Check the executable path and Windows startup settings."),w!("Harbor"),MB_OK|MB_ICONWARNING);
    }
}
pub unsafe fn items(menu: HMENU) {
    AppendMenuW(
        menu,
        if enabled() { MF_CHECKED } else { 0 },
        11,
        w!("Start with Windows"),
    );
    AppendMenuW(
        menu,
        if automatic().is_some() { MF_CHECKED } else { 0 },
        14,
        w!("Auto filter + hotspot at sign-in"),
    );
    AppendMenuW(
        menu,
        if dns::HULU_TEST.load(Relaxed) {
            MF_CHECKED
        } else {
            0
        },
        15,
        w!("Test block ads.hulu.com (this session)"),
    );
    AppendMenuW(menu, 0, 12, w!("Quit Harbor"));
}
unsafe fn icon() -> HICON {
    let mut pixels = [0u32; 32 * 32];
    for y in 0..32 {
        for x in 0..32 {
            let dx = (x as i32 - 16).abs().saturating_sub(9).max(0);
            let dy = (y as i32 - 16).abs().saturating_sub(9).max(0);
            if dx * dx + dy * dy <= 40 {
                let bar = y <= 23
                    && ((6..=9).contains(&x) && y >= 17
                        || (14..=17).contains(&x) && y >= 12
                        || (22..=25).contains(&x) && y >= 7);
                pixels[(31 - y) * 32 + x] = if bar { 0xff11202b } else { 0xff6ce1e0 }
            }
        }
    }
    CreateIcon(
        GetModuleHandleW(null()),
        32,
        32,
        1,
        32,
        [0u8; 128].as_ptr(),
        pixels.as_ptr().cast(),
    )
}
unsafe fn data(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: EVENT,
        ..Default::default()
    };
    let mode = APP.with_borrow(|a| a.as_ref().map(|a| a.v.mode));
    let status = match mode {
        Some(Lan) => "LAN DNS active",
        Some(Local) => "PC filtering",
        Some(Live) => "Hotspot active",
        Some(Recover) => "DNS recovery needed",
        Some(Pending) => "Waiting for automatic filtering",
        Some(Busy) => "Starting",
        _ => "Filtering off",
    };
    let tip = wide(&format!("Harbor DNS · {status}"));
    d.szTip[..tip.len()].copy_from_slice(&tip);
    d
}
pub unsafe fn add(h: HWND) -> bool {
    CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
    let mut d = data(h);
    d.hIcon = icon();
    d.uFlags |= NIF_ICON;
    let ok = Shell_NotifyIconW(NIM_ADD, &d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &d) != 0;
    DestroyIcon(d.hIcon);
    PRESENT.store(ok, Relaxed);
    if !ok {
        SetTimer(h, 3, 2500, None);
    } else {
        KillTimer(h, 3);
    }
    ok
}
pub unsafe fn refresh(h: HWND) {
    if PRESENT.load(Relaxed) && Shell_NotifyIconW(NIM_MODIFY, &data(h)) == 0 {
        add(h);
    }
}
pub unsafe fn hide(h: HWND) {
    if PRESENT.load(Relaxed) || add(h) {
        ShowWindow(h, SW_HIDE);
    } else {
        ShowWindow(h, SW_MINIMIZE);
    }
}
pub unsafe fn remove(h: HWND) {
    Shell_NotifyIconW(NIM_DELETE, &data(h));
    PRESENT.store(false, Relaxed);
}
pub fn restarted(msg: u32) -> bool {
    msg != 0 && msg == CREATED.load(Relaxed)
}
pub unsafe fn show(h: HWND) {
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
}
pub unsafe fn event(h: HWND, event: u32) {
    match event {
        WM_LBUTTONUP => show(h),
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let m = CreatePopupMenu();
            AppendMenuW(m, 0, 1, w!("Open Harbor"));
            AppendMenuW(m, MF_DISABLED, 0, wide(&crate::filter::status()).as_ptr());
            AppendMenuW(m, 0, 13, w!("Refresh AdGuard filter"));
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            items(m);
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(h);
            let a = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
            DestroyMenu(m);
            PostMessageW(h, WM_NULL, 0, 0);
            match a {
                1 => show(h),
                11 => toggle(h),
                15 => {
                    dns::HULU_TEST.fetch_xor(true, Relaxed);
                }
                14 => {
                    show(h);
                    act(h, 14)
                }
                12 => {
                    PostMessageW(h, QUIT, 0, 0);
                }
                13 => crate::filter::refresh(true),
                _ => {}
            }
        }
        _ => {}
    }
}
