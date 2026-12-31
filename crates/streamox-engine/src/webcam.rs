//! Lightweight background webcam capture (`dshow`) + RGBA flip/zoom/brightness/contrast/Chroma Key pipeline.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WebcamEffectParams {
    pub flip_h: bool,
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

/// Applies horizontal mirror, center zoom/crop, brightness/contrast, and smooth Chroma Key masking in RGBA.
pub fn process_webcam_frame(
    width: u32,
    height: u32,
    src_rgba: &[u8],
    params: WebcamEffectParams,
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    if src_rgba.len() < w * h * 4 || w == 0 || h == 0 {
        return src_rgba.to_vec();
    }

    let mut out = vec![0u8; w * h * 4];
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
        let sy = ((y as f32 - half_h) * inv_zoom + half_h)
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
        let blurred = out.clone();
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

    out
}

/// Manages a background FFmpeg `dshow` webcam frame grabber feeding a single-slot RGBA buffer.
#[derive(Clone)]
pub struct WebcamCapture {
    active_device: Arc<Mutex<String>>,
    running: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<WebcamFrame>>>,
    seq: Arc<AtomicU64>,
}

impl WebcamCapture {
    pub fn new() -> Self {
        Self {
            active_device: Arc::new(Mutex::new(String::new())),
            running: Arc::new(AtomicBool::new(false)),
            latest: Arc::new(Mutex::new(None)),
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn active_device(&self) -> String {
        self.active_device.lock().unwrap().clone()
    }

    pub fn latest_frame(&self) -> Option<WebcamFrame> {
        self.latest.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.active_device.lock().unwrap().clear();
        *self.latest.lock().unwrap() = None;
    }

    /// Ensures the capture thread is running for `device_name` (stops if empty).
    pub fn ensure_device(&self, device_name: &str) {
        let trimmed = device_name.trim().to_string();
        if trimmed.is_empty() {
            if self.running.load(Ordering::SeqCst) {
                self.stop();
            }
            return;
        }
        {
            let cur = self.active_device.lock().unwrap();
            if *cur == trimmed && self.running.load(Ordering::SeqCst) {
                return;
            }
        }
        self.stop();
        *self.active_device.lock().unwrap() = trimmed.clone();
        self.running.store(true, Ordering::SeqCst);

        let running = self.running.clone();
        let active_dev = self.active_device.clone();
        let latest = self.latest.clone();
        let seq = self.seq.clone();

        tokio::spawn(async move {
            const FRAME_BYTES: usize = (WEBCAM_W as usize) * (WEBCAM_H as usize) * 4;
            let mut cmd = tokio::process::Command::new("ffmpeg");
            cmd.args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "dshow",
                "-framerate",
                "24",
                "-i",
                &format!("video={trimmed}"),
                "-vf",
                &format!("scale={WEBCAM_W}:{WEBCAM_H}:flags=fast_bilinear"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let Ok(mut child) = cmd.spawn() else {
                running.store(false, Ordering::SeqCst);
                return;
            };
            let Some(mut stdout) = child.stdout.take() else {
                running.store(false, Ordering::SeqCst);
                return;
            };
            let mut buf = vec![0u8; FRAME_BYTES];
            while running.load(Ordering::SeqCst) && *active_dev.lock().unwrap() == trimmed {
                match stdout.read_exact(&mut buf).await {
                    Ok(_) => {
                        let s = seq.fetch_add(1, Ordering::SeqCst) + 1;
                        *latest.lock().unwrap() = Some(WebcamFrame {
                            width: WEBCAM_W,
                            height: WEBCAM_H,
                            rgba: buf.clone(),
                            seq: s,
                        });
                    }
                    Err(_) => break,
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
        });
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
}
