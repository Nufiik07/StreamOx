use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Resolution {
    #[serde(rename = "p4320")]
    P4320,
    #[serde(rename = "p2160")]
    P2160,
    #[serde(rename = "p1440")]
    P1440,
    #[default]
    #[serde(rename = "p1080")]
    P1080,
    #[serde(rename = "p936", alias = "p900")]
    P936,
    #[serde(rename = "p720")]
    P720,
    #[serde(rename = "p480")]
    P480,
    #[serde(rename = "p360")]
    P360,
}

impl Resolution {
    /// Strictly even `(width, height)` dimensions safe for H.264/HEVC/AV1 `yuv420p` encoders.
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Resolution::P4320 => (7680, 4320),
            Resolution::P2160 => (3840, 2160),
            Resolution::P1440 => (2560, 1440),
            Resolution::P1080 => (1920, 1080),
            Resolution::P936 => (1664, 936),
            Resolution::P720 => (1280, 720),
            Resolution::P480 => (854, 480),
            Resolution::P360 => (640, 360),
        }
    }
    pub fn as_ffmpeg_size(self) -> String {
        let (w, h) = self.dimensions();
        format!("{w}x{h}")
    }
    pub fn label(self) -> &'static str {
        match self {
            Resolution::P4320 => "8K UHD (7680×4320)",
            Resolution::P2160 => "4K UHD (3840×2160)",
            Resolution::P1440 => "1440p QHD (2560×1440)",
            Resolution::P1080 => "1080p Full HD (1920×1080)",
            Resolution::P936 => "936p (1664×936)",
            Resolution::P720 => "720p HD (1280×720)",
            Resolution::P480 => "480p SD (854×480)",
            Resolution::P360 => "360p Low (640×360)",
        }
    }
    pub fn short_label(self) -> &'static str {
        match self {
            Resolution::P4320 => "8K",
            Resolution::P2160 => "4K",
            Resolution::P1440 => "1440p",
            Resolution::P1080 => "1080p",
            Resolution::P936 => "936p",
            Resolution::P720 => "720p",
            Resolution::P480 => "480p",
            Resolution::P360 => "360p",
        }
    }
    pub fn is_ultra_hd(self) -> bool {
        matches!(self, Resolution::P4320 | Resolution::P2160)
    }
    /// Smart recommended bitrate in kbps for a given resolution & FPS.
    pub fn recommended_bitrate_kbps(self, fps: u32, for_recording: bool) -> u32 {
        let hi_fps = fps >= 50;
        let base = match self {
            Resolution::P4320 => if for_recording { 65_000 } else { 50_000 },
            Resolution::P2160 => if for_recording { 35_000 } else if hi_fps { 20_000 } else { 15_000 },
            Resolution::P1440 => if for_recording { 18_000 } else if hi_fps { 12_000 } else { 9_000 },
            Resolution::P1080 => if for_recording { 10_000 } else if hi_fps { 6_000 } else { 4_500 },
            Resolution::P936 => if hi_fps { 6_000 } else { 4_500 },
            Resolution::P720 => if hi_fps { 4_500 } else { 3_000 },
            Resolution::P480 => if hi_fps { 2_000 } else { 1_500 },
            Resolution::P360 => 1_000,
        };
        if fps >= 100 && for_recording {
            (base as f32 * 1.35) as u32
        } else {
            base
        }
    }
    pub fn all() -> [Resolution; 8] {
        [
            Resolution::P4320,
            Resolution::P2160,
            Resolution::P1440,
            Resolution::P1080,
            Resolution::P936,
            Resolution::P720,
            Resolution::P480,
            Resolution::P360,
        ]
    }
}

/// Video codec family (H.264 default for universal Twitch/Kick/YouTube; HEVC/AV1 for 4K/8K & high-efficiency recording).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
    #[default]
    H264,
    Hevc,
    Av1,
}

