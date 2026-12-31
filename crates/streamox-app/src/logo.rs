//! Minimalist StreamOx vector mark + procedural 64x64 RGBA window icon.

use crate::theme;
use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};
use std::f32::consts::PI;

const CIRCLE_BG: Color32 = Color32::from_rgb(0x08, 0x0A, 0x0E);
const RING_COLOR: Color32 = Color32::from_rgb(0x1E, 0x25, 0x36);
const COBALT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const COBALT_BRIGHT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);

/// Paints the minimalist StreamOx / KickOx / TwitchOx logo using the active theme accent.
/// In `Pixel` theme, renders a crisp 8-bit pixel-art broadcast emblem!
pub fn paint_logo(painter: &Painter, center: Pos2, size: f32) {
    let p = theme::palette();
    let accent = p.accent;
    let accent_hi = p.accent_hover;

    if p.is_pixel {
        let r = Rect::from_center_size(center, vec2(size, size));
        painter.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(0x09, 0x0B, 0x16));
        painter.rect_stroke(r, CornerRadius::ZERO, Stroke::new(2.0_f32, Color32::from_rgb(0x2A, 0x32, 0x54)), StrokeKind::Inside);
        let px = (size / 8.0).max(2.0);
        // Pixel center broadcast square
        let dot = Rect::from_center_size(center, vec2(px * 1.8, px * 1.8));
        painter.rect_filled(dot, CornerRadius::ZERO, accent_hi);
        // Left & right pixel-stepped signal brackets
        for side in [-1.0_f32, 1.0_f32] {
            let bx = center.x + side * px * 2.1;
            let bar = Rect::from_center_size(pos2(bx, center.y), vec2(px * 0.9, px * 3.0));
            painter.rect_filled(bar, CornerRadius::ZERO, accent);
            let top_tip = Rect::from_center_size(pos2(bx - side * px * 0.65, center.y - px * 1.9), vec2(px * 0.85, px * 0.85));
            let bot_tip = Rect::from_center_size(pos2(bx - side * px * 0.65, center.y + px * 1.9), vec2(px * 0.85, px * 0.85));
            painter.rect_filled(top_tip, CornerRadius::ZERO, accent);
            painter.rect_filled(bot_tip, CornerRadius::ZERO, accent);
        }
        return;
    }

    let r = size * 0.5;
    // Deep circle with theme-matched ring
    painter.circle_filled(center, r, CIRCLE_BG);
    painter.circle_stroke(center, r - 0.6, Stroke::new((size * 0.055).max(1.0), p.border_hover));

    // Symmetrical broadcast arcs in active theme accent (Cobalt, Kick Green, Twitch Purple, Custom)
    let arc_r = r * 0.58;
    let arc_stroke = (size * 0.115).max(1.6);
    let half_span = 0.27 * PI;

    for base_angle in [0.0_f32, PI] {
        let steps = 14;
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = base_angle - half_span + t * (2.0 * half_span);
            pts.push(pos2(center.x + arc_r * a.cos(), center.y + arc_r * a.sin()));
        }
        painter.add(egui::Shape::line(pts.clone(), Stroke::new(arc_stroke, accent)));
        let cap_r = arc_stroke * 0.5;
        if let Some(&first) = pts.first() {
            painter.circle_filled(first, cap_r, accent);
        }
        if let Some(&last) = pts.last() {
            painter.circle_filled(last, cap_r, accent);
        }
    }

    // Crisp center broadcast dot
    painter.circle_filled(center, r * 0.21, accent_hi);
}

/// Allocates a `size x size` square in `ui` and paints the StreamOx logo.
pub fn show_logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_logo(ui.painter(), rect.center(), size);
}

/// Distance from point `(x, y)` to a circular arc of radius `arc_r` centered at origin,
/// spanning `[base - half_span, base + half_span]`.
fn dist_to_arc(x: f32, y: f32, arc_r: f32, base: f32, half_span: f32) -> f32 {
    let mut ang = y.atan2(x) - base;
    // Wrap to [-PI, PI]
    while ang > PI {
        ang -= 2.0 * PI;
    }
    while ang < -PI {
        ang += 2.0 * PI;
    }
    let clamped = ang.clamp(-half_span, half_span) + base;
    let cx = arc_r * clamped.cos();
    let cy = arc_r * clamped.sin();
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
}

/// Procedurally rasterizes the exact StreamOx logo into a crisp 64x64 RGBA `egui::IconData`
/// using 4x4 supersampling for clean anti-aliasing in Windows title bars and the taskbar.
pub fn build_window_icon() -> egui::IconData {
    const DIM: usize = 64;
    const SS: usize = 4;
    let mut rgba = vec![0u8; DIM * DIM * 4];

    let arc_r = 0.57_f32;
    let arc_half_w = 0.115_f32;
    let half_span = 0.27_f32 * PI;
    let dot_r = 0.21_f32;
    let ring_inner = 0.89_f32;
    let outer_r = 0.96_f32;

    for py in 0..DIM {
        for px in 0..DIM {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = ((px as f32 + (sx as f32 + 0.5) / SS as f32) / DIM as f32) * 2.0 - 1.0;
                    let fy = ((py as f32 + (sy as f32 + 0.5) / SS as f32) / DIM as f32) * 2.0 - 1.0;
                    let dist = (fx * fx + fy * fy).sqrt();

                    if dist > outer_r {
                        continue;
                    }

                    let (r, g, b) = if dist <= dot_r {
                        (COBALT_BRIGHT.r() as f32, COBALT_BRIGHT.g() as f32, COBALT_BRIGHT.b() as f32)
                    } else if dist_to_arc(fx, fy, arc_r, 0.0, half_span) <= arc_half_w
                        || dist_to_arc(fx, fy, arc_r, PI, half_span) <= arc_half_w
                    {
                        (COBALT.r() as f32, COBALT.g() as f32, COBALT.b() as f32)
                    } else if dist >= ring_inner {
                        (RING_COLOR.r() as f32, RING_COLOR.g() as f32, RING_COLOR.b() as f32)
                    } else {
                        (CIRCLE_BG.r() as f32, CIRCLE_BG.g() as f32, CIRCLE_BG.b() as f32)
                    };

                    acc_r += r;
                    acc_g += g;
                    acc_b += b;
                    acc_a += 255.0;
                }
            }

            let samples = (SS * SS) as f32;
            let idx = (py * DIM + px) * 4;
            if acc_a > 0.0 {
                // Unpremultiply RGB by actual covered subsamples
                let cov = acc_a / 255.0;
                rgba[idx] = (acc_r / cov).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (acc_g / cov).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (acc_b / cov).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (acc_a / samples).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    egui::IconData { rgba, width: DIM as u32, height: DIM as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_64x64_with_cobalt_center_and_transparent_corner() {
        let icon = build_window_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        // Top-left corner outside circle is transparent
        assert_eq!(icon.rgba[3], 0);
        // Center pixel (32, 32) is opaque cobalt-bright
        let c = (32 * 64 + 32) * 4;
        assert_eq!(icon.rgba[c + 3], 255);
        assert!(icon.rgba[c + 2] > 200);
    }
}
