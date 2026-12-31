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
}

/// Paints a crisp vector icon centered inside `rect` with stroke color `color`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let r = (rect.width().min(rect.height()) * 0.36).max(3.5);
    let st = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.3_f32, color);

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
    }
}

/// Clickable square/compact vector icon button with crisp hover & active states.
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
        p.accent_tint
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        p.accent
    } else if resp.hovered() {
        p.border_hover
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        p.accent_hover
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_muted
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(rect, p.ctrl_radius, Stroke::new(p.border_w, border), StrokeKind::Inside);
    }
    paint_icon(painter, rect.shrink(2.0), icon, fg);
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
    paint_icon(painter, rect.shrink(2.0), icon, fg);
    resp.on_hover_text(tooltip)
}

/// Clean button with text + trailing vector down-chevron (replaces `HUD □` and `More □`!).
pub fn dropdown_button(
    ui: &mut Ui,
    label: &str,
    height: f32,
    active: bool,
    accent_fill: bool,
) -> Response {
    let p = theme::palette();
    let font = theme::bold_font(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let pad_x = 10.0;
    let chevron_w = 12.0;
    let gap = 5.0;
    let total_w = pad_x + galley.size().x + gap + chevron_w + pad_x - 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, height), Sense::click());

    let (bg, border, fg) = if active && accent_fill {
        (p.accent_tint, p.accent, p.accent_hover)
    } else if active {
        (p.bg_surface, p.accent, p.text_primary)
    } else if resp.hovered() {
        (p.bg_hover, p.border_hover, p.text_primary)
    } else {
        (p.bg_surface, p.border, p.text_primary)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, p.ctrl_radius, bg);
    painter.rect_stroke(rect, p.ctrl_radius, Stroke::new(p.border_w, border), StrokeKind::Inside);

    let text_pos = Pos2::new(rect.left() + pad_x, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);

    let chev_rect = Rect::from_center_size(
        pos2(rect.right() - pad_x - chevron_w * 0.35, rect.center().y + 0.5),
        vec2(chevron_w, chevron_w),
    );
    paint_icon(painter, chev_rect, Icon::ChevronDown, fg);
    resp
}

/// Clean button with leading vector icon + text label (e.g. `Draw`, `Pop-out`, etc.).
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
    let pad_x = 9.0;
    let icon_w = 13.0;
    let gap = 5.0;
    let total_w = pad_x + icon_w + gap + galley.size().x + pad_x;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, height), Sense::click());

    let (bg, border, fg) = if active {
        (p.accent_tint, p.accent, p.accent_hover)
    } else if resp.hovered() {
        (p.bg_hover, p.border_hover, p.text_primary)
    } else {
        (p.bg_surface, p.border, p.text_muted)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, p.ctrl_radius, bg);
    painter.rect_stroke(rect, p.ctrl_radius, Stroke::new(p.border_w, border), StrokeKind::Inside);

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad_x + icon_w * 0.5, rect.center().y),
        vec2(icon_w, icon_w),
    );
    paint_icon(painter, icon_rect, icon, fg);

    let text_pos = Pos2::new(icon_rect.right() + gap, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);
    resp
}
