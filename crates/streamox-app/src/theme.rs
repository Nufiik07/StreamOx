//! Dynamic 6-Theme Engine (Modern, Pixel, Old Classic, Kick, Twitch, Custom).
//! Instant live switching with persisted palette, corner rounding, borders & density.
#![allow(dead_code)]

use egui::{
    pos2, vec2, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::{Arc, OnceLock, RwLock};
use streamox_core::{AppThemePreset, CustomThemeConfig, UiDensity};

// Fallback / semantic constants (Neutral Pro Graphite — Zed / DaVinci Resolve / Blender)
pub const BG_BASE: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x11, 0x11, 0x14);
pub const BG_RAIL: Color32 = Color32::from_rgb(0x0F, 0x0F, 0x12);
pub const BG_FOOTER: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x11);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x18, 0x18, 0x1C);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x22, 0x22, 0x28);
pub const BG_ACTIVE_SUBTLE: Color32 = Color32::from_rgb(0x23, 0x23, 0x2B);
pub const BG_ROW_HOVER: Color32 = Color32::from_rgb(0x19, 0x19, 0x1F);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x23, 0x29);
pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(0x22, 0x22, 0x26);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x32, 0x32, 0x3B);

pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x60, 0xA5, 0xFA);
pub const ACCENT_TINT: Color32 = Color32::from_rgba_premultiplied(8, 18, 36, 32);
pub const ACCENT_TEXT: Color32 = Color32::WHITE;

// Semantic status & platform colors
pub const LIVE_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const EMERALD: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const PURPLE: Color32 = Color32::from_rgb(0x8B, 0x5C, 0xF6);
pub const TWITCH_PURPLE: Color32 = Color32::from_rgb(0x91, 0x46, 0xFF);
pub const KICK_GREEN: Color32 = Color32::from_rgb(0x53, 0xFC, 0x18);
pub const YOUTUBE_RED: Color32 = Color32::from_rgb(0xFF, 0x00, 0x33);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEA, 0xEA, 0xEF);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x98, 0x98, 0xA3);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x69);

pub const CTRL_RADIUS: CornerRadius = CornerRadius::same(4);
pub const CARD_RADIUS: CornerRadius = CornerRadius::same(6);
/// Reserved ONLY for tiny status badges (`LIVE`, `OFFLINE`, `TEST`).
pub const PILL_RADIUS: CornerRadius = CornerRadius::same(255);

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub preset: AppThemePreset,
    pub bg_base: Color32,
    pub bg_elevated: Color32,
    pub bg_surface: Color32,
    pub bg_hover: Color32,
    pub bg_row_hover: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_tint: Color32,
    pub accent_text: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub text_dim: Color32,
    pub ctrl_radius: CornerRadius,
    pub card_radius: CornerRadius,
    pub border_w: f32,
    pub density: UiDensity,
    pub is_pixel: bool,
    pub hard_shadow: bool,
}

static ACTIVE_PALETTE: OnceLock<RwLock<ThemePalette>> = OnceLock::new();

fn palette_cell() -> &'static RwLock<ThemePalette> {
    ACTIVE_PALETTE.get_or_init(|| RwLock::new(build_palette(AppThemePreset::Modern, &CustomThemeConfig::default())))
}

pub fn palette() -> ThemePalette {
    *palette_cell().read().unwrap()
}

pub fn parse_hex(hex: &str, fallback: Color32) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let Ok(v) = u32::from_str_radix(h, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    fallback
}