impl VideoCodec {
    pub fn label(self) -> &'static str {
        match self {
            VideoCodec::H264 => "H.264 (Universal / Twitch & Kick)",
            VideoCodec::Hevc => "HEVC / H.265 (4K / 8K & YouTube)",
            VideoCodec::Av1 => "AV1 (Next-Gen GPU / YouTube)",
        }
    }
    pub fn short_label(self) -> &'static str {
        match self {
            VideoCodec::H264 => "H.264",
            VideoCodec::Hevc => "HEVC",
            VideoCodec::Av1 => "AV1",
        }
    }
    pub fn ffmpeg_codec_for(self, enc: EncoderKind) -> &'static str {
        match (self, enc) {
            (VideoCodec::H264, EncoderKind::Nvenc) => "h264_nvenc",
            (VideoCodec::H264, EncoderKind::Amf) => "h264_amf",
            (VideoCodec::H264, EncoderKind::Qsv) => "h264_qsv",
            (VideoCodec::H264, EncoderKind::X264) => "libx264",
            (VideoCodec::Hevc, EncoderKind::Nvenc) => "hevc_nvenc",
            (VideoCodec::Hevc, EncoderKind::Amf) => "hevc_amf",
            (VideoCodec::Hevc, EncoderKind::Qsv) => "hevc_qsv",
            (VideoCodec::Hevc, EncoderKind::X264) => "libx265",
            (VideoCodec::Av1, EncoderKind::Nvenc) => "av1_nvenc",
            (VideoCodec::Av1, EncoderKind::Amf) => "av1_amf",
            (VideoCodec::Av1, EncoderKind::Qsv) => "av1_qsv",
            (VideoCodec::Av1, EncoderKind::X264) => "libsvtav1",
        }
    }
    pub fn all() -> [VideoCodec; 3] {
        [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EncoderKind {
    #[default]
    Nvenc,
    Amf,
    Qsv,
    X264,
}

impl EncoderKind {
    pub fn ffmpeg_codec(self) -> &'static str {
        match self {
            EncoderKind::Nvenc => "h264_nvenc",
            EncoderKind::Amf => "h264_amf",
            EncoderKind::Qsv => "h264_qsv",
            EncoderKind::X264 => "libx264",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            EncoderKind::Nvenc => "NVIDIA NVENC",
            EncoderKind::Amf => "AMD AMF",
            EncoderKind::Qsv => "Intel QuickSync",
            EncoderKind::X264 => "x264 (CPU)",
        }
    }
    pub fn short_label(self) -> &'static str {
        match self {
            EncoderKind::Nvenc => "NVENC",
            EncoderKind::Amf => "AMF",
            EncoderKind::Qsv => "QSV",
            EncoderKind::X264 => "x264",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            EncoderKind::Nvenc => "NVIDIA GPU encoder. Best quality-per-watt on GeForce GTX 10-series and newer.",
            EncoderKind::Amf => "AMD Radeon GPU encoder (AMF). Offloads encoding from the CPU.",
            EncoderKind::Qsv => "Intel Quick Sync (integrated graphics or Arc). Very light on the CPU.",
            EncoderKind::X264 => "Software encoder on the CPU. Works everywhere, uses the most CPU.",
        }
    }
    pub fn all() -> [EncoderKind; 4] {
        [EncoderKind::Nvenc, EncoderKind::Amf, EncoderKind::Qsv, EncoderKind::X264]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceMode {
    #[default]
    Studio,
    Dashboard,
    Marketplace,
    Monitor,
    ChatOnly,
}

impl WorkspaceMode {
    pub fn label(self) -> &'static str {
        match self {
            WorkspaceMode::Studio => "Studio",
            WorkspaceMode::Dashboard => "Dashboard",
            WorkspaceMode::Marketplace => "Marketplace",
            WorkspaceMode::Monitor => "Monitor",
            WorkspaceMode::ChatOnly => "Chat Only",
        }
    }
    pub fn all() -> [WorkspaceMode; 5] {
        [
            WorkspaceMode::Studio,
            WorkspaceMode::Dashboard,
            WorkspaceMode::Marketplace,
            WorkspaceMode::Monitor,
            WorkspaceMode::ChatOnly,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CaptureBackend {
    #[default]
    GdiGrab,
    DdaGrab,
}

impl CaptureBackend {
    pub fn label(self) -> &'static str {
        match self {
            CaptureBackend::GdiGrab => "gdigrab (compatible)",
            CaptureBackend::DdaGrab => "ddagrab (faster, DXGI)",
        }
    }
}

/// Twitch ingest endpoint. `Auto` lets Twitch pick the closest server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IngestServer {
    #[default]
    Auto,
    Frankfurt,
    Prague,
    Vienna,
    Amsterdam,
    Warsaw,
    Custom,
}

impl IngestServer {
    pub fn label(self) -> &'static str {
        match self {
            IngestServer::Auto => "Auto (recommended)",
            IngestServer::Frankfurt => "Europe: Frankfurt, DE",
            IngestServer::Prague => "Europe: Prague, CZ",
            IngestServer::Vienna => "Europe: Vienna, AT",
            IngestServer::Amsterdam => "Europe: Amsterdam, NL",
            IngestServer::Warsaw => "Europe: Warsaw, PL",
            IngestServer::Custom => "Custom RTMP URL",
        }
    }
    /// Base RTMP URL (without stream key). `None` for `Custom`.
    pub fn base_url(self) -> Option<&'static str> {
        match self {
            IngestServer::Auto => Some("rtmp://live.twitch.tv/app"),
            IngestServer::Frankfurt => Some("rtmp://fra06.contribute.live-video.net/app"),
            IngestServer::Prague => Some("rtmp://prg03.contribute.live-video.net/app"),
            IngestServer::Vienna => Some("rtmp://vie02.contribute.live-video.net/app"),
            IngestServer::Amsterdam => Some("rtmp://ams03.contribute.live-video.net/app"),
            IngestServer::Warsaw => Some("rtmp://waw01.contribute.live-video.net/app"),
            IngestServer::Custom => None,
        }
    }
    pub fn rtmp_host(self) -> Option<&'static str> {
        match self {
            IngestServer::Frankfurt => Some("fra06.contribute.live-video.net"),
            IngestServer::Prague => Some("prg03.contribute.live-video.net"),
            IngestServer::Vienna => Some("vie02.contribute.live-video.net"),
            IngestServer::Amsterdam => Some("ams03.contribute.live-video.net"),
            IngestServer::Warsaw => Some("waw01.contribute.live-video.net"),
            _ => None,
        }
    }
    pub fn all() -> [IngestServer; 7] {
        [
            IngestServer::Auto,
            IngestServer::Frankfurt,
            IngestServer::Prague,
            IngestServer::Vienna,
            IngestServer::Amsterdam,
            IngestServer::Warsaw,
            IngestServer::Custom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GhostHudCorner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Custom,
}

impl GhostHudCorner {
    pub fn label(self) -> &'static str {
        match self {
            GhostHudCorner::TopLeft => "Top-Left",
            GhostHudCorner::TopRight => "Top-Right",
            GhostHudCorner::BottomLeft => "Bottom-Left",
            GhostHudCorner::BottomRight => "Bottom-Right",
            GhostHudCorner::Custom => "Custom Free",
        }
    }
    pub fn snap_presets() -> [GhostHudCorner; 4] {
        [
            GhostHudCorner::TopLeft,
            GhostHudCorner::TopRight,
            GhostHudCorner::BottomLeft,
            GhostHudCorner::BottomRight,
        ]
    }
    pub fn all() -> [GhostHudCorner; 5] {
        [
            GhostHudCorner::TopLeft,
            GhostHudCorner::TopRight,
            GhostHudCorner::BottomLeft,
            GhostHudCorner::BottomRight,
            GhostHudCorner::Custom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GhostHudLayout {
    #[default]
    CompactStack,
    TopStripWithChat,
}

impl GhostHudLayout {
    pub fn label(self) -> &'static str {
        match self {
            GhostHudLayout::CompactStack => "Compact Vertical Stack",
            GhostHudLayout::TopStripWithChat => "Top Telemetry Strip + Chat",
        }
    }
    pub fn all() -> [GhostHudLayout; 2] {
        [GhostHudLayout::CompactStack, GhostHudLayout::TopStripWithChat]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GhostHudAccent {
    #[default]
    Cobalt,
    Stealth,
    Emerald,
    Crimson,
}

impl GhostHudAccent {
    pub fn label(self) -> &'static str {
        match self {
            GhostHudAccent::Cobalt => "Cobalt Blue",
            GhostHudAccent::Stealth => "Stealth Slate",
            GhostHudAccent::Emerald => "Emerald",
            GhostHudAccent::Crimson => "Live Red",
        }
    }
    pub fn all() -> [GhostHudAccent; 4] {
        [
            GhostHudAccent::Cobalt,
            GhostHudAccent::Stealth,
            GhostHudAccent::Emerald,
            GhostHudAccent::Crimson,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PanicShieldAction {
    #[default]
    FullBlur,
    SwitchToBrb,
}

/// Per-application audio mixer channel (with 1-click Twitch VOD Track protection).
/// OBS-parity Window Match Priority used by Application Audio Capture, Window Capture, and Game Capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindowMatchPriority {
    /// Match exact window title only; otherwise capture nothing.
    ExactTitle,
    /// Match title first, otherwise find a window of the same Win32 window class.
    SameClass,
    /// Match title first, otherwise find any window belonging to the same executable (default).
    #[default]
    SameExecutable,
}

impl WindowMatchPriority {
    pub fn all() -> [Self; 3] {
        [Self::ExactTitle, Self::SameClass, Self::SameExecutable]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ExactTitle => "Match title, otherwise find nothing",
            Self::SameClass => "Match title, otherwise find window of same type",
            Self::SameExecutable => "Match title, otherwise find window of same executable",
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::ExactTitle => "match_exact_title",
            Self::SameClass => "match_same_class",
            Self::SameExecutable => "match_same_exe",
        }
    }
}

/// OBS-parity Game Capture mode selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GameCaptureMode {
    /// Automatically detect and capture any active fullscreen application/game.
    #[default]
    AnyFullscreen,
    /// Capture a specific target window with Window Match Priority.
    SpecificWindow,
    /// Capture the currently focused foreground window when triggered by hotkey.
    ForegroundHotkey,
}

impl GameCaptureMode {
    pub fn all() -> [Self; 3] {
        [Self::AnyFullscreen, Self::SpecificWindow, Self::ForegroundHotkey]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AnyFullscreen => "Capture any fullscreen application",
            Self::SpecificWindow => "Capture specific window",
            Self::ForegroundHotkey => "Capture foreground window with hotkey",
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::AnyFullscreen => "game_mode_fullscreen",
            Self::SpecificWindow => "game_mode_specific",
            Self::ForegroundHotkey => "game_mode_hotkey",
        }
    }
}

/// OBS-parity per-channel Audio Monitoring mode (`Off`, `MonitorOnly`, `MonitorAndOutput`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AudioMonitorMode {
    /// Route to stream & recording output only (no headphone monitoring).
    #[default]
    Off,
    /// Hear in headphones / monitoring device ONLY; mute from stream & recording output.
    MonitorOnly,
    /// Hear in headphones / monitoring device AND send to stream & recording output.
    MonitorAndOutput,
}

impl AudioMonitorMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::MonitorOnly, Self::MonitorAndOutput];

    #[inline]
    pub fn sends_to_monitor(self) -> bool {
        matches!(self, Self::MonitorOnly | Self::MonitorAndOutput)
    }

    #[inline]
    pub fn sends_to_output(self) -> bool {
        matches!(self, Self::Off | Self::MonitorAndOutput)
    }

    /// 1-click headphone toggle: `Off` <-> `MonitorAndOutput` (and `MonitorOnly` -> `Off`).
    #[inline]
    pub fn toggle_quick(self) -> Self {
        match self {
            Self::Off => Self::MonitorAndOutput,
            Self::MonitorOnly | Self::MonitorAndOutput => Self::Off,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Off => "monitor_off",
            Self::MonitorOnly => "monitor_only",
            Self::MonitorAndOutput => "monitor_and_output",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::Off => "Monitor Off",
            Self::MonitorOnly => "Monitor Only (mute output)",
            Self::MonitorAndOutput => "Monitor and Output",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioChannelConfig {
    pub id: String,
    pub label: String,
    pub exe_name: String,
    pub gain_pct: f32,
    pub muted: bool,
    /// When false, routed to Live Track 1 only and excluded from Twitch VOD Track 2.
    pub vod_track: bool,
    /// OBS-parity per-channel Audio Monitoring routing mode (defaults to `Off`).
    pub monitor_mode: AudioMonitorMode,
    /// Optional window title targeted by per-application WASAPI Process Loopback.
    pub window_title: String,
    /// Optional Win32 window class targeted when `match_priority == SameClass`.
    pub window_class: String,
    /// OBS-parity window match priority for automatic reconnection across song/level changes.
    pub match_priority: WindowMatchPriority,
    /// Resolved Win32 PID for active Windows 10/11 Process Loopback (0 = unresolved / global).
    pub target_pid: u32,
    /// Scene widget ID that owns this dynamic per-app strip (`AppAudioSource` or `GameCapture` with `capture_audio`).
    pub source_widget_id: Option<String>,
}

impl Default for AudioChannelConfig {
    fn default() -> Self {
        Self {
            id: "mic".into(),
            label: "Mic/Aux".into(),
            exe_name: String::new(),
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
            monitor_mode: AudioMonitorMode::Off,
            window_title: String::new(),
            window_class: String::new(),
            match_priority: WindowMatchPriority::SameExecutable,
            target_pid: 0,
            source_widget_id: None,
        }
    }
}

/// Clean OBS-style default audio mixer: ONLY the 2 real OS global channels (`Mic/Aux`, `Desktop Audio`).
/// Users can add per-app audio anytime via `+ Add Source -> Application Audio`.
pub fn default_audio_channels() -> Vec<AudioChannelConfig> {
    vec![
        AudioChannelConfig {
            id: "mic".into(),
            label: "Mic/Aux".into(),
            exe_name: String::new(),
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
            ..Default::default()
        },
        AudioChannelConfig {
            id: "desktop".into(),
            label: "Desktop Audio".into(),
            exe_name: String::new(),
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
            ..Default::default()
        },
    ]
}

/// Returns true if `channels` matches the unmodified legacy 4-channel default (`mic`, `game`, `discord`, `spotify`).
pub fn is_legacy_default_audio_channels(channels: &[AudioChannelConfig]) -> bool {
    channels.len() == 4
        && channels[0].id == "mic"
        && channels[1].id == "game"
        && channels[2].id == "discord"
        && channels[3].id == "spotify"
}

pub fn default_panic_shield_apps() -> Vec<String> {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "Discord.exe",
        "1Password.exe",
        "Bitwarden.exe",
        "explorer.exe",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Saved stream info preset (Dashboard).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TitlePreset {
    pub name: String,
    pub title: String,
    pub category: String,
    pub tags: String,
}

pub fn default_title_presets() -> Vec<TitlePreset> {
    vec![
        TitlePreset {
            name: "Gaming".into(),
            title: "Chill gaming session | come hang out".into(),
            category: "Games + Demos".into(),
            tags: "English, Gaming, Chill".into(),
        },
        TitlePreset {
            name: "Just Chatting".into(),
            title: "Coffee & chat | ask me anything".into(),
            category: "Just Chatting".into(),
            tags: "English, JustChatting".into(),
        },
        TitlePreset {
            name: "Coding".into(),
            title: "Building StreamOx in Rust".into(),
            category: "Software and Game Development".into(),
            tags: "English, Rust, Programming".into(),
        },
    ]
}

/// Built-in App Theme presets + full Custom builder.
/// Defaults to `Old` (OBS Studio 32 Yami Classic layout + StreamOx right-hand Chat dock) on fresh launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppThemePreset {
    Modern,
    Pixel,
    #[default]
    Old,
    Kick,
    Twitch,
    YouTube,
    Custom,
}

impl AppThemePreset {
    pub fn label(self) -> &'static str {
        match self {
            AppThemePreset::Modern => "Modern",
            AppThemePreset::Pixel => "Pixel",
            AppThemePreset::Old => "Old (Classic)",
            AppThemePreset::Kick => "Kick",
            AppThemePreset::Twitch => "Twitch",
            AppThemePreset::YouTube => "YouTube",
            AppThemePreset::Custom => "Custom",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            AppThemePreset::Modern => "Modern",
            AppThemePreset::Pixel => "Pixel",
            AppThemePreset::Old => "Classic",
            AppThemePreset::Kick => "Kick",
            AppThemePreset::Twitch => "Twitch",
            AppThemePreset::YouTube => "YouTube",
            AppThemePreset::Custom => "Custom",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AppThemePreset::Modern => "Jet Black & Cobalt Blue studio aesthetic (default).",
            AppThemePreset::Pixel => "8-bit arcade aesthetic: 0px sharp corners, 2px borders, hard offset shadows & monospace.",
            AppThemePreset::Old => "Classic Easy Mode: large legible text, plain labels, and simple 3-block controls.",
            AppThemePreset::Kick => "Pitch black canvas with vibrant Kick Green (#53FC18) accents.",
            AppThemePreset::Twitch => "Deep charcoal surfaces with signature Twitch Purple (#9146FF) accents.",
            AppThemePreset::YouTube => "Deep YouTube Studio dark surfaces (#0F0F0F) with crisp Crimson Red (#FF0033) accents.",
            AppThemePreset::Custom => "Fully customizable colors, corner rounding, border width & UI density.",
        }
    }

    pub fn all() -> [AppThemePreset; 7] {
        [
            AppThemePreset::Modern,
            AppThemePreset::Pixel,
            AppThemePreset::Old,
            AppThemePreset::Kick,
            AppThemePreset::Twitch,
            AppThemePreset::YouTube,
            AppThemePreset::Custom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Compact,
    #[default]
    Normal,
    Comfortable,
}

impl UiDensity {
    pub fn label(self) -> &'static str {
        match self {
            UiDensity::Compact => "Compact",
            UiDensity::Normal => "Normal",
            UiDensity::Comfortable => "Comfortable",
        }
    }

    pub fn all() -> [UiDensity; 3] {
        [UiDensity::Compact, UiDensity::Normal, UiDensity::Comfortable]
    }
}

/// Structural Studio UI layout family (each theme ships with its own distinct structure,
/// and `Custom` lets users combine any base structure with custom colors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StudioLayoutKind {
    #[default]
    Modern,
    ClassicBottomDock,
    PixelArcade,
    KickPlayerBar,
    TwitchStreamManager,
    YouTubeStudio,
}

impl StudioLayoutKind {
    pub fn label(self) -> &'static str {
        match self {
            StudioLayoutKind::Modern => "Modern Pro Studio",
            StudioLayoutKind::ClassicBottomDock => "Classic 4-Column Bottom Dock",
            StudioLayoutKind::PixelArcade => "Pixel 8-Bit Arcade",
            StudioLayoutKind::KickPlayerBar => "Kick Player Bar",
            StudioLayoutKind::TwitchStreamManager => "Twitch Stream Manager",
            StudioLayoutKind::YouTubeStudio => "YouTube Live Studio",
        }
    }

    pub fn all() -> [StudioLayoutKind; 6] {
        [
            StudioLayoutKind::Modern,
            StudioLayoutKind::ClassicBottomDock,
            StudioLayoutKind::PixelArcade,
            StudioLayoutKind::KickPlayerBar,
            StudioLayoutKind::TwitchStreamManager,
            StudioLayoutKind::YouTubeStudio,
        ]
    }
}

/// Dynamic platform brand identity (`KickOx`, `TwitchOx`, `YouTubeOx`, `StreamOx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandIdentity {
    pub prefix: &'static str,
    pub suffix: &'static str,
    pub full_name: &'static str,
    pub window_title: &'static str,
}

impl BrandIdentity {
    pub fn resolve(
        theme: AppThemePreset,
        destination: StreamDestination,
        auto_platform_brand: bool,
    ) -> Self {
        match theme {
            AppThemePreset::Kick => Self {
                prefix: "Kick",
                suffix: "Ox",
                full_name: "KickOx",
                window_title: "KickOx v1.5.0-beta",
            },
            AppThemePreset::Twitch => Self {
                prefix: "Twitch",
                suffix: "Ox",
                full_name: "TwitchOx",
                window_title: "TwitchOx v1.5.0-beta",
            },
            AppThemePreset::YouTube => Self {
                prefix: "YouTube",
                suffix: "Ox",
                full_name: "YouTubeOx",
                window_title: "YouTubeOx v1.5.0-beta",
            },
            _ => {
                if auto_platform_brand && destination == StreamDestination::Kick {
                    Self {
                        prefix: "Kick",
                        suffix: "Ox",
                        full_name: "KickOx",
                        window_title: "KickOx v1.5.0-beta",
                    }
                } else if auto_platform_brand && destination == StreamDestination::YouTube {
                    Self {
                        prefix: "YouTube",
                        suffix: "Ox",
                        full_name: "YouTubeOx",
                        window_title: "YouTubeOx v1.5.0-beta",
                    }
                } else {
                    Self {
                        prefix: "Stream",
                        suffix: "Ox",
                        full_name: "StreamOx",
                        window_title: "StreamOx v1.5.0-beta",
                    }
                }
            }
        }
    }
}

/// Border contrast style for Custom UI Themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BorderContrast {
    #[default]
    Subtle,
    Crisp,
    Borderless,
}

impl BorderContrast {
    pub fn label(self) -> &'static str {
        match self {
            BorderContrast::Subtle => "Subtle",
            BorderContrast::Crisp => "Crisp",
            BorderContrast::Borderless => "Borderless",
        }
    }

    pub fn all() -> [BorderContrast; 3] {
        [BorderContrast::Subtle, BorderContrast::Crisp, BorderContrast::Borderless]
    }
}

fn default_custom_bg_bar() -> String {
    "#181B24".into()
}

fn default_custom_text_muted() -> String {
    "#8E96A8".into()
}

fn default_custom_border_color() -> String {
    "#262B38".into()
}

fn default_custom_font_scale() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomThemeConfig {
    pub name: String,
    pub bg_base: String,
    pub bg_panel: String,
    #[serde(default = "default_custom_bg_bar")]
    pub bg_bar: String,
    pub accent: String,
    pub text_primary: String,
    #[serde(default = "default_custom_text_muted")]
    pub text_muted: String,
    #[serde(default = "default_custom_border_color")]
    pub border_color: String,
    pub corner_radius: u8,
    pub border_thickness: f32,
    #[serde(default)]
    pub border_contrast: BorderContrast,
    #[serde(default = "default_custom_font_scale")]
    pub font_scale: f32,
    pub density: UiDensity,
    pub base_layout: StudioLayoutKind,
}

impl Default for CustomThemeConfig {
    fn default() -> Self {
        Self {
            name: "Custom Studio".into(),
            bg_base: "#06070A".into(),
            bg_panel: "#0C0E14".into(),
            bg_bar: "#16161B".into(),
            accent: "#2563EB".into(),
            text_primary: "#E8ECF4".into(),
            text_muted: "#8E96A8".into(),
            border_color: "#222530".into(),
            corner_radius: 6,
            border_thickness: 1.0,
            border_contrast: BorderContrast::Subtle,
            font_scale: 1.0,
            density: UiDensity::Normal,
            base_layout: StudioLayoutKind::Modern,
        }
    }
}

