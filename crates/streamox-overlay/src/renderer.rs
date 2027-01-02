//! Broadcast-grade overlay renderer with theme presets, layered glass styling,
//! realistic Alert/Privacy/Goal/Chat previews, and Figma-style Edit Mode handles.

use crate::media::OverlayMediaCache;
use crate::scene::{
    days_since_date_str, ensure_readable_on_dark, fallback_user_color, format_timer_secs,
    parse_hex_color, win_rate_pct, CountdownMode, CounterMode, DrawLayer, DrawStroke,
    DrawStrokeKind, DrawTool, OverlayScene, OverlayTheme, OverlayWidget, PrivacyMaskMode,
    SourceFilterKind, StatusBadgeMode, WebcamShape, WidgetKind, DEFAULT_DRAW_FADE_SECS,
};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, TextureId,
};
use std::f32::consts::PI;
use std::time::Instant;

const COBALT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const COBALT_LIGHT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
const LIVE_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
const YOUTUBE_RED: Color32 = Color32::from_rgb(0xFF, 0x00, 0x33);
const GOLD: Color32 = Color32::from_rgb(0xEA, 0xB3, 0x08);
const GOLD_BRIGHT: Color32 = Color32::from_rgb(0xFD, 0xE0, 0x47);
const EMERALD: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
const KICK_GREEN: Color32 = Color32::from_rgb(0x53, 0xFC, 0x18);
const TWITCH_PURPLE: Color32 = Color32::from_rgb(0x91, 0x46, 0xFF);
const AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
const PURPLE: Color32 = Color32::from_rgb(0x8B, 0x5C, 0xF6);
const STAGE_BG: Color32 = Color32::from_rgb(0x09, 0x09, 0x0B);
const BORDER: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x32);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF6);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x98);

const GRID_SNAP: f32 = 20.0;
const CENTER_SNAP_THRESHOLD: f32 = 14.0;

#[derive(Clone, Copy)]
enum ThemeAmbience {
    None,
    BeamSweep,
    Synthwave,
    SakuraPetals,
    TerminalHacker,
    GoldGlint,
    YouTubeSweep,
}

#[derive(Clone, Copy)]
struct ThemeSpec {
    card_rgb: (u8, u8, u8),
    card_alpha_mul: f32,
    border_rgba: (u8, u8, u8, u8),
    accent: Color32,
    accent_bright: Color32,
    secondary: Color32,
    corner_base: f32,
    shadow_alpha: u8,
    stripe_w: f32,
    no_box: bool,
    pixel_bevel: bool,
    vhs_scanlines: bool,
    kick_invert_badge: bool,
    monospace: bool,
    ambience: ThemeAmbience,
}

fn brighten_col(c: Color32, amt: u8) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(amt),
        c.g().saturating_add(amt),
        c.b().saturating_add(amt),
    )
}

fn theme_spec(t: OverlayTheme, synced_accent: Option<Color32>) -> ThemeSpec {
    let acc = synced_accent.unwrap_or(COBALT);
    let acc_hi = synced_accent.map(|c| brighten_col(c, 26)).unwrap_or(COBALT_LIGHT);
    match t {
        OverlayTheme::ObsidianGlass => ThemeSpec {
            card_rgb: (10, 12, 18),
            card_alpha_mul: 1.0,
            border_rgba: (255, 255, 255, 22),
            accent: acc,
            accent_bright: acc_hi,
            secondary: acc_hi,
            corner_base: 10.0,
            shadow_alpha: 98,
            stripe_w: 2.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::MinimalClean => ThemeSpec {
            card_rgb: (9, 10, 14),
            card_alpha_mul: 0.88,
            border_rgba: (255, 255, 255, 16),
            accent: acc,
            accent_bright: acc_hi,
            secondary: acc_hi,
            corner_base: 6.0,
            shadow_alpha: 64,
            stripe_w: 1.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::None,
        },
        OverlayTheme::EsportsSharp => ThemeSpec {
            card_rgb: (7, 9, 13),
            card_alpha_mul: 1.0,
            border_rgba: (acc.r(), acc.g(), acc.b(), 125),
            accent: acc,
            accent_bright: acc_hi,
            secondary: LIVE_RED,
            corner_base: 2.0,
            shadow_alpha: 135,
            stripe_w: 4.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::CyberCobalt => ThemeSpec {
            card_rgb: (8, 14, 30),
            card_alpha_mul: 1.0,
            border_rgba: (acc_hi.r(), acc_hi.g(), acc_hi.b(), 105),
            accent: acc,
            accent_bright: acc_hi,
            secondary: Color32::from_rgb(0x38, 0xBD, 0xF8),
            corner_base: 10.0,
            shadow_alpha: 120,
            stripe_w: 3.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::KickNeon => ThemeSpec {
            card_rgb: (10, 13, 14),
            card_alpha_mul: 1.0,
            border_rgba: (0x53, 0xFC, 0x18, 115),
            accent: KICK_GREEN,
            accent_bright: Color32::from_rgb(0x80, 0xFD, 0x52),
            secondary: KICK_GREEN,
            corner_base: 6.0,
            shadow_alpha: 115,
            stripe_w: 3.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: true,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::TwitchVapor => ThemeSpec {
            card_rgb: (20, 18, 28),
            card_alpha_mul: 1.0,
            border_rgba: (0x91, 0x46, 0xFF, 120),
            accent: TWITCH_PURPLE,
            accent_bright: Color32::from_rgb(0xC0, 0x84, 0xFC),
            secondary: Color32::from_rgb(0xEC, 0x48, 0x99),
            corner_base: 10.0,
            shadow_alpha: 120,
            stripe_w: 3.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::Pixel8Bit => ThemeSpec {
            card_rgb: (16, 20, 38),
            card_alpha_mul: 1.0,
            border_rgba: (56, 189, 248, 190),
            accent: synced_accent.unwrap_or(Color32::from_rgb(0x38, 0xBD, 0xF8)),
            accent_bright: Color32::from_rgb(0xFB, 0xBF, 0x24),
            secondary: Color32::from_rgb(0x4A, 0xDE, 0x80),
            corner_base: 0.0,
            shadow_alpha: 190,
            stripe_w: 4.0,
            no_box: false,
            pixel_bevel: true,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: true,
            ambience: ThemeAmbience::None,
        },
        OverlayTheme::RetroVhs => ThemeSpec {
            card_rgb: (14, 10, 16),
            card_alpha_mul: 0.96,
            border_rgba: (245, 158, 11, 130),
            accent: AMBER,
            accent_bright: Color32::from_rgb(0xFD, 0xBA, 0x74),
            secondary: LIVE_RED,
            corner_base: 2.0,
            shadow_alpha: 125,
            stripe_w: 3.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: true,
            kick_invert_badge: false,
            monospace: true,
            ambience: ThemeAmbience::None,
        },
        OverlayTheme::FrostMatte => ThemeSpec {
            card_rgb: (28, 35, 48),
            card_alpha_mul: 0.78,
            border_rgba: (255, 255, 255, 80),
            accent: acc_hi,
            accent_bright: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            secondary: Color32::from_rgb(0xBA, 0xE6, 0xFD),
            corner_base: 12.0,
            shadow_alpha: 85,
            stripe_w: 2.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
        OverlayTheme::StealthNoBox => ThemeSpec {
            card_rgb: (6, 7, 10),
            card_alpha_mul: 0.0,
            border_rgba: (255, 255, 255, 0),
            accent: acc,
            accent_bright: acc_hi,
            secondary: acc_hi,
            corner_base: 4.0,
            shadow_alpha: 0,
            stripe_w: 2.0,
            no_box: true,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::None,
        },
        OverlayTheme::YouTubeCrimson => ThemeSpec {
            card_rgb: (15, 15, 16),
            card_alpha_mul: 1.0,
            border_rgba: (0xFF, 0x00, 0x33, 128),
            accent: YOUTUBE_RED,
            accent_bright: Color32::from_rgb(0xFF, 0x52, 0x72),
            secondary: Color32::WHITE,
            corner_base: 8.0,
            shadow_alpha: 130,
            stripe_w: 3.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::YouTubeSweep,
        },
        OverlayTheme::Synthwave84 => ThemeSpec {
            card_rgb: (16, 10, 28),
            card_alpha_mul: 0.96,
            border_rgba: (0xFF, 0x2E, 0x97, 155),
            accent: Color32::from_rgb(0xFF, 0x2E, 0x97),
            accent_bright: Color32::from_rgb(0x00, 0xF0, 0xFF),
            secondary: Color32::from_rgb(0x00, 0xF0, 0xFF),
            corner_base: 6.0,
            shadow_alpha: 135,
            stripe_w: 3.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::Synthwave,
        },
        OverlayTheme::SakuraSoft => ThemeSpec {
            card_rgb: (24, 15, 24),
            card_alpha_mul: 0.90,
            border_rgba: (0xFF, 0x85, 0xB3, 115),
            accent: Color32::from_rgb(0xFF, 0x85, 0xB3),
            accent_bright: Color32::from_rgb(0xFF, 0xC2, 0xDA),
            secondary: Color32::from_rgb(0xFB, 0xCF, 0xE8),
            corner_base: 14.0,
            shadow_alpha: 92,
            stripe_w: 2.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::SakuraPetals,
        },
        OverlayTheme::TerminalHacker => ThemeSpec {
            card_rgb: (5, 9, 6),
            card_alpha_mul: 0.96,
            border_rgba: (0x00, 0xFF, 0x66, 150),
            accent: Color32::from_rgb(0x00, 0xFF, 0x66),
            accent_bright: Color32::from_rgb(0x6E, 0xFF, 0xA8),
            secondary: Color32::from_rgb(0x00, 0xCC, 0x52),
            corner_base: 2.0,
            shadow_alpha: 140,
            stripe_w: 2.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: true,
            ambience: ThemeAmbience::TerminalHacker,
        },
        OverlayTheme::GoldLuxury => ThemeSpec {
            card_rgb: (10, 9, 8),
            card_alpha_mul: 0.97,
            border_rgba: (0xEA, 0xB3, 0x08, 150),
            accent: GOLD,
            accent_bright: GOLD_BRIGHT,
            secondary: Color32::from_rgb(0xFE, 0xF0, 0x8A),
            corner_base: 8.0,
            shadow_alpha: 135,
            stripe_w: 3.0,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::GoldGlint,
        },
        OverlayTheme::ArcticIce => ThemeSpec {
            card_rgb: (8, 17, 26),
            card_alpha_mul: 0.88,
            border_rgba: (0x7D, 0xD3, 0xFC, 130),
            accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
            accent_bright: Color32::from_rgb(0xBA, 0xE6, 0xFD),
            secondary: Color32::from_rgb(0xE0, 0xF2, 0xFE),
            corner_base: 10.0,
            shadow_alpha: 96,
            stripe_w: 2.5,
            no_box: false,
            pixel_bevel: false,
            vhs_scanlines: false,
            kick_invert_badge: false,
            monospace: false,
            ambience: ThemeAmbience::BeamSweep,
        },
    }
}

/// Interactive Live Draw / Telestrator state owned by the app UI.
#[derive(Debug, Clone)]
pub struct DrawEditorState {
    pub enabled: bool,
    pub tool: DrawTool,
    pub color: String,
    pub thickness: f32,
    pub auto_fade: bool,
    pub text_font_size: f32,
    pub text_pill: bool,
    pub active_stroke: Option<DrawStroke>,
    pub pending_text_pos: Option<[f32; 2]>,
    pub pending_text_buf: String,
}

impl Default for DrawEditorState {
    fn default() -> Self {
        Self {
            enabled: false,
            tool: DrawTool::Pen,
            color: "#3B82F6".into(),
            thickness: 4.0,
            auto_fade: false,
            text_font_size: 38.0,
            text_pill: true,
            active_stroke: None,
            pending_text_pos: None,
            pending_text_buf: String::new(),
        }
    }
}

/// Lightweight chat view model (keeps this crate free of tokio).
#[derive(Debug, Clone)]
pub struct OverlayChatMessage {
    pub user: String,
    pub color: Option<String>,
    pub badges: Vec<String>,
    /// Optional short platform badge (`"T"` for Twitch, `"K"` for Kick, `"YT"` for YouTube).
    pub platform: Option<String>,
    pub text: String,
    /// Optional timestamp when received (used by ChatBox `fade_after_secs` timer).
    pub received_at: Option<Instant>,
    /// Optional highlight tint hex color (synced from Chat Highlights when enabled on overlay).
    pub highlight_color: Option<String>,
    /// Optional event badge text (e.g. `+$5.00`, `500 KICKS`, `GIFTED 5 SUBS`).
    pub highlight_badge: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct OverlayEditorState {
    pub edit_mode: bool,
    pub selected_widget_id: Option<String>,
    pub dirty: bool,
    pub snap_to_grid: bool,
    pub guide_center_x: bool,
    pub guide_center_y: bool,
    /// Set when the user is actively dragging/resizing a widget (shows crisp `W × H` badge).
    pub active_transform_id: Option<String>,
}

impl OverlayEditorState {
    pub fn new() -> Self {
        Self { snap_to_grid: true, ..Default::default() }
    }
}

/// Active animated alert toast displayed on the overlay stage (supports tiered donations!).
#[derive(Debug, Clone)]
pub struct StageAlertPreview {
    pub kind_label: String,
    pub headline: String,
    pub detail: String,
    pub accent: Color32,
    pub custom_image_path: String,
    /// Normalized progress `0.0..=1.0` over the toast lifetime.
    pub progress: f32,
    /// When `Some(amount)`, activates tiered donation styling (`Standard`, `Highlight >= 5`, `Epic >= 20`).
    pub donation_amount_eur: Option<f32>,
}

/// Parses a numeric donation amount from detail strings like `"€25.00 — Nice!"`, `"$5.00"`, or `"12.50 EUR"`.
pub fn parse_donation_amount_eur(text: &str) -> Option<f32> {
    let mut started = false;
    let mut buf = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            started = true;
            buf.push(ch);
        } else if (ch == '.' || ch == ',') && started && !buf.contains('.') {
            buf.push('.');
        } else if started {
            break;
        }
    }
    if buf.is_empty() {
        None
    } else {
        buf.parse::<f32>().ok().filter(|v| *v > 0.0)
    }
}

/// Live Giveaway overlay view passed into `StageVisualState`.
#[derive(Debug, Clone, Default)]
pub struct StageGiveawayPreview {
    pub active: bool,
    pub keyword: String,
    pub prize: String,
    pub entrant_count: usize,
    pub winner: Option<String>,
    pub spinning_name: Option<String>,
}

/// Live interactive Stream Pet runtime state passed into `StageVisualState`.
#[derive(Debug, Clone)]
pub struct StagePetPreview {
    pub name: String,
    pub hunger: f32,
    pub happiness: f32,
    pub level: u32,
    pub sleeping: bool,
    /// Optional timed speech bubble text.
    pub speech: Option<String>,
    /// Active reaction animation tag: `"feed"`, `"pet"`, `"play"`, `"alert"`, or empty.
    pub anim_tag: String,
    /// Seconds elapsed since `anim_tag` started (0..3s).
    pub anim_age_secs: f32,
}

impl Default for StagePetPreview {
    fn default() -> Self {
        Self {
            name: "Oxy".into(),
            hunger: 82.0,
            happiness: 86.0,
            level: 1,
            sleeping: false,
            speech: None,
            anim_tag: String::new(),
            anim_age_secs: 99.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageTransitionStyle {
    Cut,
    #[default]
    SmoothFade,
    Slide,
    PixelDissolve,
    GlitchFlash,
    Stinger,
}

#[derive(Debug, Clone)]
pub struct StagePollOption {
    pub label: String,
    pub votes: usize,
}

#[derive(Debug, Clone, Default)]
pub struct StagePollPreview {
    pub active: bool,
    pub completed: bool,
    pub question: String,
    pub options: Vec<StagePollOption>,
    pub remaining_secs: f32,
    pub winner_label: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StageIrlPreview {
    pub connected: bool,
    pub bitrate_kbps: f32,
    pub rtt_ms: f32,
    pub signal_quality: u8,
    pub active_fallback: bool,
    pub location_label: String,
    pub speed_kmh: f32,
}

/// Live IRL Map state with Anti-Dox Home Zone protection & optional cached OSM dark tile.
#[derive(Debug, Clone, Default)]
pub struct StageIrlMapState {
    pub has_fix: bool,
    pub lat: f64,
    pub lon: f64,
    pub speed_kmh: f32,
    pub city: String,
    pub in_home_zone: bool,
    pub map_hidden: bool,
    pub coarse_zoom: bool,
    pub trail: Vec<(f64, f64)>,
    pub tile_texture: Option<TextureId>,
}

/// Live Heart Rate Monitor ("Tep") state passed into `StageVisualState`.
#[derive(Debug, Clone, Default)]
pub struct StageHeartRateState {
    pub bpm: u16,
    pub connected: bool,
    pub source: String,
    pub history: Vec<u16>,
}

/// Live on-stream Instant Replay playback state rendered inside `ReplayWidget`.
#[derive(Debug, Clone, Default)]
pub struct StageReplayPreview {
    pub active: bool,
    pub texture: Option<TextureId>,
    pub speed: f32,
    pub progress: f32,
    pub fade_alpha: f32,
}

#[derive(Debug, Clone)]
pub struct StageRaceRacer {
    pub user: String,
    pub color_hex: String,
    pub progress: f32,
    pub rank: Option<usize>,
}

/// Live Cross-Platform Chat Mini-Game snapshot rendered inside `MiniGameWidget`.
#[derive(Debug, Clone, Default)]
pub struct StageMiniGamePreview {
    /// `"none"`, `"race"`, `"trivia"`, `"boss"`
    pub mode: String,
    pub remaining_secs: f32,
    pub headline: String,
    pub subtext: String,
    // Chat Race
    pub racers: Vec<StageRaceRacer>,
    pub podium: Vec<String>,
    // Live Trivia
    pub trivia_choices: [String; 4],
    pub trivia_reveal_idx: Option<usize>,
    pub trivia_answer_count: usize,
    // Chat Boss Fight
    pub boss_name: String,
    pub boss_hp: i32,
    pub boss_max_hp: i32,
    pub boss_hit_flash: f32,
    pub boss_victory: Option<bool>,
}

/// Live broadcast & transient overlay state passed to the renderer.
#[derive(Debug, Clone, Default)]
pub struct StageVisualState {
    pub theme: OverlayTheme,
    pub animations_enabled: bool,
    pub is_live: bool,
    pub is_test_mode: bool,
    pub uptime_secs: u64,
    pub fps: f32,
    pub viewer_count: u32,
    pub brb_active: bool,
    pub privacy_masks_active: bool,
    pub panic_blur_active: bool,
    pub active_alert: Option<StageAlertPreview>,
    pub giveaway: StageGiveawayPreview,
    pub pet: StagePetPreview,
    pub poll: StagePollPreview,
    pub irl: StageIrlPreview,
    pub irl_map: StageIrlMapState,
    pub heart_rate: StageHeartRateState,
    /// Resolved custom bot display name (`<Name>Ox`) used in ChatBox placeholder preview.
    pub bot_display_name: String,
    /// Seconds since last counter increment/decrement (triggers subtle pop animation).
    pub counter_pulse_age: f32,
    pub preview_texture: Option<TextureId>,
    pub webcam_texture: Option<TextureId>,
    pub phone_cam_texture: Option<TextureId>,
    pub phone_cam_connected: bool,
    pub irl_texture: Option<TextureId>,
    pub video_texture: Option<TextureId>,
    pub guest_texture: Option<TextureId>,
    pub show_chat_highlights: bool,
    pub global_panic_active: bool,
    pub anim_preview_widget_id: Option<String>,
    pub anim_preview_age_secs: f32,
    pub transition_fade: f32,
    pub transition_style: StageTransitionStyle,
    pub pixel_stage_accent: bool,
    /// Optional subtle stage scanlines in Pixel theme (OFF by default for crisp unobstructed stage).
    pub pixel_stage_scanlines: bool,
    pub synced_accent: Option<Color32>,
    pub emote_textures: std::collections::HashMap<String, TextureId>,
    /// Optional snapshot of scenes so `NestedScene` layers render cleanly with recursion depth guard.
    pub nested_scenes: Vec<OverlayScene>,
    /// Live chat count used by Pets 2.0 to glance subtly toward incoming chat messages.
    pub chat_count: usize,
    /// Real-time normalized WASAPI audio levels (`0.0..=1.0`) for Audio-Reactive Webcam Border & Equalizer.
    pub mic_level_norm: f32,
    pub desktop_level_norm: f32,
    /// Live On-Stream Instant Replay state (`ReplayWidget`).
    pub replay: StageReplayPreview,
    /// Live Cross-Platform Chat Mini-Game state (`MiniGameWidget`).
    pub minigame: StageMiniGamePreview,
    /// When `true` (OBS 32 Classic Yami mode), selected sources use OBS red (`#EF4444`) bounding box & handles.
    pub obs_red_handles: bool,
}

fn scale_of(scene: &OverlayScene, rect: Rect) -> f32 {
    rect.width() / scene.canvas_width.max(1.0)
}

fn widget_rect(w: &OverlayWidget, rect: Rect, s: f32) -> Rect {
    Rect::from_min_size(rect.min + vec2(w.x * s, w.y * s), vec2(w.width * s, w.height * s))
}

fn radius(v: f32) -> CornerRadius {
    CornerRadius::same(v.round().clamp(0.0, 255.0) as u8)
}

fn fmt_uptime(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

fn placeholder_messages(bot_name: &str) -> Vec<OverlayChatMessage> {
    let bn = if bot_name.trim().is_empty() { "StreamOx" } else { bot_name.trim() };
    vec![
        OverlayChatMessage {
            user: bn.into(),
            color: Some("#3B82F6".into()),
            badges: vec!["MOD".into()],
            platform: Some("T".into()),
            text: "Welcome to the broadcast — zero Chromium, pure Rust!".into(),
            received_at: None,
            highlight_color: None,
            highlight_badge: None,
        },
        OverlayChatMessage {
            user: "NightOwl".into(),
            color: Some("#A855F7".into()),
            badges: vec!["VIP".into()],
            platform: Some("K".into()),
            text: "1080p60 looking razor sharp today".into(),
            received_at: None,
            highlight_color: None,
            highlight_badge: None,
        },
        OverlayChatMessage {
            user: "PixelDrift".into(),
            color: Some("#10B981".into()),
            badges: vec!["SUB".into()],
            platform: Some("YT".into()),
            text: "Let's gooo! Queue it up".into(),
            received_at: None,
            highlight_color: None,
            highlight_badge: None,
        },
    ]
}

fn role_badge_color(tag: &str) -> Color32 {
    match tag {
        "HOST" => LIVE_RED,
        "MOD" => EMERALD,
        "VIP" => PURPLE,
        _ => COBALT,
    }
}

/// Paints a broadcast widget surface honoring all 16 overlay themes + optional 60 FPS GPU ambience.
fn paint_glass_card_animated(
    painter: &Painter,
    r: Rect,
    s: f32,
    alpha: f32,
    spec: ThemeSpec,
    time: f64,
    animate: bool,
) {
    if spec.no_box {
        return;
    }
    let rad = radius(spec.corner_base * s);
    let a = (alpha * spec.card_alpha_mul).clamp(0.0, 1.0);
    let t = time as f32;
    if spec.pixel_bevel {
        // Hard 8-bit offset drop shadow + flat fill + 2-tone pixel bevel
        let off = (3.0 * s).max(2.0);
        painter.rect_filled(r.translate(vec2(off, off)), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(4, 5, 10, (215.0 * a) as u8));
        painter.rect_filled(
            r,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, (245.0 * a) as u8),
        );
        let bw = (2.0 * s).max(1.5);
        painter.hline(r.left()..=r.right(), r.top() + bw * 0.5, Stroke::new(bw, Color32::from_rgba_unmultiplied(80, 110, 175, (200.0 * a) as u8)));
        painter.vline(r.left() + bw * 0.5, r.top()..=r.bottom(), Stroke::new(bw, Color32::from_rgba_unmultiplied(80, 110, 175, (200.0 * a) as u8)));
        painter.hline(r.left()..=r.right(), r.bottom() - bw * 0.5, Stroke::new(bw, Color32::from_rgba_unmultiplied(5, 7, 14, (235.0 * a) as u8)));
        painter.vline(r.right() - bw * 0.5, r.top()..=r.bottom(), Stroke::new(bw, Color32::from_rgba_unmultiplied(5, 7, 14, (235.0 * a) as u8)));
        painter.rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(bw, Color32::from_rgba_unmultiplied(spec.border_rgba.0, spec.border_rgba.1, spec.border_rgba.2, (spec.border_rgba.3 as f32 * a) as u8)),
            StrokeKind::Outside,
        );
        return;
    }

    // Soft drop shadow
    let shadow_r = r.translate(vec2(0.0, (3.5 * s).max(1.5))).expand(1.2 * s);
    painter.rect_filled(
        shadow_r,
        rad,
        Color32::from_rgba_unmultiplied(0, 0, 0, (spec.shadow_alpha as f32 * a) as u8),
    );
    // Clean frosted glass surface
    painter.rect_filled(
        r,
        rad,
        Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, (242.0 * a) as u8),
    );

    // Theme-specific live GPU ambience inside clipped card rect
    let card_clip = painter.with_clip_rect(r);
    if spec.vhs_scanlines {
        let step = (4.0 * s).max(3.0);
        let mut sy = r.top() + step;
        let scan_col = Color32::from_rgba_unmultiplied(255, 220, 160, (16.0 * a) as u8);
        while sy < r.bottom() {
            card_clip.hline(r.left()..=r.right(), sy, Stroke::new(1.0_f32, scan_col));
            sy += step;
        }
        if animate {
            let sweep_y = r.top() + ((t * 0.28).fract() * r.height());
            card_clip.rect_filled(
                Rect::from_min_size(pos2(r.left(), sweep_y), vec2(r.width(), (14.0 * s).max(4.0))),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(253, 186, 116, (18.0 * a) as u8),
            );
        }
    }

    if animate {
        match spec.ambience {
            ThemeAmbience::BeamSweep => {
                let phase = (t * 0.34).fract();
                let beam_w = (r.width() * 0.32).max(26.0 * s);
                let bx = r.left() - beam_w + phase * (r.width() + beam_w * 2.0);
                card_clip.hline(
                    bx.max(r.left())..=(bx + beam_w).min(r.right()),
                    r.top() + 1.0,
                    Stroke::new(
                        (2.0 * s).max(1.2),
                        Color32::from_rgba_unmultiplied(spec.accent_bright.r(), spec.accent_bright.g(), spec.accent_bright.b(), (135.0 * a) as u8),
                    ),
                );
            }
            ThemeAmbience::YouTubeSweep => {
                let phase = (t * 0.42).fract();
                let beam_w = (r.width() * 0.38).max(32.0 * s);
                let bx = r.left() - beam_w + phase * (r.width() + beam_w * 2.0);
                card_clip.hline(
                    bx.max(r.left())..=(bx + beam_w).min(r.right()),
                    r.top() + 1.5,
                    Stroke::new((2.5 * s).max(1.5), Color32::from_rgba_unmultiplied(0xFF, 0x00, 0x33, (215.0 * a) as u8)),
                );
            }
            ThemeAmbience::Synthwave => {
                // Subtle retro horizon grid near bottom + animated magenta/cyan top bar
                let grid_top = r.bottom() - (r.height() * 0.34).min(46.0 * s);
                let mut gy = grid_top;
                let gcol = Color32::from_rgba_unmultiplied(0x00, 0xF0, 0xFF, (22.0 * a) as u8);
                while gy < r.bottom() {
                    card_clip.hline(r.left()..=r.right(), gy, Stroke::new(1.0_f32, gcol));
                    gy += (9.0 * s).max(4.0);
                }
                let phase = (t * 0.40).fract();
                let bx = r.left() + phase * r.width();
                card_clip.hline(
                    r.left()..=bx,
                    r.top() + 1.5,
                    Stroke::new((2.2 * s).max(1.3), Color32::from_rgba_unmultiplied(0xFF, 0x2E, 0x97, (195.0 * a) as u8)),
                );
                card_clip.hline(
                    bx..=r.right(),
                    r.top() + 1.5,
                    Stroke::new((2.2 * s).max(1.3), Color32::from_rgba_unmultiplied(0x00, 0xF0, 0xFF, (195.0 * a) as u8)),
                );
            }
            ThemeAmbience::SakuraPetals => {
                // Gently drifting soft pink petals
                for i in 0..6 {
                    let seed = i as f32 * 1.73;
                    let px = r.left() + ((seed * 0.37 + t * (0.06 + (i % 3) as f32 * 0.02)).fract()) * r.width();
                    let py = r.top() + ((seed * 0.61 + t * (0.11 + (i % 2) as f32 * 0.04)).fract()) * r.height();
                    let pr = (3.4 * s).max(1.6);
                    card_clip.circle_filled(
                        pos2(px, py),
                        pr,
                        Color32::from_rgba_unmultiplied(0xFF, 0x9E, 0xC4, (82.0 * a) as u8),
                    );
                }
            }
            ThemeAmbience::TerminalHacker => {
                let blink = ((t * 2.4) as i32) % 2 == 0;
                let tag = if blink { "[>_]" } else { "[> ]" };
                card_clip.text(
                    pos2(r.right() - 8.0 * s, r.top() + 5.0 * s),
                    Align2::RIGHT_TOP,
                    tag,
                    FontId::monospace((11.0 * s).max(7.0)),
                    Color32::from_rgba_unmultiplied(0x00, 0xFF, 0x66, (150.0 * a) as u8),
                );
            }
            ThemeAmbience::GoldGlint => {
                let phase = (t * 0.30).fract();
                let gw = (r.width() * 0.28).max(24.0 * s);
                let gx = r.left() - gw + phase * (r.width() + gw * 2.0);
                card_clip.hline(
                    gx.max(r.left())..=(gx + gw).min(r.right()),
                    r.top() + 1.2,
                    Stroke::new((2.5 * s).max(1.4), Color32::from_rgba_unmultiplied(0xFD, 0xE0, 0x47, (220.0 * a) as u8)),
                );
                card_clip.hline(
                    (r.right() - (gx - r.left()) - gw).max(r.left())..=(r.right() - (gx - r.left())).min(r.right()),
                    r.bottom() - 1.2,
                    Stroke::new((2.0 * s).max(1.2), Color32::from_rgba_unmultiplied(0xEA, 0xB3, 0x08, (165.0 * a) as u8)),
                );
            }
            ThemeAmbience::None => {}
        }
    }

    // Outer crisp 1px hairline border
    painter.rect_stroke(
        r,
        rad,
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(
                spec.border_rgba.0,
                spec.border_rgba.1,
                spec.border_rgba.2,
                (spec.border_rgba.3 as f32 * a) as u8,
            ),
        ),
        StrokeKind::Inside,
    );
}

fn paint_glass_card(painter: &Painter, r: Rect, s: f32, alpha: f32, spec: ThemeSpec) {
    paint_glass_card_animated(painter, r, s, alpha, spec, 0.0, false);
}

/// Paints a glowing circular broadcast icon emblem (mini StreamOx arcs + center dot).
fn paint_alert_emblem(painter: &Painter, center: egui::Pos2, r: f32, accent: Color32, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    painter.circle_filled(
        center,
        r * 1.22,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (42.0 * a) as u8),
    );
    painter.circle_filled(
        center,
        r,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (56.0 * a) as u8),
    );
    painter.circle_stroke(
        center,
        r,
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (210.0 * a) as u8)),
    );
    let arc_r = r * 0.56;
    let stroke = Stroke::new(
        (r * 0.16).max(1.4),
        Color32::from_rgba_unmultiplied(255, 255, 255, (235.0 * a) as u8),
    );
    let span = 0.26 * PI;
    for base in [0.0_f32, PI] {
        let pts: Vec<egui::Pos2> = (0..=10)
            .map(|i| {
                let ang = base - span + (i as f32 / 10.0) * (2.0 * span);
                pos2(center.x + arc_r * ang.cos(), center.y + arc_r * ang.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pts, stroke));
    }
    painter.circle_filled(
        center,
        r * 0.2,
        Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * a) as u8),
    );
}

fn render_brb_banner(painter: &Painter, rect: Rect, s: f32, spec: ThemeSpec) {
    painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(5, 6, 8, 178));
    let banner_w = (720.0 * s).min(rect.width() * 0.84);
    let banner_h = (168.0 * s).max(58.0);
    let banner = Rect::from_center_size(rect.center(), vec2(banner_w, banner_h));
    paint_glass_card(painter, banner, s, 0.96, spec);

    let top_bar = Rect::from_min_size(
        pos2(banner.left() + 24.0 * s, banner.top() + 1.0),
        vec2((banner.width() - 48.0 * s).max(10.0), (3.0 * s).max(2.0)),
    );
    painter.rect_filled(top_bar, CornerRadius::same(2), spec.accent);

    painter.text(
        pos2(banner.center().x, banner.center().y - 16.0 * s),
        Align2::CENTER_CENTER,
        "BE RIGHT BACK",
        FontId::proportional((44.0 * s).max(14.0)),
        TEXT_PRIMARY,
    );
    painter.text(
        pos2(banner.center().x, banner.center().y + 28.0 * s),
        Align2::CENTER_CENTER,
        "Stream will resume shortly — stay tuned in chat",
        FontId::proportional((19.0 * s).max(9.0)),
        TEXT_MUTED,
    );
}