fn shift_color(c: Color32, delta: i16) -> Color32 {
    let clamp = |v: u8| (v as i16 + delta).clamp(0, 255) as u8;
    Color32::from_rgb(clamp(c.r()), clamp(c.g()), clamp(c.b()))
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn contrast_text(bg: Color32) -> Color32 {
    let lum = (0.2126 * bg.r() as f32 + 0.7152 * bg.g() as f32 + 0.0722 * bg.b() as f32) / 255.0;
    if lum > 0.62 {
        Color32::from_rgb(0x06, 0x11, 0x03)
    } else {
        Color32::WHITE
    }
}

pub fn build_palette(preset: AppThemePreset, custom: &CustomThemeConfig) -> ThemePalette {
    match preset {
        AppThemePreset::Modern => ThemePalette {
            preset,
            bg_base: BG_BASE,
            bg_elevated: BG_ELEVATED,
            bg_surface: BG_SURFACE,
            bg_hover: BG_HOVER,
            bg_row_hover: BG_ROW_HOVER,
            border: BORDER,
            border_hover: BORDER_HOVER,
            accent: ACCENT,
            accent_hover: ACCENT_HOVER,
            accent_tint: Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 32),
            accent_text: Color32::WHITE,
            text_primary: TEXT_PRIMARY,
            text_muted: TEXT_MUTED,
            text_dim: TEXT_DIM,
            ctrl_radius: CornerRadius::same(4),
            card_radius: CornerRadius::same(6),
            border_w: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Pixel => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0D, 0x0F, 0x1A),
            bg_elevated: Color32::from_rgb(0x14, 0x18, 0x29),
            bg_surface: Color32::from_rgb(0x1C, 0x22, 0x3B),
            bg_hover: Color32::from_rgb(0x26, 0x2E, 0x4E),
            bg_row_hover: Color32::from_rgb(0x1E, 0x24, 0x3F),
            border: Color32::from_rgb(0x2A, 0x32, 0x54),
            border_hover: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent_hover: Color32::from_rgb(0x7D, 0xD3, 0xFC),
            accent_tint: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 42),
            accent_text: Color32::from_rgb(0x06, 0x13, 0x1F),
            text_primary: Color32::from_rgb(0xF1, 0xF5, 0xFF),
            text_muted: Color32::from_rgb(0xC8, 0xD3, 0xF5),
            text_dim: Color32::from_rgb(0x88, 0x99, 0xC4),
            ctrl_radius: CornerRadius::ZERO,
            card_radius: CornerRadius::ZERO,
            border_w: 2.0,
            density: UiDensity::Normal,
            is_pixel: true,
            hard_shadow: true,
        },
        AppThemePreset::Old => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x1D, 0x20, 0x26),
            bg_elevated: Color32::from_rgb(0x26, 0x2A, 0x33),
            bg_surface: Color32::from_rgb(0x31, 0x37, 0x44),
            bg_hover: Color32::from_rgb(0x3D, 0x45, 0x55),
            bg_row_hover: Color32::from_rgb(0x34, 0x3A, 0x47),
            border: Color32::from_rgb(0x55, 0x5D, 0x6E),
            border_hover: Color32::from_rgb(0x7B, 0x86, 0x9C),
            accent: Color32::from_rgb(0x3B, 0x82, 0xF6),
            accent_hover: Color32::from_rgb(0x60, 0xA5, 0xFA),
            accent_tint: Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 54),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xF5, 0xF7, 0xFA),
            text_muted: Color32::from_rgb(0xC2, 0xC9, 0xD6),
            text_dim: Color32::from_rgb(0x94, 0x9E, 0xB0),
            ctrl_radius: CornerRadius::same(6),
            card_radius: CornerRadius::same(8),
            border_w: 1.5,
            density: UiDensity::Comfortable,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Kick => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0B, 0x0E, 0x0F),
            bg_elevated: Color32::from_rgb(0x14, 0x17, 0x1A),
            bg_surface: Color32::from_rgb(0x19, 0x1D, 0x21),
            bg_hover: Color32::from_rgb(0x21, 0x27, 0x2D),
            bg_row_hover: Color32::from_rgb(0x1A, 0x1F, 0x24),
            border: Color32::from_rgb(0x24, 0x29, 0x2E),
            border_hover: Color32::from_rgb(0x38, 0x41, 0x49),
            accent: KICK_GREEN,
            accent_hover: Color32::from_rgb(0x78, 0xFD, 0x47),
            accent_tint: Color32::from_rgba_unmultiplied(0x53, 0xFC, 0x18, 36),
            accent_text: Color32::from_rgb(0x07, 0x12, 0x04),
            text_primary: Color32::from_rgb(0xF3, 0xF5, 0xF8),
            text_muted: Color32::from_rgb(0x88, 0x92, 0x9E),
            text_dim: Color32::from_rgb(0x5A, 0x64, 0x70),
            ctrl_radius: CornerRadius::same(6),
            card_radius: CornerRadius::same(8),
            border_w: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Twitch => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0E, 0x0E, 0x10),
            bg_elevated: Color32::from_rgb(0x18, 0x18, 0x1B),
            bg_surface: Color32::from_rgb(0x1F, 0x1F, 0x23),
            bg_hover: Color32::from_rgb(0x2B, 0x2B, 0x32),
            bg_row_hover: Color32::from_rgb(0x21, 0x21, 0x27),
            border: Color32::from_rgb(0x2E, 0x2E, 0x35),
            border_hover: Color32::from_rgb(0x47, 0x47, 0x56),
            accent: TWITCH_PURPLE,
            accent_hover: Color32::from_rgb(0xA9, 0x70, 0xFF),
            accent_tint: Color32::from_rgba_unmultiplied(0x91, 0x46, 0xFF, 44),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xEF, 0xEF, 0xF1),
            text_muted: Color32::from_rgb(0xAD, 0xAD, 0xB8),
            text_dim: Color32::from_rgb(0x75, 0x75, 0x82),
            ctrl_radius: CornerRadius::same(6),
            card_radius: CornerRadius::same(8),
            border_w: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::YouTube => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0F, 0x0F, 0x0F),
            bg_elevated: Color32::from_rgb(0x18, 0x18, 0x18),
            bg_surface: Color32::from_rgb(0x22, 0x22, 0x22),
            bg_hover: Color32::from_rgb(0x2E, 0x2E, 0x30),
            bg_row_hover: Color32::from_rgb(0x20, 0x20, 0x22),
            border: Color32::from_rgb(0x30, 0x30, 0x32),
            border_hover: Color32::from_rgb(0x4A, 0x4A, 0x4F),
            accent: YOUTUBE_RED,
            accent_hover: Color32::from_rgb(0xFF, 0x3B, 0x5C),
            accent_tint: Color32::from_rgba_unmultiplied(0xFF, 0x00, 0x33, 40),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            text_muted: Color32::from_rgb(0xAA, 0xAA, 0xAA),
            text_dim: Color32::from_rgb(0x71, 0x71, 0x71),
            ctrl_radius: CornerRadius::same(6),
            card_radius: CornerRadius::same(8),
            border_w: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Custom => {
            let bg_base = parse_hex(&custom.bg_base, BG_BASE);
            let bg_elevated = parse_hex(&custom.bg_panel, BG_ELEVATED);
            let bg_surface = shift_color(bg_elevated, 10);
            let bg_hover = shift_color(bg_surface, 12);
            let bg_row_hover = shift_color(bg_elevated, 8);
            let border = shift_color(bg_surface, 16);
            let border_hover = shift_color(border, 20);
            let accent = parse_hex(&custom.accent, ACCENT);
            let accent_hover = shift_color(accent, 22);
            let text_primary = parse_hex(&custom.text_primary, TEXT_PRIMARY);
            let text_muted = blend(text_primary, bg_elevated, 0.45);
            let text_dim = blend(text_primary, bg_elevated, 0.65);
            let r = custom.corner_radius.min(12);
            ThemePalette {
                preset,
                bg_base,
                bg_elevated,
                bg_surface,
                bg_hover,
                bg_row_hover,
                border,
                border_hover,
                accent,
                accent_hover,
                accent_tint: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 42),
                accent_text: contrast_text(accent),
                text_primary,
                text_muted,
                text_dim,
                ctrl_radius: CornerRadius::same(r),
                card_radius: CornerRadius::same(r.saturating_add(2).min(12)),
                border_w: custom.border_thickness.clamp(1.0, 2.0),
                density: custom.density,
                is_pixel: false,
                hard_shadow: false,
            }
        }
    }
}