/// Versioned `.soxtheme` shareable JSON envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SoxThemeFile {
    format: String,
    theme: CustomThemeConfig,
}

impl CustomThemeConfig {
    /// Seeds a full Custom Theme from any built-in preset (for "Customize Current Theme" & "Reset to Preset Default").
    pub fn from_preset(preset: AppThemePreset) -> Self {
        match preset {
            AppThemePreset::Old => Self {
                name: "OBS Yami Custom".into(),
                bg_base: "#121418".into(),
                bg_panel: "#1E2028".into(),
                bg_bar: "#242731".into(),
                accent: "#2A52BE".into(),
                text_primary: "#F5F7FA".into(),
                text_muted: "#A6ACBE".into(),
                border_color: "#2E323E".into(),
                corner_radius: 4,
                border_thickness: 1.0,
                border_contrast: BorderContrast::Subtle,
                font_scale: 1.0,
                density: UiDensity::Normal,
                base_layout: StudioLayoutKind::ClassicBottomDock,
            },
            AppThemePreset::Kick => Self {
                name: "KickOx Custom".into(),
                bg_base: "#09090B".into(),
                bg_panel: "#111115".into(),
                bg_bar: "#16161B".into(),
                accent: "#53FC18".into(),
                text_primary: "#F3F5F9".into(),
                text_muted: "#8E94A4".into(),
                border_color: "#222228".into(),
                corner_radius: 4,
                border_thickness: 1.0,
                border_contrast: BorderContrast::Subtle,
                font_scale: 1.0,
                density: UiDensity::Normal,
                base_layout: StudioLayoutKind::KickPlayerBar,
            },
            AppThemePreset::Twitch => Self {
                name: "TwitchOx Custom".into(),
                bg_base: "#09090B".into(),
                bg_panel: "#111115".into(),
                bg_bar: "#16161B".into(),
                accent: "#9146FF".into(),
                text_primary: "#F3F5F9".into(),
                text_muted: "#8E94A4".into(),
                border_color: "#222228".into(),
                corner_radius: 4,
                border_thickness: 1.0,
                border_contrast: BorderContrast::Subtle,
                font_scale: 1.0,
                density: UiDensity::Normal,
                base_layout: StudioLayoutKind::TwitchStreamManager,
            },
            AppThemePreset::YouTube => Self {
                name: "YouTubeOx Custom".into(),
                bg_base: "#09090B".into(),
                bg_panel: "#111115".into(),
                bg_bar: "#16161B".into(),
                accent: "#FF0033".into(),
                text_primary: "#F3F5F9".into(),
                text_muted: "#8E94A4".into(),
                border_color: "#222228".into(),
                corner_radius: 4,
                border_thickness: 1.0,
                border_contrast: BorderContrast::Subtle,
                font_scale: 1.0,
                density: UiDensity::Normal,
                base_layout: StudioLayoutKind::YouTubeStudio,
            },
            AppThemePreset::Pixel => Self {
                name: "Pixel Arcade Custom".into(),
                bg_base: "#0B0C14".into(),
                bg_panel: "#11131F".into(),
                bg_bar: "#181B2C".into(),
                accent: "#38BDF8".into(),
                text_primary: "#F1F5FF".into(),
                text_muted: "#A6B3D4".into(),
                border_color: "#262C46".into(),
                corner_radius: 0,
                border_thickness: 2.0,
                border_contrast: BorderContrast::Crisp,
                font_scale: 1.0,
                density: UiDensity::Normal,
                base_layout: StudioLayoutKind::PixelArcade,
            },
            AppThemePreset::Modern | AppThemePreset::Custom => Self::default(),
        }
    }

    /// Exports this custom UI theme to shareable `.soxtheme` JSON.
    pub fn to_soxtheme_json(&self) -> anyhow::Result<String> {
        let env = SoxThemeFile {
            format: "streamox_theme_v1".into(),
            theme: self.clone(),
        };
        Ok(serde_json::to_string_pretty(&env)?)
    }

    /// Imports a `.soxtheme` JSON file (accepting both the versioned envelope and raw `CustomThemeConfig`).
    pub fn from_soxtheme_json(raw: &str) -> anyhow::Result<Self> {
        if let Ok(env) = serde_json::from_str::<SoxThemeFile>(raw) {
            let mut t = env.theme;
            t.corner_radius = t.corner_radius.min(10);
            t.font_scale = t.font_scale.clamp(0.85, 1.25);
            return Ok(t);
        }
        let mut t: CustomThemeConfig = serde_json::from_str(raw)?;
        t.corner_radius = t.corner_radius.min(10);
        t.font_scale = t.font_scale.clamp(0.85, 1.25);
        Ok(t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatDockPosition {
    #[default]
    Right,
    Left,
    Bottom,
    Floating,
    Hidden,
}

impl ChatDockPosition {
    pub fn label(self) -> &'static str {
        match self {
            ChatDockPosition::Right => "Right",
            ChatDockPosition::Left => "Left",
            ChatDockPosition::Bottom => "Bottom",
            ChatDockPosition::Floating => "Floating Window",
            ChatDockPosition::Hidden => "Hidden",
        }
    }

    pub fn all() -> [ChatDockPosition; 5] {
        [
            ChatDockPosition::Right,
            ChatDockPosition::Left,
            ChatDockPosition::Bottom,
            ChatDockPosition::Floating,
            ChatDockPosition::Hidden,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SidebarPosition {
    #[default]
    Left,
    Right,
    BottomStrip,
    Hidden,
}

impl SidebarPosition {
    pub fn label(self) -> &'static str {
        match self {
            SidebarPosition::Left => "Left",
            SidebarPosition::Right => "Right",
            SidebarPosition::BottomStrip => "Bottom Strip",
            SidebarPosition::Hidden => "Hidden",
        }
    }

    pub fn all() -> [SidebarPosition; 4] {
        [
            SidebarPosition::Left,
            SidebarPosition::Right,
            SidebarPosition::BottomStrip,
            SidebarPosition::Hidden,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToolbarPosition {
    #[default]
    Bottom,
    Top,
}

impl ToolbarPosition {
    pub fn label(self) -> &'static str {
        match self {
            ToolbarPosition::Bottom => "Bottom",
            ToolbarPosition::Top => "Top",
        }
    }

    pub fn all() -> [ToolbarPosition; 2] {
        [ToolbarPosition::Bottom, ToolbarPosition::Top]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    DefaultStudio,
    LeftHandedChat,
    WideStageBottom,
    UltraMinimal,
}

impl LayoutPreset {
    pub fn label(self) -> &'static str {
        match self {
            LayoutPreset::DefaultStudio => "Default Studio",
            LayoutPreset::LeftHandedChat => "Left-Handed Chat",
            LayoutPreset::WideStageBottom => "Wide Stage (Bottom Panels)",
            LayoutPreset::UltraMinimal => "Ultra Minimal",
        }
    }

    pub fn all() -> [LayoutPreset; 4] {
        [
            LayoutPreset::DefaultStudio,
            LayoutPreset::LeftHandedChat,
            LayoutPreset::WideStageBottom,
            LayoutPreset::UltraMinimal,
        ]
    }
}

/// Customizable workspace panel placement & persisted panel dimensions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceLayoutConfig {
    pub chat_position: ChatDockPosition,
    pub sidebar_position: SidebarPosition,
    pub toolbar_position: ToolbarPosition,
    pub chat_width: f32,
    pub chat_height: f32,
    pub sidebar_width: f32,
    pub sidebar_height: f32,
}

impl Default for WorkspaceLayoutConfig {
    fn default() -> Self {
        Self {
            chat_position: ChatDockPosition::Right,
            sidebar_position: SidebarPosition::Left,
            toolbar_position: ToolbarPosition::Bottom,
            chat_width: 340.0,
            chat_height: 220.0,
            sidebar_width: 248.0,
            sidebar_height: 190.0,
        }
    }
}

impl WorkspaceLayoutConfig {
    pub fn from_preset(preset: LayoutPreset) -> Self {
        match preset {
            LayoutPreset::DefaultStudio => Self::default(),
            LayoutPreset::LeftHandedChat => Self {
                chat_position: ChatDockPosition::Left,
                sidebar_position: SidebarPosition::Right,
                toolbar_position: ToolbarPosition::Bottom,
                ..Self::default()
            },
            LayoutPreset::WideStageBottom => Self {
                chat_position: ChatDockPosition::Bottom,
                sidebar_position: SidebarPosition::BottomStrip,
                toolbar_position: ToolbarPosition::Top,
                chat_height: 200.0,
                sidebar_height: 168.0,
                ..Self::default()
            },
            LayoutPreset::UltraMinimal => Self {
                chat_position: ChatDockPosition::Hidden,
                sidebar_position: SidebarPosition::Hidden,
                toolbar_position: ToolbarPosition::Bottom,
                ..Self::default()
            },
        }
    }
}

/// Active streaming output destination (single platform or 2/3-way multistream).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StreamDestination {
    #[default]
    Twitch,
    Kick,
    YouTube,
    #[serde(alias = "both")]
    Multistream,
}

impl StreamDestination {
    pub fn label(self) -> &'static str {
        match self {
            StreamDestination::Twitch => "Twitch",
            StreamDestination::Kick => "Kick",
            StreamDestination::YouTube => "YouTube Live",
            StreamDestination::Multistream => "Multistream (Twitch / Kick / YouTube)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            StreamDestination::Twitch => "Twitch",
            StreamDestination::Kick => "Kick",
            StreamDestination::YouTube => "YouTube",
            StreamDestination::Multistream => "Multistream",
        }
    }

    pub fn all() -> [StreamDestination; 4] {
        [
            StreamDestination::Twitch,
            StreamDestination::Kick,
            StreamDestination::YouTube,
            StreamDestination::Multistream,
        ]
    }
}

pub const DEFAULT_KICK_STREAM_URL: &str =
    "rtmps://fa723fc1b171.global-contribute.live-video.net/app/";
pub const DEFAULT_YOUTUBE_RTMP_URL: &str = "rtmp://a.rtmp.youtube.com/live2/";

/// Curated category groups for the Kick / Twitch-style searchable Category Picker.
pub const CATEGORY_IRL_LIFESTYLE: &[&str] = &[
    "IRL",
    "Travel & Outdoors",
    "Just Chatting",
    "I'm Only Sleeping",
    "Food & Drink",
    "Fitness & Health",
];

pub const CATEGORY_TOP_GAMES: &[&str] = &[
    "Counter-Strike 2",
    "VALORANT",
    "League of Legends",
    "Grand Theft Auto V",
    "Minecraft",
    "Fortnite",
    "Rust",
    "Apex Legends",
    "World of Warcraft",
    "Dota 2",
];

pub const CATEGORY_CREATIVE_TECH: &[&str] = &[
    "Software & Game Development",
    "Art",
    "Music",
    "Talk Shows & Podcasts",
    "Special Events",
];

/// Built-in 1-click Stream Category presets for Scene linking & live switching.
pub const STREAM_CATEGORY_PRESETS: &[&str] = &[
    "Just Chatting",
    "IRL",
    "Travel & Outdoors",
    "I'm Only Sleeping",
    "Counter-Strike 2",
    "VALORANT",
    "League of Legends",
    "Grand Theft Auto V",
    "Minecraft",
    "Fortnite",
    "Rust",
    "Software & Game Development",
    "Music",
    "Art",
    "Talk Shows & Podcasts",
    "Special Events",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CategoryGroupTab {
    #[default]
    All,
    IrlLifestyle,
    TopGames,
    CreativeTech,
    Recent,
}

impl CategoryGroupTab {
    pub fn label(self) -> &'static str {
        match self {
            CategoryGroupTab::All => "All",
            CategoryGroupTab::IrlLifestyle => "IRL & Lifestyle",
            CategoryGroupTab::TopGames => "Top Games",
            CategoryGroupTab::CreativeTech => "Creative & Tech",
            CategoryGroupTab::Recent => "Recent",
        }
    }

    pub fn all() -> [CategoryGroupTab; 5] {
        [
            CategoryGroupTab::All,
            CategoryGroupTab::IrlLifestyle,
            CategoryGroupTab::TopGames,
            CategoryGroupTab::CreativeTech,
            CategoryGroupTab::Recent,
        ]
    }
}

/// Filters curated + recent categories by active group tab and case-insensitive substring query.
pub fn filter_categories(
    tab: CategoryGroupTab,
    query: &str,
    recent: &[String],
) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut push_unique = |name: &str| {
        if !q.is_empty() && !name.to_lowercase().contains(&q) {
            return;
        }
        if !out.iter().any(|x| x.eq_ignore_ascii_case(name)) {
            out.push(name.to_string());
        }
    };
    match tab {
        CategoryGroupTab::Recent => {
            for r in recent {
                push_unique(r);
            }
        }
        CategoryGroupTab::IrlLifestyle => {
            for &c in CATEGORY_IRL_LIFESTYLE {
                push_unique(c);
            }
        }
        CategoryGroupTab::TopGames => {
            for &c in CATEGORY_TOP_GAMES {
                push_unique(c);
            }
        }
        CategoryGroupTab::CreativeTech => {
            for &c in CATEGORY_CREATIVE_TECH {
                push_unique(c);
            }
        }
        CategoryGroupTab::All => {
            for r in recent {
                push_unique(r);
            }
            for &c in CATEGORY_IRL_LIFESTYLE {
                push_unique(c);
            }
            for &c in CATEGORY_TOP_GAMES {
                push_unique(c);
            }
            for &c in CATEGORY_CREATIVE_TECH {
                push_unique(c);
            }
        }
    }
    out
}

/// Animated scene transition style for Studio stage & Clean Overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneTransitionKind {
    Cut,
    #[default]
    SmoothFade,
    Slide,
    PixelDissolve,
    GlitchFlash,
    Stinger,
}

impl SceneTransitionKind {
    pub fn label(self) -> &'static str {
        match self {
            SceneTransitionKind::Cut => "Cut",
            SceneTransitionKind::SmoothFade => "Fade",
            SceneTransitionKind::Slide => "Slide",
            SceneTransitionKind::PixelDissolve => "Pixel Dissolve",
            SceneTransitionKind::GlitchFlash => "Glitch Flash",
            SceneTransitionKind::Stinger => "Stinger",
        }
    }

