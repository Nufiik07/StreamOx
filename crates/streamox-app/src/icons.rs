//! Crisp 1.5px vector icon painters drawn directly via `egui::Painter`.
//!
//! Replaces Segoe UI missing Unicode glyphs (`▾`, `↗`, `×`, `›`, `↻`, etc.)
//! so StreamOx never renders `□` tofu squares on Windows.
#![allow(dead_code)]

use crate::theme;
use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    CloseX,
    Popout,
    EyeOpen,
    EyeOff,
    LockClosed,
    LockOpen,
    Pen,
    Plus,
    Trash,
    ArrowUp,
    ArrowDown,
    Refresh,
    Pause,
    Play,
    Clock,
    // Activity Rail & Minimal Top Bar pro icons (1.5px consistent stroke)
    Studio,
    Dashboard,
    Marketplace,
    Monitor,
    ChatBubble,
    IrlSignal,
    MobileRemote,
    GhostHud,
    ThemePalette,
    SettingsGear,
    PanicShield,
    SleepMoon,
    RecordDot,
    Duplicate,
    AiSparkle,
    // Broadcast studio & mixer precision icons (16x16, 1.5px stroke)
    Bot,
    VirtualCam,
    StudioMode,
    Filters,
    Mic,
    MicMuted,
    Speaker,
    SpeakerMuted,
    // OBS 32 Qt dock & context bar vector icons
    Undock,
    MoreVertical,
    Pointer,
    Trophy,
    Headphones,
    Bell,
}

#[inline]
fn snap(v: f32) -> f32 {
    v.floor() + 0.5
}

#[inline]
fn sp(x: f32, y: f32) -> Pos2 {
    pos2(snap(x), snap(y))
}