fn bold_family() -> FontFamily {
    if palette().is_pixel {
        FontFamily::Monospace
    } else {
        FontFamily::Name("bold".into())
    }
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

pub fn bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(bold_font(size)).color(color)
}

pub fn section_label(ui: &mut Ui, text: &str) {
    let p = palette();
    if p.is_pixel {
        egui::Frame::new()
            .fill(p.bg_surface)
            .stroke(Stroke::new(2.0_f32, p.border))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, p.accent);
                    ui.label(bold(text.to_uppercase(), 10.5, p.text_primary));
                });
            });
    } else {
        ui.label(bold(text, 10.5, p.text_muted));
    }
}

/// Paints an authentic 2-tone pixel bevel frame (bright top-left highlight, deep bottom-right shadow)
/// around `rect` when `Pixel` theme is active.
pub fn paint_pixel_bevel(painter: &egui::Painter, rect: egui::Rect) {
    let hi = Color32::from_rgb(0x2A, 0x32, 0x54);
    let lo = Color32::from_rgb(0x05, 0x06, 0x0C);
    painter.hline(rect.left()..=rect.right(), rect.top() + 1.0, Stroke::new(2.0_f32, hi));
    painter.vline(rect.left() + 1.0, rect.top()..=rect.bottom(), Stroke::new(2.0_f32, hi));
    painter.hline(rect.left()..=rect.right(), rect.bottom() - 1.0, Stroke::new(2.0_f32, lo));
    painter.vline(rect.right() - 1.0, rect.top()..=rect.bottom(), Stroke::new(2.0_f32, lo));
}

