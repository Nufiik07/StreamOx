use egui::Color32;
use serde::{Deserialize, Serialize};
use streamox_core::{GameCaptureMode, WindowMatchPriority};
use std::path::Path;
use std::time::Instant;

pub const CANVAS_W: f32 = 1920.0;
pub const CANVAS_H: f32 = 1080.0;
pub const DEFAULT_DRAW_FADE_SECS: f32 = 5.0;

/// Telestrator / Live Draw tool selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DrawTool {
    #[default]
    Pen,
    Highlighter,
    Arrow,
    Box,
    Circle,
    QuickText,
    Eraser,
}

impl DrawTool {
    pub fn label(self) -> &'static str {
        match self {
            DrawTool::Pen => "Pen",
            DrawTool::Highlighter => "Highlight",
            DrawTool::Arrow => "Arrow",
            DrawTool::Box => "Box",
            DrawTool::Circle => "Circle",
            DrawTool::QuickText => "Text",
            DrawTool::Eraser => "Eraser",
        }
    }

    pub fn all() -> [DrawTool; 7] {
        [
            DrawTool::Pen,
            DrawTool::Highlighter,
            DrawTool::Arrow,
            DrawTool::Box,
            DrawTool::Circle,
            DrawTool::QuickText,
            DrawTool::Eraser,
        ]
    }
}

/// Geometry of a single telestrator annotation stroke in 1920x1080 canvas coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DrawStrokeKind {
    Freehand {
        points: Vec<[f32; 2]>,
    },
    Highlighter {
        points: Vec<[f32; 2]>,
    },
    Arrow {
        start: [f32; 2],
        end: [f32; 2],
    },
    Box {
        start: [f32; 2],
        end: [f32; 2],
    },
    Circle {
        center: [f32; 2],
        radius: f32,
    },
    QuickText {
        pos: [f32; 2],
        text: String,
        font_size: f32,
        pill_backdrop: bool,
    },
}

/// One live drawing stroke (either persistent in `scene.json` or auto-fading after 5s).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawStroke {
    pub id: u64,
    pub kind: DrawStrokeKind,
    pub color: String,
    pub thickness: f32,
    pub auto_fade: bool,
    #[serde(skip)]
    pub created_at: Option<Instant>,
}

impl Default for DrawStroke {
    fn default() -> Self {
        Self {
            id: 0,
            kind: DrawStrokeKind::Freehand { points: Vec::new() },
            color: "#3B82F6".into(),
            thickness: 4.0,
            auto_fade: false,
            created_at: None,
        }
    }
}

impl PartialEq for DrawStroke {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.kind == other.kind
            && self.color == other.color
            && self.thickness == other.thickness
            && self.auto_fade == other.auto_fade
    }
}