    pub fn all() -> [SceneTransitionKind; 6] {
        [
            SceneTransitionKind::SmoothFade,
            SceneTransitionKind::Cut,
            SceneTransitionKind::Slide,
            SceneTransitionKind::PixelDissolve,
            SceneTransitionKind::GlitchFlash,
            SceneTransitionKind::Stinger,
        ]
    }
}

/// Named Streaming Profile (stored independently from Scene Collections, e.g. `Kick_Profile`, `Twitch_Main`, `IRL_Setup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamProfile {
    pub name: String,
    pub destination: StreamDestination,
    pub resolution: Resolution,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub encoder: EncoderKind,
    pub audio_bitrate_kbps: u32,
    pub bandwidth_test: bool,
}

impl Default for StreamProfile {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            destination: StreamDestination::Twitch,
            resolution: Resolution::P1080,
            fps: 60,
            bitrate_kbps: 6000,
            encoder: EncoderKind::Nvenc,
            audio_bitrate_kbps: 160,
            bandwidth_test: true,
        }
    }
}

pub fn default_profiles() -> Vec<StreamProfile> {
    vec![
        StreamProfile {
            name: "Default".into(),
            ..Default::default()
        },
        StreamProfile {
            name: "Twitch_Main".into(),
            destination: StreamDestination::Twitch,
            resolution: Resolution::P1080,
            fps: 60,
            bitrate_kbps: 6000,
            encoder: EncoderKind::Nvenc,
            audio_bitrate_kbps: 160,
            bandwidth_test: false,
        },
        StreamProfile {
            name: "Kick_Profile".into(),
            destination: StreamDestination::Kick,
            resolution: Resolution::P1080,
            fps: 60,
            bitrate_kbps: 8000,
            encoder: EncoderKind::Nvenc,
            audio_bitrate_kbps: 192,
            bandwidth_test: false,
        },
        StreamProfile {
            name: "IRL_Setup".into(),
            destination: StreamDestination::Twitch,
            resolution: Resolution::P720,
            fps: 30,
            bitrate_kbps: 3500,
            encoder: EncoderKind::Nvenc,
            audio_bitrate_kbps: 128,
            bandwidth_test: false,
        },
    ]
}

/// One step inside a Multi-Action Studio Macro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum MacroStep {
    SwitchScene { scene_name: String },
    SetMicMuted { muted: bool },
    SetBrb { active: bool },
    StartCountdown { secs: u32 },
    StopCountdown,
    SendChat { message: String },
    SetCategory { category: String },
    SaveClip,
}

impl MacroStep {
    pub fn summary(&self) -> String {
        match self {
            MacroStep::SwitchScene { scene_name } => format!("Scene -> {scene_name}"),
            MacroStep::SetMicMuted { muted: true } => "Mute Mic".into(),
            MacroStep::SetMicMuted { muted: false } => "Unmute Mic".into(),
            MacroStep::SetBrb { active: true } => "BRB ON".into(),
            MacroStep::SetBrb { active: false } => "BRB OFF".into(),
            MacroStep::StartCountdown { secs } => format!("Start Timer ({}m)", secs / 60),
            MacroStep::StopCountdown => "Stop Timer".into(),
            MacroStep::SendChat { message } => format!("Chat: {}", message.chars().take(24).collect::<String>()),
            MacroStep::SetCategory { category } => format!("Category -> {category}"),
            MacroStep::SaveClip => "Save Clip".into(),
        }
    }
}

/// Editable multi-action Stream Deck macro persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioMacro {
    pub id: String,
    pub name: String,
    pub hotkey: String,
    pub steps: Vec<MacroStep>,
}

impl Default for StudioMacro {
    fn default() -> Self {
        Self {
            id: "macro-1".into(),
            name: "Custom Macro".into(),
            hotkey: String::new(),
            steps: Vec::new(),
        }
    }
}

pub fn default_macros() -> Vec<StudioMacro> {
    vec![
        StudioMacro {
            id: "macro-brb".into(),
            name: "BRB Break".into(),
            hotkey: String::new(),
            steps: vec![
                MacroStep::SwitchScene { scene_name: "Be Right Back".into() },
                MacroStep::SetBrb { active: true },
                MacroStep::SetMicMuted { muted: true },
                MacroStep::StartCountdown { secs: 300 },
                MacroStep::SendChat { message: "Be right back in 5 minutes! Stretch & hydrate!".into() },
            ],
        },
        StudioMacro {
            id: "macro-back".into(),
            name: "Back Live".into(),
            hotkey: String::new(),
            steps: vec![
                MacroStep::SetBrb { active: false },
                MacroStep::SetMicMuted { muted: false },
                MacroStep::StopCountdown,
                MacroStep::SendChat { message: "We are back live!".into() },
            ],
        },
    ]
}

/// StreamOx v1.0 / v1.1 Home-PC IRL Ingest, Anti-Dox Map & Disconnect Protection configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IrlConfig {
    pub enabled: bool,
    pub srt_port: u16,
    pub srt_latency_ms: u32,
    pub srt_passphrase: String,
    pub use_tailscale: bool,
    pub live_scene_id: String,
    pub fallback_scene_id: String,
    pub offline_scene_id: String,
    pub low_bitrate_kbps: f32,
    pub low_bitrate_trigger_secs: f32,
    pub offline_trigger_secs: f32,
    pub auto_return_secs: f32,
    pub auto_switch_enabled: bool,
    pub location_privacy_fuzz: bool,
    // v1.1 IRL Live Map & Home Privacy Zone Anti-Dox Safety
    pub map_home_enabled: bool,
    pub map_home_lat: f64,
    pub map_home_lon: f64,
    pub map_home_radius_m: f32,
    pub map_coarse_zoom: bool,
    pub map_tiles_enabled: bool,
    pub map_hidden: bool,
}

impl Default for IrlConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            srt_port: 9000,
            srt_latency_ms: 600,
            srt_passphrase: String::new(),
            use_tailscale: false,
            live_scene_id: String::new(),
            fallback_scene_id: String::new(),
            offline_scene_id: String::new(),
            low_bitrate_kbps: 450.0,
            low_bitrate_trigger_secs: 3.0,
            offline_trigger_secs: 45.0,
            auto_return_secs: 2.0,
            auto_switch_enabled: true,
            location_privacy_fuzz: true,
            map_home_enabled: true,
            map_home_lat: 48.1486,
            map_home_lon: 17.1077,
            map_home_radius_m: 1500.0,
            map_coarse_zoom: true,
            map_tiles_enabled: true,
            map_hidden: false,
        }
    }
}

/// Computes exact great-circle distance in meters between two WGS84 latitude/longitude pairs (Haversine).
pub fn haversine_distance_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const EARTH_RADIUS_M: f64 = 6_371_000.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat * 0.5).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon * 0.5).sin().powi(2);
    let c = 2.0 * a.sqrt().clamp(0.0, 1.0).asin();
    EARTH_RADIUS_M * c
}

/// Returns `true` when `(lat, lon)` lies within the configured Anti-Dox Home Privacy Zone radius.
pub fn is_inside_home_zone(lat: f64, lon: f64, irl: &IrlConfig) -> bool {
    if !irl.map_home_enabled {
        return false;
    }
    let radius = irl.map_home_radius_m.clamp(500.0, 5000.0) as f64;
    haversine_distance_meters(lat, lon, irl.map_home_lat, irl.map_home_lon) <= radius
}

/// Live Heart Rate Monitor input source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HeartRateSource {
    #[default]
    BlePhoneBridge,
    PulsoidWebhook,
    Simulator,
}

impl HeartRateSource {
    pub fn label(self) -> &'static str {
        match self {
            HeartRateSource::BlePhoneBridge => "Phone Web Bluetooth (Free BLE)",
            HeartRateSource::PulsoidWebhook => "Pulsoid / Local Webhook",
            HeartRateSource::Simulator => "Built-In Simulator (Test Mode)",
        }
    }

    pub fn all() -> [HeartRateSource; 3] {
        [
            HeartRateSource::BlePhoneBridge,
            HeartRateSource::PulsoidWebhook,
            HeartRateSource::Simulator,
        ]
    }
}

/// What stays active when **Performance Sleep Mode (F12)** suspends the main Studio UI & preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceSleepTarget {
    #[default]
    KeepChatOnly,
    KeepGhostHudOnly,
    HeadlessTray,
}

impl PerformanceSleepTarget {
    pub fn label(self) -> &'static str {
        match self {
            PerformanceSleepTarget::KeepChatOnly => "Keep Chat Only (Slim Window)",
            PerformanceSleepTarget::KeepGhostHudOnly => "Keep Ghost HUD Only (1-Monitor)",
            PerformanceSleepTarget::HeadlessTray => "Headless Eco (Hotkeys & Mobile Remote)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PerformanceSleepTarget::KeepChatOnly => "Chat Only",
            PerformanceSleepTarget::KeepGhostHudOnly => "Ghost HUD",
            PerformanceSleepTarget::HeadlessTray => "Headless",
        }
    }

    pub fn all() -> [PerformanceSleepTarget; 3] {
        [
            PerformanceSleepTarget::KeepChatOnly,
            PerformanceSleepTarget::KeepGhostHudOnly,
            PerformanceSleepTarget::HeadlessTray,
        ]
    }
}

/// Captures pre-panic broadcast state so `All Clear — Resume Stream` restores everything cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PanicRestoreSnapshot {
    pub prev_scene_id: String,
    pub prev_mic_muted: bool,
    pub prev_desktop_muted: Vec<(String, bool)>,
    pub prev_map_hidden: bool,
    pub prev_privacy_masks: bool,
    pub prev_youtube_playing: bool,
}

impl PanicRestoreSnapshot {
    pub fn capture(cfg: &AppConfig, active_scene_id: &str, yt_playing: bool) -> Self {
        Self {
            prev_scene_id: active_scene_id.to_string(),
            prev_mic_muted: cfg.mic_muted,
            prev_desktop_muted: cfg
                .audio_channels
                .iter()
                .map(|c| (c.id.clone(), c.muted))
                .collect(),
            prev_map_hidden: cfg.irl.map_hidden,
            prev_privacy_masks: cfg.privacy_masks_enabled,
            prev_youtube_playing: yt_playing,
        }
    }

    /// Applies full Panic Shield mutations to `cfg`: mutes mic & all audio channels, hides IRL map, enables privacy masks.
    pub fn apply_panic(cfg: &mut AppConfig) {
        cfg.mic_muted = true;
        for ch in &mut cfg.audio_channels {
            ch.muted = true;
        }
        cfg.irl.map_hidden = true;
        cfg.privacy_masks_enabled = true;
    }

    /// Cleanly restores pre-panic audio, map, and privacy mask state into `cfg`.
    pub fn restore(&self, cfg: &mut AppConfig) {
        cfg.mic_muted = self.prev_mic_muted;
        for (id, was_muted) in &self.prev_desktop_muted {
            if let Some(ch) = cfg.audio_channels.iter_mut().find(|c| c.id == *id) {
                ch.muted = *was_muted;
            }
        }
        cfg.irl.map_hidden = self.prev_map_hidden;
        cfg.privacy_masks_enabled = self.prev_privacy_masks;
    }
}

/// Returns the user-writable fallback directory (`%APPDATA%\StreamOx` on Windows).
pub fn appdata_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("StreamOx");
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("StreamOx");
            }
        }
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".config").join("streamox");
        }
    }
    std::env::temp_dir().join("streamox")
}

