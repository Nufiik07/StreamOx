//! Lightweight background webcam capture (`dshow`) + RGBA flip/zoom/brightness/contrast/Chroma Key pipeline.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncReadExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const WEBCAM_W: u32 = 640;
pub const WEBCAM_H: u32 = 360;

#[derive(Debug, Clone)]
pub struct WebcamFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WebcamLutPreset {
    #[default]
    Natural,
    CinematicWarm,
    CoolStudio,
    EsportsCrisp,
    CyberNeon,
    NoirBw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WebcamResolutionPreset {
    #[default]
    Auto,
    P1080Fps60,
    P1080Fps30,
    P720Fps60,
    P720Fps30,
    P480Fps30,
}

impl WebcamResolutionPreset {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::P1080Fps60,
        Self::P1080Fps30,
        Self::P720Fps60,
        Self::P720Fps30,
        Self::P480Fps30,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Camera Default)",
            Self::P1080Fps60 => "1920×1080 @ 60 FPS",
            Self::P1080Fps30 => "1920×1080 @ 30 FPS",
            Self::P720Fps60 => "1280×720 @ 60 FPS",
            Self::P720Fps30 => "1280×720 @ 30 FPS",
            Self::P480Fps30 => "640×480 @ 30 FPS",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "1080p60" | "1920x1080@60" => Self::P1080Fps60,
            "1080p30" | "1920x1080@30" => Self::P1080Fps30,
            "720p60" | "1280x720@60" => Self::P720Fps60,
            "720p30" | "1280x720@30" => Self::P720Fps30,
            "480p30" | "640x480@30" => Self::P480Fps30,
            _ => Self::Auto,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::P1080Fps60 => "1080p60",
            Self::P1080Fps30 => "1080p30",
            Self::P720Fps60 => "720p60",
            Self::P720Fps30 => "720p30",
            Self::P480Fps30 => "480p30",
        }
    }

    pub fn video_size_and_fps(self) -> Option<(&'static str, u32)> {
        match self {
            Self::Auto => None,
            Self::P1080Fps60 => Some(("1920x1080", 60)),
            Self::P1080Fps30 => Some(("1920x1080", 30)),
            Self::P720Fps60 => Some(("1280x720", 60)),
            Self::P720Fps30 => Some(("1280x720", 30)),
            Self::P480Fps30 => Some(("640x480", 30)),
        }
    }
}

/// Builds FFmpeg `dshow` arguments supporting Logitech, Elgato, Razer, laptop & virtual cameras.
/// Automatically handles MJPEG/NV12/YUY2 -> RGBA decoding, with a clean `Auto` fallback if a
/// camera rejects explicit `-video_size` / `-framerate`.
pub fn build_webcam_ffmpeg_args(
    device_name: &str,
    preset: WebcamResolutionPreset,
    fallback_auto: bool,
) -> Vec<String> {
    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".into(),
        "error".into(),
        "-f".into(),
        "dshow".into(),
        "-rtbufsize".into(),
        "64M".into(),
    ];
    if !fallback_auto {
        if let Some((vsize, fps)) = preset.video_size_and_fps() {
            args.extend([
                "-video_size".into(),
                vsize.into(),
                "-framerate".into(),
                fps.to_string(),
            ]);
        }
    }
    args.extend([
        "-i".into(),
        format!("video={}", device_name.trim()),
        "-vf".into(),
        format!("scale={WEBCAM_W}:{WEBCAM_H}:flags=fast_bilinear"),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "pipe:1".into(),
    ]);
    args
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WebcamEffectParams {
    pub flip_h: bool,
    pub flip_v: bool,
    pub zoom: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub chroma_key_enabled: bool,
    pub chroma_rgb: [u8; 3],
    pub chroma_similarity: f32,
    pub chroma_smoothness: f32,
    pub lut_preset: WebcamLutPreset,
    pub lut_intensity: f32,
    pub edge_blur_enabled: bool,
    pub edge_blur_radius: f32,
    pub edge_blur_strength: f32,
}

impl Default for WebcamEffectParams {
    fn default() -> Self {
        Self {
            flip_h: true,
            flip_v: false,
            zoom: 1.0,
            brightness: 0.0,
            contrast: 1.0,
            chroma_key_enabled: false,
            chroma_rgb: [0x00, 0xFF, 0x00],
            chroma_similarity: 0.34,
            chroma_smoothness: 0.12,
            lut_preset: WebcamLutPreset::Natural,
            lut_intensity: 0.75,
            edge_blur_enabled: false,
            edge_blur_radius: 0.55,
            edge_blur_strength: 0.65,
        }
    }
}