/// Classic OBS / Windows utility titled group box for the `Old (Classic)` 4-column bottom dock.
pub fn classic_box(ui: &mut Ui, title: &str, width: f32, height: f32, body: impl FnOnce(&mut Ui)) {
    let p = palette();
    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(8));
    let resp = frame.show(ui, |ui| {
        ui.set_min_size(vec2((width - 18.0).max(80.0), (height - 18.0).max(60.0)));
        ui.set_max_size(vec2((width - 18.0).max(80.0), (height - 18.0).max(60.0)));
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold(title, 11.0, p.text_primary));
                });
            ui.add_space(6.0);
            body(ui);
        });
    });
    // Subtle classic top-light / bottom-dark bevel
    let r = resp.response.rect;
    ui.painter().hline(r.left()..=r.right(), r.top() + 0.5, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)));
    ui.painter().hline(r.left()..=r.right(), r.bottom() - 0.5, Stroke::new(1.0_f32, Color32::from_black_alpha(110)));
}

/// Loads Segoe UI Variable (fallback Segoe UI) + Cascadia Mono (fallback Consolas) for crisp
/// non-jittering numeric readouts (timers, dB, FPS, kbps, CPU %, X/Y/W/H).
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let regular = std::fs::read(r"C:\Windows\Fonts\SegUIVar.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf").ok());
    let bold_bytes = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf").ok();
    let mono = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\consola.ttf").ok())
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\lucon.ttf").ok());

    if let Some(b) = regular {
        fonts.font_data.insert("segoe_ui".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe_ui".into());
    }
    if let Some(b) = mono {
        fonts.font_data.insert("mono_ui".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono_ui".into());
    }
    let mut bold_list: Vec<String> = Vec::new();
    if let Some(b) = bold_bytes {
        fonts.font_data.insert("segoe_ui_bold".into(), Arc::new(FontData::from_owned(b)));
        bold_list.push("segoe_ui_bold".into());
    }
    bold_list.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("bold".into()), bold_list);
    ctx.set_fonts(fonts);
}

/// Updates the active palette and reapplies all egui visuals/typography/spacing immediately.
pub fn set_active_theme(ctx: &Context, preset: AppThemePreset, custom: &CustomThemeConfig) {
    let p = build_palette(preset, custom);
    *palette_cell().write().unwrap() = p;
    apply_theme(ctx);
}

/// Returns `(body, button, small, heading)` typography scale for a given theme preset.
pub fn theme_font_sizes(preset: AppThemePreset) -> (f32, f32, f32, f32) {
    if preset == AppThemePreset::Old {
        // Classic Easy Mode: generous, unmistakable beginner- & senior-friendly typography
        (15.0, 15.0, 13.0, 18.0)
    } else {
        (13.0, 12.5, 11.0, 17.0)
    }
}

