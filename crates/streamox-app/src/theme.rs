//! Dynamic 6-Theme Engine (Modern, Pixel, Old Classic, Kick, Twitch, Custom).
//! Instant live switching with persisted palette, corner rounding, borders & density.
#![allow(dead_code)]

use egui::{
    pos2, vec2, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::{Arc, OnceLock, RwLock};
use streamox_core::{AppThemePreset, BorderContrast, CustomThemeConfig, UiDensity};

// Flagship Neutral Matte Graphite Tokens (DaVinci Resolve / Zed Editor / Linear)
pub const BG_BASE: Color32 = Color32::from_rgb(0x09, 0x09, 0x0B);          // Deepest canvas well
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x11, 0x11, 0x15);      // Side panels (Scenes / Layers / Chat)
pub const BG_RAIL: Color32 = Color32::from_rgb(0x11, 0x11, 0x15);          // Left Activity Rail
pub const BG_BAR: Color32 = Color32::from_rgb(0x16, 0x16, 0x1B);           // Top Bar, 32px Context Bar, 24px Status Bar
pub const BG_FOOTER: Color32 = Color32::from_rgb(0x16, 0x16, 0x1B);        // Bottom 24px Status Bar
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x18, 0x18, 0x1E);       // Inputs & secondary surfaces
pub const BG_HOVER: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x25);         // Hover row fill (borderless)
pub const BG_ACTIVE_SUBTLE: Color32 = Color32::from_rgb(0x25, 0x27, 0x32); // Selected row fill (+ 2px left bar)
pub const BG_ROW_HOVER: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x25);
pub const BORDER: Color32 = Color32::from_rgb(0x22, 0x22, 0x28);           // Crisp 1px flat hairline divider
pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(0x22, 0x22, 0x28);
pub const STAGE_BORDER: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x32);     // Subtle 1px 16:9 stage border
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x32, 0x32, 0x3D);

pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x60, 0xA5, 0xFA);
pub const ACCENT_TINT: Color32 = Color32::from_rgba_premultiplied(8, 18, 36, 32);
pub const ACCENT_TEXT: Color32 = Color32::WHITE;

// Semantic status & platform colors (used sparingly: Go Live CTA, 2px active bar, tiny status dots)
pub const LIVE_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const EMERALD: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const PURPLE: Color32 = Color32::from_rgb(0x8B, 0x5C, 0xF6);
pub const TWITCH_PURPLE: Color32 = Color32::from_rgb(0x91, 0x46, 0xFF);
pub const KICK_GREEN: Color32 = Color32::from_rgb(0x53, 0xFC, 0x18);
pub const YOUTUBE_RED: Color32 = Color32::from_rgb(0xFF, 0x00, 0x33);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF6);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x98);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x6C);

// Exact OBS Studio 32 Yami Dark Theme Tokens (used strictly in Classic / Old Mode)
pub const YAMI_CANVAS: Color32 = Color32::from_rgb(0x12, 0x14, 0x18);
pub const YAMI_DOCK: Color32 = Color32::from_rgb(0x1E, 0x20, 0x28);
pub const YAMI_HEADER: Color32 = Color32::from_rgb(0x24, 0x27, 0x31);
pub const YAMI_BORDER: Color32 = Color32::from_rgb(0x2E, 0x32, 0x3E);
pub const YAMI_CTRL: Color32 = Color32::from_rgb(0x2B, 0x2E, 0x3B);
pub const YAMI_HOVER: Color32 = Color32::from_rgb(0x35, 0x39, 0x49);
pub const YAMI_CTRL_BORDER: Color32 = Color32::from_rgb(0x3A, 0x3F, 0x50);
pub const YAMI_COBALT: Color32 = Color32::from_rgb(0x2A, 0x52, 0xBE);
pub const YAMI_COBALT_HOVER: Color32 = Color32::from_rgb(0x3B, 0x67, 0xDB);

