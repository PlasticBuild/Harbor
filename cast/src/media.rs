use crate::control::Browser;
use std::{
    collections::VecDeque,
    io::Write,
    os::windows::{
        io::{AsRawHandle, FromRawHandle},
        process::CommandExt,
    },
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{JobObjects::*, Pipes::*},
};

pub struct Capture {
    pub child: Child,
    job: HANDLE,
    pub commands: mpsc::SyncSender<String>,
    pub keys: mpsc::SyncSender<(u8, mpsc::Sender<String>)>,
    stop: Arc<AtomicBool>,
    browser: Option<thread::JoinHandle<()>>,
    pub frames: Arc<Mutex<Vec<u8>>>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.commands.try_send("stop".into());
        let _ = self.child.kill();
        let _ = self.child.wait();
        unsafe {
            CloseHandle(self.job);
        }
        if let Some(t) = self.browser.take() {
            let _ = t.join();
        }
    }
}
impl Capture {
    pub fn alive(&mut self) -> bool {
        self.child.try_wait().ok() == Some(None) && !self.browser.as_ref().unwrap().is_finished()
    }
}
fn audio(
    pid: u32,
    stop: Arc<AtomicBool>,
    tx: mpsc::SyncSender<Vec<u8>>,
) -> Result<(), Box<dyn std::error::Error>> {
    use wasapi::*;
    windows_core::init_mta()?;
    let fmt = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    let mut device = AudioClient::new_application_loopback_client(pid, true).join()?;
    device.initialize_client(
        &fmt,
        Direction::Capture,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        },
        None,
    )?;
    let event = device.set_get_eventhandle()?;
    let input = device.get_audiocaptureclient()?;
    device.start_stream()?;
    let mut q = VecDeque::new();
    while !stop.load(Ordering::Relaxed) {
        let _ = event.wait_for_event(100);
        while input.get_next_packet_size()?.unwrap_or(0) > 0 {
            input.read_from_device_to_deque(&mut q)?;
            let _ = tx.try_send(q.drain(..).collect());
        }
    }
    device.stop_stream()?;
    Ok(())
}
fn audio_pipe(name: &str) -> Result<std::fs::File, String> {
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            65536,
            0,
            std::ptr::null(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(std::fs::File::from_raw_handle(h))
    }
}
fn pump(mut pipe: std::fs::File, rx: mpsc::Receiver<Vec<u8>>, stop: Arc<AtomicBool>) {
    unsafe {
        if ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) == 0
            && GetLastError() != ERROR_PIPE_CONNECTED
        {
            return;
        }
    }
    let mut tick = Instant::now();
    let mut q = VecDeque::new();
    while !stop.load(Ordering::Relaxed) {
        tick += Duration::from_millis(20);
        for bytes in rx.try_iter() {
            q.extend(bytes)
        }
        while q.len() > 38400 {
            q.drain(..7680);
        }
        let mut data = [0u8; 7680];
        let n = q.len().min(data.len());
        for (out, b) in data.iter_mut().zip(q.drain(..n)) {
            *out = b;
        }
        if pipe.write_all(&data).is_err() {
            break;
        }
        thread::sleep(tick.saturating_duration_since(Instant::now()));
    }
}
pub fn start(exe: &Path, dir: &Path, mut browser: Browser, test: bool) -> Result<Capture, String> {
    if test {
        browser.check()?;
    }
    let pid = browser.pid();
    let name = format!(r"\\.\pipe\HarborAudio-{}", crate::secret());
    let pipe = audio_pipe(&name)?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "mjpeg",
            "-probesize",
            "32",
            "-analyzeduration",
            "1",
            "-framerate",
            "20",
            "-i",
            "pipe:0",
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-probesize",
            "32",
            "-analyzeduration",
            "1",
            "-i",
            &name,
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-profile:v",
            "main",
            "-pix_fmt",
            "yuv420p",
            "-r",
            "20",
            "-g",
            "20",
            "-sc_threshold",
            "0",
            "-b:v",
            "3400k",
            "-maxrate",
            "4800k",
            "-bufsize",
            "6800k",
            "-c:a",
            "aac",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-b:a",
            "128k",
            "-f",
            "hls",
            "-hls_time",
            "1",
            "-hls_list_size",
            "9",
            "-hls_delete_threshold",
            "4",
            "-hls_flags",
            "delete_segments+independent_segments+temp_file",
            "-hls_segment_filename",
            "part%d.ts",
            "live.m3u8",
        ]);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let job = unsafe {
        let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if j.is_null()
            || SetInformationJobObject(
                j,
                JobObjectExtendedLimitInformation,
                &info as *const _ as _,
                std::mem::size_of_val(&info) as u32,
            ) == 0
            || AssignProcessToJobObject(j, child.as_raw_handle()) == 0
        {
            let _ = child.kill();
            let _ = child.wait();
            if !j.is_null() {
                CloseHandle(j);
            }
            return Err("Could not set automatic capture shutdown".into());
        }
        j
    };

    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::sync_channel(20);
    let s = stop.clone();
    thread::spawn(move || {
        if let Err(e) = audio(pid, s, tx) {
            eprintln!("Application audio unavailable. Continuing silently. {e}")
        }
    });
    let s = stop.clone();
    thread::spawn(move || pump(pipe, rx, s));
    let frames = Arc::new(Mutex::new(Vec::<u8>::new()));
    let f = frames.clone();
    let mut input = child.stdin.take().unwrap();
    let s = stop.clone();
    thread::spawn(move || {
        let mut tick = Instant::now();
        while !s.load(Ordering::Relaxed) {
            let frame = f.lock().unwrap().clone();
            if !frame.is_empty() && input.write_all(&frame).is_err() {
                break;
            }
            tick += Duration::from_millis(50);
            if tick.elapsed() > Duration::from_millis(200) {
                tick = Instant::now()
            }
            thread::sleep(tick.saturating_duration_since(Instant::now()));
        }
    });
    let (commands, rx) = mpsc::sync_channel(32);
    let f = frames.clone();
    let (keys, krx) = mpsc::sync_channel(1);
    let runner = thread::spawn(move || browser.drive(rx, krx, f, test));
    Ok(Capture {
        child,
        job,
        stop,
        commands,
        keys,
        browser: Some(runner),
        frames,
    })
}
