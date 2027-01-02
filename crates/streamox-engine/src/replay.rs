//! Circular FFmpeg Replay Buffer & Chat-Spike "Hype Detector" Auto-Clipper.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use streamox_core::{AppConfig, CaptureBackend, EventBus};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SEGMENT_SECS: u32 = 5;

/// Configuration for the Hype Detector auto-clipper.
#[derive(Debug, Clone)]
pub struct HypeConfig {
    pub enabled: bool,
    pub spike_multiplier: f32,
    pub min_mps: f32,
    pub keyword_threshold: usize,
    pub cooldown_secs: u64,
    pub keywords: Vec<String>,
}

impl Default for HypeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            spike_multiplier: 3.0,
            min_mps: 1.5,
            keyword_threshold: 4,
            cooldown_secs: 90,
            keywords: ["CLIP", "WTF", "LUL", "GG", "INSANE", "CLUTCH"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

/// Rolling chat messages-per-second + keyword spike detector.
pub struct HypeDetector {
    msg_times: VecDeque<Instant>,
    keyword_times: VecDeque<Instant>,
    last_trigger: Option<Instant>,
}

impl Default for HypeDetector {
    fn default() -> Self {
        Self {
            msg_times: VecDeque::with_capacity(256),
            keyword_times: VecDeque::with_capacity(64),
            last_trigger: None,
        }
    }
}

impl HypeDetector {
    /// Records an incoming chat message and returns `Some(reason)` if a hype spike is detected.
    pub fn observe(&mut self, text: &str, now: Instant, cfg: &HypeConfig) -> Option<String> {
        if !cfg.enabled {
            return None;
        }
        self.msg_times.push_back(now);
        let upper = text.to_uppercase();
        let matched_kw = cfg
            .keywords
            .iter()
            .find(|k| !k.trim().is_empty() && upper.contains(&k.trim().to_uppercase()));
        if matched_kw.is_some() {
            self.keyword_times.push_back(now);
        }

        // Trim windows: 60s baseline for all msgs, 10s window for keywords
        while let Some(&front) = self.msg_times.front() {
            if now.saturating_duration_since(front) > Duration::from_secs(60) {
                self.msg_times.pop_front();
            } else {
                break;
            }
        }
        while let Some(&front) = self.keyword_times.front() {
            if now.saturating_duration_since(front) > Duration::from_secs(10) {
                self.keyword_times.pop_front();
            } else {
                break;
            }
        }

        // Cooldown guard
        if let Some(last) = self.last_trigger {
            if now.saturating_duration_since(last) < Duration::from_secs(cfg.cooldown_secs.max(10)) {
                return None;
            }
        }

        // Recent 10s MPS vs 60s baseline MPS
        let recent_count = self
            .msg_times
            .iter()
            .filter(|&&t| now.saturating_duration_since(t) <= Duration::from_secs(10))
            .count();
        let recent_mps = recent_count as f32 / 10.0;
        let baseline_count = self.msg_times.len().saturating_sub(recent_count);
        let baseline_mps = (baseline_count as f32 / 50.0).max(0.25);

        let kw_hits = self.keyword_times.len();
        if kw_hits >= cfg.keyword_threshold.max(2) {
            self.last_trigger = Some(now);
            return Some(format!("Keyword hype ({kw_hits} triggers in 10s)"));
        }
        if recent_mps >= cfg.min_mps && recent_mps >= baseline_mps * cfg.spike_multiplier {
            self.last_trigger = Some(now);
            return Some(format!("Chat spike ({recent_mps:.1} msg/s vs {baseline_mps:.1} baseline)"));
        }
        None
    }
}

struct ReplayInner {
    running: AtomicBool,
    pid: AtomicU32,
    stop_notify: Notify,
    ring_dir: PathBuf,
    clips_dir: PathBuf,
    bus: EventBus,
}

/// Lightweight FFmpeg segment ring-buffer recording the last 45–60 seconds into rolling `.ts` chunks.
#[derive(Clone)]
pub struct ReplayBuffer {
    inner: Arc<ReplayInner>,
}

impl ReplayBuffer {
    pub fn new(bus: EventBus) -> Self {
        Self {
            inner: Arc::new(ReplayInner {
                running: AtomicBool::new(false),
                pid: AtomicU32::new(0),
                stop_notify: Notify::new(),
                ring_dir: PathBuf::from("clips").join(".replay_ring"),
                clips_dir: PathBuf::from("clips"),
                bus,
            }),
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner.running.load(Ordering::SeqCst)
    }

    pub fn start(&self, config: &AppConfig, duration_secs: u32) -> anyhow::Result<()> {
        let i = &self.inner;
        if i.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        std::fs::create_dir_all(&i.ring_dir)?;
        std::fs::create_dir_all(&i.clips_dir)?;

        // Clean stale segments from prior sessions
        if let Ok(rd) = std::fs::read_dir(&i.ring_dir) {
            for e in rd.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }

        let wrap = (duration_secs.clamp(15, 180) / SEGMENT_SECS).max(3) + 1;
        let pattern = i.ring_dir.join("seg_%03d.ts");
        let (w, h) = config.resolution.dimensions();
        let fps = config.fps.clamp(24, 60);

        let mut args: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-y".into(),
        ];
        match config.capture_backend {
            CaptureBackend::GdiGrab => {
                let win = config.capture_window.trim();
                if win.is_empty() {
                    let mon = crate::monitors::resolve_active_monitor(config.capture_monitor);
                    args.extend(crate::monitors::gdigrab_desktop_args(fps, &mon));
                } else {
                    args.extend([
                        "-f".into(),
                        "gdigrab".into(),
                        "-framerate".into(),
                        fps.to_string(),
                        "-draw_mouse".into(),
                        "1".into(),
                        "-i".into(),
                        format!("title={win}"),
                    ]);
                }
            }
            CaptureBackend::DdaGrab => {
                args.extend([
                    "-filter_complex".into(),
                    format!(
                        "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1,hwdownload,format=bgra,scale={w}:{h}:flags=fast_bilinear,format=yuv420p[vout]",
                        config.capture_monitor
                    ),
                    "-map".into(),
                    "[vout]".into(),
                ]);
            }
        }

        if matches!(config.capture_backend, CaptureBackend::GdiGrab) {
            args.extend([
                "-vf".into(),
                format!("scale={w}:{h}:flags=fast_bilinear,format=yuv420p"),
            ]);
        }

        match config.encoder {
            streamox_core::EncoderKind::Nvenc => args.extend([
                "-c:v".into(), "h264_nvenc".into(),
                "-preset".into(), "p4".into(),
                "-tune".into(), "ll".into(),
                "-rc-lookahead".into(), "0".into(),
                "-bf".into(), "0".into(),
            ]),
            streamox_core::EncoderKind::Amf => args.extend([
                "-c:v".into(), "h264_amf".into(),
                "-usage".into(), "lowlatency".into(),
                "-quality".into(), "speed".into(),
            ]),
            streamox_core::EncoderKind::Qsv => args.extend([
                "-c:v".into(), "h264_qsv".into(),
                "-preset".into(), "veryfast".into(),
                "-look_ahead".into(), "0".into(),
            ]),
            streamox_core::EncoderKind::X264 => args.extend([
                "-c:v".into(), "libx264".into(),
                "-preset".into(), "veryfast".into(),
                "-tune".into(), "zerolatency".into(),
            ]),
        }
        args.extend([
            "-b:v".into(),
            format!("{}k", config.bitrate_kbps.clamp(2500, 8000)),
            "-g".into(),
            (fps * 2).to_string(),
            "-f".into(),
            "segment".into(),
            "-segment_time".into(),
            SEGMENT_SECS.to_string(),
            "-segment_wrap".into(),
            wrap.to_string(),
            "-reset_timestamps".into(),
            "1".into(),
            pattern.to_string_lossy().to_string(),
        ]);

        let inner = i.clone();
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
                    inner.bus.log(format!("Replay Buffer failed to start: {e}"));
                    inner.running.store(false, Ordering::SeqCst);
                    return;
                }
            };
            inner.pid.store(child.id().unwrap_or(0), Ordering::SeqCst);
            inner.bus.log(format!("Replay Buffer active ({duration_secs}s ring -> clips/)"));
            let mut stdin = child.stdin.take();

            tokio::select! {
                _ = child.wait() => {}
                _ = inner.stop_notify.notified() => {
                    if let Some(si) = stdin.as_mut() {
                        let _ = si.write_all(b"q\n").await;
                        let _ = si.flush().await;
                        let _ = si.shutdown().await;
                    }
                    if tokio::time::timeout(Duration::from_secs(2), child.wait()).await.is_err() {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                    }
                }
            }
            inner.pid.store(0, Ordering::SeqCst);
            inner.running.store(false, Ordering::SeqCst);
        });

        Ok(())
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
    }
}