/// Spring back-out easing curve (gives broadcast alert banners a crisp pop-in overshoot).
fn spring_back_out(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

#[allow(clippy::too_many_arguments)]
fn render_alert_card_styled(
    ctx: &egui::Context,
    painter: &Painter,
    target_rect: Rect,
    s: f32,
    kind_label: &str,
    headline: &str,
    detail: &str,
    accent: Color32,
    text_color: Color32,
    font_size: f32,
    visual_style: crate::scene::AlertVisualStyle,
    progress: f32,
    alpha: f32,
    slide_y: f32,
    pop_scale: f32,
    image_path: &str,
    donation_eur: Option<f32>,
    animate: bool,
    spec: ThemeSpec,
    media: &mut OverlayMediaCache,
) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.01 {
        return;
    }
    let don_tier = match donation_eur {
        Some(v) if v >= 20.0 => 2u8,
        Some(v) if v >= 5.0 => 1u8,
        _ => 0u8,
    };
    let eff_accent = match don_tier {
        2 => GOLD_BRIGHT,
        1 => brighten_col(accent, 18),
        _ => accent,
    };
    let time = ctx.input(|i| i.time);
    let base_tr = target_rect.translate(vec2(0.0, slide_y));
    let tr = Rect::from_center_size(base_tr.center(), base_tr.size() * pop_scale.clamp(0.65, 1.15));

    // Particle burst for active alerts
    if animate && progress < 0.55 {
        let burst_p = (progress / 0.55).clamp(0.0, 1.0);
        let p_alpha = ((1.0 - burst_p) * a * 220.0) as u8;
        let count: usize = match don_tier {
            2 => 18,
            1 => 10,
            _ => 6,
        };
        for i in 0..count {
            let ang = (i as f32 / count as f32) * 2.0 * PI + 0.3;
            let dist = (16.0 + burst_p * if don_tier == 2 { 64.0 } else { 38.0 }) * s;
            let ox = tr.center().x + ang.cos() * (tr.width() * 0.42 + dist * 0.65);
            let oy = tr.center().y + ang.sin() * (tr.height() * 0.45 + dist * 0.55);
            let pr = ((if don_tier == 2 { 4.0 } else { 2.8 }) * (1.0 - burst_p * 0.55) * s).max(1.5);
            let pcol = if i % 3 == 0 {
                Color32::from_rgba_unmultiplied(spec.secondary.r(), spec.secondary.g(), spec.secondary.b(), p_alpha)
            } else {
                Color32::from_rgba_unmultiplied(eff_accent.r(), eff_accent.g(), eff_accent.b(), p_alpha)
            };
            if visual_style == crate::scene::AlertVisualStyle::RetroPixel {
                painter.rect_filled(Rect::from_center_size(pos2(ox, oy), vec2(pr * 2.0, pr * 2.0)), CornerRadius::ZERO, pcol);
            } else {
                painter.circle_filled(pos2(ox, oy), pr, pcol);
            }
        }
    }

    let accent_a = Color32::from_rgba_unmultiplied(eff_accent.r(), eff_accent.g(), eff_accent.b(), (255.0 * a) as u8);
    let text_a = Color32::from_rgba_unmultiplied(text_color.r(), text_color.g(), text_color.b(), (255.0 * a) as u8);
    let muted_a = Color32::from_rgba_unmultiplied(TEXT_MUTED.r(), TEXT_MUTED.g(), TEXT_MUTED.b(), (235.0 * a) as u8);
    let is_pixel = visual_style == crate::scene::AlertVisualStyle::RetroPixel || spec.pixel_bevel;
    let cr = match visual_style {
        crate::scene::AlertVisualStyle::BroadcastPro => radius(8.0 * s),
        crate::scene::AlertVisualStyle::MinimalPill => radius(tr.height() * 0.5),
        crate::scene::AlertVisualStyle::ObsidianGlass => radius(14.0 * s),
        crate::scene::AlertVisualStyle::RetroPixel => CornerRadius::ZERO,
    };

    // Card surface per built-in AlertVisualStyle
    match visual_style {
        crate::scene::AlertVisualStyle::BroadcastPro => {
            painter.rect_filled(tr, cr, Color32::from_rgba_unmultiplied(16, 19, 27, (242.0 * a) as u8));
            painter.rect_stroke(
                tr,
                cr,
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(eff_accent.r(), eff_accent.g(), eff_accent.b(), (170.0 * a) as u8)),
                StrokeKind::Inside,
            );
            let strip = Rect::from_min_max(
                pos2(tr.left() + 1.0, tr.top() + 8.0 * s),
                pos2(tr.left() + 1.0 + (4.5 * s).max(2.5), tr.bottom() - 8.0 * s),
            );
            painter.rect_filled(strip, CornerRadius::same(2), accent_a);
        }
        crate::scene::AlertVisualStyle::MinimalPill => {
            painter.rect_filled(tr, cr, Color32::from_rgba_unmultiplied(12, 14, 20, (232.0 * a) as u8));
            painter.rect_stroke(tr, cr, Stroke::new(1.5_f32, accent_a), StrokeKind::Inside);
        }
        crate::scene::AlertVisualStyle::ObsidianGlass => {
            painter.rect_filled(tr, cr, Color32::from_rgba_unmultiplied(10, 13, 22, (192.0 * a) as u8));
            // Thin glass top sheen highlight
            painter.hline(
                (tr.left() + 16.0 * s)..=(tr.right() - 16.0 * s),
                tr.top() + 1.5,
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (72.0 * a) as u8)),
            );
            painter.rect_stroke(
                tr,
                cr,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (42.0 * a) as u8)),
                StrokeKind::Inside,
            );
        }
        crate::scene::AlertVisualStyle::RetroPixel => {
            let shadow = tr.translate(vec2((4.0 * s).max(2.0), (4.0 * s).max(2.0)));
            painter.rect_filled(shadow, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, (185.0 * a) as u8));
            painter.rect_filled(tr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(13, 15, 28, (248.0 * a) as u8));
            painter.rect_stroke(tr, CornerRadius::ZERO, Stroke::new((2.5 * s).max(2.0), accent_a), StrokeKind::Inside);
        }
    }

    // Left emblem or custom image/GIF
    let mut text_left = tr.left() + if visual_style == crate::scene::AlertVisualStyle::MinimalPill { 28.0 * s } else { 20.0 * s };
    let emblem_size = (tr.height() - 28.0 * s).clamp(24.0, 68.0 * s);
    if let Some((tex_id, _)) = media.get_or_load(ctx, image_path, time) {
        let img_r = Rect::from_min_size(
            pos2(text_left, tr.center().y - emblem_size * 0.5),
            vec2(emblem_size, emblem_size),
        );
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * a) as u8);
        painter.image(tex_id, img_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        text_left = img_r.right() + 14.0 * s;
    } else {
        let em_r = emblem_size * 0.42;
        let em_c = pos2(text_left + em_r + 2.0 * s, tr.center().y - 1.0 * s);
        paint_alert_emblem(painter, em_c, em_r, eff_accent, a);
        text_left = em_c.x + em_r + 16.0 * s;
    }

    let font_fn = |sz: f32| {
        if is_pixel {
            FontId::monospace(sz)
        } else {
            FontId::proportional(sz)
        }
    };
    let header_tag = match don_tier {
        2 => format!("EPIC {kind_label}"),
        1 => format!("HIGHLIGHT {kind_label}"),
        _ => kind_label.to_string(),
    };
    painter.text(
        pos2(text_left, tr.top() + 13.0 * s),
        Align2::LEFT_TOP,
        header_tag,
        font_fn((font_size * 0.54 * s).max(8.0)),
        accent_a,
    );

    if let Some(amt) = donation_eur {
        let badge_txt = format!("€{amt:.2}");
        let bw = (18.0 + badge_txt.len() as f32 * 9.5) * s;
        let bh = (24.0 * s).max(14.0);
        let br = Rect::from_min_size(pos2(tr.right() - bw - 16.0 * s, tr.top() + 11.0 * s), vec2(bw, bh));
        painter.rect_filled(br, if is_pixel { CornerRadius::ZERO } else { radius(5.0 * s) }, accent_a);
        let dark_txt = if don_tier >= 1 { Color32::from_rgb(12, 10, 4) } else { Color32::WHITE };
        painter.text(br.center(), Align2::CENTER_CENTER, badge_txt, FontId::monospace((13.5 * s).max(8.0)), dark_txt);
    }

    painter.text(
        pos2(text_left, tr.top() + 31.0 * s),
        Align2::LEFT_TOP,
        headline,
        font_fn((font_size * s).max(11.0)),
        text_a,
    );
    if !detail.is_empty() {
        painter.text(
            pos2(text_left, tr.top() + (34.0 + font_size * 1.18) * s),
            Align2::LEFT_TOP,
            detail,
            font_fn((font_size * 0.64 * s).max(8.5)),
            if don_tier >= 1 { text_a } else { muted_a },
        );
    }

    // Bottom countdown drain bar
    if visual_style != crate::scene::AlertVisualStyle::MinimalPill {
        let bar_h = (3.5 * s).max(2.0);
        let rem = (1.0 - progress.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let track = Rect::from_min_size(
            pos2(tr.left() + 14.0 * s, tr.bottom() - bar_h - 5.0 * s),
            vec2((tr.width() - 28.0 * s).max(6.0), bar_h),
        );
        painter.rect_filled(track, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, (18.0 * a) as u8));
        let prog = Rect::from_min_size(track.min, vec2(track.width() * rem, bar_h));
        painter.rect_filled(prog, CornerRadius::same(2), accent_a);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_alert_card(
    ctx: &egui::Context,
    painter: &Painter,
    target_rect: Rect,
    s: f32,
    kind_label: &str,
    headline: &str,
    detail: &str,
    accent: Color32,
    progress: f32,
    alpha: f32,
    slide_y: f32,
    image_path: &str,
    donation_eur: Option<f32>,
    animate: bool,
    spec: ThemeSpec,
    media: &mut OverlayMediaCache,
) {
    render_alert_card_styled(
        ctx,
        painter,
        target_rect,
        s,
        kind_label,
        headline,
        detail,
        accent,
        TEXT_PRIMARY,
        25.0,
        crate::scene::AlertVisualStyle::BroadcastPro,
        progress,
        alpha,
        slide_y,
        1.0,
        image_path,
        donation_eur,
        animate,
        spec,
        media,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_widget(
    ctx: &egui::Context,
    painter: &Painter,
    w: &OverlayWidget,
    wr: Rect,
    s: f32,
    messages: &[OverlayChatMessage],
    show_placeholders: bool,
    edit_mode: bool,
    stage: &StageVisualState,
    spec: ThemeSpec,
    media: &mut OverlayMediaCache,
) {
    let time = ctx.input(|i| i.time);
    let entrance_age = if stage.anim_preview_widget_id.as_deref() == Some(w.id.as_str()) {
        Some(stage.anim_preview_age_secs)
    } else {
        None
    };
    let anim_tf = if stage.animations_enabled {
        crate::scene::evaluate_layer_animation(&w.anim, time as f32, entrance_age)
    } else {
        crate::scene::AnimFrameTransform::default()
    };
    // Evaluate active SourceFilter overrides (Crop/Pad, Color Correction opacity, Corner/Border, Shadow/Glow, Blur/Pixelate)
    let mut flt_opacity = 1.0_f32;
    let mut flt_crop = [w.style.crop_top, w.style.crop_bottom, w.style.crop_left, w.style.crop_right];
    let mut flt_corner: Option<f32> = w.style.corner_radius;
    let mut flt_border: Option<(f32, Color32)> = None;
    let mut flt_blur_pixelate: Option<(bool, f32)> = None;
    let mut flt_shadow_blur = w.style.shadow_blur;
    let mut flt_outer_glow = w.style.outer_glow;
    let mut flt_glow_color = parse_hex_color(&w.style.border_color);

    for f in &w.filters {
        if !f.enabled {
            continue;
        }
        match &f.kind {
            SourceFilterKind::CropPad { top, bottom, left, right } => {
                flt_crop[0] = (flt_crop[0] + *top).clamp(0.0, 0.45);
                flt_crop[1] = (flt_crop[1] + *bottom).clamp(0.0, 0.45);
                flt_crop[2] = (flt_crop[2] + *left).clamp(0.0, 0.45);
                flt_crop[3] = (flt_crop[3] + *right).clamp(0.0, 0.45);
            }
            SourceFilterKind::ColorCorrection { opacity, .. } => {
                flt_opacity *= opacity.clamp(0.05, 1.0);
            }
            SourceFilterKind::CornerBorder { corner_radius, border_width, border_color } => {
                flt_corner = Some(*corner_radius);
                if *border_width > 0.1 {
                    flt_border = Some((*border_width, parse_hex_color(border_color)));
                }
            }
            SourceFilterKind::BlurPixelate { pixelate, strength } => {
                flt_blur_pixelate = Some((*pixelate, strength.clamp(0.1, 1.0)));
            }
            SourceFilterKind::ShadowGlow { shadow_blur, outer_glow, glow_color } => {
                flt_shadow_blur = flt_shadow_blur.max(*shadow_blur);
                flt_outer_glow = flt_outer_glow.max(*outer_glow);
                flt_glow_color = parse_hex_color(glow_color);
            }
            _ => {}
        }
    }

    let op = (w.opacity * flt_opacity * anim_tf.alpha_mul).clamp(0.0, 1.0);
    let alpha_u8 = (op * 255.0) as u8;
    let scaled_sz = wr.size() * anim_tf.scale;
    let wr = Rect::from_center_size(
        wr.center() + vec2(anim_tf.dx * s, anim_tf.dy * s),
        scaled_sz,
    );

    // Apply Photoshop-lite + Filter drop shadow & outer glow behind widget before drawing content
    let cr_override = flt_corner.map(|r| radius(r * s)).unwrap_or_else(|| radius(spec.corner_base * s));
    if flt_shadow_blur > 0.5 && op > 0.02 {
        let sc = parse_hex_color(&w.style.shadow_color);
        let sh_r = wr
            .translate(vec2(w.style.shadow_offset[0] * s, w.style.shadow_offset[1] * s))
            .expand((flt_shadow_blur * 0.25 * s).clamp(1.0, 14.0));
        painter.rect_filled(
            sh_r,
            cr_override,
            Color32::from_rgba_unmultiplied(sc.r(), sc.g(), sc.b(), (110.0 * op) as u8),
        );
    }
    if (flt_outer_glow > 0.5 || w.style.blend_mode == crate::scene::LayerBlendMode::AdditiveGlow) && op > 0.02 {
        let gc = if let Some(hue) = anim_tf.rgb_hue_deg {
            hsv_to_rgb_color(hue, 0.85, 1.0)
        } else {
            flt_glow_color
        };
        let gx = (flt_outer_glow.max(6.0) * 0.35 * s * anim_tf.glow_mul).clamp(2.0, 18.0);
        painter.rect_stroke(
            wr.expand(gx * 0.45),
            cr_override,
            Stroke::new(gx, Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), (75.0 * op * anim_tf.glow_mul).clamp(0.0, 180.0) as u8)),
            StrokeKind::Outside,
        );
    }
    let mut spec = spec;
    if let Some(hue) = anim_tf.rgb_hue_deg {
        let rgb = hsv_to_rgb_color(hue, 0.82, 1.0);
        spec.accent = rgb;
        spec.accent_bright = rgb;
    }

    match &w.kind {
        WidgetKind::ChatBox {
            max_messages,
            font_size,
            accent_bar,
            message_pill_backdrop,
            fade_after_secs,
            show_platform_badges,
        } => {
            if !*message_pill_backdrop {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            }

            if *accent_bar && !spec.no_box && !*message_pill_backdrop {
                let inset = (spec.corner_base * s).max(6.0);
                let strip_w = (spec.stripe_w * s).clamp(1.5, 4.0);
                let bar = Rect::from_min_max(
                    pos2(wr.left() + 1.0, wr.top() + inset),
                    pos2(wr.left() + 1.0 + strip_w, wr.bottom() - inset),
                );
                painter.rect_filled(bar, CornerRadius::same(1), spec.accent);
            }

            let placeholders;
            let (msgs, dim): (&[OverlayChatMessage], bool) = if messages.is_empty() && show_placeholders {
                placeholders = placeholder_messages(&stage.bot_display_name);
                (&placeholders, true)
            } else {
                (messages, false)
            };

            let font = if spec.monospace {
                FontId::monospace((*font_size * s).max(5.0))
            } else {
                FontId::proportional((*font_size * s).max(5.0))
            };
            let badge_font = if spec.monospace {
                FontId::monospace((*font_size * 0.62 * s).max(4.5))
            } else {
                FontId::proportional((*font_size * 0.62 * s).max(4.5))
            };
            let left_inset = if *accent_bar && !*message_pill_backdrop { 16.0 * s } else { 10.0 * s };
            let inner = Rect::from_min_max(
                pos2(wr.left() + left_inset, wr.top() + 10.0 * s),
                pos2(wr.right() - 10.0 * s, wr.bottom() - 10.0 * s),
            );
            let chat_painter = painter.with_clip_rect(inner);
            let start = msgs.len().saturating_sub((*max_messages).max(1));
            let mut bottom = inner.bottom();
            let now_inst = Instant::now();
            for m in msgs[start..].iter().rev() {
                // Optional message auto-fade timer (Never / 15s / 30s)
                let mut msg_alpha = 1.0_f32;
                if *fade_after_secs > 0 && !dim {
                    if let Some(rx_at) = m.received_at {
                        let age = now_inst.saturating_duration_since(rx_at).as_secs_f32();
                        let limit = *fade_after_secs as f32;
                        if age >= limit {
                            continue;
                        }
                        if age > limit - 2.5 {
                            msg_alpha = ((limit - age) / 2.5).clamp(0.0, 1.0);
                        }
                    }
                }
                let mut user_col = ensure_readable_on_dark(
                    m.color.as_deref().map(parse_hex_color).unwrap_or_else(|| fallback_user_color(&m.user)),
                );
                let mut text_col = TEXT_PRIMARY;
                if dim {
                    user_col = user_col.gamma_multiply(0.82);
                    text_col = text_col.gamma_multiply(0.82);
                }
                user_col = user_col.gamma_multiply(msg_alpha);
                text_col = text_col.gamma_multiply(msg_alpha);
                let mut job = egui::text::LayoutJob::default();
                let pill_pad = if *message_pill_backdrop { 10.0 * s } else { 0.0 };
                job.wrap.max_width = (inner.width() - pill_pad * 2.0).max(12.0);
                let hl_col = if stage.show_chat_highlights {
                    m.highlight_color.as_deref().map(parse_hex_color)
                } else {
                    None
                };
                if stage.show_chat_highlights {
                    if let Some(hb) = m.highlight_badge.as_deref().filter(|b| !b.is_empty()) {
                        let bg = hl_col.unwrap_or(AMBER);
                        let fg = if bg == KICK_GREEN || bg == AMBER {
                            Color32::from_rgb(0x06, 0x10, 0x04)
                        } else {
                            Color32::WHITE
                        };
                        job.append(
                            &format!(" {hb} "),
                            0.0,
                            egui::TextFormat {
                                font_id: badge_font.clone(),
                                color: fg.gamma_multiply(msg_alpha),
                                background: bg.gamma_multiply(msg_alpha),
                                valign: egui::Align::Center,
                                ..Default::default()
                            },
                        );
                        job.append(" ", 0.0, egui::TextFormat { font_id: font.clone(), ..Default::default() });
                    }
                }
                if *show_platform_badges {
                    if let Some(plat) = &m.platform {
                        let (bg, fg) = if plat == "K" {
                            (KICK_GREEN, Color32::from_rgb(0x06, 0x12, 0x04))
                        } else if plat == "YT" {
                            (YOUTUBE_RED, Color32::WHITE)
                        } else {
                            (TWITCH_PURPLE, Color32::WHITE)
                        };
                        job.append(
                            &format!(" {plat} "),
                            0.0,
                            egui::TextFormat {
                                font_id: badge_font.clone(),
                                color: fg.gamma_multiply(msg_alpha),
                                background: bg.gamma_multiply(msg_alpha),
                                valign: egui::Align::Center,
                                ..Default::default()
                            },
                        );
                        job.append(" ", 0.0, egui::TextFormat { font_id: font.clone(), ..Default::default() });
                    }
                }
                for b in &m.badges {
                    let (bg, fg) = if spec.kick_invert_badge {
                        (KICK_GREEN, Color32::from_rgb(0x06, 0x12, 0x04))
                    } else {
                        (role_badge_color(b).gamma_multiply(0.85), Color32::WHITE)
                    };
                    job.append(
                        &format!(" {b} "),
                        0.0,
                        egui::TextFormat {
                            font_id: badge_font.clone(),
                            color: fg.gamma_multiply(msg_alpha),
                            background: bg.gamma_multiply(msg_alpha),
                            valign: egui::Align::Center,
                            ..Default::default()
                        },
                    );
                    job.append(" ", 0.0, egui::TextFormat { font_id: font.clone(), ..Default::default() });
                }
                job.append(
                    &format!("{}  ", m.user),
                    0.0,
                    egui::TextFormat { font_id: font.clone(), color: user_col, ..Default::default() },
                );
                let has_inline_emote = !stage.emote_textures.is_empty()
                    && m.text.split_whitespace().any(|w| stage.emote_textures.contains_key(w));
                if !has_inline_emote {
                    job.append(&m.text, 0.0, egui::TextFormat { font_id: font.clone(), color: text_col, ..Default::default() });
                    let galley = chat_painter.layout_job(job);
                    let row_pad_y = if *message_pill_backdrop { 5.0 * s } else { 0.0 };
                    let top = bottom - galley.size().y - row_pad_y * 2.0;
                    if bottom < inner.top() {
                        break;
                    }
                    if *message_pill_backdrop || hl_col.is_some() {
                        let pill_r = Rect::from_min_max(
                            pos2(inner.left(), top),
                            pos2(
                                if hl_col.is_some() {
                                    inner.right()
                                } else {
                                    (inner.left() + galley.size().x + pill_pad * 2.0).min(inner.right())
                                },
                                bottom,
                            ),
                        );
                        let bg_fill = if let Some(hc) = hl_col {
                            Color32::from_rgba_unmultiplied(hc.r(), hc.g(), hc.b(), (42.0 * op * msg_alpha) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(12, 15, 22, (205.0 * op * msg_alpha) as u8)
                        };
                        chat_painter.rect_filled(pill_r, radius(6.0 * s), bg_fill);
                        if let Some(hc) = hl_col {
                            let lbar = Rect::from_min_max(
                                pill_r.min,
                                pos2(pill_r.left() + (3.0 * s).max(2.0), pill_r.bottom()),
                            );
                            chat_painter.rect_filled(lbar, CornerRadius::same(1), hc.gamma_multiply(msg_alpha));
                        }
                    }
                    chat_painter.galley(pos2(inner.left() + pill_pad, top + row_pad_y), galley, Color32::WHITE);
                    bottom = top - 7.0 * s;
                } else {
                    // Render header (badges + username) + inline emote images & text tokens cleanly
                    let header_galley = chat_painter.layout_job(job);
                    let emo_sz = (*font_size * s * 1.18).clamp(10.0, 32.0);
                    let line_h = header_galley.size().y.max(emo_sz);
                    let top = bottom - line_h;
                    if bottom < inner.top() {
                        break;
                    }
                    let mut cx = inner.left();
                    chat_painter.galley(pos2(cx, top + (line_h - header_galley.size().y) * 0.5), header_galley.clone(), Color32::WHITE);
                    cx += header_galley.size().x;
                    for word in m.text.split_whitespace() {
                        if let Some(&tid) = stage.emote_textures.get(word) {
                            if cx + emo_sz > inner.right() {
                                break;
                            }
                            let er = Rect::from_min_size(pos2(cx, top + (line_h - emo_sz) * 0.5), vec2(emo_sz, emo_sz));
                            chat_painter.image(tid, er, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                            cx += emo_sz + 4.0 * s;
                        } else {
                            let wtxt = format!("{word} ");
                            let g = chat_painter.layout_no_wrap(wtxt, font.clone(), text_col);
                            if cx + g.size().x > inner.right() {
                                break;
                            }
                            chat_painter.galley(pos2(cx, top + (line_h - g.size().y) * 0.5), g.clone(), text_col);
                            cx += g.size().x;
                        }
                    }
                    bottom = top - 8.0 * s;
                }
            }

            // Smooth multi-band top fade-out mask for older messages (skip for Stealth No-Box)
            if !spec.no_box {
                let fade_h = (inner.height() * 0.18).min(56.0 * s);
                let bands = 5;
                for bi in 0..bands {
                    let frac = 1.0 - (bi as f32 / bands as f32);
                    let a = (frac * frac * 210.0 * op) as u8;
                    let y0 = inner.top() + (bi as f32 / bands as f32) * fade_h;
                    let y1 = inner.top() + ((bi + 1) as f32 / bands as f32) * fade_h;
                    let band_r = Rect::from_min_max(pos2(inner.left(), y0), pos2(inner.right(), y1));
                    painter.rect_filled(
                        band_r,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, a),
                    );
                }
            }
        }

        WidgetKind::TextLabel { text, font_size, color, pill_backdrop, bg_opacity } => {
            if *pill_backdrop && *bg_opacity > 0.01 {
                paint_glass_card(painter, wr, s, (*bg_opacity * op).clamp(0.0, 1.0), spec);
                let inset = (spec.corner_base * s).max(5.0);
                let bar = Rect::from_min_max(
                    pos2(wr.left() + 1.0, wr.top() + inset),
                    pos2(wr.left() + 1.0 + (spec.stripe_w * s).max(2.0), wr.bottom() - inset),
                );
                painter.rect_filled(bar, CornerRadius::same(2), spec.accent);
            }
            let c = parse_hex_color(color);
            let col = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha_u8);
            let fid = FontId::proportional((*font_size * s).max(6.0));
            // Subtle drop shadow for crisp readability over bright gameplay
            painter.text(
                wr.center() + vec2(0.0, (2.0 * s).max(1.0)),
                Align2::CENTER_CENTER,
                text,
                fid.clone(),
                Color32::from_rgba_unmultiplied(0, 0, 0, (165.0 * op) as u8),
            );
            painter.text(wr.center(), Align2::CENTER_CENTER, text, fid, col);
        }

        WidgetKind::ImageWidget { path, .. } => {
            if let Some((tex_id, _)) = media.get_or_load(ctx, path, time) {
                let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8);
                painter.image(tex_id, wr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            } else if edit_mode || show_placeholders {
                paint_glass_card(painter, wr, s, 0.80, spec);
                let msg = if path.trim().is_empty() {
                    "Image Widget — pick PNG / JPG / GIF in Inspect"
                } else {
                    "Image file not found"
                };
                painter.text(wr.center(), Align2::CENTER_CENTER, msg, FontId::proportional((16.0 * s).max(8.5)), TEXT_MUTED);
            }
        }

        WidgetKind::GoalBar {
            label,
            current,
            target,
            accent_color,
            corner_radius,
            font_size,
        } => {
            let mut goal_spec = spec;
            goal_spec.corner_base = (*corner_radius).clamp(0.0, 24.0);
            paint_glass_card_animated(painter, wr, s, op, goal_spec, time, stage.animations_enabled);
            let pad_x = 16.0 * s;
            let pad_y = 13.0 * s;
            let accent = if stage.synced_accent.is_some()
                && accent_color.eq_ignore_ascii_case("#2563EB")
            {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            let pct = if *target == 0 { 0.0 } else { (*current as f32 / *target as f32).clamp(0.0, 1.0) };
            let pct_int = (pct * 100.0).round() as u32;
            let gf = if spec.monospace {
                FontId::monospace(((*font_size).clamp(12.0, 40.0) * s).max(9.5))
            } else {
                FontId::proportional(((*font_size).clamp(12.0, 40.0) * s).max(10.0))
            };

            painter.text(
                pos2(wr.left() + pad_x, wr.top() + pad_y),
                Align2::LEFT_TOP,
                label.to_uppercase(),
                gf.clone(),
                TEXT_PRIMARY,
            );
            painter.text(
                pos2(wr.right() - pad_x, wr.top() + pad_y),
                Align2::RIGHT_TOP,
                format!("{current} / {target}  ({pct_int}%)"),
                gf,
                spec.accent_bright,
            );

            // Progress track: stepped 8-bit blocks in Pixel8Bit, smooth gradient otherwise
            let track_h = (12.0 * s).max(6.0);
            let track = Rect::from_min_max(
                pos2(wr.left() + pad_x, wr.bottom() - pad_y - track_h),
                pos2(wr.right() - pad_x, wr.bottom() - pad_y),
            );
            if spec.pixel_bevel {
                painter.rect_filled(track, CornerRadius::ZERO, Color32::from_rgb(0x0B, 0x0E, 0x1A));
                let blocks = 14;
                let filled_blocks = (pct * blocks as f32).round() as i32;
                let gap = (3.0 * s).max(1.5);
                let bw = ((track.width() - gap * (blocks as f32 - 1.0)) / blocks as f32).max(2.0);
                for bi in 0..blocks {
                    let bx = track.left() + bi as f32 * (bw + gap);
                    let br = Rect::from_min_size(pos2(bx, track.top()), vec2(bw, track_h));
                    let col = if bi < filled_blocks {
                        accent
                    } else {
                        Color32::from_rgb(0x1E, 0x25, 0x3D)
                    };
                    painter.rect_filled(br, CornerRadius::ZERO, col);
                }
            } else {
                painter.rect_filled(track, radius(track_h * 0.5), Color32::from_rgb(0x16, 0x1C, 0x2A));
                if pct > 0.005 {
                    let fill_w = (track.width() * pct).max(track_h);
                    let segs = 12;
                    let seg_w = fill_w / segs as f32;
                    let deep = Color32::from_rgb(
                        (accent.r() as f32 * 0.65) as u8,
                        (accent.g() as f32 * 0.65) as u8,
                        (accent.b() as f32 * 0.65) as u8,
                    );
                    for si in 0..segs {
                        let t = si as f32 / (segs - 1).max(1) as f32;
                        let r_ch = (deep.r() as f32 + (accent.r() as f32 - deep.r() as f32) * t) as u8;
                        let g_ch = (deep.g() as f32 + (accent.g() as f32 - deep.g() as f32) * t) as u8;
                        let b_ch = (deep.b() as f32 + (accent.b() as f32 - deep.b() as f32) * t) as u8;
                        let sr = Rect::from_min_size(
                            pos2(track.left() + si as f32 * seg_w, track.top()),
                            vec2(seg_w + 0.8, track_h),
                        );
                        let cr = if si == 0 || si == segs - 1 { radius(track_h * 0.5) } else { CornerRadius::ZERO };
                        painter.rect_filled(sr, cr, Color32::from_rgb(r_ch, g_ch, b_ch));
                    }
                    // Smooth animated shimmer wave sweeping across GoalBar progress fill
                    if stage.animations_enabled {
                        let sh_phase = ((time as f32) * 0.55).fract();
                        let sh_w = (fill_w * 0.28).max(16.0 * s);
                        let sh_x = track.left() - sh_w + sh_phase * (fill_w + sh_w * 2.0);
                        let sh_l = sh_x.max(track.left());
                        let sh_r = (sh_x + sh_w).min(track.left() + fill_w);
                        if sh_r > sh_l {
                            painter.rect_filled(
                                Rect::from_min_max(pos2(sh_l, track.top()), pos2(sh_r, track.bottom())),
                                radius(track_h * 0.5),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 65),
                            );
                        }
                    }
                    let tip = pos2((track.left() + fill_w - track_h * 0.4).max(track.left() + track_h * 0.5), track.center().y);
                    painter.circle_filled(tip, track_h * 0.85, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 95));
                    painter.circle_filled(tip, track_h * 0.36, Color32::WHITE);
                }
            }
        }

        WidgetKind::StatusBadge { mode, custom_label, accent_color } => {
            let accent = if stage.synced_accent.is_some()
                && accent_color.eq_ignore_ascii_case("#2563EB")
            {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            let pill_r = if spec.pixel_bevel { CornerRadius::ZERO } else { radius(wr.height() * 0.5) };
            if !spec.no_box {
                painter.rect_filled(
                    wr.translate(vec2(0.0, (3.0 * s).max(1.5))),
                    pill_r,
                    Color32::from_rgba_unmultiplied(0, 0, 0, (90.0 * op) as u8),
                );
                painter.rect_filled(
                    wr,
                    pill_r,
                    Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, (238.0 * op) as u8),
                );
                painter.rect_stroke(
                    wr,
                    pill_r,
                    Stroke::new(if spec.pixel_bevel { 2.0_f32 } else { 1.0_f32 }, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150)),
                    StrokeKind::Inside,
                );
            }

            let pulse = 0.55 + 0.45 * ((time as f32) * 3.8).sin().abs();
            let (dot_col, left_txt, right_txt) = match mode {
                StatusBadgeMode::LiveTimer => {
                    if stage.is_live {
                        let c = if stage.is_test_mode { AMBER } else { LIVE_RED };
                        let tag = if spec.vhs_scanlines {
                            "REC".to_string()
                        } else if stage.fps > 0.5 {
                            format!("{:.0} FPS", stage.fps)
                        } else {
                            "LIVE".to_string()
                        };
                        (c.gamma_multiply(pulse), fmt_uptime(stage.uptime_secs), tag)
                    } else if spec.vhs_scanlines {
                        (LIVE_RED.gamma_multiply(0.75), "00:00:00".to_string(), "REC".to_string())
                    } else {
                        (TEXT_MUTED, "00:00:00".to_string(), "OFFLINE".to_string())
                    }
                }
                StatusBadgeMode::ViewerCount => (accent, format!("{}", stage.viewer_count), "VIEWERS".to_string()),
                StatusBadgeMode::CustomLabel => (accent, custom_label.clone(), String::new()),
            };

            let dot_r = (5.5 * s).max(3.0);
            let dot_c = pos2(wr.left() + 18.0 * s + dot_r, wr.center().y);
            if stage.is_live && matches!(mode, StatusBadgeMode::LiveTimer) {
                painter.circle_filled(dot_c, dot_r * 1.9, Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 65));
            }
            painter.circle_filled(dot_c, dot_r, dot_col);

            let text_x = dot_c.x + dot_r + 10.0 * s;
            let main_font = FontId::monospace((18.0 * s).max(8.5));
            painter.text(pos2(text_x, wr.center().y), Align2::LEFT_CENTER, &left_txt, main_font, TEXT_PRIMARY);

            if !right_txt.is_empty() && wr.width() > 148.0 * s {
                let right_font = FontId::proportional((13.5 * s).max(7.5));
                let right_galley = painter.layout_no_wrap(right_txt.clone(), right_font, TEXT_MUTED);
                let right_w = right_galley.size().x;
                let right_pad = 14.0 * s;
                let div_x = (wr.right() - right_pad - right_w - 12.0 * s).max(text_x + 76.0 * s);
                if div_x < wr.right() - right_pad - right_w * 0.5 {
                    painter.vline(
                        div_x,
                        (wr.top() + 12.0 * s)..=(wr.bottom() - 12.0 * s),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                    );
                    painter.galley(
                        pos2(wr.right() - right_pad - right_w, wr.center().y - right_galley.size().y * 0.5),
                        right_galley,
                        TEXT_MUTED,
                    );
                }
            }
        }

        WidgetKind::AlertBox {
            custom_image_path,
            visual_style,
            accent_color,
            text_color,
            font_size,
            entrance,
            message_template,
            ..
        } => {
            let txt_col = if text_color.trim().is_empty() {
                TEXT_PRIMARY
            } else {
                parse_hex_color(text_color)
            };
            if let Some(alert) = &stage.active_alert {
                let p = alert.progress.clamp(0.0, 1.0);
                let enter = (p / 0.14).clamp(0.0, 1.0);
                let spring = if stage.animations_enabled {
                    spring_back_out(enter)
                } else {
                    1.0 - (1.0 - enter).powi(3)
                };
                let exit = if p > 0.82 { ((1.0 - p) / 0.18).clamp(0.0, 1.0) } else { 1.0 };
                let alpha = enter.min(1.0) * exit * op;
                let (slide_y, pop_scale) = match entrance {
                    crate::scene::AlertEntranceAnim::SlideUp => ((1.0 - spring) * 28.0 * s, 1.0),
                    crate::scene::AlertEntranceAnim::Fade => (0.0, 1.0),
                    crate::scene::AlertEntranceAnim::Pop => (0.0, 0.72 + 0.28 * spring),
                };
                let img = if !custom_image_path.trim().is_empty() {
                    custom_image_path.as_str()
                } else {
                    alert.custom_image_path.as_str()
                };
                let eff_accent = if !accent_color.trim().is_empty() {
                    parse_hex_color(accent_color)
                } else {
                    alert.accent
                };
                let formatted_detail = crate::scene::format_alert_template(
                    message_template,
                    &alert.headline,
                    alert.donation_amount_eur,
                    &alert.detail,
                );
                render_alert_card_styled(
                    ctx, painter, wr, s, &alert.kind_label, &alert.headline, &formatted_detail,
                    eff_accent, txt_col, (*font_size).clamp(14.0, 42.0), *visual_style,
                    p, alpha, slide_y, pop_scale, img, alert.donation_amount_eur,
                    stage.animations_enabled, spec, media,
                );
            } else if edit_mode {
                let eff_accent = if !accent_color.trim().is_empty() {
                    parse_hex_color(accent_color)
                } else {
                    spec.accent_bright
                };
                let preview_detail = crate::scene::format_alert_template(
                    message_template,
                    "PixelDrift",
                    Some(10.0),
                    "Welcome to the stream!",
                );
                render_alert_card_styled(
                    ctx,
                    painter,
                    wr,
                    s,
                    "NEW DONATION",
                    "PixelDrift",
                    &preview_detail,
                    eff_accent,
                    txt_col,
                    (*font_size).clamp(14.0, 42.0),
                    *visual_style,
                    0.32,
                    0.94 * op,
                    0.0,
                    1.0,
                    custom_image_path,
                    Some(10.0),
                    stage.animations_enabled,
                    spec,
                    media,
                );
            }
        }

        WidgetKind::PrivacyMask { mode, .. } => {
            if !stage.privacy_masks_active && !edit_mode {
                return;
            }
            let mask_alpha = if stage.privacy_masks_active { alpha_u8 } else { 85 };
            let r = radius(spec.corner_base * s);
            match mode {
                PrivacyMaskMode::SolidBlack => {
                    painter.rect_filled(wr, r, Color32::from_rgba_unmultiplied(5, 6, 8, mask_alpha));
                    // Subtle corner shield badge
                    let corner_badge = Rect::from_min_size(wr.left_top() + vec2(8.0 * s, 8.0 * s), vec2(22.0 * s, 22.0 * s));
                    painter.rect_filled(corner_badge, CornerRadius::same(4), Color32::from_rgba_unmultiplied(37, 99, 235, 55));
                    painter.circle_stroke(corner_badge.center(), (5.0 * s).max(2.5), Stroke::new(1.2_f32, COBALT_LIGHT));
                }
                PrivacyMaskMode::Blur => {
                    // Layered frosted glass blur shimmer
                    painter.rect_filled(wr, r, Color32::from_rgba_unmultiplied(10, 14, 24, mask_alpha));
                    let bands = 10;
                    let bh = wr.height() / bands as f32;
                    for bi in 0..bands {
                        let shimmer = (((bi as f32 * 0.9 + time as f32 * 0.4).sin() * 0.5 + 0.5) * 28.0) as u8;
                        let br = Rect::from_min_size(pos2(wr.left(), wr.top() + bi as f32 * bh), vec2(wr.width(), bh + 0.5));
                        painter.rect_filled(
                            br,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(24 + shimmer, 32 + shimmer, 52 + shimmer, (mask_alpha as f32 * 0.45) as u8),
                        );
                    }
                    painter.rect_filled(
                        wr,
                        r,
                        Color32::from_rgba_unmultiplied(255, 255, 255, (14.0 * (mask_alpha as f32 / 255.0)) as u8),
                    );
                }
                PrivacyMaskMode::Pixelate => {
                    let cell = (20.0 * s).max(7.0);
                    let cols = ((wr.width() / cell).ceil() as i32).max(1);
                    let rows = ((wr.height() / cell).ceil() as i32).max(1);
                    for ry in 0..rows {
                        for rx in 0..cols {
                            let checker = (rx + ry) % 2 == 0;
                            let hash = ((rx * 73856093) ^ (ry * 19349663)).unsigned_abs();
                            let base = if checker { 14 } else { 22 };
                            let v = (base + (hash % 18)) as u8;
                            let b = (base + 14 + (hash % 28)) as u8;
                            let cr = Rect::from_min_max(
                                pos2(wr.left() + rx as f32 * cell, wr.top() + ry as f32 * cell),
                                pos2(
                                    (wr.left() + (rx + 1) as f32 * cell).min(wr.right()),
                                    (wr.top() + (ry + 1) as f32 * cell).min(wr.bottom()),
                                ),
                            );
                            painter.rect_filled(cr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(v, v + 4, b, mask_alpha));
                        }
                    }
                }
            }
            painter.rect_stroke(
                wr,
                r,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(37, 99, 235, 115)),
                StrokeKind::Inside,
            );
            // Only show edit label while unlocked in Edit Mode (completely hidden when live/locked!)
            if edit_mode {
                let lbl = if stage.privacy_masks_active {
                    format!("PRIVACY · {}", mode.label().to_uppercase())
                } else {
                    "PRIVACY · OFF".to_string()
                };
                painter.text(wr.center(), Align2::CENTER_CENTER, lbl, FontId::proportional((15.0 * s).max(8.0)), COBALT_LIGHT);
            }
        }

        WidgetKind::GiveawayWidget { title, accent_color } => {
            let g = &stage.giveaway;
            if !g.active && g.winner.is_none() && !edit_mode {
                return;
            }
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let accent = parse_hex_color(accent_color);
            let top = Rect::from_min_size(
                pos2(wr.left() + 14.0 * s, wr.top() + 1.0),
                vec2((wr.width() - 28.0 * s).max(10.0), (3.0 * s).max(2.0)),
            );
            painter.rect_filled(top, CornerRadius::same(2), accent);

            let heading = if title.trim().is_empty() { "LIVE GIVEAWAY" } else { title.as_str() };
            painter.text(pos2(wr.left() + 16.0 * s, wr.top() + 16.0 * s), Align2::LEFT_TOP, heading, FontId::proportional((14.0 * s).max(8.0)), spec.accent_bright);
            let prize = if g.prize.is_empty() { "Mystery Prize" } else { g.prize.as_str() };
            painter.text(pos2(wr.left() + 16.0 * s, wr.top() + 38.0 * s), Align2::LEFT_TOP, prize, FontId::proportional((25.0 * s).max(11.0)), TEXT_PRIMARY);
            let status_line = if let Some(spin) = &g.spinning_name {
                format!("Drawing...  {spin}")
            } else if let Some(win) = &g.winner {
                format!("WINNER: {win}!")
            } else if g.active {
                format!("Type {} to enter  ·  {} entrants", g.keyword, g.entrant_count)
            } else {
                "Type !join to enter  ·  0 entrants".to_string()
            };
            let status_col = if g.winner.is_some() { EMERALD } else { TEXT_MUTED };
            painter.text(pos2(wr.left() + 16.0 * s, wr.bottom() - 16.0 * s), Align2::LEFT_BOTTOM, status_line, FontId::proportional((17.0 * s).max(9.0)), status_col);
        }

        WidgetKind::PetWidget {
            species,
            style,
            show_speech_bubble,
            show_stats_bar,
            accessory,
            custom_image_path,
        } => {
            crate::pets_sprites::render_pet_v2(
                ctx,
                painter,
                wr,
                s,
                op,
                *species,
                *style,
                *accessory,
                custom_image_path,
                *show_speech_bubble,
                *show_stats_bar,
                &stage.pet,
                spec.card_rgb,
                spec.accent,
                spec.accent_bright,
                spec.corner_base,
                spec.pixel_bevel,
                time,
                stage.animations_enabled,
                edit_mode,
                stage.chat_count,
                media,
            );
        }

        WidgetKind::CounterWidget {
            mode,
            label,
            prefix,
            value,
            secondary_value,
            start_date,
            accent_color,
            ..
        } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let accent = if stage.synced_accent.is_some()
                && accent_color.eq_ignore_ascii_case("#2563EB")
            {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            // Accent bar on left
            if !spec.no_box {
                let inset = (spec.corner_base * s).max(5.0);
                let bar = Rect::from_min_max(
                    pos2(wr.left() + 1.0, wr.top() + inset),
                    pos2(wr.left() + 1.0 + (spec.stripe_w * s).max(2.5), wr.bottom() - inset),
                );
                painter.rect_filled(bar, CornerRadius::same(1), accent);
            }
            let pulse = if stage.animations_enabled && stage.counter_pulse_age < 0.45 {
                let p = 1.0 - (stage.counter_pulse_age / 0.45);
                1.0 + p * 0.20
            } else {
                1.0
            };
            let title = if label.trim().is_empty() {
                mode.default_label()
            } else {
                label.as_str()
            };
            let pad_x = 18.0 * s;
            let title_font = if spec.monospace {
                FontId::monospace((13.5 * s).max(7.5))
            } else {
                FontId::proportional((14.0 * s).max(8.0))
            };
            painter.text(
                pos2(wr.left() + pad_x, wr.top() + 12.0 * s),
                Align2::LEFT_TOP,
                title.to_uppercase(),
                title_font,
                spec.accent_bright,
            );

            let display_val = match mode {
                CounterMode::DaysWithoutOff => {
                    let days = days_since_date_str(start_date).unwrap_or(*value);
                    if prefix.trim().is_empty() {
                        format!("{days} DAYS")
                    } else {
                        format!("{} {days}", prefix.trim())
                    }
                }
                CounterMode::DeathCounter => {
                    if prefix.trim().is_empty() {
                        format!("{value}")
                    } else {
                        format!("{} {value}", prefix.trim())
                    }
                }
                CounterMode::WinLoss => {
                    let wr_pct = win_rate_pct(*value, *secondary_value);
                    format!("W:{value}  |  L:{secondary_value}  ({wr_pct:.0}%)")
                }
                CounterMode::Custom => {
                    if prefix.trim().is_empty() {
                        format!("{value}")
                    } else {
                        format!("{} {value}", prefix.trim())
                    }
                }
            };
            let val_sz = if *mode == CounterMode::WinLoss {
                (26.0 * s * pulse).max(11.0)
            } else {
                (34.0 * s * pulse).max(13.0)
            };
            painter.text(
                pos2(wr.left() + pad_x, wr.bottom() - 12.0 * s),
                Align2::LEFT_BOTTOM,
                display_val,
                FontId::monospace(val_sz),
                TEXT_PRIMARY,
            );
        }

        WidgetKind::CountdownWidget {
            mode,
            label,
            remaining_secs,
            running,
            end_message,
            secs_per_sub,
            secs_per_euro,
            accent_color,
            ..
        } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let accent = if stage.synced_accent.is_some()
                && accent_color.eq_ignore_ascii_case("#2563EB")
            {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            let urgent = *mode != CountdownMode::CountUp && *running && *remaining_secs > 0.0 && *remaining_secs < 60.0;
            let urgency_pulse = if urgent && stage.animations_enabled {
                0.55 + 0.45 * ((time as f32) * 6.0).sin().abs()
            } else {
                1.0
            };
            let eff_col = if urgent {
                LIVE_RED.gamma_multiply(urgency_pulse)
            } else {
                accent
            };

            if urgent {
                painter.rect_stroke(
                    wr,
                    radius(spec.corner_base * s),
                    Stroke::new((2.0 * s).max(1.2), eff_col),
                    StrokeKind::Inside,
                );
            }

            let pad_x = 18.0 * s;
            let hdr = if label.trim().is_empty() {
                mode.short_label().to_uppercase()
            } else {
                label.to_uppercase()
            };
            painter.text(
                pos2(wr.left() + pad_x, wr.top() + 12.0 * s),
                Align2::LEFT_TOP,
                hdr,
                FontId::proportional((13.5 * s).max(8.0)),
                eff_col,
            );

            // Subathon / Running tag on top-right
            let right_tag = if *mode == CountdownMode::Subathon {
                format!("+{}s SUB · +{}s/€", secs_per_sub, secs_per_euro)
            } else if *running {
                "LIVE".into()
            } else {
                "PAUSED".into()
            };
            painter.text(
                pos2(wr.right() - pad_x, wr.top() + 12.0 * s),
                Align2::RIGHT_TOP,
                right_tag,
                FontId::monospace((11.5 * s).max(7.0)),
                if *running { EMERALD } else { TEXT_MUTED },
            );

            let finished = *mode != CountdownMode::CountUp && *remaining_secs <= 0.01;
            let main_txt = if finished && !end_message.trim().is_empty() {
                end_message.clone()
            } else {
                format_timer_secs(*remaining_secs)
            };
            let main_col = if finished {
                EMERALD
            } else if urgent {
                LIVE_RED
            } else {
                TEXT_PRIMARY
            };
            let digits_sz = if finished { (28.0 * s).max(12.0) } else { (42.0 * s).max(14.0) };
            painter.text(
                pos2(wr.center().x, wr.center().y + 10.0 * s),
                Align2::CENTER_CENTER,
                main_txt,
                FontId::monospace(digits_sz),
                main_col,
            );
        }

        WidgetKind::WebcamWidget { device_name, shape, chroma_key_enabled, audio_reactive_border, corner_radius, .. } => {
            let audio_boost = if *audio_reactive_border {
                stage.mic_level_norm.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let glow_pulse = if *audio_reactive_border {
                (0.45 + 0.55 * audio_boost).clamp(0.35, 1.0)
            } else if stage.animations_enabled {
                0.65 + 0.35 * ((time as f32) * 3.0).sin().abs()
            } else {
                0.9
            };
            let border_col = Color32::from_rgba_unmultiplied(
                spec.accent.r(),
                spec.accent.g(),
                spec.accent.b(),
                (230.0 * glow_pulse * op) as u8,
            );
            let _reactive_stroke_w = (3.0 + audio_boost * 4.5) * s;
            let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8);
            let cr = match shape {
                WebcamShape::Rectangle => CornerRadius::ZERO,
                WebcamShape::RoundedCard => radius(corner_radius.clamp(0.0, 80.0) * s),
                WebcamShape::Circle => radius(wr.width().min(wr.height()) * 0.5),
                WebcamShape::Hexagon => CornerRadius::ZERO,
            };

            if let Some(tid) = stage.webcam_texture {
                match shape {
                    WebcamShape::Circle => {
                        let r_min = wr.width().min(wr.height()) * 0.5;
                        let sq = Rect::from_center_size(wr.center(), vec2(r_min * 2.0, r_min * 2.0));
                        // Draw textured mesh clipped to a 36-segment circle polygon
                        let mut mesh = egui::Mesh::with_texture(tid);
                        let segs = 36usize;
                        let center_idx = 0u32;
                        mesh.vertices.push(egui::epaint::Vertex { pos: sq.center(), uv: pos2(0.5, 0.5), color: tint });
                        for i in 0..=segs {
                            let ang = (i as f32 / segs as f32) * 2.0 * PI;
                            let ux = 0.5 + 0.5 * ang.cos();
                            let uy = 0.5 + 0.5 * ang.sin();
                            let px = sq.center().x + r_min * ang.cos();
                            let py = sq.center().y + r_min * ang.sin();
                            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(px, py), uv: pos2(ux, uy), color: tint });
                            if i > 0 {
                                mesh.add_triangle(center_idx, i as u32, (i + 1) as u32);
                            }
                        }
                        painter.add(egui::Shape::mesh(mesh));
                        painter.circle_stroke(sq.center(), r_min, Stroke::new((3.0 * s).max(1.8), border_col));
                    }
                    WebcamShape::Hexagon => {
                        let r_min = wr.width().min(wr.height()) * 0.5;
                        let mut mesh = egui::Mesh::with_texture(tid);
                        let mut poly = Vec::with_capacity(6);
                        mesh.vertices.push(egui::epaint::Vertex { pos: wr.center(), uv: pos2(0.5, 0.5), color: tint });
                        for i in 0..6 {
                            let ang = (i as f32 / 6.0) * 2.0 * PI - PI * 0.5;
                            let ux = 0.5 + 0.5 * ang.cos();
                            let uy = 0.5 + 0.5 * ang.sin();
                            let pt = pos2(wr.center().x + r_min * ang.cos(), wr.center().y + r_min * ang.sin());
                            poly.push(pt);
                            mesh.vertices.push(egui::epaint::Vertex { pos: pt, uv: pos2(ux, uy), color: tint });
                        }
                        for i in 0..6u32 {
                            mesh.add_triangle(0, i + 1, ((i + 1) % 6) + 1);
                        }
                        painter.add(egui::Shape::mesh(mesh));
                        painter.add(egui::Shape::closed_line(poly, Stroke::new((3.0 * s).max(1.8), border_col)));
                    }
                    WebcamShape::Rectangle | WebcamShape::RoundedCard => {
                        painter.image(tid, wr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                        if !*chroma_key_enabled {
                            painter.rect_stroke(wr, cr, Stroke::new((2.5 * s).max(1.5), border_col), StrokeKind::Inside);
                        }
                    }
                }
            } else {
                // Sleek camera placeholder frame matching the chosen shape
                let fill = Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, (220.0 * op) as u8);
                match shape {
                    WebcamShape::Circle => {
                        let r_min = wr.width().min(wr.height()) * 0.5;
                        painter.circle_filled(wr.center(), r_min, fill);
                        painter.circle_stroke(wr.center(), r_min, Stroke::new((2.5 * s).max(1.5), border_col));
                    }
                    WebcamShape::Hexagon => {
                        let r_min = wr.width().min(wr.height()) * 0.5;
                        let poly: Vec<Pos2> = (0..6)
                            .map(|i| {
                                let ang = (i as f32 / 6.0) * 2.0 * PI - PI * 0.5;
                                pos2(wr.center().x + r_min * ang.cos(), wr.center().y + r_min * ang.sin())
                            })
                            .collect();
                        painter.add(egui::Shape::convex_polygon(poly, fill, Stroke::new((2.5 * s).max(1.5), border_col)));
                    }
                    _ => {
                        painter.rect_filled(wr, cr, fill);
                        painter.rect_stroke(wr, cr, Stroke::new((2.5 * s).max(1.5), border_col), StrokeKind::Inside);
                    }
                }
                let lbl = if device_name.trim().is_empty() {
                    format!("WEBCAM ({})", shape.label())
                } else {
                    device_name.clone()
                };
                painter.text(wr.center(), Align2::CENTER_CENTER, lbl, FontId::proportional((15.0 * s).max(8.5)), TEXT_MUTED);
            }
        }

        WidgetKind::PhoneCameraWidget { port, corner_radius, .. } => {
            let cr = radius(corner_radius.clamp(0.0, 80.0) * s);
            let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8);
            let border_col = Color32::from_rgba_unmultiplied(
                spec.accent.r(),
                spec.accent.g(),
                spec.accent.b(),
                (220.0 * op) as u8,
            );
            if let Some(tid) = stage.phone_cam_texture {
                let mut mesh = egui::Mesh::with_texture(tid);
                mesh.add_rect_with_uv(wr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                painter.add(egui::Shape::mesh(mesh));
                painter.rect_stroke(wr, cr, Stroke::new((2.5 * s).max(1.5), border_col), StrokeKind::Inside);
            } else {
                let fill = Color32::from_rgba_unmultiplied(spec.card_rgb.0, spec.card_rgb.1, spec.card_rgb.2, (225.0 * op) as u8);
                painter.rect_filled(wr, cr, fill);
                painter.rect_stroke(wr, cr, Stroke::new((2.0 * s).max(1.2), border_col), StrokeKind::Inside);
                let title = if stage.phone_cam_connected {
                    "PHONE CAMERA (CONNECTED)"
                } else {
                    "PHONE CAMERA — SCAN QR IN PROPERTIES"
                };
                painter.text(
                    pos2(wr.center().x, wr.center().y - 10.0 * s),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::proportional((14.0 * s).max(8.5)),
                    TEXT_PRIMARY,
                );
                painter.text(
                    pos2(wr.center().x, wr.center().y + 12.0 * s),
                    Align2::CENTER_CENTER,
                    format!("StreamOx Mobile · Port {port}"),
                    FontId::monospace((11.5 * s).max(7.5)),
                    TEXT_MUTED,
                );
            }
        }

        WidgetKind::PollWidget { title, accent_color } => {
            let poll = &stage.poll;
            if !poll.active && !poll.completed && !edit_mode {
                return;
            }
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let accent = if stage.synced_accent.is_some() && accent_color.eq_ignore_ascii_case("#2563EB") {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            let pad = 16.0 * s;
            let hdr = if !poll.question.is_empty() {
                poll.question.as_str()
            } else if !title.trim().is_empty() {
                title.as_str()
            } else {
                "LIVE POLL — VOTE WITH !1 !2"
            };
            painter.text(pos2(wr.left() + pad, wr.top() + 14.0 * s), Align2::LEFT_TOP, hdr, FontId::proportional((18.0 * s).max(9.5)), TEXT_PRIMARY);

            let status = if poll.completed {
                format!("WINNER: {}", poll.winner_label.as_deref().unwrap_or("—"))
            } else if poll.active {
                format!("{:.0}s", poll.remaining_secs.max(0.0))
            } else {
                "PREVIEW".into()
            };
            painter.text(
                pos2(wr.right() - pad, wr.top() + 14.0 * s),
                Align2::RIGHT_TOP,
                status,
                FontId::monospace((13.0 * s).max(7.5)),
                if poll.completed { EMERALD } else { spec.accent_bright },
            );

            let sample_opts;
            let opts: &[StagePollOption] = if poll.options.is_empty() {
                sample_opts = vec![
                    StagePollOption { label: "Ranked Match".into(), votes: 14 },
                    StagePollOption { label: "Just Chatting".into(), votes: 9 },
                ];
                &sample_opts
            } else {
                &poll.options
            };
            let total: usize = opts.iter().map(|o| o.votes).sum();
            let top_y = wr.top() + 46.0 * s;
            let avail_h = (wr.bottom() - top_y - 12.0 * s).max(32.0);
            let row_h = (avail_h / opts.len().max(1) as f32).clamp(20.0 * s, 44.0 * s);

            for (i, opt) in opts.iter().enumerate() {
                let pct = if total == 0 { 0.0 } else { opt.votes as f32 / total as f32 };
                let ry = top_y + i as f32 * row_h;
                let bar_r = Rect::from_min_size(pos2(wr.left() + pad, ry), vec2((wr.width() - pad * 2.0).max(20.0), row_h - 6.0 * s));
                painter.rect_filled(bar_r, radius(5.0 * s), Color32::from_rgba_unmultiplied(255, 255, 255, 16));
                if pct > 0.01 {
                    let fill_r = Rect::from_min_size(bar_r.min, vec2(bar_r.width() * pct, bar_r.height()));
                    painter.rect_filled(fill_r, radius(5.0 * s), Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 155));
                }
                painter.text(
                    pos2(bar_r.left() + 8.0 * s, bar_r.center().y),
                    Align2::LEFT_CENTER,
                    format!("!{}  {}", i + 1, opt.label),
                    FontId::proportional((14.0 * s).max(8.0)),
                    TEXT_PRIMARY,
                );
                painter.text(
                    pos2(bar_r.right() - 8.0 * s, bar_r.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{:.0}% ({})", pct * 100.0, opt.votes),
                    FontId::monospace((12.5 * s).max(7.5)),
                    TEXT_PRIMARY,
                );
            }
        }

        WidgetKind::IrlCameraWidget { show_signal_badge } => {
            if let Some(tid) = stage.irl_texture {
                painter.image(tid, wr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                let msg = if stage.irl.active_fallback {
                    "IRL SIGNAL LOW — RECONNECTING..."
                } else {
                    "IRL MOBILE CAMERA — START SRT OR SCAN /irl-cam QR"
                };
                painter.text(wr.center(), Align2::CENTER_CENTER, msg, FontId::proportional((20.0 * s).max(10.0)), spec.accent_bright);
            }
            if *show_signal_badge {
                let b = Rect::from_min_size(wr.left_top() + vec2(14.0 * s, 14.0 * s), vec2(150.0 * s, 30.0 * s));
                painter.rect_filled(b, radius(6.0 * s), Color32::from_rgba_unmultiplied(8, 10, 16, 210));
                let col = if stage.irl.connected { EMERALD } else { AMBER };
                painter.circle_filled(pos2(b.left() + 12.0 * s, b.center().y), (4.5 * s).max(2.5), col);
                painter.text(
                    pos2(b.left() + 24.0 * s, b.center().y),
                    Align2::LEFT_CENTER,
                    if stage.irl.connected { format!("IRL {:.0}k", stage.irl.bitrate_kbps) } else { "IRL WAITING".into() },
                    FontId::monospace((12.5 * s).max(7.5)),
                    TEXT_PRIMARY,
                );
            }
        }

        WidgetKind::IrlTelemetryWidget { show_signal, show_location, show_speed, custom_location, .. } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let pad = 14.0 * s;
            if stage.irl.active_fallback {
                let pulse = if stage.animations_enabled { 0.55 + 0.45 * ((time as f32) * 5.0).sin().abs() } else { 1.0 };
                painter.rect_stroke(wr, radius(spec.corner_base * s), Stroke::new((2.0 * s).max(1.2), AMBER.gamma_multiply(pulse)), StrokeKind::Inside);
                painter.text(wr.center(), Align2::CENTER_CENTER, "LOW SIGNAL — RECONNECTING...", FontId::monospace((17.0 * s).max(9.0)), AMBER);
                return;
            }
            let mut parts = Vec::new();
            if *show_signal {
                parts.push(format!("SIG {}% · {:.0}k", stage.irl.signal_quality, stage.irl.bitrate_kbps));
            }
            if *show_location {
                let loc = if !custom_location.trim().is_empty() {
                    custom_location.trim().to_string()
                } else if !stage.irl.location_label.is_empty() {
                    stage.irl.location_label.clone()
                } else {
                    "IRL Live".into()
                };
                parts.push(loc);
            }
            if *show_speed {
                parts.push(format!("{:.0} km/h", stage.irl.speed_kmh));
            }
            let sig_col = if stage.irl.signal_quality >= 60 { EMERALD } else if stage.irl.signal_quality >= 25 { AMBER } else { LIVE_RED };
            painter.circle_filled(pos2(wr.left() + pad + 4.0 * s, wr.center().y), (5.0 * s).max(2.5), sig_col);
            painter.text(
                pos2(wr.left() + pad + 18.0 * s, wr.center().y),
                Align2::LEFT_CENTER,
                parts.join("  |  "),
                FontId::monospace((15.5 * s).max(8.5)),
                TEXT_PRIMARY,
            );
        }

        WidgetKind::IrlMapWidget {
            show_trail,
            show_speed,
            show_city,
            use_osm_tiles,
            zoom_level,
            accent_color,
        } => {
            let accent = if stage.synced_accent.is_some() {
                spec.accent
            } else {
                parse_hex_color(accent_color)
            };
            let cr = radius(spec.corner_base * s);
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);

            // STRICT ANTI-DOX SAFETY: never draw map tiles or coordinates when manually hidden or inside Home Privacy Zone!
            if stage.irl_map.map_hidden || stage.irl_map.in_home_zone {
                let shield_col = if stage.irl_map.in_home_zone { EMERALD } else { AMBER };
                let title = if stage.irl_map.in_home_zone {
                    "SAFE ZONE — MAP HIDDEN"
                } else {
                    "MAP HIDDEN"
                };
                let sub = if stage.irl_map.in_home_zone {
                    "Home Privacy Zone active (Anti-Dox)"
                } else {
                    "Hidden by Streamer / Mod Producer"
                };
                painter.rect_stroke(
                    wr,
                    cr,
                    Stroke::new((2.0 * s).max(1.2), shield_col.gamma_multiply(0.85)),
                    StrokeKind::Inside,
                );
                let cx = wr.center().x;
                let cy = wr.center().y - 16.0 * s;
                let sh_r = (16.0 * s).max(9.0);
                // Crisp shield outline
                let pts = vec![
                    pos2(cx, cy - sh_r),
                    pos2(cx + sh_r * 0.85, cy - sh_r * 0.55),
                    pos2(cx + sh_r * 0.65, cy + sh_r * 0.45),
                    pos2(cx, cy + sh_r),
                    pos2(cx - sh_r * 0.65, cy + sh_r * 0.45),
                    pos2(cx - sh_r * 0.85, cy - sh_r * 0.55),
                ];
                painter.add(egui::Shape::convex_polygon(pts.clone(), shield_col.gamma_multiply(0.18), Stroke::NONE));
                painter.add(egui::Shape::closed_line(pts, Stroke::new((2.0 * s).max(1.2), shield_col)));
                painter.text(
                    pos2(cx, wr.center().y + 12.0 * s),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::monospace((14.5 * s).max(8.5)),
                    shield_col,
                );
                painter.text(
                    pos2(cx, wr.center().y + 30.0 * s),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::proportional((11.5 * s).max(7.0)),
                    TEXT_MUTED,
                );
                return;
            }

            let inner = wr.shrink((4.0 * s).max(2.0));
            let map_painter = painter.with_clip_rect(inner);
            if *use_osm_tiles {
                if let Some(tid) = stage.irl_map.tile_texture {
                    map_painter.image(
                        tid,
                        inner,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(235, 240, 250, (235.0 * op) as u8),
                    );
                } else {
                    paint_procedural_radar_map(&map_painter, inner, s, accent, time, stage.animations_enabled);
                }
            } else {
                paint_procedural_radar_map(&map_painter, inner, s, accent, time, stage.animations_enabled);
            }

            // Optional GPS breadcrumb trail around current point
            let eff_zoom = if stage.irl_map.coarse_zoom {
                (*zoom_level).min(13)
            } else {
                *zoom_level
            };
            let deg_span = (360.0 / (2.0_f64.powi(eff_zoom as i32))).max(0.002);
            if *show_trail && stage.irl_map.trail.len() >= 2 && stage.irl_map.has_fix {
                let mut pts = Vec::with_capacity(stage.irl_map.trail.len());
                for &(tlat, tlon) in &stage.irl_map.trail {
                    let dx = ((tlon - stage.irl_map.lon) / deg_span) as f32 * inner.width();
                    let dy = ((stage.irl_map.lat - tlat) / deg_span) as f32 * inner.height();
                    pts.push(pos2(inner.center().x + dx, inner.center().y + dy));
                }
                map_painter.add(egui::Shape::line(
                    pts,
                    Stroke::new((3.0 * s).max(1.5), accent.gamma_multiply(0.85)),
                ));
            }

            // Pulsing live location pin at center
            let pulse = if stage.animations_enabled {
                0.5 + 0.5 * ((time as f32) * 3.0).sin()
            } else {
                0.4
            };
            map_painter.circle_filled(
                inner.center(),
                (14.0 * s + 7.0 * s * pulse).max(6.0),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (65.0 * (1.0 - pulse * 0.6)) as u8),
            );
            map_painter.circle_filled(inner.center(), (6.0 * s).max(3.5), accent);
            map_painter.circle_stroke(inner.center(), (6.0 * s).max(3.5), Stroke::new((2.0 * s).max(1.0), Color32::WHITE));

            // Top-right coarse/live GPS pill
            let pill_txt = if stage.irl_map.has_fix {
                if stage.irl_map.coarse_zoom { "GPS · COARSE" } else { "GPS LIVE" }
            } else {
                "WAITING GPS"
            };
            let tr = Rect::from_min_size(
                pos2(inner.right() - 108.0 * s, inner.top() + 8.0 * s),
                vec2(100.0 * s, 22.0 * s),
            );
            map_painter.rect_filled(tr, radius(5.0 * s), Color32::from_rgba_unmultiplied(6, 9, 14, 210));
            map_painter.text(
                tr.center(),
                Align2::CENTER_CENTER,
                pill_txt,
                FontId::monospace((10.5 * s).max(6.5)),
                if stage.irl_map.has_fix { EMERALD } else { AMBER },
            );

            // Bottom frosted info bar (city + speed)
            if *show_city || *show_speed {
                let bar = Rect::from_min_max(
                    pos2(inner.left() + 6.0 * s, inner.bottom() - 32.0 * s),
                    pos2(inner.right() - 6.0 * s, inner.bottom() - 6.0 * s),
                );
                map_painter.rect_filled(bar, radius(6.0 * s), Color32::from_rgba_unmultiplied(6, 9, 14, 215));
                if *show_city {
                    let c = if !stage.irl_map.city.trim().is_empty() {
                        stage.irl_map.city.as_str()
                    } else if stage.irl_map.has_fix {
                        "Approximate Area"
                    } else {
                        "Share GPS from Phone"
                    };
                    map_painter.text(
                        pos2(bar.left() + 10.0 * s, bar.center().y),
                        Align2::LEFT_CENTER,
                        c,
                        FontId::proportional((12.5 * s).max(7.5)),
                        TEXT_PRIMARY,
                    );
                }
                if *show_speed {
                    map_painter.text(
                        pos2(bar.right() - 10.0 * s, bar.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{:.0} km/h", stage.irl_map.speed_kmh),
                        FontId::monospace((12.0 * s).max(7.5)),
                        spec.accent_bright,
                    );
                }
            }
        }

        WidgetKind::HeartRateWidget {
            show_sparkline,
            show_label,
            label,
            warn_bpm,
            high_bpm,
            accent_color,
        } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let bpm = if stage.heart_rate.bpm > 0 {
                stage.heart_rate.bpm
            } else {
                78
            };
            let base_col = if stage.synced_accent.is_some() {
                spec.accent_bright
            } else {
                parse_hex_color(accent_color)
            };
            let hr_col = if bpm >= *high_bpm {
                LIVE_RED
            } else if bpm >= *warn_bpm {
                AMBER
            } else if stage.heart_rate.connected {
                Color32::from_rgb(0xFF, 0x3B, 0x6B)
            } else {
                base_col
            };

            // Lub-dub double heartbeat animation synced to actual BPM!
            let beat_scale = if stage.animations_enabled {
                let hz = (bpm as f32 / 60.0).clamp(0.5, 4.0);
                let phase = ((time as f32) * hz).fract();
                let lub = (-((phase - 0.12) / 0.06).powi(2)).exp();
                let dub = 0.65 * (-((phase - 0.28) / 0.055).powi(2)).exp();
                1.0 + 0.26 * (lub + dub)
            } else {
                1.0
            };

            let pad = 16.0 * s;
            let heart_cx = wr.left() + pad + 18.0 * s;
            let heart_cy = wr.center().y;
            let hr_size = (13.0 * s * beat_scale).max(7.0);
            paint_vector_heart(painter, pos2(heart_cx, heart_cy), hr_size, hr_col);

            // High BPM pulsing border warning glow
            if bpm >= *high_bpm {
                let glow = 0.45 + 0.55 * (beat_scale - 1.0) / 0.26;
                painter.rect_stroke(
                    wr,
                    radius(spec.corner_base * s),
                    Stroke::new((2.2 * s).max(1.2), LIVE_RED.gamma_multiply(glow.clamp(0.3, 1.0))),
                    StrokeKind::Inside,
                );
            }

            let bpm_x = heart_cx + 28.0 * s;
            let bpm_str = if stage.heart_rate.bpm > 0 {
                format!("{}", stage.heart_rate.bpm)
            } else {
                "--".to_string()
            };
            painter.text(
                pos2(bpm_x, wr.center().y - if *show_label { 6.0 * s } else { 0.0 }),
                Align2::LEFT_CENTER,
                bpm_str,
                FontId::monospace((30.0 * s).max(14.0)),
                TEXT_PRIMARY,
            );
            if *show_label {
                let lbl = if label.trim().is_empty() { "BPM" } else { label.trim() };
                painter.text(
                    pos2(bpm_x, wr.center().y + 18.0 * s),
                    Align2::LEFT_CENTER,
                    lbl,
                    FontId::monospace((11.0 * s).max(6.5)),
                    hr_col,
                );
            }

            // Optional mini live BPM sparkline waveform on right half
            if *show_sparkline && wr.width() >= 190.0 * s {
                let sp_r = Rect::from_min_max(
                    pos2(bpm_x + 74.0 * s, wr.top() + 14.0 * s),
                    pos2(wr.right() - 12.0 * s, wr.bottom() - 14.0 * s),
                );
                if sp_r.width() > 30.0 * s {
                    painter.rect_filled(sp_r, radius(4.0 * s), Color32::from_rgba_unmultiplied(0, 0, 0, 65));
                    let samples = &stage.heart_rate.history;
                    if samples.len() >= 2 {
                        let min_v = samples.iter().copied().min().unwrap_or(50).saturating_sub(8) as f32;
                        let max_v = (samples.iter().copied().max().unwrap_or(120) + 8).max(min_v as u16 + 20) as f32;
                        let step = sp_r.width() / (samples.len() - 1) as f32;
                        let pts: Vec<Pos2> = samples
                            .iter()
                            .enumerate()
                            .map(|(i, &v)| {
                                let nx = sp_r.left() + i as f32 * step;
                                let ny = sp_r.bottom() - ((v as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0) * sp_r.height();
                                pos2(nx, ny)
                            })
                            .collect();
                        painter.add(egui::Shape::line(pts, Stroke::new((2.0 * s).max(1.2), hr_col)));
                    } else {
                        // Subtle resting ECG line when awaiting samples
                        let mid = sp_r.center().y;
                        let ecg = vec![
                            pos2(sp_r.left() + 4.0 * s, mid),
                            pos2(sp_r.left() + sp_r.width() * 0.35, mid),
                            pos2(sp_r.left() + sp_r.width() * 0.45, mid - sp_r.height() * 0.35),
                            pos2(sp_r.left() + sp_r.width() * 0.55, mid + sp_r.height() * 0.30),
                            pos2(sp_r.left() + sp_r.width() * 0.65, mid),
                            pos2(sp_r.right() - 4.0 * s, mid),
                        ];
                        painter.add(egui::Shape::line(ecg, Stroke::new((1.6 * s).max(1.0), hr_col.gamma_multiply(0.65))));
                    }
                }
            }
        }

        WidgetKind::VideoWidget { path, loop_video, speed, chroma_key_enabled, .. } => {
            let cr = w.style.corner_radius.map(|r| radius(r * s)).unwrap_or_else(|| radius(spec.corner_base * s));
            if let Some(tid) = stage.video_texture {
                let u0 = w.style.crop_left.clamp(0.0, 0.45);
                let u1 = (1.0 - w.style.crop_right.clamp(0.0, 0.45)).max(u0 + 0.05);
                let v0 = w.style.crop_top.clamp(0.0, 0.45);
                let v1 = (1.0 - w.style.crop_bottom.clamp(0.0, 0.45)).max(v0 + 0.05);
                let uv = if w.style.flip_h {
                    Rect::from_min_max(pos2(u1, v0), pos2(u0, v1))
                } else {
                    Rect::from_min_max(pos2(u0, v0), pos2(u1, v1))
                };
                painter.image(tid, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                let fname = std::path::Path::new(path.as_str())
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Pick .mp4 / .webm / .mov / .gif".into());
                painter.text(
                    pos2(wr.center().x, wr.center().y - 10.0 * s),
                    Align2::CENTER_CENTER,
                    format!("VIDEO LAYER · {fname}"),
                    FontId::proportional((15.0 * s).max(8.5)),
                    spec.accent_bright,
                );
                let flags = format!(
                    "{} · {:.1}x{}",
                    if *loop_video { "LOOP" } else { "ONCE" },
                    speed,
                    if *chroma_key_enabled { " · CHROMA KEY" } else { "" }
                );
                painter.text(
                    pos2(wr.center().x, wr.center().y + 12.0 * s),
                    Align2::CENTER_CENTER,
                    flags,
                    FontId::monospace((11.5 * s).max(7.0)),
                    TEXT_MUTED,
                );
            }
            if !*chroma_key_enabled && w.style.border_width > 0.2 {
                painter.rect_stroke(wr, cr, Stroke::new((w.style.border_width * s).max(1.0), parse_hex_color(&w.style.border_color)), StrokeKind::Inside);
            }
        }

        WidgetKind::YouTubeWidget { url, title, queue, playing, vod_exclude, audio_only_card, .. } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            let pad = 12.0 * s;
            let yt_red = Color32::from_rgb(0xFF, 0x00, 0x33);
            let thumb_w = if *audio_only_card { 58.0 * s } else { 96.0 * s };
            let thumb_r = Rect::from_min_size(
                pos2(wr.left() + pad, wr.top() + pad),
                vec2(thumb_w, (wr.height() - pad * 2.0).max(24.0)),
            );
            painter.rect_filled(thumb_r, radius(6.0 * s), Color32::from_rgb(24, 14, 18));
            painter.rect_stroke(thumb_r, radius(6.0 * s), Stroke::new(1.0_f32, yt_red.gamma_multiply(0.75)), StrokeKind::Inside);

            // Animated 5-bar music equalizer inside YouTube card!
            let bars = 5usize;
            let bw = (thumb_r.width() - 16.0 * s) / (bars as f32 * 1.5);
            for bi in 0..bars {
                let phase = (time as f32) * (4.0 + bi as f32 * 1.3) + bi as f32 * 0.9;
                let h_frac = if *playing && stage.animations_enabled {
                    0.22 + 0.68 * (0.5 + 0.5 * phase.sin())
                } else {
                    0.20
                };
                let bh = (thumb_r.height() * 0.62) * h_frac;
                let bx = thumb_r.left() + 8.0 * s + bi as f32 * (bw * 1.5);
                let br = Rect::from_min_max(
                    pos2(bx, thumb_r.bottom() - 8.0 * s - bh),
                    pos2(bx + bw, thumb_r.bottom() - 8.0 * s),
                );
                painter.rect_filled(br, CornerRadius::same(2), yt_red);
            }

            let tx = thumb_r.right() + 12.0 * s;
            let shown_title = if !title.trim().is_empty() {
                title.clone()
            } else if !url.trim().is_empty() {
                url.chars().take(34).collect::<String>()
            } else {
                "Paste YouTube URL in Inspector".to_string()
            };
            painter.text(
                pos2(tx, wr.top() + pad + 10.0 * s),
                Align2::LEFT_CENTER,
                if *playing { "YOUTUBE PLAYING" } else { "YOUTUBE PAUSED" },
                FontId::monospace((10.5 * s).max(6.5)),
                yt_red,
            );
            painter.text(
                pos2(tx, wr.center().y + 2.0 * s),
                Align2::LEFT_CENTER,
                shown_title,
                FontId::proportional((16.0 * s).max(9.0)),
                TEXT_PRIMARY,
            );
            let sub = format!(
                "{}  ·  Queue: {}",
                if *vod_exclude { "VOD-SAFE (No DMCA)" } else { "In VOD" },
                queue.len()
            );
            painter.text(
                pos2(tx, wr.bottom() - pad - 8.0 * s),
                Align2::LEFT_CENTER,
                sub,
                FontId::monospace((10.5 * s).max(6.5)),
                if *vod_exclude { EMERALD } else { AMBER },
            );
        }

        WidgetKind::ShapeWidget { fill_color, gradient_end_color, use_gradient, corner_radius, border_color, border_width } => {
            let c1 = parse_hex_color(fill_color);
            let c2 = parse_hex_color(gradient_end_color);
            let cr = radius((*corner_radius) * s);
            let a = (255.0 * op) as u8;
            if *use_gradient {
                let mut mesh = egui::Mesh::default();
                let col1 = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), a);
                let col2 = Color32::from_rgba_unmultiplied(c2.r(), c2.g(), c2.b(), a);
                mesh.colored_vertex(wr.left_top(), col1);
                mesh.colored_vertex(wr.right_top(), col2);
                mesh.colored_vertex(wr.right_bottom(), col2);
                mesh.colored_vertex(wr.left_bottom(), col1);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(egui::Shape::mesh(mesh));

                // Lightweight procedural animated studio backdrop for full-canvas scenes (Starting Soon / BRB / Ending)
                if w.width >= 1500.0 && w.height >= 850.0 {
                    let bc = parse_hex_color(border_color);
                    let drift = if stage.animations_enabled {
                        ((time as f32) * 0.25).sin() * 24.0 * s
                    } else {
                        0.0
                    };
                    // Subtle architectural hairline grid
                    let step = (96.0 * s).max(28.0);
                    let grid_col = Color32::from_rgba_unmultiplied(bc.r(), bc.g(), bc.b(), (18.0 * op) as u8);
                    let mut gx = wr.left() + step;
                    while gx < wr.right() {
                        painter.vline(gx, wr.y_range(), Stroke::new(1.0_f32, grid_col));
                        gx += step;
                    }
                    let mut gy = wr.top() + step;
                    while gy < wr.bottom() {
                        painter.hline(wr.x_range(), gy, Stroke::new(1.0_f32, grid_col));
                        gy += step;
                    }
                    // Soft diagonal geometric accent beams (low-CPU vector painter math)
                    let beam_col = Color32::from_rgba_unmultiplied(bc.r(), bc.g(), bc.b(), (42.0 * op) as u8);
                    painter.line_segment(
                        [pos2(wr.left() + 60.0 * s + drift, wr.bottom()), pos2(wr.left() + 520.0 * s + drift, wr.top())],
                        Stroke::new((3.0 * s).max(1.5), beam_col),
                    );
                    painter.line_segment(
                        [pos2(wr.right() - 480.0 * s - drift, wr.bottom()), pos2(wr.right() - 40.0 * s - drift, wr.top())],
                        Stroke::new((2.0 * s).max(1.2), beam_col),
                    );
                    // Crisp top accent hairline bar
                    painter.hline(
                        wr.x_range(),
                        wr.top() + (2.0 * s).max(1.0),
                        Stroke::new((3.0 * s).max(1.5), Color32::from_rgba_unmultiplied(bc.r(), bc.g(), bc.b(), (185.0 * op) as u8)),
                    );
                }
            } else {
                painter.rect_filled(wr, cr, Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), a));
            }
            if *border_width > 0.2 {
                let bc = parse_hex_color(border_color);
                painter.rect_stroke(wr, cr, Stroke::new((*border_width * s).max(1.0), bc), StrokeKind::Inside);
            }
        }

        WidgetKind::BrowserSourceWidget { url, width_px, height_px, muted, .. } => {
            paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
            painter.text(
                pos2(wr.center().x, wr.center().y - 12.0 * s),
                Align2::CENTER_CENTER,
                "WEB / BROWSER SOURCE",
                FontId::monospace((13.0 * s).max(8.0)),
                spec.accent_bright,
            );
            let shown = if url.trim().is_empty() {
                "Set URL in Inspector (Zero Chromium overhead when idle)"
            } else {
                url.trim()
            };
            painter.text(
                pos2(wr.center().x, wr.center().y + 10.0 * s),
                Align2::CENTER_CENTER,
                shown.chars().take(44).collect::<String>(),
                FontId::proportional((12.0 * s).max(7.5)),
                TEXT_MUTED,
            );
            painter.text(
                pos2(wr.right() - 10.0 * s, wr.bottom() - 10.0 * s),
                Align2::RIGHT_BOTTOM,
                format!("{}x{}{}", width_px, height_px, if *muted { " · MUTED" } else { "" }),
                FontId::monospace((10.0 * s).max(6.5)),
                TEXT_MUTED,
            );
        }

        WidgetKind::GuestCamWidget { guest_label, show_badge, rounded } => {
            let cr = if *rounded { radius(12.0 * s) } else { CornerRadius::ZERO };
            if let Some(tid) = stage.guest_texture {
                painter.image(tid, wr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
                painter.rect_stroke(wr, cr, Stroke::new((2.2 * s).max(1.2), spec.accent), StrokeKind::Inside);
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                painter.text(
                    pos2(wr.center().x, wr.center().y - 8.0 * s),
                    Align2::CENTER_CENTER,
                    format!("GUEST CAM · {}", guest_label.to_uppercase()),
                    FontId::proportional((16.0 * s).max(9.0)),
                    spec.accent_bright,
                );
                painter.text(
                    pos2(wr.center().x, wr.center().y + 14.0 * s),
                    Align2::CENTER_CENTER,
                    "Share 1-Click /guest Invite Link from Dashboard or Remote",
                    FontId::proportional((12.0 * s).max(7.0)),
                    TEXT_MUTED,
                );
            }
            if *show_badge {
                let b = Rect::from_min_size(pos2(wr.left() + 10.0 * s, wr.bottom() - 30.0 * s), vec2(124.0 * s, 22.0 * s));
                painter.rect_filled(b, radius(5.0 * s), Color32::from_rgba_unmultiplied(6, 9, 14, 210));
                painter.text(b.center(), Align2::CENTER_CENTER, guest_label, FontId::monospace((11.5 * s).max(7.0)), TEXT_PRIMARY);
            }
        }

        WidgetKind::DisplayCapture { monitor_index, capture_cursor } => {
            let u0 = flt_crop[2];
            let u1 = (1.0 - flt_crop[3]).max(u0 + 0.05);
            let v0 = flt_crop[0];
            let v1 = (1.0 - flt_crop[1]).max(v0 + 0.05);
            let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
            if let Some(tid) = stage.preview_texture {
                painter.image(tid, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
            } else {
                painter.rect_filled(wr, cr_override, Color32::from_rgba_unmultiplied(12, 13, 18, alpha_u8));
                painter.rect_stroke(wr, cr_override, Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x28, 0x32)), StrokeKind::Inside);
                painter.text(
                    pos2(wr.center().x, wr.center().y - 8.0 * s),
                    Align2::CENTER_CENTER,
                    format!("DISPLAY {} CAPTURE", monitor_index + 1),
                    FontId::monospace((18.0 * s).max(9.5)),
                    TEXT_PRIMARY,
                );
                painter.text(
                    pos2(wr.center().x, wr.center().y + 14.0 * s),
                    Align2::CENTER_CENTER,
                    if *capture_cursor { "Live Desktop Layer · Cursor ON" } else { "Live Desktop Layer · Cursor OFF" },
                    FontId::proportional((12.0 * s).max(7.5)),
                    TEXT_MUTED,
                );
            }
        }

        WidgetKind::WindowCapture { title, exe_name, .. } => {
            let u0 = flt_crop[2];
            let u1 = (1.0 - flt_crop[3]).max(u0 + 0.05);
            let v0 = flt_crop[0];
            let v1 = (1.0 - flt_crop[1]).max(v0 + 0.05);
            let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
            if let Some(tid) = stage.preview_texture {
                painter.image(tid, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                let label = if !title.trim().is_empty() { title.as_str() } else if !exe_name.trim().is_empty() { exe_name.as_str() } else { "Pick Window in Properties" };
                painter.text(pos2(wr.center().x, wr.center().y - 8.0 * s), Align2::CENTER_CENTER, "WINDOW CAPTURE", FontId::monospace((13.0 * s).max(8.0)), spec.accent_bright);
                painter.text(pos2(wr.center().x, wr.center().y + 12.0 * s), Align2::CENTER_CENTER, label.chars().take(36).collect::<String>(), FontId::proportional((14.0 * s).max(8.0)), TEXT_PRIMARY);
            }
        }

        WidgetKind::GameCapture { mode, window_title, exe_name, capture_audio, .. } => {
            let u0 = flt_crop[2];
            let u1 = (1.0 - flt_crop[3]).max(u0 + 0.05);
            let v0 = flt_crop[0];
            let v1 = (1.0 - flt_crop[1]).max(v0 + 0.05);
            let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
            if let Some(tid) = stage.preview_texture {
                painter.image(tid, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                let audio_tag = if *capture_audio { " · Audio" } else { "" };
                let sub = match mode {
                    streamox_core::GameCaptureMode::AnyFullscreen => {
                        format!("Capture any fullscreen application{audio_tag}")
                    }
                    streamox_core::GameCaptureMode::ForegroundHotkey => {
                        format!("Capture foreground window with hotkey{audio_tag}")
                    }
                    streamox_core::GameCaptureMode::SpecificWindow => {
                        if !exe_name.trim().is_empty() && !window_title.trim().is_empty() {
                            format!("[{exe_name}]: {window_title}{audio_tag}")
                        } else if !exe_name.trim().is_empty() {
                            format!("[{exe_name}]{audio_tag}")
                        } else {
                            "Select window in Properties".to_string()
                        }
                    }
                };
                painter.text(pos2(wr.center().x, wr.center().y - 8.0 * s), Align2::CENTER_CENTER, "GAME CAPTURE", FontId::monospace((15.0 * s).max(8.5)), spec.accent_bright);
                painter.text(pos2(wr.center().x, wr.center().y + 14.0 * s), Align2::CENTER_CENTER, sub, FontId::proportional((12.5 * s).max(7.5)), TEXT_MUTED);
            }
        }

        WidgetKind::NestedScene { target_scene_id } => {
            if let Some(nested) = stage.nested_scenes.iter().find(|sc| sc.id == *target_scene_id) {
                let ns = wr.width() / nested.canvas_width.max(1.0);
                let clip = painter.with_clip_rect(wr);
                for nw in &nested.widgets {
                    if !nw.visible || matches!(nw.kind, WidgetKind::NestedScene { .. }) {
                        continue;
                    }
                    let nwr = Rect::from_min_size(
                        wr.min + vec2(nw.x * ns, nw.y * ns),
                        vec2(nw.width * ns, nw.height * ns),
                    );
                    render_widget(ctx, &clip, nw, nwr, ns, messages, show_placeholders, false, stage, spec, media);
                }
                if edit_mode {
                    painter.rect_stroke(wr, CornerRadius::ZERO, Stroke::new(1.0_f32, spec.accent.gamma_multiply(0.55)), StrokeKind::Inside);
                }
            } else if edit_mode {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                painter.text(wr.center(), Align2::CENTER_CENTER, "NESTED SCENE — Select target scene", FontId::monospace((13.0 * s).max(8.0)), TEXT_MUTED);
            }
        }

        WidgetKind::ImageSlideshow { paths, slide_duration_secs, transition_secs, .. } => {
            if paths.is_empty() {
                if edit_mode {
                    paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                    painter.text(wr.center(), Align2::CENTER_CENTER, "IMAGE SLIDESHOW — Add images in Properties", FontId::proportional((13.5 * s).max(8.0)), TEXT_MUTED);
                }
            } else {
                let dur = slide_duration_secs.max(0.5) as f64;
                let total_cycle = time / dur;
                let idx = (total_cycle.floor() as usize) % paths.len();
                let frac = total_cycle.fract() as f32;
                let next_idx = (idx + 1) % paths.len();
                let xfade_frac = (transition_secs.clamp(0.0, 2.0) / dur as f32).clamp(0.0, 0.5);
                let uv = Rect::from_min_max(
                    pos2(flt_crop[2], flt_crop[0]),
                    pos2((1.0 - flt_crop[3]).max(flt_crop[2] + 0.05), (1.0 - flt_crop[1]).max(flt_crop[0] + 0.05)),
                );
                if let Some((tid, _)) = media.get_or_load(ctx, &paths[idx], time) {
                    painter.image(tid, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8));
                }
                if paths.len() > 1 && xfade_frac > 0.01 && frac > (1.0 - xfade_frac) {
                    let blend_t = ((frac - (1.0 - xfade_frac)) / xfade_frac).clamp(0.0, 1.0);
                    if let Some((tid2, _)) = media.get_or_load(ctx, &paths[next_idx], time) {
                        painter.image(tid2, wr, uv, Color32::from_rgba_unmultiplied(255, 255, 255, (alpha_u8 as f32 * blend_t) as u8));
                    }
                }
            }
        }

        WidgetKind::AudioInputSource { device_name, muted, .. }
        | WidgetKind::AudioOutputSource { device_name, muted, .. } => {
            // Audio-only source: invisible on live output; subtle badge only when selected/editing
            if edit_mode {
                painter.rect_filled(wr, cr_override, Color32::from_rgba_unmultiplied(16, 17, 22, 170));
                painter.rect_stroke(wr, cr_override, Stroke::new(1.0_f32, if *muted { LIVE_RED } else { spec.accent }), StrokeKind::Inside);
                let txt = format!("{} · {}", w.kind.badge_name(), if device_name.is_empty() { "Default" } else { device_name });
                painter.text(wr.center(), Align2::CENTER_CENTER, txt, FontId::monospace((11.5 * s).max(7.5)), if *muted { LIVE_RED } else { TEXT_MUTED });
            }
        }

        WidgetKind::AppAudioSource { app_name, muted, vod_track, .. } => {
            if edit_mode {
                painter.rect_filled(wr, cr_override, Color32::from_rgba_unmultiplied(16, 17, 22, 170));
                painter.rect_stroke(wr, cr_override, Stroke::new(1.0_f32, if *muted { LIVE_RED } else { EMERALD }), StrokeKind::Inside);
                let tag = if *vod_track { "VOD ON" } else { "NO VOD" };
                let txt = format!("APP AUDIO · {} ({tag})", if app_name.is_empty() { "Pick App" } else { app_name });
                painter.text(wr.center(), Align2::CENTER_CENTER, txt, FontId::monospace((11.5 * s).max(7.5)), if *muted { LIVE_RED } else { TEXT_MUTED });
            }
        }

        WidgetKind::ReplayWidget { speed, show_badge, accent_color, .. } => {
            let accent = if stage.synced_accent.is_some() { spec.accent } else { parse_hex_color(accent_color) };
            let cr = radius(spec.corner_base * s);
            if stage.replay.active {
                let fa = (stage.replay.fade_alpha * op).clamp(0.0, 1.0);
                let a_u8 = (fa * 255.0) as u8;
                painter.rect_filled(wr, cr, Color32::from_rgba_unmultiplied(8, 10, 15, a_u8));
                if let Some(tid) = stage.replay.texture {
                    painter.image(
                        tid,
                        wr.shrink((2.0 * s).max(1.0)),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, a_u8),
                    );
                }
                painter.rect_stroke(wr, cr, Stroke::new((2.5 * s).max(1.5), accent.gamma_multiply(fa)), StrokeKind::Inside);
                if *show_badge {
                    let b = Rect::from_min_size(wr.left_top() + vec2(12.0 * s, 12.0 * s), vec2(158.0 * s, 30.0 * s));
                    painter.rect_filled(b, radius(5.0 * s), Color32::from_rgba_unmultiplied(10, 12, 18, (220.0 * fa) as u8));
                    painter.rect_stroke(b, radius(5.0 * s), Stroke::new(1.2_f32, accent.gamma_multiply(fa)), StrokeKind::Inside);
                    let pulse = 0.55 + 0.45 * ((time as f32) * 5.0).sin().abs();
                    painter.circle_filled(pos2(b.left() + 12.0 * s, b.center().y), (4.5 * s).max(2.5), LIVE_RED.gamma_multiply(pulse * fa));
                    let spd = if stage.replay.speed > 0.05 { stage.replay.speed } else { *speed };
                    painter.text(
                        pos2(b.left() + 24.0 * s, b.center().y),
                        Align2::LEFT_CENTER,
                        format!("REPLAY {spd:.2}x"),
                        FontId::monospace((12.5 * s).max(8.0)),
                        Color32::from_rgba_unmultiplied(245, 248, 255, a_u8),
                    );
                }
                // Progress bar along bottom edge
                let bar_h = (5.0 * s).max(3.0);
                let track = Rect::from_min_max(pos2(wr.left(), wr.bottom() - bar_h), wr.max);
                painter.rect_filled(track, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(20, 22, 30, a_u8));
                let fill_w = track.width() * stage.replay.progress.clamp(0.0, 1.0);
                painter.rect_filled(
                    Rect::from_min_size(track.min, vec2(fill_w, bar_h)),
                    CornerRadius::ZERO,
                    accent.gamma_multiply(fa),
                );
            } else if edit_mode || show_placeholders {
                paint_glass_card_animated(painter, wr, s, op * 0.85, spec, time, stage.animations_enabled);
                painter.rect_stroke(wr, cr, Stroke::new((1.5 * s).max(1.0), accent.gamma_multiply(0.7)), StrokeKind::Inside);
                painter.text(
                    pos2(wr.center().x, wr.center().y - 10.0 * s),
                    Align2::CENTER_CENTER,
                    format!("INSTANT REPLAY ({speed:.2}x)"),
                    FontId::monospace((16.0 * s).max(9.0)),
                    accent,
                );
                painter.text(
                    pos2(wr.center().x, wr.center().y + 14.0 * s),
                    Align2::CENTER_CENTER,
                    "Press F9 or click Instant Replay to play last 10–20s live!",
                    FontId::proportional((12.5 * s).max(7.5)),
                    TEXT_MUTED,
                );
            }
        }

        WidgetKind::AudioVisualizerWidget { source, bar_count, accent_color, mirror_bars } => {
            let accent = if stage.synced_accent.is_some() { spec.accent } else { parse_hex_color(accent_color) };
            paint_glass_card_animated(painter, wr, s, op * 0.82, spec, time, stage.animations_enabled);
            let lvl = if source.eq_ignore_ascii_case("desktop") {
                stage.desktop_level_norm
            } else {
                stage.mic_level_norm
            };
            let bars = (*bar_count).clamp(8, 36);
            let pad_x = 12.0 * s;
            let pad_y = 10.0 * s;
            let inner = Rect::from_min_max(
                pos2(wr.left() + pad_x, wr.top() + pad_y),
                pos2(wr.right() - pad_x, wr.bottom() - pad_y),
            );
            let step = inner.width() / bars as f32;
            let bw = (step * 0.68).max(2.0);
            for i in 0..bars {
                let norm_pos = i as f32 / (bars.saturating_sub(1).max(1)) as f32;
                let center_bell = 1.0 - (norm_pos - 0.5).abs() * 1.15;
                let wave = if stage.animations_enabled {
                    0.5 + 0.5 * ((time as f32) * (6.0 + (i % 7) as f32 * 1.4) + i as f32 * 0.7).sin()
                } else {
                    0.6
                };
                let energy = (lvl * (0.45 + 0.55 * wave) * center_bell.max(0.25)).clamp(0.05, 1.0);
                let bx = inner.left() + i as f32 * step + (step - bw) * 0.5;
                let col = if energy > 0.82 { LIVE_RED } else if energy > 0.62 { AMBER } else { accent };
                if *mirror_bars {
                    let half_h = (inner.height() * 0.48 * energy).max(2.0);
                    let r = Rect::from_min_max(
                        pos2(bx, inner.center().y - half_h),
                        pos2(bx + bw, inner.center().y + half_h),
                    );
                    painter.rect_filled(r, CornerRadius::same(2), col);
                } else {
                    let bh = (inner.height() * energy).max(3.0);
                    let r = Rect::from_min_max(pos2(bx, inner.bottom() - bh), pos2(bx + bw, inner.bottom()));
                    painter.rect_filled(r, CornerRadius::same(2), col);
                }
            }
        }

        WidgetKind::MiniGameWidget { accent_color, .. } => {
            let accent = if stage.synced_accent.is_some() { spec.accent } else { parse_hex_color(accent_color) };
            let cr = radius(spec.corner_base * s);
            let mode = stage.minigame.mode.as_str();
            if mode == "none" || mode.is_empty() {
                if edit_mode || show_placeholders {
                    paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                    painter.text(
                        pos2(wr.center().x, wr.center().y - 10.0 * s),
                        Align2::CENTER_CENTER,
                        "CHAT MINI-GAME STAGE",
                        FontId::monospace((16.0 * s).max(9.0)),
                        accent,
                    );
                    painter.text(
                        pos2(wr.center().x, wr.center().y + 14.0 * s),
                        Align2::CENTER_CENTER,
                        "Start Chat Race, Live Trivia, or Boss Fight from Dashboard / Mobile Remote",
                        FontId::proportional((12.0 * s).max(7.5)),
                        TEXT_MUTED,
                    );
                }
            } else {
                paint_glass_card_animated(painter, wr, s, op, spec, time, stage.animations_enabled);
                let pad = 14.0 * s;
                // Header strip
                painter.text(
                    pos2(wr.left() + pad, wr.top() + pad + 8.0 * s),
                    Align2::LEFT_CENTER,
                    &stage.minigame.headline,
                    FontId::monospace((15.0 * s).max(8.5)),
                    accent,
                );
                painter.text(
                    pos2(wr.right() - pad, wr.top() + pad + 8.0 * s),
                    Align2::RIGHT_CENTER,
                    format!("{:.0}s", stage.minigame.remaining_secs.ceil()),
                    FontId::monospace((14.0 * s).max(8.0)),
                    AMBER,
                );

                let body_top = wr.top() + 38.0 * s;
                let body = Rect::from_min_max(
                    pos2(wr.left() + pad, body_top),
                    pos2(wr.right() - pad, wr.bottom() - pad),
                );

                match mode {
                    "race" => {
                        // Draw finish line on right
                        let finish_x = body.right() - 16.0 * s;
                        painter.vline(finish_x, body.top()..=body.bottom(), Stroke::new((2.0 * s).max(1.0), GOLD));
                        let racers = &stage.minigame.racers;
                        if racers.is_empty() {
                            painter.text(
                                body.center(),
                                Align2::CENTER_CENTER,
                                "Type !join in Twitch / Kick / YT chat to spawn your racer!",
                                FontId::proportional((15.0 * s).max(8.5)),
                                TEXT_MUTED,
                            );
                        } else {
                            let shown = racers.len().min(7);
                            let lane_h = (body.height() / shown as f32).min(34.0 * s);
                            for (i, r) in racers.iter().take(shown).enumerate() {
                                let ly = body.top() + i as f32 * lane_h + lane_h * 0.5;
                                painter.hline(body.left()..=finish_x, ly, Stroke::new(1.0_f32, BORDER));
                                let rx = body.left() + r.progress.clamp(0.0, 1.0) * (finish_x - body.left() - 16.0 * s);
                                let rc = parse_hex_color(&r.color_hex);
                                let dot_r = Rect::from_center_size(pos2(rx + 8.0 * s, ly), vec2(16.0 * s, 12.0 * s));
                                painter.rect_filled(dot_r, CornerRadius::same(2), rc);
                                painter.text(
                                    pos2(rx + 20.0 * s, ly),
                                    Align2::LEFT_CENTER,
                                    &r.user,
                                    FontId::proportional((12.0 * s).max(7.5)),
                                    TEXT_PRIMARY,
                                );
                            }
                        }
                        if !stage.minigame.podium.is_empty() {
                            painter.text(
                                pos2(body.center().x, body.bottom() - 8.0 * s),
                                Align2::CENTER_CENTER,
                                format!("PODIUM: {}", stage.minigame.podium.join(" · ")),
                                FontId::monospace((12.0 * s).max(7.5)),
                                GOLD_BRIGHT,
                            );
                        }
                    }
                    "trivia" => {
                        painter.text(
                            pos2(body.left(), body.top() + 12.0 * s),
                            Align2::LEFT_CENTER,
                            &stage.minigame.subtext,
                            FontId::proportional((16.0 * s).max(9.0)),
                            TEXT_PRIMARY,
                        );
                        let letters = ["!A", "!B", "!C", "!D"];
                        let grid_top = body.top() + 36.0 * s;
                        let cell_w = (body.width() - 10.0 * s) * 0.5;
                        let cell_h = ((body.bottom() - grid_top - 24.0 * s) * 0.5).max(24.0 * s);
                        for i in 0..4 {
                            let col_i = (i % 2) as f32;
                            let row_i = (i / 2) as f32;
                            let cell = Rect::from_min_size(
                                pos2(body.left() + col_i * (cell_w + 10.0 * s), grid_top + row_i * (cell_h + 8.0 * s)),
                                vec2(cell_w, cell_h),
                            );
                            let is_correct = stage.minigame.trivia_reveal_idx == Some(i);
                            let bg = if is_correct {
                                EMERALD.gamma_multiply(0.28)
                            } else {
                                Color32::from_rgba_unmultiplied(18, 22, 32, 200)
                            };
                            painter.rect_filled(cell, radius(6.0 * s), bg);
                            painter.rect_stroke(
                                cell,
                                radius(6.0 * s),
                                Stroke::new(1.0_f32, if is_correct { EMERALD } else { BORDER }),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                pos2(cell.left() + 10.0 * s, cell.center().y),
                                Align2::LEFT_CENTER,
                                format!("{}  {}", letters[i], stage.minigame.trivia_choices[i]),
                                FontId::proportional((13.0 * s).max(8.0)),
                                if is_correct { EMERALD } else { TEXT_PRIMARY },
                            );
                        }
                        painter.text(
                            pos2(body.left(), body.bottom() - 6.0 * s),
                            Align2::LEFT_CENTER,
                            format!("{} viewer answer(s) locked in", stage.minigame.trivia_answer_count),
                            FontId::monospace((11.0 * s).max(7.0)),
                            TEXT_MUTED,
                        );
                    }
                    "boss" => {
                        let hp_frac = (stage.minigame.boss_hp as f32 / stage.minigame.boss_max_hp.max(1) as f32).clamp(0.0, 1.0);
                        let flash = stage.minigame.boss_hit_flash.clamp(0.0, 1.0);
                        let name_col = if flash > 0.2 { LIVE_RED } else { TEXT_PRIMARY };
                        painter.text(
                            pos2(body.center().x, body.top() + 18.0 * s),
                            Align2::CENTER_CENTER,
                            &stage.minigame.boss_name,
                            FontId::monospace((22.0 * s).max(11.0)),
                            name_col,
                        );
                        let bar = Rect::from_min_size(
                            pos2(body.left(), body.top() + 48.0 * s),
                            vec2(body.width(), (28.0 * s).max(16.0)),
                        );
                        painter.rect_filled(bar, radius(6.0 * s), Color32::from_rgb(20, 16, 22));
                        let fill_col = if hp_frac > 0.5 { LIVE_RED } else if hp_frac > 0.2 { AMBER } else { EMERALD };
                        painter.rect_filled(
                            Rect::from_min_size(bar.min, vec2(bar.width() * hp_frac, bar.height())),
                            radius(6.0 * s),
                            fill_col,
                        );
                        painter.rect_stroke(bar, radius(6.0 * s), Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(0.35 + 0.5 * flash)), StrokeKind::Inside);
                        painter.text(
                            bar.center(),
                            Align2::CENTER_CENTER,
                            format!("{} / {} HP", stage.minigame.boss_hp, stage.minigame.boss_max_hp),
                            FontId::monospace((13.0 * s).max(8.0)),
                            Color32::WHITE,
                        );
                        painter.text(
                            pos2(body.center().x, body.bottom() - 22.0 * s),
                            Align2::CENTER_CENTER,
                            &stage.minigame.subtext,
                            FontId::proportional((14.0 * s).max(8.5)),
                            if stage.minigame.boss_victory == Some(true) { EMERALD } else { TEXT_PRIMARY },
                        );
                    }
                    _ => {}
                }
                painter.rect_stroke(wr, cr, Stroke::new(1.2_f32, accent.gamma_multiply(0.6)), StrokeKind::Inside);
            }
        }
    }

    // Apply Blur / Pixelate filter overlay if active on this source
    if let Some((pixelate, strength)) = flt_blur_pixelate {
        let overlay_a = ((0.35 + strength * 0.55) * 255.0 * op).clamp(20.0, 240.0) as u8;
        if pixelate {
            let cell = ((12.0 + strength * 24.0) * s).max(6.0);
            let cols = ((wr.width() / cell).ceil() as i32).clamp(1, 48);
            let rows = ((wr.height() / cell).ceil() as i32).clamp(1, 36);
            for ry in 0..rows {
                for rx in 0..cols {
                    let v = 16 + (((rx * 31 + ry * 17).unsigned_abs() % 20) as u8);
                    let cr = Rect::from_min_size(pos2(wr.left() + rx as f32 * cell, wr.top() + ry as f32 * cell), vec2(cell, cell));
                    painter.rect_filled(cr.intersect(wr), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(v, v, v + 4, overlay_a));
                }
            }
        } else {
            painter.rect_filled(wr, cr_override, Color32::from_rgba_unmultiplied(12, 13, 18, overlay_a));
        }
    }

    // Optional Photoshop-lite / Filter custom border drawn on top of any widget
    if let Some((bw, bc)) = flt_border {
        painter.rect_stroke(wr, cr_override, Stroke::new((bw * s).max(1.0), bc), StrokeKind::Inside);
    } else if w.style.border_width > 0.2 && !matches!(w.kind, WidgetKind::ShapeWidget { .. } | WidgetKind::VideoWidget { .. }) {
        let bc = if let Some(hue) = anim_tf.rgb_hue_deg {
            hsv_to_rgb_color(hue, 0.85, 1.0)
        } else {
            parse_hex_color(&w.style.border_color)
        };
        painter.rect_stroke(wr, cr_override, Stroke::new((w.style.border_width * s).max(1.0), bc), StrokeKind::Inside);
    }
}