/// Real-time 1-click LUT-style RGB color grading with adjustable `intensity` (`0.0..=1.0`).
#[inline]
pub fn apply_lut_pixel(r: u8, g: u8, b: u8, preset: WebcamLutPreset, intensity: f32) -> (u8, u8, u8) {
    let mix = intensity.clamp(0.0, 1.0);
    if preset == WebcamLutPreset::Natural || mix <= 0.001 {
        return (r, g, b);
    }
    let rf = r as f32;
    let gf = g as f32;
    let bf = b as f32;
    let (tr, tg, tb) = match preset {
        WebcamLutPreset::Natural => (rf, gf, bf),
        WebcamLutPreset::CinematicWarm => (
            (rf * 1.12 + 10.0).min(255.0),
            (gf * 1.03 + 3.0).min(255.0),
            (bf * 0.86).min(255.0),
        ),
        WebcamLutPreset::CoolStudio => (
            (rf * 0.90).min(255.0),
            (gf * 1.01 + 2.0).min(255.0),
            (bf * 1.14 + 10.0).min(255.0),
        ),
        WebcamLutPreset::EsportsCrisp => {
            let luma = 0.299 * rf + 0.587 * gf + 0.114 * bf;
            let sat = 1.24;
            let c = 1.10;
            (
                (((luma + (rf - luma) * sat) - 128.0) * c + 128.0).clamp(0.0, 255.0),
                (((luma + (gf - luma) * sat) - 128.0) * c + 128.0).clamp(0.0, 255.0),
                (((luma + (bf - luma) * sat) - 128.0) * c + 128.0).clamp(0.0, 255.0),
            )
        }
        WebcamLutPreset::CyberNeon => (
            (rf * 1.10 + 14.0).min(255.0),
            (gf * 0.88 + 6.0).min(255.0),
            (bf * 1.22 + 18.0).min(255.0),
        ),
        WebcamLutPreset::NoirBw => {
            let luma = (0.299 * rf + 0.587 * gf + 0.114 * bf - 128.0) * 1.18 + 128.0;
            let v = luma.clamp(0.0, 255.0);
            (v, v, v)
        }
    };
    let or = (rf + (tr - rf) * mix).clamp(0.0, 255.0).round() as u8;
    let og = (gf + (tg - gf) * mix).clamp(0.0, 255.0).round() as u8;
    let ob = (bf + (tb - bf) * mix).clamp(0.0, 255.0).round() as u8;
    (or, og, ob)
}

fn rgb_to_cb_cr(r: u8, g: u8, b: u8) -> (f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let cb = -0.168736 * rf - 0.331264 * gf + 0.5 * bf;
    let cr = 0.5 * rf - 0.418688 * gf - 0.081312 * bf;
    (cb, cr)
}