pub const CTRL_RADIUS: CornerRadius = CornerRadius::same(4);
pub const CARD_RADIUS: CornerRadius = CornerRadius::same(4);
/// Reserved ONLY for tiny status badges (`LIVE`, `OFFLINE`, `TEST`).
pub const PILL_RADIUS: CornerRadius = CornerRadius::same(255);

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub preset: AppThemePreset,
    pub bg_base: Color32,
    pub bg_elevated: Color32,
    pub bg_bar: Color32,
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
    pub font_scale: f32,
    pub density: UiDensity,
    pub is_pixel: bool,
    pub hard_shadow: bool,
}

static ACTIVE_PALETTE: OnceLock<RwLock<ThemePalette>> = OnceLock::new();

fn palette_cell() -> &'static RwLock<ThemePalette> {
    ACTIVE_PALETTE.get_or_init(|| RwLock::new(build_palette(AppThemePreset::Old, &CustomThemeConfig::default())))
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
            bg_bar: BG_BAR,
            bg_surface: BG_SURFACE,
            bg_hover: BG_HOVER,
            bg_row_hover: BG_ROW_HOVER,
            border: BORDER,
            border_hover: BORDER_HOVER,
            accent: ACCENT,
            accent_hover: ACCENT_HOVER,
            accent_tint: Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 26),
            accent_text: Color32::WHITE,
            text_primary: TEXT_PRIMARY,
            text_muted: TEXT_MUTED,
            text_dim: TEXT_DIM,
            ctrl_radius: CornerRadius::same(4),
            card_radius: CornerRadius::same(4),
            border_w: 1.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Pixel => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0B, 0x0C, 0x14),
            bg_elevated: Color32::from_rgb(0x11, 0x13, 0x1F),
            bg_bar: Color32::from_rgb(0x18, 0x1B, 0x2C),
            bg_surface: Color32::from_rgb(0x18, 0x1B, 0x2C),
            bg_hover: Color32::from_rgb(0x21, 0x26, 0x3C),
            bg_row_hover: Color32::from_rgb(0x1B, 0x1F, 0x32),
            border: Color32::from_rgb(0x26, 0x2C, 0x46),
            border_hover: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent_hover: Color32::from_rgb(0x7D, 0xD3, 0xFC),
            accent_tint: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 32),
            accent_text: Color32::from_rgb(0x06, 0x13, 0x1F),
            text_primary: Color32::from_rgb(0xF1, 0xF5, 0xFF),
            text_muted: Color32::from_rgb(0xA6, 0xB3, 0xD4),
            text_dim: Color32::from_rgb(0x6D, 0x7A, 0x9E),
            ctrl_radius: CornerRadius::ZERO,
            card_radius: CornerRadius::ZERO,
            border_w: 2.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: true,
            hard_shadow: true,
        },
        // Exact OBS Studio 32 Yami Dark Theme palette
        AppThemePreset::Old => ThemePalette {
            preset,
            bg_base: YAMI_CANVAS,
            bg_elevated: YAMI_DOCK,
            bg_bar: YAMI_HEADER,
            bg_surface: YAMI_CTRL,
            bg_hover: YAMI_HOVER,
            bg_row_hover: YAMI_HOVER,
            border: YAMI_BORDER,
            border_hover: YAMI_CTRL_BORDER,
            accent: YAMI_COBALT,
            accent_hover: YAMI_COBALT_HOVER,
            accent_tint: Color32::from_rgba_unmultiplied(0x2A, 0x52, 0xBE, 48),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xF5, 0xF7, 0xFA),
            text_muted: Color32::from_rgb(0xA6, 0xAC, 0xBE),
            text_dim: Color32::from_rgb(0x74, 0x7B, 0x8F),
            ctrl_radius: CornerRadius::same(4),
            card_radius: CornerRadius::same(4),
            border_w: 1.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        // Authentic Kick.com studio aesthetic (#0B0E0F well, #14171A sidebars/chat, #191B1F cards/inputs, #24272C hairline, #53FC18 accent with #000000 text)
        AppThemePreset::Kick => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0B, 0x0E, 0x0F),
            bg_elevated: Color32::from_rgb(0x14, 0x17, 0x1A),
            bg_bar: Color32::from_rgb(0x14, 0x17, 0x1A),
            bg_surface: Color32::from_rgb(0x19, 0x1B, 0x1F),
            bg_hover: Color32::from_rgb(0x22, 0x25, 0x2B),
            bg_row_hover: Color32::from_rgb(0x1C, 0x1F, 0x24),
            border: Color32::from_rgb(0x24, 0x27, 0x2C),
            border_hover: Color32::from_rgb(0x32, 0x37, 0x3E),
            accent: KICK_GREEN,
            accent_hover: Color32::from_rgb(0x6D, 0xFD, 0x3B),
            accent_tint: Color32::from_rgba_unmultiplied(0x53, 0xFC, 0x18, 24),
            accent_text: Color32::BLACK,
            text_primary: Color32::from_rgb(0xF5, 0xF7, 0xFA),
            text_muted: Color32::from_rgb(0x9C, 0xA3, 0xAF),
            text_dim: Color32::from_rgb(0x6B, 0x72, 0x80),
            ctrl_radius: CornerRadius::same(6),
            card_radius: CornerRadius::same(8),
            border_w: 1.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        // Authentic Twitch.tv studio aesthetic (#0E0E10 bg, #18181B sidebars/chat, #1F1F23 top bar/cards, #2F2F35 border, #9146FF purple)
        AppThemePreset::Twitch => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0E, 0x0E, 0x10),
            bg_elevated: Color32::from_rgb(0x18, 0x18, 0x1B),
            bg_bar: Color32::from_rgb(0x1F, 0x1F, 0x23),
            bg_surface: Color32::from_rgb(0x1F, 0x1F, 0x23),
            bg_hover: Color32::from_rgb(0x2A, 0x2A, 0x30),
            bg_row_hover: Color32::from_rgb(0x23, 0x23, 0x28),
            border: Color32::from_rgb(0x2F, 0x2F, 0x35),
            border_hover: Color32::from_rgb(0x42, 0x42, 0x4B),
            accent: TWITCH_PURPLE,
            accent_hover: Color32::from_rgb(0xBF, 0x94, 0xFF),
            accent_tint: Color32::from_rgba_unmultiplied(0x91, 0x46, 0xFF, 32),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xEF, 0xEF, 0xF1),
            text_muted: Color32::from_rgb(0xAD, 0xAD, 0xB8),
            text_dim: Color32::from_rgb(0x76, 0x76, 0x82),
            ctrl_radius: CornerRadius::same(4),
            card_radius: CornerRadius::same(6),
            border_w: 1.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        // Authentic YouTube Live / Studio aesthetic (#0F0F0F bg, #181818 sidebars, #212121 elevated cards/bars, #303030 hairlines, #FF0000 red, pill buttons)
        AppThemePreset::YouTube => ThemePalette {
            preset,
            bg_base: Color32::from_rgb(0x0F, 0x0F, 0x0F),
            bg_elevated: Color32::from_rgb(0x18, 0x18, 0x18),
            bg_bar: Color32::from_rgb(0x21, 0x21, 0x21),
            bg_surface: Color32::from_rgb(0x21, 0x21, 0x21),
            bg_hover: Color32::from_rgb(0x2C, 0x2C, 0x2C),
            bg_row_hover: Color32::from_rgb(0x24, 0x24, 0x24),
            border: Color32::from_rgb(0x30, 0x30, 0x30),
            border_hover: Color32::from_rgb(0x46, 0x46, 0x46),
            accent: Color32::from_rgb(0xFF, 0x00, 0x00),
            accent_hover: Color32::from_rgb(0xCC, 0x00, 0x00),
            accent_tint: Color32::from_rgba_unmultiplied(0xFF, 0x00, 0x00, 30),
            accent_text: Color32::WHITE,
            text_primary: Color32::from_rgb(0xF1, 0xF1, 0xF1),
            text_muted: Color32::from_rgb(0xAA, 0xAA, 0xAA),
            text_dim: Color32::from_rgb(0x71, 0x71, 0x71),
            ctrl_radius: CornerRadius::same(18),
            card_radius: CornerRadius::same(12),
            border_w: 1.0,
            font_scale: 1.0,
            density: UiDensity::Normal,
            is_pixel: false,
            hard_shadow: false,
        },
        AppThemePreset::Custom => {
            let bg_base = parse_hex(&custom.bg_base, BG_BASE);
            let bg_elevated = parse_hex(&custom.bg_panel, BG_ELEVATED);
            let bg_bar = parse_hex(&custom.bg_bar, shift_color(bg_elevated, 5));
            let bg_surface = shift_color(bg_elevated, 10);
            let bg_hover = shift_color(bg_surface, 12);
            let bg_row_hover = shift_color(bg_elevated, 8);
            let raw_border = parse_hex(&custom.border_color, shift_color(bg_surface, 16));
            let (border, border_hover, border_w) = match custom.border_contrast {
                BorderContrast::Borderless => (Color32::TRANSPARENT, shift_color(raw_border, 10), 0.0),
                BorderContrast::Subtle => (raw_border, shift_color(raw_border, 20), 1.0),
                BorderContrast::Crisp => (shift_color(raw_border, 26), shift_color(raw_border, 44), 1.5),
            };
            let accent = parse_hex(&custom.accent, ACCENT);
            let accent_hover = shift_color(accent, 22);
            let text_primary = parse_hex(&custom.text_primary, TEXT_PRIMARY);
            let text_muted = parse_hex(&custom.text_muted, blend(text_primary, bg_elevated, 0.45));
            let text_dim = blend(text_muted, bg_elevated, 0.35);
            let r = custom.corner_radius.min(10);
            ThemePalette {
                preset,
                bg_base,
                bg_elevated,
                bg_bar,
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
                card_radius: CornerRadius::same(r.saturating_add(2).min(10)),
                border_w,
                font_scale: custom.font_scale.clamp(0.85, 1.25),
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

/// Clean flat matte graphite column for Classic Easy Mode (`Old` theme) — zero double-box clutter.
pub fn classic_box(ui: &mut Ui, title: &str, width: f32, height: f32, body: impl FnOnce(&mut Ui)) {
    let p = palette();
    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(10, 8));
    frame.show(ui, |ui| {
        ui.set_min_size(vec2((width - 22.0).max(80.0), (height - 18.0).max(60.0)));
        ui.set_max_size(vec2((width - 22.0).max(80.0), (height - 18.0).max(60.0)));
        ui.vertical(|ui| {
            ui.label(bold(title.to_uppercase(), 10.5, p.text_muted));
            let y = ui.cursor().top() + 3.0;
            let xr = ui.max_rect().x_range();
            ui.painter().hline(xr.min..=xr.max, y, Stroke::new(1.0_f32, p.border));
            ui.add_space(7.0);
            body(ui);
        });
    });
}

/// Loads lean system fonts (`segoeui.ttf`, `segoeuib.ttf`, `consola.ttf`) with single-fallback chains
/// so ALL 26 European languages (Latin Extended-A/B, Cyrillic `uk/bg/sr`, Greek `el`) render without
/// `□□□` tofu boxes AND without duplicating giant redundant system fonts into egui's font atlas.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let regular = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\SegUIVar.ttf").ok())
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\arial.ttf").ok())
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\tahoma.ttf").ok());
    let bold_bytes = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\arialbd.ttf").ok());
    let mono = std::fs::read(r"C:\Windows\Fonts\consola.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf").ok())
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\lucon.ttf").ok());

    let mut prop_primary: Option<String> = None;
    if let Some(b) = regular {
        fonts.font_data.insert("segoe_ui".into(), Arc::new(FontData::from_owned(b)));
        prop_primary = Some("segoe_ui".into());
        let fam = fonts.families.entry(FontFamily::Proportional).or_default();
        fam.insert(0, "segoe_ui".into());
    }

    if let Some(b) = mono {
        fonts.font_data.insert("mono_ui".into(), Arc::new(FontData::from_owned(b)));
        let mfam = fonts.families.entry(FontFamily::Monospace).or_default();
        mfam.insert(0, "mono_ui".into());
        if let Some(ref p) = prop_primary {
            mfam.push(p.clone());
        }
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
        // OBS 32 Yami Dark crisp desktop scale
        (12.5, 12.0, 11.0, 15.5)
    } else {
        (13.0, 12.5, 11.0, 17.0)
    }
}