/// Checks whether `dir` is writable by attempting to create & remove a tiny probe file.
pub fn is_dir_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".streamox_probe_{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Writes `content` to `path` cleanly on Windows without failing on transient `os error 5` locks:
/// 1. Retries up to 3 times (30ms backoff), trying atomic `.tmp` rename first and falling back
///    to direct open/truncate/write if `rename` hits `PermissionDenied`.
/// 2. If the target directory itself is non-writable (`PermissionDenied`), falls back automatically
///    to `%APPDATA%\StreamOx\<filename>` (creating it if needed) and returns the actual written path.
pub fn write_string_resilient(path: &Path, content: &str) -> anyhow::Result<PathBuf> {
    use std::io::Write;

    let try_write_target = |target: &Path| -> std::io::Result<()> {
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = target.with_extension(format!(
            "{}.tmp.{}",
            target.extension().and_then(|e| e.to_str()).unwrap_or("cfg"),
            std::process::id()
        ));
        let mut last_err: Option<std::io::Error> = None;
        for attempt in 0..3 {
            // Try atomic temp + rename first
            let atomic_res = (|| -> std::io::Result<()> {
                {
                    let mut f = std::fs::OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(true)
                        .open(&tmp)?;
                    f.write_all(content.as_bytes())?;
                    f.flush()?;
                }
                std::fs::rename(&tmp, target)
            })();

            match atomic_res {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    // On Windows, `rename` over an existing file frequently returns AccessDenied (os error 5).
                    // Immediately fall back to direct truncate+write!
                    let direct_res = (|| -> std::io::Result<()> {
                        let mut f = std::fs::OpenOptions::new()
                            .write(true)
                            .create(true)
                            .truncate(true)
                            .open(target)?;
                        f.write_all(content.as_bytes())?;
                        f.flush()
                    })();
                    match direct_res {
                        Ok(()) => return Ok(()),
                        Err(de) => {
                            last_err = Some(if de.kind() == std::io::ErrorKind::PermissionDenied { de } else { e });
                            if attempt < 2 {
                                std::thread::sleep(std::time::Duration::from_millis(30));
                            }
                        }
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| std::io::Error::other("write failed")))
    };

    match try_write_target(path) {
        Ok(()) => Ok(path.to_path_buf()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let fname = path
                .file_name()
                .map(|f| f.to_os_string())
                .unwrap_or_else(|| std::ffi::OsString::from("config.toml"));
            let fallback_dir = appdata_data_dir();
            let fallback_path = fallback_dir.join(fname);
            try_write_target(&fallback_path)?;
            Ok(fallback_path)
        }
        Err(e) => Err(e.into()),
    }
}

/// Resolves the active StreamOx data directory.
/// When a `portable.txt` marker exists alongside `exe_dir`, keeps all configs/scenes/packs/clips inside `exe_dir`!
pub fn resolve_data_dir_with_exe(exe_dir: Option<&Path>, fallback_cwd: &Path) -> (PathBuf, bool) {
    if let Some(dir) = exe_dir {
        if dir.join("portable.txt").exists() {
            return (dir.to_path_buf(), true);
        }
    }
    (fallback_cwd.to_path_buf(), false)
}

/// Resolves the active data directory for the running `streamox.exe` process.
/// Automatically falls back to `%APPDATA%\StreamOx\` when the current working directory is read-only.
pub fn resolve_runtime_data_dir() -> (PathBuf, bool) {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (chosen, portable) = resolve_data_dir_with_exe(exe_dir.as_deref(), &cwd);
    if is_dir_writable(&chosen) {
        (chosen, portable)
    } else {
        let appdata = appdata_data_dir();
        let _ = std::fs::create_dir_all(&appdata);
        (appdata, false)
    }
}

/// Compares semantic versions (`"1.5.0-beta.1"` vs `"v1.5.0-beta.2"` or `"v1.5.0"`).
/// Returns `true` iff `latest > current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    fn parse(s: &str) -> ((u32, u32, u32), bool, u32) {
        let clean = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match clean.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (clean, None),
        };
        let mut it = core.split('.').map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });
        let maj = it.next().unwrap_or(0);
        let min = it.next().unwrap_or(0);
        let pat = it.next().unwrap_or(0);
        let is_stable = pre.is_none();
        let pre_num = pre
            .and_then(|p| p.split(|c: char| !c.is_ascii_digit()).rfind(|x| !x.is_empty()))
            .and_then(|d| d.parse::<u32>().ok())
            .unwrap_or(0);
        ((maj, min, pat), is_stable, pre_num)
    }
    parse(latest) > parse(current)
}

/// Live Heart Rate Monitor ("Tep") configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeartRateConfig {
    pub source: HeartRateSource,
    pub pulsoid_token: String,
    pub high_bpm_alert_threshold: u16,
    pub high_bpm_auto_clip: bool,
    pub simulator_enabled: bool,
    pub simulator_bpm: u16,
}

impl HeartRateConfig {
    /// Returns `true` when `bpm` is valid and crosses the configured high-BPM alert threshold.
    pub fn should_trigger_alert(&self, bpm: u16) -> bool {
        self.high_bpm_alert_threshold >= 80 && bpm >= self.high_bpm_alert_threshold && bpm <= 240
    }
}

impl Default for HeartRateConfig {
    fn default() -> Self {
        Self {
            source: HeartRateSource::BlePhoneBridge,
            pulsoid_token: String::new(),
            high_bpm_alert_threshold: 130,
            high_bpm_auto_clip: false,
            simulator_enabled: false,
            simulator_bpm: 86,
        }
    }
}

/// AI Director LLM provider for the `Ctrl+K` natural-language studio command bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    #[default]
    Anthropic,
    OpenAi,
    Ollama,
    Custom,
}

impl AiProvider {
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "Anthropic (Claude API)",
            AiProvider::OpenAi => "OpenAI (GPT / Codex API)",
            AiProvider::Ollama => "Local Ollama (Free & Private)",
            AiProvider::Custom => "Custom OpenAI-Compatible",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "claude-sonnet-4-20250514",
            AiProvider::OpenAi => "gpt-4o-mini",
            AiProvider::Ollama => "llama3.1",
            AiProvider::Custom => "gpt-4o-mini",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "https://api.anthropic.com",
            AiProvider::OpenAi => "https://api.openai.com",
            AiProvider::Ollama => "http://127.0.0.1:11434",
            AiProvider::Custom => "http://127.0.0.1:8080",
        }
    }

    pub fn all() -> [AiProvider; 4] {
        [
            AiProvider::Anthropic,
            AiProvider::OpenAi,
            AiProvider::Ollama,
            AiProvider::Custom,
        ]
    }
}

/// Client-side visual chat pacing speed (does NOT delay bot, AutoMod, giveaways, polls, or alerts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatPaceMode {
    #[default]
    Live,
    Smooth,
    Chill,
    Custom,
}

impl ChatPaceMode {
    pub fn label(self) -> &'static str {
        match self {
            ChatPaceMode::Live => "Live",
            ChatPaceMode::Smooth => "Smooth (400ms)",
            ChatPaceMode::Chill => "Chill (900ms)",
            ChatPaceMode::Custom => "Custom",
        }
    }

    pub fn interval_ms(self, custom_ms: u32) -> u32 {
        match self {
            ChatPaceMode::Live => 0,
            ChatPaceMode::Smooth => 400,
            ChatPaceMode::Chill => 900,
            ChatPaceMode::Custom => custom_ms.clamp(100, 2500),
        }
    }

    pub fn all() -> [ChatPaceMode; 4] {
        [
            ChatPaceMode::Live,
            ChatPaceMode::Smooth,
            ChatPaceMode::Chill,
            ChatPaceMode::Custom,
        ]
    }
}

/// Visual spacing density for Studio Chat, Chat Only, Pop-Out Chat, and Ghost HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatLineDensity {
    Compact,
    #[default]
    Comfortable,
    Airy,
}

impl ChatLineDensity {
    pub fn label(self) -> &'static str {
        match self {
            ChatLineDensity::Compact => "Compact",
            ChatLineDensity::Comfortable => "Comfortable",
            ChatLineDensity::Airy => "Airy",
        }
    }

    pub fn row_pad_y(self) -> f32 {
        match self {
            ChatLineDensity::Compact => 4.0,
            ChatLineDensity::Comfortable => 8.0,
            ChatLineDensity::Airy => 14.0,
        }
    }

    pub fn item_gap_y(self) -> f32 {
        match self {
            ChatLineDensity::Compact => 0.0,
            ChatLineDensity::Comfortable => 2.0,
            ChatLineDensity::Airy => 5.0,
        }
    }

    pub fn all() -> [ChatLineDensity; 3] {
        [
            ChatLineDensity::Compact,
            ChatLineDensity::Comfortable,
            ChatLineDensity::Airy,
        ]
    }
}

/// Streamer Chat Readability & Local Slow-Read settings persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatReadabilityConfig {
    pub pace_mode: ChatPaceMode,
    pub custom_pace_ms: u32,
    pub hover_to_pause: bool,
    pub collapse_duplicates: bool,
    pub font_size: f32,
    pub line_density: ChatLineDensity,
    pub zebra_rows: bool,
    pub focus_hide_badges: bool,
    pub focus_max_emotes: usize,
    pub show_unread_marker: bool,
}

impl Default for ChatReadabilityConfig {
    fn default() -> Self {
        Self {
            pace_mode: ChatPaceMode::Live,
            custom_pace_ms: 600,
            hover_to_pause: true,
            collapse_duplicates: true,
            font_size: 13.5,
            line_density: ChatLineDensity::Comfortable,
            zebra_rows: true,
            focus_hide_badges: false,
            focus_max_emotes: 0,
            show_unread_marker: true,
        }
    }
}

/// Per-event chat highlight & sound ping configuration (Donation, Kicks, Sub, Bits/SuperChat, @Mention).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatHighlightRule {
    pub enabled: bool,
    pub color_hex: String,
    /// Duration in seconds (`0.0..=15.0`, default `5.0`) of animated glow/pulse before settling to static tint.
    pub pulse_secs: f32,
    pub ping_enabled: bool,
    pub ping_volume: f32,
    pub custom_wav_path: String,
}

impl Default for ChatHighlightRule {
    fn default() -> Self {
        Self::for_kind(crate::events::ChatHighlightKind::Donation)
    }
}

impl ChatHighlightRule {
    pub fn for_kind(kind: crate::events::ChatHighlightKind) -> Self {
        Self {
            enabled: true,
            color_hex: kind.default_color_hex().to_string(),
            pulse_secs: 5.0,
            ping_enabled: !matches!(kind, crate::events::ChatHighlightKind::MentionOrQuestion),
            ping_volume: 0.70,
            custom_wav_path: String::new(),
        }
    }

    /// Returns `Some(0.0..=1.0)` animated glow pulse strength while `age_secs < pulse_secs`,
    /// or `None` once the pulse timer has decayed into a clean static highlight tint.
    pub fn pulse_intensity(&self, age_secs: f32) -> Option<f32> {
        let dur = self.pulse_secs.clamp(0.0, 15.0);
        if !self.enabled || dur <= 0.01 || age_secs < 0.0 || age_secs >= dur {
            return None;
        }
        let fade = 1.0 - (age_secs / dur).clamp(0.0, 1.0);
        let wave = 0.55 + 0.45 * (age_secs * 5.2).sin().abs();
        Some((fade * wave).clamp(0.0, 1.0))
    }
}

/// Complete per-event highlight & ping alert settings persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatHighlightsConfig {
    pub donation: ChatHighlightRule,
    pub kicks: ChatHighlightRule,
    pub subscription: ChatHighlightRule,
    pub bits_superchat: ChatHighlightRule,
    pub mention: ChatHighlightRule,
    pub show_highlights_on_overlay: bool,
}

impl Default for ChatHighlightsConfig {
    fn default() -> Self {
        use crate::events::ChatHighlightKind as K;
        Self {
            donation: ChatHighlightRule::for_kind(K::Donation),
            kicks: ChatHighlightRule::for_kind(K::Kicks),
            subscription: ChatHighlightRule::for_kind(K::Subscription),
            bits_superchat: ChatHighlightRule::for_kind(K::BitsOrSuperChat),
            mention: ChatHighlightRule::for_kind(K::MentionOrQuestion),
            show_highlights_on_overlay: true,
        }
    }
}

impl ChatHighlightsConfig {
    pub fn rule(&self, kind: crate::events::ChatHighlightKind) -> &ChatHighlightRule {
        use crate::events::ChatHighlightKind as K;
        match kind {
            K::Donation => &self.donation,
            K::Kicks => &self.kicks,
            K::Subscription => &self.subscription,
            K::BitsOrSuperChat => &self.bits_superchat,
            K::MentionOrQuestion => &self.mention,
        }
    }

    pub fn rule_mut(&mut self, kind: crate::events::ChatHighlightKind) -> &mut ChatHighlightRule {
        use crate::events::ChatHighlightKind as K;
        match kind {
            K::Donation => &mut self.donation,
            K::Kicks => &mut self.kicks,
            K::Subscription => &mut self.subscription,
            K::BitsOrSuperChat => &mut self.bits_superchat,
            K::MentionOrQuestion => &mut self.mention,
        }
    }
}

/// Optional offline local `.png` badge icon overrides (`Settings -> Chat -> Badges`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomBadgeIconsConfig {
    pub broadcaster_png: String,
    pub moderator_png: String,
    pub vip_png: String,
    pub subscriber_png: String,
}

/// Strictly opt-in third-party donation & tip listeners (ALL disabled by default = 0 sockets, 0 threads, 0 KB RAM).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DonationIntegrationsConfig {
    pub streamelements_enabled: bool,
    pub streamelements_jwt: String,
    pub streamlabs_enabled: bool,
    pub streamlabs_socket_token: String,
    pub custom_webhook_enabled: bool,
    pub custom_webhook_port: u16,
}

impl Default for DonationIntegrationsConfig {
    fn default() -> Self {
        Self {
            streamelements_enabled: false,
            streamelements_jwt: String::new(),
            streamlabs_enabled: false,
            streamlabs_socket_token: String::new(),
            custom_webhook_enabled: false,
            custom_webhook_port: 9850,
        }
    }
}

impl DonationIntegrationsConfig {
    pub fn any_enabled(&self) -> bool {
        (self.streamelements_enabled && !self.streamelements_jwt.trim().is_empty())
            || (self.streamlabs_enabled && !self.streamlabs_socket_token.trim().is_empty())
            || self.custom_webhook_enabled
    }
}

/// Default StreamOx Discord Application Client ID for Rich Presence (user-editable).
pub const DEFAULT_STREAMOX_DISCORD_APP_ID: &str = "1348572910456832010";

