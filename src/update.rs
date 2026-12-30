use std::{
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::Mutex,
    thread,
};
const VERSION: &str = env!("CARGO_PKG_VERSION");
static STATUS: Mutex<String> = Mutex::new(String::new());
fn run() -> std::io::Result<String> {
    let path = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(path)
        .creation_flags(0x08000000)
        .env("HARBOR_PUBLIC", include_str!("release-public.xml"))
        .env("HARBOR_CURRENT", VERSION)
        .env("HARBOR_PROGRAM", std::env::current_exe()?)
        .env("HARBOR_PID", std::process::id().to_string())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("update.ps1"),
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
    let line = line.trim();
    if let Some(next) = line.strip_prefix("ready ") {
        return Ok(format!("Verified v{next}. Installs when Harbor exits."));
    }
    let _ = child.wait();
    Ok(match line {
        "current" => "Up to date.",
        "normal" => "Update available. Open Harbor without administrator privileges to install.",
        _ => "Could not verify an update. Try again later.",
    }
    .into())
}
pub fn check() {
    let mut status = STATUS.lock().unwrap();
    if status.starts_with("Verified") || status.starts_with("Checking") {
        return;
    }
    *status = "Checking GitHub releases...".into();
    thread::spawn(|| {
        let result = run().unwrap_or_else(|_| "Update service unavailable.".into());
        *STATUS.lock().unwrap() = result;
    });
}
pub fn status() -> String {
    format!("Harbor {VERSION}  •  {}", STATUS.lock().unwrap())
}