/// Paints a crisp pixel-aligned 16x16 vector icon centered inside `rect` with stroke width 1.5px.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = pos2(rect.center().x.round(), rect.center().y.round());
    let r = (rect.width().min(rect.height()) * 0.40).clamp(4.0, 7.5);
    let st = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.4_f32, color);

    match icon {
        Icon::ChevronDown => {
            let pts = vec![
                pos2(c.x - r, c.y - r * 0.35),
                pos2(c.x, c.y + r * 0.50),
                pos2(c.x + r, c.y - r * 0.35),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::ChevronRight => {
            let pts = vec![
                pos2(c.x - r * 0.35, c.y - r),
                pos2(c.x + r * 0.50, c.y),
                pos2(c.x - r * 0.35, c.y + r),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::ChevronLeft => {
            let pts = vec![
                pos2(c.x + r * 0.35, c.y - r),
                pos2(c.x - r * 0.50, c.y),
                pos2(c.x + r * 0.35, c.y + r),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::CloseX => {
            let d = r * 0.85;
            painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], st);
            painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], st);
        }
        Icon::Popout => {
            let d = r * 0.92;
            // Open box (left + bottom)
            let box_pts = vec![
                pos2(c.x - d * 0.1, c.y - d * 0.75),
                pos2(c.x - d, c.y - d * 0.75),
                pos2(c.x - d, c.y + d),
                pos2(c.x + d * 0.75, c.y + d),
                pos2(c.x + d * 0.75, c.y + d * 0.1),
            ];
            painter.add(egui::Shape::line(box_pts, thin));
            // Diagonal arrow to top-right
            let tip = pos2(c.x + d, c.y - d);
            painter.line_segment([pos2(c.x - d * 0.15, c.y + d * 0.15), tip], st);
            painter.line_segment([pos2(tip.x - d * 0.75, tip.y), tip], st);
            painter.line_segment([pos2(tip.x, tip.y + d * 0.75), tip], st);
        }
        Icon::EyeOpen => {
            let w = r * 1.2;
            let h = r * 0.72;
            let top = vec![
                pos2(c.x - w, c.y),
                pos2(c.x - w * 0.45, c.y - h),
                pos2(c.x + w * 0.45, c.y - h),
                pos2(c.x + w, c.y),
            ];
            let bot = vec![
                pos2(c.x - w, c.y),
                pos2(c.x - w * 0.45, c.y + h),
                pos2(c.x + w * 0.45, c.y + h),
                pos2(c.x + w, c.y),
            ];
            painter.add(egui::Shape::line(top, thin));
            painter.add(egui::Shape::line(bot, thin));
            painter.circle_filled(c, (r * 0.34).max(1.6), color);
        }
        Icon::EyeOff => {
            let w = r * 1.15;
            let h = r * 0.65;
            let top = vec![
                pos2(c.x - w, c.y),
                pos2(c.x - w * 0.45, c.y - h),
                pos2(c.x + w * 0.45, c.y - h),
                pos2(c.x + w, c.y),
            ];
            painter.add(egui::Shape::line(top, Stroke::new(1.2_f32, color.gamma_multiply(0.7))));
            painter.line_segment([pos2(c.x - w * 0.9, c.y + h * 1.1), pos2(c.x + w * 0.9, c.y - h * 1.1)], st);
        }
        Icon::LockClosed => {
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.85, c.y - r * 0.1),
                pos2(c.x + r * 0.85, c.y + r * 0.95),
            );
            painter.rect_stroke(body, CornerRadius::same(2), thin, StrokeKind::Inside);
            // Closed shackle
            let sh = vec![
                pos2(c.x - r * 0.48, c.y - r * 0.1),
                pos2(c.x - r * 0.48, c.y - r * 0.72),
                pos2(c.x - r * 0.18, c.y - r * 0.95),
                pos2(c.x + r * 0.18, c.y - r * 0.95),
                pos2(c.x + r * 0.48, c.y - r * 0.72),
                pos2(c.x + r * 0.48, c.y - r * 0.1),
            ];
            painter.add(egui::Shape::line(sh, thin));
        }
        Icon::LockOpen => {
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.85, c.y - r * 0.05),
                pos2(c.x + r * 0.85, c.y + r * 0.95),
            );
            painter.rect_stroke(body, CornerRadius::same(2), thin, StrokeKind::Inside);
            // Open shackle lifted on right
            let sh = vec![
                pos2(c.x - r * 0.48, c.y - r * 0.05),
                pos2(c.x - r * 0.48, c.y - r * 0.72),
                pos2(c.x - r * 0.18, c.y - r * 0.98),
                pos2(c.x + r * 0.25, c.y - r * 0.98),
                pos2(c.x + r * 0.55, c.y - r * 0.68),
            ];
            painter.add(egui::Shape::line(sh, thin));
        }
        Icon::Pen => {
            let p0 = pos2(c.x - r * 0.85, c.y + r * 0.85);
            let p1 = pos2(c.x + r * 0.75, c.y - r * 0.75);
            painter.line_segment([p0, p1], st);
            // Small nib triangle at bottom-left
            painter.line_segment([p0, pos2(p0.x + r * 0.45, p0.y)], thin);
            painter.line_segment([p0, pos2(p0.x, p0.y - r * 0.45)], thin);
            // Cap tick near top-right
            painter.line_segment(
                [pos2(p1.x - r * 0.42, p1.y - r * 0.15), pos2(p1.x + r * 0.15, p1.y + r * 0.42)],
                thin,
            );
        }
        Icon::Plus => {
            let d = r * 0.88;
            painter.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], st);
            painter.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], st);
        }
        Icon::Trash => {
            let w = r * 0.8;
            painter.line_segment([pos2(c.x - w * 1.15, c.y - r * 0.65), pos2(c.x + w * 1.15, c.y - r * 0.65)], thin);
            painter.line_segment([pos2(c.x - w * 0.4, c.y - r * 0.95), pos2(c.x + w * 0.4, c.y - r * 0.95)], thin);
            let body = Rect::from_min_max(pos2(c.x - w * 0.85, c.y - r * 0.65), pos2(c.x + w * 0.85, c.y + r * 0.95));
            painter.rect_stroke(body, CornerRadius::same(1), thin, StrokeKind::Inside);
        }
        Icon::ArrowUp => {
            let d = r * 0.85;
            painter.line_segment([pos2(c.x, c.y + d), pos2(c.x, c.y - d)], st);
            painter.add(egui::Shape::line(
                vec![pos2(c.x - d * 0.72, c.y - d * 0.15), pos2(c.x, c.y - d), pos2(c.x + d * 0.72, c.y - d * 0.15)],
                st,
            ));
        }
        Icon::ArrowDown => {
            let d = r * 0.85;
            painter.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], st);
            painter.add(egui::Shape::line(
                vec![pos2(c.x - d * 0.72, c.y + d * 0.15), pos2(c.x, c.y + d), pos2(c.x + d * 0.72, c.y + d * 0.15)],
                st,
            ));
        }
        Icon::Refresh => {
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let ang = -0.3 + (i as f32 / 12.0) * 4.8;
                pts.push(pos2(c.x + r * 0.85 * ang.cos(), c.y + r * 0.85 * ang.sin()));
            }
            painter.add(egui::Shape::line(pts, thin));
            let tip = pos2(c.x + r * 0.85, c.y - r * 0.25);
            painter.line_segment([tip, pos2(tip.x - r * 0.45, tip.y - r * 0.2)], thin);
            painter.line_segment([tip, pos2(tip.x + r * 0.12, tip.y - r * 0.48)], thin);
        }
        Icon::Pause => {
            let h = r * 0.85;
            let x = r * 0.42;
            painter.line_segment([pos2(c.x - x, c.y - h), pos2(c.x - x, c.y + h)], Stroke::new(1.8_f32, color));
            painter.line_segment([pos2(c.x + x, c.y - h), pos2(c.x + x, c.y + h)], Stroke::new(1.8_f32, color));
        }
        Icon::Play => {
            let pts = vec![
                pos2(c.x - r * 0.55, c.y - r * 0.82),
                pos2(c.x + r * 0.85, c.y),
                pos2(c.x - r * 0.55, c.y + r * 0.82),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Clock => {
            painter.circle_stroke(c, r * 0.92, thin);
            painter.line_segment([c, pos2(c.x, c.y - r * 0.55)], thin);
            painter.line_segment([c, pos2(c.x + r * 0.45, c.y + r * 0.2)], thin);
        }
        Icon::Studio => {
            // Crisp broadcast clapperboard / studio monitor
            let frame = Rect::from_min_max(sp(c.x - r, c.y - r * 0.78), sp(c.x + r, c.y + r * 0.82));
            painter.rect_stroke(frame, CornerRadius::same(1), st, StrokeKind::Inside);
            let bar_y = snap(c.y - r * 0.28);
            painter.line_segment([pos2(frame.left(), bar_y), pos2(frame.right(), bar_y)], thin);
            painter.line_segment([sp(c.x - r * 0.36, frame.top()), sp(c.x - r * 0.10, bar_y)], thin);
            painter.line_segment([sp(c.x + r * 0.22, frame.top()), sp(c.x + r * 0.48, bar_y)], thin);
        }
        Icon::Dashboard => {
            // Crisp horizontal control sliders (3 lines with knob ticks)
            for (dy, kx) in [(-r * 0.58, -r * 0.30), (0.0, r * 0.32), (r * 0.58, -r * 0.12)] {
                let y = snap(c.y + dy);
                painter.line_segment([pos2(snap(c.x - r), y), pos2(snap(c.x + r), y)], thin);
                painter.circle_filled(pos2(snap(c.x + kx), y), 2.1, color);
            }
        }
        Icon::Marketplace => {
            // Crisp isometric cube / package
            let top = pos2(c.x, c.y - r * 0.95);
            let lt = pos2(c.x - r * 0.85, c.y - r * 0.45);
            let rt = pos2(c.x + r * 0.85, c.y - r * 0.45);
            let lb = pos2(c.x - r * 0.85, c.y + r * 0.48);
            let rb = pos2(c.x + r * 0.85, c.y + r * 0.48);
            let bot = pos2(c.x, c.y + r * 0.96);
            let mid = pos2(c.x, c.y + r * 0.02);
            painter.add(egui::Shape::line(vec![top, rt, rb, bot, lb, lt, top], thin));
            painter.line_segment([lt, mid], thin);
            painter.line_segment([rt, mid], thin);
            painter.line_segment([mid, bot], thin);
        }
        Icon::Monitor => {
            // Clean widescreen monitor + minimal stand
            let screen = Rect::from_min_max(
                pos2(c.x - r * 0.98, c.y - r * 0.78),
                pos2(c.x + r * 0.98, c.y + r * 0.44),
            );
            painter.rect_stroke(screen, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([pos2(c.x, c.y + r * 0.44), pos2(c.x, c.y + r * 0.82)], thin);
            painter.line_segment([pos2(c.x - r * 0.46, c.y + r * 0.84), pos2(c.x + r * 0.46, c.y + r * 0.84)], st);
        }
        Icon::ChatBubble => {
            // Clean geometric speech bubble
            let pts = vec![
                pos2(c.x - r * 0.88, c.y - r * 0.72),
                pos2(c.x + r * 0.88, c.y - r * 0.72),
                pos2(c.x + r * 0.88, c.y + r * 0.42),
                pos2(c.x - r * 0.12, c.y + r * 0.42),
                pos2(c.x - r * 0.62, c.y + r * 0.88),
                pos2(c.x - r * 0.56, c.y + r * 0.42),
                pos2(c.x - r * 0.88, c.y + r * 0.42),
                pos2(c.x - r * 0.88, c.y - r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::IrlSignal => {
            // Broadcast antenna + symmetrical signal waves
            let tip = pos2(c.x, c.y - r * 0.12);
            painter.circle_filled(tip, (r * 0.24).max(1.6), color);
            painter.line_segment([tip, pos2(c.x, c.y + r * 0.90)], st);
            for (rad, span) in [(r * 0.58, 0.75_f32), (r * 0.98, 0.85_f32)] {
                let mut left = Vec::with_capacity(8);
                let mut right = Vec::with_capacity(8);
                for i in 0..=6 {
                    let t = -span + 2.0 * span * (i as f32 / 6.0);
                    right.push(pos2(tip.x + rad * t.cos(), tip.y + rad * t.sin()));
                    let tl = std::f32::consts::PI + t;
                    left.push(pos2(tip.x + rad * tl.cos(), tip.y + rad * tl.sin()));
                }
                painter.add(egui::Shape::line(left, thin));
                painter.add(egui::Shape::line(right, thin));
            }
        }
        Icon::MobileRemote => {
            // Crisp smartphone silhouette with home bar
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.62, c.y - r * 0.96),
                pos2(c.x + r * 0.62, c.y + r * 0.96),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [pos2(c.x - r * 0.24, c.y + r * 0.66), pos2(c.x + r * 0.24, c.y + r * 0.66)],
                thin,
            );
        }
        Icon::GhostHud => {
            // Stacked layers / HUD overlay icon
            let top = vec![
                pos2(c.x, c.y - r * 0.88),
                pos2(c.x + r * 0.94, c.y - r * 0.34),
                pos2(c.x, c.y + r * 0.16),
                pos2(c.x - r * 0.94, c.y - r * 0.34),
                pos2(c.x, c.y - r * 0.88),
            ];
            let mid = vec![
                pos2(c.x - r * 0.94, c.y + r * 0.16),
                pos2(c.x, c.y + r * 0.66),
                pos2(c.x + r * 0.94, c.y + r * 0.16),
            ];
            painter.add(egui::Shape::line(top, thin));
            painter.add(egui::Shape::line(mid, st));
        }
        Icon::ThemePalette => {
            // Crisp palette circle with swatch dots
            painter.circle_stroke(c, r * 0.90, st);
            painter.circle_filled(pos2(c.x - r * 0.32, c.y - r * 0.28), (r * 0.17).max(1.2), color);
            painter.circle_filled(pos2(c.x + r * 0.26, c.y - r * 0.32), (r * 0.17).max(1.2), color);
            painter.circle_filled(pos2(c.x - r * 0.36, c.y + r * 0.26), (r * 0.17).max(1.2), color);
            painter.circle_filled(pos2(c.x + r * 0.30, c.y + r * 0.26), (r * 0.20).max(1.4), color);
        }
        Icon::SettingsGear => {
            // Crisp 6-tooth gear + center ring
            painter.circle_stroke(c, r * 0.42, thin);
            painter.circle_stroke(c, r * 0.72, thin);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::PI / 3.0;
                painter.line_segment(
                    [
                        pos2(c.x + r * 0.70 * a.cos(), c.y + r * 0.70 * a.sin()),
                        pos2(c.x + r * 1.02 * a.cos(), c.y + r * 1.02 * a.sin()),
                    ],
                    Stroke::new(1.7_f32, color),
                );
            }
        }
        Icon::PanicShield => {
            // Crisp heraldic shield silhouette
            let pts = vec![
                pos2(c.x, c.y - r * 0.94),
                pos2(c.x + r * 0.84, c.y - r * 0.56),
                pos2(c.x + r * 0.76, c.y + r * 0.16),
                pos2(c.x, c.y + r * 0.96),
                pos2(c.x - r * 0.76, c.y + r * 0.16),
                pos2(c.x - r * 0.84, c.y - r * 0.56),
                pos2(c.x, c.y - r * 0.94),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([pos2(c.x, c.y - r * 0.36), pos2(c.x, c.y + r * 0.16)], thin);
            painter.circle_filled(pos2(c.x, c.y + r * 0.44), (r * 0.13).max(1.1), color);
        }
        Icon::SleepMoon => {
            // Clean crescent moon
            let mut outer = Vec::with_capacity(14);
            for i in 0..=12 {
                let a = -0.75 + (i as f32 / 12.0) * 4.35;
                outer.push(pos2(c.x + r * 0.86 * a.cos(), c.y + r * 0.86 * a.sin()));
            }
            let mut inner = Vec::with_capacity(10);
            for i in 0..=8 {
                let a = 3.55 - (i as f32 / 8.0) * 2.55;
                inner.push(pos2(c.x + r * 0.34 + r * 0.64 * a.cos(), c.y - r * 0.22 + r * 0.64 * a.sin()));
            }
            painter.add(egui::Shape::line(outer, st));
            painter.add(egui::Shape::line(inner, thin));
        }
        Icon::RecordDot => {
            painter.circle_filled(c, (r * 0.58).max(3.0), color);
        }
        Icon::Duplicate => {
            let back = Rect::from_min_max(pos2(c.x - r * 0.85, c.y - r * 0.85), pos2(c.x + r * 0.35, c.y + r * 0.35));
            let front = Rect::from_min_max(pos2(c.x - r * 0.30, c.y - r * 0.30), pos2(c.x + r * 0.90, c.y + r * 0.90));
            painter.rect_stroke(back, CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(1), thin, StrokeKind::Inside);
        }
        Icon::AiSparkle => {
            let s = r * 0.95;
            let m = s * 0.28;
            let pts = vec![
                pos2(c.x, c.y - s),
                pos2(c.x + m, c.y - m),
                pos2(c.x + s, c.y),
                pos2(c.x + m, c.y + m),
                pos2(c.x, c.y + s),
                pos2(c.x - m, c.y + m),
                pos2(c.x - s, c.y),
                pos2(c.x - m, c.y - m),
                pos2(c.x, c.y - s),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.circle_filled(pos2(c.x + s * 0.72, c.y - s * 0.72), 1.4, color);
        }
        Icon::Bot => {
            // Crisp terminal / bot shield box with `>_` prompt
            let frame = Rect::from_min_max(sp(c.x - r, c.y - r * 0.82), sp(c.x + r, c.y + r * 0.82));
            painter.rect_stroke(frame, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.add(egui::Shape::line(
                vec![
                    sp(c.x - r * 0.52, c.y - r * 0.32),
                    sp(c.x - r * 0.14, c.y),
                    sp(c.x - r * 0.52, c.y + r * 0.32),
                ],
                st,
            ));
            painter.line_segment(
                [sp(c.x + r * 0.08, c.y + r * 0.30), sp(c.x + r * 0.56, c.y + r * 0.30)],
                st,
            );
        }
        Icon::VirtualCam => {
            // Broadcast video camera body + angled lens cone
            let body = Rect::from_min_max(sp(c.x - r, c.y - r * 0.56), sp(c.x + r * 0.28, c.y + r * 0.56));
            painter.rect_stroke(body, CornerRadius::same(1), st, StrokeKind::Inside);
            let cone = vec![
                sp(c.x + r * 0.32, c.y - r * 0.20),
                sp(c.x + r * 0.96, c.y - r * 0.52),
                sp(c.x + r * 0.96, c.y + r * 0.52),
                sp(c.x + r * 0.32, c.y + r * 0.20),
            ];
            painter.add(egui::Shape::line(cone, st));
        }
        Icon::StudioMode => {
            // Dual split-pane preview / program frame
            let outer = Rect::from_min_max(sp(c.x - r, c.y - r * 0.72), sp(c.x + r, c.y + r * 0.72));
            painter.rect_stroke(outer, CornerRadius::same(1), st, StrokeKind::Inside);
            let mid_x = snap(c.x);
            painter.line_segment([pos2(mid_x, outer.top()), pos2(mid_x, outer.bottom())], st);
        }
        Icon::Filters => {
            // Crisp 3-slider vertical equalizer / filters mark
            for (dx, ky) in [(-r * 0.56, -r * 0.22), (0.0, r * 0.28), (r * 0.56, -r * 0.32)] {
                let x = snap(c.x + dx);
                painter.line_segment([pos2(x, snap(c.y - r * 0.85)), pos2(x, snap(c.y + r * 0.85))], thin);
                painter.line_segment(
                    [pos2(x - 2.0, snap(c.y + ky)), pos2(x + 2.0, snap(c.y + ky))],
                    Stroke::new(2.0_f32, color),
                );
            }
        }
        Icon::Mic => {
            // Studio condenser microphone capsule + U-cradle + stem
            let cap = Rect::from_min_max(sp(c.x - r * 0.36, c.y - r * 0.92), sp(c.x + r * 0.36, c.y + r * 0.12));
            painter.rect_stroke(cap, CornerRadius::same(3), st, StrokeKind::Inside);
            let u = vec![
                sp(c.x - r * 0.66, c.y - r * 0.10),
                sp(c.x - r * 0.66, c.y + r * 0.34),
                sp(c.x - r * 0.28, c.y + r * 0.56),
                sp(c.x + r * 0.28, c.y + r * 0.56),
                sp(c.x + r * 0.66, c.y + r * 0.34),
                sp(c.x + r * 0.66, c.y - r * 0.10),
            ];
            painter.add(egui::Shape::line(u, thin));
            painter.line_segment([sp(c.x, c.y + r * 0.56), sp(c.x, c.y + r * 0.92)], thin);
            painter.line_segment([sp(c.x - r * 0.36, c.y + r * 0.92), sp(c.x + r * 0.36, c.y + r * 0.92)], thin);
        }
        Icon::MicMuted => {
            let dim = color.gamma_multiply(0.65);
            let cap = Rect::from_min_max(sp(c.x - r * 0.36, c.y - r * 0.92), sp(c.x + r * 0.36, c.y + r * 0.12));
            painter.rect_stroke(cap, CornerRadius::same(3), Stroke::new(1.3_f32, dim), StrokeKind::Inside);
            painter.line_segment([sp(c.x, c.y + r * 0.56), sp(c.x, c.y + r * 0.92)], Stroke::new(1.3_f32, dim));
            painter.line_segment([sp(c.x - r * 0.85, c.y + r * 0.85), sp(c.x + r * 0.85, c.y - r * 0.85)], st);
        }
        Icon::Speaker => {
            // Broadcast speaker cone + 2 subtle sound arcs
            let cone = vec![
                sp(c.x - r * 0.85, c.y - r * 0.30),
                sp(c.x - r * 0.42, c.y - r * 0.30),
                sp(c.x + r * 0.08, c.y - r * 0.72),
                sp(c.x + r * 0.08, c.y + r * 0.72),
                sp(c.x - r * 0.42, c.y + r * 0.30),
                sp(c.x - r * 0.85, c.y + r * 0.30),
                sp(c.x - r * 0.85, c.y - r * 0.30),
            ];
            painter.add(egui::Shape::line(cone, st));
            painter.line_segment([sp(c.x + r * 0.42, c.y - r * 0.34), sp(c.x + r * 0.42, c.y + r * 0.34)], thin);
            painter.line_segment([sp(c.x + r * 0.76, c.y - r * 0.58), sp(c.x + r * 0.76, c.y + r * 0.58)], thin);
        }
        Icon::SpeakerMuted => {
            let dim = color.gamma_multiply(0.65);
            let cone = vec![
                sp(c.x - r * 0.85, c.y - r * 0.30),
                sp(c.x - r * 0.42, c.y - r * 0.30),
                sp(c.x + r * 0.08, c.y - r * 0.72),
                sp(c.x + r * 0.08, c.y + r * 0.72),
                sp(c.x - r * 0.42, c.y + r * 0.30),
                sp(c.x - r * 0.85, c.y + r * 0.30),
                sp(c.x - r * 0.85, c.y - r * 0.30),
            ];
            painter.add(egui::Shape::line(cone, Stroke::new(1.3_f32, dim)));
            painter.line_segment([sp(c.x + r * 0.30, c.y - r * 0.34), sp(c.x + r * 0.86, c.y + r * 0.34)], st);
            painter.line_segment([sp(c.x + r * 0.86, c.y - r * 0.34), sp(c.x + r * 0.30, c.y + r * 0.34)], st);
        }
        Icon::Undock => {
            // Crisp Qt-style overlapping windows icon (works cleanly at 10x10px)
            let d = r * 0.85;
            let back = Rect::from_min_max(sp(c.x - d * 0.25, c.y - d), sp(c.x + d, c.y + d * 0.25));
            let front = Rect::from_min_max(sp(c.x - d, c.y - d * 0.25), sp(c.x + d * 0.35, c.y + d));
            let s1 = Stroke::new(1.15_f32, color);
            painter.rect_stroke(back, CornerRadius::same(1), s1, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(1), s1, StrokeKind::Inside);
        }
        Icon::MoreVertical => {
            // Three crisp vertically aligned dots (⋮)
            let rad = (r * 0.22).clamp(1.1, 1.6);
            let dy = r * 0.65;
            painter.circle_filled(pos2(c.x, c.y - dy), rad, color);
            painter.circle_filled(pos2(c.x, c.y), rad, color);
            painter.circle_filled(pos2(c.x, c.y + dy), rad, color);
        }
        Icon::Pointer => {
            // Crisp cursor arrow pointer for Browser source "Interact"
            let pts = vec![
                sp(c.x - r * 0.55, c.y - r * 0.82),
                sp(c.x - r * 0.55, c.y + r * 0.62),
                sp(c.x - r * 0.10, c.y + r * 0.22),
                sp(c.x + r * 0.22, c.y + r * 0.82),
                sp(c.x + r * 0.52, c.y + r * 0.68),
                sp(c.x + r * 0.20, c.y + r * 0.12),
                sp(c.x + r * 0.70, c.y + r * 0.12),
                sp(c.x - r * 0.55, c.y - r * 0.82),
            ];
            painter.add(egui::Shape::line(pts, thin));
        }
        Icon::Trophy => {
            // Crisp symmetrical vector trophy cup + handles + stem + base
            let cup_top = c.y - r * 0.82;
            let cup_mid = c.y + r * 0.08;
            let cup_w = r * 0.56;
            let cup_pts = vec![
                sp(c.x - cup_w, cup_top),
                sp(c.x + cup_w, cup_top),
                sp(c.x + cup_w * 0.78, cup_mid),
                sp(c.x + cup_w * 0.25, cup_mid + r * 0.24),
                sp(c.x - cup_w * 0.25, cup_mid + r * 0.24),
                sp(c.x - cup_w * 0.78, cup_mid),
                sp(c.x - cup_w, cup_top),
            ];
            painter.add(egui::Shape::line(cup_pts, thin));
            // Left & right handles
            let lh = vec![
                sp(c.x - cup_w, cup_top + r * 0.16),
                sp(c.x - cup_w - r * 0.36, cup_top + r * 0.22),
                sp(c.x - cup_w - r * 0.30, cup_mid - r * 0.06),
                sp(c.x - cup_w * 0.78, cup_mid - r * 0.06),
            ];
            let rh = vec![
                sp(c.x + cup_w, cup_top + r * 0.16),
                sp(c.x + cup_w + r * 0.36, cup_top + r * 0.22),
                sp(c.x + cup_w + r * 0.30, cup_mid - r * 0.06),
                sp(c.x + cup_w * 0.78, cup_mid - r * 0.06),
            ];
            painter.add(egui::Shape::line(lh, thin));
            painter.add(egui::Shape::line(rh, thin));
            // Stem & pedestal base
            painter.line_segment(
                [sp(c.x, cup_mid + r * 0.24), sp(c.x, c.y + r * 0.76)],
                thin,
            );
            painter.line_segment(
                [sp(c.x - r * 0.52, c.y + r * 0.78), sp(c.x + r * 0.52, c.y + r * 0.78)],
                st,
            );
        }
        Icon::Headphones => {
            // Crisp over-ear headphones arch + left & right earcups
            let mut arch = Vec::with_capacity(13);
            let ar = r * 0.86;
            for i in 0..=12 {
                let ang = std::f32::consts::PI + (i as f32 / 12.0) * std::f32::consts::PI;
                arch.push(pos2(c.x + ar * ang.cos(), c.y + r * 0.08 + ar * ang.sin()));
            }
            painter.add(egui::Shape::line(arch, thin));
            let l_cup = Rect::from_min_max(
                pos2(c.x - r * 0.98, c.y + r * 0.02),
                pos2(c.x - r * 0.50, c.y + r * 0.82),
            );
            let r_cup = Rect::from_min_max(
                pos2(c.x + r * 0.50, c.y + r * 0.02),
                pos2(c.x + r * 0.98, c.y + r * 0.82),
            );
            painter.rect_filled(l_cup, CornerRadius::same(2), color);
            painter.rect_filled(r_cup, CornerRadius::same(2), color);
        }
        Icon::Bell => {
            // Crisp notification bell dome + flared rim + clapper dot
            let mut dome = Vec::with_capacity(9);
            let br = r * 0.56;
            for i in 0..=8 {
                let ang = std::f32::consts::PI + (i as f32 / 8.0) * std::f32::consts::PI;
                dome.push(pos2(c.x + br * ang.cos(), c.y - r * 0.14 + br * ang.sin()));
            }
            let mut body = vec![pos2(c.x - r * 0.78, c.y + r * 0.48)];
            body.extend(dome);
            body.push(pos2(c.x + r * 0.78, c.y + r * 0.48));
            painter.add(egui::Shape::line(body, thin));
            painter.line_segment(
                [pos2(c.x - r * 0.85, c.y + r * 0.48), pos2(c.x + r * 0.85, c.y + r * 0.48)],
                thin,
            );
            painter.circle_filled(pos2(c.x, c.y + r * 0.76), (r * 0.18).max(1.2), color);
        }
    }
}

/// Borderless flat ghost square vector icon button (One Accent Rule: zero idle box borders,
/// subtle neutral active fill + tiny accent indicator dot when active).
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> Response {
    let p = theme::palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let bg = if active {
        theme::active_neutral_bg(&p)
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active || resp.hovered() {
        p.text_primary
    } else {
        p.text_muted
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if p.is_pixel && (active || resp.hovered()) {
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.5_f32, if active { p.accent } else { p.border }),
            StrokeKind::Inside,
        );
    }
    paint_icon(painter, rect.shrink(3.0), icon, fg);
    if active {
        painter.circle_filled(pos2(rect.right() - 4.0, rect.top() + 4.0), 2.0, p.accent);
    }
    resp.on_hover_text(tooltip)
}

/// Clickable danger/muted icon button (e.g. Delete layer/scene or Close modal).
pub fn icon_button_tinted(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    fg_idle: Color32,
    fg_hover: Color32,
    tooltip: &str,
) -> Response {
    let p = theme::palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, p.ctrl_radius, p.bg_hover);
    }
    let fg = if resp.hovered() { fg_hover } else { fg_idle };
    paint_icon(painter, rect.shrink(3.0), icon, fg);
    resp.on_hover_text(tooltip)
}

/// Borderless flat ghost button with text + trailing vector down-chevron.
pub fn dropdown_button(
    ui: &mut Ui,
    label: &str,
    height: f32,
    active: bool,
    _accent_fill: bool,
) -> Response {
    let p = theme::palette();
    let font = theme::bold_font(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let pad_x = 8.0;
    let chevron_w = 11.0;
    let gap = 4.0;
    let total_w = pad_x + galley.size().x + gap + chevron_w + pad_x - 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, height), Sense::click());

    let bg = if active {
        theme::active_neutral_bg(&p)
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active || resp.hovered() {
        p.text_primary
    } else {
        p.text_muted
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if p.is_pixel && (active || resp.hovered()) {
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.5_f32, p.border), StrokeKind::Inside);
    }

    let text_pos = Pos2::new(rect.left() + pad_x, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);

    let chev_rect = Rect::from_center_size(
        pos2(rect.right() - pad_x - chevron_w * 0.35, rect.center().y + 0.5),
        vec2(chevron_w, chevron_w),
    );
    paint_icon(painter, chev_rect, Icon::ChevronDown, p.text_muted);
    resp
}

/// Borderless flat ghost button with leading vector icon + text label (subtle neutral active fill + dot).
pub fn icon_label_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    height: f32,
    active: bool,
) -> Response {
    let p = theme::palette();
    let font = theme::bold_font(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let pad_x = 8.0;
    let icon_w = 13.0;
    let gap = 5.0;
    let total_w = pad_x + icon_w + gap + galley.size().x + pad_x;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, height), Sense::click());

    let bg = if active {
        theme::active_neutral_bg(&p)
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let icon_col = if active {
        p.accent
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_muted
    };
    let fg = if active || resp.hovered() { p.text_primary } else { p.text_muted };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if p.is_pixel && (active || resp.hovered()) {
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.5_f32, if active { p.accent } else { p.border }), StrokeKind::Inside);
    }

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad_x + icon_w * 0.5, rect.center().y),
        vec2(icon_w, icon_w),
    );
    paint_icon(painter, icon_rect, icon, icon_col);

    let text_pos = Pos2::new(icon_rect.right() + gap, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);
    resp
}