/// Native Windows Named Pipe Discord Rich Presence + Streamer Mode Hotkey configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordRpcConfig {
    pub enabled: bool,
    pub client_id: String,
    pub stream_url_override: String,
    pub custom_status_text: String,
    pub show_live_thumbnail: bool,
    pub show_elapsed_time: bool,
    pub show_watch_live_button: bool,
    pub show_streamox_github_button: bool,
    pub show_when_off_air: bool,
    pub auto_streamer_mode_hotkey: bool,
    pub streamer_mode_hotkey: String,
}

impl Default for DiscordRpcConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            client_id: DEFAULT_STREAMOX_DISCORD_APP_ID.to_string(),
            stream_url_override: String::new(),
            custom_status_text: String::new(),
            show_live_thumbnail: true,
            show_elapsed_time: true,
            show_watch_live_button: true,
            show_streamox_github_button: true,
            show_when_off_air: true,
            auto_streamer_mode_hotkey: false,
            streamer_mode_hotkey: "Ctrl+Alt+Shift+F12".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    // Account & Platforms
    pub stream_destination: StreamDestination,
    pub twitch_channel: String,
    pub twitch_username: String,
    pub twitch_oauth_token: String,
    pub twitch_client_id: String,
    pub stream_key: String,
    pub ingest_server: IngestServer,
    pub custom_rtmp_url: String,
    pub bandwidth_test: bool,

    // Kick account
    pub kick_channel: String,
    pub kick_chatroom_id: String,
    pub kick_stream_url: String,
    pub kick_stream_key: String,

    // YouTube Live account (v0.9)
    pub youtube_channel_or_video: String,
    pub youtube_rtmp_url: String,
    pub youtube_stream_key: String,
    pub youtube_api_key: String,

    // Multistream destination checkboxes (when stream_destination == Multistream)
    pub multistream_twitch: bool,
    pub multistream_kick: bool,
    pub multistream_youtube: bool,

    // Video & stream
    pub resolution: Resolution,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub encoder: EncoderKind,
    pub video_codec: VideoCodec,
    pub capture_backend: CaptureBackend,
    /// ddagrab output index (monitor).
    pub capture_monitor: u32,
    /// gdigrab window title; empty = full desktop.
    pub capture_window: String,

    // Audio & Pro Mic DSP (v0.10 + v1.4 Real WASAPI Engine)
    pub audio_device: Option<String>,
    pub desktop_audio_device: Option<String>,
    /// Selected Windows WASAPI playback device for low-latency audio monitoring (`None` = Default Playback Device).
    pub monitoring_device_id: Option<String>,
    pub audio_bitrate_kbps: u32,
    pub mic_muted: bool,
    pub mic_monitor_enabled: bool,
    pub mic_ai_noise_cancel: bool,
    pub mic_auto_ducking: bool,
    pub mic_duck_depth_db: f32,
    pub mic_duck_release_ms: u32,
    pub mic_limiter_enabled: bool,

    // Recording, Vertical 9:16 Auto-Clipper & Auto-Reconnect (v0.10)
    pub record_auto_remux_mp4: bool,
    pub vertical_clip_enabled: bool,
    pub auto_reconnect_enabled: bool,

    // Native TTS Engine (v0.10)
    pub tts_enabled: bool,
    pub tts_read_donations: bool,
    pub tts_chat_command_enabled: bool,
    pub tts_voice: String,
    pub tts_speed: i32,
    pub tts_volume: u32,
    pub tts_profanity_filter: bool,

    // Scene Transitions & Pixel Scanlines (v0.10 + UI polish)
    pub scene_transition_kind: SceneTransitionKind,
    pub scene_transition_ms: u32,
    pub pixel_stage_scanlines: bool,

    // v1.0 & v1.1 Home-PC IRL Mode, Anti-Dox Map & Heart Rate Monitor
    pub irl: IrlConfig,
    pub heart_rate: HeartRateConfig,
    pub auto_sync_scene_category: bool,
    pub recent_categories: Vec<String>,

    // v1.2 Performance Sleep Mode, Outbound Compositor & GitHub Auto-Updater
    pub perf_sleep_enabled: bool,
    pub perf_sleep_target: PerformanceSleepTarget,
    /// UI preview FPS cap decoupled from 60 FPS stream/recording output (`15`, `30`, or `60`).
    pub preview_fps: u32,
    /// Automatically pauses preview texture uploads and VU repaints when window is minimized.
    pub auto_pause_minimized: bool,
    /// 1-Click Performance Mode: disables live canvas preview rendering while keeping Stream/Record/Audio/Chat at full speed.
    pub performance_mode: bool,
    /// Caps live stage preview to 960×540 @ 30 FPS while streaming (actual stream stays full 1080p60) + 85 MB RAM watchdog.
    pub ultra_low_ram_mode: bool,
    pub composite_overlays_into_stream: bool,
    pub github_update_repo: String,
    pub check_updates_on_startup: bool,

    // v1.3 Studio Mode, Vertical dB Mixer, Virtual Camera, Profiles & Localization
    pub language: crate::i18n::AppLanguage,
    pub studio_mode_enabled: bool,
    pub mixer_vertical_meters: bool,
    pub virtual_cam_device_name: String,
    pub active_profile: String,
    pub active_collection: String,
    pub scene_collections: Vec<String>,

    // v1.4 Native MCP Server & In-App AI Director (`Ctrl+K`)
    pub mcp_enabled: bool,
    pub mcp_require_pin: bool,
    pub ai_provider: AiProvider,
    pub ai_api_key: String,
    pub ai_model: String,
    pub ai_base_url: String,

    // Overlays & alerts
    pub scene_path: PathBuf,
    pub overlay_animations_enabled: bool,
    pub alert_duration_secs: f32,
    pub alert_previews_on_stage: bool,
    pub alert_sound_path: String,
    pub alert_image_path: String,
    pub alert_volume: f32,

    // Workspace & preview
    pub preview_enabled: bool,
    pub preflight_check_enabled: bool,
    pub startup_mode: WorkspaceMode,
    pub workspace_mode: WorkspaceMode,
    pub chat_dock_visible: bool,
    pub chat_popout_open: bool,
    pub chat_popout_always_on_top: bool,
    pub chat_popout_compact: bool,
    pub chat_show_timestamps: bool,
    pub chat_readability: ChatReadabilityConfig,
    pub chat_highlights: ChatHighlightsConfig,
    pub custom_badge_icons: CustomBadgeIconsConfig,
    pub donation_integrations: DonationIntegrationsConfig,
    pub discord_rpc: DiscordRpcConfig,

    // Mobile Remote & 1-Monitor Ghost HUD (v0.3 + customizable layout)
    pub remote_enabled: bool,
    pub remote_port: u16,
    pub ghost_hud_enabled: bool,
    pub ghost_hud_locked: bool,
    pub ghost_hud_opacity: f32,
    pub ghost_hud_font_size: f32,
    pub ghost_hud_max_lines: usize,
    pub ghost_hud_corner: GhostHudCorner,
    pub ghost_hud_x: f32,
    pub ghost_hud_y: f32,
    pub ghost_hud_width: f32,
    pub ghost_hud_height: f32,
    pub ghost_hud_show_status: bool,
    pub ghost_hud_show_health: bool,
    pub ghost_hud_show_viewers: bool,
    pub ghost_hud_show_chat: bool,
    pub ghost_hud_show_alerts: bool,
    pub ghost_hud_fade_secs: f32,
    pub ghost_hud_layout: GhostHudLayout,
    pub ghost_hud_accent: GhostHudAccent,

    // v0.4 Privacy, Panic Shield, Auto-Game, Audio Mixer & Dynamic Bitrate
    pub privacy_masks_enabled: bool,
    pub panic_shield_enabled: bool,
    pub panic_shield_action: PanicShieldAction,
    pub panic_shield_apps: Vec<String>,
    pub auto_game_switch_enabled: bool,
    pub dynamic_bitrate_enabled: bool,
    pub vod_track_enabled: bool,
    pub audio_mixer_open: bool,

    // v0.7 & v0.8 Theme Engine, Customizable Layout, Native Emotes, Soundboard & Marketplace
    pub theme_preset: AppThemePreset,
    pub custom_theme: CustomThemeConfig,
    pub auto_platform_brand: bool,
    pub overlay_sync_accent: bool,
    pub marketplace_registry_url: String,
    pub layout: WorkspaceLayoutConfig,
    pub emotes_7tv_enabled: bool,
    pub emotes_bttv_enabled: bool,
    pub emotes_ffz_enabled: bool,
    pub soundboard_open: bool,
    pub show_achievement_notifications: bool,

    // Dashboard stream info
    pub stream_title: String,
    pub stream_category: String,
    pub stream_tags: String,
    /// Trailing array-of-tables fields for clean TOML output.
    pub audio_channels: Vec<AudioChannelConfig>,
    pub title_presets: Vec<TitlePreset>,
    pub macros: Vec<StudioMacro>,
    pub profiles: Vec<StreamProfile>,
    pub kick_chatroom_cache: std::collections::HashMap<String, u64>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            stream_destination: StreamDestination::Twitch,
            twitch_channel: String::new(),
            twitch_username: String::new(),
            twitch_oauth_token: String::new(),
            twitch_client_id: String::new(),
            stream_key: String::new(),
            ingest_server: IngestServer::Auto,
            custom_rtmp_url: String::new(),
            bandwidth_test: true,
            kick_channel: String::new(),
            kick_chatroom_id: String::new(),
            kick_stream_url: DEFAULT_KICK_STREAM_URL.to_string(),
            kick_stream_key: String::new(),
            youtube_channel_or_video: String::new(),
            youtube_rtmp_url: DEFAULT_YOUTUBE_RTMP_URL.to_string(),
            youtube_stream_key: String::new(),
            youtube_api_key: String::new(),
            multistream_twitch: true,
            multistream_kick: true,
            multistream_youtube: false,
            resolution: Resolution::P1080,
            fps: 60,
            bitrate_kbps: 6000,
            encoder: EncoderKind::Nvenc,
            video_codec: VideoCodec::H264,
            capture_backend: CaptureBackend::GdiGrab,
            capture_monitor: 0,
            capture_window: String::new(),
            audio_device: None,
            desktop_audio_device: None,
            monitoring_device_id: None,
            audio_bitrate_kbps: 160,
            mic_muted: false,
            mic_monitor_enabled: false,
            mic_ai_noise_cancel: true,
            mic_auto_ducking: false,
            mic_duck_depth_db: -8.0,
            mic_duck_release_ms: 450,
            mic_limiter_enabled: true,
            record_auto_remux_mp4: true,
            vertical_clip_enabled: false,
            auto_reconnect_enabled: true,
            tts_enabled: false,
            tts_read_donations: true,
            tts_chat_command_enabled: false,
            tts_voice: String::new(),
            tts_speed: 0,
            tts_volume: 85,
            tts_profanity_filter: true,
            scene_transition_kind: SceneTransitionKind::SmoothFade,
            scene_transition_ms: 280,
            pixel_stage_scanlines: false,
            irl: IrlConfig::default(),
            heart_rate: HeartRateConfig::default(),
            auto_sync_scene_category: true,
            recent_categories: Vec::new(),
            perf_sleep_enabled: false,
            perf_sleep_target: PerformanceSleepTarget::KeepChatOnly,
            preview_fps: 30,
            auto_pause_minimized: true,
            performance_mode: false,
            ultra_low_ram_mode: true,
            composite_overlays_into_stream: true,
            github_update_repo: "Nufiik07/streamox".into(),
            check_updates_on_startup: true,
            language: crate::i18n::AppLanguage::En,
            studio_mode_enabled: false,
            mixer_vertical_meters: false,
            virtual_cam_device_name: "StreamOx Virtual Camera".into(),
            active_profile: "Default".into(),
            active_collection: "Default".into(),
            scene_collections: vec!["Default".into()],
            mcp_enabled: true,
            mcp_require_pin: false,
            ai_provider: AiProvider::Ollama,
            ai_api_key: String::new(),
            ai_model: "llama3.1".into(),
            ai_base_url: "http://127.0.0.1:11434".into(),
            scene_path: PathBuf::from("scene.json"),
            overlay_animations_enabled: true,
            alert_duration_secs: 5.0,
            alert_previews_on_stage: true,
            alert_sound_path: String::new(),
            alert_image_path: String::new(),
            alert_volume: 0.8,
            preview_enabled: true,
            preflight_check_enabled: true,
            startup_mode: WorkspaceMode::Studio,
            workspace_mode: WorkspaceMode::Studio,
            chat_dock_visible: true,
            chat_popout_open: false,
            chat_popout_always_on_top: false,
            chat_popout_compact: false,
            chat_show_timestamps: true,
            chat_readability: ChatReadabilityConfig::default(),
            chat_highlights: ChatHighlightsConfig::default(),
            custom_badge_icons: CustomBadgeIconsConfig::default(),
            donation_integrations: DonationIntegrationsConfig::default(),
            discord_rpc: DiscordRpcConfig::default(),
            remote_enabled: false,
            remote_port: 8787,
            ghost_hud_enabled: false,
            ghost_hud_locked: false,
            ghost_hud_opacity: 0.72,
            ghost_hud_font_size: 13.0,
            ghost_hud_max_lines: 6,
            ghost_hud_corner: GhostHudCorner::TopLeft,
            ghost_hud_x: 24.0,
            ghost_hud_y: 24.0,
            ghost_hud_width: 340.0,
            ghost_hud_height: 280.0,
            ghost_hud_show_status: true,
            ghost_hud_show_health: true,
            ghost_hud_show_viewers: true,
            ghost_hud_show_chat: true,
            ghost_hud_show_alerts: true,
            ghost_hud_fade_secs: 0.0,
            ghost_hud_layout: GhostHudLayout::CompactStack,
            ghost_hud_accent: GhostHudAccent::Cobalt,
            privacy_masks_enabled: true,
            panic_shield_enabled: false,
            panic_shield_action: PanicShieldAction::FullBlur,
            panic_shield_apps: default_panic_shield_apps(),
            auto_game_switch_enabled: false,
            dynamic_bitrate_enabled: true,
            vod_track_enabled: true,
            audio_mixer_open: false,
            theme_preset: AppThemePreset::Old,
            custom_theme: CustomThemeConfig::default(),
            auto_platform_brand: true,
            overlay_sync_accent: true,
            marketplace_registry_url: "https://streamox.dev/registry/marketplace.json".into(),
            layout: WorkspaceLayoutConfig::default(),
            emotes_7tv_enabled: true,
            emotes_bttv_enabled: true,
            emotes_ffz_enabled: true,
            soundboard_open: false,
            show_achievement_notifications: true,
            stream_title: String::new(),
            stream_category: String::new(),
            stream_tags: String::new(),
            audio_channels: default_audio_channels(),
            title_presets: default_title_presets(),
            macros: default_macros(),
            profiles: default_profiles(),
            kick_chatroom_cache: std::collections::HashMap::new(),
        }
    }
}

