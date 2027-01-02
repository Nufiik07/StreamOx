//! 100% Free Overlay Marketplace (Web-Ready `marketplace.json` Registry).
//! Desktop app stays focused strictly on free community overlays & packs.

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText,
    Sense, Stroke, StrokeKind,
};
use streamox_core::{MarketplacePack, PackCategory, WorkspaceMode};

/// Strict 1:1 miniature scene preview variants — every built-in pack maps to its own
/// dedicated bespoke painter with ZERO generic wireframe fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackPreviewKind {
    BroadcastPro,
    ValorantTac,
    KickNeon,
    TwitchVapor,
    PixelArcade,
    CozyGlass,
    StealthFps,
    YouTubeRed,
    PixelPet,
}

impl PackPreviewKind {
    /// Strict exact-ID mapping for all built-in catalog packs.
    pub fn for_pack_id(id: &str) -> Option<Self> {
        match id {
            "pack-broadcast-pro" => Some(Self::BroadcastPro),
            "pack-valorant-tac" => Some(Self::ValorantTac),
            "pack-kick-neon" => Some(Self::KickNeon),
            "pack-twitch-vapor" => Some(Self::TwitchVapor),
            "pack-pixel-arcade" => Some(Self::PixelArcade),
            "pack-cozy-glass" => Some(Self::CozyGlass),
            "pack-stealth-fps" => Some(Self::StealthFps),
            "pack-youtube-red" => Some(Self::YouTubeRed),
            "pack-pixel-pet" => Some(Self::PixelPet),
            _ => None,
        }
    }

    /// Resolves a pack's bespoke preview variant by exact ID first, then by theme/category
    /// for any future remote `marketplace.json` pack (never a generic wireframe).
    pub fn for_pack(pack: &MarketplacePack) -> Self {
        if let Some(kind) = Self::for_pack_id(&pack.id) {
            return kind;
        }
        match pack.overlay_theme.as_str() {
            "kick_neon" => Self::KickNeon,
            "twitch_vapor" => Self::TwitchVapor,
            "youtube_crimson" => Self::YouTubeRed,
            "pixel_8bit" => Self::PixelArcade,
            "frost_matte" => Self::CozyGlass,
            "stealth_no_box" => Self::StealthFps,
            _ => match pack.category {
                PackCategory::Kick => Self::KickNeon,
                PackCategory::Twitch => Self::TwitchVapor,
                PackCategory::YouTube => Self::YouTubeRed,
                PackCategory::PixelRetro => Self::PixelArcade,
                PackCategory::JustChatting => Self::CozyGlass,
                PackCategory::Minimal => Self::StealthFps,
                PackCategory::GamingFps => Self::ValorantTac,
                PackCategory::All => Self::BroadcastPro,
            },
        }
    }
}

/// Paints a miniature silhouette person (head + shoulders) inside a webcam preview box.
fn paint_mini_webcam_silhouette(painter: &egui::Painter, cam: Rect, tint: Color32) {
    let cx = cam.center().x;
    let cy = cam.center().y;
    let r = (cam.height() * 0.17).clamp(3.0, 9.0);
    painter.circle_filled(pos2(cx, cy - r * 0.55), r, tint);
    let shoulders = Rect::from_min_max(
        pos2(cx - r * 1.9, cy + r * 0.45),
        pos2(cx + r * 1.9, cam.bottom() - 2.0),
    );
    if shoulders.height() > 2.0 {
        painter.rect_filled(shoulders, CornerRadius::same(r.round() as u8), tint);
    }
}