pub fn apply_theme(ctx: &Context) {
    let p = palette();
    let mut style = (*ctx.style()).clone();

    // Switch default text styles to crisp Monospace in Pixel mode, scaled smoothly by font_scale (85%..125%)
    let fam = if p.is_pixel { FontFamily::Monospace } else { FontFamily::Proportional };
    let (body_sz, btn_sz, small_sz, head_sz) = theme_font_sizes(p.preset);
    let sc = p.font_scale.clamp(0.85, 1.25);
    style.text_styles.insert(egui::TextStyle::Body, FontId::new(body_sz * sc, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Button, FontId::new(btn_sz * sc, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Small, FontId::new(small_sz * sc, fam.clone()));
    style.text_styles.insert(egui::TextStyle::Heading, FontId::new(head_sz * sc, fam));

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
    style.spacing.slider_rail_height = 4.0;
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
    match p.preset {
        AppThemePreset::Kick | AppThemePreset::Twitch | AppThemePreset::YouTube => p.bg_elevated,
        AppThemePreset::Custom => shift_color(p.bg_elevated, -2),
        _ if p.is_pixel => shift_color(p.bg_elevated, -2),
        _ => BG_RAIL,
    }
}

/// Surface color for the Top Bar, 32px Stage Context Bar, and 24px Status Bar.
pub fn bar_bg(p: &ThemePalette) -> Color32 {
    p.bg_bar
}

/// Surface color for the 24px IDE-style bottom status footer.
pub fn footer_bg(p: &ThemePalette) -> Color32 {
    if p.preset == AppThemePreset::Old {
        YAMI_DOCK
    } else {
        p.bg_bar
    }
}

/// Hairline structural divider color (`1px`).
pub fn hairline_border(p: &ThemePalette) -> Color32 {
    match p.preset {
        AppThemePreset::Old => YAMI_BORDER,
        AppThemePreset::Kick
        | AppThemePreset::Twitch
        | AppThemePreset::YouTube
        | AppThemePreset::Custom => p.border,
        _ if p.is_pixel => p.border,
        _ => BORDER_HAIRLINE,
    }
}

/// Subtle neutral active/selected row fill (paired with 2px left accent bar, no outline).
pub fn active_neutral_bg(p: &ThemePalette) -> Color32 {
    match p.preset {
        AppThemePreset::Kick
        | AppThemePreset::Twitch
        | AppThemePreset::YouTube
        | AppThemePreset::Custom => p.bg_hover,
        _ if p.is_pixel => p.bg_hover,
        _ => BG_ACTIVE_SUBTLE,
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

/// Pro broadcast horizontal fader with crisp 4px rail and 8x14px rectangular thumb
/// (eliminates egui's oversized default empty-circle slider handles).
pub fn slim_fader(ui: &mut Ui, value: &mut f32, min: f32, max: f32, width: f32) -> Response {
    let p = palette();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width.max(48.0), 18.0), Sense::click_and_drag());
    let span = (max - min).max(0.0001);
    let pad_x = 5.0;
    let track_l = rect.left() + pad_x;
    let track_r = (rect.right() - pad_x).max(track_l + 4.0);
    let track_w = track_r - track_l;

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_l) / track_w).clamp(0.0, 1.0);
            let new_val = min + t * span;
            if (new_val - *value).abs() > 0.01 {
                *value = new_val;
                resp.mark_changed();
            }
        }
    }

    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let rail = egui::Rect::from_min_max(pos2(track_l, cy - 2.0), pos2(track_r, cy + 2.0));
    let thumb_x = track_l + t * track_w;
    let fill = egui::Rect::from_min_max(pos2(track_l, cy - 2.0), pos2(thumb_x, cy + 2.0));
    let thumb = egui::Rect::from_center_size(pos2(thumb_x, cy), vec2(8.0, 14.0));

    let painter = ui.painter();
    painter.rect_filled(rail, CornerRadius::same(2), p.bg_surface);
    painter.rect_filled(fill, CornerRadius::same(2), p.accent.gamma_multiply(0.85));
    let thumb_col = if resp.dragged() || resp.hovered() {
        p.text_primary
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xD4)
    };
    painter.rect_filled(thumb, CornerRadius::same(2), thumb_col);
    painter.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(1.0_f32, p.bg_base), StrokeKind::Inside);
    resp
}

