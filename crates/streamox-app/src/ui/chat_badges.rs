// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Authentic crisp 16×16 vector platform logos, role badges (`egui::Painter`),
//! bounded LRU cache (max 32 textures) for Kick custom channel subscriber badges,
//! and optional offline local `.png` badge overrides.

use crate::theme::{bold_font, KICK_GREEN, LIVE_RED, TWITCH_PURPLE, YOUTUBE_RED};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, TextureId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use streamox_core::{ChatBadge, ChatPlatform, CustomBadgeIconsConfig};

pub const MAX_BADGE_TEXTURES: usize = 24;
pub const BADGE_DECODE_PX: u32 = 24;

/// Draws an authentic crisp vector platform logo (Twitch purple glitch bubble,
/// Kick blocky neon-green `K`, YouTube red rounded play badge).
pub fn paint_platform_logo(
    ui: &mut egui::Ui,
    platform: ChatPlatform,
    size: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let s = size;
    let x0 = rect.left();
    let y0 = rect.top();

    match platform {
        ChatPlatform::Twitch => {
            // Twitch purple glitch chat bubble (#9146FF)
            let bubble = Rect::from_min_size(pos2(x0 + s * 0.08, y0 + s * 0.06), vec2(s * 0.84, s * 0.72));
            p.rect_filled(bubble, CornerRadius::same(2), TWITCH_PURPLE);
            // Bottom-left speech notch
            p.add(Shape::convex_polygon(
                vec![
                    pos2(x0 + s * 0.22, y0 + s * 0.74),
                    pos2(x0 + s * 0.22, y0 + s * 0.96),
                    pos2(x0 + s * 0.48, y0 + s * 0.74),
                ],
                TWITCH_PURPLE,
                Stroke::NONE,
            ));
            // Inner white screen cutout
            let inner = Rect::from_min_size(pos2(x0 + s * 0.22, y0 + s * 0.18), vec2(s * 0.56, s * 0.44));
            p.rect_filled(inner, CornerRadius::same(1), Color32::WHITE);
            // Two crisp purple eyes
            let eye_w = (s * 0.11).max(1.5);
            let eye_h = (s * 0.24).max(3.0);
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.36, y0 + s * 0.27), vec2(eye_w, eye_h)),
                CornerRadius::ZERO,
                TWITCH_PURPLE,
            );
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.57, y0 + s * 0.27), vec2(eye_w, eye_h)),
                CornerRadius::ZERO,
                TWITCH_PURPLE,
            );
        }
        ChatPlatform::Kick => {
            // Kick blocky neon-green pixel-style `K` (#53FC18)
            let col = KICK_GREEN;
            // Left vertical stem
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.12, y0 + s * 0.10), vec2(s * 0.28, s * 0.80)),
                CornerRadius::ZERO,
                col,
            );
            // Middle bridge
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.36, y0 + s * 0.36), vec2(s * 0.24, s * 0.28)),
                CornerRadius::ZERO,
                col,
            );
            // Upper-right arm
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.56, y0 + s * 0.10), vec2(s * 0.32, s * 0.28)),
                CornerRadius::ZERO,
                col,
            );
            // Lower-right leg
            p.rect_filled(
                Rect::from_min_size(pos2(x0 + s * 0.56, y0 + s * 0.62), vec2(s * 0.32, s * 0.28)),
                CornerRadius::ZERO,
                col,
            );
        }
        ChatPlatform::YouTube => {
            // YouTube red rounded rectangle (#FF0000) + centered white play triangle
            let yt_rect = Rect::from_min_size(pos2(x0 + s * 0.03, y0 + s * 0.17), vec2(s * 0.94, s * 0.66));
            p.rect_filled(yt_rect, CornerRadius::same(3), YOUTUBE_RED);
            p.add(Shape::convex_polygon(
                vec![
                    pos2(x0 + s * 0.40, y0 + s * 0.33),
                    pos2(x0 + s * 0.40, y0 + s * 0.67),
                    pos2(x0 + s * 0.70, y0 + s * 0.50),
                ],
                Color32::WHITE,
                Stroke::NONE,
            ));
        }
    }

    resp.on_hover_text(platform.name())
}