/// Paints a unique, realistic bespoke miniature 16:9 scene preview for every pack.
fn paint_pack_preview(
    painter: &egui::Painter,
    rect: Rect,
    pack: &MarketplacePack,
    time: f64,
    animate: bool,
    accent_override: Option<Color32>,
) {
    let acc = accent_override.unwrap_or_else(|| parse_hex(&pack.preview_colors[2], ACCENT));
    let sec = parse_hex(&pack.preview_colors[3], ACCENT_HOVER);
    let t = if animate { time as f32 } else { 0.0 };
    let w = rect.width();
    let h = rect.height();
    let pulse = if animate { 0.55 + 0.45 * (t * 3.4).sin().abs() } else { 1.0 };

    // Clip cleanly inside the thumbnail bounds
    let cp = painter.with_clip_rect(rect);

    match PackPreviewKind::for_pack(pack) {
        // 1. StreamOx Pro Broadcast Starter — Starting Soon stage, 05:00 countdown, accent divider & social pills
        PackPreviewKind::BroadcastPro => {
            let cr = CornerRadius::same(6);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x0A, 0x0D, 0x14));
            // Subtle broadcast studio ambient glow + diagonal light beams behind title
            cp.circle_filled(
                pos2(rect.center().x, rect.center().y - h * 0.05),
                w * 0.34,
                acc.gamma_multiply(0.16),
            );
            cp.line_segment(
                [pos2(rect.left() + w * 0.08, rect.bottom()), pos2(rect.left() + w * 0.34, rect.top())],
                Stroke::new(14.0_f32, acc.gamma_multiply(0.06)),
            );
            cp.line_segment(
                [pos2(rect.right() - w * 0.08, rect.bottom()), pos2(rect.right() - w * 0.34, rect.top())],
                Stroke::new(14.0_f32, sec.gamma_multiply(0.05)),
            );
            // Top-right LIVE SOON pill
            let pill = Rect::from_min_size(pos2(rect.right() - 48.0, rect.top() + 8.0), vec2(40.0, 12.0));
            cp.rect_filled(pill, CornerRadius::same(6), Color32::from_rgb(0x14, 0x19, 0x24));
            cp.circle_filled(pos2(pill.left() + 6.0, pill.center().y), 2.3, acc.gamma_multiply(pulse));
            cp.text(
                pos2(pill.left() + 12.0, pill.center().y),
                Align2::LEFT_CENTER,
                "SOON",
                bold_font(7.0),
                Color32::from_rgb(0xD8, 0xE1, 0xF0),
            );

            // Bold centered STARTING SOON + 05:00 countdown + crisp accent divider
            let cx = rect.center().x;
            cp.text(
                pos2(cx, rect.top() + h * 0.29),
                Align2::CENTER_CENTER,
                "STARTING SOON",
                bold_font((h * 0.12).clamp(10.5, 15.0)),
                Color32::from_rgb(0xF3, 0xF6, 0xFC),
            );
            let div_w = w * 0.32;
            let div_y = rect.top() + h * 0.42;
            cp.rect_filled(
                Rect::from_center_size(pos2(cx, div_y), vec2(div_w, 2.5)),
                CornerRadius::same(1),
                acc,
            );
            cp.text(
                pos2(cx, rect.top() + h * 0.59),
                Align2::CENTER_CENTER,
                "05:00",
                FontId::monospace((h * 0.18).clamp(14.0, 22.0)),
                Color32::WHITE,
            );

            // Miniature social handle pills along bottom
            let socials = ["@youtube", "@kick", "@discord"];
            let pill_w = (w * 0.23).clamp(40.0, 58.0);
            let gap = 6.0;
            let total_w = pill_w * 3.0 + gap * 2.0;
            let start_x = cx - total_w * 0.5;
            let py = rect.bottom() - 20.0;
            for (i, handle) in socials.iter().enumerate() {
                let r = Rect::from_min_size(pos2(start_x + i as f32 * (pill_w + gap), py), vec2(pill_w, 12.0));
                cp.rect_filled(r, CornerRadius::same(6), Color32::from_rgb(0x14, 0x18, 0x22));
                cp.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x31, 0x44)), StrokeKind::Inside);
                cp.text(r.center(), Align2::CENTER_CENTER, *handle, FontId::proportional(7.0), Color32::from_rgb(0xB8, 0xC4, 0xDC));
            }
            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgb(0x23, 0x29, 0x38)), StrokeKind::Inside);
        }

        // 2. Valorant Tactical HUD — Angular red/slate esports frame, top-left minimap privacy mask, bottom kill/telemetry strip
        PackPreviewKind::ValorantTac => {
            let red = if accent_override.is_some() { acc } else { Color32::from_rgb(0xFF, 0x46, 0x55) };
            let teal = Color32::from_rgb(0x18, 0xB8, 0xA6);
            cp.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x0B, 0x0F, 0x17));
            // Subtle esports tactical diagonal slash + teal/red ambient glow
            cp.circle_filled(pos2(rect.left() + w * 0.22, rect.bottom() - h * 0.22), w * 0.28, red.gamma_multiply(0.12));
            cp.circle_filled(pos2(rect.right() - w * 0.18, rect.top() + h * 0.24), w * 0.22, teal.gamma_multiply(0.10));
            for i in 1..4 {
                let x = rect.left() + w * (i as f32 * 0.25);
                cp.vline(x, rect.top()..=rect.bottom(), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 8)));
            }
            // Angular corner brackets
            let bl = 14.0;
            let st = Stroke::new(2.0_f32, red);
            cp.line_segment([rect.left_top() + vec2(3.0, 3.0), rect.left_top() + vec2(3.0 + bl, 3.0)], st);
            cp.line_segment([rect.left_top() + vec2(3.0, 3.0), rect.left_top() + vec2(3.0, 3.0 + bl)], st);
            cp.line_segment([rect.right_top() + vec2(-3.0, 3.0), rect.right_top() + vec2(-3.0 - bl, 3.0)], st);
            cp.line_segment([rect.right_top() + vec2(-3.0, 3.0), rect.right_top() + vec2(-3.0, 3.0 + bl)], st);
            cp.line_segment([rect.left_bottom() + vec2(3.0, -3.0), rect.left_bottom() + vec2(3.0 + bl, -3.0)], st);
            cp.line_segment([rect.left_bottom() + vec2(3.0, -3.0), rect.left_bottom() + vec2(3.0, -3.0 - bl)], st);
            cp.line_segment([rect.right_bottom() + vec2(-3.0, -3.0), rect.right_bottom() + vec2(-3.0 - bl, -3.0)], st);
            cp.line_segment([rect.right_bottom() + vec2(-3.0, -3.0), rect.right_bottom() + vec2(-3.0, -3.0 - bl)], st);

            // Top-left tactical minimap privacy-mask block
            let map_sz = (h * 0.38).clamp(36.0, 54.0);
            let map_r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 10.0), vec2(map_sz, map_sz));
            cp.rect_filled(map_r, CornerRadius::ZERO, Color32::from_rgb(0x16, 0x1D, 0x29));
            cp.rect_stroke(map_r, CornerRadius::ZERO, Stroke::new(1.0_f32, red.gamma_multiply(0.85)), StrokeKind::Inside);
            cp.line_segment([map_r.left_top() + vec2(4.0, 4.0), map_r.right_bottom() - vec2(4.0, 4.0)], Stroke::new(1.0_f32, red.gamma_multiply(0.35)));
            cp.line_segment([map_r.right_top() + vec2(-4.0, 4.0), map_r.left_bottom() + vec2(4.0, -4.0)], Stroke::new(1.0_f32, red.gamma_multiply(0.35)));
            let mask_tag = Rect::from_center_size(map_r.center(), vec2(map_sz - 6.0, 12.0));
            cp.rect_filled(mask_tag, CornerRadius::ZERO, red);
            cp.text(mask_tag.center(), Align2::CENTER_CENTER, "MAP MASK", bold_font(6.8), Color32::WHITE);

            // Top-right mini killfeed strip
            let kf = Rect::from_min_size(pos2(rect.right() - w * 0.34, rect.top() + 10.0), vec2(w * 0.30, 12.0));
            cp.rect_filled(kf, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0x16, 0x1D, 0x29, 220));
            cp.rect_filled(Rect::from_min_size(kf.left_top(), vec2(2.5, kf.height())), CornerRadius::ZERO, teal);
            cp.text(kf.center(), Align2::CENTER_CENTER, "ACE  +1 KILL", bold_font(6.8), Color32::from_rgb(0xE8, 0xF0, 0xFA));

            // Right-side compact tactical webcam frame
            let cam_r = Rect::from_min_size(pos2(rect.right() - w * 0.27, rect.top() + h * 0.32), vec2(w * 0.23, h * 0.32));
            cp.rect_filled(cam_r, CornerRadius::ZERO, Color32::from_rgb(0x13, 0x18, 0x24));
            cp.rect_stroke(cam_r, CornerRadius::ZERO, Stroke::new(1.0_f32, Color32::from_rgb(0x2E, 0x37, 0x48)), StrokeKind::Inside);
            cp.hline(cam_r.left()..=cam_r.right(), cam_r.top() + 1.0, Stroke::new(2.0_f32, red));
            paint_mini_webcam_silhouette(&cp, cam_r, Color32::from_rgb(0x32, 0x3E, 0x54));

            // Slim bottom-center esports kill/telemetry strip
            let hud_w = w * 0.58;
            let hud_r = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 14.0), vec2(hud_w, 16.0));
            cp.rect_filled(hud_r, CornerRadius::ZERO, Color32::from_rgb(0x14, 0x1A, 0x24));
            cp.rect_filled(Rect::from_min_size(hud_r.left_top(), vec2(3.0, hud_r.height())), CornerRadius::ZERO, red);
            cp.rect_filled(Rect::from_min_size(pos2(hud_r.right() - 3.0, hud_r.top()), vec2(3.0, hud_r.height())), CornerRadius::ZERO, red);
            cp.text(
                hud_r.center(),
                Align2::CENTER_CENTER,
                "18 / 4 / 7   |   240 FPS",
                FontId::monospace(8.0),
                Color32::from_rgb(0xEC, 0xF1, 0xFA),
            );
            cp.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, Color32::from_rgb(0x24, 0x2C, 0x3A)), StrokeKind::Inside);
        }

        // 3. Kick Neon Minimal — Authentic #0B0E0F stage, clean bottom-left Last Sub / Top Dono pills + #53FC18 accent bar (zero neon box border!)
        PackPreviewKind::KickNeon => {
            let kg = if accent_override.is_some() { acc } else { KICK_GREEN };
            let cr = CornerRadius::same(6);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x0B, 0x0E, 0x0F));
            // Subtle Kick studio spotlight ambient tint
            cp.circle_filled(pos2(rect.left() + w * 0.24, rect.top() + h * 0.25), w * 0.30, kg.gamma_multiply(0.08));
            // Top-left KickOx crisp mini wordmark badge
            cp.text(pos2(rect.left() + 10.0, rect.top() + 13.0), Align2::LEFT_CENTER, "KICK", bold_font(8.5), kg);
            cp.text(pos2(rect.left() + 33.0, rect.top() + 13.0), Align2::LEFT_CENTER, "MINIMAL", bold_font(7.5), Color32::from_rgb(0x9C, 0xA3, 0xAF));
            // Top-right crisp Kick LIVE pill
            let live_r = Rect::from_min_size(pos2(rect.right() - 44.0, rect.top() + 8.0), vec2(36.0, 12.0));
            cp.rect_filled(live_r, CornerRadius::same(4), Color32::from_rgb(0x14, 0x17, 0x1A));
            cp.circle_filled(pos2(live_r.left() + 6.0, live_r.center().y), 2.5, kg.gamma_multiply(pulse));
            cp.text(pos2(live_r.left() + 12.0, live_r.center().y), Align2::LEFT_CENTER, "LIVE", bold_font(7.0), Color32::WHITE);

            // Bottom-left stacked translucent Kick pills: Last Sub & Top Dono
            let pill_w = w * 0.48;
            let p1 = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 44.0), vec2(pill_w, 15.0));
            let p2 = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 25.0), vec2(pill_w * 0.94, 15.0));
            for (r, k, v) in [(p1, "LAST SUB", "AlexGG"), (p2, "TOP DONO", "€25.00")] {
                cp.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(0x14, 0x17, 0x1A, 235));
                cp.rect_filled(Rect::from_min_size(r.left_top() + vec2(0.0, 2.0), vec2(3.0, r.height() - 4.0)), CornerRadius::same(1), kg);
                cp.text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, k, bold_font(6.8), kg);
                cp.text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, v, bold_font(7.2), Color32::from_rgb(0xF3, 0xF5, 0xF7));
            }

            // Bottom-right clean minimal webcam card with crisp hairline (NO neon box outline!)
            let cam_r = Rect::from_min_size(pos2(rect.right() - w * 0.30, rect.bottom() - h * 0.40), vec2(w * 0.25, h * 0.32));
            cp.rect_filled(cam_r, CornerRadius::same(6), Color32::from_rgb(0x14, 0x17, 0x1A));
            cp.rect_stroke(cam_r, CornerRadius::same(6), Stroke::new(1.0_f32, Color32::from_rgb(0x24, 0x27, 0x2C)), StrokeKind::Inside);
            cp.rect_filled(Rect::from_min_size(pos2(cam_r.left() + 8.0, cam_r.top()), vec2(cam_r.width() - 16.0, 2.2)), CornerRadius::same(1), kg);
            paint_mini_webcam_silhouette(&cp, cam_r, Color32::from_rgb(0x2B, 0x31, 0x3A));

            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgb(0x24, 0x27, 0x2C)), StrokeKind::Inside);
        }

        // 4. Twitch Purple Stream Pack — #0E0E10 stage, #9146FF rounded webcam frame, purple sub-goal bar & side chat preview
        PackPreviewKind::TwitchVapor => {
            let purp = if accent_override.is_some() { acc } else { TWITCH_PURPLE };
            let cr = CornerRadius::same(6);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x0E, 0x0E, 0x10));
            cp.circle_filled(pos2(rect.left() + w * 0.26, rect.bottom() - h * 0.25), w * 0.30, purp.gamma_multiply(0.14));

            // Top-left compact Sub Goal bar
            let goal_r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 10.0), vec2(w * 0.48, 24.0));
            cp.rect_filled(goal_r, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1B));
            cp.rect_stroke(goal_r, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(0x2F, 0x2F, 0x35)), StrokeKind::Inside);
            cp.text(pos2(goal_r.left() + 6.0, goal_r.top() + 7.5), Align2::LEFT_CENTER, "SUB GOAL", bold_font(6.8), Color32::from_rgb(0xBF, 0x94, 0xFF));
            cp.text(pos2(goal_r.right() - 6.0, goal_r.top() + 7.5), Align2::RIGHT_CENTER, "42 / 50", FontId::monospace(6.8), Color32::WHITE);
            let bar = Rect::from_min_size(pos2(goal_r.left() + 6.0, goal_r.bottom() - 7.0), vec2(goal_r.width() - 12.0, 4.0));
            cp.rect_filled(bar, CornerRadius::same(2), Color32::from_rgb(0x26, 0x26, 0x2C));
            cp.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * 0.84, 4.0)), CornerRadius::same(2), purp);

            // Bottom-left sleek #9146FF rounded webcam frame
            let cam_r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - h * 0.46), vec2(w * 0.36, h * 0.38));
            cp.rect_filled(cam_r, CornerRadius::same(6), Color32::from_rgb(0x18, 0x18, 0x1B));
            cp.rect_stroke(cam_r, CornerRadius::same(6), Stroke::new(1.5_f32, purp), StrokeKind::Inside);
            paint_mini_webcam_silhouette(&cp, cam_r, Color32::from_rgb(0x3D, 0x34, 0x54));

            // Right-side clean Twitch chat overlay preview
            let chat_r = Rect::from_min_size(pos2(rect.right() - w * 0.33, rect.top() + 10.0), vec2(w * 0.29, h - 20.0));
            cp.rect_filled(chat_r, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1B));
            cp.rect_stroke(chat_r, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(0x2F, 0x2F, 0x35)), StrokeKind::Inside);
            cp.text(pos2(chat_r.left() + 6.0, chat_r.top() + 8.0), Align2::LEFT_CENTER, "STREAM CHAT", bold_font(6.2), Color32::from_rgb(0xAD, 0xAD, 0xB8));
            let name_cols = [purp, Color32::from_rgb(0xBF, 0x94, 0xFF), Color32::from_rgb(0x38, 0xBD, 0xF8), Color32::from_rgb(0xF4, 0x72, 0xB6)];
            for row in 0..5 {
                let ly = chat_r.top() + 18.0 + row as f32 * ((chat_r.height() - 24.0) / 5.0);
                let nw = 13.0 + ((row * 5) % 9) as f32;
                cp.rect_filled(Rect::from_min_size(pos2(chat_r.left() + 6.0, ly), vec2(nw, 3.5)), CornerRadius::same(1), name_cols[row % name_cols.len()]);
                let tw = (chat_r.width() - nw - 16.0).max(8.0) * (0.65 + ((row * 13) % 30) as f32 / 100.0);
                cp.rect_filled(Rect::from_min_size(pos2(chat_r.left() + 9.0 + nw, ly), vec2(tw, 3.5)), CornerRadius::same(1), Color32::from_rgb(0xCE, 0xCE, 0xD8));
            }
            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgb(0x2F, 0x2F, 0x35)), StrokeKind::Inside);
        }

        // 5. 8-Bit Pixel Arcade — Sharp 0px pixel-art border, stepped chunky pixel health/sub bar, retro READY PLAYER 1 badge
        PackPreviewKind::PixelArcade => {
            let cyan = if accent_override.is_some() { acc } else { Color32::from_rgb(0x38, 0xBD, 0xF8) };
            let mag = Color32::from_rgb(0xF4, 0x72, 0xB6);
            let gold = Color32::from_rgb(0xFA, 0xCC, 0x15);
            cp.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x0D, 0x0E, 0x1B));
            // Faint CRT scanlines + retro pixel stars
            let mut y = rect.top() + 3.0;
            while y < rect.bottom() {
                cp.hline(rect.left()..=rect.right(), y, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 9)));
                y += 4.0;
            }
            for (sx, sy) in [(0.14, 0.16), (0.86, 0.18), (0.20, 0.56), (0.82, 0.52), (0.50, 0.12)] {
                cp.rect_filled(
                    Rect::from_min_size(pos2(rect.left() + w * sx, rect.top() + h * sy), vec2(2.5, 2.5)),
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                );
            }
            // Stepped chunky pixel corner blocks
            for corner in [
                rect.left_top() + vec2(4.0, 4.0),
                rect.right_top() + vec2(-10.0, 4.0),
                rect.left_bottom() + vec2(4.0, -10.0),
                rect.right_bottom() + vec2(-10.0, -10.0),
            ] {
                cp.rect_filled(Rect::from_min_size(corner, vec2(6.0, 6.0)), CornerRadius::ZERO, mag);
            }

            // Retro READY PLAYER 1 pixel badge
            let badge = Rect::from_center_size(pos2(rect.center().x, rect.top() + h * 0.32), vec2(w * 0.68, 22.0));
            cp.rect_filled(badge.translate(vec2(3.0, 3.0)), CornerRadius::ZERO, Color32::from_black_alpha(200));
            cp.rect_filled(badge, CornerRadius::ZERO, Color32::from_rgb(0x16, 0x18, 0x30));
            cp.rect_stroke(badge, CornerRadius::ZERO, Stroke::new(2.0_f32, cyan), StrokeKind::Inside);
            cp.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "READY PLAYER 1",
                FontId::monospace((h * 0.092).clamp(9.0, 12.0)),
                gold,
            );

            // Chunky stepped 8-bit HP / SUB segmented bar
            let bar_x = rect.left() + 14.0;
            let bar_y = rect.bottom() - 32.0;
            cp.text(pos2(bar_x, bar_y - 8.0), Align2::LEFT_CENTER, "SUB HP", FontId::monospace(7.5), cyan);
            let segs = 10usize;
            let seg_w = ((w * 0.46) / segs as f32).clamp(6.0, 12.0);
            for i in 0..segs {
                let sr = Rect::from_min_size(pos2(bar_x + i as f32 * (seg_w + 2.0), bar_y), vec2(seg_w, 10.0));
                let col = if i < 7 { if i < 5 { cyan } else { mag } } else { Color32::from_rgb(0x1D, 0x20, 0x38) };
                cp.rect_filled(sr, CornerRadius::ZERO, col);
            }
            // Retro score readout bottom-right
            cp.text(
                pos2(rect.right() - 12.0, rect.bottom() - 24.0),
                Align2::RIGHT_CENTER,
                "1UP 009420",
                FontId::monospace(8.2),
                Color32::WHITE,
            );
            cp.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(2.0_f32, cyan), StrokeKind::Inside);
        }

        // 6. Cozy Just Chatting Glass — Warm dark smoked-glass rounded camera card (16:9 split w/ frosted chat on right)
        PackPreviewKind::CozyGlass => {
            let warm = if accent_override.is_some() { acc } else { Color32::from_rgb(0xF5, 0x9E, 0x0B) };
            let rose = Color32::from_rgb(0xEC, 0x48, 0x99);
            let cr = CornerRadius::same(8);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x14, 0x11, 0x1B));
            // Soft warm ambient bokeh glow behind smoked glass cards
            cp.circle_filled(pos2(rect.left() + w * 0.28, rect.top() + h * 0.34), w * 0.30, warm.gamma_multiply(0.20));
            cp.circle_filled(pos2(rect.right() - w * 0.20, rect.bottom() - h * 0.24), w * 0.26, rose.gamma_multiply(0.16));

            // Left smoked-glass camera card (~60% width)
            let cam_r = Rect::from_min_max(
                pos2(rect.left() + 10.0, rect.top() + 12.0),
                pos2(rect.left() + w * 0.61, rect.bottom() - 12.0),
            );
            cp.rect_filled(cam_r, CornerRadius::same(10), Color32::from_rgba_unmultiplied(0x21, 0x1D, 0x2B, 210));
            cp.rect_stroke(cam_r, CornerRadius::same(10), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 44)), StrokeKind::Inside);
            paint_mini_webcam_silhouette(&cp, cam_r, Color32::from_rgba_unmultiplied(0xE8, 0xD6, 0xC4, 65));
            let tag_r = Rect::from_min_size(pos2(cam_r.left() + 7.0, cam_r.bottom() - 18.0), vec2(68.0, 12.0));
            cp.rect_filled(tag_r, CornerRadius::same(6), Color32::from_rgba_unmultiplied(0x12, 0x10, 0x18, 210));
            cp.text(tag_r.center(), Align2::CENTER_CENTER, "JUST CHATTING", bold_font(6.5), warm);

            // Right frosted translucent chat card (~32% width)
            let chat_r = Rect::from_min_max(
                pos2(cam_r.right() + 8.0, rect.top() + 12.0),
                pos2(rect.right() - 10.0, rect.bottom() - 12.0),
            );
            cp.rect_filled(chat_r, CornerRadius::same(10), Color32::from_rgba_unmultiplied(0x1E, 0x1A, 0x28, 195));
            cp.rect_stroke(chat_r, CornerRadius::same(10), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)), StrokeKind::Inside);
            for i in 0..4 {
                let ly = chat_r.top() + 12.0 + i as f32 * ((chat_r.height() - 22.0) / 4.0);
                let msg_r = Rect::from_min_size(pos2(chat_r.left() + 6.0, ly), vec2((chat_r.width() - 12.0).max(10.0), 10.0));
                cp.rect_filled(msg_r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
                cp.rect_filled(Rect::from_min_size(msg_r.left_top() + vec2(4.0, 3.5), vec2(12.0, 3.0)), CornerRadius::same(1), if i % 2 == 0 { warm } else { sec });
                cp.rect_filled(Rect::from_min_size(msg_r.left_top() + vec2(19.0, 3.5), vec2((msg_r.width() - 24.0).max(6.0), 3.0)), CornerRadius::same(1), Color32::from_rgba_unmultiplied(245, 240, 235, 160));
            }
            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)), StrokeKind::Inside);
        }

        // 7. Stealth FPS Zero-Clutter — Dark unobstructed gameplay crosshair stage, boxless drop-shadow chat lines & tiny corner FPS/LIVE tag
        PackPreviewKind::StealthFps => {
            let cr = CornerRadius::same(6);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x07, 0x09, 0x0D));
            // Subtle tactical horizon & silhouette structures (gameplay stage feel)
            cp.rect_filled(
                Rect::from_min_max(pos2(rect.left(), rect.top() + h * 0.56), rect.right_bottom()),
                CornerRadius::ZERO,
                Color32::from_rgb(0x0E, 0x12, 0x1A),
            );
            cp.rect_filled(
                Rect::from_min_size(pos2(rect.left() + w * 0.14, rect.top() + h * 0.40), vec2(w * 0.18, h * 0.18)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x11, 0x16, 0x20),
            );
            cp.rect_filled(
                Rect::from_min_size(pos2(rect.right() - w * 0.28, rect.top() + h * 0.36), vec2(w * 0.20, h * 0.22)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x11, 0x16, 0x20),
            );
            // Center crisp minimal FPS crosshair + scope ring
            let c = rect.center();
            let ch_col = Color32::from_rgba_unmultiplied(255, 255, 255, 110);
            cp.circle_stroke(c, 16.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)));
            cp.line_segment([pos2(c.x - 10.0, c.y), pos2(c.x - 3.5, c.y)], Stroke::new(1.2_f32, ch_col));
            cp.line_segment([pos2(c.x + 3.5, c.y), pos2(c.x + 10.0, c.y)], Stroke::new(1.2_f32, ch_col));
            cp.line_segment([pos2(c.x, c.y - 10.0), pos2(c.x, c.y - 3.5)], Stroke::new(1.2_f32, ch_col));
            cp.line_segment([pos2(c.x, c.y + 3.5), pos2(c.x, c.y + 10.0)], Stroke::new(1.2_f32, ch_col));
            cp.circle_filled(c, 1.5, acc);

            // Tiny corner LIVE + FPS tag (zero box clutter)
            cp.circle_filled(pos2(rect.right() - 56.0, rect.top() + 11.0), 2.3, LIVE_RED.gamma_multiply(pulse));
            cp.text(
                pos2(rect.right() - 50.0, rect.top() + 11.0),
                Align2::LEFT_CENTER,
                "LIVE · 240 FPS",
                FontId::monospace(7.2),
                Color32::from_rgba_unmultiplied(235, 240, 248, 220),
            );

            // Boxless floating drop-shadow chat lines bottom-left
            let lines = [("kairo:", "insane flick!"), ("mira:", "cleanest hud"), ("vexo:", "zero clutter")];
            for (i, (u, m)) in lines.iter().enumerate() {
                let ly = rect.bottom() - 34.0 + i as f32 * 10.5;
                let txt = format!("{u} {m}");
                cp.text(pos2(rect.left() + 11.0, ly + 1.0), Align2::LEFT_CENTER, &txt, FontId::proportional(7.8), Color32::from_black_alpha(230));
                cp.text(pos2(rect.left() + 10.0, ly), Align2::LEFT_CENTER, *u, bold_font(7.8), acc);
                cp.text(pos2(rect.left() + 33.0, ly), Align2::LEFT_CENTER, *m, FontId::proportional(7.8), Color32::from_rgb(0xE8, 0xEC, 0xF4));
            }
            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgb(0x20, 0x24, 0x2E)), StrokeKind::Inside);
        }

        // 8. YouTube Red Studio — #0F0F0F stage, top-right crimson Super Chat card (€10.00), streak pill & YouTube-red lower-third bar
        PackPreviewKind::YouTubeRed => {
            let yt = if accent_override.is_some() { acc } else { Color32::from_rgb(0xFF, 0x00, 0x00) };
            let cr = CornerRadius::same(8);
            cp.rect_filled(rect, cr, Color32::from_rgb(0x0F, 0x0F, 0x0F));
            cp.circle_filled(pos2(rect.right() - w * 0.25, rect.top() + h * 0.25), w * 0.28, yt.gamma_multiply(0.11));

            // Top-left red streak/countdown pill
            let pill = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 10.0), vec2(74.0, 16.0));
            cp.rect_filled(pill, CornerRadius::same(8), Color32::from_rgb(0x21, 0x21, 0x21));
            cp.rect_filled(Rect::from_min_size(pill.min, vec2(26.0, 16.0)), CornerRadius::same(8), yt);
            cp.text(pos2(pill.left() + 13.0, pill.center().y), Align2::CENTER_CENTER, "LIVE", bold_font(6.8), Color32::WHITE);
            cp.text(pos2(pill.left() + 32.0, pill.center().y), Align2::LEFT_CENTER, "DAY 14", FontId::monospace(7.2), Color32::WHITE);

            // Top-right crimson Super Chat card (€10.00)
            let sc = Rect::from_min_size(pos2(rect.right() - w * 0.45, rect.top() + 10.0), vec2(w * 0.41, 32.0));
            cp.rect_filled(sc, CornerRadius::same(6), Color32::from_rgb(0xE6, 0x21, 0x17));
            let sc_hdr = Rect::from_min_size(sc.min, vec2(sc.width(), 14.0));
            cp.rect_filled(sc_hdr, CornerRadius::same(6), Color32::from_rgb(0xB8, 0x0D, 0x0D));
            cp.text(pos2(sc_hdr.left() + 6.0, sc_hdr.center().y), Align2::LEFT_CENTER, "SUPER CHAT", bold_font(6.2), Color32::from_rgba_unmultiplied(255, 255, 255, 225));
            cp.text(pos2(sc_hdr.right() - 6.0, sc_hdr.center().y), Align2::RIGHT_CENTER, "€10.00", bold_font(7.5), Color32::WHITE);
            cp.text(pos2(sc.left() + 6.0, sc.bottom() - 8.5), Align2::LEFT_CENTER, "Let's go!! Great stream!", FontId::proportional(7.0), Color32::WHITE);

            // Bottom YouTube-red lower-third bar
            let lt = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 26.0), vec2(w - 20.0, 17.0));
            cp.rect_filled(lt, CornerRadius::same(8), Color32::from_rgb(0x1E, 0x1E, 0x1E));
            cp.rect_filled(Rect::from_min_size(lt.min, vec2(4.0, lt.height())), CornerRadius::same(2), yt);
            cp.text(pos2(lt.left() + 11.0, lt.center().y), Align2::LEFT_CENTER, "YOUTUBE LIVE STUDIO", bold_font(7.8), Color32::WHITE);
            cp.text(pos2(lt.right() - 8.0, lt.center().y), Align2::RIGHT_CENTER, "00:42:10", FontId::monospace(7.2), Color32::from_rgb(0xAA, 0xAA, 0xAA));
            cp.rect_stroke(rect, cr, Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x30, 0x30)), StrokeKind::Inside);
        }

        // 9. Retro Pixel Pet Pack — Arcade room floor, hopping 8-bit Mini Ox + speech bubble ("GG!"), pixel hearts/XP bar & subathon clock
        PackPreviewKind::PixelPet => {
            let cyan = if accent_override.is_some() { acc } else { Color32::from_rgb(0x38, 0xBD, 0xF8) };
            let gold = Color32::from_rgb(0xFB, 0xBF, 0x24);
            let pink = Color32::from_rgb(0xF4, 0x72, 0xB6);
            cp.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x0D, 0x0E, 0x1B));

            // Pixel checkerboard arcade floor at bottom
            let floor_y = rect.bottom() - h * 0.24;
            let tile = 8.0;
            let mut tx = rect.left();
            let mut col_i = 0;
            while tx < rect.right() {
                for row_i in 0..3 {
                    let ty = floor_y + row_i as f32 * tile;
                    if ty >= rect.bottom() {
                        break;
                    }
                    let c = if (col_i + row_i) % 2 == 0 {
                        Color32::from_rgb(0x1B, 0x1F, 0x3A)
                    } else {
                        Color32::from_rgb(0x12, 0x15, 0x2A)
                    };
                    cp.rect_filled(Rect::from_min_size(pos2(tx, ty), vec2(tile, tile)), CornerRadius::ZERO, c);
                }
                tx += tile;
                col_i += 1;
            }
            cp.hline(rect.left()..=rect.right(), floor_y, Stroke::new(1.5_f32, cyan.gamma_multiply(0.65)));

            // Top-left pixel hearts + XP bar
            for i in 0..3 {
                let hx = rect.left() + 10.0 + i as f32 * 10.0;
                cp.rect_filled(Rect::from_min_size(pos2(hx, rect.top() + 9.0), vec2(6.0, 6.0)), CornerRadius::ZERO, pink);
            }
            let xp = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 20.0), vec2(w * 0.34, 6.0));
            cp.rect_filled(xp, CornerRadius::ZERO, Color32::from_rgb(0x1B, 0x1F, 0x38));
            cp.rect_filled(Rect::from_min_size(xp.min, vec2(xp.width() * 0.72, 6.0)), CornerRadius::ZERO, gold);

            // Top-right stepped pixel subathon clock
            let clk = Rect::from_min_size(pos2(rect.right() - 68.0, rect.top() + 9.0), vec2(58.0, 18.0));
            cp.rect_filled(clk, CornerRadius::ZERO, Color32::from_rgb(0x15, 0x18, 0x30));
            cp.rect_stroke(clk, CornerRadius::ZERO, Stroke::new(1.5_f32, cyan), StrokeKind::Inside);
            cp.text(clk.center(), Align2::CENTER_CENTER, "01:00:00", FontId::monospace(8.5), Color32::WHITE);

            // Hopping 8-bit Mini Ox sprite + shadow + speech bubble ("GG!")
            let hop = if animate { (t * 5.2).sin().abs() * 6.0 } else { 2.0 };
            let px = rect.center().x + if animate { (t * 1.1).sin() * 14.0 } else { 0.0 };
            let py = floor_y - 9.0 - hop;
            cp.rect_filled(Rect::from_center_size(pos2(px, floor_y + 2.0), vec2(20.0, 4.0)), CornerRadius::ZERO, Color32::from_black_alpha(120));
            // Horns
            cp.rect_filled(Rect::from_center_size(pos2(px - 9.0, py - 11.0), vec2(4.0, 5.0)), CornerRadius::ZERO, gold);
            cp.rect_filled(Rect::from_center_size(pos2(px + 9.0, py - 11.0), vec2(4.0, 5.0)), CornerRadius::ZERO, gold);
            // Body
            cp.rect_filled(Rect::from_center_size(pos2(px, py), vec2(20.0, 16.0)), CornerRadius::ZERO, cyan);
            // Eyes + snout
            cp.rect_filled(Rect::from_center_size(pos2(px - 4.0, py - 2.0), vec2(3.0, 3.0)), CornerRadius::ZERO, Color32::WHITE);
            cp.rect_filled(Rect::from_center_size(pos2(px + 4.0, py - 2.0), vec2(3.0, 3.0)), CornerRadius::ZERO, Color32::WHITE);
            cp.rect_filled(Rect::from_center_size(pos2(px, py + 4.0), vec2(10.0, 4.0)), CornerRadius::ZERO, pink);
            // Speech bubble
            let bub = Rect::from_center_size(pos2(px + 20.0, py - 18.0), vec2(28.0, 14.0));
            cp.rect_filled(bub, CornerRadius::ZERO, Color32::WHITE);
            cp.rect_stroke(bub, CornerRadius::ZERO, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Inside);
            cp.text(bub.center(), Align2::CENTER_CENTER, "GG!", FontId::monospace(8.0), Color32::BLACK);

            cp.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(2.0_f32, cyan), StrokeKind::Inside);
        }
    }
}