impl AppConfig {
    /// Load config from `path` (or `%APPDATA%\StreamOx\config.toml` fallback if `path` doesn't exist yet);
    /// on fresh first launch, auto-detects OS language cleanly.
    pub fn load_or_default(path: &Path) -> Self {
        let raw = std::fs::read_to_string(path).ok().or_else(|| {
            let fb = appdata_data_dir().join(
                path.file_name().unwrap_or_else(|| std::ffi::OsStr::new("config.toml")),
            );
            if fb != path {
                std::fs::read_to_string(fb).ok()
            } else {
                None
            }
        });
        match raw {
            Some(s) => {
                let mut cfg: Self = toml::from_str(&s).unwrap_or_default();
                if cfg.audio_channels.is_empty() || is_legacy_default_audio_channels(&cfg.audio_channels) {
                    cfg.audio_channels = default_audio_channels();
                }
                cfg
            }
            None => Self {
                language: crate::i18n::detect_os_language(),
                ..Self::default()
            },
        }
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        self.save_resilient(path).map(|_| ())
    }

    /// Saves config with 3-retry direct-write fallback and automatic `%APPDATA%\StreamOx\` fallback
    /// if the target directory denies write access (`os error 5`), returning the actual saved path.
    pub fn save_resilient(&self, path: &Path) -> anyhow::Result<PathBuf> {
        let s = toml::to_string_pretty(self)?;
        write_string_resilient(path, &s)
    }

    /// Ingest base URL without the stream key.
    pub fn ingest_base(&self) -> String {
        match self.ingest_server.base_url() {
            Some(u) => u.to_string(),
            None => {
                let c = self.custom_rtmp_url.trim().trim_end_matches('/');
                if c.is_empty() {
                    IngestServer::Auto.base_url().unwrap_or_default().to_string()
                } else {
                    c.to_string()
                }
            }
        }
    }

    pub fn rtmp_url(&self) -> String {
        let base = self.ingest_base();
        let key = self.stream_key.trim().trim_start_matches('/');
        let mut url = format!("{}/{}", base.trim_end_matches('/'), key);
        if self.bandwidth_test {
            url.push_str("?bandwidthtest=true");
        }
        url
    }

    pub fn redacted_rtmp_url(&self) -> String {
        let mut url = format!("{}/********", self.ingest_base());
        if self.bandwidth_test {
            url.push_str("?bandwidthtest=true");
        }
        url
    }

    pub fn kick_ingest_base(&self) -> String {
        let raw = self.kick_stream_url.trim().trim_end_matches('/');
        if raw.is_empty() {
            DEFAULT_KICK_STREAM_URL.trim_end_matches('/').to_string()
        } else {
            raw.to_string()
        }
    }

    pub fn kick_rtmp_url(&self) -> String {
        let key = self.kick_stream_key.trim().trim_start_matches('/');
        format!("{}/{}", self.kick_ingest_base().trim_end_matches('/'), key)
    }

    pub fn redacted_kick_rtmp_url(&self) -> String {
        format!("{}/********", self.kick_ingest_base())
    }

    pub fn youtube_ingest_base(&self) -> String {
        let raw = self.youtube_rtmp_url.trim().trim_end_matches('/');
        if raw.is_empty() {
            DEFAULT_YOUTUBE_RTMP_URL.trim_end_matches('/').to_string()
        } else {
            raw.to_string()
        }
    }

    pub fn youtube_rtmp_full_url(&self) -> String {
        let key = self.youtube_stream_key.trim().trim_start_matches('/');
        format!(
            "{}/{}",
            self.youtube_ingest_base().trim_end_matches('/'),
            key
        )
    }

    pub fn redacted_youtube_rtmp_url(&self) -> String {
        format!("{}/********", self.youtube_ingest_base())
    }

    pub fn streams_to_twitch(&self) -> bool {
        match self.stream_destination {
            StreamDestination::Twitch => true,
            StreamDestination::Multistream => self.multistream_twitch,
            _ => false,
        }
    }

    pub fn streams_to_kick(&self) -> bool {
        match self.stream_destination {
            StreamDestination::Kick => true,
            StreamDestination::Multistream => self.multistream_kick,
            _ => false,
        }
    }

    pub fn streams_to_youtube(&self) -> bool {
        match self.stream_destination {
            StreamDestination::YouTube => true,
            StreamDestination::Multistream => self.multistream_youtube,
            _ => false,
        }
    }

    /// Returns ordered `(platform_name, full_rtmp_url)` for all currently active stream targets.
    pub fn active_rtmp_targets(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if self.streams_to_twitch() {
            out.push(("Twitch", self.rtmp_url()));
        }
        if self.streams_to_kick() {
            out.push(("Kick", self.kick_rtmp_url()));
        }
        if self.streams_to_youtube() {
            out.push(("YouTube", self.youtube_rtmp_full_url()));
        }
        out
    }

    pub fn active_destination_label(&self) -> String {
        match self.stream_destination {
            StreamDestination::Twitch => "Twitch".into(),
            StreamDestination::Kick => "Kick".into(),
            StreamDestination::YouTube => "YouTube".into(),
            StreamDestination::Multistream => {
                let mut names = Vec::new();
                if self.multistream_twitch {
                    names.push("Twitch");
                }
                if self.multistream_kick {
                    names.push("Kick");
                }
                if self.multistream_youtube {
                    names.push("YouTube");
                }
                if names.is_empty() {
                    "Multistream (none)".into()
                } else {
                    names.join(" + ")
                }
            }
        }
    }

