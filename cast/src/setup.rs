use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read},
    path::PathBuf,
    process::Command,
};
const URL: &str =
    "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip";
const SHA: &str = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd";
pub fn encoder() -> Result<PathBuf, String> {
    let exe = env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("ffmpeg.exe");
    if exe.is_file() {
        return Ok(exe);
    }
    println!("Harbor Cast needs FFmpeg. Download Gyan's Windows essentials build (119 MB)?\n{URL}\nThe ZIP is checked against a pinned SHA-256. Only ffmpeg.exe is installed beside this app.\nType Y and press Enter to download. You can also provide ffmpeg.exe yourself.");
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if !line.trim().eq_ignore_ascii_case("y") {
        return Err("No download requested".into());
    }
    let system = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows folder not found")?)
        .join("System32");
    let tmp = tempfile::tempdir_in(exe.parent().unwrap())
        .map_err(|_| "Extract the Windows ZIP into a writable folder first")?;
    let zip = tmp.path().join("encoder.zip");
    if !Command::new(system.join("curl.exe"))
        .args([
            "--disable",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fL",
            "--max-time",
            "600",
            "--output",
        ])
        .arg(&zip)
        .arg(URL)
        .status()
        .map_err(|e| e.to_string())?
        .success()
    {
        return Err("FFmpeg download failed".into());
    }
    let mut hash = Sha256::new();
    let mut archive = fs::File::open(&zip).map_err(|e| e.to_string())?;
    let mut bytes = [0; 65536];
    loop {
        let n = archive.read(&mut bytes).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    if format!("{:x}", hash.finalize()) != SHA {
        return Err("Download hash mismatch. Nothing installed.".into());
    }
    if !Command::new(system.join("tar.exe"))
        .current_dir(tmp.path())
        .args([
            "-xf",
            "encoder.zip",
            "ffmpeg-9.1-essentials_build/bin/ffmpeg.exe",
        ])
        .status()
        .map_err(|e| e.to_string())?
        .success()
    {
        return Err("Archive extraction failed".into());
    }
    fs::hard_link(
        tmp.path()
            .join("ffmpeg-9.1-essentials_build/bin/ffmpeg.exe"),
        &exe,
    )
    .map_err(|e| format!("Could not install FFmpeg on this drive. Use an NTFS folder. {e}"))?;
    Ok(exe)
}