fn hsv_to_rgb_color(h_deg: f32, s: f32, v: f32) -> Color32 {
    let c = v * s;
    let x = c * (1.0 - ((h_deg / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h_deg as u32 / 60) % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color32::from_rgb(
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    )
}

fn paint_procedural_radar_map(
    painter: &Painter,
    rect: Rect,
    s: f32,
    accent: Color32,
    time: f64,
    animated: bool,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(10, 14, 22));
    let grid_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26);
    let step = (28.0 * s).max(12.0);
    let mut x = rect.left() + step;
    while x < rect.right() {
        painter.vline(x, rect.y_range(), Stroke::new(1.0_f32, grid_col));
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, Stroke::new(1.0_f32, grid_col));
        y += step;
    }
    let max_r = rect.width().min(rect.height()) * 0.44;
    for frac in [0.35_f32, 0.70, 1.0] {
        painter.circle_stroke(
            rect.center(),
            max_r * frac,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38)),
        );
    }
    if animated {
        let ang = (time as f32 * 0.9) % (2.0 * PI);
        let tip = pos2(rect.center().x + max_r * ang.cos(), rect.center().y + max_r * ang.sin());
        painter.line_segment([rect.center(), tip], Stroke::new(1.5_f32, accent.gamma_multiply(0.45)));
    }
}