/// Applies horizontal mirror, center zoom/crop, brightness/contrast, and smooth Chroma Key masking
/// into caller-owned reusable `out` and `blur_scratch` buffers (ZERO per-frame heap allocations).
pub fn process_webcam_frame_into(
    width: u32,
    height: u32,
    src_rgba: &[u8],
    params: WebcamEffectParams,
    out: &mut Vec<u8>,
    blur_scratch: &mut Vec<u8>,
) {
    let w = width as usize;
    let h = height as usize;
    let needed = w * h * 4;
    if src_rgba.len() < needed || w == 0 || h == 0 {
        out.clear();
        out.extend_from_slice(src_rgba);
        return;
    }

    if out.len() != needed {
        out.resize(needed, 0);
    }
    let zoom = params.zoom.clamp(1.0, 3.0);
    let bright = params.brightness.clamp(-0.5, 0.5) * 255.0;
    let contrast = params.contrast.clamp(0.5, 2.0);
    let (key_cb, key_cr) = rgb_to_cb_cr(params.chroma_rgb[0], params.chroma_rgb[1], params.chroma_rgb[2]);
    let sim = params.chroma_similarity.clamp(0.02, 0.85);
    let smooth = params.chroma_smoothness.clamp(0.01, 0.50);

    let inv_zoom = 1.0 / zoom;
    let half_w = w as f32 * 0.5;
    let half_h = h as f32 * 0.5;

    for y in 0..h {
        let my = if params.flip_v { h - 1 - y } else { y };
        let sy = ((my as f32 - half_h) * inv_zoom + half_h)
            .round()
            .clamp(0.0, (h - 1) as f32) as usize;
        for x in 0..w {
            let mx = if params.flip_h { w - 1 - x } else { x };
            let sx = ((mx as f32 - half_w) * inv_zoom + half_w)
                .round()
                .clamp(0.0, (w - 1) as f32) as usize;
            let si = (sy * w + sx) * 4;
            let di = (y * w + x) * 4;

            let adj = |v: u8| -> u8 {
                let f = ((v as f32 - 128.0) * contrast + 128.0 + bright).clamp(0.0, 255.0);
                f.round() as u8
            };
            let (r, g, b) = apply_lut_pixel(
                adj(src_rgba[si]),
                adj(src_rgba[si + 1]),
                adj(src_rgba[si + 2]),
                params.lut_preset,
                params.lut_intensity,
            );
            let mut a = src_rgba[si + 3];

            if params.chroma_key_enabled {
                let (cb, cr) = rgb_to_cb_cr(r, g, b);
                let dist = ((cb - key_cb).powi(2) + (cr - key_cr).powi(2)).sqrt();
                if dist <= sim {
                    a = 0;
                } else if dist < sim + smooth {
                    let frac = ((dist - sim) / smooth).clamp(0.0, 1.0);
                    a = (a as f32 * frac).round() as u8;
                }
            }

            out[di] = r;
            out[di + 1] = g;
            out[di + 2] = b;
            out[di + 3] = a;
        }
    }

    // Optional lightweight Soft Background Edge Blur & subtle studio vignette outside center focus
    if params.edge_blur_enabled && w >= 4 && h >= 4 {
        let focus_r = params.edge_blur_radius.clamp(0.20, 0.90);
        let strength = params.edge_blur_strength.clamp(0.10, 1.0);
        if blur_scratch.len() != out.len() {
            blur_scratch.resize(out.len(), 0);
        }
        blur_scratch.copy_from_slice(out);
        let blurred = blur_scratch.as_slice();
        let rad: isize = 3;
        for y in 0..h {
            let ny = (y as f32 - half_h) / half_h.max(1.0);
            for x in 0..w {
                let nx = (x as f32 - half_w) / half_w.max(1.0);
                let dist = (nx * nx + ny * ny).sqrt();
                if dist <= focus_r {
                    continue;
                }
                let blend = (((dist - focus_r) / (1.35 - focus_r).max(0.1)) * strength).clamp(0.0, 1.0);
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let mut count = 0u32;
                for dy in [-rad, 0, rad] {
                    let yy = (y as isize + dy).clamp(0, (h - 1) as isize) as usize;
                    for dx in [-rad, 0, rad] {
                        let xx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                        let bi = (yy * w + xx) * 4;
                        sr += blurred[bi] as u32;
                        sg += blurred[bi + 1] as u32;
                        sb += blurred[bi + 2] as u32;
                        count += 1;
                    }
                }
                let di = (y * w + x) * 4;
                let vig = 1.0 - 0.16 * blend;
                let br = (sr / count) as f32 * vig;
                let bg = (sg / count) as f32 * vig;
                let bb = (sb / count) as f32 * vig;
                out[di] = (blurred[di] as f32 + (br - blurred[di] as f32) * blend).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = (blurred[di + 1] as f32 + (bg - blurred[di + 1] as f32) * blend).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = (blurred[di + 2] as f32 + (bb - blurred[di + 2] as f32) * blend).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Applies horizontal mirror, center zoom/crop, brightness/contrast, and smooth Chroma Key masking in RGBA.
pub fn process_webcam_frame(
    width: u32,
    height: u32,
    src_rgba: &[u8],
    params: WebcamEffectParams,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut blur = Vec::new();
    process_webcam_frame_into(width, height, src_rgba, params, &mut out, &mut blur);
    out
}

/// Manages a background FFmpeg `dshow` webcam frame grabber feeding a zero-allocation
/// double-buffered RGBA pool. Automatically cleans up any child FFmpeg process on drop.
#[derive(Clone)]
pub struct WebcamCapture {
    active_device: Arc<Mutex<String>>,
    active_preset: Arc<Mutex<WebcamResolutionPreset>>,
    running: Arc<AtomicBool>,
    pid: Arc<AtomicU32>,
    latest: Arc<Mutex<Option<WebcamFrame>>>,
    recycle: Arc<Mutex<Option<Vec<u8>>>>,
    seq: Arc<AtomicU64>,
}

impl WebcamCapture {
    pub fn new() -> Self {
        Self {
            active_device: Arc::new(Mutex::new(String::new())),
            active_preset: Arc::new(Mutex::new(WebcamResolutionPreset::Auto)),
            running: Arc::new(AtomicBool::new(false)),
            pid: Arc::new(AtomicU32::new(0)),
            latest: Arc::new(Mutex::new(None)),
            recycle: Arc::new(Mutex::new(None)),
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn is_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn active_device(&self) -> String {
        self.active_device.lock().unwrap().clone()
    }

    pub fn latest_frame(&self) -> Option<WebcamFrame> {
        self.latest.lock().unwrap().clone()
    }

    /// Takes ownership of the latest frame with ZERO cloning (return its `rgba` via `recycle_buffer`).
    pub fn take_latest_frame(&self) -> Option<WebcamFrame> {
        self.latest.lock().unwrap().take()
    }

    pub fn recycle_buffer(&self, buf: Vec<u8>) {
        if self.running.load(Ordering::Relaxed) && buf.capacity() >= (WEBCAM_W * WEBCAM_H * 4) as usize {
            *self.recycle.lock().unwrap() = Some(buf);
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.active_device.lock().unwrap().clear();
        *self.latest.lock().unwrap() = None;
        *self.recycle.lock().unwrap() = None;
        let pid = self.pid.swap(0, Ordering::SeqCst);
        if pid != 0 {
            kill_child_pid(pid);
        }
    }

    /// Ensures the capture thread is running for `device_name` with `Auto` resolution preset.
    pub fn ensure_device(&self, device_name: &str) {
        self.ensure_device_with_preset(device_name, WebcamResolutionPreset::Auto);
    }

    /// Ensures the capture thread is running for `device_name` at `preset`, with automatic fallback
    /// to native camera `Auto` format if the hardware rejects the explicit mode.
    pub fn ensure_device_with_preset(&self, device_name: &str, preset: WebcamResolutionPreset) {
        let trimmed = device_name.trim().to_string();
        if trimmed.is_empty() {
            if self.running.load(Ordering::SeqCst) {
                self.stop();
            }
            return;
        }
        {
            let cur = self.active_device.lock().unwrap();
            let cur_p = *self.active_preset.lock().unwrap();
            if *cur == trimmed && cur_p == preset && self.running.load(Ordering::SeqCst) {
                return;
            }
        }
        self.stop();
        *self.active_device.lock().unwrap() = trimmed.clone();
        *self.active_preset.lock().unwrap() = preset;
        self.running.store(true, Ordering::SeqCst);

        let running = self.running.clone();
        let active_dev = self.active_device.clone();
        let pid_slot = self.pid.clone();
        let latest = self.latest.clone();
        let recycle = self.recycle.clone();
        let seq = self.seq.clone();

        tokio::spawn(async move {
            const FRAME_BYTES: usize = (WEBCAM_W as usize) * (WEBCAM_H as usize) * 4;
            // Attempt requested resolution/FPS first; if camera rejects explicit format, fall back to Auto
            let attempts: &[bool] = if preset == WebcamResolutionPreset::Auto {
                &[true]
            } else {
                &[false, true]
            };

            for &fallback_auto in attempts {
                if !running.load(Ordering::SeqCst) || *active_dev.lock().unwrap() != trimmed {
                    break;
                }
                let args = build_webcam_ffmpeg_args(&trimmed, preset, fallback_auto);
                let mut cmd = tokio::process::Command::new("ffmpeg");
                cmd.args(&args)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                let Ok(mut child) = cmd.spawn() else {
                    continue;
                };
                pid_slot.store(child.id().unwrap_or(0), Ordering::SeqCst);
                let Some(mut stdout) = child.stdout.take() else {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    pid_slot.store(0, Ordering::SeqCst);
                    continue;
                };
                let mut got_any_frame = false;
                while running.load(Ordering::SeqCst) && *active_dev.lock().unwrap() == trimmed {
                    let mut buf = recycle.lock().unwrap().take().unwrap_or_else(|| vec![0u8; FRAME_BYTES]);
                    if buf.len() != FRAME_BYTES {
                        buf.resize(FRAME_BYTES, 0);
                    }
                    match stdout.read_exact(&mut buf).await {
                        Ok(_) => {
                            got_any_frame = true;
                            let s = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            let old = latest.lock().unwrap().replace(WebcamFrame {
                                width: WEBCAM_W,
                                height: WEBCAM_H,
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
                if got_any_frame {
                    break;
                }
            }
            running.store(false, Ordering::SeqCst);
        });
    }
}

impl Drop for WebcamCapture {
    fn drop(&mut self) {
        if Arc::strong_count(&self.running) == 1 {
            self.stop();
        }
    }
}

fn kill_child_pid(pid: u32) {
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

impl Default for WebcamCapture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chroma_key_masks_green_and_preserves_subject() {
        // 2x1 image: pixel 0 is pure green screen (#00FF00), pixel 1 is warm skin/red subject (#E08060)
        let src = vec![
            0x00, 0xFF, 0x00, 0xFF,
            0xE0, 0x80, 0x60, 0xFF,
        ];
        let params = WebcamEffectParams {
            flip_h: false,
            zoom: 1.0,
            brightness: 0.0,
            contrast: 1.0,
            chroma_key_enabled: true,
            chroma_rgb: [0x00, 0xFF, 0x00],
            chroma_similarity: 0.30,
            chroma_smoothness: 0.10,
            ..Default::default()
        };
        let out = process_webcam_frame(2, 1, &src, params);
        // Green pixel must become transparent (alpha == 0)
        assert_eq!(out[3], 0);
        // Subject pixel must stay fully opaque (alpha == 255)
        assert_eq!(out[7], 255);

        // Horizontal flip swaps pixels 0 and 1
        let flipped = process_webcam_frame(2, 1, &src, WebcamEffectParams { flip_h: true, ..params });
        assert_eq!(flipped[3], 255);
        assert_eq!(flipped[7], 0);
    }

    #[test]
    fn lut_color_grading_and_soft_edge_blur_math() {
        // Intensity 0 -> exact identity
        assert_eq!(apply_lut_pixel(120, 140, 160, WebcamLutPreset::NoirBw, 0.0), (120, 140, 160));
        // Noir B&W at 100% -> R == G == B grayscale
        let (nr, ng, nb) = apply_lut_pixel(200, 120, 60, WebcamLutPreset::NoirBw, 1.0);
        assert_eq!(nr, ng);
        assert_eq!(ng, nb);
        // Cinematic Warm warms red and cools blue
        let (wr, _, wb) = apply_lut_pixel(150, 150, 150, WebcamLutPreset::CinematicWarm, 1.0);
        assert!(wr > 150 && wb < 150);
        // Cool Studio boosts blue over red
        let (cr, _, cb) = apply_lut_pixel(150, 150, 150, WebcamLutPreset::CoolStudio, 1.0);
        assert!(cb > 150 && cr < 150);

        // Edge blur softens outer pixels while preserving center focus region
        let mut img = vec![200u8; 8 * 8 * 4];
        for i in 0..64 {
            img[i * 4 + 3] = 255;
        }
        let blurred = process_webcam_frame(
            8,
            8,
            &img,
            WebcamEffectParams {
                flip_h: false,
                edge_blur_enabled: true,
                edge_blur_radius: 0.45,
                edge_blur_strength: 0.9,
                ..Default::default()
            },
        );
        // Center pixel stays unchanged (200), corner pixel gets subtle vignette darkening (< 200)
        assert_eq!(blurred[(4 * 8 + 4) * 4], 200);
        assert!(blurred[0] < 200);
    }

    #[test]
    fn webcam_device_config_format_fallback_and_clean_deactivation() {
        // Explicit 1080p60 args vs Auto fallback args
        let explicit = build_webcam_ffmpeg_args("Logitech Brio", WebcamResolutionPreset::P1080Fps60, false);
        assert!(explicit.windows(2).any(|w| w == ["-video_size", "1920x1080"]));
        assert!(explicit.windows(2).any(|w| w == ["-framerate", "60"]));
        assert!(explicit.windows(2).any(|w| w == ["-i", "video=Logitech Brio"]));

        let fallback = build_webcam_ffmpeg_args("Logitech Brio", WebcamResolutionPreset::P1080Fps60, true);
        assert!(!fallback.iter().any(|a| a == "-video_size"));
        assert!(fallback.windows(2).any(|w| w == ["-i", "video=Logitech Brio"]));

        // Vertical flip swaps top & bottom rows cleanly
        let src = vec![
            255, 0, 0, 255, // row 0 red
            0, 0, 255, 255, // row 1 blue
        ];
        let vflip = process_webcam_frame(
            1,
            2,
            &src,
            WebcamEffectParams {
                flip_h: false,
                flip_v: true,
                ..Default::default()
            },
        );
        assert_eq!(&vflip[0..4], &[0, 0, 255, 255]);
        assert_eq!(&vflip[4..8], &[255, 0, 0, 255]);

        // Clean deactivation state when stopped
        let cam = WebcamCapture::new();
        assert!(!cam.is_active());
        cam.stop();
        assert!(!cam.is_active());
        assert!(cam.active_device().is_empty());
        assert!(cam.latest_frame().is_none());
    }
}