impl Drop for ReplayBuffer {
    fn drop(&mut self) {
        if Arc::strong_count(&self.inner) == 1 {
            self.force_stop_sync();
        }
    }
}

impl ReplayBuffer {

    /// Concatenates the current rolling `.ts` segments (lossless `-c copy`) into `clips/StreamOx_{tag}_YYYY-MM-DD_HH-MM-SS.mp4`.
    pub async fn save_clip(&self, tag: &str) -> anyhow::Result<PathBuf> {
        std::fs::create_dir_all(&self.inner.clips_dir)?;
        let mut segs: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.inner.ring_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("ts") {
                    if let Ok(meta) = e.metadata() {
                        if meta.len() > 1024 {
                            let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                            segs.push((mtime, p));
                        }
                    }
                }
            }
        }
        anyhow::ensure!(
            !segs.is_empty(),
            "Replay buffer has no recorded segments yet. Enable Replay Buffer first."
        );
        segs.sort_by_key(|(t, _)| *t);

        let ts = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let out_path = self
            .inner
            .clips_dir
            .join(format!("StreamOx_{tag}_{ts}.mp4"));
        let list_path = self.inner.ring_dir.join("concat.txt");

        let mut list_content = String::new();
        for (_, seg) in &segs {
            let abs = std::fs::canonicalize(seg).unwrap_or_else(|_| seg.clone());
            let clean = abs.to_string_lossy().replace('\\', "/");
            let clean = clean.strip_prefix("//?/").unwrap_or(&clean);
            list_content.push_str(&format!("file '{clean}'\n"));
        }
        std::fs::write(&list_path, list_content)?;

        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &list_path.to_string_lossy(),
            "-c",
            "copy",
            "-movflags",
            "+faststart",
            &out_path.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = cmd.output().await?;
        anyhow::ensure!(
            out.status.success(),
            "FFmpeg clip concat failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(out_path)
    }

    /// Generates a ready-to-upload 1080x1920 (`9:16` Vertical Shorts/TikTok) clip from `src_mp4`,
    /// stacking the top webcam crop above centered gameplay!
    pub async fn export_vertical_9_16_clip(&self, src_mp4: &Path) -> anyhow::Result<PathBuf> {
        let vert_dir = self.inner.clips_dir.join("vertical");
        std::fs::create_dir_all(&vert_dir)?;
        let fname = src_mp4
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("StreamOx_vertical.mp4");
        let out_path = vert_dir.join(format!("9x16_{fname}"));

        // Split input into top webcam/corner crop (1080x640) + centered gameplay (1080x1280) -> vstack 1080x1920
        let filter = concat!(
            "[0:v]split=2[cam][game];",
            "[cam]crop=iw*0.38:ih*0.38:iw*0.60:ih*0.58,scale=1080:640:force_original_aspect_ratio=increase,crop=1080:640[top];",
            "[game]crop=ih*0.84375:ih:(iw-ih*0.84375)/2:0,scale=1080:1280[bot];",
            "[top][bot]vstack=inputs=2[v]"
        );

        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            &src_mp4.to_string_lossy(),
            "-filter_complex",
            filter,
            "-map",
            "[v]",
            "-map",
            "0:a?",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "21",
            "-c:a",
            "aac",
            "-movflags",
            "+faststart",
            &out_path.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = cmd.output().await?;
        anyhow::ensure!(
            out.status.success(),
            "Vertical 9:16 FFmpeg export failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(out_path)
    }
}

pub fn clips_dir() -> &'static Path {
    Path::new("clips")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hype_detector_triggers_on_keywords_and_respects_cooldown() {
        let mut det = HypeDetector::default();
        let cfg = HypeConfig { keyword_threshold: 3, cooldown_secs: 60, ..Default::default() };
        let t0 = Instant::now();
        assert!(det.observe("OMG CLIP THAT", t0, &cfg).is_none());
        assert!(det.observe("WTF INSANE", t0 + Duration::from_secs(1), &cfg).is_none());
        assert!(det.observe("LUL CLUTCH", t0 + Duration::from_secs(2), &cfg).is_some());
        // Cooldown prevents duplicate triggers
        assert!(det.observe("CLIP CLIP CLIP", t0 + Duration::from_secs(5), &cfg).is_none());
    }
}
