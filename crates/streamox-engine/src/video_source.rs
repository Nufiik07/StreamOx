//! Lightweight background FFmpeg Video/Media layer decoder for `VideoWidget`.
//! Supports `.mp4`, `.webm`, `.mov`, `.gif`, loop ON/OFF, playback speed (`0.5x..2.0x`),
//! start/end trim seconds, and single-slot bounded RGBA output (zero RAM leaks!).

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncReadExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const VIDEO_LAYER_W: u32 = 640;
pub const VIDEO_LAYER_H: u32 = 360;

#[derive(Debug, Clone, PartialEq)]
pub struct VideoDecodeSpec {
    pub path: String,
    pub loop_video: bool,
    pub speed: f32,
    pub trim_start_secs: f32,
    pub trim_end_secs: f32,
}

#[derive(Debug, Clone)]
pub struct VideoLayerFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

/// Builds deterministic FFmpeg decode arguments honoring loop, start/end trim, and playback speed.
pub fn build_video_decode_args(spec: &VideoDecodeSpec) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-re".into(),
    ];
    if spec.loop_video {
        args.push("-stream_loop".into());
        args.push("-1".into());
    }
    if spec.trim_start_secs > 0.01 {
        args.push("-ss".into());
        args.push(format!("{:.2}", spec.trim_start_secs));
    }
    if spec.trim_end_secs > spec.trim_start_secs + 0.1 {
        args.push("-to".into());
        args.push(format!("{:.2}", spec.trim_end_secs));
    }
    args.push("-i".into());
    args.push(spec.path.clone());

    let spd = spec.speed.clamp(0.5, 2.0);
    let pts = 1.0 / spd;
    let vf = format!(
        "setpts={pts:.3}*PTS,fps=24,scale={VIDEO_LAYER_W}:{VIDEO_LAYER_H}:flags=fast_bilinear"
    );
    args.extend([
        "-an".into(),
        "-vf".into(),
        vf,
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "pipe:1".into(),
    ]);
    args
}

#[derive(Clone)]
pub struct VideoSourcePlayer {
    active_spec: Arc<Mutex<Option<VideoDecodeSpec>>>,
    running: Arc<AtomicBool>,
    pid: Arc<AtomicU32>,
    latest: Arc<Mutex<Option<VideoLayerFrame>>>,
    recycle: Arc<Mutex<Option<Vec<u8>>>>,
    seq: Arc<AtomicU64>,
}

impl VideoSourcePlayer {
    pub fn new() -> Self {
        Self {
            active_spec: Arc::new(Mutex::new(None)),
            running: Arc::new(AtomicBool::new(false)),
            pid: Arc::new(AtomicU32::new(0)),
            latest: Arc::new(Mutex::new(None)),
            recycle: Arc::new(Mutex::new(None)),
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn latest_frame(&self) -> Option<VideoLayerFrame> {
        self.latest.lock().unwrap().clone()
    }

    /// Takes the latest decoded frame with ZERO cloning (return its `rgba` via `recycle_buffer`).
    pub fn take_latest_frame(&self) -> Option<VideoLayerFrame> {
        self.latest.lock().unwrap().take()
    }

    pub fn recycle_buffer(&self, buf: Vec<u8>) {
        if self.running.load(Ordering::Relaxed)
            && buf.capacity() >= (VIDEO_LAYER_W * VIDEO_LAYER_H * 4) as usize
        {
            *self.recycle.lock().unwrap() = Some(buf);
        }
    }

    pub fn is_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        *self.active_spec.lock().unwrap() = None;
        *self.latest.lock().unwrap() = None;
        *self.recycle.lock().unwrap() = None;
        let pid = self.pid.swap(0, Ordering::SeqCst);
        if pid != 0 {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }

    pub fn ensure_playing(&self, spec: &VideoDecodeSpec) {
        if spec.path.trim().is_empty() || !std::path::Path::new(&spec.path).exists() {
            if self.is_active() {
                self.stop();
            }
            return;
        }
        {
            let cur = self.active_spec.lock().unwrap();
            if cur.as_ref() == Some(spec) && self.running.load(Ordering::SeqCst) {
                return;
            }
        }
        self.stop();
        *self.active_spec.lock().unwrap() = Some(spec.clone());
        self.running.store(true, Ordering::SeqCst);

        let target_spec = spec.clone();
        let active_spec = self.active_spec.clone();
        let running = self.running.clone();
        let pid_slot = self.pid.clone();
        let latest = self.latest.clone();
        let recycle = self.recycle.clone();
        let seq = self.seq.clone();

        tokio::spawn(async move {
            const FRAME_BYTES: usize = (VIDEO_LAYER_W as usize) * (VIDEO_LAYER_H as usize) * 4;
            let args = build_video_decode_args(&target_spec);
            let mut cmd = tokio::process::Command::new("ffmpeg");
            cmd.args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let Ok(mut child) = cmd.spawn() else {
                running.store(false, Ordering::SeqCst);
                return;
            };
            pid_slot.store(child.id().unwrap_or(0), Ordering::SeqCst);
            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill().await;
                let _ = child.wait().await;
                pid_slot.store(0, Ordering::SeqCst);
                running.store(false, Ordering::SeqCst);
                return;
            };
            while running.load(Ordering::SeqCst)
                && active_spec.lock().unwrap().as_ref() == Some(&target_spec)
            {
                let mut buf = recycle.lock().unwrap().take().unwrap_or_else(|| vec![0u8; FRAME_BYTES]);
                if buf.len() != FRAME_BYTES {
                    buf.resize(FRAME_BYTES, 0);
                }
                match stdout.read_exact(&mut buf).await {
                    Ok(_) => {
                        let s = seq.fetch_add(1, Ordering::SeqCst) + 1;
                        let old = latest.lock().unwrap().replace(VideoLayerFrame {
                            width: VIDEO_LAYER_W,
                            height: VIDEO_LAYER_H,
                            rgba: buf,
                            seq: s,
                        });
                        if let Some(prev) = old {
                            *recycle.lock().unwrap() = Some(prev.rgba);
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
            pid_slot.store(0, Ordering::SeqCst);
        });
    }
}

impl Drop for VideoSourcePlayer {
    fn drop(&mut self) {
        if Arc::strong_count(&self.running) == 1 {
            self.stop();
        }
    }
}

impl Default for VideoSourcePlayer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_decode_args_include_loop_trim_and_speed() {
        let spec = VideoDecodeSpec {
            path: "meme_greenscreen.mp4".into(),
            loop_video: true,
            speed: 2.0,
            trim_start_secs: 1.5,
            trim_end_secs: 8.25,
        };
        let args = build_video_decode_args(&spec);
        assert!(args.windows(2).any(|w| w == ["-stream_loop", "-1"]));
        assert!(args.windows(2).any(|w| w == ["-ss", "1.50"]));
        assert!(args.windows(2).any(|w| w == ["-to", "8.25"]));
        let vf = args.iter().find(|s| s.contains("setpts=")).unwrap();
        assert!(vf.contains("setpts=0.500*PTS"));
    }
}
