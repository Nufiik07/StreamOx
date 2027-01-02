//! Independent Local Recording backend (`recordings/StreamOx_YYYY-MM-DD_HH-MM-SS.mkv`)
//! with real WASAPI mixed audio via Windows Named Pipes (Live Track 1 + optional VOD Track 2),
//! optional scene overlay PNG compositing, live FFmpeg stderr diagnostics, and optional
//! automatic lossless remux to `.mp4` on stop.

use crate::monitors::{gdigrab_desktop_args, list_monitors, resolve_monitor, MonitorInfo};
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

/// Resolves the default user recordings folder (`%USERPROFILE%\Videos\StreamOx` on Windows,
/// falling back cleanly to `%APPDATA%\StreamOx\recordings` if `USERPROFILE` is unavailable).
pub fn recordings_output_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let trimmed = profile.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("Videos").join("StreamOx");
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("Videos").join("StreamOx");
            }
        }
    }
    streamox_core::appdata_data_dir().join("recordings")
}

/// Builds the FFmpeg recording argument list with optional real WASAPI Named Pipe audio
/// (Live Track 1 + optional VOD Track 2) and optional scene overlay compositing.
pub fn build_recorder_args(
    config: &AppConfig,
    mkv_path: &Path,
    overlay_png: Option<&Path>,
    live_audio_pipe: Option<&str>,
    vod_audio_pipe: Option<&str>,
) -> Vec<String> {
    let monitors = list_monitors();
    build_recorder_args_for_monitors(
        config,
        mkv_path,
        overlay_png,
        live_audio_pipe,
        vod_audio_pipe,
        &monitors,
    )
}

