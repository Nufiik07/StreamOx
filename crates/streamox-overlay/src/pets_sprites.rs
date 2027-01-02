//! Stream Pets 2.0 — Genuine 16×16 Multi-Frame Pixel-Art Sprites, Cel-Shaded Vector Pets,
//! Unlockable Cosmetics & Custom PNG/GIF Sprite Support.

use crate::media::OverlayMediaCache;
use crate::scene::{OverlayPetSpecies, OverlayPetStyle, PetAccessory};
use crate::renderer::StagePetPreview;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetAnimFrame {
    Idle,
    Walk1,
    Walk2,
    HappyJump,
    Eating,
    Sleeping,
    Hungry,
}

/// Returns a crisp 16×16 pixel bitmap for any species + animation state.
/// Legend:
/// `O` = dark outline, `P` = primary body, `D` = dark shade, `L` = light highlight,
/// `S` = belly/secondary, `A` = accent/horns/ears, `E` = eye, `W` = eye shine,
/// `K` = rosy cheek / nose, `F` = snack food, `.` = transparent.
pub fn sprite_16x16(species: OverlayPetSpecies, frame: PetAnimFrame) -> [&'static str; 16] {
    let legs = match frame {
        PetAnimFrame::Walk1 => ("...OOP....POO...", "...OO......OO..."),
        PetAnimFrame::Walk2 => ("....OOP..POO....", "....OO....OO...."),
        PetAnimFrame::HappyJump => ("..OO........OO..", "................"),
        PetAnimFrame::Sleeping => ("..OOOOOOOOOOOO..", "................"),
        _ => ("...OO......OO...", "...AA......AA..."),
    };
    let eyes_row = match frame {
        PetAnimFrame::Sleeping => "..OPPDOPPPODPPO.",
        PetAnimFrame::HappyJump => "..OPPAOPPPOPAPO.",
        PetAnimFrame::Hungry => "..OPPEOPPPODEPO.",
        PetAnimFrame::Eating => "..OPPEOPPPODEPO.",
        _ => "..OPWEOPPPOWEOP.",
    };
    let mouth_row = match frame {
        PetAnimFrame::Eating => "..OPPKPFFPKPPPO.",
        PetAnimFrame::HappyJump => "..OPPKPWWPKPPPO.",
        PetAnimFrame::Hungry => "..OPPPDDDDPPPPO.",
        _ => "..OPPKPPPPKPPPO.",
    };

    match species {
        OverlayPetSpecies::MiniOx => [
            ".OO..........OO.",
            ".OAO........OAO.",
            "..OAO.OOOO.OAO..",
            "..OOOOPPPPOOOO..",
            "..OPLPPPPPPDPO..",
            ".OPPPPPPPPPPPPO.",
            eyes_row,
            mouth_row,
            "..OPPPSSSSPPPO..",
            "..OPSSSSSSSSPO..",
            "..OPPPSSSSPPPO..",
            "..OPPPPPPPPPPO..",
            "...OPPPDDPPPO...",
            "...OOOOOOOOOO...",
            legs.0,
            legs.1,
        ],
        OverlayPetSpecies::CyberCat => [
            "..OO........OO..",
            ".OPOO......OOPO.",
            ".OPAO.OOOO.OAPO.",
            ".OPAAOPPPPOAAOP.",
            ".OPLPPPPPPPPDPO.",
            ".OPPPPPPPPPPPPO.",
            eyes_row,
            mouth_row,
            "..OPAAAAAAAAAPO.",
            "..OPPPSSSSPPPO..",
            ".OAPPPSSSSPPPO..",
            "OAO.OPPPPPPPPO..",
            ".O..OPPPDDPPPO..",
            "....OOOOOOOOOO..",
            legs.0,
            legs.1,
        ],
        OverlayPetSpecies::ArcticFox => [
            ".OOO........OOO.",
            ".OPAO......OAPO.",
            ".OPLAO.OO.OALPO.",
            "..OPLPPPPPPDPO..",
            "..OPPPPPPPPPPO..",
            ".OPPPPPPPPPPPPO.",
            eyes_row,
            mouth_row,
            "..OPPPSSSSPPPO..",
            "..OPSSSSSSSSPO.O",
            "..OPPPSSSSPPPPLO",
            "..OPPPPPPPPPPPSO",
            "...OPPPDDPPPPOO.",
            "...OOOOOOOOOO...",
            legs.0,
            legs.1,
        ],
        OverlayPetSpecies::PixelDragon => [
            "...OO......OO...",
            "..OAO.OOOO.OAO..",
            "..OOOOPPPPOOOO..",
            "..OPLPPPPPPDPO..",
            ".OPPPPPPPPPPPPO.",
            eyes_row,
            mouth_row,
            "OO.OPPSSSSPPO.OO",
            "OAOOPSSSSSSPOOAO",
            "OAA.OPSSSSPO.AAO",
            ".OO.OPPPPPPO.OO.",
            "....OPPPPPPO.OA.",
            "...OPPPDDPPPO.O.",
            "...OOOOOOOOOO...",
            legs.0,
            legs.1,
        ],
        OverlayPetSpecies::SlimeBuddy => [
            "................",
            ".....OOOOOO.....",
            "...OOPPPPPPOO...",
            "..OPLLLPPPPDPO..",
            ".OPLLPPPPPPPDPO.",
            ".OPLPPPPPPPPDPO.",
            eyes_row,
            mouth_row,
            "OPPPPPPPPPPPPPPO",
            "OPPPSSSSSSSSPPPO",
            "OPPPPPPPPPPPPPPO",
            "OPPPDDDDDDDDPPPO",
            if matches!(frame, PetAnimFrame::Walk1 | PetAnimFrame::HappyJump) {
                ".OPPPPPPPPPPPPO."
            } else {
                "OPPPPPPPPPPPPPPO"
            },
            "..OOOOOOOOOOOO..",
            "................",
            "................",
        ],
    }
}