fn paint_vector_heart(painter: &Painter, c: Pos2, size: f32, col: Color32) {
    let r = size * 0.48;
    let left_c = pos2(c.x - r * 0.82, c.y - r * 0.30);
    let right_c = pos2(c.x + r * 0.82, c.y - r * 0.30);
    painter.circle_filled(left_c, r, col);
    painter.circle_filled(right_c, r, col);
    let tri = vec![
        pos2(c.x - r * 1.72, c.y - r * 0.04),
        pos2(c.x + r * 1.72, c.y - r * 0.04),
        pos2(c.x, c.y + r * 1.85),
    ];
    painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
}

#[allow(clippy::too_many_arguments)]
fn render_all_widgets(
    ctx: &egui::Context,
    painter: &Painter,
    rect: Rect,
    scene: &OverlayScene,
    messages: &[OverlayChatMessage],
    show_placeholders: bool,
    edit_mode: bool,
    stage: &StageVisualState,
    media: &mut OverlayMediaCache,
) {
    let s = scale_of(scene, rect);
    let spec = theme_spec(stage.theme, stage.synced_accent);
    let painter = painter.with_clip_rect(rect);

    let mut rendered_alert_in_widget = false;
    for w in &scene.widgets {
        if !w.visible {
            continue;
        }
        if matches!(w.kind, WidgetKind::AlertBox { .. }) {
            rendered_alert_in_widget = true;
        }
        let wr = widget_rect(w, rect, s);
        render_widget(ctx, &painter, w, wr, s, messages, show_placeholders, edit_mode, stage, spec, media);
    }

    if stage.brb_active {
        render_brb_banner(&painter, rect, s, spec);
    }

    if stage.panic_blur_active {
        painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(5, 6, 8, 246));
        let card = Rect::from_center_size(
            rect.center(),
            vec2((640.0 * s).min(rect.width() * 0.85), (150.0 * s).max(56.0)),
        );
        paint_glass_card(&painter, card, s, 0.98, spec);
        painter.text(
            pos2(card.center().x, card.center().y - 14.0 * s),
            Align2::CENTER_CENTER,
            "PANIC SHIELD ACTIVE",
            FontId::proportional((36.0 * s).max(13.0)),
            COBALT_LIGHT,
        );
        painter.text(
            pos2(card.center().x, card.center().y + 24.0 * s),
            Align2::CENTER_CENTER,
            "Protected app in focus — screen hidden automatically",
            FontId::proportional((17.0 * s).max(9.0)),
            TEXT_MUTED,
        );
    }

    if !rendered_alert_in_widget {
        if let Some(alert) = &stage.active_alert {
            let toast_w = (540.0 * s).clamp(180.0, rect.width() * 0.72);
            let toast_h = (104.0 * s).max(46.0);
            let tr = Rect::from_center_size(
                pos2(rect.center().x, rect.top() + 34.0 * s + toast_h * 0.5),
                vec2(toast_w, toast_h),
            );
            let p = alert.progress.clamp(0.0, 1.0);
            let enter = (p / 0.14).clamp(0.0, 1.0);
            let spring = if stage.animations_enabled {
                spring_back_out(enter)
            } else {
                1.0 - (1.0 - enter).powi(3)
            };
            let exit = if p > 0.82 { ((1.0 - p) / 0.18).clamp(0.0, 1.0) } else { 1.0 };
            render_alert_card(
                ctx, &painter, tr, s, &alert.kind_label, &alert.headline, &alert.detail,
                alert.accent, p, enter.min(1.0) * exit, (1.0 - spring) * -28.0 * s,
                &alert.custom_image_path, alert.donation_amount_eur,
                stage.animations_enabled, spec, media,
            );
        }
    }

    if stage.global_panic_active {
        painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(5, 6, 9));
        let pulse = 0.55 + 0.45 * ((ctx.input(|i| i.time) as f32) * 5.0).sin().abs();
        painter.rect_stroke(
            rect.shrink(3.0),
            CornerRadius::same(8),
            Stroke::new((4.0 * s).max(2.5), LIVE_RED.gamma_multiply(pulse)),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(rect.center().x, rect.center().y - 16.0 * s),
            Align2::CENTER_CENTER,
            "PANIC SHIELD ACTIVE — STREAM PROTECTED",
            FontId::monospace((34.0 * s).max(14.0)),
            LIVE_RED,
        );
        painter.text(
            pos2(rect.center().x, rect.center().y + 22.0 * s),
            Align2::CENTER_CENTER,
            "Mic & Audio Muted · IRL Map Hidden · Privacy Cover Active",
            FontId::proportional((18.0 * s).max(10.0)),
            TEXT_MUTED,
        );
        return;
    }

    if stage.transition_fade > 0.01 {
        let p = stage.transition_fade.clamp(0.0, 1.0);
        match stage.transition_style {
            StageTransitionStyle::Cut => {}
            StageTransitionStyle::SmoothFade => {
                let a = (p * 195.0) as u8;
                painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(5, 6, 8, a));
            }
            StageTransitionStyle::Slide => {
                let wipe_w = rect.width() * p;
                let wipe_r = Rect::from_min_size(rect.min, vec2(wipe_w, rect.height()));
                painter.rect_filled(wipe_r, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(8, 10, 16, 225));
                painter.vline(wipe_r.right(), rect.y_range(), Stroke::new((3.0 * s).max(2.0), spec.accent_bright));
            }
            StageTransitionStyle::PixelDissolve => {
                let cell = (36.0 * s).max(12.0);
                let cols = ((rect.width() / cell).ceil() as i32).max(1);
                let rows = ((rect.height() / cell).ceil() as i32).max(1);
                for ry in 0..rows {
                    for rx in 0..cols {
                        let h = (((rx * 73856093) ^ (ry * 19349663)).unsigned_abs() % 100) as f32 / 100.0;
                        if h < p {
                            let cr = Rect::from_min_size(
                                pos2(rect.left() + rx as f32 * cell, rect.top() + ry as f32 * cell),
                                vec2(cell + 0.5, cell + 0.5),
                            );
                            painter.rect_filled(cr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(10, 12, 22, 220));
                        }
                    }
                }
            }
            StageTransitionStyle::GlitchFlash => {
                let a = (p * 145.0) as u8;
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(spec.accent.r(), spec.accent.g(), spec.accent.b(), a));
                for bi in 0..5 {
                    let by = rect.top() + ((bi as f32 * 0.21 + p * 0.4).fract()) * rect.height();
                    let bar = Rect::from_min_size(pos2(rect.left(), by), vec2(rect.width(), (12.0 * s).max(4.0)));
                    painter.rect_filled(bar, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(255, 255, 255, (p * 110.0) as u8));
                }
            }
            StageTransitionStyle::Stinger => {
                // Fast diagonal broadcast stinger sweep across the stage
                let sweep = 1.0 - p;
                let band_w = rect.width() * 0.42;
                let cx = rect.left() - band_w + sweep * (rect.width() + band_w * 2.0);
                let slant = rect.height() * 0.22;
                let poly = vec![
                    pos2(cx, rect.top()),
                    pos2(cx + band_w, rect.top()),
                    pos2(cx + band_w - slant, rect.bottom()),
                    pos2(cx - slant, rect.bottom()),
                ];
                painter.add(egui::Shape::convex_polygon(poly, Color32::from_rgba_unmultiplied(spec.accent.r(), spec.accent.g(), spec.accent.b(), 230), Stroke::NONE));
            }
        }
    }
}