pub fn apply_theme(ctx: &Context) {
    let p = palette();
    let mut style = (*ctx.style()).clone();

    // Switch default text styles to crisp Monospace in Pixel mode, larger Easy Mode sizes in Old
    let fam = if p.is_pixel { FontFamily::Monospace } else { FontFamily::Proportional };
    let (body_sz, btn_sz, small_sz, head_sz) = theme_font_sizes(p.preset);
    style.text_styles.insert(egui::TextStyle::Body, FontId::new(body_sz, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Button, FontId::new(btn_sz, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Small, FontId::new(small_sz, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Heading, FontId::new(head_sz, fam));

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();

    v.panel_fill = p.bg_elevated;
    v.window_fill = p.bg_elevated;
    v.extreme_bg_color = p.bg_surface;
    v.faint_bg_color = p.bg_row_hover;
    v.code_bg_color = p.bg_base;
    v.window_stroke = Stroke::new(p.border_w, p.border);
    v.window_corner_radius = p.card_radius;
    v.menu_corner_radius = p.ctrl_radius;
    v.window_shadow = if p.hard_shadow {
        Shadow { offset: [3, 3], blur: 0, spread: 0, color: Color32::from_black_alpha(230) }
    } else if p.preset == AppThemePreset::Old {
        Shadow::NONE
    } else {
        Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(180) }
    };
    v.popup_shadow = if p.hard_shadow {
        Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(230) }
    } else if p.preset == AppThemePreset::Old {
        Shadow::NONE
    } else {
        Shadow { offset: [0, 8], blur: 20, spread: 0, color: Color32::from_black_alpha(160) }
    };
    v.override_text_color = Some(p.text_primary);
    v.hyperlink_color = p.accent_hover;
    v.selection.bg_fill = p.accent.gamma_multiply(0.32);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent_hover);
    v.text_cursor.stroke = Stroke::new(1.5_f32, p.accent_hover);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bg_elevated;
    w.noninteractive.weak_bg_fill = p.bg_elevated;
    w.noninteractive.bg_stroke = Stroke::new(p.border_w, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_muted);
    w.noninteractive.corner_radius = p.ctrl_radius;

    w.inactive.bg_fill = p.bg_surface;
    w.inactive.weak_bg_fill = p.bg_surface;
    w.inactive.bg_stroke = Stroke::new(p.border_w, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    w.inactive.corner_radius = p.ctrl_radius;

    w.hovered.bg_fill = p.bg_hover;
    w.hovered.weak_bg_fill = p.bg_hover;
    w.hovered.bg_stroke = Stroke::new(p.border_w, p.border_hover);
    w.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    w.hovered.corner_radius = p.ctrl_radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.bg_hover;
    w.active.weak_bg_fill = p.bg_hover;
    w.active.bg_stroke = Stroke::new(p.border_w, p.accent);
    w.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    w.active.corner_radius = p.ctrl_radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.bg_surface;
    w.open.weak_bg_fill = p.bg_surface;
    w.open.bg_stroke = Stroke::new(p.border_w, p.border_hover);
    w.open.corner_radius = p.ctrl_radius;

    let (spacing, pad, iy) = match p.density {
        UiDensity::Compact => (Vec2::new(6.0, 5.0), Vec2::new(8.0, 3.0), 22.0),
        UiDensity::Normal => (Vec2::new(8.0, 8.0), Vec2::new(10.0, 5.0), 26.0),
        UiDensity::Comfortable => (Vec2::new(10.0, 10.0), Vec2::new(12.0, 7.0), 30.0),
    };
    style.spacing.item_spacing = spacing;
    style.spacing.button_padding = pad;
    style.spacing.interact_size.y = iy;
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.floating_allocated_width = 5.0;
    style.spacing.scroll.foreground_color = false;
    ctx.set_style(style);
}

pub fn fmt_uptime(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

/// Surface color for the 44px far-left Activity Rail.
pub fn rail_bg(p: &ThemePalette) -> Color32 {
    if p.preset == AppThemePreset::Modern {
        BG_RAIL
    } else {
        shift_color(p.bg_elevated, -3)
    }
}

/// Surface color for the 24px IDE-style bottom status footer.
pub fn footer_bg(p: &ThemePalette) -> Color32 {
    if p.preset == AppThemePreset::Modern {
        BG_FOOTER
    } else {
        shift_color(p.bg_elevated, -4)
    }
}

/// Hairline structural divider color (1px).
pub fn hairline_border(p: &ThemePalette) -> Color32 {
    if p.preset == AppThemePreset::Modern {
        BORDER_HAIRLINE
    } else {
        p.border
    }
}

/// Subtle neutral active fill for secondary toggles ("One Accent Rule" — no bright blue spam).
pub fn active_neutral_bg(p: &ThemePalette) -> Color32 {
    if p.preset == AppThemePreset::Modern {
        BG_ACTIVE_SUBTLE
    } else {
        p.bg_hover
    }
}

/// Draws a thin 1px vertical hairline divider inside horizontal toolbars.
pub fn toolbar_divider(ui: &mut Ui, height: f32) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(7.0, height), Sense::hover());
    ui.painter().vline(r.center().x, r.top()..=r.bottom(), Stroke::new(1.0_f32, p.border));
}