    pub fn redacted_destination_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.streams_to_twitch() {
            parts.push(self.redacted_rtmp_url());
        }
        if self.streams_to_kick() {
            parts.push(self.redacted_kick_rtmp_url());
        }
        if self.streams_to_youtube() {
            parts.push(self.redacted_youtube_rtmp_url());
        }
        parts.join(" + ")
    }

    /// Validates that required stream keys exist for the selected destination.
    pub fn validate_stream_keys(&self) -> Result<(), String> {
        let mut active = 0usize;
        let mut missing = Vec::new();
        if self.streams_to_twitch() {
            active += 1;
            if self.stream_key.trim().is_empty() {
                missing.push("Twitch");
            }
        }
        if self.streams_to_kick() {
            active += 1;
            if self.kick_stream_key.trim().is_empty() {
                missing.push("Kick");
            }
        }
        if self.streams_to_youtube() {
            active += 1;
            if self.youtube_stream_key.trim().is_empty() {
                missing.push("YouTube");
            }
        }
        if active == 0 {
            return Err("Select at least one platform in Settings -> Account & Platforms.".into());
        }
        if !missing.is_empty() {
            return Err(format!(
                "Missing stream key(s) for: {}. Open Settings -> Account & Platforms.",
                missing.join(", ")
            ));
        }
        Ok(())
    }

    pub fn has_kick_channel(&self) -> bool {
        !self.kick_channel.trim().is_empty() || !self.kick_chatroom_id.trim().is_empty()
    }

    pub fn has_twitch_channel(&self) -> bool {
        !self.twitch_channel.trim().is_empty()
    }

    pub fn has_youtube_chat(&self) -> bool {
        !self.youtube_channel_or_video.trim().is_empty() && !self.youtube_api_key.trim().is_empty()
    }

    pub fn has_multiple_chat_platforms(&self) -> bool {
        let count = usize::from(self.has_twitch_channel())
            + usize::from(self.has_kick_channel())
            + usize::from(self.has_youtube_chat());
        count >= 2
    }

    pub fn brand_identity(&self) -> BrandIdentity {
        BrandIdentity::resolve(
            self.theme_preset,
            self.stream_destination,
            self.auto_platform_brand,
        )
    }

    pub fn effective_studio_layout(&self) -> StudioLayoutKind {
        match self.theme_preset {
            AppThemePreset::Modern => StudioLayoutKind::Modern,
            AppThemePreset::Old => StudioLayoutKind::ClassicBottomDock,
            AppThemePreset::Pixel => StudioLayoutKind::PixelArcade,
            AppThemePreset::Kick => StudioLayoutKind::KickPlayerBar,
            AppThemePreset::Twitch => StudioLayoutKind::TwitchStreamManager,
            AppThemePreset::YouTube => StudioLayoutKind::YouTubeStudio,
            AppThemePreset::Custom => self.custom_theme.base_layout,
        }
    }

    pub fn has_twitch_auth(&self) -> bool {
        !self.twitch_oauth_token.trim().is_empty() && !self.twitch_username.trim().is_empty()
    }

    /// Helix API calls need a Client ID + OAuth token + channel.
    pub fn has_helix_credentials(&self) -> bool {
        !self.twitch_client_id.trim().is_empty()
            && !self.twitch_oauth_token.trim().is_empty()
            && !self.twitch_channel.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip() {
        let c = AppConfig {
            twitch_channel: "foo".into(),
            encoder: EncoderKind::Amf,
            resolution: Resolution::P936,
            audio_device: Some("Mic".into()),
            workspace_mode: WorkspaceMode::Dashboard,
            startup_mode: WorkspaceMode::ChatOnly,
            ingest_server: IngestServer::Prague,
            chat_popout_open: true,
            chat_dock_visible: false,
            alert_duration_secs: 7.5,
            stream_title: "Hello".into(),
            ..Default::default()
        };
        let s = toml::to_string_pretty(&c).unwrap();
        let back: AppConfig = toml::from_str(&s).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let c: AppConfig = toml::from_str("twitch_channel = \"x\"").unwrap();
        assert_eq!(c.fps, 60);
        assert!(c.bandwidth_test);
        assert_eq!(c.workspace_mode, WorkspaceMode::Studio);
        assert_eq!(c.audio_bitrate_kbps, 160);
        assert_eq!(c.title_presets.len(), 3);
        assert!(c.chat_dock_visible && c.chat_show_timestamps && !c.chat_popout_open);
    }

    #[test]
    fn rtmp_url_variants() {
        let mut c = AppConfig {
            stream_key: "live_abc".into(),
            ..Default::default()
        };
        assert_eq!(c.rtmp_url(), "rtmp://live.twitch.tv/app/live_abc?bandwidthtest=true");
        c.bandwidth_test = false;
        assert_eq!(c.rtmp_url(), "rtmp://live.twitch.tv/app/live_abc");
        assert!(!c.redacted_rtmp_url().contains("live_abc"));

        c.ingest_server = IngestServer::Frankfurt;
        assert!(c.rtmp_url().starts_with("rtmp://fra06.contribute.live-video.net/app/"));

        c.ingest_server = IngestServer::Custom;
        c.custom_rtmp_url = "rtmp://my.server/live/".into();
        assert_eq!(c.rtmp_url(), "rtmp://my.server/live/live_abc");
        c.custom_rtmp_url.clear();
        assert_eq!(c.rtmp_url(), "rtmp://live.twitch.tv/app/live_abc");
    }

    #[test]
    fn helix_credentials() {
        let mut c = AppConfig::default();
        assert!(!c.has_helix_credentials());
        c.twitch_client_id = "cid".into();
        c.twitch_oauth_token = "oauth:x".into();
        c.twitch_channel = "chan".into();
        assert!(c.has_helix_credentials());
    }

    #[test]
    fn all_six_themes_and_custom_theme_toml_roundtrip() {
        for preset in AppThemePreset::all() {
            let c = AppConfig {
                theme_preset: preset,
                custom_theme: CustomThemeConfig {
                    bg_base: "#0D0E1B".into(),
                    bg_panel: "#141629".into(),
                    accent: "#38BDF8".into(),
                    text_primary: "#F0F4FF".into(),
                    corner_radius: 0,
                    border_thickness: 2.0,
                    density: UiDensity::Compact,
                    base_layout: StudioLayoutKind::PixelArcade,
                    ..Default::default()
                },
                ..Default::default()
            };
            let s = toml::to_string_pretty(&c).unwrap();
            let back: AppConfig = toml::from_str(&s).unwrap();
            assert_eq!(back.theme_preset, preset);
            assert_eq!(back.custom_theme, c.custom_theme);
        }
    }

    #[test]
    fn workspace_layout_presets_and_roundtrip() {
        for preset in LayoutPreset::all() {
            let mut c = AppConfig {
                layout: WorkspaceLayoutConfig::from_preset(preset),
                ..Default::default()
            };
            c.layout.chat_width = 385.0;
            c.layout.sidebar_width = 272.0;
            let s = toml::to_string_pretty(&c).unwrap();
            let back: AppConfig = toml::from_str(&s).unwrap();
            assert_eq!(back.layout, c.layout);
        }
    }

    #[test]
    fn dynamic_platform_branding_resolution() {
        let kick = BrandIdentity::resolve(AppThemePreset::Kick, StreamDestination::Twitch, true);
        assert_eq!(kick.full_name, "KickOx");
        assert_eq!(kick.window_title, "KickOx v1.5.0-beta");

        let twitch = BrandIdentity::resolve(AppThemePreset::Twitch, StreamDestination::Kick, true);
        assert_eq!(twitch.full_name, "TwitchOx");
        assert_eq!(twitch.window_title, "TwitchOx v1.5.0-beta");

        let yt = BrandIdentity::resolve(AppThemePreset::YouTube, StreamDestination::Twitch, true);
        assert_eq!(yt.full_name, "YouTubeOx");
        assert_eq!(yt.window_title, "YouTubeOx v1.5.0-beta");

        let auto_kick = BrandIdentity::resolve(AppThemePreset::Modern, StreamDestination::Kick, true);
        assert_eq!(auto_kick.full_name, "KickOx");

        let auto_yt = BrandIdentity::resolve(AppThemePreset::Modern, StreamDestination::YouTube, true);
        assert_eq!(auto_yt.full_name, "YouTubeOx");

        let disabled_auto = BrandIdentity::resolve(AppThemePreset::Modern, StreamDestination::Kick, false);
        assert_eq!(disabled_auto.full_name, "StreamOx");

        let modern = BrandIdentity::resolve(AppThemePreset::Modern, StreamDestination::Twitch, true);
        assert_eq!(modern.full_name, "StreamOx");
    }

    #[test]
    fn macros_and_irl_config_toml_roundtrip() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.macros.len(), 2);
        assert_eq!(cfg.macros[0].name, "BRB Break");
        assert!(!cfg.pixel_stage_scanlines);
        assert!(cfg.auto_reconnect_enabled);
        let raw = toml::to_string_pretty(&cfg).unwrap();
        let back: AppConfig = toml::from_str(&raw).unwrap();
        assert_eq!(back.macros, cfg.macros);
        assert_eq!(back.irl, cfg.irl);
    }

    #[test]
    fn legacy_both_destination_deserializes_as_multistream() {
        let c: AppConfig = toml::from_str("stream_destination = \"both\"").unwrap();
        assert_eq!(c.stream_destination, StreamDestination::Multistream);
        assert!(c.streams_to_twitch());
        assert!(c.streams_to_kick());
        assert!(!c.streams_to_youtube());
    }

    #[test]
    fn home_privacy_zone_haversine_hides_inside_radius_and_allows_outside() {
        let irl = IrlConfig {
            map_home_enabled: true,
            map_home_lat: 48.1486,
            map_home_lon: 17.1077,
            map_home_radius_m: 1500.0,
            ..Default::default()
        };
        // Exact home center -> 0m -> hidden!
        assert!(haversine_distance_meters(48.1486, 17.1077, 48.1486, 17.1077) < 1.0);
        assert!(is_inside_home_zone(48.1486, 17.1077, &irl));

        // ~600m north -> still inside 1500m Home Privacy Zone -> hidden!
        let d_near = haversine_distance_meters(48.1486, 17.1077, 48.1540, 17.1077);
        assert!(d_near > 500.0 && d_near < 700.0, "expected ~600m, got {d_near}");
        assert!(is_inside_home_zone(48.1540, 17.1077, &irl));

        // ~3.5km away -> outside 1500m radius -> safe to display on map!
        let d_far = haversine_distance_meters(48.1486, 17.1077, 48.1800, 17.1077);
        assert!(d_far > 3000.0 && d_far < 4000.0, "expected ~3500m, got {d_far}");
        assert!(!is_inside_home_zone(48.1800, 17.1077, &irl));

        // Disabled home zone allows all coordinates
        let mut off = irl.clone();
        off.map_home_enabled = false;
        assert!(!is_inside_home_zone(48.1486, 17.1077, &off));
    }

    #[test]
    fn searchable_category_picker_filters_by_tab_and_query() {
        let recent = vec!["My Custom RPG".to_string()];
        let games = filter_categories(CategoryGroupTab::TopGames, "val", &recent);
        assert_eq!(games, vec!["VALORANT".to_string()]);

        let irl = filter_categories(CategoryGroupTab::IrlLifestyle, "sleep", &recent);
        assert_eq!(irl, vec!["I'm Only Sleeping".to_string()]);

        let rec = filter_categories(CategoryGroupTab::Recent, "", &recent);
        assert_eq!(rec, vec!["My Custom RPG".to_string()]);
    }

    #[test]
    fn global_panic_snapshot_mutes_all_and_restores_cleanly() {
        let mut cfg = AppConfig {
            mic_muted: false,
            privacy_masks_enabled: false,
            ..Default::default()
        };
        cfg.irl.map_hidden = false;
        let orig_channels = cfg.audio_channels.clone();

        let snap = PanicRestoreSnapshot::capture(&cfg, "scene-gaming", true);
        PanicRestoreSnapshot::apply_panic(&mut cfg);
        assert!(cfg.mic_muted);
        assert!(cfg.irl.map_hidden);
        assert!(cfg.privacy_masks_enabled);
        assert!(cfg.audio_channels.iter().all(|c| c.muted));

        snap.restore(&mut cfg);
        assert!(!cfg.mic_muted);
        assert!(!cfg.irl.map_hidden);
        assert!(!cfg.privacy_masks_enabled);
        assert_eq!(cfg.audio_channels, orig_channels);
        assert_eq!(snap.prev_scene_id, "scene-gaming");
        assert!(snap.prev_youtube_playing);
    }

    #[test]
    fn portable_mode_resolution_and_semver_updater() {
        let tmp = std::env::temp_dir().join("streamox_portable_unit_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let fallback = PathBuf::from("fallback_dir");

        // Without portable.txt -> uses fallback CWD
        let (dir1, port1) = resolve_data_dir_with_exe(Some(&tmp), &fallback);
        assert!(!port1);
        assert_eq!(dir1, fallback);

        // With portable.txt -> self-contained inside exe directory!
        std::fs::write(tmp.join("portable.txt"), "portable").unwrap();
        let (dir2, port2) = resolve_data_dir_with_exe(Some(&tmp), &fallback);
        assert!(port2);
        assert_eq!(dir2, tmp);
        let _ = std::fs::remove_dir_all(&tmp);

        assert!(is_newer_version("1.2.0", "v1.3.0"));
        assert!(is_newer_version("1.2.0", "1.2.1"));
        assert!(!is_newer_version("1.2.0", "v1.2.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
        // Prerelease beta comparison
        assert!(is_newer_version("1.5.0-beta.1", "v1.5.0-beta.2"));
        assert!(is_newer_version("1.5.0-beta.1", "v1.5.0"));
        assert!(!is_newer_version("1.5.0", "v1.5.0-beta.9"));
        assert!(!is_newer_version("1.5.0-beta.2", "v1.5.0-beta.2"));
    }

    #[test]
    fn classic_obs_is_default_and_video_presets_8k_to_sd_are_even() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.theme_preset, AppThemePreset::Old);
        assert!(cfg.check_updates_on_startup);
        assert_eq!(cfg.resolution, Resolution::P1080);
        assert_eq!(cfg.video_codec, VideoCodec::H264);

        assert_eq!(Resolution::all().len(), 8);
        for res in Resolution::all() {
            let (w, h) = res.dimensions();
            assert_eq!(w % 2, 0, "{res:?} width must be even");
            assert_eq!(h % 2, 0, "{res:?} height must be even");
            let rec_stream = res.recommended_bitrate_kbps(60, false);
            let rec_record = res.recommended_bitrate_kbps(60, true);
            assert!((800..=80_000).contains(&rec_stream));
            assert!((800..=80_000).contains(&rec_record));
        }
        assert!(Resolution::P4320.is_ultra_hd());
        assert!(Resolution::P2160.is_ultra_hd());
        assert!(!Resolution::P1080.is_ultra_hd());

        assert_eq!(VideoCodec::H264.ffmpeg_codec_for(EncoderKind::Nvenc), "h264_nvenc");
        assert_eq!(VideoCodec::Hevc.ffmpeg_codec_for(EncoderKind::Nvenc), "hevc_nvenc");
        assert_eq!(VideoCodec::Av1.ffmpeg_codec_for(EncoderKind::Nvenc), "av1_nvenc");
        assert_eq!(VideoCodec::Hevc.ffmpeg_codec_for(EncoderKind::X264), "libx265");
        assert_eq!(VideoCodec::Av1.ffmpeg_codec_for(EncoderKind::X264), "libsvtav1");
    }

    #[test]
    fn custom_soxtheme_json_roundtrip_and_preset_reset() {
        let mut theme = CustomThemeConfig::from_preset(AppThemePreset::Old);
        assert_eq!(theme.bg_base, "#121418");
        assert_eq!(theme.accent, "#2A52BE");

        theme.name = "Midnight Emerald".into();
        theme.accent = "#10B981".into();
        theme.bg_bar = "#10161D".into();
        theme.text_muted = "#8492A6".into();
        theme.border_color = "#1F2937".into();
        theme.corner_radius = 8;
        theme.font_scale = 1.15;
        theme.border_contrast = BorderContrast::Crisp;

        let json = theme.to_soxtheme_json().expect("export .soxtheme");
        assert!(json.contains("streamox_theme_v1"));
        let imported = CustomThemeConfig::from_soxtheme_json(&json).expect("import .soxtheme");
        assert_eq!(imported, theme);

        // Reset to preset default restores exact preset colors cleanly
        let reset = CustomThemeConfig::from_preset(AppThemePreset::Kick);
        assert_eq!(reset.accent, "#53FC18");
        assert_eq!(reset.font_scale, 1.0);
        assert_eq!(reset.border_contrast, BorderContrast::Subtle);
    }

    #[test]
    fn heart_rate_bpm_alert_threshold_trigger() {
        let cfg = HeartRateConfig {
            high_bpm_alert_threshold: 130,
            ..Default::default()
        };
        assert!(!cfg.should_trigger_alert(88));
        assert!(!cfg.should_trigger_alert(129));
        assert!(cfg.should_trigger_alert(130));
        assert!(cfg.should_trigger_alert(165));
        assert!(!cfg.should_trigger_alert(255)); // noise rejected

        let disabled = HeartRateConfig {
            high_bpm_alert_threshold: 0,
            ..Default::default()
        };
        assert!(!disabled.should_trigger_alert(150));
    }

    #[test]
    fn audio_monitor_mode_serde_backward_compat_defaults_to_off() {
        // Legacy TOML missing both `monitor_mode` and `monitoring_device_id` must deserialize cleanly
        let legacy_toml = r#"
            [[audio_channels]]
            id = "mic"
            label = "Mic/Aux"
            exe_name = ""
            gain_pct = 100.0
            muted = false
            vod_track = true
        "#;
        let cfg: AppConfig = toml::from_str(legacy_toml).expect("parse legacy audio config");
        assert!(cfg.monitoring_device_id.is_none());
        assert_eq!(cfg.audio_channels.len(), 1);
        assert_eq!(cfg.audio_channels[0].monitor_mode, AudioMonitorMode::Off);
        assert_eq!(AudioMonitorMode::Off.toggle_quick(), AudioMonitorMode::MonitorAndOutput);
        assert_eq!(AudioMonitorMode::MonitorAndOutput.toggle_quick(), AudioMonitorMode::Off);
        assert_eq!(AudioMonitorMode::MonitorOnly.toggle_quick(), AudioMonitorMode::Off);
    }

    #[test]
    fn highlight_pulse_decay_and_config_serde_backward_compat() {
        use crate::events::{match_kick_sub_badge, ChatHighlightKind, KickSubBadgeTier};

        // 1. Kick subscriber_badges tier matching picks highest months <= count, None on empty
        let tiers = vec![
            KickSubBadgeTier { months: 1, image_url: "https://cdn.kick.com/1m.png".into() },
            KickSubBadgeTier { months: 6, image_url: "https://cdn.kick.com/6m.png".into() },
            KickSubBadgeTier { months: 12, image_url: "https://cdn.kick.com/12m.png".into() },
        ];
        assert!(match_kick_sub_badge(&[], 12).is_none());
        assert!(match_kick_sub_badge(&tiers, 0).is_none());
        assert_eq!(match_kick_sub_badge(&tiers, 1).unwrap().months, 1);
        assert_eq!(match_kick_sub_badge(&tiers, 8).unwrap().months, 6);
        assert_eq!(match_kick_sub_badge(&tiers, 24).unwrap().months, 12);

        // 2. Highlight pulse timer decays smoothly and settles to None after duration_secs
        let rule = ChatHighlightRule::for_kind(ChatHighlightKind::Donation);
        assert_eq!(rule.color_hex, "#FFB800");
        assert!(rule.pulse_intensity(0.5).is_some());
        assert!(rule.pulse_intensity(4.9).is_some());
        assert!(rule.pulse_intensity(5.0).is_none());
        assert!(rule.pulse_intensity(12.0).is_none());

        // 3. Legacy TOML without chat_highlights / custom_badge_icons deserializes with full defaults
        let cfg: AppConfig = toml::from_str("fps = 60\n").expect("legacy parse");
        assert!(cfg.chat_highlights.donation.enabled);
        assert_eq!(cfg.chat_highlights.kicks.color_hex, "#53FC18");
        assert_eq!(cfg.chat_highlights.subscription.color_hex, "#9146FF");
        assert!(cfg.chat_highlights.show_highlights_on_overlay);
        assert!(cfg.custom_badge_icons.moderator_png.is_empty());
    }
}
