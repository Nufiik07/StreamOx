use crate::monitors::{gdigrab_desktop_args, list_monitors, resolve_monitor, MonitorInfo};
use crate::progress::parse_ffmpeg_progress;
use crate::wasapi_audio::{spawn_named_pipe_audio_feeder, AudioPipeFeederHandle, RealAudioEngine};
use async_trait::async_trait;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_core::{
    AppConfig, CaptureBackend, EncoderKind, EventBus, StreamBackend, StreamEvent, StreamState,
    StreamStats,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Builds the FFmpeg argument list (pure function, unit-tested).
pub fn build_ffmpeg_args(config: &AppConfig, encoder_override: Option<EncoderKind>) -> Vec<String> {
    let default_ov = std::path::Path::new("overlay_compositor.png");
    let ov = if config.composite_overlays_into_stream && default_ov.exists() {
        Some(default_ov)
    } else {
        None
    };
    build_ffmpeg_args_with_overlay(config, encoder_override, ov)
}

/// Builds the FFmpeg argument list with optional outbound scene overlay compositing (`-filter_complex` overlay).
pub fn build_ffmpeg_args_with_overlay(
    config: &AppConfig,
    encoder_override: Option<EncoderKind>,
    overlay_png: Option<&std::path::Path>,
) -> Vec<String> {
    build_ffmpeg_args_with_pipes(config, encoder_override, overlay_png, None)
}

/// Builds the FFmpeg argument list with optional real WASAPI Named Pipe PCM audio input
/// (`\\.\pipe\streamox_audio_live_...`, `48000 Hz` stereo `s16le`) and optional overlay PNG compositing.
pub fn build_ffmpeg_args_with_pipes(
    config: &AppConfig,
    encoder_override: Option<EncoderKind>,
    overlay_png: Option<&std::path::Path>,
    live_audio_pipe: Option<&str>,
) -> Vec<String> {
    let monitors = list_monitors();
    build_ffmpeg_args_for_monitors(config, encoder_override, overlay_png, live_audio_pipe, &monitors)
}

/// Pure, deterministic FFmpeg argument builder taking an explicit physical monitor list
/// (used both in production via [`list_monitors`] and in multi-monitor unit tests).
pub fn build_ffmpeg_args_for_monitors(
    config: &AppConfig,
    encoder_override: Option<EncoderKind>,
    overlay_png: Option<&std::path::Path>,
    live_audio_pipe: Option<&str>,
    monitors: &[MonitorInfo],
) -> Vec<String> {
    let encoder = encoder_override.unwrap_or(config.encoder);
    let (raw_w, raw_h) = config.resolution.dimensions();
    let w = (raw_w & !1).max(320);
    let h = (raw_h & !1).max(240);
    let fps = config.fps.clamp(24, 120);
    let bitrate = config.bitrate_kbps.max(500);
    let mut a: Vec<String> = Vec::new();
    let mut push = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));

    push(&["-hide_banner", "-loglevel", "info", "-stats", "-y"]);

    // Video source: ALWAYS bind gdigrab desktop capture to exact single-monitor physical bounds
    // with clean, minimal input options strictly before `-i` (no `-thread_queue_size`, `-probesize`,
    // or `-analyzeduration` on `gdigrab` so FFmpeg 9+ never rejects or warns on `desktop`).
    let mut next_idx: usize = 0;
    let gdi_video_idx = match config.capture_backend {
        CaptureBackend::GdiGrab => {
            let win = config.capture_window.trim();
            if win.is_empty() {
                let mon = resolve_monitor(monitors, config.capture_monitor);
                let gdi_args = gdigrab_desktop_args(fps, &mon);
                let refs: Vec<&str> = gdi_args.iter().map(|s| s.as_str()).collect();
                push(&refs);
            } else {
                push(&[
                    "-f",
                    "gdigrab",
                    "-framerate",
                    &fps.to_string(),
                    "-draw_mouse",
                    "1",
                    "-i",
                    &format!("title={win}"),
                ]);
            }
            let i = next_idx;
            next_idx += 1;
            Some(i)
        }
        CaptureBackend::DdaGrab => None,
    };

    // Audio source: real WASAPI Mixed Named Pipe PCM (NO `-thread_queue_size` for FFmpeg 9+ compatibility)
    let mut audio_out_rate = "48000";
    if let Some(pipe_path) = live_audio_pipe.filter(|s| !s.trim().is_empty()) {
        push(&[
            "-f",
            "s16le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-i",
            pipe_path,
        ]);
    } else {
        // Legacy fallback for unit tests or headless mode without RealAudioEngine
        let active_audio = if config.mic_muted {
            None
        } else {
            config.audio_device.as_deref().map(str::trim).filter(|d| !d.is_empty())
        };
        match active_audio {
            Some(dev) => {
                push(&["-f", "dshow", "-rtbufsize", "100M", "-i", &format!("audio={dev}")]);
                audio_out_rate = "44100";
            }
            None => push(&["-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=48000"]),
        }
    }
    let audio_idx = next_idx;
    next_idx += 1;

    // Optional composited StreamOx overlay layer PNG input
    let ov_idx = if config.composite_overlays_into_stream {
        if let Some(ov_path) = overlay_png {
            push(&["-loop", "1", "-framerate", "4", "-i", &ov_path.to_string_lossy()]);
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
            push(&[
                "-filter_complex",
                &format!(
                    "[{vi}:v]scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]"
                ),
                "-map", "[vout]", "-map", &format!("{audio_idx}:a:0"),
            ]);
        }
        (CaptureBackend::DdaGrab, Some(oi)) => {
            push(&[
                "-filter_complex",
                &format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black[base];[{oi}:v]scale={w}:{h}[ov];[base][ov]overlay=0:0:shortest=0,format=yuv420p[vout]",
                    config.capture_monitor
                ),
                "-map", "[vout]", "-map", &format!("{audio_idx}:a:0"),
            ]);
        }
        (CaptureBackend::GdiGrab, None) => {
            let vi = gdi_video_idx.unwrap_or(0);
            push(&[
                "-map", &format!("{vi}:v:0"), "-map", &format!("{audio_idx}:a:0"),
                "-vf", &format!("scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
            ]);
        }
        (CaptureBackend::DdaGrab, None) => {
            push(&[
                "-filter_complex",
                &format!(
                    "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p[vout]",
                    config.capture_monitor
                ),
                "-map", "[vout]", "-map", &format!("{audio_idx}:a:0"),
            ]);
        }
    }

    match encoder {
        EncoderKind::Nvenc => push(&[
            "-c:v", "h264_nvenc", "-preset", "p4", "-tune", "ll", "-rc", "cbr", "-rc-lookahead", "0", "-profile:v", "high", "-bf", "0",
        ]),
        EncoderKind::Amf => push(&[
            "-c:v", "h264_amf", "-usage", "lowlatency", "-rc", "cbr", "-quality", "speed", "-profile:v", "high",
        ]),
        EncoderKind::Qsv => push(&[
            "-c:v", "h264_qsv", "-preset", "veryfast", "-look_ahead", "0", "-profile:v", "high",
        ]),
        EncoderKind::X264 => push(&[
            "-c:v", "libx264", "-preset", "veryfast", "-tune", "zerolatency", "-threads", "4", "-profile:v", "high",
        ]),
    }

    let audio_kbps = config.audio_bitrate_kbps.clamp(96, 320);
    let gop = (fps * 2).to_string();
    push(&[
        "-pix_fmt", "yuv420p",
        "-g", &gop,
        "-keyint_min", &gop,
        "-b:v", &format!("{bitrate}k"),
        "-maxrate", &format!("{bitrate}k"),
        "-bufsize", &format!("{}k", bitrate * 2),
        "-c:a", "aac", "-b:a", &format!("{audio_kbps}k"), "-ar", audio_out_rate, "-ac", "2",
        "-max_muxing_queue_size", "128",
    ]);

    let targets = config.active_rtmp_targets();
    if targets.len() <= 1 {
        let url = targets
            .into_iter()
            .next()
            .map(|(_, u)| u)
            .unwrap_or_else(|| config.rtmp_url());
        push(&["-f", "flv", "-flvflags", "no_duration_filesize", &url]);
    } else {
        // FFmpeg `tee` muxer requires global header for H.264/AAC FLV fan-out across 2 or 3 platforms.
        let tee_spec = targets
            .into_iter()
            .map(|(_, u)| format!("[f=flv:flvflags=no_duration_filesize:onfail=ignore]{u}"))
            .collect::<Vec<_>>()
            .join("|");
        push(&["-flags", "+global_header", "-f", "tee", &tee_spec]);
    }
    a
}