fn to_screen(rect: Rect, s: f32, pt: [f32; 2]) -> Pos2 {
    pos2(rect.left() + pt[0] * s, rect.top() + pt[1] * s)
}

fn to_canvas(rect: Rect, s: f32, p: Pos2, cw: f32, ch: f32) -> [f32; 2] {
    [
        ((p.x - rect.left()) / s).clamp(0.0, cw),
        ((p.y - rect.top()) / s).clamp(0.0, ch),
    ]
}

fn paint_stroke(painter: &Painter, rect: Rect, s: f32, stroke: &DrawStroke, now: Instant) {
    let fade = stroke.fade_alpha(now, DEFAULT_DRAW_FADE_SECS);
    if fade <= 0.01 {
        return;
    }
    let base = parse_hex_color(&stroke.color);
    let col = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (255.0 * fade) as u8);
    let w = (stroke.thickness * s * 1.4).max(1.5);

    match &stroke.kind {
        DrawStrokeKind::Freehand { points } => {
            if points.is_empty() {
                return;
            }
            let pts: Vec<Pos2> = points.iter().map(|&p| to_screen(rect, s, p)).collect();
            if pts.len() == 1 {
                painter.circle_filled(pts[0], w * 0.5, col);
            } else {
                painter.add(egui::Shape::line(pts.clone(), Stroke::new(w, col)));
                // Smooth round endcaps & joints
                for p in &pts {
                    painter.circle_filled(*p, w * 0.45, col);
                }
            }
        }
        DrawStrokeKind::Highlighter { points } => {
            if points.is_empty() {
                return;
            }
            let hw = (stroke.thickness * s * 4.4).max(8.0);
            let hcol = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (88.0 * fade) as u8);
            let pts: Vec<Pos2> = points.iter().map(|&p| to_screen(rect, s, p)).collect();
            if pts.len() == 1 {
                painter.circle_filled(pts[0], hw * 0.5, hcol);
            } else {
                painter.add(egui::Shape::line(pts, Stroke::new(hw, hcol)));
            }
        }
        DrawStrokeKind::Arrow { start, end } => {
            let p0 = to_screen(rect, s, *start);
            let p1 = to_screen(rect, s, *end);
            let delta = p1 - p0;
            let len = delta.length();
            if len < 2.0 {
                return;
            }
            let dir = delta / len;
            let head_len = (w * 3.8).clamp(12.0, len * 0.45);
            let head_w = head_len * 0.58;
            let shaft_end = p1 - dir * (head_len * 0.72);
            painter.line_segment([p0, shaft_end], Stroke::new(w, col));
            let perp = vec2(-dir.y, dir.x);
            let tip = p1;
            let left = p1 - dir * head_len + perp * head_w;
            let right = p1 - dir * head_len - perp * head_w;
            painter.add(egui::Shape::convex_polygon(vec![tip, left, right], col, Stroke::NONE));
        }
        DrawStrokeKind::Box { start, end } => {
            let p0 = to_screen(rect, s, *start);
            let p1 = to_screen(rect, s, *end);
            let r = Rect::from_two_pos(p0, p1);
            let fill = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (24.0 * fade) as u8);
            painter.rect_filled(r, CornerRadius::same(4), fill);
            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(w, col), StrokeKind::Middle);
        }
        DrawStrokeKind::Circle { center, radius: cr } => {
            let c = to_screen(rect, s, *center);
            let r = (*cr * s).max(2.0);
            let fill = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (22.0 * fade) as u8);
            painter.circle_filled(c, r, fill);
            painter.circle_stroke(c, r, Stroke::new(w, col));
        }
        DrawStrokeKind::QuickText { pos, text, font_size, pill_backdrop } => {
            if text.is_empty() {
                return;
            }
            let anchor = to_screen(rect, s, *pos);
            let fid = FontId::proportional((*font_size * s).max(10.0));
            let galley = painter.layout_no_wrap(text.clone(), fid.clone(), col);
            let text_size = galley.size();
            if *pill_backdrop {
                let pad_x = (12.0 * s).max(6.0);
                let pad_y = (6.0 * s).max(3.0);
                let box_r = Rect::from_min_size(
                    anchor - vec2(pad_x, pad_y),
                    text_size + vec2(pad_x * 2.0, pad_y * 2.0),
                );
                painter.rect_filled(
                    box_r,
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(8, 10, 16, (215.0 * fade) as u8),
                );
                painter.rect_stroke(
                    box_r,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (130.0 * fade) as u8)),
                    StrokeKind::Inside,
                );
            }
            // Drop shadow
            painter.text(
                anchor + vec2(0.0, (2.0 * s).max(1.0)),
                Align2::LEFT_TOP,
                text,
                fid.clone(),
                Color32::from_rgba_unmultiplied(0, 0, 0, (190.0 * fade) as u8),
            );
            painter.text(anchor, Align2::LEFT_TOP, text, fid, col);
        }
    }
}

