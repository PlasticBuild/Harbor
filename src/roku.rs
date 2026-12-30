pub fn busy() -> bool {
    BUSY.load(Relaxed)
}
use super::*;
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
static BUSY: AtomicBool = AtomicBool::new(false);
static AUTH_FAILED: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<String> = Mutex::new(String::new());
pub fn saved() -> bool {
    root().join("roku-install.json").is_file()
}
pub fn info() -> String {
    let state = if BUSY.load(Relaxed) {
        "Installer running"
    } else if !saved() {
        "Automatic Roku updates off"
    } else if AUTH_FAILED.load(Relaxed) {
        "Updates paused. Re-enter your developer password via Find Roku."
    } else {
        "Automatic Roku updates on"
    };
    format!("\n\n{state}\n{}", LAST.lock().unwrap())
}
pub unsafe fn forget(h: HWND) {
    if MessageBoxW(
        h,
        w!("Remove this PC’s saved Roku developer password and stop automatic channel updates?"),
        w!("Harbor"),
        MB_OKCANCEL,
    ) == IDOK
    {
        if let Err(e) = fs::remove_file(root().join("roku-install.json")) {
            MessageBoxW(h, wide(&e.to_string()).as_ptr(), w!("Roku TV"), MB_OK);
        }
        LAST.lock().unwrap().clear();
    }
}
fn installer(ip: std::net::Ipv4Addr, sha: String, manual: bool) -> Option<String> {
    let shell = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut cmd = Command::new(shell);
    #[cfg(test)]
    let tmp = std::env::temp_dir().join(format!("harbor-fixture-{}", std::process::id()));
    #[cfg(test)]
    if tmp.exists() {
        return None;
    } else {
        cmd.env("LOCALAPPDATA", tmp);
    }
    let output = cmd
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-STA", "-Command", include_str!("roku.ps1")])
        .env("HARBOR_LAN", ip.to_string())
        .env("HARBOR_ARCHIVE_SHA", sha)
        .env("HARBOR_CHANNEL", harbor_cast::CHANNEL)
        .env("HARBOR_WINDOWS", env!("CARGO_PKG_VERSION"))
        .env("HARBOR_INSTALL", if manual { "manual" } else { "auto" })
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
pub unsafe fn launch(h: HWND, manual: bool) {
    if !manual && (!saved() || AUTH_FAILED.load(Relaxed)) {
        return;
    }
    let Some((ip, sha)) = harbor_cast::package() else {
        if manual {
            details(h)
        }
        return;
    };
    if BUSY.swap(true, Relaxed) {
        if manual {
            details(h)
        }
        return;
    }
    let window = h as usize;
    thread::spawn(move || {
        let result = installer(ip, sha, manual);
        let message = match result.as_deref() {
            Some("installed") => {
                AUTH_FAILED.store(false, Relaxed);
                "Harbor Cast installation verified on Roku."
            }
            Some("auth") => {
                AUTH_FAILED.store(true, Relaxed);
                "Roku rejected the developer password."
            }
            Some("verified") => "Harbor updated and verified.",
            Some("skipped") => "No eligible Harbor upgrade.",
            Some("busy") => "Roku busy. Update deferred.",
            Some("cancelled" | "disabled") => "",
            Some("unavailable") => "Roku unavailable or update could not be confirmed.",
            _ => "Installer unavailable. Use Open Roku ZIP folder for manual setup.",
        };
        *LAST.lock().unwrap() = message.into();
        BUSY.store(false, Relaxed);
        if manual && running() && result.as_deref() == Some("installed") {
            PostMessageW(window as HWND, READY_MSG, 0, 0);
        }
    });
}
#[cfg(test)]
#[test]
fn embedded_worker_starts() {
    assert_eq!(
        installer(std::net::Ipv4Addr::LOCALHOST, String::new(), false).as_deref(),
        Some("disabled")
    );
}