/// Formats an FFmpeg command line for diagnostic logging with all stream keys & secrets strictly redacted.
pub fn redact_ffmpeg_args(args: &[String], config: &AppConfig) -> String {
    let secrets: Vec<&str> = [
        config.stream_key.trim().trim_start_matches('/'),
        config.kick_stream_key.trim().trim_start_matches('/'),
        config.youtube_stream_key.trim().trim_start_matches('/'),
        config.twitch_oauth_token.trim(),
        config.youtube_api_key.trim(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();

    let mut out = String::from("ffmpeg");
    for arg in args {
        let mut clean = arg.clone();
        for s in &secrets {
            clean = clean.replace(s, "***");
        }
        out.push(' ');
        if clean.contains(' ') {
            out.push('"');
            out.push_str(&clean);
            out.push('"');
        } else {
            out.push_str(&clean);
        }
    }
    out
}

/// Resolves the active `ffmpeg` executable path on PATH for diagnostic logging.
pub fn resolve_ffmpeg_exe_display() -> String {
    if let Ok(paths) = std::env::var("PATH") {
        let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
        for dir in std::env::split_paths(&paths) {
            let cand = dir.join(exe_name);
            if cand.is_file() {
                return cand.display().to_string();
            }
        }
    }
    "ffmpeg".to_string()
}

struct Inner {
    state: Mutex<StreamState>,
    stats: Mutex<StreamStats>,
    stop_requested: AtomicBool,
    stop_notify: Notify,
    pid: AtomicU32,
    running: AtomicBool,
    bus: EventBus,
    audio_engine: Option<RealAudioEngine>,
}

/// FFmpeg-process-backed [`StreamBackend`]. Cheap to clone (shared state).
#[derive(Clone)]
pub struct FfmpegBackend {
    inner: Arc<Inner>,
}

enum RunOutcome {
    Exited {
        success: bool,
        ran_for: Duration,
        last_error: Option<String>,
    },
    SpawnFailed,
}

impl FfmpegBackend {
    pub fn new(bus: EventBus) -> Self {
        Self::create(bus, None)
    }

    /// Creates an FFmpeg backend wired directly to the real Windows WASAPI [`RealAudioEngine`].
    pub fn with_audio_engine(bus: EventBus, audio_engine: RealAudioEngine) -> Self {
        Self::create(bus, Some(audio_engine))
    }

    fn create(bus: EventBus, audio_engine: Option<RealAudioEngine>) -> Self {
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(StreamState::Offline),
                stats: Mutex::new(StreamStats::default()),
                stop_requested: AtomicBool::new(false),
                stop_notify: Notify::new(),
                pid: AtomicU32::new(0),
                running: AtomicBool::new(false),
                bus,
                audio_engine,
            }),
        }
    }

    /// Synchronous hard kill of the process tree; used on app exit and Drop.
    pub fn force_stop_sync(&self) {
        self.inner.stop_requested.store(true, Ordering::SeqCst);
        let pid = self.inner.pid.swap(0, Ordering::SeqCst);
        if pid != 0 {
            kill_tree(pid);
        }
    }
}

