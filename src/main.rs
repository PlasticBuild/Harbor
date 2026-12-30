#![windows_subsystem = "windows"]
mod dns;
mod filter;
mod popup;
mod session;
mod tray;
mod tv;
mod update;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
static DARK: AtomicBool = AtomicBool::new(true);
fn color(c: u32) -> u32 {
    if !DARK.load(Relaxed) {
        return c;
    }
    match c {
        INK => 0xfbf8ef,
        MUTED => 0xc9bca9,
        TEAL => 0xe0e16c,
        WHITE => 0x30241b,
        0xf6f6f1 => 0x201711,
        0xf2f2e9 => 0x47382b,
        0xc9ebff => 0x234034,
        0x164c82 => 0x87dfff,
        0xd7f6cd => 0x443e1f,
        _ => c,
    }
}
fn saved(n: usize) -> String {
    let kb = n as f64 * 50.;
    if kb >= 1000000. {
        format!("{:.2} GB", kb / 1e6)
    } else if kb >= 1000. {
        format!("{:.1} MB", kb / 1000.)
    } else {
        format!("{kb} KB")
    }
}

use session::{Cmd, Mode::*, View};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::mpsc::{channel, Receiver, Sender},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            Controls::DRAWITEMSTRUCT, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*,
        },
    },
};
struct Ui {
    v: View,
    tx: Sender<Cmd>,
    rx: Receiver<View>,
    busy: bool,
    closing: bool,
}
thread_local! {static APP:RefCell<Option<Ui>>=const{RefCell::new(None)};}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const INK: u32 = 0x392818;
const MUTED: u32 = 0x736452;
const TEAL: u32 = 0x625900;
const WHITE: u32 = 0xffffff;
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn panel(dc: HDC, r: RECT, c: u32, radius: i32) {
    let b = CreateSolidBrush(color(c));
    let prev = SelectObject(dc, b);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    if radius == 0 {
        FillRect(dc, &r, b);
    } else {
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
    }
    SelectObject(dc, pen);
    SelectObject(dc, prev);
    DeleteObject(b);
}
unsafe fn label(dc: HDC, mut r: RECT, s: &str, size: i32, bold: bool, c: u32, center: bool) {
    let f = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 650 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w!("Segoe UI"),
    );
    let old = SelectObject(dc, f);
    SetBkMode(dc, 1);
    SetTextColor(dc, color(c));
    let flags = if center {
        DT_CENTER | DT_VCENTER | DT_SINGLELINE
    } else if size >= 22 {
        DT_SINGLELINE | DT_END_ELLIPSIS
    } else {
        DT_WORDBREAK | DT_END_ELLIPSIS
    };
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_NOPREFIX);
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn paint(h: HWND, v: &View, busy: bool) {
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(h, &mut ps);
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, 570, 645);
    let old = SelectObject(dc, bmp);
    panel(dc, rect(0, 0, 571, 646), 0xf6f6f1, 0);
    panel(dc, rect(26, 22, 42, 42), TEAL, 14);
    for i in 0..3 {
        panel(dc, rect(36 + 9 * i, 46 - 6 * i, 5, 8 + 6 * i), WHITE, 4)
    }
    label(dc, rect(80, 20, 250, 40), "Harbor", 29, true, INK, false);
    label(
        dc,
        rect(82, 54, 240, 22),
        concat!("ROKU TV + DNS   /   v", env!("CARGO_PKG_VERSION")),
        11,
        true,
        MUTED,
        false,
    );
    let (tag, bg, fg) = if busy {
        ("WORKING", 0xe7ede9, MUTED)
    } else {
        match v.mode {
            Lan => ("LAN ON", 0xd7f6cd, TEAL),
            Pending => ("WAITING", 0xc9ebff, 0x164c82),
            Local => ("PC ONLY", 0xd7f6cd, TEAL),
            Live => ("SHARING", 0xd7f6cd, TEAL),
            Ready => ("READY", 0xd7f6cd, TEAL),
            _ => ("OFFLINE", 0xc9ebff, 0x164c82),
        }
    };
    panel(dc, rect(344, 26, 101, 32), bg, 30);
    label(dc, rect(344, 26, 101, 32), tag, 12, true, fg, true);
    panel(dc, rect(24, 134, 522, 162), WHITE, 28);
    label(dc, rect(45, 143, 478, 36), &v.name, 26, true, INK, false);
    label(dc, rect(46, 179, 478, 55), &v.info, 16, false, MUTED, false);
    panel(dc, rect(24, 308, 522, 128), WHITE, 28);
    label(
        dc,
        rect(46, 322, 360, 22),
        "DNS PROVIDER   /   INCLUDES LOCAL RULES",
        12,
        true,
        TEAL,
        false,
    );
    label(dc, rect(46, 394, 472, 40), &v.dns, 15, false, MUTED, false);
    let total = dns::TOTAL.load(Relaxed);
    let blocked = dns::BLOCKED.load(Relaxed);
    panel(dc, rect(24, 448, 522, 124), WHITE, 28);
    for (x, head, value) in [
        (46, "DNS REQUESTS", total.to_string()),
        (205, "BLOCKED", blocked.to_string()),
        (354, "EST. DATA SAVED", saved(blocked)),
    ] {
        label(dc, rect(x, 465, 168, 20), head, 12, true, MUTED, false);
        label(
            dc,
            rect(x, 486, 168, 39),
            &value,
            26,
            true,
            if x == 205 { TEAL } else { INK },
            false,
        );
    }
    label(
        dc,
        rect(46, 531, 476, 38),
        "Session estimate uses 50 KB per block. Actual savings vary.",
        14,
        false,
        MUTED,
        false,
    );
    let last = dns::LAST.load(Relaxed) as u32;
    let footer = if v.mode == Lan {
        if last == 0 {
            "No LAN clients yet. Set the router’s DHCP DNS to the address above, then restart your Roku.".into()
        } else {
            format!("Last LAN client    {}    /    A forwarding router may appear here instead of your Roku.",std::net::Ipv4Addr::from(last))
        }
    } else {
        "Only requests that reach Harbor are counted. DNS filtering cannot remove ads embedded in video.".to_string()
    };
    label(dc, rect(30, 585, 510, 60), &footer, 15, false, MUTED, false);
    let _ = BitBlt(screen, 0, 0, 570, 645, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
unsafe fn update(h: HWND) {
    let (mode, busy) = APP.with_borrow(|a| {
        let a = a.as_ref().unwrap();
        (a.v.mode, a.busy)
    });
    let provider = format!("{}   ▾", dns::selected().0);
    let labels = [
        if busy {
            "Working..."
        } else {
            match mode {
                Live | Local | Lan | Pending => "Stop filtering",
                Recover => "Restore DNS",
                _ => "Existing LAN",
            }
        },
        "Roku TV  ▾",
        "More  ▾",
        if mode == Live {
            "Test gateway"
        } else {
            "Test DNS"
        },
        if DARK.load(Relaxed) {
            "Light mode"
        } else {
            "Dark mode"
        },
        &provider,
        "PC only",
        "−",
        "×",
        "Sign in to streaming services   ▾",
        "TV extensions   ▾",
    ];
    for (i, s) in labels.iter().enumerate() {
        let b = GetDlgItem(h, i as i32 + 1);
        SetWindowTextW(b, wide(s).as_ptr());
        EnableWindow(
            b,
            (i >= 7
                || !busy
                    && !([5, 6].contains(&i)
                        && matches!(mode, Live | Local | Lan | Pending | Recover)))
                as i32,
        );
        InvalidateRect(b, null(), 1);
    }
    InvalidateRect(h, null(), 0);
}
unsafe fn act(h: HWND, id: usize) {
    if id == 8 {
        tray::hide(h);
        return;
    }
    if id == 9 {
        PostMessageW(h, WM_CLOSE, 0, 0);
        return;
    }
    let (mode, busy) = APP.with_borrow(|a| {
        let a = a.as_ref().unwrap();
        (a.v.mode, a.busy)
    });
    if busy {
        return;
    }
    let home = APP.with_borrow(|a| a.as_ref().unwrap().v.home.clone());
    let id = if id == 3 {
        let m = CreatePopupMenu();
        AppendMenuW(
            m,
            MF_STRING | MF_DISABLED,
            100,
            wide(&update::status()).as_ptr(),
        );
        AppendMenuW(m, 0, 10, w!("Check for updates"));
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_DISABLED, 0, wide(&filter::status()).as_ptr());
        AppendMenuW(m, 0, 13, w!("Refresh AdGuard filter"));
        if matches!(mode, Missing | Ready) {
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, 0, 3, w!("Refresh network"));
            AppendMenuW(m, 0, 18, w!("Windows hotspot settings"));
            AppendMenuW(
                m,
                if mode == Ready { 0 } else { MF_GRAYED },
                9,
                w!("Start Wi-Fi hotspot"),
            );
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        tray::items(m);
        let mut r = RECT::default();
        GetWindowRect(GetDlgItem(h, 3), &mut r);
        let n = popup::show(h, m, r.left, r.bottom, 0);
        if n <= 0 {
            return;
        }
        n as usize
    } else {
        id
    };
    if id == 15 {
        dns::HULU_TEST.fetch_xor(true, Relaxed);
        return;
    }
    if id == 14 {
        if tray::automatic().is_some() {
            act(h, 1);
            return;
        }
        if !matches!(mode, Ready | Missing) {
            MessageBoxW(
                h,
                w!("Stop your current session or restore DNS first."),
                w!("Harbor"),
                MB_OK,
            );
            return;
        }
        if MessageBoxW(h,w!("Start filtering and Windows Mobile Hotspot at sign-in?\n\nThis saves the current adapter's IPv4 DNS with Harbor first and the provider as fallback. It stays set between sessions. Harbor will retry Wi-Fi sharing when hardware becomes available. Stop filtering to disable and restore DNS."),w!("Automatic filtering + hotspot"),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return}
        APP.with_borrow_mut(|a| {
            let a = a.as_mut().unwrap();
            a.busy = a.tx.send(Cmd::Auto).is_ok()
        });
        update(h);
        return;
    }
    if id == 11 {
        tray::toggle(h);
        return;
    }
    if id == 12 {
        PostMessageW(h, tray::QUIT, 0, 0);
        return;
    }
    if id == 13 {
        filter::refresh(true);
        return;
    }
    if id == 10 {
        update::check();
        MessageBoxW(h,wide(&format!("{}\n\nHarbor checks at startup and every 12 hours. Open More again for the result. Verified stable updates restart Harbor in the tray when idle. Run as a standard user in a writable folder.",update::status())).as_ptr(),w!("Automatic updates"),MB_OK);
        return;
    }
    if id == 2 {
        if tv::menu(h) {
            return;
        }
        let guide = if let Some(net) = home {
            format!("1. Reserve {} for this PC in your router’s DHCP settings (gateway {}). Start Existing LAN in Harbor.\n\n2. Save the old DNS settings. In LAN / DHCP, assign {} as DNS for your Roku if possible, otherwise for the whole network. Leave alternate DNS blank if allowed. Do not forward port 53.\n\n3. Restart the Roku on the same Wi-Fi. Check the last LAN client in Harbor. If your router proxies DNS, it may appear instead.\n\n4. Keep Harbor running and this PC awake. Restore the old DNS settings and renew device leases before stopping Harbor.",net.scope.ip,net.router,net.scope.ip)
        } else {
            "Connect this PC to the same home network as your Roku. Use More > Refresh network. One physical adapter with an IPv4 gateway is required.".to_string()
        };
        MessageBoxW(
            h,
            wide(&guide).as_ptr(),
            w!("Roku setup  |  Existing LAN"),
            MB_OK | MB_ICONINFORMATION,
        );
        return;
    }
    if id == 5 {
        DARK.fetch_xor(true, Relaxed);
        update(h);
        return;
    }
    if id == 6 && !matches!(mode, Live | Local | Lan | Pending | Recover) {
        let menu = CreatePopupMenu();
        for (i, p) in dns::PROVIDERS.iter().enumerate() {
            AppendMenuW(
                menu,
                if i == dns::PROVIDER.load(Relaxed) {
                    MF_CHECKED
                } else {
                    0
                },
                i + 1,
                wide(p.0).as_ptr(),
            );
        }
        let mut r = RECT::default();
        GetWindowRect(GetDlgItem(h, 6), &mut r);
        let n = popup::show(h, menu, r.left, r.bottom, 0);
        if n > 0 {
            dns::PROVIDER.store(n as usize - 1, Relaxed);
            APP.with_borrow_mut(|a| {
                a.as_mut().unwrap().v.dns = "Provider selected. Test DNS before starting.".into()
            });
            update(h)
        }
        return;
    }
    if id == 18 {
        ShellExecuteW(
            h,
            w!("open"),
            w!("ms-settings:network-mobilehotspot"),
            null(),
            null(),
            SW_SHOW,
        );
        return;
    }
    let pc = id == 7 && matches!(mode, Ready | Missing);
    let lan = id == 1 && matches!(mode, Ready | Missing);
    if lan && home.is_none() {
        MessageBoxW(
            h,
            w!("No supported LAN detected. Use More > Refresh network."),
            w!("Harbor"),
            MB_OK,
        );
        return;
    }
    if (pc || lan || id == 9 || (id == 1 && matches!(mode, Ready | Recover)))
        && IsUserAnAdmin() == 0
    {
        if let Ok(path) = std::env::current_exe() {
            if ShellExecuteW(
                h,
                w!("runas"),
                wide(&path.to_string_lossy()).as_ptr(),
                wide(&format!(
                    "{} {}",
                    dns::PROVIDER.load(Relaxed),
                    DARK.load(Relaxed)
                ))
                .as_ptr(),
                null(),
                SW_SHOW,
            ) as isize
                > 32
            {
                DestroyWindow(h);
            }
        }
        return;
    }
    let cmd = match id {
        _ if pc => {
            if MessageBoxW(h,wide(&format!("Use Harbor and {} for IPv4 DNS on this PC's internet adapter? Stop filtering to restore DNS. Wi-Fi sharing stays off.",dns::selected().0)).as_ptr(),w!("PC only"),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return}
            Cmd::Pc
        }
        _ if lan => {
            let net = home.unwrap();
            let s = net.scope;
            let prompt=format!("Trust this network? Windows marks it {}.\n\nAllow Harbor DNS on {} for devices on {}/{} over TCP and UDP port 53? Only continue on your own trusted network.\n\nHarbor adds two app-specific firewall rules and removes them on normal stop. Your router and PC DNS settings stay unchanged.",net.profile,s.ip,s.base(),s.prefix);
            if MessageBoxW(
                h,
                wide(&prompt).as_ptr(),
                w!("Start existing LAN"),
                MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
            ) != IDOK
            {
                return;
            }
            Cmd::Serve
        }
        9 if mode == Ready => {
            if MessageBoxW(h,w!("Start your Windows Wi-Fi hotspot and use the selected DNS provider on this PC's internet adapter? This also affects the PC. Stop filtering to restore IPv4 DNS."),w!("Start Harbor"),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return}
            Cmd::Start
        }
        1 if matches!(mode, Live | Local | Lan | Pending | Recover) => {
            if mode==Lan && MessageBoxW(h,w!("If you changed router DNS, restore it and renew device leases before stopping. Devices still using Harbor could lose internet access. Stop now?"),w!("Stop LAN DNS"),MB_YESNO|MB_DEFBUTTON2|MB_ICONWARNING)!=IDYES{APP.with_borrow_mut(|a|a.as_mut().unwrap().closing=false);return}
            Cmd::Stop
        }
        1 | 3 | 7 => Cmd::Refresh,
        4 => Cmd::Test,
        _ => return,
    };
    APP.with_borrow_mut(|a| {
        let a = a.as_mut().unwrap();
        a.busy = a.tx.send(cmd).is_ok()
    });
    update(h);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_NCHITTEST => {
            let mut p = POINT {
                x: lp as i16 as i32,
                y: (lp >> 16) as i16 as i32,
            };
            ScreenToClient(h, &mut p);
            if (0..84).contains(&p.y) && (p.x < 218 || (334..454).contains(&p.x) || p.y < 17) {
                return HTCAPTION as isize;
            }
            return HTCLIENT as isize;
        }
        tray::EVENT => tray::event(h, lp as u32),
        msg if tray::restarted(msg) => {
            tray::add(h);
        }
        WM_TIMER if wp == 3 => {
            tray::add(h);
        }
        WM_TIMER if wp == 4 => filter::refresh(false),
        WM_TIMER if wp == 5 => tv::periodic(h),
        tv::READY_MSG => tv::ready(h, wp),
        WM_TIMER if wp == 2 => update::check(),
        WM_TIMER if wp == 6 => {
            if update::pending()
                && tv::can_restart()
                && IsWindowEnabled(h) != 0
                && APP.with_borrow(|a| {
                    let a = a.as_ref().unwrap();
                    !a.busy
                        && !a.closing
                        && (matches!(a.v.mode, Ready | Missing)
                            || (matches!(a.v.mode, Live | Local | Pending)
                                && tray::automatic().is_some()))
                })
                && update::request_restart()
            {
                DestroyWindow(h);
            }
        }
        WM_TIMER => {
            let change = APP.with_borrow_mut(|a| {
                let a = a.as_mut().unwrap();
                let mut changed = false;
                while let Ok(v) = a.rx.try_recv() {
                    changed |=
                        a.busy || a.v.info != v.info || a.v.mode != v.mode || a.v.dns != v.dns;
                    a.v = v;
                    a.busy = false
                }
                if changed && a.closing {
                    a.closing = false;
                    if a.v.mode != Recover
                        && !matches!(a.v.mode, Live | Local | Lan | Pending)
                        && !a.v.info.contains("Turn off Mobile")
                    {
                        return 2;
                    }
                }
                changed as i32
            });
            if APP.with_borrow(|a| matches!(a.as_ref().unwrap().v.mode, Local | Live | Lan)) {
                InvalidateRect(h, &rect(24, 448, 522, 196), 0);
            }
            if change == 2 {
                DestroyWindow(h);
            } else if change == 1 {
                tray::refresh(h);
                update(h)
            }
        }
        WM_MEASUREITEM if wp == 0 => return popup::measure(lp),
        WM_DRAWITEM if wp == 0 => return popup::draw(&*(lp as *const DRAWITEMSTRUCT)),
        WM_DRAWITEM => {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            let mut buf = [0u16; 80];
            let n = GetWindowTextW(d.hwndItem, buf.as_mut_ptr(), 80);
            let main = matches!(d.CtlID, 1 | 10) && d.itemState & 4 == 0;
            panel(
                d.hDC,
                d.rcItem,
                if matches!(d.CtlID, 5 | 8 | 9 | 10 | 11) {
                    0xf6f6f1
                } else {
                    WHITE
                },
                0,
            );
            panel(
                d.hDC,
                d.rcItem,
                if d.itemState & 1 != 0 {
                    0x878060
                } else if matches!(d.CtlID,8 | 9) {
                    0xf6f6f1
                } else if main {
                    TEAL
                } else {
                    0xf2f2e9
                },
                16,
            );
            label(
                d.hDC,
                d.rcItem,
                &String::from_utf16_lossy(&buf[..n as usize]),
                if matches!(d.CtlID,8 | 9) { 25 } else { 15 },
                true,
                if main {
                    WHITE
                } else if d.itemState & 4 != 0 {
                    MUTED
                } else {
                    TEAL
                },
                true,
            );
            if d.itemState & 16 != 0 {
                let mut r = d.rcItem;
                InflateRect(&mut r, -4, -4);
                DrawFocusRect(d.hDC, &r);
            }
            return 1;
        }
        WM_COMMAND => {
            if wp >> 16 == 0 {
                match wp & 65535 {
                    10 => tv::quick_sign_in(h),
                    11 => tv::extensions(h),
                    id => act(h,id),
                }
            }
        }
        WM_PAINT => APP.with_borrow(|a| {
            let a = a.as_ref().unwrap();
            paint(h, &a.v, a.busy)
        }),
        WM_CLOSE => tray::hide(h),
        WM_SYSCOMMAND if wp as u32 & 0xfff0 == SC_MINIMIZE => tray::hide(h),
        tray::QUIT => {
            let (busy, live) = APP.with_borrow(|a| {
                let a = a.as_ref().unwrap();
                (a.busy, matches!(a.v.mode, Live | Local | Lan | Pending))
            });
            if busy {
                tray::show(h);
            }
            if !busy {
                if tray::automatic().is_some() {
                    DestroyWindow(h);
                } else if live {
                    tray::show(h);
                    APP.with_borrow_mut(|a| a.as_mut().unwrap().closing = true);
                    act(h, 1)
                } else {
                    DestroyWindow(h);
                }
            }
        }
        WM_DESTROY => {
            tray::remove(h);
            PostQuitMessage(0)
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
fn main() {
    unsafe {
        let args: Vec<_> = std::env::args().collect();
        if let Some(action @ ("--dns-enable" | "--dns-restore")) = args.get(1).map(String::as_str) {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            );
            let Some(n) = args
                .get(2)
                .and_then(|a| a.parse::<usize>().ok())
                .filter(|&n| n < dns::PROVIDERS.len())
            else {
                std::process::exit(1)
            };
            dns::PROVIDER.store(n, Relaxed);
            if let Err(e) = session::configure(action == "--dns-enable") {
                MessageBoxW(
                    null_mut(),
                    wide(&e).as_ptr(),
                    w!("Harbor DNS setup"),
                    MB_OK | MB_ICONWARNING,
                );
                std::process::exit(1)
            }
            return;
        }
        let hidden = args.get(1).is_some_and(|v| v == "--tray");
        let setup = args.get(1).is_some_and(|v| v == "--setup-auto");
        if args.len() == 1 || hidden || setup {
            let old = FindWindowW(w!("HarborWindow"), w!("Harbor  |  DNS filter"));
            if !old.is_null() {
                if args.len() == 1 {
                    update::open_copy(old)
                } else if !hidden {
                    tray::show(old)
                }
                return;
            }
        }
        if let Some(i) = args
            .get(1)
            .and_then(|a| a.parse::<usize>().ok())
            .filter(|&n| n < dns::PROVIDERS.len())
        {
            dns::PROVIDER.store(i, Relaxed);
        }
        if let Some(n) = tray::automatic() {
            dns::PROVIDER.store(n, Relaxed);
        }
        DARK.store(args.get(2).is_none_or(|a| a != "false"), Relaxed);
        if IsUserAnAdmin() != 0 {
            let lock = CreateMutexW(null(), 0, w!("Global\\HarborHotspotSession_01"));
            if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                MessageBoxW(
                    null_mut(),
                    w!("Another administrator session may already be open."),
                    w!("Harbor"),
                    MB_OK,
                );
                return;
            }
        }
        let (tx, commands) = channel();
        let (results, rx) = channel();

        APP.with_borrow_mut(|a| {
            *a = Some(Ui {
                v: View::new(),
                busy: true,
                closing: false,
                tx,
                rx,
            })
        });
        let worker = std::thread::spawn(move || session::worker(commands, results));
        let inst = GetModuleHandleW(null());
        let class = w!("HarborWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = rect(0, 0, 570, 645);
        AdjustWindowRect(&mut r, style, 0);
        let h = CreateWindowExW(
            0,
            class,
            w!("Harbor  |  DNS filter"),
            style,
            ((GetSystemMetrics(SM_CXSCREEN) - 570) / 2).max(0),
            ((GetSystemMetrics(SM_CYSCREEN) - 645) / 2).max(0),
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() {
            return;
        }
        for (id, x, y, width) in [
            (10, 24, 83, 328),
            (11, 362, 83, 184),
            (1, 46, 235, 137),
            (2, 191, 235, 124),
            (3, 323, 235, 83),
            (4, 381, 345, 141),
            (5, 222, 22, 110),
            (6, 46, 345, 325),
            (7, 414, 235, 108),
            (8, 458, 22, 40),
            (9, 504, 22, 40),
        ] {
            CreateWindowExW(
                0,
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_TABSTOP | WS_VISIBLE | BS_OWNERDRAW as u32,
                x,
                y,
                width,
                40,
                h,
                id as HMENU,
                inst,
                null(),
            );
        }
        update(h);
        SetTimer(h, 1, 180, None);
        SetTimer(h, 2, 43200000, None);
        SetTimer(h, 6, 15000, None);
        SetTimer(h, 5, 900000, None);
        SetTimer(h, 4, 3600000, None);
        filter::refresh(false);
        update::check();
        tv::resume(h);
        if !tray::add(h) || !hidden {
            ShowWindow(h, SW_SHOW);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(h, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        APP.with_borrow_mut(|a| *a = None);
        tv::shutdown();
        let _ = worker.join();
    }
}