/// Renders all strokes in a `DrawLayer` onto `rect` (1920x1080 logical coordinates scaled to `rect`).
pub fn render_draw_layer(
    painter: &Painter,
    rect: Rect,
    canvas_width: f32,
    layer: &DrawLayer,
    active_stroke: Option<&DrawStroke>,
) {
    let s = rect.width() / canvas_width.max(1.0);
    let clip = painter.with_clip_rect(rect);
    let now = Instant::now();
    for st in &layer.strokes {
        paint_stroke(&clip, rect, s, st, now);
    }
    if let Some(active) = active_stroke {
        paint_stroke(&clip, rect, s, active, now);
    }
}

/// Broadcast-ready rendering (no grid, handles, outlines, or placeholder text).
#[allow(clippy::too_many_arguments)]
pub fn render_clean_surface_with_state(
    ctx: &egui::Context,
    painter: &Painter,
    rect: Rect,
    scene: &OverlayScene,
    global_draw: Option<&DrawLayer>,
    messages: &[OverlayChatMessage],
    stage: &StageVisualState,
    media: &mut OverlayMediaCache,
) {
    render_all_widgets(ctx, painter, rect, scene, messages, false, false, stage, media);
    render_draw_layer(painter, rect, scene.canvas_width, &scene.draw_layer, None);
    if let Some(gd) = global_draw {
        render_draw_layer(painter, rect, scene.canvas_width, gd, None);
    }
}

