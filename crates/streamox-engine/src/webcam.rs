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
        }
    }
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
            let r = adj(src_rgba[si]);
            let g = adj(src_rgba[si + 1]);
            let b = adj(src_rgba[si + 2]);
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
}
