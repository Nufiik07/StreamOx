//! Lightweight async dark-mode OpenStreetMap / CartoDB tile loader & LRU cache for `IrlMapWidget`.
//! Refuses to fetch tiles when Anti-Dox Home Zone or manual Hide Map is active.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// Converts WGS84 `(lat, lon)` to Slippy Map tile `(x, y)` at zoom `z`.
pub fn lat_lon_to_tile(lat: f64, lon: f64, z: u8) -> TileKey {
    let n = (1u32 << z.min(18)) as f64;
    let x = (((lon + 180.0) / 360.0) * n).floor().clamp(0.0, n - 1.0) as u32;
    let lat_rad = lat.clamp(-85.0511, 85.0511).to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) * 0.5 * n)
        .floor()
        .clamp(0.0, n - 1.0) as u32;
    TileKey { z, x, y }
}

type PendingTileQueue = Arc<Mutex<Vec<(TileKey, u32, u32, Vec<u8>)>>>;

pub struct MapTileCache {
    textures: HashMap<TileKey, egui::TextureHandle>,
    in_flight: HashMap<TileKey, bool>,
    pending: PendingTileQueue,
}

impl MapTileCache {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            in_flight: HashMap::new(),
            pending: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Polls any decoded tiles downloaded on background Tokio tasks and uploads them to GPU textures.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let ready: Vec<_> = {
            let mut q = self.pending.lock().unwrap();
            q.drain(..).collect()
        };
        for (key, w, h, rgba) in ready {
            self.in_flight.remove(&key);
            if self.textures.len() > 24 {
                self.textures.clear();
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture(
                format!("osm_tile_{}_{}_{}", key.z, key.x, key.y),
                img,
                egui::TextureOptions::LINEAR,
            );
            self.textures.insert(key, tex);
        }
    }

    /// Returns cached `TextureId` for `(lat, lon, z)` or triggers a single non-blocking dark tile fetch.
    pub fn get_or_fetch(
        &mut self,
        rt: &tokio::runtime::Runtime,
        lat: f64,
        lon: f64,
        zoom: u8,
        allow_fetch: bool,
    ) -> Option<egui::TextureId> {
        let key = lat_lon_to_tile(lat, lon, zoom.clamp(3, 16));
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex.id());
        }
        if allow_fetch && !self.in_flight.contains_key(&key) {
            self.in_flight.insert(key, true);
            let pending = self.pending.clone();
            rt.spawn(async move {
                let http = match reqwest::Client::builder()
                    .user_agent("StreamOx/1.1 (+https://streamox.dev)")
                    .timeout(std::time::Duration::from_secs(6))
                    .build()
                {
                    Ok(c) => c,
                    Err(_) => return,
                };
                // Prefer sleek CartoDB dark_all vector-style dark tiles; fall back to OSM standard
                let urls = [
                    format!("https://a.basemaps.cartocdn.com/dark_all/{}/{}/{}.png", key.z, key.x, key.y),
                    format!("https://tile.openstreetmap.org/{}/{}/{}.png", key.z, key.x, key.y),
                ];
                for u in urls {
                    if let Ok(resp) = http.get(&u).send().await {
                        if resp.status().is_success() {
                            if let Ok(bytes) = resp.bytes().await {
                                if let Ok(img) = image::load_from_memory(&bytes) {
                                    let rgba = img.to_rgba8();
                                    let (w, h) = rgba.dimensions();
                                    pending.lock().unwrap().push((key, w, h, rgba.into_raw()));
                                    return;
                                }
                            }
                        }
                    }
                }
            });
        }
        None
    }
}

impl Default for MapTileCache {
    fn default() -> Self {
        Self::new()
    }
}