fn dist_pt_sq(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

fn dist_to_segment_sq(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-4 {
        return dist_pt_sq(p, a);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = [a[0] + t * abx, a[1] + t * aby];
    dist_pt_sq(p, proj)
}

impl DrawStroke {
    /// Returns alpha multiplier `0.0..=1.0` at `now` (always `1.0` for persistent strokes).
    pub fn fade_alpha(&self, now: Instant, fade_secs: f32) -> f32 {
        if !self.auto_fade {
            return 1.0;
        }
        let Some(created) = self.created_at else {
            return 1.0;
        };
        let elapsed = now.saturating_duration_since(created).as_secs_f32();
        if elapsed >= fade_secs {
            return 0.0;
        }
        let fade_window = (fade_secs * 0.32).clamp(0.25, 1.5);
        let fade_start = (fade_secs - fade_window).max(0.0);
        if elapsed <= fade_start {
            1.0
        } else {
            let t = ((fade_secs - elapsed) / fade_window).clamp(0.0, 1.0);
            t * t
        }
    }

    pub fn hit_test(&self, pt: [f32; 2], radius: f32) -> bool {
        let r = (radius + self.thickness * 1.4).max(12.0);
        let r_sq = r * r;
        match &self.kind {
            DrawStrokeKind::Freehand { points } | DrawStrokeKind::Highlighter { points } => {
                if points.is_empty() {
                    return false;
                }
                if points.len() == 1 {
                    return dist_pt_sq(pt, points[0]) <= r_sq;
                }
                points
                    .windows(2)
                    .any(|w| dist_to_segment_sq(pt, w[0], w[1]) <= r_sq)
            }
            DrawStrokeKind::Arrow { start, end } => dist_to_segment_sq(pt, *start, *end) <= r_sq,
            DrawStrokeKind::Box { start, end } => {
                let min_x = start[0].min(end[0]);
                let max_x = start[0].max(end[0]);
                let min_y = start[1].min(end[1]);
                let max_y = start[1].max(end[1]);
                let tl = [min_x, min_y];
                let tr = [max_x, min_y];
                let br = [max_x, max_y];
                let bl = [min_x, max_y];
                dist_to_segment_sq(pt, tl, tr) <= r_sq
                    || dist_to_segment_sq(pt, tr, br) <= r_sq
                    || dist_to_segment_sq(pt, br, bl) <= r_sq
                    || dist_to_segment_sq(pt, bl, tl) <= r_sq
            }
            DrawStrokeKind::Circle { center, radius: cr } => {
                let d = dist_pt_sq(pt, *center).sqrt();
                (d - *cr).abs() <= r
            }
            DrawStrokeKind::QuickText { pos, text, font_size, .. } => {
                let w = (text.len().max(2) as f32 * font_size * 0.56).max(60.0);
                let h = (font_size * 1.35).max(32.0);
                pt[0] >= pos[0] - r
                    && pt[0] <= pos[0] + w + r
                    && pt[1] >= pos[1] - r
                    && pt[1] <= pos[1] + h + r
            }
        }
    }
}

/// Ordered telestrator stroke layer (supports persistent annotations and auto-fading strokes).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawLayer {
    pub strokes: Vec<DrawStroke>,
    #[serde(skip)]
    next_id: u64,
}

impl PartialEq for DrawLayer {
    fn eq(&self, other: &Self) -> bool {
        self.strokes == other.strokes
    }
}

impl DrawLayer {
    pub fn push(&mut self, mut stroke: DrawStroke) -> u64 {
        let max_existing = self.strokes.iter().map(|s| s.id).max().unwrap_or(0);
        if self.next_id <= max_existing {
            self.next_id = max_existing + 1;
        }
        let id = self.next_id;
        self.next_id += 1;
        stroke.id = id;
        if stroke.auto_fade && stroke.created_at.is_none() {
            stroke.created_at = Some(Instant::now());
        }
        self.strokes.push(stroke);
        id
    }

    pub fn undo(&mut self) -> Option<DrawStroke> {
        self.strokes.pop()
    }

    pub fn clear(&mut self) {
        self.strokes.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    pub fn len(&self) -> usize {
        self.strokes.len()
    }

    pub fn erase_near(&mut self, pt: [f32; 2], radius: f32) -> bool {
        let before = self.strokes.len();
        self.strokes.retain(|s| !s.hit_test(pt, radius));
        self.strokes.len() < before
    }

    /// Removes expired auto-fade strokes at `now`. Returns `true` if any were removed.
    pub fn prune_expired(&mut self, now: Instant, fade_secs: f32) -> bool {
        let before = self.strokes.len();
        self.strokes.retain(|s| {
            if !s.auto_fade {
                return true;
            }
            match s.created_at {
                Some(t) => now.saturating_duration_since(t).as_secs_f32() < fade_secs,
                None => false,
            }
        });
        self.strokes.len() < before
    }

    pub fn has_fading_strokes(&self) -> bool {
        self.strokes.iter().any(|s| s.auto_fade)
    }

    /// Converts all currently visible strokes into persistent scene annotations.
    pub fn freeze_all_persistent(&mut self) {
        for s in &mut self.strokes {
            s.auto_fade = false;
            s.created_at = None;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StatusBadgeMode {
    #[default]
    LiveTimer,
    ViewerCount,
    CustomLabel,
}

impl StatusBadgeMode {
    pub fn label(self) -> &'static str {
        match self {
            StatusBadgeMode::LiveTimer => "Live Timer",
            StatusBadgeMode::ViewerCount => "Viewer Count",
            StatusBadgeMode::CustomLabel => "Custom Label",
        }
    }
    pub fn all() -> [StatusBadgeMode; 3] {
        [
            StatusBadgeMode::LiveTimer,
            StatusBadgeMode::ViewerCount,
            StatusBadgeMode::CustomLabel,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMaskMode {
    #[default]
    Blur,
    Pixelate,
    SolidBlack,
}

impl PrivacyMaskMode {
    pub fn label(self) -> &'static str {
        match self {
            PrivacyMaskMode::Blur => "Blur",
            PrivacyMaskMode::Pixelate => "Pixelate",
            PrivacyMaskMode::SolidBlack => "Solid Black",
        }
    }
    pub fn all() -> [PrivacyMaskMode; 3] {
        [PrivacyMaskMode::Blur, PrivacyMaskMode::Pixelate, PrivacyMaskMode::SolidBlack]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyPreset {
    #[default]
    Custom,
    ValorantMinimap,
    Cs2Radar,
    LeagueMinimap,
    RustMapInfo,
}

impl PrivacyPreset {
    pub fn label(self) -> &'static str {
        match self {
            PrivacyPreset::Custom => "Custom Region",
            PrivacyPreset::ValorantMinimap => "Valorant Minimap (Top-Left)",
            PrivacyPreset::Cs2Radar => "CS2 Lobby / Radar Mask",
            PrivacyPreset::LeagueMinimap => "League Minimap (Bottom-Right)",
            PrivacyPreset::RustMapInfo => "Rust Map / Server Info",
        }
    }
    pub fn all() -> [PrivacyPreset; 5] {
        [
            PrivacyPreset::ValorantMinimap,
            PrivacyPreset::Cs2Radar,
            PrivacyPreset::LeagueMinimap,
            PrivacyPreset::RustMapInfo,
            PrivacyPreset::Custom,
        ]
    }
    /// Recommended `(x, y, width, height)` in 1920x1080 canvas coordinates.
    pub fn rect_1080p(self) -> (f32, f32, f32, f32) {
        match self {
            PrivacyPreset::ValorantMinimap => (20.0, 20.0, 350.0, 350.0),
            PrivacyPreset::Cs2Radar => (16.0, 16.0, 320.0, 320.0),
            PrivacyPreset::LeagueMinimap => (1620.0, 780.0, 280.0, 280.0),
            PrivacyPreset::RustMapInfo => (1500.0, 20.0, 400.0, 240.0),
            PrivacyPreset::Custom => (140.0, 140.0, 320.0, 240.0),
        }
    }
}

/// Optional capture source binding for a Scene (Display, Window, or Auto-Game `.exe` trigger).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SceneSourceBinding {
    Display { monitor_index: u32 },
    Window { title: String, exe_name: String },
    AutoGame { exe_name: String },
}

impl Default for SceneSourceBinding {
    fn default() -> Self {
        SceneSourceBinding::Display { monitor_index: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WebcamLut {
    #[default]
    Natural,
    CinematicWarm,
    CoolStudio,
    EsportsCrisp,
    CyberNeon,
    NoirBw,
}

impl WebcamLut {
    pub fn label(self) -> &'static str {
        match self {
            WebcamLut::Natural => "Natural",
            WebcamLut::CinematicWarm => "Cinematic Warm",
            WebcamLut::CoolStudio => "Cool Studio",
            WebcamLut::EsportsCrisp => "Esports Crisp",
            WebcamLut::CyberNeon => "Cyber Neon",
            WebcamLut::NoirBw => "Noir B&W",
        }
    }

    pub fn all() -> [WebcamLut; 6] {
        [
            WebcamLut::Natural,
            WebcamLut::CinematicWarm,
            WebcamLut::CoolStudio,
            WebcamLut::EsportsCrisp,
            WebcamLut::CyberNeon,
            WebcamLut::NoirBw,
        ]
    }
}

fn default_lut_intensity() -> f32 {
    0.75
}

fn default_edge_blur_radius() -> f32 {
    0.55
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WebcamShape {
    Rectangle,
    #[default]
    RoundedCard,
    Circle,
    Hexagon,
}

impl WebcamShape {
    pub fn label(self) -> &'static str {
        match self {
            WebcamShape::Rectangle => "Rectangle",
            WebcamShape::RoundedCard => "Rounded Card",
            WebcamShape::Circle => "Circle",
            WebcamShape::Hexagon => "Hexagon",
        }
    }

    pub fn all() -> [WebcamShape; 4] {
        [
            WebcamShape::Rectangle,
            WebcamShape::RoundedCard,
            WebcamShape::Circle,
            WebcamShape::Hexagon,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CounterMode {
    #[default]
    DaysWithoutOff,
    DeathCounter,
    WinLoss,
    Custom,
}

impl CounterMode {
    pub fn label(self) -> &'static str {
        match self {
            CounterMode::DaysWithoutOff => "Days Without Off (Streak)",
            CounterMode::DeathCounter => "Death Counter",
            CounterMode::WinLoss => "Win / Loss Tracker",
            CounterMode::Custom => "Custom Counter",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            CounterMode::DaysWithoutOff => "Streak",
            CounterMode::DeathCounter => "Deaths",
            CounterMode::WinLoss => "W / L",
            CounterMode::Custom => "Custom",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            CounterMode::DaysWithoutOff => "DAYS WITHOUT OFF",
            CounterMode::DeathCounter => "DEATHS",
            CounterMode::WinLoss => "WIN / LOSS",
            CounterMode::Custom => "COUNTER",
        }
    }

    pub fn all() -> [CounterMode; 4] {
        [
            CounterMode::DaysWithoutOff,
            CounterMode::DeathCounter,
            CounterMode::WinLoss,
            CounterMode::Custom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CountdownMode {
    #[default]
    Countdown,
    CountUp,
    Subathon,
}

impl CountdownMode {
    pub fn label(self) -> &'static str {
        match self {
            CountdownMode::Countdown => "Countdown Timer",
            CountdownMode::CountUp => "Count-Up Stopwatch",
            CountdownMode::Subathon => "Subathon Timer (+Time on Sub/Donate)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            CountdownMode::Countdown => "Countdown",
            CountdownMode::CountUp => "Stopwatch",
            CountdownMode::Subathon => "Subathon",
        }
    }

    pub fn all() -> [CountdownMode; 3] {
        [
            CountdownMode::Countdown,
            CountdownMode::CountUp,
            CountdownMode::Subathon,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPetSpecies {
    #[default]
    MiniOx,
    CyberCat,
    ArcticFox,
    PixelDragon,
    SlimeBuddy,
}

impl OverlayPetSpecies {
    pub fn label(self) -> &'static str {
        match self {
            OverlayPetSpecies::MiniOx => "Mini Ox",
            OverlayPetSpecies::CyberCat => "Cyber Cat",
            OverlayPetSpecies::ArcticFox => "Arctic Fox",
            OverlayPetSpecies::PixelDragon => "Pixel Dragon",
            OverlayPetSpecies::SlimeBuddy => "Slime Buddy",
        }
    }

    pub fn all() -> [OverlayPetSpecies; 5] {
        [
            OverlayPetSpecies::MiniOx,
            OverlayPetSpecies::CyberCat,
            OverlayPetSpecies::ArcticFox,
            OverlayPetSpecies::PixelDragon,
            OverlayPetSpecies::SlimeBuddy,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPetStyle {
    #[default]
    PixelArt,
    CuteDrawn,
}

impl OverlayPetStyle {
    pub fn label(self) -> &'static str {
        match self {
            OverlayPetStyle::PixelArt => "Pixel Art (8-Bit)",
            OverlayPetStyle::CuteDrawn => "Cute Drawn (Vector)",
        }
    }

    pub fn all() -> [OverlayPetStyle; 2] {
        [OverlayPetStyle::PixelArt, OverlayPetStyle::CuteDrawn]
    }
}

/// Unlockable Stream Pets 2.0 cosmetics rendered right on the pet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PetAccessory {
    #[default]
    None,
    GamingHeadset,
    Crown,
    Sunglasses,
    WizardHat,
    StreamerScarf,
}

impl PetAccessory {
    pub fn label(self) -> &'static str {
        match self {
            PetAccessory::None => "None",
            PetAccessory::GamingHeadset => "Gaming Headset",
            PetAccessory::Crown => "Crown",
            PetAccessory::Sunglasses => "Sunglasses",
            PetAccessory::WizardHat => "Wizard Hat",
            PetAccessory::StreamerScarf => "Streamer Scarf",
        }
    }

    pub fn all() -> [PetAccessory; 6] {
        [
            PetAccessory::None,
            PetAccessory::GamingHeadset,
            PetAccessory::Crown,
            PetAccessory::Sunglasses,
            PetAccessory::WizardHat,
            PetAccessory::StreamerScarf,
        ]
    }
}

/// Per-source composable Filter Stack entry (OBS-grade Filters modal).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "filter", rename_all = "snake_case")]
pub enum SourceFilterKind {
    CropPad {
        top: f32,
        bottom: f32,
        left: f32,
        right: f32,
    },
    ChromaKey {
        color: String,
        similarity: f32,
        smoothness: f32,
    },
    ColorCorrection {
        brightness: f32,
        contrast: f32,
        saturation: f32,
        gamma: f32,
        opacity: f32,
    },
    CornerBorder {
        corner_radius: f32,
        border_width: f32,
        border_color: String,
    },
    BlurPixelate {
        pixelate: bool,
        strength: f32,
    },
    ShadowGlow {
        shadow_blur: f32,
        outer_glow: f32,
        glow_color: String,
    },
    AudioNoiseSuppress {
        rnnoise_enabled: bool,
    },
    AudioGain {
        gain_db: f32,
    },
    AudioLimiter {
        threshold_db: f32,
    },
}

impl SourceFilterKind {
    pub fn label(&self) -> &'static str {
        match self {
            SourceFilterKind::CropPad { .. } => "Crop / Pad",
            SourceFilterKind::ChromaKey { .. } => "Chroma Key (Green Screen)",
            SourceFilterKind::ColorCorrection { .. } => "Color Correction",
            SourceFilterKind::CornerBorder { .. } => "Corner Radius & Border",
            SourceFilterKind::BlurPixelate { .. } => "Blur / Privacy Pixelate",
            SourceFilterKind::ShadowGlow { .. } => "Drop Shadow / Outer Glow",
            SourceFilterKind::AudioNoiseSuppress { .. } => "Audio Noise Suppression (RNNoise)",
            SourceFilterKind::AudioGain { .. } => "Audio Gain",
            SourceFilterKind::AudioLimiter { .. } => "Audio Limiter",
        }
    }

    pub fn default_presets() -> Vec<SourceFilterKind> {
        vec![
            SourceFilterKind::CropPad { top: 0.0, bottom: 0.0, left: 0.0, right: 0.0 },
            SourceFilterKind::ChromaKey { color: "#00FF00".into(), similarity: 0.34, smoothness: 0.12 },
            SourceFilterKind::ColorCorrection { brightness: 0.0, contrast: 1.0, saturation: 1.0, gamma: 1.0, opacity: 1.0 },
            SourceFilterKind::CornerBorder { corner_radius: 10.0, border_width: 2.0, border_color: "#3B82F6".into() },
            SourceFilterKind::BlurPixelate { pixelate: false, strength: 0.5 },
            SourceFilterKind::ShadowGlow { shadow_blur: 10.0, outer_glow: 8.0, glow_color: "#3B82F6".into() },
            SourceFilterKind::AudioNoiseSuppress { rnnoise_enabled: true },
            SourceFilterKind::AudioGain { gain_db: 0.0 },
            SourceFilterKind::AudioLimiter { threshold_db: -1.0 },
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceFilter {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub kind: SourceFilterKind,
}

impl Default for SourceFilter {
    fn default() -> Self {
        Self {
            id: "flt-1".into(),
            name: "Color Correction".into(),
            enabled: true,
            kind: SourceFilterKind::ColorCorrection {
                brightness: 0.0,
                contrast: 1.0,
                saturation: 1.0,
                gamma: 1.0,
                opacity: 1.0,
            },
        }
    }
}

/// Computes elapsed whole days since a `YYYY-MM-DD` start date (clamped >= 0).
pub fn days_since_date_str(start_date: &str) -> Option<i64> {
    let s = start_date.trim();
    if s.is_empty() {
        return None;
    }
    let start = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?;
    let today = chrono::Local::now().date_naive();
    Some((today - start).num_days().max(0))
}

/// Computes win-rate percentage `0.0..=100.0`.
pub fn win_rate_pct(wins: i64, losses: i64) -> f32 {
    let w = wins.max(0) as f32;
    let l = losses.max(0) as f32;
    let total = w + l;
    if total <= 0.0 {
        0.0
    } else {
        (w / total) * 100.0
    }
}

/// Formats seconds as `HH:MM:SS` (or `MM:SS` when under 1 hour).
pub fn format_timer_secs(secs: f64) -> String {
    let total = secs.max(0.0).ceil() as u64;
    let h = total / 3600;
    let m = (total / 60) % 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Built-in visual style presets for `AlertBox` (Donates, Subs, Follows, Raids, Bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlertVisualStyle {
    #[default]
    BroadcastPro,
    MinimalPill,
    ObsidianGlass,
    RetroPixel,
}

impl AlertVisualStyle {
    pub fn label(self) -> &'static str {
        match self {
            AlertVisualStyle::BroadcastPro => "Broadcast Pro",
            AlertVisualStyle::MinimalPill => "Minimal Pill",
            AlertVisualStyle::ObsidianGlass => "Obsidian Glass",
            AlertVisualStyle::RetroPixel => "Retro Pixel",
        }
    }

    pub fn all() -> [AlertVisualStyle; 4] {
        [
            AlertVisualStyle::BroadcastPro,
            AlertVisualStyle::MinimalPill,
            AlertVisualStyle::ObsidianGlass,
            AlertVisualStyle::RetroPixel,
        ]
    }
}

/// Entrance animation for `AlertBox`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlertEntranceAnim {
    #[default]
    SlideUp,
    Fade,
    Pop,
}

impl AlertEntranceAnim {
    pub fn label(self) -> &'static str {
        match self {
            AlertEntranceAnim::SlideUp => "Slide Up",
            AlertEntranceAnim::Fade => "Fade",
            AlertEntranceAnim::Pop => "Pop",
        }
    }

    pub fn all() -> [AlertEntranceAnim; 3] {
        [
            AlertEntranceAnim::SlideUp,
            AlertEntranceAnim::Fade,
            AlertEntranceAnim::Pop,
        ]
    }
}

/// Formats an AlertBox message template substituting `{user}`, `{amount}`, and `{detail}`.
pub fn format_alert_template(
    template: &str,
    user: &str,
    amount: Option<f32>,
    detail: &str,
) -> String {
    let t = template.trim();
    if t.is_empty() {
        return detail.to_string();
    }
    let amt_str = match amount {
        Some(v) => format!("{v:.2}"),
        None => "0.00".into(),
    };
    t.replace("{user}", user)
        .replace("{amount}", &amt_str)
        .replace("{detail}", detail)
}

fn default_alert_text_color() -> String {
    "#F3F6FC".into()
}

fn default_alert_font_size() -> f32 {
    24.0
}

fn default_alert_duration_secs() -> f32 {
    5.0
}

fn default_alert_template() -> String {
    String::new()
}

fn default_goal_corner_radius() -> f32 {
    8.0
}

fn default_goal_font_size() -> f32 {
    20.0
}

fn default_true_flag() -> bool {
    true
}

fn default_webcam_res_preset() -> String {
    "auto".to_string()
}

fn default_webcam_corner_radius() -> f32 {
    16.0
}

fn default_phone_cam_port() -> u16 {
    9847
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WidgetKind {
    ChatBox {
        max_messages: usize,
        font_size: f32,
        accent_bar: bool,
        #[serde(default)]
        message_pill_backdrop: bool,
        /// Auto-fade messages after N seconds (`0` = Never, `15`, `30`).
        #[serde(default)]
        fade_after_secs: u32,
        #[serde(default = "default_true_flag")]
        show_platform_badges: bool,
    },
    TextLabel {
        text: String,
        font_size: f32,
        color: String,
        pill_backdrop: bool,
        bg_opacity: f32,
    },
    ImageWidget {
        path: String,
        lock_aspect: bool,
        aspect_ratio: f32,
    },
    GoalBar {
        label: String,
        current: u32,
        target: u32,
        accent_color: String,
        #[serde(default = "default_goal_corner_radius")]
        corner_radius: f32,
        #[serde(default = "default_goal_font_size")]
        font_size: f32,
    },
    StatusBadge {
        mode: StatusBadgeMode,
        custom_label: String,
        accent_color: String,
    },
    AlertBox {
        custom_image_path: String,
        custom_sound_path: String,
        #[serde(default)]
        visual_style: AlertVisualStyle,
        #[serde(default)]
        accent_color: String,
        #[serde(default = "default_alert_text_color")]
        text_color: String,
        #[serde(default = "default_alert_font_size")]
        font_size: f32,
        #[serde(default = "default_alert_duration_secs")]
        duration_secs: f32,
        #[serde(default)]
        entrance: AlertEntranceAnim,
        #[serde(default = "default_alert_template")]
        message_template: String,
    },
    PrivacyMask {
        mode: PrivacyMaskMode,
        preset: PrivacyPreset,
    },
    GiveawayWidget {
        title: String,
        accent_color: String,
    },
    PetWidget {
        species: OverlayPetSpecies,
        style: OverlayPetStyle,
        show_speech_bubble: bool,
        show_stats_bar: bool,
        #[serde(default)]
        accessory: PetAccessory,
        #[serde(default)]
        custom_image_path: String,
    },
    CounterWidget {
        mode: CounterMode,
        label: String,
        prefix: String,
        value: i64,
        secondary_value: i64,
        step: i64,
        start_date: String,
        chat_command: String,
        accent_color: String,
    },
    CountdownWidget {
        mode: CountdownMode,
        label: String,
        remaining_secs: f64,
        initial_secs: f64,
        running: bool,
        end_message: String,
        secs_per_sub: u32,
        secs_per_euro: u32,
        accent_color: String,
    },
    WebcamWidget {
        device_name: String,
        shape: WebcamShape,
        flip_h: bool,
        zoom: f32,
        brightness: f32,
        contrast: f32,
        chroma_key_enabled: bool,
        chroma_color: String,
        chroma_similarity: f32,
        chroma_smoothness: f32,
        #[serde(default)]
        lut: WebcamLut,
        #[serde(default = "default_lut_intensity")]
        lut_intensity: f32,
        #[serde(default)]
        edge_blur_enabled: bool,
        #[serde(default = "default_edge_blur_radius")]
        edge_blur_radius: f32,
        #[serde(default)]
        audio_reactive_border: bool,
        #[serde(default)]
        flip_v: bool,
        #[serde(default = "default_webcam_res_preset")]
        resolution_preset: String,
        #[serde(default = "default_webcam_corner_radius")]
        corner_radius: f32,
        #[serde(default = "default_true_flag")]
        deactivate_when_hidden: bool,
    },
    /// Wireless/USB Phone Camera source receiving low-latency MJPEG frames from StreamOx Mobile.
    PhoneCameraWidget {
        #[serde(default = "default_phone_cam_port")]
        port: u16,
        #[serde(default)]
        rotation_deg: u16,
        #[serde(default)]
        flip_h: bool,
        #[serde(default = "default_webcam_corner_radius")]
        corner_radius: f32,
        #[serde(default = "default_true_flag")]
        deactivate_when_hidden: bool,
    },
    PollWidget {
        title: String,
        accent_color: String,
    },
    IrlCameraWidget {
        show_signal_badge: bool,
    },
    IrlTelemetryWidget {
        show_signal: bool,
        show_location: bool,
        show_speed: bool,
        custom_location: String,
        privacy_fuzz: bool,
    },
    /// v1.1 Live IRL Map with built-in Home Privacy Zone anti-dox protection.
    IrlMapWidget {
        show_trail: bool,
        show_speed: bool,
        show_city: bool,
        use_osm_tiles: bool,
        zoom_level: u8,
        accent_color: String,
    },
    /// v1.1 Live Heart Rate Monitor ("Tep") with BPM-synced pulsing heart & waveform.
    HeartRateWidget {
        show_sparkline: bool,
        show_label: bool,
        label: String,
        warn_bpm: u16,
        high_bpm: u16,
        accent_color: String,
    },
    /// v1.2 Local Video / Media Layer (`.mp4`, `.webm`, `.mov`, `.gif`) with Trim, Loop, Speed & Chroma Key.
    VideoWidget {
        path: String,
        loop_video: bool,
        speed: f32,
        trim_start_secs: f32,
        trim_end_secs: f32,
        volume: f32,
        vod_exclude: bool,
        chroma_key_enabled: bool,
        chroma_color: String,
        chroma_similarity: f32,
        chroma_smoothness: f32,
    },
    /// v1.2 Built-In Streamer-Friendly YouTube Player (VOD-Safe by default, Audio-Only or Mini Card + `!sr` queue).
    YouTubeWidget {
        url: String,
        title: String,
        queue: Vec<String>,
        playing: bool,
        volume: f32,
        vod_exclude: bool,
        audio_only_card: bool,
        allow_chat_sr: bool,
    },
    /// v1.2 Solid / Gradient Shape & Divider Bar for designing custom overlays from scratch.
    ShapeWidget {
        fill_color: String,
        gradient_end_color: String,
        use_gradient: bool,
        corner_radius: f32,
        border_color: String,
        border_width: f32,
    },
    /// v1.2 Lightweight Web / Browser Source URL slot (zero overhead when unused).
    BrowserSourceWidget {
        url: String,
        css_note: String,
        width_px: u32,
        height_px: u32,
        muted: bool,
    },
    /// v1.2 1-Click Guest Cam Invite feed (`/guest` browser camera stream).
    GuestCamWidget {
        guest_label: String,
        show_badge: bool,
        rounded: bool,
    },
    /// v1.3 First-class Multi-Layer Display Capture (stack multiple monitors per scene!).
    DisplayCapture {
        monitor_index: u32,
        capture_cursor: bool,
    },
    /// v1.3 First-class Specific Window Capture layer.
    WindowCapture {
        title: String,
        #[serde(default)]
        window_class: String,
        exe_name: String,
        #[serde(default)]
        match_priority: WindowMatchPriority,
        capture_cursor: bool,
    },
    /// v1.3+ OBS-parity Game / Fullscreen Capture layer with Mode, Window Match Priority,
    /// Capture Audio (BETA) Process Loopback, Framerate Limit, Transparency & Anti-Cheat hook.
    GameCapture {
        #[serde(default)]
        mode: GameCaptureMode,
        #[serde(default)]
        window_title: String,
        #[serde(default)]
        window_class: String,
        exe_name: String,
        #[serde(default)]
        match_priority: WindowMatchPriority,
        auto_detect_foreground: bool,
        capture_cursor: bool,
        #[serde(default)]
        capture_audio: bool,
        #[serde(default)]
        limit_framerate: bool,
        #[serde(default)]
        allow_transparency: bool,
        #[serde(default = "default_true_flag")]
        anti_cheat_hook: bool,
    },
    /// v1.3 Nested Scene layer (embed any reusable scene inside another, with cycle protection).
    NestedScene {
        target_scene_id: String,
    },
    /// v1.3 Local Image Slideshow with crossfade transition.
    ImageSlideshow {
        paths: Vec<String>,
        slide_duration_secs: f32,
        transition_secs: f32,
        shuffle: bool,
    },
    /// v1.3 Scene / Global Audio Input Capture (Mic) wired into the Audio Mixer.
    AudioInputSource {
        device_name: String,
        gain_pct: f32,
        muted: bool,
    },
    /// v1.3 Scene / Global Audio Output Capture (Desktop Audio).
    AudioOutputSource {
        device_name: String,
        gain_pct: f32,
        muted: bool,
        vod_track: bool,
    },
    /// v1.3+ Per-App Audio Capture Source (Windows 10/11 WASAPI Process Loopback with Window Match Priority).
    AppAudioSource {
        app_name: String,
        #[serde(default)]
        window_title: String,
        #[serde(default)]
        window_class: String,
        exe_name: String,
        #[serde(default)]
        match_priority: WindowMatchPriority,
        gain_pct: f32,
        muted: bool,
        vod_track: bool,
    },
    /// v1.5 Live On-Stream Instant Replay overlay (`0.5x` / `0.75x` / `1.0x` + REPLAY badge + progress bar).
    ReplayWidget {
        duration_secs: f32,
        speed: f32,
        show_badge: bool,
        accent_color: String,
    },
    /// v1.5 Audio-Reactive Equalizer / Spectrum Visualizer driven by live WASAPI Mic or Desktop audio.
    AudioVisualizerWidget {
        /// `"mic"` or `"desktop"`
        source: String,
        bar_count: usize,
        accent_color: String,
        mirror_bars: bool,
    },
    /// v1.5 Cross-Platform Chat Mini-Game Stage (`Chat Race`, `Live Trivia`, `Chat Boss Fight`).
    MiniGameWidget {
        preferred_game: String,
        accent_color: String,
    },
}

impl WidgetKind {
    pub fn default_alert_box() -> Self {
        WidgetKind::AlertBox {
            custom_image_path: String::new(),
            custom_sound_path: String::new(),
            visual_style: AlertVisualStyle::BroadcastPro,
            accent_color: String::new(),
            text_color: default_alert_text_color(),
            font_size: default_alert_font_size(),
            duration_secs: default_alert_duration_secs(),
            entrance: AlertEntranceAnim::SlideUp,
            message_template: String::new(),
        }
    }

    pub fn default_goal_bar(label: impl Into<String>, current: u32, target: u32, accent_color: impl Into<String>) -> Self {
        WidgetKind::GoalBar {
            label: label.into(),
            current,
            target,
            accent_color: accent_color.into(),
            corner_radius: default_goal_corner_radius(),
            font_size: default_goal_font_size(),
        }
    }

    pub fn default_chat_box(max_messages: usize, font_size: f32, accent_bar: bool) -> Self {
        WidgetKind::ChatBox {
            max_messages,
            font_size,
            accent_bar,
            message_pill_backdrop: false,
            fade_after_secs: 0,
            show_platform_badges: true,
        }
    }

    pub fn badge_name(&self) -> &'static str {
        match self {
            WidgetKind::ChatBox { .. } => "CHAT BOX",
            WidgetKind::TextLabel { .. } => "TEXT",
            WidgetKind::ImageWidget { .. } => "IMAGE",
            WidgetKind::GoalBar { .. } => "GOAL BAR",
            WidgetKind::StatusBadge { .. } => "BADGE",
            WidgetKind::AlertBox { .. } => "ALERT BOX",
            WidgetKind::PrivacyMask { .. } => "PRIVACY MASK",
            WidgetKind::GiveawayWidget { .. } => "GIVEAWAY",
            WidgetKind::PetWidget { .. } => "STREAM PET",
            WidgetKind::CounterWidget { .. } => "COUNTER",
            WidgetKind::CountdownWidget { .. } => "TIMER",
            WidgetKind::WebcamWidget { .. } => "WEBCAM",
            WidgetKind::PhoneCameraWidget { .. } => "PHONE CAM",
            WidgetKind::PollWidget { .. } => "LIVE POLL",
            WidgetKind::IrlCameraWidget { .. } => "IRL CAMERA",
            WidgetKind::IrlTelemetryWidget { .. } => "IRL TELEMETRY",
            WidgetKind::IrlMapWidget { .. } => "IRL MAP",
            WidgetKind::HeartRateWidget { .. } => "HEART RATE",
            WidgetKind::VideoWidget { .. } => "VIDEO / MEDIA",
            WidgetKind::YouTubeWidget { .. } => "YOUTUBE PLAYER",
            WidgetKind::ShapeWidget { .. } => "SHAPE / BAR",
            WidgetKind::BrowserSourceWidget { .. } => "WEB SOURCE",
            WidgetKind::GuestCamWidget { .. } => "GUEST CAM",
            WidgetKind::DisplayCapture { .. } => "DISPLAY",
            WidgetKind::WindowCapture { .. } => "WINDOW",
            WidgetKind::GameCapture { .. } => "GAME CAPTURE",
            WidgetKind::NestedScene { .. } => "NESTED SCENE",
            WidgetKind::ImageSlideshow { .. } => "SLIDESHOW",
            WidgetKind::AudioInputSource { .. } => "AUDIO INPUT",
            WidgetKind::AudioOutputSource { .. } => "AUDIO OUTPUT",
            WidgetKind::AppAudioSource { .. } => "APP AUDIO",
            WidgetKind::ReplayWidget { .. } => "INSTANT REPLAY",
            WidgetKind::AudioVisualizerWidget { .. } => "AUDIO EQ",
            WidgetKind::MiniGameWidget { .. } => "CHAT MINI-GAME",
        }
    }

    pub fn is_audio_only(&self) -> bool {
        matches!(
            self,
            WidgetKind::AudioInputSource { .. }
                | WidgetKind::AudioOutputSource { .. }
                | WidgetKind::AppAudioSource { .. }
        )
    }
}

/// Photoshop-lite layer blend style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayerBlendMode {
    #[default]
    Normal,
    SoftGlass,
    AdditiveGlow,
}

impl LayerBlendMode {
    pub fn label(self) -> &'static str {
        match self {
            LayerBlendMode::Normal => "Normal",
            LayerBlendMode::SoftGlass => "Soft Glass",
            LayerBlendMode::AdditiveGlow => "Additive Glow",
        }
    }
    pub fn all() -> [LayerBlendMode; 3] {
        [LayerBlendMode::Normal, LayerBlendMode::SoftGlass, LayerBlendMode::AdditiveGlow]
    }
}

/// Photoshop-lite per-layer visual transform & styling controls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerStyle {
    pub rotation_deg: f32,
    pub corner_radius: Option<f32>,
    pub border_width: f32,
    pub border_color: String,
    pub shadow_blur: f32,
    pub shadow_offset: [f32; 2],
    pub shadow_color: String,
    pub outer_glow: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub crop_top: f32,
    pub crop_bottom: f32,
    pub crop_left: f32,
    pub crop_right: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub tint_color: String,
    pub blend_mode: LayerBlendMode,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self {
            rotation_deg: 0.0,
            corner_radius: None,
            border_width: 0.0,
            border_color: "#2563EB".into(),
            shadow_blur: 0.0,
            shadow_offset: [0.0, 6.0],
            shadow_color: "#000000".into(),
            outer_glow: 0.0,
            flip_h: false,
            flip_v: false,
            crop_top: 0.0,
            crop_bottom: 0.0,
            crop_left: 0.0,
            crop_right: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            tint_color: String::new(),
            blend_mode: LayerBlendMode::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EntranceAnim {
    #[default]
    None,
    FadeIn,
    PopScale,
    SlideLeft,
    SlideRight,
    SlideUp,
    GlitchIn,
    PixelWipe,
}

impl EntranceAnim {
    pub fn label(self) -> &'static str {
        match self {
            EntranceAnim::None => "None",
            EntranceAnim::FadeIn => "Fade In",
            EntranceAnim::PopScale => "Pop Scale",
            EntranceAnim::SlideLeft => "Slide Left",
            EntranceAnim::SlideRight => "Slide Right",
            EntranceAnim::SlideUp => "Slide Up",
            EntranceAnim::GlitchIn => "Glitch In",
            EntranceAnim::PixelWipe => "Pixel Wipe",
        }
    }
    pub fn all() -> [EntranceAnim; 8] {
        [
            EntranceAnim::None,
            EntranceAnim::FadeIn,
            EntranceAnim::PopScale,
            EntranceAnim::SlideLeft,
            EntranceAnim::SlideRight,
            EntranceAnim::SlideUp,
            EntranceAnim::GlitchIn,
            EntranceAnim::PixelWipe,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IdleAnim {
    #[default]
    None,
    GentleFloat,
    HeartbeatPulse,
    NeonGlowBreathe,
    SlowSpin,
    Bounce,
    RgbAccentCycle,
    Wiggle,
}

impl IdleAnim {
    pub fn label(self) -> &'static str {
        match self {
            IdleAnim::None => "None",
            IdleAnim::GentleFloat => "Gentle Float",
            IdleAnim::HeartbeatPulse => "Heartbeat Pulse",
            IdleAnim::NeonGlowBreathe => "Neon Glow Breathe",
            IdleAnim::SlowSpin => "Slow Spin",
            IdleAnim::Bounce => "Bounce",
            IdleAnim::RgbAccentCycle => "RGB Accent Cycle",
            IdleAnim::Wiggle => "Wiggle",
        }
    }
    pub fn all() -> [IdleAnim; 8] {
        [
            IdleAnim::None,
            IdleAnim::GentleFloat,
            IdleAnim::HeartbeatPulse,
            IdleAnim::NeonGlowBreathe,
            IdleAnim::SlowSpin,
            IdleAnim::Bounce,
            IdleAnim::RgbAccentCycle,
            IdleAnim::Wiggle,
        ]
    }
}

/// No-code per-layer animation settings (entrance + continuous idle loop).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerAnimation {
    pub entrance: EntranceAnim,
    pub idle: IdleAnim,
    pub speed: f32,
    pub intensity: f32,
}

impl Default for LayerAnimation {
    fn default() -> Self {
        Self {
            entrance: EntranceAnim::None,
            idle: IdleAnim::None,
            speed: 1.0,
            intensity: 1.0,
        }
    }
}

/// Evaluated per-frame animation offsets/scales from `LayerAnimation`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimFrameTransform {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub alpha_mul: f32,
    pub glow_mul: f32,
    pub rgb_hue_deg: Option<f32>,
}

impl Default for AnimFrameTransform {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
            alpha_mul: 1.0,
            glow_mul: 1.0,
            rgb_hue_deg: None,
        }
    }
}

/// Smooth cubic ease-out (`0..=1 -> 0..=1`) with optional overshoot for PopScale.
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

/// Computes combined entrance + idle animation frame transform cleanly (pure math, 100% deterministic).
pub fn evaluate_layer_animation(
    anim: &LayerAnimation,
    time_secs: f32,
    entrance_age_secs: Option<f32>,
) -> AnimFrameTransform {
    let mut out = AnimFrameTransform::default();
    let spd = anim.speed.clamp(0.2, 3.0);
    let amp = anim.intensity.clamp(0.1, 2.5);

    if let Some(age) = entrance_age_secs {
        let dur = (0.55 / spd).max(0.15);
        if age < dur {
            let p = ease_out_cubic((age / dur).clamp(0.0, 1.0));
            match anim.entrance {
                EntranceAnim::None => {}
                EntranceAnim::FadeIn => out.alpha_mul *= p,
                EntranceAnim::PopScale => {
                    out.alpha_mul *= p;
                    out.scale *= 0.65 + 0.35 * p + 0.08 * (p * std::f32::consts::PI).sin();
                }
                EntranceAnim::SlideLeft => {
                    out.alpha_mul *= p;
                    out.dx -= (1.0 - p) * 140.0 * amp;
                }
                EntranceAnim::SlideRight => {
                    out.alpha_mul *= p;
                    out.dx += (1.0 - p) * 140.0 * amp;
                }
                EntranceAnim::SlideUp => {
                    out.alpha_mul *= p;
                    out.dy += (1.0 - p) * 110.0 * amp;
                }
                EntranceAnim::GlitchIn => {
                    out.alpha_mul *= p;
                    let jitter = (age * 70.0).sin() * (1.0 - p) * 28.0 * amp;
                    out.dx += jitter;
                }
                EntranceAnim::PixelWipe => {
                    out.alpha_mul *= ((p * 6.0).floor() / 6.0).clamp(0.15, 1.0);
                }
            }
        }
    }

    let t = time_secs * spd;
    match anim.idle {
        IdleAnim::None => {}
        IdleAnim::GentleFloat => {
            out.dy += (t * 2.1).sin() * 8.0 * amp;
        }
        IdleAnim::HeartbeatPulse => {
            let ph = (t * 1.25).fract();
            let beat = (-((ph - 0.14) / 0.07).powi(2)).exp();
            out.scale *= 1.0 + 0.07 * amp * beat;
        }
        IdleAnim::NeonGlowBreathe => {
            out.glow_mul = 0.55 + 0.65 * (0.5 + 0.5 * (t * 2.6).sin()) * amp;
        }
        IdleAnim::SlowSpin => {
            out.dx += (t * 1.4).cos() * 4.0 * amp;
            out.dy += (t * 1.4).sin() * 4.0 * amp;
        }
        IdleAnim::Bounce => {
            out.dy -= (t * 3.4).sin().abs() * 14.0 * amp;
        }
        IdleAnim::RgbAccentCycle => {
            out.rgb_hue_deg = Some((t * 72.0) % 360.0);
        }
        IdleAnim::Wiggle => {
            out.dx += (t * 7.5).sin() * 5.0 * amp;
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayWidget {
    pub id: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub style: LayerStyle,
    pub anim: LayerAnimation,
    #[serde(default)]
    pub filters: Vec<SourceFilter>,
    pub kind: WidgetKind,
}

impl Default for OverlayWidget {
    fn default() -> Self {
        Self {
            id: "widget-1".into(),
            name: "Text".into(),
            x: 80.0,
            y: 80.0,
            width: 420.0,
            height: 76.0,
            opacity: 1.0,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind: WidgetKind::TextLabel {
                text: "LIVE ON STREAMOX".into(),
                font_size: 40.0,
                color: "#F3F6FC".into(),
                pill_backdrop: true,
                bg_opacity: 0.72,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayScene {
    pub id: String,
    pub name: String,
    pub hotkey: Option<String>,
    pub source_binding: SceneSourceBinding,
    /// Optional stream category automatically synced when switching to this scene (e.g., `"IRL"`, `"Just Chatting"`).
    pub stream_category: Option<String>,
    /// Optional title override applied when switching to this scene.
    pub stream_title_override: Option<String>,
    /// Optional stream tags override applied when switching to this scene.
    pub stream_tags_override: Option<String>,
    /// Auto-sync `stream_category` to live platforms on scene switch (defaults to `true`).
    pub auto_sync_category: bool,
    pub canvas_width: f32,
    pub canvas_height: f32,
    pub widgets: Vec<OverlayWidget>,
    pub draw_layer: DrawLayer,
}

impl Default for OverlayScene {
    fn default() -> Self {
        Self::empty("scene-1", "Scene 1")
    }
}

impl OverlayScene {
    /// Creates a clean blank scene with zero widgets so streamers can build from scratch.
    pub fn empty(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            hotkey: None,
            source_binding: SceneSourceBinding::default(),
            stream_category: None,
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            widgets: Vec::new(),
            draw_layer: DrawLayer::default(),
        }
    }

    pub fn gaming() -> Self {
        Self {
            id: "scene-gaming".into(),
            name: "Gaming".into(),
            hotkey: Some("F1".into()),
            source_binding: SceneSourceBinding::default(),
            stream_category: Some("Gaming".into()),
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "chat-1".into(),
                    name: "Live Chat".into(),
                    x: 36.0,
                    y: 560.0,
                    width: 460.0,
                    height: 480.0,
                    opacity: 0.76,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(12, 24.0, true),
                },
                OverlayWidget {
                    id: "badge-1".into(),
                    name: "Live Badge".into(),
                    x: 1620.0,
                    y: 36.0,
                    width: 260.0,
                    height: 54.0,
                    opacity: 0.88,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::StatusBadge {
                        mode: StatusBadgeMode::LiveTimer,
                        custom_label: "STREAMOX".into(),
                        accent_color: "#2563EB".into(),
                    },
                },
                OverlayWidget {
                    id: "goal-1".into(),
                    name: "Follower Goal".into(),
                    x: 1440.0,
                    y: 970.0,
                    width: 440.0,
                    height: 72.0,
                    opacity: 0.86,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_goal_bar("Follower Goal", 18, 50, "#2563EB"),
                },
                OverlayWidget {
                    id: "alert-1".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 34.0,
                    width: 560.0,
                    height: 112.0,
                    opacity: 0.94,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                },
            ],
        }
    }

    pub fn just_chatting() -> Self {
        Self {
            id: "scene-chatting".into(),
            name: "Just Chatting".into(),
            hotkey: Some("F2".into()),
            source_binding: SceneSourceBinding::default(),
            stream_category: Some("Just Chatting".into()),
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "title-jc".into(),
                    name: "Header Label".into(),
                    x: 40.0,
                    y: 36.0,
                    width: 340.0,
                    height: 64.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "JUST CHATTING".into(),
                        font_size: 34.0,
                        color: "#F3F6FC".into(),
                        pill_backdrop: true,
                        bg_opacity: 0.78,
                    },
                },
                OverlayWidget {
                    id: "chat-jc".into(),
                    name: "Main Chat".into(),
                    x: 40.0,
                    y: 140.0,
                    width: 560.0,
                    height: 880.0,
                    opacity: 0.80,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(18, 26.0, true),
                },
                OverlayWidget {
                    id: "goal-jc".into(),
                    name: "Sub Goal".into(),
                    x: 1420.0,
                    y: 966.0,
                    width: 460.0,
                    height: 74.0,
                    opacity: 0.88,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_goal_bar("Monthly Sub Goal", 6, 20, "#2563EB"),
                },
                OverlayWidget {
                    id: "alert-jc".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 34.0,
                    width: 560.0,
                    height: 112.0,
                    opacity: 0.94,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                },
            ],
        }
    }

    pub fn starting_soon() -> Self {
        Self {
            id: "scene-starting".into(),
            name: "Starting Soon".into(),
            hotkey: Some("F1".into()),
            source_binding: SceneSourceBinding::default(),
            stream_category: Some("Just Chatting".into()),
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "start-bg".into(),
                    name: "Studio Gradient Backdrop".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                    opacity: 1.0,
                    visible: true,
                    locked: true,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::ShapeWidget {
                        fill_color: "#090C14".into(),
                        gradient_end_color: "#141D33".into(),
                        use_gradient: true,
                        corner_radius: 0.0,
                        border_color: "#2A52BE".into(),
                        border_width: 0.0,
                    },
                },
                OverlayWidget {
                    id: "start-title".into(),
                    name: "Starting Heading".into(),
                    x: 110.0,
                    y: 250.0,
                    width: 980.0,
                    height: 120.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "STARTING SOON".into(),
                        font_size: 76.0,
                        color: "#F5F7FA".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "start-sub".into(),
                    name: "Starting Subtitle".into(),
                    x: 110.0,
                    y: 374.0,
                    width: 920.0,
                    height: 58.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "Grab a drink, we're going live shortly".into(),
                        font_size: 30.0,
                        color: "#A6ACBE".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "start-countdown".into(),
                    name: "Starting Countdown".into(),
                    x: 110.0,
                    y: 470.0,
                    width: 480.0,
                    height: 152.0,
                    opacity: 0.96,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::CountdownWidget {
                        mode: CountdownMode::Countdown,
                        label: "LIVE IN".into(),
                        remaining_secs: 300.0,
                        initial_secs: 300.0,
                        running: true,
                        end_message: "GOING LIVE!".into(),
                        secs_per_sub: 60,
                        secs_per_euro: 30,
                        accent_color: "#2A52BE".into(),
                    },
                },
                OverlayWidget {
                    id: "start-socials".into(),
                    name: "Social Handles Strip".into(),
                    x: 110.0,
                    y: 948.0,
                    width: 1120.0,
                    height: 56.0,
                    opacity: 0.92,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "TWITCH / KICK / YOUTUBE / X / IG   ·   @yourhandle".into(),
                        font_size: 22.0,
                        color: "#DCE3F2".into(),
                        pill_backdrop: true,
                        bg_opacity: 0.78,
                    },
                },
                OverlayWidget {
                    id: "chat-start".into(),
                    name: "Pre-Stream Chat".into(),
                    x: 1360.0,
                    y: 460.0,
                    width: 490.0,
                    height: 544.0,
                    opacity: 0.84,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(12, 23.0, true),
                },
                OverlayWidget {
                    id: "alert-start".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 36.0,
                    width: 560.0,
                    height: 114.0,
                    opacity: 0.95,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                },
            ],
        }
    }

    pub fn be_right_back() -> Self {
        Self {
            id: "scene-brb".into(),
            name: "Be Right Back".into(),
            hotkey: Some("F2".into()),
            source_binding: SceneSourceBinding::default(),
            stream_category: None,
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "brb-bg".into(),
                    name: "Studio Gradient Backdrop".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                    opacity: 1.0,
                    visible: true,
                    locked: true,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::ShapeWidget {
                        fill_color: "#090C14".into(),
                        gradient_end_color: "#141D33".into(),
                        use_gradient: true,
                        corner_radius: 0.0,
                        border_color: "#2A52BE".into(),
                        border_width: 0.0,
                    },
                },
                OverlayWidget {
                    id: "brb-pulse".into(),
                    name: "Status Pulse Badge".into(),
                    x: 110.0,
                    y: 230.0,
                    width: 280.0,
                    height: 52.0,
                    opacity: 0.94,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::StatusBadge {
                        mode: StatusBadgeMode::CustomLabel,
                        custom_label: "INTERMISSION".into(),
                        accent_color: "#2A52BE".into(),
                    },
                },
                OverlayWidget {
                    id: "brb-title".into(),
                    name: "BRB Heading".into(),
                    x: 110.0,
                    y: 310.0,
                    width: 960.0,
                    height: 120.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "BE RIGHT BACK".into(),
                        font_size: 76.0,
                        color: "#F5F7FA".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "brb-sub".into(),
                    name: "BRB Subtitle".into(),
                    x: 110.0,
                    y: 434.0,
                    width: 820.0,
                    height: 60.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "Quick break — back in a moment, keep chatting!".into(),
                        font_size: 29.0,
                        color: "#A6ACBE".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "chat-brb".into(),
                    name: "Mini Chat Slot".into(),
                    x: 1360.0,
                    y: 440.0,
                    width: 490.0,
                    height: 564.0,
                    opacity: 0.84,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(12, 23.0, true),
                },
                OverlayWidget {
                    id: "alert-brb".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 36.0,
                    width: 560.0,
                    height: 114.0,
                    opacity: 0.95,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                },
            ],
        }
    }

    pub fn stream_ending() -> Self {
        Self {
            id: "scene-ending".into(),
            name: "Stream Ending".into(),
            hotkey: Some("F3".into()),
            source_binding: SceneSourceBinding::default(),
            stream_category: None,
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "end-bg".into(),
                    name: "Studio Gradient Backdrop".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                    opacity: 1.0,
                    visible: true,
                    locked: true,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::ShapeWidget {
                        fill_color: "#090C14".into(),
                        gradient_end_color: "#141D33".into(),
                        use_gradient: true,
                        corner_radius: 0.0,
                        border_color: "#2A52BE".into(),
                        border_width: 0.0,
                    },
                },
                OverlayWidget {
                    id: "end-title".into(),
                    name: "Ending Heading".into(),
                    x: 110.0,
                    y: 300.0,
                    width: 1140.0,
                    height: 120.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "THANKS FOR WATCHING".into(),
                        font_size: 74.0,
                        color: "#F5F7FA".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "end-schedule".into(),
                    name: "Next Stream Schedule".into(),
                    x: 110.0,
                    y: 432.0,
                    width: 960.0,
                    height: 62.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "Next Stream: Tomorrow at 19:00 CET — See you there!".into(),
                        font_size: 30.0,
                        color: "#A6ACBE".into(),
                        pill_backdrop: false,
                        bg_opacity: 0.0,
                    },
                },
                OverlayWidget {
                    id: "end-socials".into(),
                    name: "Social Handles Strip".into(),
                    x: 110.0,
                    y: 948.0,
                    width: 1120.0,
                    height: 56.0,
                    opacity: 0.92,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::TextLabel {
                        text: "FOLLOW  ·  TWITCH / KICK / YOUTUBE / X / IG   @yourhandle".into(),
                        font_size: 22.0,
                        color: "#DCE3F2".into(),
                        pill_backdrop: true,
                        bg_opacity: 0.78,
                    },
                },
                OverlayWidget {
                    id: "chat-end".into(),
                    name: "Outro Chat".into(),
                    x: 1360.0,
                    y: 440.0,
                    width: 490.0,
                    height: 564.0,
                    opacity: 0.84,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(12, 23.0, true),
                },
            ],
        }
    }

    pub fn gameplay_webcam_frame() -> Self {
        Self {
            id: "scene-gameplay-cam".into(),
            name: "Gameplay + Webcam".into(),
            hotkey: Some("F4".into()),
            source_binding: SceneSourceBinding::Display { monitor_index: 0 },
            stream_category: None,
            stream_title_override: None,
            stream_tags_override: None,
            auto_sync_category: true,
            canvas_width: CANVAS_W,
            canvas_height: CANVAS_H,
            draw_layer: DrawLayer::default(),
            widgets: vec![
                OverlayWidget {
                    id: "gp-display".into(),
                    name: "Display Capture (16:9)".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                    opacity: 1.0,
                    visible: true,
                    locked: true,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::DisplayCapture {
                        monitor_index: 0,
                        capture_cursor: true,
                    },
                },
                OverlayWidget {
                    id: "gp-webcam".into(),
                    name: "Webcam Frame".into(),
                    x: 1492.0,
                    y: 716.0,
                    width: 392.0,
                    height: 236.0,
                    opacity: 1.0,
                    visible: true,
                    locked: false,
                    style: LayerStyle {
                        corner_radius: Some(10.0),
                        border_width: 2.5,
                        border_color: "#2A52BE".into(),
                        shadow_blur: 14.0,
                        ..Default::default()
                    },
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::WebcamWidget {
                        device_name: String::new(),
                        shape: WebcamShape::RoundedCard,
                        flip_h: true,
                        zoom: 1.0,
                        brightness: 0.0,
                        contrast: 1.0,
                        chroma_key_enabled: false,
                        chroma_color: "#00FF00".into(),
                        chroma_similarity: 0.34,
                        chroma_smoothness: 0.12,
                        lut: WebcamLut::Natural,
                        lut_intensity: 0.75,
                        edge_blur_enabled: false,
                        edge_blur_radius: 0.55,
                        audio_reactive_border: false,
                        flip_v: false,
                        resolution_preset: "auto".into(),
                        corner_radius: 16.0,
                        deactivate_when_hidden: true,
                    },
                },
                OverlayWidget {
                    id: "gp-goal".into(),
                    name: "Sub / Follower Goal".into(),
                    x: 1492.0,
                    y: 970.0,
                    width: 392.0,
                    height: 74.0,
                    opacity: 0.90,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_goal_bar("Follower Goal", 18, 50, "#2A52BE"),
                },
                OverlayWidget {
                    id: "gp-chat".into(),
                    name: "Live Chat".into(),
                    x: 34.0,
                    y: 590.0,
                    width: 440.0,
                    height: 454.0,
                    opacity: 0.80,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_chat_box(10, 22.0, true),
                },
                OverlayWidget {
                    id: "gp-alert".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 34.0,
                    width: 560.0,
                    height: 114.0,
                    opacity: 0.95,
                    visible: true,
                    locked: false,
                    style: LayerStyle::default(),
                    anim: LayerAnimation::default(),
                    filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                },
            ],
        }
    }

    pub fn unique_widget_id(&self, prefix: &str) -> String {
        let mut n = self.widgets.len() + 1;
        loop {
            let cand = format!("{prefix}-{n}");
            if !self.widgets.iter().any(|w| w.id == cand) {
                return cand;
            }
            n += 1;
        }
    }

    pub fn add_widget(&mut self, kind: WidgetKind) -> String {
        let off = ((self.widgets.len() % 8) as f32) * 28.0;
        let (prefix, name, w, h, opacity) = match &kind {
            WidgetKind::ChatBox { .. } => ("chat", "Chat Box", 460.0, 440.0, 0.78),
            WidgetKind::TextLabel { .. } => ("text", "Text Label", 380.0, 72.0, 1.0),
            WidgetKind::ImageWidget { .. } => ("img", "Image", 320.0, 240.0, 1.0),
            WidgetKind::GoalBar { .. } => ("goal", "Goal Bar", 440.0, 72.0, 0.88),
            WidgetKind::StatusBadge { .. } => ("badge", "Status Badge", 240.0, 52.0, 0.90),
            WidgetKind::AlertBox { .. } => ("alert", "Alert Box", 560.0, 112.0, 0.94),
            WidgetKind::PrivacyMask { preset, .. } => {
                let (_, _, pw, ph) = preset.rect_1080p();
                ("privacy", "Privacy Mask", pw, ph, 0.92)
            }
            WidgetKind::GiveawayWidget { .. } => ("giveaway", "Live Giveaway", 460.0, 148.0, 0.92),
            WidgetKind::PetWidget { .. } => ("pet", "Stream Pet", 320.0, 180.0, 1.0),
            WidgetKind::CounterWidget { mode, .. } => ("counter", mode.default_label(), 320.0, 88.0, 0.90),
            WidgetKind::CountdownWidget { mode, .. } => ("timer", mode.short_label(), 360.0, 108.0, 0.92),
            WidgetKind::WebcamWidget { shape, .. } => {
                let (ww, wh) = match shape {
                    WebcamShape::Circle | WebcamShape::Hexagon => (340.0, 340.0),
                    _ => (420.0, 240.0),
                };
                ("webcam", "Webcam", ww, wh, 1.0)
            }
            WidgetKind::PhoneCameraWidget { .. } => ("phonecam", "Phone Camera", 420.0, 240.0, 1.0),
            WidgetKind::PollWidget { .. } => ("poll", "Live Poll", 460.0, 240.0, 0.92),
            WidgetKind::IrlCameraWidget { .. } => ("irlcam", "IRL Mobile Camera", 1920.0, 1080.0, 1.0),
            WidgetKind::IrlTelemetryWidget { .. } => ("irlstat", "IRL Telemetry", 420.0, 74.0, 0.90),
            WidgetKind::IrlMapWidget { .. } => ("irlmap", "IRL Live Map", 340.0, 260.0, 0.92),
            WidgetKind::HeartRateWidget { .. } => ("hr", "Heart Rate (BPM)", 280.0, 88.0, 0.92),
            WidgetKind::VideoWidget { .. } => ("video", "Video / Media", 480.0, 270.0, 1.0),
            WidgetKind::YouTubeWidget { .. } => ("yt", "YouTube Player", 420.0, 108.0, 0.94),
            WidgetKind::ShapeWidget { .. } => ("shape", "Color / Gradient Box", 360.0, 96.0, 0.90),
            WidgetKind::BrowserSourceWidget { .. } => ("web", "Web Source", 480.0, 280.0, 0.94),
            WidgetKind::GuestCamWidget { .. } => ("guest", "Guest Camera", 420.0, 240.0, 1.0),
            WidgetKind::DisplayCapture { monitor_index, .. } => {
                let lbl = if *monitor_index == 0 { "Display 1" } else { "Display Capture" };
                ("display", lbl, 1920.0, 1080.0, 1.0)
            }
            WidgetKind::WindowCapture { .. } => ("window", "Window Capture", 1280.0, 720.0, 1.0),
            WidgetKind::GameCapture { .. } => ("game", "Game Capture", 1920.0, 1080.0, 1.0),
            WidgetKind::NestedScene { .. } => ("nested", "Nested Scene", 1920.0, 1080.0, 1.0),
            WidgetKind::ImageSlideshow { .. } => ("slides", "Image Slideshow", 640.0, 360.0, 1.0),
            WidgetKind::AudioInputSource { .. } => ("audin", "Audio Input (Mic)", 260.0, 48.0, 0.9),
            WidgetKind::AudioOutputSource { .. } => ("audout", "Audio Output (Desktop)", 260.0, 48.0, 0.9),
            WidgetKind::AppAudioSource { .. } => ("appaud", "Application Audio", 260.0, 48.0, 0.9),
            WidgetKind::ReplayWidget { .. } => ("replay", "Instant Replay", 720.0, 405.0, 0.98),
            WidgetKind::AudioVisualizerWidget { .. } => ("eq", "Audio Equalizer", 420.0, 96.0, 0.92),
            WidgetKind::MiniGameWidget { .. } => ("game", "Chat Mini-Game", 640.0, 290.0, 0.94),
        };
        let id = self.unique_widget_id(prefix);
        let (x, y) = match &kind {
            WidgetKind::PrivacyMask { preset, .. } => {
                let (px, py, _, _) = preset.rect_1080p();
                (px, py)
            }
            WidgetKind::IrlCameraWidget { .. }
            | WidgetKind::DisplayCapture { .. }
            | WidgetKind::GameCapture { .. }
            | WidgetKind::NestedScene { .. } => (0.0, 0.0),
            _ => ((140.0 + off).min(self.canvas_width - w), (120.0 + off).min(self.canvas_height - h)),
        };
        self.widgets.push(OverlayWidget {
            id: id.clone(),
            name: name.into(),
            x,
            y,
            width: w,
            height: h,
            opacity,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind,
        });
        id
    }

    /// Fits a source/widget to fill the full 1920x1080 canvas (`Ctrl+F`).
    pub fn fit_widget_to_screen(&mut self, id: &str) -> bool {
        let (cw, ch) = (self.canvas_width, self.canvas_height);
        if let Some(w) = self.widgets.iter_mut().find(|w| w.id == id) {
            w.x = 0.0;
            w.y = 0.0;
            w.width = cw;
            w.height = ch;
            return true;
        }
        false
    }

    /// Resets crop, rotation, flips, and restores default bounds cleanly.
    pub fn reset_widget_transform(&mut self, id: &str) -> bool {
        if let Some(w) = self.widgets.iter_mut().find(|w| w.id == id) {
            w.style.rotation_deg = 0.0;
            w.style.flip_h = false;
            w.style.flip_v = false;
            w.style.crop_top = 0.0;
            w.style.crop_bottom = 0.0;
            w.style.crop_left = 0.0;
            w.style.crop_right = 0.0;
            w.opacity = 1.0;
            return true;
        }
        false
    }

    pub fn remove_widget(&mut self, id: &str) {
        self.widgets.retain(|w| w.id != id);
    }

    /// Duplicates a widget (`Ctrl+D`) slightly offset and returns the new widget ID.
    pub fn duplicate_widget(&mut self, id: &str) -> Option<String> {
        let orig = self.widgets.iter().find(|w| w.id == id)?.clone();
        let new_id = self.unique_widget_id("copy");
        let mut copy = orig;
        copy.id = new_id.clone();
        copy.name = format!("{} Copy", copy.name);
        copy.x = (copy.x + 28.0).min((self.canvas_width - copy.width).max(0.0));
        copy.y = (copy.y + 28.0).min((self.canvas_height - copy.height).max(0.0));
        self.widgets.push(copy);
        Some(new_id)
    }

    /// Aligns a widget horizontally/vertically on the 1920x1080 canvas (`"center"`, `"left"`, `"right"`, `"top"`, `"bottom"`).
    pub fn align_widget(&mut self, id: &str, mode: &str) -> bool {
        let (cw, ch) = (self.canvas_width, self.canvas_height);
        let Some(w) = self.widgets.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        match mode {
            "center" => {
                w.x = ((cw - w.width) * 0.5).max(0.0);
                w.y = ((ch - w.height) * 0.5).max(0.0);
            }
            "center_x" => w.x = ((cw - w.width) * 0.5).max(0.0),
            "center_y" => w.y = ((ch - w.height) * 0.5).max(0.0),
            "left" => w.x = 24.0,
            "right" => w.x = (cw - w.width - 24.0).max(0.0),
            "top" => w.y = 24.0,
            "bottom" => w.y = (ch - w.height - 24.0).max(0.0),
            _ => return false,
        }
        true
    }

    /// Moves a widget one layer toward the front (rendered later = on top).
    pub fn move_widget_up(&mut self, id: &str) -> bool {
        if let Some(pos) = self.widgets.iter().position(|w| w.id == id) {
            if pos + 1 < self.widgets.len() {
                self.widgets.swap(pos, pos + 1);
                return true;
            }
        }
        false
    }

    /// Moves a widget one layer toward the back (rendered earlier = behind).
    pub fn move_widget_down(&mut self, id: &str) -> bool {
        if let Some(pos) = self.widgets.iter().position(|w| w.id == id) {
            if pos > 0 {
                self.widgets.swap(pos, pos - 1);
                return true;
            }
        }
        false
    }

    pub fn find_widget(&self, id: &str) -> Option<&OverlayWidget> {
        self.widgets.iter().find(|w| w.id == id)
    }

    pub fn find_widget_mut(&mut self, id: &str) -> Option<&mut OverlayWidget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// Returns the first `AlertBox` custom image & sound paths in this scene, if any.
    pub fn alert_media_overrides(&self) -> Option<(&str, &str)> {
        self.widgets.iter().find_map(|w| match &w.kind {
            WidgetKind::AlertBox { custom_image_path, custom_sound_path, .. } => {
                Some((custom_image_path.as_str(), custom_sound_path.as_str()))
            }
            _ => None,
        })
    }

    /// Returns mutable references to the first `ChatBox` widget in this scene (for Settings panel sync).
    pub fn first_chat_box_mut(&mut self) -> Option<&mut OverlayWidget> {
        self.widgets
            .iter_mut()
            .find(|w| matches!(w.kind, WidgetKind::ChatBox { .. }))
    }

    /// Steps the first `CounterWidget` in this scene by `delta` (primary value).
    pub fn step_primary_counter(&mut self, delta: i64) -> Option<(String, i64)> {
        for w in &mut self.widgets {
            if let WidgetKind::CounterWidget {
                label,
                value,
                step,
                start_date,
                ..
            } = &mut w.kind
            {
                start_date.clear();
                let mult = if delta == 0 { 0 } else { delta * (*step).max(1) };
                *value = (*value + mult).max(0);
                return Some((label.clone(), *value));
            }
        }
        None
    }

    /// Advances all running `CountdownWidget`s by `dt_secs`. Returns `true` if any countdown just reached 0.
    pub fn tick_countdowns(&mut self, dt_secs: f64) -> bool {
        if dt_secs <= 0.0 {
            return false;
        }
        let mut finished = false;
        for w in &mut self.widgets {
            if let WidgetKind::CountdownWidget {
                mode,
                remaining_secs,
                running,
                ..
            } = &mut w.kind
            {
                if !*running {
                    continue;
                }
                match mode {
                    CountdownMode::CountUp => {
                        *remaining_secs += dt_secs;
                    }
                    CountdownMode::Countdown | CountdownMode::Subathon => {
                        let was_positive = *remaining_secs > 0.0;
                        *remaining_secs = (*remaining_secs - dt_secs).max(0.0);
                        if was_positive && *remaining_secs <= 0.0 {
                            *running = false;
                            finished = true;
                        }
                    }
                }
            }
        }
        finished
    }

    /// Adds time to all `Subathon` timers (or all timers when `subathon_only == false`).
    pub fn add_timer_secs(&mut self, delta_secs: f64, subathon_only: bool) -> bool {
        let mut changed = false;
        for w in &mut self.widgets {
            if let WidgetKind::CountdownWidget {
                mode,
                remaining_secs,
                ..
            } = &mut w.kind
            {
                if subathon_only && *mode != CountdownMode::Subathon {
                    continue;
                }
                *remaining_secs = (*remaining_secs + delta_secs).max(0.0);
                changed = true;
            }
        }
        changed
    }

    /// Adds Subathon bonus time for a Sub or Donation event across widgets in this scene.
    pub fn apply_subathon_event(&mut self, is_sub: bool, donation_euros: f32) -> f64 {
        let mut added_total: f64 = 0.0;
        for w in &mut self.widgets {
            if let WidgetKind::CountdownWidget {
                mode: CountdownMode::Subathon,
                remaining_secs,
                secs_per_sub,
                secs_per_euro,
                ..
            } = &mut w.kind
            {
                let bonus = if is_sub {
                    *secs_per_sub as f64
                } else {
                    (donation_euros.max(0.0) as f64 * *secs_per_euro as f64).round()
                };
                if bonus > 0.0 {
                    *remaining_secs += bonus;
                    added_total = added_total.max(bonus);
                }
            }
        }
        added_total
    }

    /// Toggles running state on the first `CountdownWidget` in this scene.
    pub fn toggle_first_timer(&mut self) -> Option<bool> {
        for w in &mut self.widgets {
            if let WidgetKind::CountdownWidget { running, .. } = &mut w.kind {
                *running = !*running;
                return Some(*running);
            }
        }
        None
    }

    /// Resets the first `CountdownWidget` back to its `initial_secs`.
    pub fn reset_first_timer(&mut self) -> bool {
        for w in &mut self.widgets {
            if let WidgetKind::CountdownWidget {
                mode,
                remaining_secs,
                initial_secs,
                running,
                ..
            } = &mut w.kind
            {
                *running = false;
                *remaining_secs = if *mode == CountdownMode::CountUp {
                    0.0
                } else {
                    *initial_secs
                };
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayTheme {
    #[default]
    ObsidianGlass,
    MinimalClean,
    EsportsSharp,
    CyberCobalt,
    KickNeon,
    TwitchVapor,
    Pixel8Bit,
    RetroVhs,
    FrostMatte,
    StealthNoBox,
    YouTubeCrimson,
    Synthwave84,
    SakuraSoft,
    TerminalHacker,
    GoldLuxury,
    ArcticIce,
}

impl OverlayTheme {
    pub fn label(self) -> &'static str {
        match self {
            OverlayTheme::ObsidianGlass => "Obsidian Glass",
            OverlayTheme::MinimalClean => "Minimal Clean",
            OverlayTheme::EsportsSharp => "Esports Sharp",
            OverlayTheme::CyberCobalt => "Cyber Cobalt",
            OverlayTheme::KickNeon => "Kick Neon",
            OverlayTheme::TwitchVapor => "Twitch Vapor",
            OverlayTheme::Pixel8Bit => "Pixel 8-Bit",
            OverlayTheme::RetroVhs => "Retro VHS / CRT",
            OverlayTheme::FrostMatte => "Frost Matte",
            OverlayTheme::StealthNoBox => "Stealth No-Box",
            OverlayTheme::YouTubeCrimson => "YouTube Crimson",
            OverlayTheme::Synthwave84 => "Synthwave 84",
            OverlayTheme::SakuraSoft => "Sakura Soft",
            OverlayTheme::TerminalHacker => "Terminal Hacker",
            OverlayTheme::GoldLuxury => "Gold Luxury",
            OverlayTheme::ArcticIce => "Arctic Ice",
        }
    }

    pub fn from_slug(slug: &str) -> Self {
        match slug.trim().to_lowercase().as_str() {
            "minimal_clean" => OverlayTheme::MinimalClean,
            "esports_sharp" => OverlayTheme::EsportsSharp,
            "cyber_cobalt" => OverlayTheme::CyberCobalt,
            "kick_neon" => OverlayTheme::KickNeon,
            "twitch_vapor" => OverlayTheme::TwitchVapor,
            "pixel_8bit" => OverlayTheme::Pixel8Bit,
            "retro_vhs" => OverlayTheme::RetroVhs,
            "frost_matte" => OverlayTheme::FrostMatte,
            "stealth_no_box" => OverlayTheme::StealthNoBox,
            "youtube_crimson" => OverlayTheme::YouTubeCrimson,
            "synthwave_84" => OverlayTheme::Synthwave84,
            "sakura_soft" => OverlayTheme::SakuraSoft,
            "terminal_hacker" => OverlayTheme::TerminalHacker,
            "gold_luxury" => OverlayTheme::GoldLuxury,
            "arctic_ice" => OverlayTheme::ArcticIce,
            _ => OverlayTheme::ObsidianGlass,
        }
    }

    pub fn all() -> [OverlayTheme; 16] {
        [
            OverlayTheme::ObsidianGlass,
            OverlayTheme::MinimalClean,
            OverlayTheme::EsportsSharp,
            OverlayTheme::CyberCobalt,
            OverlayTheme::KickNeon,
            OverlayTheme::TwitchVapor,
            OverlayTheme::Pixel8Bit,
            OverlayTheme::RetroVhs,
            OverlayTheme::FrostMatte,
            OverlayTheme::StealthNoBox,
            OverlayTheme::YouTubeCrimson,
            OverlayTheme::Synthwave84,
            OverlayTheme::SakuraSoft,
            OverlayTheme::TerminalHacker,
            OverlayTheme::GoldLuxury,
            OverlayTheme::ArcticIce,
        ]
    }
}

/// Multi-scene collection persisted in `scene.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneCollection {
    pub active_scene_id: String,
    pub theme: OverlayTheme,
    pub scenes: Vec<OverlayScene>,
}

impl Default for SceneCollection {
    /// Clean blank-slate start: 0 pre-built scenes and 0 pre-placed widgets.
    fn default() -> Self {
        Self {
            active_scene_id: String::new(),
            theme: OverlayTheme::ObsidianGlass,
            scenes: Vec::new(),
        }
    }
}

/// Legacy v0.1 single-scene schema for transparent upgrade of existing `scene.json` files.
#[derive(Deserialize)]
struct LegacyScene {
    #[serde(default)]
    chat_box: Option<LegacyChatBox>,
    #[serde(default)]
    text_labels: Vec<LegacyTextLabel>,
}

#[derive(Deserialize)]
struct LegacyChatBox {
    visible: bool,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    opacity: f32,
    max_messages: usize,
    font_size: f32,
    #[serde(default = "default_true")]
    accent_bar: bool,
}

#[derive(Deserialize)]
struct LegacyTextLabel {
    id: String,
    x: f32,
    y: f32,
    text: String,
    font_size: f32,
    color: String,
    bg_opacity: f32,
}

fn default_true() -> bool {
    true
}

impl SceneCollection {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        if let Ok(mut col) = serde_json::from_str::<SceneCollection>(&raw) {
            if col.scenes.is_empty() {
                col.active_scene_id.clear();
            } else if !col.scenes.iter().any(|s| s.id == col.active_scene_id) {
                col.active_scene_id = col.scenes[0].id.clone();
            }
            return col;
        }
        // Attempt graceful migration from v0.1 single-scene JSON
        if let Ok(legacy) = serde_json::from_str::<LegacyScene>(&raw) {
            if legacy.chat_box.is_some() || !legacy.text_labels.is_empty() {
                let mut col = Self::default();
                col.add_scene("Imported Scene");
                let mut widgets = Vec::new();
                if let Some(cb) = legacy.chat_box {
                    widgets.push(OverlayWidget {
                        id: "chat-1".into(),
                        name: "Live Chat".into(),
                        x: cb.x,
                        y: cb.y,
                        width: cb.width,
                        height: cb.height,
                        opacity: cb.opacity,
                        visible: cb.visible,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::default_chat_box(cb.max_messages, cb.font_size, cb.accent_bar),
                    });
                }
                for l in legacy.text_labels {
                    widgets.push(OverlayWidget {
                        id: l.id,
                        name: "Text Label".into(),
                        x: l.x,
                        y: l.y,
                        width: 440.0,
                        height: (l.font_size * 1.5).max(52.0),
                        opacity: 1.0,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::TextLabel {
                            text: l.text,
                            font_size: l.font_size,
                            color: l.color,
                            pill_backdrop: l.bg_opacity > 0.01,
                            bg_opacity: l.bg_opacity,
                        },
                    });
                }
                widgets.push(OverlayWidget {
                    id: "alert-1".into(),
                    name: "Alert Box".into(),
                    x: 680.0,
                    y: 34.0,
                    width: 560.0,
                    height: 112.0,
                    opacity: 0.94,
                    visible: true,
                    locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                    kind: WidgetKind::default_alert_box(),
                });
                if let Some(first) = col.scenes.first_mut() {
                    first.widgets = widgets;
                }
                return col;
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.scenes.is_empty()
    }

    pub fn active_scene(&self) -> Option<&OverlayScene> {
        self.scenes
            .iter()
            .find(|s| s.id == self.active_scene_id)
            .or_else(|| self.scenes.first())
    }

    pub fn active_scene_mut(&mut self) -> Option<&mut OverlayScene> {
        if self.scenes.is_empty() {
            return None;
        }
        let idx = self
            .scenes
            .iter()
            .position(|s| s.id == self.active_scene_id)
            .unwrap_or(0);
        Some(&mut self.scenes[idx])
    }

    pub fn select_scene(&mut self, id: &str) -> bool {
        if self.active_scene_id != id && self.scenes.iter().any(|s| s.id == id) {
            self.active_scene_id = id.to_string();
            return true;
        }
        false
    }

    pub fn select_by_hotkey(&mut self, key: &str) -> Option<String> {
        let found = self
            .scenes
            .iter()
            .find(|s| s.hotkey.as_deref().map(|h| h.eq_ignore_ascii_case(key)).unwrap_or(false))
            .map(|s| (s.id.clone(), s.name.clone()));
        if let Some((id, name)) = found {
            if self.active_scene_id != id {
                self.active_scene_id = id;
                return Some(name);
            }
        }
        None
    }

    fn unique_scene_id(&self) -> String {
        let mut n = self.scenes.len() + 1;
        loop {
            let cand = format!("scene-{n}");
            if !self.scenes.iter().any(|s| s.id == cand) {
                return cand;
            }
            n += 1;
        }
    }

    /// Creates a completely clean empty scene with 0 widgets.
    pub fn add_scene(&mut self, name: impl Into<String>) -> String {
        let id = self.unique_scene_id();
        let scene = OverlayScene::empty(id.clone(), name);
        self.scenes.push(scene);
        self.active_scene_id = id.clone();
        id
    }

    pub fn duplicate_scene(&mut self, id: &str) -> Option<String> {
        let orig = self.scenes.iter().find(|s| s.id == id)?.clone();
        let new_id = self.unique_scene_id();
        let mut copy = orig;
        copy.id = new_id.clone();
        copy.name = format!("{} (Copy)", copy.name);
        copy.hotkey = None;
        self.scenes.push(copy);
        self.active_scene_id = new_id.clone();
        Some(new_id)
    }

    pub fn rename_scene(&mut self, id: &str, name: impl Into<String>) {
        let n = name.into();
        if n.trim().is_empty() {
            return;
        }
        if let Some(s) = self.scenes.iter_mut().find(|s| s.id == id) {
            s.name = n.trim().to_string();
        }
    }

    pub fn delete_scene(&mut self, id: &str) -> bool {
        let before = self.scenes.len();
        self.scenes.retain(|s| s.id != id);
        if self.scenes.len() < before {
            if self.active_scene_id == id {
                self.active_scene_id = self
                    .scenes
                    .first()
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
            }
            return true;
        }
        false
    }

    /// Wipes all scenes cleanly back to the blank-slate state.
    pub fn clear_all_scenes(&mut self) {
        self.scenes.clear();
        self.active_scene_id.clear();
    }

    /// Generates genuine starter scenes & theme for any built-in Free Marketplace Pack.
    pub fn build_marketplace_pack(pack_id: &str) -> Option<(OverlayTheme, Vec<OverlayScene>)> {
        let mk_alert = |id: &str| OverlayWidget {
            id: id.into(),
            name: "Alert Box".into(),
            x: 680.0,
            y: 32.0,
            width: 560.0,
            height: 110.0,
            opacity: 0.94,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind: WidgetKind::default_alert_box(),
        };
        let mk_chat = |id: &str, x: f32, y: f32, w: f32, h: f32, op: f32| OverlayWidget {
            id: id.into(),
            name: "Live Chat".into(),
            x,
            y,
            width: w,
            height: h,
            opacity: op,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind: WidgetKind::default_chat_box(14, 24.0, true),
        };
        let mk_goal = |id: &str, lbl: &str, accent: &str, x: f32, y: f32| OverlayWidget {
            id: id.into(),
            name: lbl.into(),
            x,
            y,
            width: 440.0,
            height: 76.0,
            opacity: 0.88,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind: WidgetKind::default_goal_bar(lbl, 18, 50, accent),
        };
        let mk_badge = |id: &str, accent: &str| OverlayWidget {
            id: id.into(),
            name: "Live Badge".into(),
            x: 1620.0,
            y: 32.0,
            width: 264.0,
            height: 54.0,
            opacity: 0.90,
            visible: true,
            locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
            kind: WidgetKind::StatusBadge {
                mode: StatusBadgeMode::LiveTimer,
                custom_label: "LIVE".into(),
                accent_color: accent.into(),
            },
        };

        match pack_id {
            "pack-broadcast-pro" => {
                Some((
                    OverlayTheme::EsportsSharp,
                    vec![
                        OverlayScene::starting_soon(),
                        OverlayScene::be_right_back(),
                        OverlayScene::stream_ending(),
                        OverlayScene::gameplay_webcam_frame(),
                    ],
                ))
            }
            "pack-valorant-tac" => {
                let mut main = OverlayScene::empty("val-hud", "Valorant HUD");
                main.hotkey = Some("F1".into());
                let (px, py, pw, ph) = PrivacyPreset::ValorantMinimap.rect_1080p();
                main.widgets = vec![
                    OverlayWidget {
                        id: "val-mask".into(),
                        name: "Minimap Privacy Mask".into(),
                        x: px,
                        y: py,
                        width: pw,
                        height: ph,
                        opacity: 0.94,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::PrivacyMask {
                            mode: PrivacyMaskMode::Blur,
                            preset: PrivacyPreset::ValorantMinimap,
                        },
                    },
                    mk_chat("val-chat", 32.0, 580.0, 440.0, 460.0, 0.76),
                    mk_badge("val-badge", "#2563EB"),
                    mk_alert("val-alert"),
                ];
                let mut brb = OverlayScene::be_right_back();
                brb.id = "val-brb".into();
                brb.hotkey = Some("F2".into());
                Some((OverlayTheme::EsportsSharp, vec![main, brb]))
            }
            "pack-kick-neon" => {
                let mut live = OverlayScene::empty("kick-live", "Kick Live");
                live.hotkey = Some("F1".into());
                live.widgets = vec![
                    mk_chat("kick-chat", 36.0, 560.0, 460.0, 480.0, 0.80),
                    mk_goal("kick-goal", "Kick Follower Goal", "#53FC18", 1440.0, 968.0),
                    mk_badge("kick-badge", "#53FC18"),
                    mk_alert("kick-alert"),
                ];
                let mut start = OverlayScene::starting_soon();
                start.id = "kick-start".into();
                start.name = "Kick Starting Soon".into();
                start.hotkey = Some("F2".into());
                Some((OverlayTheme::KickNeon, vec![live, start]))
            }
            "pack-twitch-vapor" => {
                let mut live = OverlayScene::empty("tw-live", "Twitch Live");
                live.hotkey = Some("F1".into());
                live.widgets = vec![
                    mk_chat("tw-chat", 36.0, 560.0, 460.0, 480.0, 0.80),
                    mk_goal("tw-goal", "Monthly Sub Goal", "#9146FF", 1440.0, 968.0),
                    mk_badge("tw-badge", "#9146FF"),
                    mk_alert("tw-alert"),
                ];
                let mut jc = OverlayScene::just_chatting();
                jc.id = "tw-jc".into();
                jc.hotkey = Some("F2".into());
                Some((OverlayTheme::TwitchVapor, vec![live, jc]))
            }
            "pack-pixel-arcade" => {
                let mut play = OverlayScene::empty("px-play", "Arcade Play");
                play.hotkey = Some("F1".into());
                play.widgets = vec![
                    mk_chat("px-chat", 32.0, 560.0, 460.0, 480.0, 0.88),
                    mk_goal("px-goal", "HIGH SCORE GOAL", "#38BDF8", 1440.0, 968.0),
                    mk_badge("px-badge", "#FBBF24"),
                    mk_alert("px-alert"),
                ];
                let mut inter = OverlayScene::empty("px-inter", "Intermission");
                inter.hotkey = Some("F2".into());
                inter.widgets = vec![
                    OverlayWidget {
                        id: "px-title".into(),
                        name: "Arcade Title".into(),
                        x: 560.0,
                        y: 380.0,
                        width: 800.0,
                        height: 120.0,
                        opacity: 0.96,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::TextLabel {
                            text: "INSERT COIN - BE RIGHT BACK".into(),
                            font_size: 46.0,
                            color: "#38BDF8".into(),
                            pill_backdrop: true,
                            bg_opacity: 0.90,
                        },
                    },
                    mk_chat("px-chat-2", 40.0, 580.0, 500.0, 440.0, 0.88),
                ];
                Some((OverlayTheme::Pixel8Bit, vec![play, inter]))
            }
            "pack-cozy-glass" => {
                let mut jc = OverlayScene::just_chatting();
                jc.id = "cozy-jc".into();
                jc.name = "Cozy Just Chatting".into();
                jc.hotkey = Some("F1".into());
                let mut brb = OverlayScene::be_right_back();
                brb.id = "cozy-brb".into();
                brb.hotkey = Some("F2".into());
                Some((OverlayTheme::FrostMatte, vec![jc, brb]))
            }
            "pack-stealth-fps" => {
                let mut st = OverlayScene::empty("stealth-fps", "Stealth Gameplay");
                st.hotkey = Some("F1".into());
                st.widgets = vec![
                    mk_chat("st-chat", 28.0, 580.0, 460.0, 460.0, 0.95),
                    mk_badge("st-badge", "#3B82F6"),
                    mk_alert("st-alert"),
                ];
                Some((OverlayTheme::StealthNoBox, vec![st]))
            }
            "pack-youtube-red" => {
                let mut live = OverlayScene::empty("yt-live", "YouTube Live");
                live.hotkey = Some("F1".into());
                live.widgets = vec![
                    mk_chat("yt-chat", 36.0, 560.0, 460.0, 480.0, 0.84),
                    mk_badge("yt-badge", "#FF0033"),
                    OverlayWidget {
                        id: "yt-streak".into(),
                        name: "Stream Streak".into(),
                        x: 1560.0,
                        y: 956.0,
                        width: 324.0,
                        height: 88.0,
                        opacity: 0.92,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::CounterWidget {
                            mode: CounterMode::DaysWithoutOff,
                            label: "DAYS WITHOUT OFF".into(),
                            prefix: String::new(),
                            value: 7,
                            secondary_value: 0,
                            step: 1,
                            start_date: String::new(),
                            chat_command: "!streak".into(),
                            accent_color: "#FF0033".into(),
                        },
                    },
                    mk_alert("yt-alert"),
                ];
                let mut start = OverlayScene::empty("yt-start", "Starting Countdown");
                start.hotkey = Some("F2".into());
                start.widgets = vec![
                    OverlayWidget {
                        id: "yt-timer".into(),
                        name: "Starting Countdown".into(),
                        x: 720.0,
                        y: 420.0,
                        width: 480.0,
                        height: 150.0,
                        opacity: 0.94,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::CountdownWidget {
                            mode: CountdownMode::Countdown,
                            label: "GOING LIVE IN".into(),
                            remaining_secs: 300.0,
                            initial_secs: 300.0,
                            running: false,
                            end_message: "WE ARE LIVE!".into(),
                            secs_per_sub: 60,
                            secs_per_euro: 30,
                            accent_color: "#FF0033".into(),
                        },
                    },
                    mk_chat("yt-start-chat", 1400.0, 560.0, 480.0, 480.0, 0.84),
                ];
                Some((OverlayTheme::YouTubeCrimson, vec![live, start]))
            }
            "pack-pixel-pet" => {
                let mut pet_scene = OverlayScene::empty("px-pet-main", "Pixel Pet Arcade");
                pet_scene.hotkey = Some("F1".into());
                pet_scene.widgets = vec![
                    mk_chat("pxp-chat", 32.0, 560.0, 450.0, 480.0, 0.88),
                    OverlayWidget {
                        id: "pxp-pet".into(),
                        name: "Mini Ox Pet".into(),
                        x: 1540.0,
                        y: 860.0,
                        width: 340.0,
                        height: 184.0,
                        opacity: 1.0,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::PetWidget {
                            species: OverlayPetSpecies::MiniOx,
                            style: OverlayPetStyle::PixelArt,
                            show_speech_bubble: true,
                            show_stats_bar: true,
                            accessory: PetAccessory::GamingHeadset,
                            custom_image_path: String::new(),
                        },
                    },
                    OverlayWidget {
                        id: "pxp-counter".into(),
                        name: "Death Counter".into(),
                        x: 1560.0,
                        y: 36.0,
                        width: 320.0,
                        height: 88.0,
                        opacity: 0.92,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::CounterWidget {
                            mode: CounterMode::DeathCounter,
                            label: "DEATHS".into(),
                            prefix: String::new(),
                            value: 0,
                            secondary_value: 0,
                            step: 1,
                            start_date: String::new(),
                            chat_command: "!deaths".into(),
                            accent_color: "#38BDF8".into(),
                        },
                    },
                    mk_alert("pxp-alert"),
                ];
                let mut subathon = OverlayScene::empty("px-subathon", "Pixel Subathon");
                subathon.hotkey = Some("F2".into());
                subathon.widgets = vec![
                    OverlayWidget {
                        id: "pxp-sub-timer".into(),
                        name: "Subathon Timer".into(),
                        x: 740.0,
                        y: 36.0,
                        width: 440.0,
                        height: 120.0,
                        opacity: 0.94,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::CountdownWidget {
                            mode: CountdownMode::Subathon,
                            label: "SUBATHON TIMER".into(),
                            remaining_secs: 3600.0,
                            initial_secs: 3600.0,
                            running: false,
                            end_message: "SUBATHON COMPLETE!".into(),
                            secs_per_sub: 60,
                            secs_per_euro: 30,
                            accent_color: "#4ADE80".into(),
                        },
                    },
                    mk_chat("pxp-sub-chat", 32.0, 560.0, 450.0, 480.0, 0.88),
                    OverlayWidget {
                        id: "pxp-pet-2".into(),
                        name: "Mini Ox Pet".into(),
                        x: 1540.0,
                        y: 860.0,
                        width: 340.0,
                        height: 184.0,
                        opacity: 1.0,
                        visible: true,
                        locked: false,
            style: LayerStyle::default(),
            anim: LayerAnimation::default(),
            filters: Vec::new(),
                        kind: WidgetKind::PetWidget {
                            species: OverlayPetSpecies::MiniOx,
                            style: OverlayPetStyle::PixelArt,
                            show_speech_bubble: true,
                            show_stats_bar: true,
                            accessory: PetAccessory::GamingHeadset,
                            custom_image_path: String::new(),
                        },
                    },
                ];
                Some((OverlayTheme::Pixel8Bit, vec![pet_scene, subathon]))
            }
            _ => None,
        }
    }

    /// Returns `true` if adding a `NestedScene { target_scene_id }` inside `parent_scene_id`
    /// would create a direct or indirect recursion cycle (e.g. A -> A or A -> B -> C -> A).
    pub fn would_create_cycle(&self, parent_scene_id: &str, target_scene_id: &str) -> bool {
        if parent_scene_id == target_scene_id {
            return true;
        }
        let mut stack = vec![target_scene_id.to_string()];
        let mut visited = std::collections::HashSet::new();
        while let Some(cur) = stack.pop() {
            if cur == parent_scene_id {
                return true;
            }
            if !visited.insert(cur.clone()) {
                continue;
            }
            if let Some(sc) = self.scenes.iter().find(|s| s.id == cur) {
                for w in &sc.widgets {
                    if let WidgetKind::NestedScene { target_scene_id: next_id } = &w.kind {
                        if !next_id.is_empty() {
                            stack.push(next_id.clone());
                        }
                    }
                }
            }
        }
        false
    }

    /// Lists all configured sources across all scenes for 1-click "Add Existing" reuse.
    pub fn all_reusable_sources(&self) -> Vec<(String, OverlayWidget)> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for sc in &self.scenes {
            for w in &sc.widgets {
                let key = format!("{}:{}", w.kind.badge_name(), w.name.to_lowercase());
                if seen.insert(key) {
                    out.push((sc.name.clone(), w.clone()));
                }
            }
        }
        out
    }

    /// Recolors accent colors across every scene & widget in this collection (1-Click Pack Color Sync).
    pub fn apply_accent_color(&mut self, accent_hex: &str) {
        let hex = accent_hex.trim();
        if hex.is_empty() {
            return;
        }
        for sc in &mut self.scenes {
            for w in &mut sc.widgets {
                if w.style.border_width > 0.1 {
                    w.style.border_color = hex.to_string();
                }
                match &mut w.kind {
                    WidgetKind::GoalBar { accent_color, .. }
                    | WidgetKind::StatusBadge { accent_color, .. }
                    | WidgetKind::GiveawayWidget { accent_color, .. }
                    | WidgetKind::CounterWidget { accent_color, .. }
                    | WidgetKind::CountdownWidget { accent_color, .. }
                    | WidgetKind::PollWidget { accent_color, .. }
                    | WidgetKind::IrlMapWidget { accent_color, .. }
                    | WidgetKind::HeartRateWidget { accent_color, .. }
                    | WidgetKind::AudioVisualizerWidget { accent_color, .. }
                    | WidgetKind::AlertBox { accent_color, .. } => {
                        *accent_color = hex.to_string();
                    }
                    WidgetKind::ShapeWidget { border_color, use_gradient, gradient_end_color, .. } => {
                        *border_color = hex.to_string();
                        if *use_gradient {
                            let c = parse_hex_color(hex);
                            let dark_r = (c.r() as f32 * 0.16).round().clamp(10.0, 48.0) as u8;
                            let dark_g = (c.g() as f32 * 0.16).round().clamp(12.0, 48.0) as u8;
                            let dark_b = (c.b() as f32 * 0.22).round().clamp(16.0, 62.0) as u8;
                            *gradient_end_color = format!("#{dark_r:02X}{dark_g:02X}{dark_b:02X}");
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Installs a marketplace pack into this collection (`replace = true` replaces all scenes; `false` merges).
    pub fn install_marketplace_pack(&mut self, pack_id: &str, replace: bool) -> Option<usize> {
        self.install_marketplace_pack_with_accent(pack_id, replace, None)
    }

    /// Installs a marketplace pack with an optional 1-click accent color override.
    pub fn install_marketplace_pack_with_accent(
        &mut self,
        pack_id: &str,
        replace: bool,
        accent_override: Option<&str>,
    ) -> Option<usize> {
        let (theme, mut incoming) = Self::build_marketplace_pack(pack_id)?;
        if let Some(acc) = accent_override.filter(|s| !s.trim().is_empty()) {
            let mut tmp = SceneCollection {
                active_scene_id: String::new(),
                theme,
                scenes: incoming,
            };
            tmp.apply_accent_color(acc);
            incoming = tmp.scenes;
        }
        let count = incoming.len();
        self.theme = theme;
        if replace {
            self.scenes = incoming;
            self.active_scene_id = self
                .scenes
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_default();
        } else {
            for mut s in incoming {
                while self.scenes.iter().any(|e| e.id == s.id) {
                    s.id = format!("{}-{}", s.id, self.scenes.len() + 1);
                }
                if self.scenes.iter().any(|e| e.hotkey == s.hotkey) {
                    s.hotkey = None;
                }
                self.scenes.push(s);
            }
            if self.active_scene_id.is_empty() {
                if let Some(first) = self.scenes.first() {
                    self.active_scene_id = first.id.clone();
                }
            }
        }
        Some(count)
    }

    pub fn set_hotkey(&mut self, id: &str, hotkey: Option<String>) {
        if let Some(ref hk) = hotkey {
            for s in &mut self.scenes {
                if s.id != id && s.hotkey.as_deref() == Some(hk.as_str()) {
                    s.hotkey = None;
                }
            }
        }
        if let Some(s) = self.scenes.iter_mut().find(|s| s.id == id) {
            s.hotkey = hotkey;
        }
    }
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let Ok(v) = u32::from_str_radix(h, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    Color32::WHITE
}

/// Stable pleasant color for users without a Twitch color.
pub fn fallback_user_color(username: &str) -> Color32 {
    const PALETTE: [(u8, u8, u8); 8] = [
        (255, 99, 71),
        (59, 130, 246),
        (50, 205, 50),
        (186, 85, 211),
        (255, 165, 0),
        (0, 206, 209),
        (255, 105, 180),
        (154, 205, 50),
    ];
    let h = username.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = PALETTE[(h as usize) % PALETTE.len()];
    Color32::from_rgb(r, g, b)
}

/// Lifts dark Twitch name colors so they stay readable on dark surfaces.
pub fn ensure_readable_on_dark(c: Color32) -> Color32 {
    let l = (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0;
    if l >= 0.42 {
        return c;
    }
    let t = ((0.42 - l) / 0.42).clamp(0.0, 0.72);
    let lift = |v: u8| (v as f32 + (255.0 - v as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(lift(c.r()), lift(c.g()), lift(c.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_colors() {
        let dark = parse_hex_color("#0000FF");
        let lifted = ensure_readable_on_dark(dark);
        assert!(lifted.r() > dark.r() && lifted.g() > dark.g());
        let blue = parse_hex_color("#3B82F6");
        assert_eq!(ensure_readable_on_dark(blue), blue);
    }

    #[test]
    fn blank_default_scene_collection_and_roundtrip() {
        let col = SceneCollection::default();
        assert!(col.is_empty());
        assert_eq!(col.scenes.len(), 0);
        assert!(col.active_scene().is_none());
        let j = serde_json::to_string_pretty(&col).unwrap();
        let back: SceneCollection = serde_json::from_str(&j).unwrap();
        assert_eq!(col, back);
    }

    #[test]
    fn scene_crud_starts_clean_and_hotkeys() {
        let mut col = SceneCollection::default();
        let s1 = col.add_scene("Scene 1");
        assert_eq!(col.scenes.len(), 1);
        assert!(col.active_scene().unwrap().widgets.is_empty());

        let s2 = col.add_scene("Valorant");
        assert_eq!(col.scenes.len(), 2);
        col.set_hotkey(&s1, Some("F1".into()));
        col.set_hotkey(&s2, Some("F2".into()));
        // Reassigning F1 moves it away from Scene 1
        col.set_hotkey(&s2, Some("F1".into()));
        assert_eq!(col.scenes[0].hotkey, None);
        col.set_hotkey(&s1, Some("F2".into()));
        let switched = col.select_by_hotkey("F2");
        assert_eq!(switched.as_deref(), Some("Scene 1"));

        assert!(col.delete_scene(&s2));
        assert_eq!(col.scenes.len(), 1);
        assert!(col.delete_scene(&s1));
        assert!(col.is_empty());
        assert!(col.active_scene().is_none());
    }

    #[test]
    fn draw_layer_undo_erase_and_auto_fade_expiration() {
        use std::time::Duration;
        let mut layer = DrawLayer::default();
        let t0 = Instant::now();

        let persistent = DrawStroke {
            id: 0,
            kind: DrawStrokeKind::Arrow { start: [100.0, 100.0], end: [300.0, 100.0] },
            color: "#3B82F6".into(),
            thickness: 4.0,
            auto_fade: false,
            created_at: None,
        };
        let fading = DrawStroke {
            id: 0,
            kind: DrawStrokeKind::Freehand { points: vec![[500.0, 500.0], [560.0, 520.0]] },
            color: "#EF4444".into(),
            thickness: 4.0,
            auto_fade: true,
            created_at: Some(t0),
        };
        let temp = DrawStroke {
            id: 0,
            kind: DrawStrokeKind::Circle { center: [900.0, 400.0], radius: 40.0 },
            color: "#53FC18".into(),
            thickness: 2.0,
            auto_fade: false,
            created_at: None,
        };

        layer.push(persistent);
        layer.push(fading);
        layer.push(temp);
        assert_eq!(layer.len(), 3);

        // Undo removes the last stroke (circle)
        let undone = layer.undo().unwrap();
        assert!(matches!(undone.kind, DrawStrokeKind::Circle { .. }));
        assert_eq!(layer.len(), 2);

        // Before 5s, fading stroke still has positive alpha and is retained
        assert!(!layer.prune_expired(t0 + Duration::from_secs(2), DEFAULT_DRAW_FADE_SECS));
        assert_eq!(layer.len(), 2);
        assert!(layer.strokes[1].fade_alpha(t0 + Duration::from_secs(4), DEFAULT_DRAW_FADE_SECS) < 1.0);

        // After 5s, auto-fade stroke expires while persistent arrow stays
        assert!(layer.prune_expired(t0 + Duration::from_secs(6), DEFAULT_DRAW_FADE_SECS));
        assert_eq!(layer.len(), 1);
        assert!(matches!(layer.strokes[0].kind, DrawStrokeKind::Arrow { .. }));

        // Eraser removes stroke near the arrow shaft
        assert!(layer.erase_near([200.0, 102.0], 16.0));
        assert!(layer.is_empty());
    }

    #[test]
    fn widget_z_order_and_crud() {
        let mut scene = OverlayScene::gaming();
        let w_id = scene.add_widget(WidgetKind::default_goal_bar("Test", 1, 10, "#2563EB"));
        let last_idx = scene.widgets.len() - 1;
        assert_eq!(scene.widgets[last_idx].id, w_id);
        assert!(scene.move_widget_down(&w_id));
        assert_eq!(scene.widgets[last_idx - 1].id, w_id);
        assert!(scene.move_widget_up(&w_id));
        assert_eq!(scene.widgets[last_idx].id, w_id);
        scene.remove_widget(&w_id);
        assert!(scene.find_widget(&w_id).is_none());
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex_color("#FF8000"), Color32::from_rgb(255, 128, 0));
        assert_eq!(parse_hex_color("garbage"), Color32::WHITE);
    }

    #[test]
    fn alert_box_template_formatting_and_style_roundtrip() {
        let formatted = format_alert_template(
            "{user} donated €{amount}! ({detail})",
            "PixelDrift",
            Some(25.0),
            "Keep grinding!",
        );
        assert_eq!(formatted, "PixelDrift donated €25.00! (Keep grinding!)");

        let empty_tpl = format_alert_template("", "NightOwl", None, "Welcome in!");
        assert_eq!(empty_tpl, "Welcome in!");

        let alert = WidgetKind::AlertBox {
            custom_image_path: String::new(),
            custom_sound_path: "ding.wav".into(),
            visual_style: AlertVisualStyle::ObsidianGlass,
            accent_color: "#10B981".into(),
            text_color: "#FFFFFF".into(),
            font_size: 28.0,
            duration_secs: 7.5,
            entrance: AlertEntranceAnim::Pop,
            message_template: "{user} donated €{amount}!".into(),
        };
        let json = serde_json::to_string(&alert).unwrap();
        let back: WidgetKind = serde_json::from_str(&json).unwrap();
        assert_eq!(back, alert);
    }

    #[test]
    fn starting_soon_countdown_tick_pause_and_reset() {
        let mut sc = OverlayScene::starting_soon();
        // Starts running at 300s (05:00)
        assert!(!sc.tick_countdowns(60.0));
        let rem_after_tick = sc.widgets.iter().find_map(|w| match w.kind {
            WidgetKind::CountdownWidget { remaining_secs, running, .. } => Some((remaining_secs, running)),
            _ => None,
        });
        assert_eq!(rem_after_tick, Some((240.0, true)));

        // Pause prevents ticking
        assert_eq!(sc.toggle_first_timer(), Some(false));
        assert!(!sc.tick_countdowns(120.0));
        let rem_paused = sc.widgets.iter().find_map(|w| match w.kind {
            WidgetKind::CountdownWidget { remaining_secs, running, .. } => Some((remaining_secs, running)),
            _ => None,
        });
        assert_eq!(rem_paused, Some((240.0, false)));

        // Reset restores initial 300s (05:00) cleanly
        assert!(sc.reset_first_timer());
        let rem_reset = sc.widgets.iter().find_map(|w| match w.kind {
            WidgetKind::CountdownWidget { remaining_secs, .. } => Some(remaining_secs),
            _ => None,
        });
        assert_eq!(rem_reset, Some(300.0));
    }

    #[test]
    fn broadcast_pro_pack_install_and_one_click_color_sync() {
        let mut col = SceneCollection::default();
        let installed = col
            .install_marketplace_pack_with_accent("pack-broadcast-pro", true, Some("#10B981"))
            .expect("broadcast pro pack exists");
        assert_eq!(installed, 4);
        assert_eq!(col.scenes[0].name, "Starting Soon");
        assert_eq!(col.scenes[1].name, "Be Right Back");
        assert_eq!(col.scenes[2].name, "Stream Ending");
        assert_eq!(col.scenes[3].name, "Gameplay + Webcam");

        // Verify 1-click accent sync updated countdown, goal, and alert colors across scenes
        let cd_accent = col.scenes[0].widgets.iter().find_map(|w| match &w.kind {
            WidgetKind::CountdownWidget { accent_color, .. } => Some(accent_color.as_str()),
            _ => None,
        });
        assert_eq!(cd_accent, Some("#10B981"));
        let goal_accent = col.scenes[3].widgets.iter().find_map(|w| match &w.kind {
            WidgetKind::GoalBar { accent_color, .. } => Some(accent_color.as_str()),
            _ => None,
        });
        assert_eq!(goal_accent, Some("#10B981"));
    }

    #[test]
    fn all_sixteen_overlay_themes_serialize_roundtrip() {
        assert_eq!(OverlayTheme::all().len(), 16);
        for t in OverlayTheme::all() {
            let j = serde_json::to_string(&t).unwrap();
            let back: OverlayTheme = serde_json::from_str(&j).unwrap();
            assert_eq!(t, back);
        }
    }

    #[test]
    fn counter_widget_and_countdown_subathon_logic() {
        assert_eq!(win_rate_pct(12, 4), 75.0);
        assert_eq!(win_rate_pct(0, 0), 0.0);
        assert_eq!(format_timer_secs(65.0), "01:05");
        assert_eq!(format_timer_secs(3661.0), "01:01:01");

        let mut scene = OverlayScene::empty("s1", "Test");
        scene.add_widget(WidgetKind::CounterWidget {
            mode: CounterMode::DaysWithoutOff,
            label: "DAYS WITHOUT OFF".into(),
            prefix: String::new(),
            value: 14,
            secondary_value: 0,
            step: 1,
            start_date: String::new(),
            chat_command: "!streak".into(),
            accent_color: "#2563EB".into(),
        });
        scene.add_widget(WidgetKind::CountdownWidget {
            mode: CountdownMode::Subathon,
            label: "SUBATHON".into(),
            remaining_secs: 120.0,
            initial_secs: 120.0,
            running: true,
            end_message: "DONE!".into(),
            secs_per_sub: 60,
            secs_per_euro: 30,
            accent_color: "#2563EB".into(),
        });

        let (_, new_val) = scene.step_primary_counter(1).unwrap();
        assert_eq!(new_val, 15);
        let (_, new_val2) = scene.step_primary_counter(-2).unwrap();
        assert_eq!(new_val2, 13);

        // Subathon event adds +60s on Sub and +150s on €5 Donate
        assert_eq!(scene.apply_subathon_event(true, 0.0), 60.0);
        assert_eq!(scene.apply_subathon_event(false, 5.0), 150.0);
        // 120 + 60 + 150 = 330s; tick 30s -> 300s
        assert!(!scene.tick_countdowns(30.0));
        if let WidgetKind::CountdownWidget { remaining_secs, .. } = &scene.widgets[1].kind {
            assert!((*remaining_secs - 300.0).abs() < 0.01);
        } else {
            panic!("expected CountdownWidget");
        }
        // Tick 305s -> finishes at 0.0 and stops running
        assert!(scene.tick_countdowns(305.0));
        if let WidgetKind::CountdownWidget { remaining_secs, running, .. } = &scene.widgets[1].kind {
            assert_eq!(*remaining_secs, 0.0);
            assert!(!*running);
        }
        assert!(scene.reset_first_timer());
        if let WidgetKind::CountdownWidget { remaining_secs, .. } = &scene.widgets[1].kind {
            assert_eq!(*remaining_secs, 120.0);
        }
    }

    #[test]
    fn marketplace_packs_install_cleanly() {
        let mut col = SceneCollection::default();
        assert!(col.is_empty());
        let added = col.install_marketplace_pack("pack-youtube-red", true).unwrap();
        assert_eq!(added, 2);
        assert_eq!(col.theme, OverlayTheme::YouTubeCrimson);
        assert_eq!(col.scenes.len(), 2);

        let merged = col.install_marketplace_pack("pack-pixel-pet", false).unwrap();
        assert_eq!(merged, 2);
        assert_eq!(col.theme, OverlayTheme::Pixel8Bit);
        assert_eq!(col.scenes.len(), 4);
    }

    #[test]
    fn scene_category_serialization_and_backward_compat() {
        let mut s = OverlayScene::empty("irl-1", "IRL Walk");
        s.stream_category = Some("IRL".into());
        s.stream_title_override = Some("Walking around Prague!".into());
        s.auto_sync_category = true;
        let json = serde_json::to_string(&s).unwrap();
        let back: OverlayScene = serde_json::from_str(&json).unwrap();
        assert_eq!(back.stream_category.as_deref(), Some("IRL"));
        assert_eq!(back.stream_title_override.as_deref(), Some("Walking around Prague!"));
        assert!(back.auto_sync_category);

        // Old scene JSON without stream_category deserializes cleanly with defaults
        let legacy = r#"{"id":"old","name":"Old Scene","canvas_width":1920,"canvas_height":1080,"widgets":[]}"#;
        let parsed: OverlayScene = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.stream_category, None);
        assert!(parsed.auto_sync_category);
    }

    #[test]
    fn animation_easing_math_and_video_widget_trim_loop_roundtrip() {
        assert!((ease_out_cubic(0.0) - 0.0).abs() < 1e-5);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-5);
        assert!(ease_out_cubic(0.5) > 0.8); // fast start, smooth settle

        let anim = LayerAnimation {
            entrance: EntranceAnim::SlideLeft,
            idle: IdleAnim::GentleFloat,
            speed: 1.0,
            intensity: 1.0,
        };
        let tf_start = evaluate_layer_animation(&anim, 0.0, Some(0.0));
        assert!(tf_start.dx < -100.0);
        assert!(tf_start.alpha_mul < 0.05);

        let tf_done = evaluate_layer_animation(&anim, 0.75, Some(1.0));
        assert!(tf_done.alpha_mul > 0.99);
        assert!(tf_done.dy.abs() > 0.1);

        let mut sc = OverlayScene::empty("v1", "Video Test");
        let vid_id = sc.add_widget(WidgetKind::VideoWidget {
            path: "intro.mp4".into(),
            loop_video: true,
            speed: 1.5,
            trim_start_secs: 2.0,
            trim_end_secs: 12.5,
            volume: 0.75,
            vod_exclude: true,
            chroma_key_enabled: true,
            chroma_color: "#00FF00".into(),
            chroma_similarity: 0.35,
            chroma_smoothness: 0.12,
        });
        let dup_id = sc.duplicate_widget(&vid_id).unwrap();
        assert_eq!(sc.widgets.len(), 2);
        assert!(sc.align_widget(&dup_id, "center"));
        let json = serde_json::to_string(&sc).unwrap();
        let back: OverlayScene = serde_json::from_str(&json).unwrap();
        assert_eq!(back.widgets.len(), 2);
    }

    #[test]
    fn multilayer_capture_sources_and_source_filter_roundtrip() {
        let mut sc = OverlayScene::empty("multi", "Dual Screen + Audio");
        let d1 = sc.add_widget(WidgetKind::DisplayCapture { monitor_index: 0, capture_cursor: true });
        let d2 = sc.add_widget(WidgetKind::DisplayCapture { monitor_index: 1, capture_cursor: false });
        let _w1 = sc.add_widget(WidgetKind::WindowCapture {
            title: "Discord".into(),
            window_class: "Chrome_WidgetWin_1".into(),
            exe_name: "Discord.exe".into(),
            match_priority: WindowMatchPriority::SameExecutable,
            capture_cursor: true,
        });
        let _g1 = sc.add_widget(WidgetKind::GameCapture {
            mode: GameCaptureMode::AnyFullscreen,
            window_title: "Counter-Strike 2".into(),
            window_class: "SDL_app".into(),
            exe_name: "cs2.exe".into(),
            match_priority: WindowMatchPriority::SameExecutable,
            auto_detect_foreground: true,
            capture_cursor: false,
            capture_audio: true,
            limit_framerate: true,
            allow_transparency: false,
            anti_cheat_hook: true,
        });
        let _sl = sc.add_widget(WidgetKind::ImageSlideshow {
            paths: vec!["a.png".into(), "b.png".into()],
            slide_duration_secs: 4.5,
            transition_secs: 0.6,
            shuffle: false,
        });
        let _aud = sc.add_widget(WidgetKind::AppAudioSource {
            app_name: "Spotify".into(),
            window_title: "Spotify Free".into(),
            window_class: "Chrome_WidgetWin_0".into(),
            exe_name: "Spotify.exe".into(),
            match_priority: WindowMatchPriority::SameExecutable,
            gain_pct: 75.0,
            muted: false,
            vod_track: false,
        });

        // Attach multiple filters to Display 1
        let w = sc.find_widget_mut(&d1).unwrap();
        w.filters.push(SourceFilter {
            id: "f-crop".into(),
            name: "Crop".into(),
            enabled: true,
            kind: SourceFilterKind::CropPad { top: 0.05, bottom: 0.05, left: 0.1, right: 0.0 },
        });
        w.filters.push(SourceFilter {
            id: "f-col".into(),
            name: "Color".into(),
            enabled: true,
            kind: SourceFilterKind::ColorCorrection {
                brightness: 0.08,
                contrast: 1.12,
                saturation: 1.05,
                gamma: 1.0,
                opacity: 0.95,
            },
        });
        assert_ne!(d1, d2);
        assert!(sc.fit_widget_to_screen(&d2));

        let json = serde_json::to_string(&sc).unwrap();
        let back: OverlayScene = serde_json::from_str(&json).unwrap();
        assert_eq!(back.widgets.len(), 6);
        assert_eq!(back.find_widget(&d1).unwrap().filters.len(), 2);
        assert!(back.widgets[5].kind.is_audio_only());
    }

    #[test]
    fn nested_scene_cycle_prevention_detects_direct_and_indirect_cycles() {
        let mut col = SceneCollection::default();
        let a = col.add_scene("Scene A");
        let b = col.add_scene("Scene B");
        let c = col.add_scene("Scene C");

        // Self cycle A -> A must be blocked
        assert!(col.would_create_cycle(&a, &a));
        // Valid chain: A -> B -> C
        assert!(!col.would_create_cycle(&a, &b));
        col.scenes[0].add_widget(WidgetKind::NestedScene { target_scene_id: b.clone() });
        assert!(!col.would_create_cycle(&b, &c));
        col.scenes[1].add_widget(WidgetKind::NestedScene { target_scene_id: c.clone() });

        // Indirect cycle C -> A (and B -> A, C -> B) must be prevented!
        assert!(col.would_create_cycle(&c, &a));
        assert!(col.would_create_cycle(&b, &a));
        assert!(col.would_create_cycle(&c, &b));
    }

    #[test]
    fn pet_widget_v2_sprite_frames_and_cosmetic_persistence() {
        use crate::pets_sprites::{sprite_16x16, PetAnimFrame};
        for sp in OverlayPetSpecies::all() {
            for fr in [
                PetAnimFrame::Idle,
                PetAnimFrame::Walk1,
                PetAnimFrame::Walk2,
                PetAnimFrame::HappyJump,
                PetAnimFrame::Eating,
                PetAnimFrame::Sleeping,
                PetAnimFrame::Hungry,
            ] {
                let rows = sprite_16x16(sp, fr);
                assert_eq!(rows.len(), 16);
                for r in rows {
                    assert_eq!(r.chars().count(), 16, "sprite row must be 16px wide");
                }
            }
        }
        let mut sc = OverlayScene::empty("pet-s", "Pet");
        let pid = sc.add_widget(WidgetKind::PetWidget {
            species: OverlayPetSpecies::CyberCat,
            style: OverlayPetStyle::PixelArt,
            show_speech_bubble: true,
            show_stats_bar: true,
            accessory: PetAccessory::Crown,
            custom_image_path: "custom_cat.gif".into(),
        });
        let json = serde_json::to_string(&sc).unwrap();
        let back: OverlayScene = serde_json::from_str(&json).unwrap();
        match &back.find_widget(&pid).unwrap().kind {
            WidgetKind::PetWidget { accessory, custom_image_path, .. } => {
                assert_eq!(*accessory, PetAccessory::Crown);
                assert_eq!(custom_image_path, "custom_cat.gif");
            }
            _ => panic!("expected PetWidget"),
        }
    }
}