/// Normalizes ALL-CAPS locale headings (`SCENES`, `AUDIO MIXER`, `SCÉNY`, `AUDIO MIXÉR`) into
/// clean Title Case (`Scenes`, `Audio Mixer`, `Scény`, `Audio Mixér`) while preserving
/// already-mixed-case titles (`StreamOx Chat`, `Scene Transitions`, `Controls`).
pub fn obs_title_case(s: &str) -> String {
    let has_alpha = s.chars().any(|c| c.is_alphabetic());
    let has_lower = s.chars().any(|c| c.is_lowercase());
    if !has_alpha || has_lower {
        return s.to_string();
    }
    s.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let mut out: String = first.to_uppercase().collect();
                    for ch in chars {
                        out.extend(ch.to_lowercase());
                    }
                    out
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Exact OBS Studio 32 (Yami Dark) Qt dock container:
/// `#1E2028` panel (`4px` radius, `1px` `#2E323E` border) with a crisp `22px` `#242731` title bar,
/// left-aligned `12px` semi-bold title, and tiny `10×10px` right-aligned undock + close vector icons.
/// Returns `(undock_clicked, close_clicked)`.
pub fn obs32_dock_chrome(
    ui: &mut Ui,
    title: &str,
    width: f32,
    height: f32,
    body: impl FnOnce(&mut Ui, f32, f32),
) -> (bool, bool) {
    let p = palette();
    let display_title = obs_title_case(title);
    let header_h = 22.0;
    let mut undock_clicked = false;
    let mut close_clicked = false;
    let muted_icon = Color32::from_rgb(0x8C, 0x91, 0x9E);

    let outer_frame = egui::Frame::new()
        .fill(YAMI_DOCK)
        .stroke(Stroke::new(1.0_f32, YAMI_BORDER))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::ZERO);

    outer_frame.show(ui, |ui| {
        let w = (width - 2.0).max(80.0);
        let h = (height - 2.0).max(52.0);
        ui.set_min_size(vec2(w, h));
        ui.set_max_size(vec2(w, h));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // Crisp 22px #242731 Qt dock title bar
            let hdr_r = ui.allocate_space(vec2(w, header_h)).1;
            ui.painter().rect_filled(
                hdr_r,
                CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 },
                YAMI_HEADER,
            );
            ui.painter().hline(
                hdr_r.left()..=hdr_r.right(),
                hdr_r.bottom() - 0.5,
                Stroke::new(1.0_f32, YAMI_BORDER),
            );

            // Title text on left (truncated safely so it never collides with the 2 tiny right icons)
            let title_rect = egui::Rect::from_min_max(
                pos2(hdr_r.left() + 8.0, hdr_r.top()),
                pos2((hdr_r.right() - 36.0).max(hdr_r.left() + 24.0), hdr_r.bottom()),
            );
            ui.painter().with_clip_rect(title_rect).text(
                pos2(title_rect.left(), hdr_r.center().y),
                egui::Align2::LEFT_CENTER,
                &display_title,
                bold_font(12.0),
                p.text_primary,
            );

            // Tiny 10x10px right-aligned undock & close vector icons (14x14 click hit targets)
            let close_hit = egui::Rect::from_center_size(pos2(hdr_r.right() - 10.0, hdr_r.center().y), vec2(14.0, 14.0));
            let undock_hit = egui::Rect::from_center_size(pos2(hdr_r.right() - 25.0, hdr_r.center().y), vec2(14.0, 14.0));

            let undock_resp = ui.interact(undock_hit, ui.id().with(("obs_dock_undock", title)), Sense::click());
            if undock_resp.hovered() {
                ui.painter().rect_filled(undock_hit, CornerRadius::same(2), YAMI_HOVER);
            }
            crate::icons::paint_icon(
                ui.painter(),
                egui::Rect::from_center_size(undock_hit.center(), vec2(10.0, 10.0)),
                crate::icons::Icon::Undock,
                if undock_resp.hovered() { p.text_primary } else { muted_icon },
            );
            if undock_resp.on_hover_text("Float / Undock").clicked() {
                undock_clicked = true;
            }

            let close_resp = ui.interact(close_hit, ui.id().with(("obs_dock_close", title)), Sense::click());
            if close_resp.hovered() {
                ui.painter().rect_filled(close_hit, CornerRadius::same(2), YAMI_HOVER);
            }
            crate::icons::paint_icon(
                ui.painter(),
                egui::Rect::from_center_size(close_hit.center(), vec2(10.0, 10.0)),
                crate::icons::Icon::CloseX,
                if close_resp.hovered() { p.text_primary } else { muted_icon },
            );
            if close_resp.on_hover_text("Close dock").clicked() {
                close_clicked = true;
            }

            let body_h = (h - header_h).max(20.0);
            ui.allocate_ui_with_layout(vec2(w, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_max_size(vec2(w, body_h));
                body(ui, w, body_h);
            });
        });
    });

    (undock_clicked, close_clicked)
}