/// Pure, deterministic FFmpeg recording argument builder taking an explicit physical monitor list.
pub fn build_recorder_args_for_monitors(
    config: &AppConfig,
    mkv_path: &Path,
    overlay_png: Option<&Path>,
    live_audio_pipe: Option<&str>,
    vod_audio_pipe: Option<&str>,
    monitors: &[MonitorInfo],
) -> Vec<String> {
    let (raw_w, raw_h) = config.resolution.dimensions();
    // Strictly enforce even dimensions >= 320x240 so H.264/HEVC/AV1 yuv420p never rejects 0x0 or odd sizes
    let w = (raw_w & !1).max(320);
    let h = (raw_h & !1).max(240);
    let fps = config.fps.clamp(24, 120);
    let rec_min_br = config.resolution.recommended_bitrate_kbps(fps, true);
    let bitrate = ((config.bitrate_kbps as f32 * 1.4) as u32).max(rec_min_br).clamp(1_000, 120_000);

    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "warning".into(),
        "-y".into(),
    ];

    let mut next_idx: usize = 0;
    let gdi_video_idx = match config.capture_backend {
        CaptureBackend::GdiGrab => {
            // Keep gdigrab input options minimal & strictly before `-i` (no `-thread_queue_size` or `-probesize`).
            let win = config.capture_window.trim();
            if win.is_empty() {
                let mon = resolve_monitor(monitors, config.capture_monitor);
                args.extend(gdigrab_desktop_args(fps, &mon));
            } else {
                args.extend([
                    "-f".into(), "gdigrab".into(),
                    "-framerate".into(), fps.to_string(),
                    "-draw_mouse".into(), "1".into(),
                    "-i".into(), format!("title={win}"),
                ]);
            }
            let i = next_idx;
            next_idx += 1;
            Some(i)
        }
        CaptureBackend::DdaGrab => None,
    };

    // Audio Track 1 (Live Mix via real WASAPI Named Pipe — NO `-thread_queue_size`, which FFmpeg 9+ rejects with Invalid argument!)
    let mut audio_out_rate = "48000";
    if let Some(pipe) = live_audio_pipe.filter(|s| !s.trim().is_empty()) {
        args.extend([
            "-f".into(), "s16le".into(),
            "-ar".into(), "48000".into(),
            "-ac".into(), "2".into(),
            "-i".into(), pipe.to_string(),
        ]);
    } else {
        let active_audio = if config.mic_muted {
            None
        } else {
            config.audio_device.as_deref().map(str::trim).filter(|d| !d.is_empty())
        };
        match active_audio {
            Some(dev) => {
                args.extend([
                    "-f".into(), "dshow".into(),
                    "-i".into(), format!("audio={dev}"),
                ]);
                audio_out_rate = "44100";
            }
            None => args.extend([
                "-f".into(), "lavfi".into(),
                "-i".into(), "anullsrc=channel_layout=stereo:sample_rate=48000".into(),
            ]),
        }
    }
    let live_audio_idx = next_idx;
    next_idx += 1;

    // Optional Audio Track 2 (VOD-Safe Mix excluding non-VOD channels)
    let vod_audio_idx = if let Some(vpipe) = vod_audio_pipe.filter(|s| !s.trim().is_empty()) {
        args.extend([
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
                    "[{vi}:v]scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]"
                ),
                "-map".into(), "[vout]".into(),
                "-map".into(), format!("{live_audio_idx}:a:0"),
            ]);
        }
        (CaptureBackend::DdaGrab, Some(oi)) => {
            args.extend([
                "-filter_complex".into(),
                format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]",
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
                "-vf".into(), format!("scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
            ]);
        }
        (CaptureBackend::DdaGrab, None) => {
            args.extend([
                "-filter_complex".into(),
                format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p[vout]",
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

    // Hardware-encoder-first low-latency presets supporting H.264, HEVC (4K/8K), and AV1
    let effective_codec = if config.resolution == streamox_core::Resolution::P4320
        && config.video_codec == streamox_core::VideoCodec::H264
    {
        // H.264 max spec is 4096×2304; auto-upgrade 8K recording to HEVC cleanly
        streamox_core::VideoCodec::Hevc
    } else {
        config.video_codec
    };
    let codec_name = effective_codec.ffmpeg_codec_for(config.encoder);
    match config.encoder {
        streamox_core::EncoderKind::Nvenc => args.extend([
            "-c:v".into(), codec_name.into(),
            "-preset".into(), "p4".into(),
            "-tune".into(), "ll".into(),
            "-rc-lookahead".into(), "0".into(),
            "-bf".into(), "0".into(),
        ]),
        streamox_core::EncoderKind::Amf => args.extend([
            "-c:v".into(), codec_name.into(),
            "-usage".into(), "lowlatency".into(),
            "-quality".into(), "speed".into(),
        ]),
        streamox_core::EncoderKind::Qsv => args.extend([
            "-c:v".into(), codec_name.into(),
            "-preset".into(), "veryfast".into(),
            "-look_ahead".into(), "0".into(),
        ]),
        streamox_core::EncoderKind::X264 => {
            args.extend(["-c:v".into(), codec_name.into()]);
            if effective_codec == streamox_core::VideoCodec::H264 {
                args.extend(["-preset".into(), "veryfast".into(), "-tune".into(), "zerolatency".into(), "-threads".into(), "4".into()]);
            } else if effective_codec == streamox_core::VideoCodec::Hevc {
                args.extend(["-preset".into(), "ultrafast".into(), "-threads".into(), "4".into()]);
            } else {
                args.extend(["-preset".into(), "8".into()]);
            }
        }
    }
    if !config.stream_title.trim().is_empty() {
        args.extend([
            "-metadata".into(),
            format!("title={}", config.stream_title.trim()),
        ]);
    }
    if !config.stream_category.trim().is_empty() {
        args.extend([
            "-metadata".into(),
            format!("comment=Category: {}", config.stream_category.trim()),
        ]);
    }
    args.extend([
        "-b:v".into(), format!("{bitrate}k"),
        "-g".into(), (fps * 2).to_string(),
        "-c:a".into(), "aac".into(),
        "-b:a".into(), format!("{}k", config.audio_bitrate_kbps.clamp(128, 320)),
        "-ar".into(), audio_out_rate.into(),
        "-ac".into(), "2".into(),
        "-max_muxing_queue_size".into(), "128".into(),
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
    last_error: Mutex<Option<String>>,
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
                last_error: Mutex::new(None),
                bus,
                audio_engine,
            }),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.inner.running.load(Ordering::SeqCst)
    }

    pub fn last_error(&self) -> Option<String> {
        self.inner.last_error.lock().unwrap().clone()
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        self.inner.current_path.lock().unwrap().clone()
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
        self.start_in_dir(config, recordings_output_dir())
    }

    /// Starts recording into a specific output directory (auto-creating it if missing).
    pub fn start_in_dir(&self, config: &AppConfig, rec_dir: PathBuf) -> anyhow::Result<PathBuf> {
        let i = &self.inner;
        if i.running.swap(true, Ordering::SeqCst) {
            anyhow::bail!("Recording is already active");
        }
        *i.last_error.lock().unwrap() = None;
        if let Err(e) = std::fs::create_dir_all(&rec_dir) {
            i.running.store(false, Ordering::SeqCst);
            let msg = format!("Could not create recordings folder '{}': {e}", rec_dir.display());
            *i.last_error.lock().unwrap() = Some(msg.clone());
            anyhow::bail!(msg);
        }
        let ts = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mkv_path = rec_dir.join(format!("StreamOx_{ts}.mkv"));
        *i.started_at.lock().unwrap() = Some(Instant::now());
        *i.current_path.lock().unwrap() = Some(mkv_path.clone());

        let auto_remux = config.record_auto_remux_mp4;
        let cfg_owned = config.clone();
        let inner = i.clone();
        let out_mkv = mkv_path.clone();

        tokio::spawn(async move {
            let mut active_cfg = cfg_owned;
            let mut tried_x264_fallback = false;
            let mut user_stopped = false;
            let mut succeeded = false;
            let mut fail_reason = String::new();

            loop {
                let attempt_started = Instant::now();
                // Spawn real WASAPI Named Pipe audio feeders (Live Track 1 + optional VOD Track 2)
                let mut _live_feeder: Option<AudioPipeFeederHandle> = None;
                let mut _vod_feeder: Option<AudioPipeFeederHandle> = None;
                if let Some(eng) = &inner.audio_engine {
                    match spawn_named_pipe_audio_feeder(eng, "rec_live", false) {
                        Ok(h) => _live_feeder = Some(h),
                        Err(e) => inner.bus.log(format!("Audio pipe warning (rec live): {e}")),
                    }
                    if active_cfg.vod_track_enabled {
                        match spawn_named_pipe_audio_feeder(eng, "rec_vod", true) {
                            Ok(h) => _vod_feeder = Some(h),
                            Err(e) => inner.bus.log(format!("Audio pipe warning (rec vod): {e}")),
                        }
                    }
                }

                let default_ov = PathBuf::from("overlay_compositor.png");
                let ov_ref = if active_cfg.composite_overlays_into_stream && default_ov.exists() {
                    Some(default_ov.as_path())
                } else {
                    None
                };
                let args = build_recorder_args(
                    &active_cfg,
                    &out_mkv,
                    ov_ref,
                    _live_feeder.as_ref().map(|h| h.pipe_path.as_str()),
                    _vod_feeder.as_ref().map(|h| h.pipe_path.as_str()),
                );

                inner.bus.log(format!(
                    "Recording FFmpeg [exe: {}] cmd: {}",
                    crate::ffmpeg::resolve_ffmpeg_exe_display(),
                    crate::ffmpeg::redact_ffmpeg_args(&args, &active_cfg)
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
                        fail_reason = format!("FFmpeg failed to spawn ({e}). Install FFmpeg via: winget install Gyan.FFmpeg");
                        break;
                    }
                };
                inner.pid.store(child.id().unwrap_or(0), Ordering::SeqCst);
                if !tried_x264_fallback {
                    inner.bus.log(format!("Recording started -> {}", out_mkv.display()));
                    inner.bus.hud_notice("Recording ON");
                }
                let mut stdin = child.stdin.take();

                // Stream FFmpeg stderr into logs + keep last error lines for user-visible toast diagnostics
                let stderr_tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                if let Some(stderr) = child.stderr.take() {
                    let bus_err = inner.bus.clone();
                    let tail = stderr_tail.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(stderr).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let l = line.trim();
                            if !l.is_empty() {
                                bus_err.log(format!("rec-ffmpeg: {l}"));
                                if let Ok(mut g) = tail.lock() {
                                    g.push(l.to_string());
                                    if g.len() > 8 {
                                        g.remove(0);
                                    }
                                }
                            }
                        }
                    });
                }

                let exit_status = tokio::select! {
                    st = child.wait() => st.ok(),
                    _ = inner.stop_notify.notified() => {
                        user_stopped = true;
                        if let Some(si) = stdin.as_mut() {
                            let _ = si.write_all(b"q\n").await;
                            let _ = si.flush().await;
                            let _ = si.shutdown().await;
                        }
                        // Drop audio feeders after sending 'q' so FFmpeg gets EOF on pipes and flushes trailer cleanly
                        drop(_live_feeder);
                        drop(_vod_feeder);
                        match tokio::time::timeout(Duration::from_secs(5), child.wait()).await {
                            Ok(st) => st.ok(),
                            Err(_) => {
                                let _ = child.kill().await;
                                child.wait().await.ok()
                            }
                        }
                    }
                };
                inner.pid.store(0, Ordering::SeqCst);

                let ok_exit = exit_status.map(|s| s.success()).unwrap_or(false);
                if user_stopped || ok_exit {
                    succeeded = true;
                    break;
                }

                // Automatic fallback to H.264 -> libx264 if hardware or HEVC/AV1 encoder failed immediately (< 3s)
                if !tried_x264_fallback
                    && attempt_started.elapsed() < Duration::from_secs(3)
                    && (active_cfg.encoder != streamox_core::EncoderKind::X264
                        || active_cfg.video_codec != streamox_core::VideoCodec::H264)
                {
                    tried_x264_fallback = true;
                    inner.bus.log(format!(
                        "WARNING: Encoder '{}' failed during recording — automatically falling back to safe CPU software encoder",
                        active_cfg.video_codec.ffmpeg_codec_for(active_cfg.encoder)
                    ));
                    active_cfg.encoder = streamox_core::EncoderKind::X264;
                    if active_cfg.resolution != streamox_core::Resolution::P4320 {
                        active_cfg.video_codec = streamox_core::VideoCodec::H264;
                    }
                    continue;
                }

                let last_line = stderr_tail
                    .lock()
                    .ok()
                    .and_then(|g| g.last().cloned())
                    .unwrap_or_else(|| "FFmpeg exited unexpectedly".into());
                fail_reason = last_line;
                break;
            }

            inner.pid.store(0, Ordering::SeqCst);
            inner.running.store(false, Ordering::SeqCst);
            *inner.started_at.lock().unwrap() = None;

            // Remove any 0-byte corrupt file left behind on failure
            let file_size = std::fs::metadata(&out_mkv).map(|m| m.len()).unwrap_or(0);
            if !succeeded || file_size == 0 {
                if out_mkv.is_file() && file_size == 0 {
                    let _ = std::fs::remove_file(&out_mkv);
                }
                let err_msg = if fail_reason.is_empty() {
                    "Recording produced an empty file".to_string()
                } else {
                    fail_reason
                };
                *inner.last_error.lock().unwrap() = Some(err_msg.clone());
                inner.bus.log(format!("ERROR: Local recording failed: {err_msg}"));
                inner.bus.hud_notice(format!("ERROR: Recording failed — {err_msg}"));
                return;
            }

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
                        inner.bus.hud_notice(format!("Recording saved: {}", mp4_path.file_name().unwrap_or_default().to_string_lossy()));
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
            inner.bus.hud_notice(format!("Recording saved: {}", out_mkv.file_name().unwrap_or_default().to_string_lossy()));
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

impl Drop for LocalRecorder {
    fn drop(&mut self) {
        if Arc::strong_count(&self.inner) == 1 {
            self.force_stop_sync();
        }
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
        assert!(
            !args.iter().any(|t| t == "-thread_queue_size"),
            "Windows FFmpeg rejects -thread_queue_size on gdigrab and named pipe inputs"
        );
        let i_positions: Vec<usize> = args
            .iter()
            .enumerate()
            .filter_map(|(idx, tok)| if tok == "-i" { Some(idx) } else { None })
            .collect();
        let last_i = *i_positions.last().expect("recorder inputs");
        assert!(
            !args[last_i + 2..].iter().any(|t| t == "-probesize" || t == "-analyzeduration"),
            "input-only flags must strictly precede -i"
        );
        assert!(joined.contains(r"-f s16le -ar 48000 -ac 2 -i \\.\pipe\streamox_audio_rec_live_1"));
        assert!(joined.contains(r"-f s16le -ar 48000 -ac 2 -i \\.\pipe\streamox_audio_rec_vod_2"));
        assert!(joined.contains("flags=lanczos"));
        assert!(joined.contains("-map 1:a:0"));
        assert!(joined.contains("-map 2:a:0"));
        assert!(joined.contains("title=LiveMix"));
        assert!(joined.contains("title=VodSafeMix"));

        // Verify all 8 resolution presets produce strictly even non-zero dimensions
        for res in streamox_core::Resolution::all() {
            let (w, h) = res.dimensions();
            assert!(w >= 640 && h >= 360 && w % 2 == 0 && h % 2 == 0);
        }
    }

    #[test]
    fn recording_state_machine_and_error_reporting() {
        let dir = recordings_output_dir();
        assert!(dir.ends_with("StreamOx") || dir.ends_with("recordings"));

        let bus = EventBus::default();
        let rec = LocalRecorder::new(bus);
        assert!(!rec.is_recording());
        assert!(rec.last_error().is_none());

        // Attempting to create a directory inside a path with invalid Windows filename chars must fail cleanly
        let bad_dir = PathBuf::from(r"Z:\__streamox_nonexistent_drive_999__\bad<>path");
        let cfg = AppConfig::default();
        let err = rec.start_in_dir(&cfg, bad_dir);
        assert!(err.is_err());
        assert!(!rec.is_recording(), "Failed start must leave recorder strictly Idle");
        assert!(
            rec.last_error().is_some(),
            "Failed start must record clear error diagnostics"
        );
    }

    #[test]
    fn mixed_dual_monitor_recorder_bounds_and_negative_offsets() {
        let monitors = vec![
            MonitorInfo {
                index: 0,
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
                device_name: r"\\.\DISPLAY1".into(),
            },
            MonitorInfo {
                index: 1,
                left: -1080,
                top: -300,
                width: 1080,
                height: 1920,
                is_primary: false,
                device_name: r"\\.\DISPLAY2".into(),
            },
        ];

        // Monitor 1 -> -offset_x 0 -offset_y 0 -video_size 1920x1080 -i desktop
        let cfg1 = AppConfig {
            capture_monitor: 0,
            ..Default::default()
        };
        let a1 = build_recorder_args_for_monitors(
            &cfg1,
            Path::new("recordings/mon1.mkv"),
            None,
            None,
            None,
            &monitors,
        );
        let i1 = a1.iter().position(|x| x == "desktop").expect("desktop input");
        assert_eq!(
            &a1[i1 - 7..=i1],
            &["-offset_x", "0", "-offset_y", "0", "-video_size", "1920x1080", "-i", "desktop"]
        );

        // Monitor 2 -> -offset_x -1080 -offset_y -300 -video_size 1080x1920 -i desktop
        let cfg2 = AppConfig {
            capture_monitor: 1,
            ..Default::default()
        };
        let a2 = build_recorder_args_for_monitors(
            &cfg2,
            Path::new("recordings/mon2.mkv"),
            None,
            None,
            None,
            &monitors,
        );
        let i2 = a2.iter().position(|x| x == "desktop").expect("desktop input");
        assert_eq!(
            &a2[i2 - 7..=i2],
            &["-offset_x", "-1080", "-offset_y", "-300", "-video_size", "1080x1920", "-i", "desktop"]
        );
    }

    #[test]
    #[ignore = "Live end-to-end test invoking real ffmpeg.exe to record a 2s MKV file and verify with ffprobe"]
    fn live_test_a_real_ffmpeg_record_2s_mkv() {
        let tmp_path = std::env::temp_dir().join("streamox_selftest.mkv");
        let _ = std::fs::remove_file(&tmp_path);

        let c = AppConfig {
            composite_overlays_into_stream: false,
            fps: 30,
            bitrate_kbps: 4500,
            encoder: crate::detect_best_hardware_encoder(),
            audio_device: None,
            ..Default::default()
        };
        let mut args = build_recorder_args(&c, &tmp_path, None, None, None);
        let fmt_pos = args
            .iter()
            .rposition(|t| t == "-f")
            .expect("expected -f matroska in production recorder args");
        args.insert(fmt_pos, "2".into());
        args.insert(fmt_pos, "-t".into());

        println!(
            "SANITIZED RECORD CMD: {}",
            crate::ffmpeg::redact_ffmpeg_args(&args, &c)
        );

        let out = std::process::Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .expect("failed to execute real ffmpeg.exe for recording");
        let stderr = String::from_utf8_lossy(&out.stderr);
        println!("FFMPEG RECORD EXIT: {:?}", out.status.code());
        if !stderr.trim().is_empty() {
            println!("FFMPEG RECORD STDERR:\n{stderr}");
        }
        assert!(
            out.status.success(),
            "Real ffmpeg.exe recording failed (exit {:?}):\n{stderr}",
            out.status.code()
        );

        let size = std::fs::metadata(&tmp_path).map(|m| m.len()).unwrap_or(0);
        println!("RECORDED MKV SIZE: {size} bytes ({})", tmp_path.display());
        assert!(size > 10_240, "Expected recorded MKV > 10 KB, got {size} bytes");

        // Verify valid video + audio streams with ffprobe if installed
        if let Ok(probe) = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,codec_name,width,height,sample_rate",
                "-of",
                "compact",
                &tmp_path.to_string_lossy(),
            ])
            .output()
        {
            let probe_out = String::from_utf8_lossy(&probe.stdout);
            println!("FFPROBE STREAMS:\n{}", probe_out.trim());
            assert!(probe.status.success(), "ffprobe failed");
            assert!(probe_out.contains("codec_type=video"), "missing video stream in MKV");
            assert!(probe_out.contains("codec_type=audio"), "missing audio stream in MKV");
        }

        let _ = std::fs::remove_file(&tmp_path);
    }
}