impl Drop for FfmpegBackend {
    fn drop(&mut self) {
        if Arc::strong_count(&self.inner) == 1 {
            self.force_stop_sync();
        }
    }
}

fn kill_tree(pid: u32) {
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
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

impl Inner {
    fn set_state(&self, s: StreamState) {
        *self.state.lock().unwrap() = s.clone();
        self.bus.publish(StreamEvent::StreamStatus(s));
    }

    fn is_stopping(&self) -> bool {
        self.stop_requested.load(Ordering::SeqCst)
    }

    async fn run_once(self: &Arc<Self>, config: &AppConfig, encoder: EncoderKind) -> RunOutcome {
        let mut _live_audio_feeder: Option<AudioPipeFeederHandle> = None;
        if let Some(eng) = &self.audio_engine {
            match spawn_named_pipe_audio_feeder(eng, "stream_live", false) {
                Ok(h) => _live_audio_feeder = Some(h),
                Err(e) => self.bus.log(format!("Audio pipe warning (stream): {e}")),
            }
        }
        let default_ov = std::path::Path::new("overlay_compositor.png");
        let ov = if config.composite_overlays_into_stream && default_ov.exists() {
            Some(default_ov)
        } else {
            None
        };
        let args = build_ffmpeg_args_with_pipes(
            config,
            Some(encoder),
            ov,
            _live_audio_feeder.as_ref().map(|h| h.pipe_path.as_str()),
        );
        self.bus.log(format!(
            "Starting FFmpeg ({}, {}) -> {} [exe: {}]",
            encoder.ffmpeg_codec(),
            config.active_destination_label(),
            config.redacted_destination_summary(),
            resolve_ffmpeg_exe_display(),
        ));
        self.bus.log(format!("FFmpeg cmd: {}", redact_ffmpeg_args(&args, config)));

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
                let msg = if e.kind() == std::io::ErrorKind::NotFound {
                    "ffmpeg not found in PATH. Install it (e.g. `winget install Gyan.FFmpeg`) and restart StreamOx.".to_string()
                } else {
                    format!("failed to start ffmpeg: {e}")
                };
                self.bus.log(format!("ERROR: {msg}"));
                self.set_state(StreamState::Error(msg));
                return RunOutcome::SpawnFailed;
            }
        };
        self.pid.store(child.id().unwrap_or(0), Ordering::SeqCst);
        let started = Instant::now();
        let mut stdin = child.stdin.take();
        let mut stderr = child.stderr.take().expect("stderr piped");

        let this = self.clone();
        let twitch_key = config.stream_key.trim().trim_start_matches('/').to_string();
        let kick_key = config.kick_stream_key.trim().trim_start_matches('/').to_string();
        let youtube_key = config.youtube_stream_key.trim().trim_start_matches('/').to_string();
        let test_mode = config.bandwidth_test && config.streams_to_twitch();
        let enc_name = encoder.ffmpeg_codec().to_string();
        let reader = tokio::spawn(async move {
            let mut tail: Vec<String> = Vec::new();
            let mut buf = [0u8; 4096];
            let mut cur: Vec<u8> = Vec::new();
            let mut live = false;
            loop {
                let n = match stderr.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                for &b in &buf[..n] {
                    if b != b'\r' && b != b'\n' {
                        cur.push(b);
                        continue;
                    }
                    if cur.is_empty() {
                        continue;
                    }
                    let mut line = String::from_utf8_lossy(&cur).to_string();
                    cur.clear();
                    if !twitch_key.is_empty() {
                        line = line.replace(&twitch_key, "***");
                    }
                    if !kick_key.is_empty() {
                        line = line.replace(&kick_key, "***");
                    }
                    if !youtube_key.is_empty() {
                        line = line.replace(&youtube_key, "***");
                    }
                    let mut st = this.stats.lock().unwrap().clone();
                    if parse_ffmpeg_progress(&line, &mut st) {
                        st.encoder_used = enc_name.clone();
                        *this.stats.lock().unwrap() = st.clone();
                        this.bus.publish(StreamEvent::Stats(st));
                        if !live && !this.is_stopping() {
                            live = true;
                            this.set_state(StreamState::Live { test_mode });
                        }
                    } else {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            this.bus.log(format!("ffmpeg: {trimmed}"));
                        }
                        tail.push(line);
                        if tail.len() > 8 {
                            tail.remove(0);
                        }
                    }
                }
            }
            tail
        });

        let status = tokio::select! {
            s = child.wait() => s.ok(),
            _ = self.stop_notify.notified() => {
                if let Some(si) = stdin.as_mut() {
                    let _ = si.write_all(b"q\n").await;
                    let _ = si.flush().await;
                    let _ = si.shutdown().await;
                }
                match tokio::time::timeout(Duration::from_secs(3), child.wait()).await {
                    Ok(s) => s.ok(),
                    Err(_) => {
                        self.bus.log("FFmpeg did not exit gracefully; killing it");
                        let _ = child.kill().await;
                        child.wait().await.ok()
                    }
                }
            }
        };
        drop(stdin);
        drop(_live_audio_feeder);
        self.pid.store(0, Ordering::SeqCst);

        let tail = tokio::time::timeout(Duration::from_secs(2), reader)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let success = status.map(|s| s.success()).unwrap_or(false);
        let mut last_error: Option<String> = None;
        if !success && !self.is_stopping() {
            self.bus.log("FFmpeg exited with an error. Last output:");
            for l in &tail {
                self.bus.log(format!("  {l}"));
            }
            last_error = tail
                .iter()
                .rev()
                .find(|l| {
                    let lo = l.to_lowercase();
                    ["error", "failed", "invalid", "refused", "denied", "could not", "unable", "timed out", "broken pipe", "not found"]
                        .iter()
                        .any(|k| lo.contains(k))
                })
                .or_else(|| tail.last())
                .cloned();
        }
        RunOutcome::Exited {
            success,
            ran_for: started.elapsed(),
            last_error,
        }
    }

    async fn supervise(self: Arc<Self>, config: AppConfig) {
        let mut encoder = config.encoder;
        let mut reconnect_attempt: u32 = 0;
        let test_mode = config.bandwidth_test && config.streams_to_twitch();
        loop {
            match self.run_once(&config, encoder).await {
                RunOutcome::SpawnFailed => break,
                RunOutcome::Exited {
                    success,
                    ran_for,
                    last_error,
                } => {
                    if self.is_stopping() || success {
                        self.set_state(StreamState::Offline);
                        break;
                    }
                    if encoder != EncoderKind::X264 && ran_for < Duration::from_secs(4) {
                        self.bus.log(format!(
                            "WARNING: {} failed to start; falling back to libx264 (veryfast zerolatency)",
                            encoder.ffmpeg_codec()
                        ));
                        encoder = EncoderKind::X264;
                        continue;
                    }
                    // Auto-Reconnect Protection: exponential backoff 2s -> 5s -> 10s
                    if config.auto_reconnect_enabled && ran_for >= Duration::from_secs(4) {
                        reconnect_attempt += 1;
                        let delay_secs = match reconnect_attempt {
                            1 => 2,
                            2 => 5,
                            _ => 10,
                        };
                        self.set_state(StreamState::Reconnecting {
                            attempt: reconnect_attempt,
                            test_mode,
                        });
                        self.bus.log(format!(
                            "Connection dropped — Auto-Reconnecting in {delay_secs}s (attempt #{reconnect_attempt})..."
                        ));
                        self.bus.hud_notice(format!("Reconnecting in {delay_secs}s..."));
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(delay_secs)) => {}
                            _ = self.stop_notify.notified() => {
                                self.set_state(StreamState::Offline);
                                break;
                            }
                        }
                        if self.is_stopping() {
                            self.set_state(StreamState::Offline);
                            break;
                        }
                        continue;
                    }
                    let err_msg = last_error
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "FFmpeg exited unexpectedly (see log)".into());
                    self.bus.hud_notice(format!("Stream error: {err_msg}"));
                    self.set_state(StreamState::Error(err_msg));
                    break;
                }
            }
        }
        self.running.store(false, Ordering::SeqCst);
        self.bus.log("Stream stopped");
    }
}

