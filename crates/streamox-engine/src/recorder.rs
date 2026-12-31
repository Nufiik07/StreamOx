//! Independent Local Recording backend (`recordings/StreamOx_YYYY-MM-DD_HH-MM-SS.mkv`)
//! with optional automatic lossless remux to `.mp4` on stop.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_core::{AppConfig, CaptureBackend, EventBus};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct RecorderInner {
    running: AtomicBool,
    pid: AtomicU32,
    stop_notify: Notify,
    started_at: Mutex<Option<Instant>>,
    current_path: Mutex<Option<PathBuf>>,
    bus: EventBus,
}

#[derive(Clone)]
pub struct LocalRecorder {
    inner: Arc<RecorderInner>,
}

impl LocalRecorder {
    pub fn new(bus: EventBus) -> Self {
        Self {
            inner: Arc::new(RecorderInner {
                running: AtomicBool::new(false),
                pid: AtomicU32::new(0),
                stop_notify: Notify::new(),
                started_at: Mutex::new(None),
                current_path: Mutex::new(None),
                bus,
            }),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.inner.running.load(Ordering::SeqCst)
    }

    pub fn elapsed_secs(&self) -> u64 {
        self.inner
            .started_at
            .lock()
            .unwrap()
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0)
    }

    pub fn start(&self, config: &AppConfig) -> anyhow::Result<PathBuf> {
        let i = &self.inner;
        if i.running.swap(true, Ordering::SeqCst) {
            anyhow::bail!("Recording is already active");
        }
        let rec_dir = PathBuf::from("recordings");
        std::fs::create_dir_all(&rec_dir)?;
        let ts = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mkv_path = rec_dir.join(format!("StreamOx_{ts}.mkv"));
        *i.started_at.lock().unwrap() = Some(Instant::now());
        *i.current_path.lock().unwrap() = Some(mkv_path.clone());

        let (w, h) = config.resolution.dimensions();
        let fps = config.fps.clamp(24, 60);
        let bitrate = (config.bitrate_kbps.max(4000) as f32 * 1.4) as u32;
        let auto_remux = config.record_auto_remux_mp4;

        let mut args: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-y".into(),
        ];

        let audio_idx;
        match config.capture_backend {
            CaptureBackend::GdiGrab => {
                let target = match config.capture_window.trim() {
                    "" => "desktop".to_string(),
                    win => format!("title={win}"),
                };
                args.extend([
                    "-f".into(), "gdigrab".into(),
                    "-framerate".into(), fps.to_string(),
                    "-draw_mouse".into(), "1".into(),
                    "-i".into(), target,
                ]);
                audio_idx = 1;
            }
            CaptureBackend::DdaGrab => {
                audio_idx = 0;
            }
        }

        let active_audio = if config.mic_muted {
            None
        } else {
            config.audio_device.as_deref().map(str::trim).filter(|d| !d.is_empty())
        };
        match active_audio {
            Some(dev) => args.extend([
                "-thread_queue_size".into(), "512".into(),
                "-f".into(), "dshow".into(),
                "-i".into(), format!("audio={dev}"),
            ]),
            None => args.extend([
                "-f".into(), "lavfi".into(),
                "-i".into(), "anullsrc=channel_layout=stereo:sample_rate=44100".into(),
            ]),
        }

        match config.capture_backend {
            CaptureBackend::GdiGrab => {
                args.extend([
                    "-map".into(), "0:v:0".into(),
                    "-map".into(), format!("{audio_idx}:a:0"),
                    "-vf".into(), format!("scale={w}:{h}:flags=fast_bilinear,format=yuv420p"),
                ]);
            }
            CaptureBackend::DdaGrab => {
                args.extend([
                    "-filter_complex".into(),
                    format!(
                        "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:flags=fast_bilinear,format=yuv420p[vout]",
                        config.capture_monitor
                    ),
                    "-map".into(), "[vout]".into(),
                    "-map".into(), format!("{audio_idx}:a:0"),
                ]);
            }
        }

        args.extend([
            "-c:v".into(), config.encoder.ffmpeg_codec().into(),
            "-b:v".into(), format!("{bitrate}k"),
            "-g".into(), (fps * 2).to_string(),
            "-c:a".into(), "aac".into(),
            "-b:a".into(), format!("{}k", config.audio_bitrate_kbps.clamp(128, 320)),
            "-f".into(), "matroska".into(),
            mkv_path.to_string_lossy().to_string(),
        ]);

        let inner = i.clone();
        let out_mkv = mkv_path.clone();
        tokio::spawn(async move {
            let mut cmd = tokio::process::Command::new("ffmpeg");
            cmd.args(&args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    inner.bus.log(format!("ERROR: Local recording failed to start: {e}"));
                    inner.running.store(false, Ordering::SeqCst);
                    *inner.started_at.lock().unwrap() = None;
                    return;
                }
            };
            inner.pid.store(child.id().unwrap_or(0), Ordering::SeqCst);
            inner.bus.log(format!("Recording started -> {}", out_mkv.display()));
            inner.bus.hud_notice("Recording ON");
            let mut stdin = child.stdin.take();

            tokio::select! {
                _ = child.wait() => {}
                _ = inner.stop_notify.notified() => {
                    if let Some(si) = stdin.as_mut() {
                        let _ = si.write_all(b"q\n").await;
                        let _ = si.flush().await;
                    }
                    let _ = tokio::time::timeout(Duration::from_secs(4), child.wait()).await;
                    let _ = child.kill().await;
                }
            }
            inner.pid.store(0, Ordering::SeqCst);
            inner.running.store(false, Ordering::SeqCst);
            *inner.started_at.lock().unwrap() = None;

            if auto_remux && out_mkv.is_file() {
                let mp4_path = out_mkv.with_extension("mp4");
                let mut remux = tokio::process::Command::new("ffmpeg");
                remux
                    .args([
                        "-hide_banner", "-loglevel", "error", "-y",
                        "-i", &out_mkv.to_string_lossy(),
                        "-c", "copy", "-movflags", "+faststart",
                        &mp4_path.to_string_lossy(),
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                remux.creation_flags(CREATE_NO_WINDOW);
                if let Ok(st) = remux.status().await {
                    if st.success() {
                        inner.bus.log(format!("Auto-remuxed recording -> {}", mp4_path.display()));
                        inner.bus.system(format!("Recording saved & remuxed: {}", mp4_path.display()));
                        inner.bus.hud_notice("Recording saved (.mp4)");
                        return;
                    }
                }
            }
            inner.bus.system(format!("Recording saved: {}", out_mkv.display()));
            inner.bus.hud_notice("Recording saved (.mkv)");
        });

        Ok(mkv_path)
    }

    pub fn stop(&self) {
        self.inner.stop_notify.notify_one();
    }

    pub fn force_stop_sync(&self) {
        let pid = self.inner.pid.swap(0, Ordering::SeqCst);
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
        self.inner.running.store(false, Ordering::SeqCst);
        *self.inner.started_at.lock().unwrap() = None;
    }
}
