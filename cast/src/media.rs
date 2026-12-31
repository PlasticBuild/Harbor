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
    pub commands: mpsc::SyncSender<(String, Option<mpsc::Sender<bool>>)>,
    pub keys: mpsc::SyncSender<(u8, mpsc::Sender<String>)>,
    stop: Arc<AtomicBool>,
    sound: Option<thread::JoinHandle<()>>,
    pub audio_failed: Arc<AtomicBool>,
    browser: Option<thread::JoinHandle<()>>,
    pub frames: Arc<Mutex<Vec<u8>>>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.sound.take() {
            let _ = t.join();
        }
        let _ = self.commands.try_send(("stop".into(),None));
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
const QUIET: f32 = 0.000001;
struct TvVolume {
    volume: windows::Win32::Media::Audio::ISimpleAudioVolume,
    session: windows::Win32::Media::Audio::IAudioSessionControl,
    original: f32,
    since: Instant,
}
impl Drop for TvVolume {
    fn drop(&mut self) {
        unsafe {
            if self.volume.GetMasterVolume().ok() == Some(QUIET) {
                let _ = self.volume.SetMasterVolume(self.original, std::ptr::null());
            }
        }
    }
}
impl TvVolume {
    fn attach(ids: &[u32]) -> Option<Self> {
        use windows::{core::Interface, Win32::{Media::Audio::*, System::Com::*}};
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let endpoint = devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let manager: IAudioSessionManager2 = endpoint.Activate(CLSCTX_ALL, None).ok()?;
            let sessions = manager.GetSessionEnumerator().ok()?;
            for i in 0..sessions.GetCount().ok()? {
                let Ok(s) = sessions.GetSession(i) else { continue };
                if s.GetState().ok() == Some(windows::Win32::Media::Audio::AudioSessionStateExpired) {continue}
                let Ok(pid) = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()) else {continue};
                if !ids.contains(&pid) {continue}
                let volume = s.cast::<ISimpleAudioVolume>().ok()?;
                let original = volume.GetMasterVolume().ok()?;
                if original < QUIET || volume.GetMute().ok()?.as_bool() {continue}
                // Muting a Windows session also silences its process loopback.
                volume.SetMasterVolume(QUIET, std::ptr::null()).ok()?;
                return Some(Self { session: s, volume, original, since: Instant::now() });
            }
        }
        None
    }
    fn recover(&self, bytes: &mut [u8]) {
        if unsafe { self.volume.GetMasterVolume() }.ok() != Some(QUIET) {return}
        if self.since.elapsed() < Duration::from_millis(100) {
            bytes.fill(0);
            return;
        }
        let read = |s: &[u8]| f32::from_le_bytes(s.try_into().unwrap());
        if bytes.chunks_exact(4).any(|s| read(s).abs() > QUIET * 1.1) {return}
        for s in bytes.chunks_exact_mut(4) {
            let sample = (read(s) / QUIET).clamp(-1., 1.);
            s.copy_from_slice(&sample.to_le_bytes());
        }
    }
}
fn audio(
    pid: u32,
    processes: Arc<Mutex<Vec<u32>>>,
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
    let mut route: Option<TvVolume> = None;
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next {
            if route.as_ref().is_some_and(|r| unsafe {r.session.GetState()}.is_ok_and(|s| s != windows::Win32::Media::Audio::AudioSessionStateExpired)) {
                next = Instant::now() + Duration::from_secs(1);
            } else {
                route.take();
                route = TvVolume::attach(&processes.lock().unwrap().clone());
                next = Instant::now() + Duration::from_millis(120);
            }
        }
        let _ = event.wait_for_event(100);
        while input.get_next_packet_size()?.unwrap_or(0) > 0 {
            input.read_from_device_to_deque(&mut q)?;
            let mut bytes: Vec<_> = q.drain(..).collect();
            if let Some(mixer) = &route { mixer.recover(&mut bytes); }
            let _ = tx.try_send(bytes);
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
        while q.len() > 15360 {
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
            "-filter_threads",
            "2",
            "-f",
            "mjpeg",
            "-probesize",
            "32",
            "-analyzeduration",
            "1",
            "-threads",
            "1",
            "-framerate",
            "30",
            "-i",
            "pipe:0",
            "-avioflags",
            "direct",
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
            "30",
            "-g",
            "3",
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
            "-max_interleave_delta",
            "50000",
            "-flush_packets",
            "1",
            "-f",
            "hls",
            "-hls_time",
            "0.1",
            "-hls_list_size",
            "48",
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
    let processes = Arc::new(Mutex::new(vec![pid]));
    let ids = processes.clone();
    let audio_failed = Arc::new(AtomicBool::new(false));
    let failure = audio_failed.clone();
    let s = stop.clone();
    let sound = thread::spawn(move || {
        if let Err(e) = audio(pid, ids, s, tx) {
            failure.store(true, Ordering::Relaxed);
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
            tick += Duration::from_nanos(1_000_000_000 / 30);
            if tick.elapsed() > Duration::from_millis(200) {
                tick = Instant::now()
            }
            thread::sleep(tick.saturating_duration_since(Instant::now()));
        }
    });
    let (commands, rx) = mpsc::sync_channel(32);
    let f = frames.clone();
    let (keys, krx) = mpsc::sync_channel(1);
    let runner = thread::spawn(move || browser.drive(rx, krx, f, processes, test));
    Ok(Capture {
        child,
        job,
        sound: Some(sound),
        audio_failed,
        stop,
        commands,
        keys,
        browser: Some(runner),
        frames,
    })
}
