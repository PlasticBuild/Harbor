use windows_sys::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub fn focused() -> HWND {
    unsafe { GetForegroundWindow() }
}
pub fn browser(h: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return false;
        }
        let mut path = [0u16; 1024];
        let mut n = path.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, path.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 {
            return false;
        }
        let file = String::from_utf16_lossy(&path[..n as usize]).to_lowercase();
        matches!(
            std::path::Path::new(&file)
                .file_name()
                .and_then(|v| v.to_str()),
            Some(
                "chrome.exe"
                    | "brave.exe"
                    | "msedge.exe"
                    | "firefox.exe"
                    | "vivaldi.exe"
                    | "opera.exe"
            )
        )
    }
}
pub fn key(name: &str) -> Option<u16> {
    Some(match name {
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "ok" => VK_RETURN,
        "play" => VK_SPACE,
        "tab" => VK_TAB,
        "escape" => VK_ESCAPE,
        _ => return None,
    })
}
pub fn send(h: HWND, name: &str) -> bool {
    unsafe {
        if h != focused()
            || !browser(h)
            || [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_SHIFT]
                .into_iter()
                .any(down)
        {
            return false;
        }
        let mut events = [INPUT::default(); 2];
        if let Some(code) = key(name) {
            for (i, item) in events.iter_mut().enumerate() {
                item.r#type = INPUT_KEYBOARD;
                item.Anonymous.ki = KEYBDINPUT {
                    wVk: code,
                    dwFlags: if i == 0 { 0 } else { KEYEVENTF_KEYUP },
                    ..Default::default()
                };
            }
        } else {
            let mut p = POINT::default();
            if GetCursorPos(&mut p) == 0 {
                return false;
            }
            let (dx, dy) = match name {
                "mup" => (0, -1),
                "mdown" => (0, 1),
                "mleft" => (-1, 0),
                "mright" => (1, 0),
                "click" => (0, 0),
                _ => return false,
            };
            if name != "click" {
                let step = (GetSystemMetrics(SM_CXSCREEN) / 55).max(12);
                return SetCursorPos(
                    (p.x + dx * step).clamp(0, GetSystemMetrics(SM_CXSCREEN) - 1),
                    (p.y + dy * step).clamp(0, GetSystemMetrics(SM_CYSCREEN) - 1),
                ) != 0;
            }
            if GetAncestor(WindowFromPoint(p), GA_ROOT) != h {
                return false;
            }
            for (i, item) in events.iter_mut().enumerate() {
                item.r#type = INPUT_MOUSE;
                item.Anonymous.mi = MOUSEINPUT {
                    dwFlags: if i == 0 {
                        MOUSEEVENTF_LEFTDOWN
                    } else {
                        MOUSEEVENTF_LEFTUP
                    },
                    ..Default::default()
                };
            }
        }
        focused() == h && SendInput(2, events.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 2
    }
}
#[test]
fn only_navigation() {
    assert_eq!(key("ok"), Some(VK_RETURN));
    for k in ["cmd", "alt", "ctrl", "win", "enter", "a", "F4", ""] {
        assert!(key(k).is_none())
    }
}
