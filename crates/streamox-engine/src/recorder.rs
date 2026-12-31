//! Independent Local Recording backend (`recordings/StreamOx_YYYY-MM-DD_HH-MM-SS.mkv`)
//! with real WASAPI mixed audio via Windows Named Pipes (Live Track 1 + optional VOD Track 2),
//! optional scene overlay PNG compositing, live FFmpeg stderr diagnostics, and optional
//! automatic lossless remux to `.mp4` on stop.

use crate::wasapi_audio::{spawn_named_pipe_audio_feeder, AudioPipeFeederHandle, RealAudioEngine};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_core::{AppConfig, CaptureBackend, EventBus};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Notify;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Builds the FFmpeg recording argument list with optional real WASAPI Named Pipe audio
/// (Live Track 1 + optional VOD Track 2) and optional scene overlay compositing.
pub fn build_recorder_args(
    config: &AppConfig,
    mkv_path: &Path,
    overlay_png: Option<&Path>,
    live_audio_pipe: Option<&str>,
    vod_audio_pipe: Option<&str>,
) -> Vec<String> {
    let (w, h) = config.resolution.dimensions();
    let fps = config.fps.clamp(24, 60);
    let bitrate = (config.bitrate_kbps.max(4000) as f32 * 1.4) as u32;

    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "warning".into(),
        "-y".into(),
    ];

    let mut next_idx: usize = 0;
    let gdi_video_idx = match config.capture_backend {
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
            let i = next_idx;
            next_idx += 1;
            Some(i)
        }
        CaptureBackend::DdaGrab => None,
    };

    // Audio Track 1 (Live Mix via real WASAPI Named Pipe when available)
    let mut audio_out_rate = "44100";
    if let Some(pipe) = live_audio_pipe.filter(|s| !s.trim().is_empty()) {
        args.extend([
            "-thread_queue_size".into(), "1024".into(),
            "-f".into(), "s16le".into(),
            "-ar".into(), "48000".into(),
            "-ac".into(), "2".into(),
            "-i".into(), pipe.to_string(),
        ]);
        audio_out_rate = "48000";
    } else {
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
    }
    let live_audio_idx = next_idx;
    next_idx += 1;

    // Optional Audio Track 2 (VOD-Safe Mix excluding non-VOD channels like Spotify)
    let vod_audio_idx = if let Some(vpipe) = vod_audio_pipe.filter(|s| !s.trim().is_empty()) {
        args.extend([
            "-thread_queue_size".into(), "1024".into(),
            "-f".into(), "s16le".into(),
            "-ar".into(), "48000".into(),
            "-ac".into(), "2".into(),
            "-i".into(), vpipe.to_string(),
        ]);
        let i = next_idx;
        next_idx += 1;
        Some(i)
    } else {
        None
    };

    // Optional composited StreamOx overlay layer PNG input
    let ov_idx = if config.composite_overlays_into_stream {
        if let Some(ov_path) = overlay_png {
            args.extend([
                "-loop".into(), "1".into(),
                "-framerate".into(), "4".into(),
                "-i".into(), ov_path.to_string_lossy().to_string(),
            ]);
            Some(next_idx)
        } else {
            None
        }
    } else {
        None
    };

    match (config.capture_backend, ov_idx) {
        (CaptureBackend::GdiGrab, Some(oi)) => {
            let vi = gdi_video_idx.unwrap_or(0);
            args.extend([
                "-filter_complex".into(),
                format!(
                    "[{vi}:v]scale={w}:{h}:flags=fast_bilinear[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]"
                ),
                "-map".into(), "[vout]".into(),
                "-map".into(), format!("{live_audio_idx}:a:0"),
            ]);
        }
        (CaptureBackend::DdaGrab, Some(oi)) => {
            args.extend([
                "-filter_complex".into(),
                format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:flags=fast_bilinear[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]",
                    config.capture_monitor
                ),
                "-map".into(), "[vout]".into(),
                "-map".into(), format!("{live_audio_idx}:a:0"),
            ]);
        }
        (CaptureBackend::GdiGrab, None) => {
            let vi = gdi_video_idx.unwrap_or(0);
            args.extend([
                "-map".into(), format!("{vi}:v:0"),
                "-map".into(), format!("{live_audio_idx}:a:0"),
                "-vf".into(), format!("scale={w}:{h}:flags=fast_bilinear,format=yuv420p"),
            ]);
        }
        (CaptureBackend::DdaGrab, None) => {
            args.extend([
                "-filter_complex".into(),
                format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:flags=fast_bilinear,format=yuv420p[vout]",
                    config.capture_monitor
                ),
                "-map".into(), "[vout]".into(),
                "-map".into(), format!("{live_audio_idx}:a:0"),
            ]);
        }
    }

    if let Some(vi) = vod_audio_idx {
        args.extend([
            "-map".into(), format!("{vi}:a:0"),
            "-metadata:s:a:0".into(), "title=LiveMix".into(),
            "-metadata:s:a:1".into(), "title=VodSafeMix".into(),
        ]);
    }

    args.extend([
        "-c:v".into(), config.encoder.ffmpeg_codec().into(),
        "-b:v".into(), format!("{bitrate}k"),
        "-g".into(), (fps * 2).to_string(),
        "-c:a".into(), "aac".into(),
        "-b:a".into(), format!("{}k", config.audio_bitrate_kbps.clamp(128, 320)),
        "-ar".into(), audio_out_rate.into(),
        "-ac".into(), "2".into(),
        "-f".into(), "matroska".into(),
        mkv_path.to_string_lossy().to_string(),
    ]);

    args
}