/// Draws a crisp 5-point star polygon inside `center` with outer radius `r_out`.
fn paint_star(painter: &egui::Painter, center: Pos2, r_out: f32, col: Color32) {
    let r_in = r_out * 0.44;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { r_out } else { r_in };
        pts.push(pos2(center.x + ang.cos() * r, center.y + ang.sin() * r));
    }
    // Paint as 5 triangles radiating from center so concave star renders cleanly
    for i in 0..10 {
        let a = pts[i];
        let b = pts[(i + 1) % 10];
        painter.add(Shape::convex_polygon(vec![center, a, b], col, Stroke::NONE));
    }
}

/// Draws a crisp vector role/status badge matching authentic Twitch/Kick/YouTube styling.
/// Uses `custom_tex` if a Kick custom subscriber badge or local `.png` override is loaded.
pub fn paint_role_badge(
    ui: &mut egui::Ui,
    badge: ChatBadge,
    platform: ChatPlatform,
    custom_tex: Option<TextureId>,
    height: f32,
    tooltip: &str,
) -> egui::Response {
    if let Some(tid) = custom_tex {
        let sz = vec2(height, height);
        return ui
            .add(egui::Image::new((tid, sz)).corner_radius(CornerRadius::same(2)))
            .on_hover_text(tooltip);
    }

    match badge {
        ChatBadge::FirstTime => {
            let w = (height * 1.15).max(17.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0x16, 0xA3, 0x4A));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "1ST",
                bold_font((height * 0.56).clamp(8.0, 11.0)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Broadcaster => {
            let w = (height * 1.1).max(16.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0xE9, 0x19, 0x16));
            // Crisp white broadcast camera body + lens triangle
            let body = Rect::from_min_size(
                pos2(rect.left() + w * 0.16, rect.top() + height * 0.28),
                vec2(w * 0.44, height * 0.44),
            );
            p.rect_filled(body, CornerRadius::same(1), Color32::WHITE);
            p.add(Shape::convex_polygon(
                vec![
                    pos2(rect.left() + w * 0.62, rect.center().y),
                    pos2(rect.left() + w * 0.85, rect.top() + height * 0.27),
                    pos2(rect.left() + w * 0.85, rect.top() + height * 0.73),
                ],
                Color32::WHITE,
                Stroke::NONE,
            ));
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Moderator => {
            let w = (height * 2.75).max(40.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            let bg = if platform == ChatPlatform::YouTube {
                Color32::from_rgb(0xDC, 0x26, 0x26)
            } else {
                Color32::from_rgb(0x16, 0xA3, 0x4A)
            };
            p.rect_filled(rect, CornerRadius::same(3), bg);
            // Crisp white sword / wrench icon on left
            let ic = pos2(rect.left() + height * 0.48, rect.center().y);
            let d = height * 0.27;
            p.line_segment(
                [pos2(ic.x - d, ic.y + d), pos2(ic.x + d, ic.y - d)],
                Stroke::new(1.8_f32, Color32::WHITE),
            );
            p.line_segment(
                [pos2(ic.x - d * 0.65, ic.y + d * 0.15), pos2(ic.x - d * 0.05, ic.y + d * 0.75)],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
            p.text(
                pos2(rect.left() + height * 0.92, rect.center().y),
                Align2::LEFT_CENTER,
                "MOD",
                bold_font((height * 0.58).clamp(8.5, 11.0)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Vip => {
            let w = (height * 2.35).max(34.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0x93, 0x33, 0xEA));
            // Crisp white diamond icon on left
            let ic = pos2(rect.left() + height * 0.48, rect.center().y);
            let d = height * 0.28;
            p.add(Shape::convex_polygon(
                vec![
                    pos2(ic.x, ic.y - d),
                    pos2(ic.x + d, ic.y),
                    pos2(ic.x, ic.y + d),
                    pos2(ic.x - d, ic.y),
                ],
                Color32::WHITE,
                Stroke::NONE,
            ));
            p.text(
                pos2(rect.left() + height * 0.90, rect.center().y),
                Align2::LEFT_CENTER,
                "VIP",
                bold_font((height * 0.58).clamp(8.5, 11.0)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Verified => {
            let (rect, resp) = ui.allocate_exact_size(vec2(height, height), Sense::hover());
            let p = ui.painter();
            let bg = match platform {
                ChatPlatform::Twitch => TWITCH_PURPLE,
                ChatPlatform::Kick => Color32::from_rgb(0x25, 0x63, 0xEB),
                ChatPlatform::YouTube => Color32::from_rgb(0x64, 0x74, 0x8B),
            };
            let c = rect.center();
            p.circle_filled(c, height * 0.44, bg);
            let r = height * 0.24;
            p.line_segment(
                [pos2(c.x - r * 0.9, c.y + r * 0.05), pos2(c.x - r * 0.15, c.y + r * 0.8)],
                Stroke::new(1.7_f32, Color32::WHITE),
            );
            p.line_segment(
                [pos2(c.x - r * 0.15, c.y + r * 0.8), pos2(c.x + r * 1.0, c.y - r * 0.65)],
                Stroke::new(1.7_f32, Color32::WHITE),
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Subscriber => {
            let w = (height * 2.55).max(37.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            let bg = match platform {
                ChatPlatform::Kick => Color32::from_rgb(0x22, 0xC5, 0x5E),
                ChatPlatform::Twitch => Color32::from_rgb(0x7C, 0x3A, 0xED),
                ChatPlatform::YouTube => Color32::from_rgb(0x16, 0xA3, 0x4A),
            };
            p.rect_filled(rect, CornerRadius::same(3), bg);
            let ic = pos2(rect.left() + height * 0.48, rect.center().y);
            paint_star(p, ic, height * 0.30, Color32::WHITE);
            p.text(
                pos2(rect.left() + height * 0.90, rect.center().y),
                Align2::LEFT_CENTER,
                "SUB",
                bold_font((height * 0.58).clamp(8.5, 11.0)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::SubGifter => {
            let (rect, resp) = ui.allocate_exact_size(vec2(height, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0x02, 0x84, 0xC7));
            let inner = rect.shrink(height * 0.22);
            p.rect_stroke(inner, CornerRadius::same(1), Stroke::new(1.4_f32, Color32::WHITE), egui::StrokeKind::Middle);
            p.line_segment(
                [pos2(inner.center().x, inner.top()), pos2(inner.center().x, inner.bottom())],
                Stroke::new(1.3_f32, Color32::WHITE),
            );
            p.line_segment(
                [pos2(inner.left(), inner.center().y), pos2(inner.right(), inner.center().y)],
                Stroke::new(1.3_f32, Color32::WHITE),
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::OgFounder => {
            let w = (height * 1.4).max(20.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0xD9, 0x77, 0x06));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "OG",
                bold_font((height * 0.58).clamp(8.5, 11.0)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
        ChatBadge::Staff => {
            let w = (height * 1.85).max(28.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(3), LIVE_RED.gamma_multiply(0.85));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "STF",
                bold_font((height * 0.56).clamp(8.0, 10.5)),
                Color32::WHITE,
            );
            resp.on_hover_text(tooltip)
        }
    }
}

struct DecodedBadge {
    key: String,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// Bounded LRU texture cache (max 32 GPU textures at 24×24 px) for remote Kick
/// custom channel subscriber badges and optional local `.png` badge overrides.
pub struct BadgeTextureCache {
    textures: HashMap<String, egui::TextureHandle>,
    lru_order: VecDeque<String>,
    inflight: HashSet<String>,
    failed: HashSet<String>,
    ready: Arc<Mutex<Vec<DecodedBadge>>>,
    local_override_paths: HashMap<String, String>,
}

impl Default for BadgeTextureCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            lru_order: VecDeque::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            ready: Arc::new(Mutex::new(Vec::new())),
            local_override_paths: HashMap::new(),
        }
    }
}

impl BadgeTextureCache {
    /// Uploads any newly decoded 24×24 badge images onto the GPU, strictly capped at 32 textures.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let items: Vec<DecodedBadge> = {
            let Ok(mut q) = self.ready.lock() else {
                return;
            };
            std::mem::take(&mut *q)
        };
        for item in items {
            self.inflight.remove(&item.key);
            if item.rgba.is_empty() || item.width == 0 || item.height == 0 {
                self.failed.insert(item.key);
                continue;
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([item.width, item.height], &item.rgba);
            let handle = ctx.load_texture(
                format!("badge_{}", item.key),
                img,
                egui::TextureOptions::LINEAR,
            );
            self.insert_lru(item.key, handle);
        }
    }

    fn insert_lru(&mut self, key: String, handle: egui::TextureHandle) {
        self.lru_order.retain(|k| k != &key);
        self.lru_order.push_back(key.clone());
        self.textures.insert(key, handle);
        while self.textures.len() > MAX_BADGE_TEXTURES {
            if let Some(oldest) = self.lru_order.pop_front() {
                self.textures.remove(&oldest);
            } else {
                break;
            }
        }
    }

    /// Returns cached GPU texture for a remote Kick badge URL, or lazily queues a background download.
    pub fn texture_for_remote_url(
        &mut self,
        rt: &tokio::runtime::Runtime,
        url: &str,
    ) -> Option<TextureId> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(h) = self.textures.get(trimmed) {
            return Some(h.id());
        }
        if self.inflight.contains(trimmed) || self.failed.contains(trimmed) {
            return None;
        }
        self.inflight.insert(trimmed.to_string());
        let key = trimmed.to_string();
        let url_owned = trimmed.to_string();
        let ready = self.ready.clone();
        rt.spawn(async move {
            let decoded = fetch_and_resize_badge(&url_owned).await;
            let (w, h, rgba) = decoded.unwrap_or((0, 0, Vec::new()));
            if let Ok(mut q) = ready.lock() {
                q.push(DecodedBadge { key, width: w, height: h, rgba });
            }
        });
        None
    }

    /// Returns cached GPU texture for a user-configured offline local `.png` override icon.
    pub fn texture_for_local_override(
        &mut self,
        badge: ChatBadge,
        overrides: &CustomBadgeIconsConfig,
    ) -> Option<TextureId> {
        let path = match badge {
            ChatBadge::Broadcaster => overrides.broadcaster_png.trim(),
            ChatBadge::Moderator => overrides.moderator_png.trim(),
            ChatBadge::Vip => overrides.vip_png.trim(),
            ChatBadge::Subscriber => overrides.subscriber_png.trim(),
            _ => "",
        };
        if path.is_empty() {
            return None;
        }
        let cache_key = format!("local:{path}");
        if let Some(h) = self.textures.get(&cache_key) {
            return Some(h.id());
        }
        let slot = format!("{badge:?}");
        if self.local_override_paths.get(&slot).map(String::as_str) != Some(path) {
            self.local_override_paths.insert(slot, path.to_string());
            self.failed.remove(&cache_key);
        }
        if self.inflight.contains(&cache_key) || self.failed.contains(&cache_key) {
            return None;
        }
        self.inflight.insert(cache_key.clone());
        let ready = self.ready.clone();
        let p_owned = path.to_string();
        std::thread::spawn(move || {
            let decoded = decode_local_badge_file(&p_owned);
            let (w, h, rgba) = decoded.unwrap_or((0, 0, Vec::new()));
            if let Ok(mut q) = ready.lock() {
                q.push(DecodedBadge { key: cache_key, width: w, height: h, rgba });
            }
        });
        None
    }

    /// Evicts oldest textures down to `keep_max` (used by the 85 MB live RAM watchdog).
    pub fn evict_oldest(&mut self, keep_max: usize) {
        while self.textures.len() > keep_max {
            if let Some(oldest) = self.lru_order.pop_front() {
                self.textures.remove(&oldest);
            } else {
                break;
            }
        }
    }

    /// Clears all GPU textures (e.g. on chat disconnect or when freeing idle/minimized memory).
    pub fn clear_textures(&mut self) {
        self.textures.clear();
        self.textures.shrink_to(0);
        self.lru_order.clear();
        self.lru_order.shrink_to(0);
    }
}

async fn fetch_and_resize_badge(url: &str) -> Option<(usize, usize, Vec<u8>)> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) StreamOx/1.5")
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    decode_and_resize_bytes(&bytes)
}

fn decode_local_badge_file(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    decode_and_resize_bytes(&bytes)
}

fn decode_and_resize_bytes(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img.resize(
        BADGE_DECODE_PX,
        BADGE_DECODE_PX,
        image::imageops::FilterType::Triangle,
    );
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w as usize, h as usize, rgba.into_raw()))
}