pub fn show(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let time = ui.ctx().input(|i| i.time);
    let animate = app.config.overlay_animations_enabled;

    egui::ScrollArea::vertical()
        .id_salt("marketplace_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            // Header bar — 100% Free Overlays Only
            card_frame().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(bold("FREE OVERLAYS & PACKS", 15.0, p.text_primary));
                        ui.label(
                            RichText::new(format!(
                                "{}  |  100% Free built-in & community overlay packs — zero paywalls",
                                app.marketplace.registry_name
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        status_chip(
                            ui,
                            EMERALD,
                            &format!("{} Free Packs", app.marketplace.packs.len()),
                            p.text_primary,
                        );
                    });
                });
            });

            // Search + Category Filter Strip + 1-Click Pack Color Sync
            let lang = app.config.language;
            card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.marketplace_search)
                            .hint_text("Search free overlays (Broadcast Pro, Kick, Pixel, Pet, Valorant...)")
                            .desired_width(240.0),
                    );
                    for cat in PackCategory::all_filters() {
                        if tool_button(ui, cat.label(), app.marketplace_category == cat).clicked() {
                            app.marketplace_category = cat;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.label(bold(tr(lang, "pack_accent_color"), 11.5, p.text_muted));
                    let mut c = parse_hex(&app.marketplace_pack_accent, p.accent);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                        app.marketplace_sync_accent = true;
                    }
                    ui.add(egui::TextEdit::singleline(&mut app.marketplace_pack_accent).desired_width(78.0));
                    if tool_button(ui, tr(lang, "sync_ui_accent"), false).clicked() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", p.accent.r(), p.accent.g(), p.accent.b());
                        app.marketplace_sync_accent = true;
                    }
                    ui.checkbox(&mut app.marketplace_sync_accent, "Apply on install");
                    if !app.scenes.is_empty() && tool_button(ui, "Recolor Current Scenes", false).clicked() {
                        let acc = app.marketplace_pack_accent.clone();
                        app.scenes.apply_accent_color(&acc);
                        app.program_scene = app.scenes.active_scene().cloned();
                        app.save_scenes_quiet();
                        app.bus.hud_notice(format!("Synced all scenes -> {acc}"));
                    }
                });
            });

            let q = app.marketplace_search.trim().to_lowercase();
            let filtered: Vec<MarketplacePack> = app
                .marketplace
                .packs
                .iter()
                .filter(|pack| {
                    let cat_ok = app.marketplace_category == PackCategory::All
                        || pack.category == app.marketplace_category;
                    let text_ok = q.is_empty()
                        || pack.name.to_lowercase().contains(&q)
                        || pack.description.to_lowercase().contains(&q)
                        || pack.author.to_lowercase().contains(&q)
                        || pack.tags.iter().any(|t| t.to_lowercase().contains(&q));
                    cat_ok && text_ok
                })
                .cloned()
                .collect();

            if filtered.is_empty() {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(18.0);
                        ui.label(bold("No matching free packs", 13.5, p.text_muted));
                        ui.label(
                            RichText::new("Clear the search filter to see all built-in free packs.")
                                .size(12.0)
                                .color(p.text_dim),
                        );
                        ui.add_space(18.0);
                    });
                });
                return;
            }

            let gap = 12.0;
            let avail = ui.available_width();
            let cols = if avail >= 920.0 {
                3
            } else if avail >= 560.0 {
                2
            } else {
                1
            };
            let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(240.0);
            let mut install_clicked: Option<MarketplacePack> = None;

            for row in filtered.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for pack in row {
                        let inner_w = (card_w - 28.0).max(180.0);
                        card_frame().show(ui, |ui| {
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.vertical(|ui| {
                                let prev_h = (inner_w * 9.0 / 16.0).clamp(108.0, 165.0);
                                let (prev_r, _) =
                                    ui.allocate_exact_size(vec2(inner_w, prev_h), Sense::hover());
                                let accent_ov = if app.marketplace_sync_accent {
                                    Some(parse_hex(&app.marketplace_pack_accent, p.accent))
                                } else {
                                    None
                                };
                                paint_pack_preview(ui.painter(), prev_r, pack, time, animate, accent_ov);
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    ui.label(bold(&pack.name, 14.0, p.text_primary));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        egui::Frame::new()
                                            .fill(EMERALD.gamma_multiply(0.18))
                                            .stroke(Stroke::new(1.0_f32, EMERALD.gamma_multiply(0.7)))
                                            .corner_radius(p.ctrl_radius)
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(bold("FREE", 10.0, EMERALD));
                                            });
                                    });
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "by {}  |  {} scene(s)",
                                        pack.author, pack.scene_count
                                    ))
                                    .size(11.0)
                                    .color(p.accent_hover),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&pack.description)
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&pack.widget_summary)
                                        .size(10.5)
                                        .color(p.text_dim),
                                );
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        for tag in pack.tags.iter().take(3) {
                                            egui::Frame::new()
                                                .fill(p.bg_surface)
                                                .stroke(Stroke::new(1.0_f32, p.border))
                                                .corner_radius(p.ctrl_radius)
                                                .inner_margin(Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(tag)
                                                            .size(10.0)
                                                            .color(p.text_muted),
                                                    );
                                                });
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if cta_button(
                                            ui,
                                            "Install Pack",
                                            p.accent,
                                            p.accent_text,
                                            vec2(98.0, 28.0),
                                        )
                                        .clicked()
                                        {
                                            install_clicked = Some(pack.clone());
                                        }
                                    });
                                });
                            });
                        });
                    }
                });
            }

            if let Some(pack) = install_clicked {
                app.marketplace_install_pending = Some(pack);
            }

            ui.add_space(16.0);
        });
}