/// Borderless flat ghost toggle adhering strictly to the "One Accent Rule":
/// - Inactive at rest: transparent fill, zero stroke, secondary text.
/// - Hover: subtle neutral `#222228` `4px` fill, crisp primary text.
/// - Active: subtle neutral `#23232B` fill, crisp primary text, plus a tiny `5px` accent indicator dot.
pub fn ghost_toggle(ui: &mut Ui, text: &str, active: bool) -> Response {
    let p = palette();
    let font = bold_font(if p.is_pixel { 11.5 } else { 12.0 });
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let pad_x = 8.0;
    let dot_space = if active { 11.0 } else { 0.0 };
    let h = if p.is_pixel { 25.0 } else { 24.0 };
    let total_w = pad_x + dot_space + galley.size().x + pad_x;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, h), Sense::click());

    let bg = if active {
        active_neutral_bg(&p)
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active || resp.hovered() { p.text_primary } else { p.text_muted };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if p.is_pixel && (active || resp.hovered()) {
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.5_f32, if active { p.accent } else { p.border }), StrokeKind::Inside);
    }
    let mut x = rect.left() + pad_x;
    if active {
        painter.circle_filled(pos2(x + 2.5, rect.center().y), 2.5, p.accent);
        x += dot_space;
    }
    painter.galley(pos2(x, rect.center().y - galley.size().y * 0.5), galley, fg);
    resp
}