/// Figma-style 7px white-filled accent-bordered square corner handles.
fn figma_corner_handles(painter: &Painter, r: Rect, accent: Color32) {
    for p in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
        let h = Rect::from_center_size(p, vec2(7.0, 7.0));
        painter.rect_filled(h, CornerRadius::same(1), Color32::WHITE);
        painter.rect_stroke(h, CornerRadius::same(1), Stroke::new(1.5_f32, accent), StrokeKind::Outside);
    }
}

/// Exact OBS Studio 32 square transform handles (4 corners + 4 mid-edge square handles in `#EF4444`).
fn obs_square_handles(painter: &Painter, r: Rect, col: Color32) {
    let pts = [
        r.left_top(),
        pos2(r.center().x, r.top()),
        r.right_top(),
        pos2(r.right(), r.center().y),
        r.right_bottom(),
        pos2(r.center().x, r.bottom()),
        r.left_bottom(),
        pos2(r.left(), r.center().y),
    ];
    for p in pts {
        let h = Rect::from_center_size(p, vec2(6.0, 6.0));
        painter.rect_filled(h, CornerRadius::ZERO, col);
    }
}

/// Clean floating dimension badge (`350 × 220`) shown while dragging or resizing.
fn dimension_badge(painter: &Painter, r: Rect, w: f32, h: f32, accent: Color32) {
    let txt = format!("{} x {}", w.round() as i32, h.round() as i32);
    let bw = 14.0 + txt.len() as f32 * 6.2;
    let badge = Rect::from_center_size(pos2(r.center().x, r.bottom() + 14.0), vec2(bw, 18.0));
    painter.rect_filled(badge, CornerRadius::same(4), accent);
    let lum = (0.2126 * accent.r() as f32 + 0.7152 * accent.g() as f32 + 0.0722 * accent.b() as f32) / 255.0;
    let txt_col = if lum > 0.62 { Color32::from_rgb(6, 17, 3) } else { Color32::WHITE };
    painter.text(badge.center(), Align2::CENTER_CENTER, txt, FontId::monospace(10.5), txt_col);
}

