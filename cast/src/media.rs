use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    io::Write,
    os::windows::io::AsRawHandle,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, System::JobObjects::*, UI::WindowsAndMessaging::*};

pub struct Capture {
    pub child: Child,
    job: HANDLE,
    _audio: Option<cpal::Stream>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        unsafe {
            CloseHandle(self.job);
        }
    }
}
fn audio() -> Option<(cpal::Stream, u32, u16, mpsc::Receiver<Vec<f32>>)> {
    let device = cpal::default_host().default_output_device()?;
    let cfg = device.default_output_config().ok()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 || cfg.channels() > 8 {
        return None;
    }
    let (send, rx) = mpsc::sync_channel(14);
    let stream = device
        .build_input_stream(
            &cfg.config(),
            move |samples: &[f32], _| {
                let _ = send.try_send(samples.to_vec());
            },
            |_| eprintln!("Windows audio interrupted"),
            None,
        )
        .ok()?;
    stream.play().ok()?;
    Some((stream, cfg.sample_rate().0, cfg.channels(), rx))
}
pub fn start(exe: &Path, dir: &Path, demo: bool) -> Result<Capture, String> {
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"]);
    if demo {
        cmd.args([
            "-re",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1280x720:rate=30",
            "-re",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
        ]);
    } else {
        let size = unsafe {
            format!(
                "{}x{}",
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN)
            )
        };
        cmd.args([
            "-thread_queue_size",
            "8",
            "-f",
            "gdigrab",
            "-framerate",
            "30",
            "-offset_x",
            "0",
            "-offset_y",
            "0",
            "-video_size",
            &size,
            "-i",
            "desktop",
        ]);
    }
    let sound = if demo { None } else { audio() };
    if let Some((_, rate, ch, _)) = &sound {
        cmd.args([
            "-thread_queue_size",
            "32",
            "-f",
            "f32le",
            "-ar",
            &rate.to_string(),
            "-ac",
            &ch.to_string(),
            "-i",
            "pipe:0",
        ])
        .stdin(Stdio::piped());
    } else if !demo {
        eprintln!("Loopback unavailable. Streaming video only.");
        cmd.args(["-re", "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
    }
    cmd.args(["-map","0:v","-map","1:a","-vf","scale=1280:720:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=1280:720:(ow-iw)/2:(oh-ih)/2,setsar=1","-c:v","libx264","-preset","ultrafast","-tune","zerolatency","-profile:v","main","-pix_fmt","yuv420p","-r","30","-g","30","-sc_threshold","0","-b:v","3400k","-maxrate","4800k","-bufsize","6800k","-c:a","aac","-ac","2","-ar","48000","-b:a","128k","-f","hls","-hls_time","1","-hls_list_size","9","-hls_delete_threshold","4","-hls_flags","delete_segments+independent_segments+temp_file","-hls_segment_filename","part%d.ts","live.m3u8",
 "-map","0:v","-an","-vf","fps=4,scale=960:540:force_original_aspect_ratio=decrease,pad=960:540:(ow-iw)/2:(oh-ih)/2","-c:v","mjpeg","-q:v","5","-threads","1","-f","image2","-update","1","-atomic_writing","1","preview.jpg"]);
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
    let stream = sound.map(|(stream, rate, ch, rx)| {
        let mut input = child.stdin.take().unwrap();
        thread::spawn(move || {
            let mut queue = std::collections::VecDeque::new();
            let count = (rate / 50) as usize * ch as usize;
            let mut tick = Instant::now();
            loop {
                tick += Duration::from_millis(20);
                thread::sleep(tick.saturating_duration_since(Instant::now()));
                for samples in rx.try_iter() {
                    queue.extend(samples)
                }
                while queue.len() > count * 5 {
                    queue.drain(..count);
                }
                let mut bytes = Vec::with_capacity(count * 4);
                for _ in 0..count {
                    bytes.extend_from_slice(&queue.pop_front().unwrap_or(0.0).to_le_bytes())
                }
                if input.write_all(&bytes).is_err() {
                    break;
                }
            }
        });
        stream
    });
    Ok(Capture {
        child,
        job,
        _audio: stream,
    })
}