fn species_palette(species: OverlayPetSpecies, theme_accent: Color32) -> (Color32, Color32, Color32, Color32, Color32, Color32) {
    // Returns (outline, primary, dark_shade, light_hi, secondary, accent)
    match species {
        OverlayPetSpecies::MiniOx => (
            Color32::from_rgb(0x0C, 0x10, 0x18),
            Color32::from_rgb(0x30, 0x3C, 0x5A),
            Color32::from_rgb(0x1E, 0x26, 0x3B),
            Color32::from_rgb(0x52, 0x64, 0x8F),
            Color32::from_rgb(0xE2, 0xE8, 0xF5),
            theme_accent,
        ),
        OverlayPetSpecies::CyberCat => (
            Color32::from_rgb(0x0B, 0x0E, 0x16),
            Color32::from_rgb(0x26, 0x2D, 0x42),
            Color32::from_rgb(0x17, 0x1C, 0x2A),
            Color32::from_rgb(0x45, 0x52, 0x73),
            Color32::from_rgb(0xCB, 0xD5, 0xE1),
            Color32::from_rgb(0x38, 0xBD, 0xF8),
        ),
        OverlayPetSpecies::ArcticFox => (
            Color32::from_rgb(0x1C, 0x26, 0x38),
            Color32::from_rgb(0xEC, 0xF3, 0xFA),
            Color32::from_rgb(0xC8, 0xD8, 0xE8),
            Color32::from_rgb(0xFF, 0xFF, 0xFF),
            Color32::from_rgb(0xBA, 0xE6, 0xFD),
            Color32::from_rgb(0x38, 0xBD, 0xF8),
        ),
        OverlayPetSpecies::PixelDragon => (
            Color32::from_rgb(0x06, 0x28, 0x1E),
            Color32::from_rgb(0x10, 0xB9, 0x81),
            Color32::from_rgb(0x05, 0x8A, 0x60),
            Color32::from_rgb(0x5E, 0xEA, 0xB3),
            Color32::from_rgb(0xFE, 0xF0, 0x8A),
            Color32::from_rgb(0xF5, 0x9E, 0x0B),
        ),
        OverlayPetSpecies::SlimeBuddy => (
            Color32::from_rgb(0x08, 0x28, 0x3D),
            Color32::from_rgb(0x38, 0xBD, 0xF8),
            Color32::from_rgb(0x02, 0x84, 0xC7),
            Color32::from_rgb(0xBA, 0xE6, 0xFD),
            Color32::from_rgb(0xE0, 0xF2, 0xFE),
            Color32::from_rgb(0x53, 0xFC, 0x18),
        ),
    }
}

