//! Async 7TV/BTTV/FFZ emote fetcher + bounded LRU egui texture cache (zero UI blocking).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc;
use std::sync::Arc;
use streamox_core::EventBus;
use streamox_emotes::{EmoteCatalog, EmoteDef, EmoteProvider, EmoteProviderFlags};

pub const MAX_CACHED_TEXTURES: usize = 48;
pub const MAX_EMOTE_DIM: u32 = 32;

enum EmoteMsg {
    CatalogLoaded(EmoteCatalog, Vec<String>),
    ImageReady(String, Option<egui::ColorImage>),
}

pub struct EmoteManager {
    pub catalog: EmoteCatalog,
    textures: HashMap<String, egui::TextureHandle>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    tx: mpsc::SyncSender<EmoteMsg>,
    rx: mpsc::Receiver<EmoteMsg>,
}

impl Default for EmoteManager {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(64);
        Self {
            catalog: EmoteCatalog::new(),
            textures: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
        }
    }
}

impl EmoteManager {
    pub fn reload_for_channels(
        &mut self,
        rt: &Arc<tokio::runtime::Runtime>,
        twitch_channel: Option<String>,
        kick_slug: Option<String>,
        flags: EmoteProviderFlags,
    ) {
        let tx = self.tx.clone();
        rt.spawn(async move {
            let (cat, logs) = streamox_emotes::fetch_emotes(
                twitch_channel.as_deref(),
                kick_slug.as_deref(),
                flags,
            )
            .await;
            let _ = tx.try_send(EmoteMsg::CatalogLoaded(cat, logs));
        });
    }

    pub fn merge_bridge_emotes(&mut self, provider_name: &str, pairs: Vec<(String, String)>) -> usize {
        let provider = EmoteProvider::from_name(provider_name);
        let mut added = 0usize;
        for (code, url) in pairs {
            if !code.trim().is_empty() && !url.trim().is_empty() {
                self.catalog.insert(EmoteDef {
                    code,
                    url,
                    provider,
                    animated: false,
                });
                added += 1;
            }
        }
        added
    }

    /// Uploads any newly fetched catalog or decoded emote images into egui textures.
    pub fn poll(&mut self, ctx: &egui::Context, bus: &EventBus) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                EmoteMsg::CatalogLoaded(cat, logs) => {
                    self.catalog.merge(cat);
                    for l in logs {
                        bus.log(l);
                    }
                }
                EmoteMsg::ImageReady(url, maybe_img) => {
                    self.in_flight.remove(&url);
                    if let Some(img) = maybe_img {
                        let handle = ctx.load_texture(
                            format!("emote:{url}"),
                            img,
                            egui::TextureOptions::LINEAR,
                        );
                        self.textures.insert(url.clone(), handle);
                        self.lru.retain(|u| u != &url);
                        self.lru.push_back(url);
                        while self.lru.len() > MAX_CACHED_TEXTURES {
                            if let Some(old) = self.lru.pop_front() {
                                self.textures.remove(&old);
                            }
                        }
                        ctx.request_repaint();
                    } else {
                        self.failed.insert(url);
                    }
                }
            }
        }
    }

    /// Returns a ready `TextureId` for `url`, or schedules an async background download once.
    pub fn texture_for_url(
        &mut self,
        rt: &Arc<tokio::runtime::Runtime>,
        url: &str,
    ) -> Option<egui::TextureId> {
        if let Some(h) = self.textures.get(url) {
            return Some(h.id());
        }
        if self.in_flight.contains(url) || self.failed.contains(url) || url.is_empty() {
            return None;
        }
        self.in_flight.insert(url.to_string());
        let tx = self.tx.clone();
        let u = url.to_string();
        rt.spawn(async move {
            let decoded = fetch_and_decode_emote(&u).await;
            let _ = tx.try_send(EmoteMsg::ImageReady(u, decoded));
        });
        None
    }

    /// Requests & gathers `code -> TextureId` for emotes present in recent overlay chat lines.
    pub fn ensure_for_overlay_messages<'a>(
        &mut self,
        rt: &Arc<tokio::runtime::Runtime>,
        texts: impl Iterator<Item = &'a str>,
        flags: EmoteProviderFlags,
    ) -> HashMap<String, egui::TextureId> {
        let mut out = HashMap::new();
        if self.catalog.is_empty() || (!flags.seven_tv && !flags.bttv && !flags.ffz) {
            return out;
        }
        let mut to_fetch: Vec<(String, String)> = Vec::new();
        for text in texts {
            for word in text.split_whitespace() {
                if out.contains_key(word) {
                    continue;
                }
                if let Some(def) = self.catalog.get(word) {
                    if flags.is_enabled(def.provider) {
                        to_fetch.push((def.code.clone(), def.url.clone()));
                    }
                }
            }
        }
        for (code, url) in to_fetch {
            if let Some(tid) = self.texture_for_url(rt, &url) {
                out.insert(code, tid);
            }
        }
        out
    }

    /// Evicts oldest unused emote textures down to `keep_max` (called by the 85 MB live RAM watchdog).
    pub fn evict_oldest(&mut self, keep_max: usize) {
        while self.lru.len() > keep_max {
            if let Some(old) = self.lru.pop_front() {
                self.textures.remove(&old);
            } else {
                break;
            }
        }
    }

    /// Clears all decoded emote GPU textures and frees map capacity (e.g. on chat disconnect).
    pub fn clear_textures(&mut self) {
        self.textures.clear();
        self.textures.shrink_to(0);
        self.lru.clear();
        self.lru.shrink_to(0);
    }
}

async fn fetch_and_decode_emote(url: &str) -> Option<egui::ColorImage> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .user_agent("StreamOx/1.5")
        .build()
        .ok()?;
    let bytes = client.get(url).send().await.ok()?.bytes().await.ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (ow, oh) = (img.width(), img.height());
    if ow == 0 || oh == 0 || ow > 512 || oh > 512 {
        return None;
    }
    // Downscale strictly to max 32×32 (<= 4 KB RGBA per texture) to keep idle/chat RAM ultra-low
    let resized = if ow > MAX_EMOTE_DIM || oh > MAX_EMOTE_DIM {
        img.resize(MAX_EMOTE_DIM, MAX_EMOTE_DIM, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw()))
}
