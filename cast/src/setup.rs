use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
const FFMPEG: (&str, &str) = (
    "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip",
    "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
);
const BRAVE:(&str,&str)=("https://github.com/brave/brave-browser/releases/download/v1.101.68/brave-v1.101.68-win32-x64.zip","3b0d195a71f5264e5bd22195adc22cd7d97ec1189b217d6e9c1a7b1dab6db891");
pub(crate) fn unpack(
    root: &Path,
    spec: (&str, &str),
    ffmpeg: bool,
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let system =
        PathBuf::from(env::var_os("SystemRoot").ok_or("Windows folder missing")?).join("System32");
    let temp = tempfile::tempdir_in(root)?;
    let zip = temp.path().join("component.zip");
    if !Command::new(system.join("curl.exe"))
        .creation_flags(0x08000000)
        .args([
            "--disable",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fsSL",
            "--retry",
            "2",
            "--max-time",
            "900",
            "--output",
        ])
        .arg(&zip)
        .arg(spec.0)
        .status()?
        .success()
    {
        return Err("Download failed. Check the internet connection and retry.".into());
    }
    let mut hash = Sha256::new();
    let mut archive = fs::File::open(&zip)?;
    let mut bytes = [0; 65536];
    loop {
        let n = archive.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    if format!("{:x}", hash.finalize()) != spec.1 {
        return Err("Download failed SHA-256 verification".into());
    }
    let extracted = temp.path().join("files");
    fs::create_dir(&extracted)?;
    let mut tar = Command::new(system.join("tar.exe"));
    tar.creation_flags(0x08000000)
        .current_dir(&extracted)
        .arg("-xf")
        .arg(&zip);
    let ff = "ffmpeg-9.1-essentials_build/bin/ffmpeg.exe";
    if ffmpeg {
        tar.arg(ff);
    }
    if !tar.status()?.success() {
        return Err("Could not unpack TV component".into());
    }
    Ok(temp)
}
fn install(root:&Path,spec:(&str,&str),browser:bool)->Result<(), Box<dyn std::error::Error>> {
    let temp=unpack(root,spec,!browser)?;
    let extracted=temp.path().join("files");
    if browser {
        if !extracted.join("brave.exe").is_file() {
            return Err("Unexpected browser package".into());
        }
        fs::rename(extracted, root.join("Brave-1.101.68"))?;
    } else {
        fs::rename(extracted.join("ffmpeg-9.1-essentials_build/bin/ffmpeg.exe"), root.join("ffmpeg-9.1.exe"))?
    }
    Ok(())
}
pub fn prepare(root: &Path, report: &impl Fn(String)) -> Result<PathBuf, String> {
    let ff = root.join("ffmpeg-9.1.exe");
    if !ff.is_file() {
        report("Setting up FFmpeg (119 MB)…".into());
        install(root, FFMPEG, false).map_err(|e| e.to_string())?
    }
    prepare_browser(root, report)?;
    Ok(ff)
}
pub fn prepare_browser(root: &Path, report: &impl Fn(String)) -> Result<(), String> {
    if crate::control::brave(root).is_err() {
        report("Preparing Harbor TV (264 MB)…".into());
        install(root, BRAVE, true).map_err(|e| e.to_string())?
    }
    Ok(())
}