#[async_trait]
impl StreamBackend for FfmpegBackend {
    async fn start(&self, config: &AppConfig) -> anyhow::Result<()> {
        let i = &self.inner;
        if let Err(msg) = config.validate_stream_keys() {
            i.bus.log(format!("ERROR: {msg}"));
            anyhow::bail!(msg);
        }
        if i.running.swap(true, Ordering::SeqCst) {
            anyhow::bail!("stream is already running");
        }
        i.stop_requested.store(false, Ordering::SeqCst);
        *i.stats.lock().unwrap() = StreamStats::default();
        i.set_state(StreamState::Starting);
        tokio::spawn(i.clone().supervise(config.clone()));
        Ok(())
    }

    async fn stop(&self) -> anyhow::Result<()> {
        let i = &self.inner;
        if !i.running.load(Ordering::SeqCst) {
            return Ok(());
        }
        i.stop_requested.store(true, Ordering::SeqCst);
        i.set_state(StreamState::Stopping);
        i.stop_notify.notify_one();
        let deadline = Instant::now() + Duration::from_secs(6);
        while i.running.load(Ordering::SeqCst) && Instant::now() < deadline {
            // notify_one stores a permit, but re-notify in case the child was mid-spawn.
            i.stop_notify.notify_one();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if i.running.load(Ordering::SeqCst) {
            self.force_stop_sync();
        }
        Ok(())
    }

    fn status(&self) -> StreamState {
        self.inner.state.lock().unwrap().clone()
    }

    fn stats(&self) -> StreamStats {
        self.inner.stats.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> AppConfig {
        AppConfig { stream_key: "live_key".into(), ..Default::default() }
    }

    #[test]
    fn gdigrab_defaults() {
        let a = build_ffmpeg_args(&cfg(), None);
        let j = a.join(" ");
        assert!(j.contains("-f gdigrab -framerate 60"));
        assert!(j.contains("anullsrc"));
        assert!(j.contains("-c:v h264_nvenc"));
        assert!(j.ends_with("rtmp://live.twitch.tv/app/live_key?bandwidthtest=true"));
        assert!(j.contains("-map 1:a:0"));
    }

    #[test]
    fn ddagrab_audio_and_no_bandwidth() {
        let mut c = cfg();
        c.capture_backend = CaptureBackend::DdaGrab;
        c.capture_monitor = 1;
        c.bandwidth_test = false;
        c.audio_device = Some("Mic".into());
        c.audio_bitrate_kbps = 320;
        let j = build_ffmpeg_args(&c, Some(EncoderKind::X264)).join(" ");
        assert!(j.contains("ddagrab=output_idx=1:framerate=60"));
        assert!(j.contains("-map [vout] -map 0:a:0"));
        assert!(j.contains("-i audio=Mic"));
        assert!(j.contains("-b:a 320k"));
        assert!(j.contains("libx264"));
        assert!(j.ends_with("live_key"));
    }

    #[test]
    fn window_capture_and_mic_mute() {
        let mut c = cfg();
        c.capture_window = "Game Window".into();
        c.audio_device = Some("Mic".into());
        c.mic_muted = true;
        let j = build_ffmpeg_args(&c, None).join(" ");
        assert!(j.contains("-i title=Game Window"));
        assert!(j.contains("anullsrc"));
        assert!(!j.contains("audio=Mic"));
    }

    #[test]
    fn kick_youtube_and_three_way_multistream_tee_args() {
        use streamox_core::StreamDestination;
        let mut c = cfg();
        c.bandwidth_test = false;
        c.kick_stream_key = "sk_kick_secret".into();
        c.youtube_stream_key = "yt_live_secret".into();
        c.stream_destination = StreamDestination::Kick;
        let kick_args = build_ffmpeg_args(&c, None).join(" ");
        assert!(kick_args.contains("-f flv"));
        assert!(kick_args.contains("rtmps://fa723fc1b171.global-contribute.live-video.net/app/sk_kick_secret"));
        assert!(!kick_args.contains("live_key"));

        c.stream_destination = StreamDestination::YouTube;
        let yt_args = build_ffmpeg_args(&c, None).join(" ");
        assert!(yt_args.contains("-f flv"));
        assert!(yt_args.contains("rtmp://a.rtmp.youtube.com/live2/yt_live_secret"));
        assert!(!yt_args.contains("sk_kick_secret"));

        // 3-way multistream: Twitch + Kick + YouTube via tee muxer
        c.stream_destination = StreamDestination::Multistream;
        c.multistream_twitch = true;
        c.multistream_kick = true;
        c.multistream_youtube = true;
        let tee_args = build_ffmpeg_args(&c, None).join(" ");
        assert!(tee_args.contains("-flags +global_header -f tee"));
        assert!(tee_args.contains("rtmp://live.twitch.tv/app/live_key"));
        assert!(tee_args.contains("sk_kick_secret"));
        assert!(tee_args.contains("rtmp://a.rtmp.youtube.com/live2/yt_live_secret"));
        // 3 targets -> 2 pipe separators in the tee spec
        let tee_spec = build_ffmpeg_args(&c, None).pop().unwrap();
        assert_eq!(tee_spec.matches('|').count(), 2);
    }

    #[test]
    fn compositor_overlay_filter_complex_args() {
        let mut c = cfg();
        c.composite_overlays_into_stream = true;
        let ov_path = std::path::Path::new("overlay_compositor.png");
        let args = build_ffmpeg_args_with_overlay(&c, Some(EncoderKind::X264), Some(ov_path));
        assert!(args.iter().any(|s| s == "overlay_compositor.png"));
        let fc = args.iter().find(|s| s.contains("overlay=0:0")).unwrap();
        assert!(fc.contains("[base][ov]overlay=0:0"));
    }

    #[test]
    fn named_pipe_audio_and_secret_redaction_args() {
        let mut c = cfg();
        c.kick_stream_key = "kick_super_secret".into();
        c.youtube_stream_key = "yt_super_secret".into();
        let args = build_ffmpeg_args_with_pipes(
            &c,
            Some(EncoderKind::X264),
            None,
            Some(r"\\.\pipe\streamox_audio_stream_live_42"),
        );
        let j = args.join(" ");
        assert!(j.contains(r"-f s16le -ar 48000 -ac 2 -i \\.\pipe\streamox_audio_stream_live_42"));
        let pipe_tail = j.split("-f s16le").nth(1).unwrap_or("");
        assert!(
            !pipe_tail.contains("-thread_queue_size"),
            "FFmpeg 9+ rejects -thread_queue_size on named pipe audio inputs"
        );
        assert!(j.contains("-ar 48000 -ac 2"));
        assert!(!j.contains("anullsrc"));

        let redacted = redact_ffmpeg_args(&args, &c);
        assert!(!redacted.contains("live_key"));
        assert!(!redacted.contains("kick_super_secret"));
        assert!(!redacted.contains("yt_super_secret"));
        assert!(redacted.contains("***"));
    }

    #[test]
    fn broadcast_cbr_gop_and_slash_sanitization_for_twitch_kick_youtube() {
        use streamox_core::StreamDestination;

        // 30 FPS -> 2-second keyframe interval = 60, CBR bufsize = 2x bitrate, explicit yuv420p & aac 160k 48kHz stereo
        let mut c = AppConfig {
            fps: 30,
            bitrate_kbps: 4500,
            audio_bitrate_kbps: 160,
            bandwidth_test: false,
            stream_key: "/live_twitch_abc/".trim_end_matches('/').into(),
            kick_stream_url: "rtmps://fa723fc1b171.global-contribute.live-video.net/app///".into(),
            kick_stream_key: "///sk_kick_xyz".into(),
            youtube_rtmp_url: "rtmp://a.rtmp.youtube.com/live2/".into(),
            youtube_stream_key: "/yt_key_999".into(),
            ..Default::default()
        };

        // Twitch rtmp://
        c.stream_destination = StreamDestination::Twitch;
        let tw = build_ffmpeg_args(&c, Some(EncoderKind::X264));
        let tw_s = tw.join(" ");
        assert!(tw_s.contains("-pix_fmt yuv420p"));
        assert!(tw_s.contains("-g 60 -keyint_min 60"));
        assert!(tw_s.contains("-b:v 4500k -maxrate 4500k -bufsize 9000k"));
        assert!(tw_s.contains("-c:a aac -b:a 160k -ar 48000 -ac 2"));
        assert!(tw_s.contains("-f flv"));
        assert!(tw_s.ends_with("rtmp://live.twitch.tv/app/live_twitch_abc"));
        assert!(!tw_s.contains("app//live_twitch_abc"));

        // Kick rtmps://
        c.fps = 60;
        c.stream_destination = StreamDestination::Kick;
        let kk = build_ffmpeg_args(&c, Some(EncoderKind::Nvenc));
        let kk_s = kk.join(" ");
        assert!(kk_s.contains("-g 120 -keyint_min 120"));
        assert!(kk_s.ends_with("rtmps://fa723fc1b171.global-contribute.live-video.net/app/sk_kick_xyz"));
        assert!(!kk_s.contains("app//sk_kick_xyz"));
        assert!(!redact_ffmpeg_args(&kk, &c).contains("sk_kick_xyz"));

        // YouTube rtmp://
        c.stream_destination = StreamDestination::YouTube;
        let yt = build_ffmpeg_args(&c, Some(EncoderKind::X264));
        let yt_s = yt.join(" ");
        assert!(yt_s.contains("-preset veryfast -tune zerolatency"));
        assert!(yt_s.ends_with("rtmp://a.rtmp.youtube.com/live2/yt_key_999"));
        assert!(!yt_s.contains("live2//yt_key_999"));
        assert!(!redact_ffmpeg_args(&yt, &c).contains("yt_key_999"));
    }

    #[test]
    fn mixed_dual_monitor_streaming_bounds_and_negative_offsets() {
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

        // Monitor 1 (Primary 1920x1080 at 0,0)
        let mut c1 = cfg();
        c1.capture_monitor = 0;
        let a1 = build_ffmpeg_args_for_monitors(&c1, Some(EncoderKind::X264), None, None, &monitors);
        let i1 = a1.iter().position(|x| x == "desktop").expect("desktop input");
        assert_eq!(
            &a1[i1 - 7..=i1],
            &["-offset_x", "0", "-offset_y", "0", "-video_size", "1920x1080", "-i", "desktop"]
        );

        // Monitor 2 (Vertical 1080x1920 at -1080,-300)
        let mut c2 = cfg();
        c2.capture_monitor = 1;
        let a2 = build_ffmpeg_args_for_monitors(&c2, Some(EncoderKind::X264), None, None, &monitors);
        let i2 = a2.iter().position(|x| x == "desktop").expect("desktop input");
        assert_eq!(
            &a2[i2 - 7..=i2],
            &["-offset_x", "-1080", "-offset_y", "-300", "-video_size", "1080x1920", "-i", "desktop"]
        );

        // Invalid monitor index falls back strictly to Primary, NEVER bare `-i desktop`
        let mut c_bad = cfg();
        c_bad.capture_monitor = 9;
        let ab = build_ffmpeg_args_for_monitors(&c_bad, Some(EncoderKind::X264), None, None, &monitors);
        let ib = ab.iter().position(|x| x == "desktop").expect("desktop input");
        assert_eq!(
            &ab[ib - 7..=ib],
            &["-offset_x", "0", "-offset_y", "0", "-video_size", "1920x1080", "-i", "desktop"]
        );
    }

    #[test]
    fn low_ram_ffmpeg_streaming_args_for_nvenc_and_x264() {
        let c = cfg();
        let nv = build_ffmpeg_args(&c, Some(EncoderKind::Nvenc));
        let nv_s = nv.join(" ");
        assert!(
            !nv_s.contains("-thread_queue_size"),
            "gdigrab must NOT receive -thread_queue_size (Windows FFmpeg rejects it on desktop): {nv_s}"
        );
        assert!(
            !nv_s.contains("-probesize") && !nv_s.contains("-analyzeduration"),
            "gdigrab input options must stay clean and minimal: {nv_s}"
        );
        assert!(nv_s.contains("-rc-lookahead 0"), "missing NVENC -rc-lookahead 0: {nv_s}");
        assert!(nv_s.contains("-max_muxing_queue_size 128"), "missing -max_muxing_queue_size 128: {nv_s}");

        let x2 = build_ffmpeg_args(&c, Some(EncoderKind::X264));
        let x2_s = x2.join(" ");
        assert!(!x2_s.contains("-thread_queue_size"));
        assert!(x2_s.contains("-tune zerolatency"));
        assert!(x2_s.contains("-threads 4"));
        assert!(x2_s.contains("-max_muxing_queue_size 128"));
    }

    #[test]
    fn ffmpeg_all_input_options_strictly_precede_their_i_flag() {
        let mut c = cfg();
        c.composite_overlays_into_stream = true;
        let ov_path = std::path::Path::new("overlay_compositor.png");
        let args = build_ffmpeg_args_with_pipes(
            &c,
            Some(EncoderKind::Nvenc),
            Some(ov_path),
            Some(r"\\.\pipe\streamox_audio_live_test"),
        );

        let i_positions: Vec<usize> = args
            .iter()
            .enumerate()
            .filter_map(|(idx, tok)| if tok == "-i" { Some(idx) } else { None })
            .collect();
        assert_eq!(i_positions.len(), 3, "expected video + audio + overlay -i inputs: {args:?}");
        let video_i = i_positions[0];
        let audio_i = i_positions[1];
        let ov_i = i_positions[2];
        let output_start = ov_i + 2;

        // Every input-only option for input 1 (gdigrab) must strictly precede video_i
        for flag in ["-framerate", "-offset_x", "-offset_y", "-video_size", "-draw_mouse"] {
            let pos = args[..video_i]
                .iter()
                .position(|t| t == flag)
                .unwrap_or_else(|| panic!("expected {flag} strictly before first -i in {args:?}"));
            assert!(pos < video_i);
        }

        // Input 2 (audio pipe) options must lie strictly between video_i+2 and audio_i
        let audio_slice = &args[video_i + 2..audio_i];
        assert!(audio_slice.windows(2).any(|w| w == ["-f", "s16le"]));
        assert!(audio_slice.windows(2).any(|w| w == ["-ar", "48000"]));
        assert!(audio_slice.windows(2).any(|w| w == ["-ac", "2"]));

        // Input 3 (overlay PNG) options must lie strictly between audio_i+2 and ov_i
        let ov_slice = &args[audio_i + 2..ov_i];
        assert!(ov_slice.windows(2).any(|w| w == ["-loop", "1"]));

        // Output section (after last -i) must NEVER contain input-only flags
        let output_slice = &args[output_start..];
        for forbidden in [
            "-probesize",
            "-analyzeduration",
            "-thread_queue_size",
            "-offset_x",
            "-offset_y",
            "-video_size",
            "-draw_mouse",
            "-loop",
            "-i",
        ] {
            assert!(
                !output_slice.iter().any(|t| t == forbidden),
                "input-only flag {forbidden} leaked into output section: {output_slice:?}"
            );
        }
        // And output muxer queue size must strictly be in the output section
        assert!(output_slice.windows(2).any(|w| w == ["-max_muxing_queue_size", "128"]));
        // Never emit -thread_queue_size on gdigrab or named pipes
        assert!(!args.iter().any(|t| t == "-thread_queue_size"));
    }

    #[test]
    #[ignore = "Live end-to-end test invoking real ffmpeg.exe against primary display -> NUL"]
    fn live_test_a_real_ffmpeg_stream_3s_to_null() {
        let mut c = AppConfig {
            stream_key: "live_selftest_secret".into(),
            bandwidth_test: false,
            composite_overlays_into_stream: false,
            fps: 30,
            bitrate_kbps: 4500,
            encoder: crate::detect_best_hardware_encoder(),
            ..Default::default()
        };
        c.audio_device = None;
        let mut args = build_ffmpeg_args_with_pipes(&c, Some(c.encoder), None, None);
        // Replace final RTMP URL with Windows NUL sink and cap duration to 3s right before `-f flv`
        let flv_pos = args
            .iter()
            .rposition(|t| t == "-f")
            .expect("expected -f flv in production stream args");
        args.pop(); // remove rtmp URL
        args.push(if cfg!(windows) { "NUL".into() } else { "/dev/null".into() });
        args.insert(flv_pos, "3".into());
        args.insert(flv_pos, "-t".into());

        println!("EXE: {}", resolve_ffmpeg_exe_display());
        println!("SANITIZED STREAM CMD: {}", redact_ffmpeg_args(&args, &c));

        let out = std::process::Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .expect("failed to execute real ffmpeg.exe");
        let stderr = String::from_utf8_lossy(&out.stderr);
        println!("FFMPEG STREAM EXIT: {:?}", out.status.code());
        println!("FFMPEG STREAM STDERR:\n{stderr}");

        assert!(
            out.status.success(),
            "Real ffmpeg.exe stream failed (exit {:?}):\n{stderr}",
            out.status.code()
        );
        assert!(
            !stderr.contains("Invalid argument") && !stderr.contains("cannot be applied to input url"),
            "Unexpected FFmpeg option error:\n{stderr}"
        );
        assert!(
            stderr.contains("frame="),
            "Expected encoded frame progress in FFmpeg output:\n{stderr}"
        );
    }
}