/// Authentic OBS 32 Qt-style vertical fader:
/// Thin `#14161C` groove, `#3B6EF6` blue fill below thumb, and crisp light-gray/white `14×8px` thumb.
pub fn vertical_obs_fader(ui: &mut Ui, value: &mut f32, min: f32, max: f32, height: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(16.0, height.max(52.0)), Sense::click_and_drag());
    let span = (max - min).max(0.0001);
    let pad_y = 5.0;
    let track_t = rect.top() + pad_y;
    let track_b = (rect.bottom() - pad_y).max(track_t + 4.0);
    let track_h = track_b - track_t;

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = (1.0 - (pos.y - track_t) / track_h).clamp(0.0, 1.0);
            let new_val = min + t * span;
            if (new_val - *value).abs() > 0.01 {
                *value = new_val;
                resp.mark_changed();
            }
        }
    }

    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let cx = rect.center().x.floor() + 0.5;
    let thumb_y = track_b - t * track_h;
    let groove_col = Color32::from_rgb(0x14, 0x16, 0x1C);
    let fill_blue = Color32::from_rgb(0x3B, 0x6E, 0xF6);
    let rail = egui::Rect::from_min_max(pos2(cx - 1.5, track_t), pos2(cx + 1.5, track_b));
    let fill = egui::Rect::from_min_max(pos2(cx - 1.5, thumb_y), pos2(cx + 1.5, track_b));
    let thumb = egui::Rect::from_center_size(pos2(cx, thumb_y), vec2(14.0, 8.0));

    let painter = ui.painter();
    painter.rect_filled(rail, CornerRadius::same(1), groove_col);
    painter.rect_filled(fill, CornerRadius::same(1), fill_blue);
    let thumb_col = if resp.dragged() || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xE0, 0xEA)
    };
    painter.rect_filled(thumb, CornerRadius::same(2), thumb_col);
    painter.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(1.0_f32, groove_col), StrokeKind::Inside);
    resp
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
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(egui::Margin::same(12));
    if p.hard_shadow {
        f = f.shadow(Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(200) });
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_easy_mode_palette_and_font_scaling() {
        let p = build_palette(AppThemePreset::Old, &CustomThemeConfig::default());
        assert_eq!(p.bg_base, YAMI_CANVAS);
        assert_eq!(p.bg_elevated, YAMI_DOCK);
        assert_eq!(p.accent, YAMI_COBALT);
        assert_eq!(p.text_primary, Color32::from_rgb(0xF5, 0xF7, 0xFA));
        assert_eq!(obs_title_case("SCENES"), "Scenes");
        assert_eq!(obs_title_case("AUDIO MIXER"), "Audio Mixer");
        assert_eq!(obs_title_case("SCÉNY"), "Scény");
        assert_eq!(obs_title_case("StreamOx Chat"), "StreamOx Chat");
    }

    #[test]
    fn authentic_platform_palettes_match_brand_specs() {
        let kick = build_palette(AppThemePreset::Kick, &CustomThemeConfig::default());
        assert_eq!(kick.bg_base, Color32::from_rgb(0x0B, 0x0E, 0x0F));
        assert_eq!(kick.bg_elevated, Color32::from_rgb(0x14, 0x17, 0x1A));
        assert_eq!(kick.bg_surface, Color32::from_rgb(0x19, 0x1B, 0x1F));
        assert_eq!(kick.border, Color32::from_rgb(0x24, 0x27, 0x2C));
        assert_eq!(kick.accent, Color32::from_rgb(0x53, 0xFC, 0x18));
        assert_eq!(kick.accent_text, Color32::BLACK);

        let twitch = build_palette(AppThemePreset::Twitch, &CustomThemeConfig::default());
        assert_eq!(twitch.bg_base, Color32::from_rgb(0x0E, 0x0E, 0x10));
        assert_eq!(twitch.bg_elevated, Color32::from_rgb(0x18, 0x18, 0x1B));
        assert_eq!(twitch.bg_bar, Color32::from_rgb(0x1F, 0x1F, 0x23));
        assert_eq!(twitch.border, Color32::from_rgb(0x2F, 0x2F, 0x35));
        assert_eq!(twitch.accent, Color32::from_rgb(0x91, 0x46, 0xFF));
        assert_eq!(twitch.accent_hover, Color32::from_rgb(0xBF, 0x94, 0xFF));
        assert_eq!(twitch.accent_text, Color32::WHITE);

        let yt = build_palette(AppThemePreset::YouTube, &CustomThemeConfig::default());
        assert_eq!(yt.bg_base, Color32::from_rgb(0x0F, 0x0F, 0x0F));
        assert_eq!(yt.bg_elevated, Color32::from_rgb(0x18, 0x18, 0x18));
        assert_eq!(yt.bg_bar, Color32::from_rgb(0x21, 0x21, 0x21));
        assert_eq!(yt.border, Color32::from_rgb(0x30, 0x30, 0x30));
        assert_eq!(yt.accent, Color32::from_rgb(0xFF, 0x00, 0x00));
        assert_eq!(yt.ctrl_radius, CornerRadius::same(18));
    }
}