fn snap_value(v: f32, grid: f32) -> f32 {
    (v / grid).round() * grid
}

/// Editable 16:9 stage canvas with live preview texture, subtle dot-grid, Figma handles, and Live Draw telestrator.
#[allow(clippy::too_many_arguments)]
pub fn render_overlay_canvas(
    ui: &mut egui::Ui,
    rect: Rect,
    scene: &mut OverlayScene,
    global_draw: &mut DrawLayer,
    draw_editor: &mut DrawEditorState,
    messages: &[OverlayChatMessage],
    editor: &mut OverlayEditorState,
    stage: &StageVisualState,
    media: &mut OverlayMediaCache,
) {
    let s = scale_of(scene, rect);
    let active_accent = stage.synced_accent.unwrap_or(COBALT);
    let active_accent_hi = brighten_col(active_accent, 24);
    let outer = ui.painter().clone();
    let painter = ui.painter_at(rect);
    let stage_bg = if stage.obs_red_handles {
        Color32::BLACK
    } else if stage.pixel_stage_accent {
        Color32::from_rgb(0x09, 0x0A, 0x12)
    } else {
        STAGE_BG
    };
    let stage_radius = if stage.pixel_stage_accent || stage.obs_red_handles {
        CornerRadius::ZERO
    } else {
        CornerRadius::same(2)
    };
    painter.rect_filled(rect, stage_radius, stage_bg);

    // 1. Live Screen/Window Capture Preview underneath all overlay widgets
    if let Some(tex_id) = stage.preview_texture {
        painter.image(
            tex_id,
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // 2. Optional faint CRT scanlines for Pixel Arcade mode (OFF by default — clean deep obsidian stage!)
    if stage.pixel_stage_accent && stage.pixel_stage_scanlines && stage.preview_texture.is_none() {
        let mut sy = rect.top() + 5.0;
        let scan = Color32::from_rgba_unmultiplied(180, 220, 255, 7);
        while sy < rect.bottom() {
            painter.hline(rect.left()..=rect.right(), sy, Stroke::new(1.0_f32, scan));
            sy += 5.0;
        }
    }
    if editor.edit_mode && !draw_editor.enabled {
        let step = 60.0 * s;
        let dot = Color32::from_rgba_unmultiplied(124, 134, 158, 28);
        let mut y = rect.top() + step;
        while y < rect.bottom() {
            let mut x = rect.left() + step;
            while x < rect.right() {
                painter.circle_filled(pos2(x, y), 1.1, dot);
                x += step;
            }
            y += step;
        }
    }

    // 3. Render all scene widgets + BRB + Panic Shield + Alert Toasts
    render_all_widgets(
        ui.ctx(),
        &painter,
        rect,
        scene,
        messages,
        true,
        editor.edit_mode && !draw_editor.enabled,
        stage,
        media,
    );

    // 3b. Render persistent scene draw layer + ephemeral global draw layer + active live stroke
    render_draw_layer(&painter, rect, scene.canvas_width, &scene.draw_layer, None);
    render_draw_layer(
        &painter,
        rect,
        scene.canvas_width,
        global_draw,
        draw_editor.active_stroke.as_ref(),
    );

    // 4. Crisp 1px broadcast stage frame (no garish neon outline)
    let (border_col, width) = if draw_editor.enabled {
        (active_accent_hi, 1.5_f32)
    } else {
        match (stage.is_live, stage.is_test_mode) {
            (true, false) => (LIVE_RED, 1.5_f32),
            (true, true) => (AMBER, 1.5_f32),
            _ if stage.pixel_stage_accent => (Color32::from_rgb(0x2A, 0x32, 0x54), 2.0_f32),
            _ => (BORDER, 1.0_f32),
        }
    };
    if stage.pixel_stage_accent {
        outer.rect_stroke(
            rect.expand(2.0),
            CornerRadius::ZERO,
            Stroke::new(2.0_f32, Color32::from_rgb(0x18, 0x1D, 0x33)),
            StrokeKind::Outside,
        );
    }
    outer.rect_stroke(rect, stage_radius, Stroke::new(width, border_col), StrokeKind::Inside);

    // 5. Interactive Live Draw / Telestrator input handling (takes priority over widget dragging)
    if draw_editor.enabled {
        let resp = ui.interact(rect, ui.id().with("stage-draw"), Sense::click_and_drag());
        let cw = scene.canvas_width;
        let ch = scene.canvas_height;

        if resp.hovered() {
            match draw_editor.tool {
                DrawTool::QuickText => ui.ctx().set_cursor_icon(egui::CursorIcon::Text),
                DrawTool::Eraser => ui.ctx().set_cursor_icon(egui::CursorIcon::Cell),
                _ => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
            }
        }

        if let Some(pointer) = resp.interact_pointer_pos() {
            let cpt = to_canvas(rect, s, pointer, cw, ch);
            match draw_editor.tool {
                DrawTool::Eraser => {
                    if resp.hovered() {
                        painter.circle_stroke(
                            pointer,
                            (22.0 * s).max(10.0),
                            Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(0xEF, 0x44, 0x44, 200)),
                        );
                    }
                    if resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked() {
                        let rad = (24.0 / s.max(0.25)).clamp(20.0, 56.0);
                        let e1 = scene.draw_layer.erase_near(cpt, rad);
                        let e2 = global_draw.erase_near(cpt, rad);
                        if e1 {
                            editor.dirty = true;
                        }
                        if e1 || e2 {
                            ui.ctx().request_repaint();
                        }
                    }
                }
                DrawTool::QuickText => {
                    if resp.clicked() {
                        draw_editor.pending_text_pos = Some(cpt);
                        draw_editor.pending_text_buf.clear();
                    }
                }
                DrawTool::Pen | DrawTool::Highlighter => {
                    if resp.drag_started() {
                        let kind = if draw_editor.tool == DrawTool::Pen {
                            DrawStrokeKind::Freehand { points: vec![cpt] }
                        } else {
                            DrawStrokeKind::Highlighter { points: vec![cpt] }
                        };
                        draw_editor.active_stroke = Some(DrawStroke {
                            id: 0,
                            kind,
                            color: draw_editor.color.clone(),
                            thickness: draw_editor.thickness,
                            auto_fade: draw_editor.auto_fade,
                            created_at: None,
                        });
                    } else if resp.dragged() {
                        if let Some(st) = &mut draw_editor.active_stroke {
                            match &mut st.kind {
                                DrawStrokeKind::Freehand { points }
                                | DrawStrokeKind::Highlighter { points } => {
                                    let push = points.last().is_none_or(|last| {
                                        let dx = last[0] - cpt[0];
                                        let dy = last[1] - cpt[1];
                                        dx * dx + dy * dy >= 9.0
                                    });
                                    if push {
                                        points.push(cpt);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                DrawTool::Arrow | DrawTool::Box | DrawTool::Circle => {
                    if resp.drag_started() {
                        let kind = match draw_editor.tool {
                            DrawTool::Arrow => DrawStrokeKind::Arrow { start: cpt, end: cpt },
                            DrawTool::Box => DrawStrokeKind::Box { start: cpt, end: cpt },
                            _ => DrawStrokeKind::Circle { center: cpt, radius: 1.0 },
                        };
                        draw_editor.active_stroke = Some(DrawStroke {
                            id: 0,
                            kind,
                            color: draw_editor.color.clone(),
                            thickness: draw_editor.thickness,
                            auto_fade: draw_editor.auto_fade,
                            created_at: None,
                        });
                    } else if resp.dragged() {
                        if let Some(st) = &mut draw_editor.active_stroke {
                            match &mut st.kind {
                                DrawStrokeKind::Arrow { end, .. }
                                | DrawStrokeKind::Box { end, .. } => {
                                    *end = cpt;
                                }
                                DrawStrokeKind::Circle { center, radius } => {
                                    let dx = cpt[0] - center[0];
                                    let dy = cpt[1] - center[1];
                                    *radius = (dx * dx + dy * dy).sqrt().max(2.0);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        if resp.drag_stopped() {
            if let Some(mut finished) = draw_editor.active_stroke.take() {
                let valid = match &finished.kind {
                    DrawStrokeKind::Freehand { points }
                    | DrawStrokeKind::Highlighter { points } => !points.is_empty(),
                    DrawStrokeKind::Arrow { start, end }
                    | DrawStrokeKind::Box { start, end } => {
                        let dx = end[0] - start[0];
                        let dy = end[1] - start[1];
                        dx * dx + dy * dy >= 16.0
                    }
                    DrawStrokeKind::Circle { radius, .. } => *radius >= 4.0,
                    DrawStrokeKind::QuickText { text, .. } => !text.trim().is_empty(),
                };
                if valid {
                    if finished.auto_fade {
                        finished.created_at = Some(Instant::now());
                        global_draw.push(finished);
                    } else {
                        scene.draw_layer.push(finished);
                        editor.dirty = true;
                    }
                }
            }
        }

        // Inline Quick Text overlay input right where the user clicked on stage
        if let Some(tpos) = draw_editor.pending_text_pos {
            let screen_p = to_screen(rect, s, tpos);
            let popup_pos = pos2(
                screen_p.x.clamp(rect.left() + 8.0, (rect.right() - 250.0).max(rect.left() + 8.0)),
                screen_p.y.clamp(rect.top() + 8.0, (rect.bottom() - 44.0).max(rect.top() + 8.0)),
            );
            let mut commit = false;
            let mut cancel = false;
            egui::Area::new(ui.id().with("quick-text-input"))
                .order(egui::Order::Foreground)
                .fixed_pos(popup_pos)
                .show(ui.ctx(), |aui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x0C, 0x0E, 0x14))
                        .stroke(Stroke::new(1.0_f32, COBALT_LIGHT))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(aui, |ui| {
                            ui.horizontal(|ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut draw_editor.pending_text_buf)
                                        .desired_width(180.0)
                                        .hint_text("Type callout & press Enter"),
                                );
                                te.request_focus();
                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    commit = true;
                                }
                                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    cancel = true;
                                }
                                if ui.button("Drop").clicked() {
                                    commit = true;
                                }
                            });
                        });
                });
            if commit {
                let txt = draw_editor.pending_text_buf.trim().to_string();
                if !txt.is_empty() {
                    let st = DrawStroke {
                        id: 0,
                        kind: DrawStrokeKind::QuickText {
                            pos: tpos,
                            text: txt,
                            font_size: draw_editor.text_font_size,
                            pill_backdrop: draw_editor.text_pill,
                        },
                        color: draw_editor.color.clone(),
                        thickness: draw_editor.thickness,
                        auto_fade: draw_editor.auto_fade,
                        created_at: if draw_editor.auto_fade {
                            Some(Instant::now())
                        } else {
                            None
                        },
                    };
                    if st.auto_fade {
                        global_draw.push(st);
                    } else {
                        scene.draw_layer.push(st);
                        editor.dirty = true;
                    }
                }
                draw_editor.pending_text_pos = None;
                draw_editor.pending_text_buf.clear();
            } else if cancel {
                draw_editor.pending_text_pos = None;
                draw_editor.pending_text_buf.clear();
            }
        }
        return;
    }

    editor.guide_center_x = false;
    editor.guide_center_y = false;
    editor.active_transform_id = None;

    if !editor.edit_mode {
        return;
    }

    let bg = ui.interact(rect, ui.id().with("stage-bg"), Sense::click());
    let hover_col = Color32::from_rgba_unmultiplied(active_accent_hi.r(), active_accent_hi.g(), active_accent_hi.b(), 135);

    let count = scene.widgets.len();
    for i in 0..count {
        if !scene.widgets[i].visible {
            continue;
        }
        let id = scene.widgets[i].id.clone();
        let locked = scene.widgets[i].locked;
        let wr = widget_rect(&scene.widgets[i], rect, s);

        let handle_rect = Rect::from_center_size(wr.right_bottom(), vec2(14.0, 14.0));
        let resp = ui.interact(wr, ui.id().with(("w", &id)), Sense::click_and_drag());
        let hresp = if !locked {
            Some(ui.interact(handle_rect, ui.id().with(("w-resize", &id)), Sense::drag()))
        } else {
            None
        };

        let mut resizing = false;
        if let Some(hr) = &hresp {
            if hr.dragged() {
                resizing = true;
                let d = hr.drag_delta() / s;
                let cw = scene.canvas_width;
                let ch = scene.canvas_height;
                let w = &mut scene.widgets[i];
                let mut new_w = (w.width + d.x).clamp(80.0, cw - w.x);
                let mut new_h = (w.height + d.y).clamp(36.0, ch - w.y);
                if let WidgetKind::ImageWidget { lock_aspect: true, aspect_ratio, .. } = &w.kind {
                    let ar = aspect_ratio.max(0.1);
                    new_h = (new_w / ar).clamp(36.0, ch - w.y);
                    new_w = (new_h * ar).clamp(80.0, cw - w.x);
                }
                w.width = new_w;
                w.height = new_h;
                editor.dirty = true;
                editor.selected_widget_id = Some(id.clone());
                editor.active_transform_id = Some(id.clone());
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            } else if hr.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            }
        }

        // OBS-style Alt + Drag edge crop handles on the selected widget (green dashed crop edge indicator!)
        let alt_down = ui.input(|inp| inp.modifiers.alt);
        let is_selected_now = editor.selected_widget_id.as_deref() == Some(id.as_str());
        let mut cropping = false;
        if is_selected_now && !locked && alt_down {
            let edge_t = 10.0;
            let left_r = Rect::from_center_size(pos2(wr.left(), wr.center().y), vec2(edge_t, (wr.height() - 14.0).max(10.0)));
            let right_r = Rect::from_center_size(pos2(wr.right(), wr.center().y), vec2(edge_t, (wr.height() - 14.0).max(10.0)));
            let top_r = Rect::from_center_size(pos2(wr.center().x, wr.top()), vec2((wr.width() - 14.0).max(10.0), edge_t));
            let bot_r = Rect::from_center_size(pos2(wr.center().x, wr.bottom()), vec2((wr.width() - 14.0).max(10.0), edge_t));

            let lr = ui.interact(left_r, ui.id().with(("w-crop-l", &id)), Sense::drag());
            let rr = ui.interact(right_r, ui.id().with(("w-crop-r", &id)), Sense::drag());
            let tr = ui.interact(top_r, ui.id().with(("w-crop-t", &id)), Sense::drag());
            let br = ui.interact(bot_r, ui.id().with(("w-crop-b", &id)), Sense::drag());

            let w = &mut scene.widgets[i];
            if lr.dragged() {
                let delta = (lr.drag_delta().x / wr.width().max(1.0)).clamp(-0.2, 0.2);
                w.style.crop_left = (w.style.crop_left + delta).clamp(0.0, 0.45);
                cropping = true;
                editor.dirty = true;
            } else if rr.dragged() {
                let delta = (-rr.drag_delta().x / wr.width().max(1.0)).clamp(-0.2, 0.2);
                w.style.crop_right = (w.style.crop_right + delta).clamp(0.0, 0.45);
                cropping = true;
                editor.dirty = true;
            } else if tr.dragged() {
                let delta = (tr.drag_delta().y / wr.height().max(1.0)).clamp(-0.2, 0.2);
                w.style.crop_top = (w.style.crop_top + delta).clamp(0.0, 0.45);
                cropping = true;
                editor.dirty = true;
            } else if br.dragged() {
                let delta = (-br.drag_delta().y / wr.height().max(1.0)).clamp(-0.2, 0.2);
                w.style.crop_bottom = (w.style.crop_bottom + delta).clamp(0.0, 0.45);
                cropping = true;
                editor.dirty = true;
            }
            if lr.hovered() || rr.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if tr.hovered() || br.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
        }

        if !resizing && !cropping {
            if resp.clicked() || resp.drag_started() {
                editor.selected_widget_id = Some(id.clone());
            }
            if resp.dragged() && !locked {
                let d = resp.drag_delta() / s;
                let cw = scene.canvas_width;
                let ch = scene.canvas_height;
                let w = &mut scene.widgets[i];
                let mut nx = (w.x + d.x).clamp(0.0, (cw - w.width).max(0.0));
                let mut ny = (w.y + d.y).clamp(0.0, (ch - w.height).max(0.0));

                if editor.snap_to_grid && !ui.input(|inp| inp.modifiers.alt) {
                    nx = snap_value(nx, GRID_SNAP);
                    ny = snap_value(ny, GRID_SNAP);
                }

                let cx = nx + w.width * 0.5;
                let cy = ny + w.height * 0.5;
                if (cx - cw * 0.5).abs() <= CENTER_SNAP_THRESHOLD {
                    nx = cw * 0.5 - w.width * 0.5;
                    editor.guide_center_x = true;
                }
                if (cy - ch * 0.5).abs() <= CENTER_SNAP_THRESHOLD {
                    ny = ch * 0.5 - w.height * 0.5;
                    editor.guide_center_y = true;
                }

                w.x = nx.clamp(0.0, (cw - w.width).max(0.0));
                w.y = ny.clamp(0.0, (ch - w.height).max(0.0));
                editor.dirty = true;
                editor.active_transform_id = Some(id.clone());
            }
            if (resp.hovered() || resp.dragged()) && !locked {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }

        let wr = widget_rect(&scene.widgets[i], rect, s);
        let selected = editor.selected_widget_id.as_deref() == Some(id.as_str());
        let transforming = editor.active_transform_id.as_deref() == Some(id.as_str());
        if selected {
            let st_w = &scene.widgets[i].style;
            let has_crop = st_w.crop_left > 0.001
                || st_w.crop_right > 0.001
                || st_w.crop_top > 0.001
                || st_w.crop_bottom > 0.001;
            let crop_green = Color32::from_rgb(0x22, 0xC5, 0x5E);
            let stroke_col = if locked {
                AMBER
            } else if ui.input(|inp| inp.modifiers.alt) || has_crop {
                crop_green
            } else if stage.obs_red_handles {
                LIVE_RED
            } else {
                active_accent_hi
            };
            if has_crop || (ui.input(|inp| inp.modifiers.alt) && !locked) {
                // OBS-style green dashed crop outline
                let dash = 6.0;
                let step = 10.0;
                let mut x = wr.left();
                while x < wr.right() {
                    let x2 = (x + dash).min(wr.right());
                    painter.line_segment([pos2(x, wr.top()), pos2(x2, wr.top())], Stroke::new(1.5_f32, crop_green));
                    painter.line_segment([pos2(x, wr.bottom()), pos2(x2, wr.bottom())], Stroke::new(1.5_f32, crop_green));
                    x += step;
                }
                let mut y = wr.top();
                while y < wr.bottom() {
                    let y2 = (y + dash).min(wr.bottom());
                    painter.line_segment([pos2(wr.left(), y), pos2(wr.left(), y2)], Stroke::new(1.5_f32, crop_green));
                    painter.line_segment([pos2(wr.right(), y), pos2(wr.right(), y2)], Stroke::new(1.5_f32, crop_green));
                    y += step;
                }
            } else {
                painter.rect_stroke(wr, CornerRadius::ZERO, Stroke::new(1.0_f32, stroke_col), StrokeKind::Outside);
            }
            if !locked {
                if stage.obs_red_handles {
                    obs_square_handles(&painter, wr, stroke_col);
                } else {
                    figma_corner_handles(&painter, wr, stroke_col);
                }
            }
            if transforming {
                dimension_badge(&painter, wr, scene.widgets[i].width, scene.widgets[i].height, active_accent);
            }
        } else if resp.hovered() {
            painter.rect_stroke(wr, CornerRadius::ZERO, Stroke::new(1.0_f32, hover_col), StrokeKind::Outside);
        }
    }

    // Center alignment guides
    let guide_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(active_accent_hi.r(), active_accent_hi.g(), active_accent_hi.b(), 175));
    if editor.guide_center_x {
        painter.vline(rect.center().x, rect.y_range(), guide_stroke);
    }
    if editor.guide_center_y {
        painter.hline(rect.x_range(), rect.center().y, guide_stroke);
    }

    if bg.clicked() {
        editor.selected_widget_id = None;
    }
}
