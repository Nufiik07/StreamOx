//! Cached local PNG / JPG / animated GIF texture loader for overlay widgets.

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

struct DecodedFrame {
    tex: TextureHandle,
    delay_secs: f64,
}

enum CacheEntry {
    Static {
        tex: TextureHandle,
        size: [usize; 2],
    },
    Animated {
        frames: Vec<DecodedFrame>,
        total_secs: f64,
        size: [usize; 2],
    },
    Failed,
}

/// Caches decoded local image files as GPU textures for `ImageWidget` and `AlertBox`.
#[derive(Default)]
pub struct OverlayMediaCache {
    entries: HashMap<String, CacheEntry>,
}

impl OverlayMediaCache {
    /// Returns `(TextureId, [width, height])` for `path`, decoding and uploading on first request.
    pub fn get_or_load(&mut self, ctx: &Context, path: &str, time_secs: f64) -> Option<(TextureId, [usize; 2])> {
        let key = path.trim();
        if key.is_empty() {
            return None;
        }
        if !self.entries.contains_key(key) {
            let entry = load_entry(ctx, key);
            self.entries.insert(key.to_string(), entry);
        }
        match self.entries.get(key)? {
            CacheEntry::Static { tex, size } => Some((tex.id(), *size)),
            CacheEntry::Animated { frames, total_secs, size } => {
                if frames.is_empty() {
                    return None;
                }
                if frames.len() == 1 || *total_secs <= 0.0 {
                    return Some((frames[0].tex.id(), *size));
                }
                let mut t = time_secs.rem_euclid(*total_secs);
                for f in frames {
                    if t <= f.delay_secs {
                        return Some((f.tex.id(), *size));
                    }
                    t -= f.delay_secs;
                }
                Some((frames[0].tex.id(), *size))
            }
            CacheEntry::Failed => None,
        }
    }

    /// Returns true if any cached animated GIF is present (so the app can keep smooth repaints).
    pub fn has_animated(&self) -> bool {
        self.entries
            .values()
            .any(|e| matches!(e, CacheEntry::Animated { frames, .. } if frames.len() > 1))
    }

    /// Forces reload of a specific path (e.g., if user overwrote the file on disk).
    pub fn invalidate(&mut self, path: &str) {
        self.entries.remove(path.trim());
    }

    /// Shrinks internal cache storage when idle.
    pub fn shrink_to_fit(&mut self) {
        self.entries.shrink_to_fit();
    }
}

const MAX_OVERLAY_TEX_W: u32 = 1280;
const MAX_OVERLAY_TEX_H: u32 = 720;

fn load_entry(ctx: &Context, path: &str) -> CacheEntry {
    let p = Path::new(path);
    if !p.exists() {
        return CacheEntry::Failed;
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "gif" {
        if let Ok(file) = File::open(p) {
            if let Ok(decoder) = GifDecoder::new(BufReader::new(file)) {
                if let Ok(raw_frames) = decoder.into_frames().collect_frames() {
                    if !raw_frames.is_empty() {
                        let mut frames = Vec::with_capacity(raw_frames.len().min(120));
                        let mut total_secs = 0.0;
                        let mut dims = [1, 1];
                        for (idx, frame) in raw_frames.into_iter().take(120).enumerate() {
                            let (num, den) = frame.delay().numer_denom_ms();
                            let ms = if den == 0 { 80.0 } else { (num as f64 / den as f64).max(20.0) };
                            let delay_secs = ms / 1000.0;
                            let rgba = frame.into_buffer();
                            dims = [rgba.width() as usize, rgba.height() as usize];
                            let img = ColorImage::from_rgba_unmultiplied(dims, rgba.as_raw());
                            let tex = ctx.load_texture(
                                format!("overlay_gif_{path}_{idx}"),
                                img,
                                TextureOptions::LINEAR,
                            );
                            total_secs += delay_secs;
                            frames.push(DecodedFrame { tex, delay_secs });
                        }
                        return CacheEntry::Animated { frames, total_secs, size: dims };
                    }
                }
            }
        }
    }

    match image::open(p) {
        Ok(dyn_img) => {
            // Cap uploaded preview texture to max 1280x720 so 4K/8K user PNGs never bloat VRAM/RAM
            let capped = if dyn_img.width() > MAX_OVERLAY_TEX_W || dyn_img.height() > MAX_OVERLAY_TEX_H {
                dyn_img.resize(MAX_OVERLAY_TEX_W, MAX_OVERLAY_TEX_H, image::imageops::FilterType::Triangle)
            } else {
                dyn_img
            };
            let rgba = capped.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let tex = ctx.load_texture(format!("overlay_img_{path}"), img, TextureOptions::LINEAR);
            CacheEntry::Static { tex, size }
        }
        Err(_) => CacheEntry::Failed,
    }
}