struct RecorderInner {
    running: AtomicBool,
    pid: AtomicU32,
    stop_notify: Notify,
    started_at: Mutex<Option<Instant>>,
    current_path: Mutex<Option<PathBuf>>,
    bus: EventBus,
    audio_engine: Option<RealAudioEngine>,
}

#[derive(Clone)]
pub struct LocalRecorder {
    inner: Arc<RecorderInner>,
}

impl LocalRecorder {
    pub fn new(bus: EventBus) -> Self {
        Self::create(bus, None)
    }

    /// Creates a LocalRecorder wired directly to the real Windows WASAPI [`RealAudioEngine`].
    pub fn with_audio_engine(bus: EventBus, audio_engine: RealAudioEngine) -> Self {
        Self::create(bus, Some(audio_engine))
    }

    fn create(bus: EventBus, audio_engine: Option<RealAudioEngine>) -> Self {
        Self {
            inner: Arc::new(RecorderInner {
                running: AtomicBool::new(false),
                pid: AtomicU32::new(0),
                stop_notify: Notify::new(),
                started_at: Mutex::new(None),
                current_path: Mutex::new(None),
                bus,
                audio_engine,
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

        let auto_remux = config.record_auto_remux_mp4;
        let cfg_owned = config.clone();
        let inner = i.clone();
        let out_mkv = mkv_path.clone();

        tokio::spawn(async move {
            // Spawn real WASAPI Named Pipe audio feeders (Live Track 1 + optional VOD Track 2)
            let mut _live_feeder: Option<AudioPipeFeederHandle> = None;
            let mut _vod_feeder: Option<AudioPipeFeederHandle> = None;
            if let Some(eng) = &inner.audio_engine {
                match spawn_named_pipe_audio_feeder(eng, "rec_live", false) {
                    Ok(h) => _live_feeder = Some(h),
                    Err(e) => inner.bus.log(format!("Audio pipe warning (rec live): {e}")),
                }
                if cfg_owned.vod_track_enabled {
                    match spawn_named_pipe_audio_feeder(eng, "rec_vod", true) {
                        Ok(h) => _vod_feeder = Some(h),
                        Err(e) => inner.bus.log(format!("Audio pipe warning (rec vod): {e}")),
                    }
                }
            }

            let default_ov = PathBuf::from("overlay_compositor.png");
            let ov_ref = if cfg_owned.composite_overlays_into_stream && default_ov.exists() {
                Some(default_ov.as_path())
            } else {
                None
            };
            let args = build_recorder_args(
                &cfg_owned,
                &out_mkv,
                ov_ref,
                _live_feeder.as_ref().map(|h| h.pipe_path.as_str()),
                _vod_feeder.as_ref().map(|h| h.pipe_path.as_str()),
            );

            inner.bus.log(format!(
                "Recording FFmpeg cmd: {}",
                crate::ffmpeg::redact_ffmpeg_args(&args, &cfg_owned)
            ));

            let mut cmd = tokio::process::Command::new("ffmpeg");
            cmd.args(&args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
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

            // Stream FFmpeg recording stderr into EventBus logs so audio/video issues are immediately visible
            if let Some(stderr) = child.stderr.take() {
                let bus_err = inner.bus.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let l = line.trim();
                        if !l.is_empty() {
                            bus_err.log(format!("rec-ffmpeg: {l}"));
                        }
                    }
                });
            }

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
            drop(_live_feeder);
            drop(_vod_feeder);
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
                        "-map", "0:v:0",
                        "-map", "0:a",
                        "-c", "copy", "-movflags", "+faststart",
                        &mp4_path.to_string_lossy(),
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                remux.creation_flags(CREATE_NO_WINDOW);
                if let Ok(out) = remux.output().await {
                    if out.status.success() {
                        inner.bus.log(format!("Auto-remuxed recording -> {}", mp4_path.display()));
                        inner.bus.system(format!("Recording saved & remuxed: {}", mp4_path.display()));
                        inner.bus.hud_notice("Recording saved (.mp4)");
                        return;
                    } else {
                        let err = String::from_utf8_lossy(&out.stderr);
                        if !err.trim().is_empty() {
                            inner.bus.log(format!("Remux warning: {}", err.trim()));
                        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_args_include_real_named_pipes_and_vod_track() {
        let cfg = AppConfig::default();
        let args = build_recorder_args(
            &cfg,
            Path::new("recordings/test.mkv"),
            None,
            Some(r"\\.\pipe\streamox_audio_rec_live_1"),
            Some(r"\\.\pipe\streamox_audio_rec_vod_2"),
        );
        let joined = args.join(" ");
        assert!(joined.contains(r"-f s16le -ar 48000 -ac 2 -i \\.\pipe\streamox_audio_rec_live_1"));
        assert!(joined.contains(r"-f s16le -ar 48000 -ac 2 -i \\.\pipe\streamox_audio_rec_vod_2"));
        assert!(joined.contains("-map 1:a:0"));
        assert!(joined.contains("-map 2:a:0"));
        assert!(joined.contains("title=LiveMix"));
        assert!(joined.contains("title=VodSafeMix"));
    }
}