/// Crisp desktop tool button honoring the "One Accent Rule":
/// Secondary active states use a neutral elevated surface + tiny accent dot (no bright blue boxes).
pub fn tool_button(ui: &mut Ui, text: &str, active: bool) -> Response {
    let p = palette();
    if !p.is_pixel && p.preset != AppThemePreset::Old {
        return ghost_toggle(ui, text, active);
    }
    let (fill, stroke, col) = if active {
        (active_neutral_bg(&p), Stroke::new(p.border_w, p.accent), p.text_primary)
    } else {
        (p.bg_surface, Stroke::new(p.border_w, p.border), p.text_primary)
    };
    let resp = ui.add(
        egui::Button::new(RichText::new(text).font(bold_font(if p.is_pixel { 11.5 } else { 12.0 })).color(col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(p.ctrl_radius)
            .min_size(Vec2::new(0.0, if p.is_pixel { 26.0 } else { 25.0 })),
    );
    if p.hard_shadow && active {
        let sr = resp.rect.translate(vec2(2.0, 2.0));
        ui.painter().rect_stroke(sr, CornerRadius::ZERO, Stroke::new(1.5_f32, Color32::from_black_alpha(200)), StrokeKind::Outside);
    }
    resp
}

pub fn pill_button(ui: &mut Ui, text: &str, active: bool) -> Response {
    tool_button(ui, text, active)
}

pub fn ghost_button(ui: &mut Ui, text: &str, active: bool) -> Response {
    let p = palette();
    let (fill, stroke, col) = if active {
        (active_neutral_bg(&p), Stroke::NONE, p.text_primary)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, p.text_muted)
    };
    let resp = ui.add(
        egui::Button::new(RichText::new(text).font(bold_font(if p.is_pixel { 11.5 } else { 12.0 })).color(col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(p.ctrl_radius)
            .min_size(Vec2::new(0.0, if p.is_pixel { 26.0 } else { 24.0 })),
    );
    if p.hard_shadow && active {
        let sr = resp.rect.translate(vec2(2.0, 2.0));
        ui.painter().rect_stroke(sr, CornerRadius::ZERO, Stroke::new(1.5_f32, Color32::from_black_alpha(200)), StrokeKind::Outside);
    }
    resp
}

pub fn icon_pill(ui: &mut Ui, text: &str, tooltip: &str, active: bool) -> Response {
    let p = palette();
    let (fill, stroke, col) = if active {
        (active_neutral_bg(&p), Stroke::NONE, p.text_primary)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, p.text_muted)
    };
    ui.add(
        egui::Button::new(RichText::new(text).font(bold_font(11.5)).color(col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(p.ctrl_radius)
            .min_size(Vec2::new(24.0, 22.0)),
    )
    .on_hover_text(tooltip)
}

pub fn cta_button(ui: &mut Ui, text: &str, fill: Color32, text_color: Color32, min_size: Vec2) -> Response {
    let p = palette();
    // If caller passed default ACCENT, automatically map to active theme's accent & contrast text!
    let (actual_fill, actual_text) = if fill == ACCENT {
        (p.accent, p.accent_text)
    } else {
        (fill, text_color)
    };
    let stroke = if p.is_pixel {
        Stroke::new(2.0_f32, p.accent_hover)
    } else {
        Stroke::NONE
    };
    let resp = ui.add(
        egui::Button::new(RichText::new(text).font(bold_font(12.5)).color(actual_text))
            .fill(actual_fill)
            .stroke(stroke)
            .corner_radius(p.ctrl_radius)
            .min_size(min_size),
    );
    if p.hard_shadow {
        let sr = resp.rect.translate(vec2(3.0, 3.0));
        ui.painter().rect_stroke(sr, CornerRadius::ZERO, Stroke::new(2.0_f32, Color32::from_black_alpha(220)), StrokeKind::Outside);
    }
    resp
}

pub fn status_chip(ui: &mut Ui, dot: Color32, text: &str, text_color: Color32) {
    let p = palette();
    egui::Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.0, dot);
                ui.label(RichText::new(text).font(bold_font(11.0)).color(text_color));
            });
        });
}

pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = palette();
    let desired = vec2(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bg = if *on {
        p.accent
    } else if resp.hovered() {
        p.bg_hover
    } else {
        p.bg_surface
    };
    let border = if *on { p.accent_hover } else { p.border_hover };
    let painter = ui.painter();
    let radius = if p.is_pixel { 0.0 } else { rect.height() * 0.5 };
    let cr = CornerRadius::same(radius.round() as u8);
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(rect, cr, Stroke::new(p.border_w, border), StrokeKind::Inside);
    let knob_r = rect.height() * 0.5 - 3.0;
    let cx = egui::lerp((rect.left() + rect.height() * 0.5)..=(rect.right() - rect.height() * 0.5), how_on);
    if p.is_pixel {
        let kr = egui::Rect::from_center_size(pos2(cx, rect.center().y), vec2(knob_r * 1.8, knob_r * 1.8));
        painter.rect_filled(kr, CornerRadius::ZERO, p.accent_text);
    } else {
        painter.circle_filled(pos2(cx, rect.center().y), knob_r, if *on { p.accent_text } else { Color32::WHITE });
    }
    resp
}

pub fn card_frame() -> egui::Frame {
    let p = palette();
    let mut f = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(egui::Margin::same(14));
    if p.hard_shadow {
        f = f.shadow(Shadow { offset: [3, 3], blur: 0, spread: 0, color: Color32::from_black_alpha(220) });
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_easy_mode_palette_and_font_scaling() {
        let p = build_palette(AppThemePreset::Old, &CustomThemeConfig::default());
        assert_eq!(p.density, UiDensity::Comfortable);
        assert!(p.border_w >= 1.5);
        assert_eq!(p.text_primary, Color32::from_rgb(0xF5, 0xF7, 0xFA));

        let (body, btn, _small, head) = theme_font_sizes(AppThemePreset::Old);
        let (m_body, m_btn, _, _) = theme_font_sizes(AppThemePreset::Modern);
        assert!(body >= 15.0 && body > m_body);
        assert!(btn >= 15.0 && btn > m_btn);
        assert!(head >= 18.0);
    }
}