/// Paints an unlockable accessory right onto the pet at `(cx, cy)` with radius `r`.
#[allow(clippy::too_many_arguments)]
fn paint_accessory(
    painter: &Painter,
    cx: f32,
    cy: f32,
    r: f32,
    s: f32,
    op: f32,
    acc: PetAccessory,
    theme_accent: Color32,
    pixel_mode: bool,
) {
    let a = |c: Color32| c.gamma_multiply(op);
    let cr = if pixel_mode { CornerRadius::ZERO } else { CornerRadius::same(3) };
    match acc {
        PetAccessory::None => {}
        PetAccessory::Crown => {
            let gold = a(Color32::from_rgb(0xFB, 0xBF, 0x24));
            let gem = a(Color32::from_rgb(0xEF, 0x44, 0x44));
            let top_y = cy - r * 1.12;
            let base_y = cy - r * 0.72;
            let pts = vec![
                pos2(cx - r * 0.52, base_y),
                pos2(cx - r * 0.56, top_y + r * 0.10),
                pos2(cx - r * 0.22, top_y + r * 0.25),
                pos2(cx, top_y - r * 0.05),
                pos2(cx + r * 0.22, top_y + r * 0.25),
                pos2(cx + r * 0.56, top_y + r * 0.10),
                pos2(cx + r * 0.52, base_y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, gold, Stroke::new((1.2 * s).max(1.0), a(Color32::from_rgb(0x92, 0x40, 0x0E)))));
            painter.circle_filled(pos2(cx, base_y - r * 0.14), (r * 0.10).max(2.0), gem);
        }
        PetAccessory::GamingHeadset => {
            let band = a(Color32::from_rgb(0x1E, 0x20, 0x28));
            let glow = a(theme_accent);
            let mut arc = Vec::with_capacity(11);
            for i in 0..=10 {
                let ang = PI + PI * (i as f32 / 10.0);
                arc.push(pos2(cx + r * 0.96 * ang.cos(), cy - r * 0.12 + r * 0.92 * ang.sin()));
            }
            painter.add(egui::Shape::line(arc, Stroke::new((3.4 * s).max(2.0), band)));
            for side in [-1.0_f32, 1.0_f32] {
                let cup = Rect::from_center_size(pos2(cx + side * r * 0.95, cy - r * 0.06), vec2(r * 0.34, r * 0.62));
                painter.rect_filled(cup, cr, band);
                painter.rect_stroke(cup, cr, Stroke::new((1.4 * s).max(1.0), glow), StrokeKind::Inside);
            }
            // Boom mic
            painter.line_segment(
                [pos2(cx - r * 0.92, cy + r * 0.14), pos2(cx - r * 0.32, cy + r * 0.30)],
                Stroke::new((1.8 * s).max(1.2), band),
            );
            painter.circle_filled(pos2(cx - r * 0.30, cy + r * 0.30), (r * 0.09).max(1.8), glow);
        }
        PetAccessory::Sunglasses => {
            let frame = a(Color32::from_rgb(0x0B, 0x0C, 0x10));
            let lens = a(Color32::from_rgb(0x14, 0x18, 0x24));
            let shine = a(Color32::from_rgba_unmultiplied(255, 255, 255, 130));
            let ey = cy - r * 0.12;
            for side in [-1.0_f32, 1.0_f32] {
                let lr = Rect::from_center_size(pos2(cx + side * r * 0.32, ey), vec2(r * 0.44, r * 0.28));
                painter.rect_filled(lr, cr, lens);
                painter.rect_stroke(lr, cr, Stroke::new((1.6 * s).max(1.0), frame), StrokeKind::Outside);
                painter.line_segment([lr.left_top() + vec2(2.0, 2.0), lr.left_top() + vec2(r * 0.16, 2.0)], Stroke::new(1.2_f32, shine));
            }
            painter.line_segment([pos2(cx - r * 0.10, ey - r * 0.04), pos2(cx + r * 0.10, ey - r * 0.04)], Stroke::new((1.8 * s).max(1.0), frame));
        }
        PetAccessory::WizardHat => {
            let hat = a(Color32::from_rgb(0x4C, 0x1D, 0x95));
            let band = a(Color32::from_rgb(0xFB, 0xBF, 0x24));
            let brim_y = cy - r * 0.72;
            let brim = Rect::from_center_size(pos2(cx, brim_y), vec2(r * 1.65, r * 0.24));
            painter.rect_filled(brim, cr, hat);
            let cone = vec![
                pos2(cx - r * 0.56, brim_y),
                pos2(cx + r * 0.18, brim_y - r * 0.96),
                pos2(cx + r * 0.56, brim_y),
            ];
            painter.add(egui::Shape::convex_polygon(cone, hat, Stroke::new(1.0_f32, a(Color32::from_rgb(0x7C, 0x3A, 0xED)))));
            painter.rect_filled(Rect::from_center_size(pos2(cx, brim_y - r * 0.12), vec2(r * 1.02, r * 0.16)), cr, band);
        }
        PetAccessory::StreamerScarf => {
            let scarf = a(theme_accent);
            let neck_y = cy + r * 0.56;
            let wrap = Rect::from_center_size(pos2(cx, neck_y), vec2(r * 1.24, r * 0.30));
            painter.rect_filled(wrap, cr, scarf);
            let tail = Rect::from_min_size(pos2(cx + r * 0.18, neck_y + r * 0.08), vec2(r * 0.30, r * 0.44));
            painter.rect_filled(tail, cr, scarf.gamma_multiply(0.85));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_pet_v2(
    ctx: &egui::Context,
    painter: &Painter,
    wr: Rect,
    s: f32,
    op: f32,
    species: OverlayPetSpecies,
    style: OverlayPetStyle,
    accessory: PetAccessory,
    custom_image_path: &str,
    show_speech_bubble: bool,
    show_stats_bar: bool,
    pet: &StagePetPreview,
    card_rgb: (u8, u8, u8),
    theme_accent: Color32,
    theme_accent_bright: Color32,
    corner_base: f32,
    pixel_bevel: bool,
    time: f64,
    animate: bool,
    edit_mode: bool,
    chat_count: usize,
    media: &mut OverlayMediaCache,
) {
    let t = if animate { time as f32 } else { 0.0 };
    let rad = CornerRadius::same((corner_base * s).round().clamp(0.0, 255.0) as u8);
    if edit_mode {
        painter.rect_filled(
            wr,
            rad,
            Color32::from_rgba_unmultiplied(card_rgb.0, card_rgb.1, card_rgb.2, (64.0 * op) as u8),
        );
        painter.rect_stroke(
            wr,
            rad,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(theme_accent.r(), theme_accent.g(), theme_accent.b(), 105)),
            StrokeKind::Inside,
        );
    }

    let stats_h = if show_stats_bar { (24.0 * s).max(14.0) } else { 0.0 };
    let floor_y = wr.bottom() - stats_h - 8.0 * s;
    let pet_size = (wr.height() * 0.54).min(wr.width() * 0.48).clamp(28.0, 112.0 * s);

    // Autonomous pacing cycle
    let cycle = (t * 0.22) % 4.0;
    let (norm_x, facing_right, walking) = if pet.sleeping {
        (0.5, true, false)
    } else if cycle < 1.6 {
        let p = cycle / 1.6;
        (0.22 + p * 0.56, true, true)
    } else if cycle < 2.0 {
        (0.78, true, false)
    } else if cycle < 3.6 {
        let p = (cycle - 2.0) / 1.6;
        (0.78 - p * 0.56, false, true)
    } else {
        (0.22, false, false)
    };

    let reaction_active = pet.anim_age_secs < 2.4 && !pet.anim_tag.is_empty();
    let frame_kind = if pet.sleeping {
        PetAnimFrame::Sleeping
    } else if reaction_active && pet.anim_tag == "feed" {
        PetAnimFrame::Eating
    } else if reaction_active && (pet.anim_tag == "play" || pet.anim_tag == "alert" || pet.anim_tag == "pet") {
        PetAnimFrame::HappyJump
    } else if pet.hunger < 25.0 {
        PetAnimFrame::Hungry
    } else if walking && animate {
        if (t * 6.5) as i32 % 2 == 0 {
            PetAnimFrame::Walk1
        } else {
            PetAnimFrame::Walk2
        }
    } else {
        PetAnimFrame::Idle
    };

    let jump_offset = if frame_kind == PetAnimFrame::HappyJump {
        ((pet.anim_age_secs * 9.5).sin().abs()) * (20.0 * s)
    } else if walking && animate {
        ((t * 10.5).sin().abs()) * (5.5 * s)
    } else if animate && !pet.sleeping {
        ((t * 2.6).sin()) * (1.8 * s)
    } else {
        0.0
    };

    // Squash & stretch physics for smooth living bounce
    let (sx, sy) = if frame_kind == PetAnimFrame::HappyJump {
        let b = (pet.anim_age_secs * 9.5).sin().abs();
        (1.0 - b * 0.08, 1.0 + b * 0.10)
    } else if frame_kind == PetAnimFrame::Eating {
        let chomp = (t * 14.0).sin() * 0.06;
        (1.0 + chomp, 1.0 - chomp)
    } else if animate && !pet.sleeping {
        let breathe = (t * 2.6).sin() * 0.03;
        (1.0 + breathe, 1.0 - breathe)
    } else {
        (1.0, 1.0)
    };

    let cx = wr.left() + wr.width() * norm_x;
    let cy = floor_y - pet_size * 0.5 * sy - jump_offset;

    // Ground contact shadow
    let sh_r = pet_size * 0.40 * (1.0 - (jump_offset / (50.0 * s + 1.0)).clamp(0.0, 0.45));
    painter.rect_filled(
        Rect::from_center_size(pos2(cx, floor_y), vec2(sh_r * 2.0, (5.5 * s).max(2.5))),
        CornerRadius::same(99),
        Color32::from_rgba_unmultiplied(0, 0, 0, (118.0 * op) as u8),
    );

    // Custom PNG / Animated GIF pet sprite support!
    if !custom_image_path.trim().is_empty() {
        if let Some((tid, _)) = media.get_or_load(ctx, custom_image_path, time) {
            let sz = vec2(pet_size * sx, pet_size * sy);
            let ir = Rect::from_center_size(pos2(cx, cy), sz);
            let uv = if facing_right {
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
            } else {
                Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0))
            };
            painter.image(tid, ir, uv, Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * op) as u8));
            paint_accessory(painter, cx, cy, pet_size * 0.44, s, op, accessory, theme_accent, false);
        }
    } else {
        let (outline, primary, dark, light, secondary, accent) = species_palette(species, theme_accent);
        let blink = animate && !pet.sleeping && ((t * 0.62).fract() > 0.94);

        match style {
            OverlayPetStyle::PixelArt => {
                let rows = sprite_16x16(species, frame_kind);
                let px_x = ((pet_size * sx) / 16.0).max(1.8);
                let px_y = ((pet_size * sy) / 16.0).max(1.8);
                let origin = pos2(cx - px_x * 8.0, cy - px_y * 8.0);
                for (ry, row) in rows.iter().enumerate() {
                    for (rx, ch) in row.chars().enumerate() {
                        if ch == '.' {
                            continue;
                        }
                        let col_idx = if facing_right { rx } else { 15 - rx };
                        let col = match ch {
                            'O' => outline,
                            'P' => primary,
                            'D' => dark,
                            'L' => light,
                            'S' => secondary,
                            'A' => accent,
                            'E' => if blink || pet.sleeping { dark } else { outline },
                            'W' => if blink || pet.sleeping { dark } else { Color32::WHITE },
                            'K' => Color32::from_rgb(0xFB, 0x71, 0x85),
                            'F' => Color32::from_rgb(0xFB, 0xBF, 0x24),
                            _ => primary,
                        };
                        let pr = Rect::from_min_size(
                            pos2(origin.x + col_idx as f32 * px_x, origin.y + ry as f32 * px_y),
                            vec2(px_x + 0.35, px_y + 0.35),
                        );
                        painter.rect_filled(pr, CornerRadius::ZERO, col.gamma_multiply(op));
                    }
                }
                paint_accessory(painter, cx, cy, pet_size * 0.44, s, op, accessory, theme_accent, true);
            }
            OverlayPetStyle::CuteDrawn => {
                let rx = pet_size * 0.43 * sx;
                let ry = pet_size * 0.41 * sy;
                let r = (rx + ry) * 0.5;
                let dir = if facing_right { 1.0_f32 } else { -1.0_f32 };

                // Species ears / horns / wings / wagging tail
                match species {
                    OverlayPetSpecies::MiniOx => {
                        for side in [-1.0_f32, 1.0_f32] {
                            let pts = vec![
                                pos2(cx + side * r * 0.48, cy - ry * 0.62),
                                pos2(cx + side * r * 0.96, cy - ry * 1.15),
                                pos2(cx + side * r * 0.78, cy - ry * 0.44),
                            ];
                            painter.add(egui::Shape::convex_polygon(pts, accent.gamma_multiply(op), Stroke::new((1.4 * s).max(1.0), outline.gamma_multiply(op))));
                        }
                    }
                    OverlayPetSpecies::CyberCat | OverlayPetSpecies::ArcticFox => {
                        // Fluffy wagging tail behind body
                        let wag = if animate { (t * 7.5).sin() * r * 0.28 } else { 0.0 };
                        let tail_pts = vec![
                            pos2(cx - dir * r * 0.68, cy + ry * 0.26),
                            pos2(cx - dir * r * 1.32, cy - ry * 0.20 + wag),
                            pos2(cx - dir * r * 1.02, cy + ry * 0.44 + wag * 0.5),
                        ];
                        painter.add(egui::Shape::convex_polygon(tail_pts, secondary.gamma_multiply(op), Stroke::new(1.2_f32, outline.gamma_multiply(op))));
                        for side in [-1.0_f32, 1.0_f32] {
                            let outer = vec![
                                pos2(cx + side * r * 0.20, cy - ry * 0.70),
                                pos2(cx + side * r * 0.78, cy - ry * 1.24),
                                pos2(cx + side * r * 0.86, cy - ry * 0.36),
                            ];
                            let inner = vec![
                                pos2(cx + side * r * 0.34, cy - ry * 0.66),
                                pos2(cx + side * r * 0.70, cy - ry * 1.04),
                                pos2(cx + side * r * 0.74, cy - ry * 0.46),
                            ];
                            painter.add(egui::Shape::convex_polygon(outer, primary.gamma_multiply(op), Stroke::new(1.3_f32, outline.gamma_multiply(op))));
                            painter.add(egui::Shape::convex_polygon(inner, accent.gamma_multiply(op), Stroke::NONE));
                        }
                    }
                    OverlayPetSpecies::PixelDragon => {
                        let flap = if animate { (t * 8.5).sin() * r * 0.28 } else { 0.0 };
                        for side in [-1.0_f32, 1.0_f32] {
                            let pts = vec![
                                pos2(cx + side * r * 0.60, cy - ry * 0.10),
                                pos2(cx + side * r * 1.38, cy - ry * 0.58 + flap),
                                pos2(cx + side * r * 1.12, cy + ry * 0.38),
                            ];
                            painter.add(egui::Shape::convex_polygon(pts, accent.gamma_multiply(op), Stroke::new(1.2_f32, outline.gamma_multiply(op))));
                        }
                    }
                    OverlayPetSpecies::SlimeBuddy => {}
                }

                // Multi-layered cel-shaded body (dark lower shade + main fill + glossy top highlight)
                painter.circle_filled(pos2(cx, cy), r, dark.gamma_multiply(op));
                painter.circle_filled(pos2(cx - dir * r * 0.04, cy - r * 0.06), r * 0.92, primary.gamma_multiply(op));
                painter.circle_filled(pos2(cx - r * 0.28, cy - r * 0.36), r * 0.26, light.gamma_multiply(op * 0.65));
                painter.circle_filled(pos2(cx, cy + r * 0.28), r * 0.52, secondary.gamma_multiply(op));
                painter.circle_stroke(pos2(cx, cy), r, Stroke::new((1.8 * s).max(1.2), outline.gamma_multiply(op)));

                // Expressive eyes that glance slightly toward incoming chat messages
                let chat_glance = if chat_count > 0 && animate {
                    ((chat_count % 3) as f32 - 1.0) * r * 0.06
                } else {
                    0.0
                };
                let eye_y = cy - r * 0.12;
                let eye_dx = r * 0.32;
                let shift = dir * r * 0.10 + chat_glance;
                for side in [-1.0_f32, 1.0_f32] {
                    let ex = cx + shift + side * eye_dx;
                    if pet.sleeping || blink {
                        painter.line_segment(
                            [pos2(ex - r * 0.13, eye_y), pos2(ex + r * 0.13, eye_y)],
                            Stroke::new((2.0 * s).max(1.2), outline.gamma_multiply(op)),
                        );
                    } else if frame_kind == PetAnimFrame::HappyJump {
                        let pts = vec![
                            pos2(ex - r * 0.12, eye_y + r * 0.05),
                            pos2(ex, eye_y - r * 0.09),
                            pos2(ex + r * 0.12, eye_y + r * 0.05),
                        ];
                        painter.add(egui::Shape::line(pts, Stroke::new((2.0 * s).max(1.2), outline.gamma_multiply(op))));
                    } else {
                        painter.circle_filled(pos2(ex, eye_y), r * 0.15, outline.gamma_multiply(op));
                        painter.circle_filled(pos2(ex + r * 0.05, eye_y - r * 0.05), r * 0.055, Color32::WHITE.gamma_multiply(op));
                        painter.circle_filled(pos2(ex - r * 0.04, eye_y + r * 0.05), r * 0.025, Color32::WHITE.gamma_multiply(op * 0.7));
                    }
                    // Rosy blush cheek
                    painter.circle_filled(
                        pos2(ex + side * r * 0.11, eye_y + r * 0.24),
                        r * 0.11,
                        Color32::from_rgba_unmultiplied(0xFB, 0x71, 0x85, (145.0 * op) as u8),
                    );
                }
                // Cute mouth (smile / eating / hungry pout)
                let my = eye_y + r * 0.24;
                if frame_kind == PetAnimFrame::Eating {
                    painter.circle_filled(pos2(cx + shift, my), r * 0.10, Color32::from_rgb(0xFB, 0xBF, 0x24));
                } else if frame_kind == PetAnimFrame::Hungry {
                    painter.add(egui::Shape::line(
                        vec![pos2(cx + shift - r * 0.10, my + r * 0.04), pos2(cx + shift, my - r * 0.04), pos2(cx + shift + r * 0.10, my + r * 0.04)],
                        Stroke::new((1.6 * s).max(1.0), outline.gamma_multiply(op)),
                    ));
                } else {
                    painter.add(egui::Shape::line(
                        vec![pos2(cx + shift - r * 0.10, my - r * 0.02), pos2(cx + shift, my + r * 0.06), pos2(cx + shift + r * 0.10, my - r * 0.02)],
                        Stroke::new((1.6 * s).max(1.0), outline.gamma_multiply(op)),
                    ));
                }

                paint_accessory(painter, cx, cy, r, s, op, accessory, theme_accent, false);
            }
        }
    }

    // Sleeping Zzz floating letters
    if pet.sleeping {
        for zi in 0..3 {
            let phase = ((t * 0.7 + zi as f32 * 0.33).fract()) * (30.0 * s);
            let zx = cx + (14.0 + zi as f32 * 9.0) * s;
            let zy = cy - pet_size * 0.50 - phase;
            painter.text(
                pos2(zx, zy),
                Align2::CENTER_CENTER,
                if zi == 2 { "Z" } else { "z" },
                FontId::monospace(((11.0 + zi as f32 * 3.0) * s).max(7.0)),
                Color32::from_rgba_unmultiplied(186, 230, 253, ((1.0 - phase / (32.0 * s)).clamp(0.2, 1.0) * 230.0) as u8),
            );
        }
    }

    // Reaction particles: Feed snack / Pet hearts / Jump sparkles
    if reaction_active {
        let p = (pet.anim_age_secs / 2.4).clamp(0.0, 1.0);
        let pa = ((1.0 - p) * 245.0) as u8;
        if pet.anim_tag == "feed" {
            let sy_drop = (cy - pet_size * 0.95) + p.min(0.6) * (pet_size * 0.9);
            painter.circle_filled(pos2(cx + 12.0 * s, sy_drop), (5.5 * s).max(3.0), Color32::from_rgba_unmultiplied(0xFB, 0xBF, 0x24, pa));
            painter.circle_filled(pos2(cx + 12.0 * s, sy_drop), (2.5 * s).max(1.5), Color32::from_rgba_unmultiplied(0xEF, 0x44, 0x44, pa));
        } else {
            for i in 0..6 {
                let ang = -PI * 0.90 + (i as f32 / 5.0) * PI * 0.80;
                let dist = (pet_size * 0.52) + p * (30.0 * s);
                let px = cx + ang.cos() * dist;
                let py = cy - pet_size * 0.22 + ang.sin() * dist;
                let col = if pet.anim_tag == "pet" {
                    Color32::from_rgba_unmultiplied(0xFB, 0x71, 0x85, pa)
                } else {
                    Color32::from_rgba_unmultiplied(0xFD, 0xE0, 0x47, pa)
                };
                painter.circle_filled(pos2(px, py), (3.8 * s).max(2.0), col);
            }
        }
    }

    // Speech bubble above pet
    if show_speech_bubble {
        let speech_txt = pet.speech.as_deref().or({
            if pet.hunger < 25.0 && !pet.sleeping {
                Some("Feed me!")
            } else {
                None
            }
        });
        if let Some(txt) = speech_txt {
            let fid = FontId::proportional((13.0 * s).max(8.0));
            let bw = (18.0 + txt.len() as f32 * 6.8) * s;
            let bh = (24.0 * s).max(14.0);
            let bx = cx.clamp(wr.left() + bw * 0.5 + 4.0, wr.right() - bw * 0.5 - 4.0);
            let by = (cy - pet_size * 0.68 - bh * 0.5).max(wr.top() + bh * 0.5 + 2.0);
            let br = Rect::from_center_size(pos2(bx, by), vec2(bw, bh));
            painter.rect_filled(br, CornerRadius::same((6.0 * s).round() as u8), Color32::from_rgba_unmultiplied(12, 15, 22, 232));
            painter.rect_stroke(br, CornerRadius::same((6.0 * s).round() as u8), Stroke::new(1.0_f32, theme_accent), StrokeKind::Inside);
            painter.text(br.center(), Align2::CENTER_CENTER, txt, fid, Color32::from_rgb(0xEA, 0xEA, 0xEF));
        }
    }

    // Optional mini stats strip
    if show_stats_bar {
        let bar_r = Rect::from_min_max(
            pos2(wr.left() + 6.0 * s, wr.bottom() - stats_h),
            pos2(wr.right() - 6.0 * s, wr.bottom() - 2.0 * s),
        );
        let br = if pixel_bevel { CornerRadius::ZERO } else { CornerRadius::same((5.0 * s).round() as u8) };
        painter.rect_filled(
            bar_r,
            br,
            Color32::from_rgba_unmultiplied(card_rgb.0, card_rgb.1, card_rgb.2, (215.0 * op) as u8),
        );
        painter.rect_stroke(
            bar_r,
            br,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(theme_accent.r(), theme_accent.g(), theme_accent.b(), 110)),
            StrokeKind::Inside,
        );
        let lbl = format!("{}  Lv.{}", pet.name, pet.level);
        painter.text(
            pos2(bar_r.left() + 8.0 * s, bar_r.center().y),
            Align2::LEFT_CENTER,
            lbl,
            FontId::monospace((11.5 * s).max(7.5)),
            Color32::from_rgb(0xEA, 0xEA, 0xEF),
        );
        let right_stat = format!("H:{:.0}%  M:{:.0}%", pet.hunger, pet.happiness);
        painter.text(
            pos2(bar_r.right() - 8.0 * s, bar_r.center().y),
            Align2::RIGHT_CENTER,
            right_stat,
            FontId::monospace((10.5 * s).max(7.0)),
            theme_accent_bright,
        );
    }
}