/// Modal confirming "Add to Scenes" vs "Replace Scenes" when installing a Free Marketplace Pack.
pub fn show_modals(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();

    if let Some(pack) = app.marketplace_install_pending.clone() {
        let mut choice: Option<bool> = None; // false = merge, true = replace
        let mut cancel = false;

        let frame = egui::Frame::new()
            .fill(p.bg_elevated)
            .stroke(Stroke::new(p.border_w, p.border_hover))
            .corner_radius(p.card_radius)
            .inner_margin(Margin::same(18));

        let modal = egui::Modal::new(egui::Id::new("marketplace_install_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(bold(format!("Install {}", pack.name), 16.0, p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::icon_button_tinted(
                            ui,
                            Icon::CloseX,
                            22.0,
                            p.text_muted,
                            p.text_primary,
                            "Cancel",
                        )
                        .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new(&pack.widget_summary).size(12.0).color(p.text_muted));
                ui.add_space(8.0);
                let lang = app.config.language;
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut app.marketplace_sync_accent, tr(lang, "pack_accent_color"));
                    let mut c = parse_hex(&app.marketplace_pack_accent, p.accent);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                        app.marketplace_sync_accent = true;
                    }
                    if tool_button(ui, tr(lang, "sync_ui_accent"), false).clicked() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", p.accent.r(), p.accent.g(), p.accent.b());
                        app.marketplace_sync_accent = true;
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if cta_button(ui, "Add to Scenes", ACCENT, ACCENT_TEXT, vec2(124.0, 30.0))
                        .clicked()
                    {
                        choice = Some(false);
                    }
                    if tool_button(ui, "Replace Scenes", false).clicked() {
                        choice = Some(true);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if modal.should_close() || cancel {
            app.marketplace_install_pending = None;
        } else if let Some(replace) = choice {
            let accent_ov = if app.marketplace_sync_accent {
                Some(app.marketplace_pack_accent.as_str())
            } else {
                None
            };
            if let Some(n) = app.scenes.install_marketplace_pack_with_accent(&pack.id, replace, accent_ov) {
                app.program_scene = app.scenes.active_scene().cloned();
                app.editor.selected_widget_id = None;
                app.editor.edit_mode = true;
                app.scene_transition_at = Some(std::time::Instant::now());
                app.save_scenes();
                app.notify_pack_installed();
                app.set_workspace_mode(WorkspaceMode::Studio);
                let msg = format!("Installed '{}' ({n} scenes, 100% free)", pack.name);
                app.bus.log(msg.clone());
                app.bus.system(msg);
                app.bus.hud_notice(format!("Installed {}", pack.name));
            }
            app.marketplace_install_pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use streamox_core::MarketplaceRegistry;

    #[test]
    fn every_builtin_pack_maps_to_unique_bespoke_preview_variant() {
        let reg = MarketplaceRegistry::builtin_catalog();
        assert!(!reg.packs.is_empty());
        let mut seen = HashSet::new();
        for pack in &reg.packs {
            let exact = PackPreviewKind::for_pack_id(&pack.id).unwrap_or_else(|| {
                panic!("Pack '{}' ({}) has no dedicated PackPreviewKind arm!", pack.id, pack.name)
            });
            assert_eq!(PackPreviewKind::for_pack(pack), exact);
            assert!(
                seen.insert(exact),
                "Duplicate preview variant {:?} shared by pack '{}'",
                exact,
                pack.id
            );
        }
        assert_eq!(seen.len(), reg.packs.len());
    }
}
