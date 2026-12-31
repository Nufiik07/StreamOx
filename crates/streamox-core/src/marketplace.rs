//! Free Overlay Marketplace & Community Designers schema (`marketplace.json` web-ready registry).
//! Ships with a 100% offline built-in starter catalog and seamlessly accepts future web JSON registries.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PackCategory {
    #[default]
    All,
    GamingFps,
    JustChatting,
    Kick,
    Twitch,
    YouTube,
    PixelRetro,
    Minimal,
}

impl PackCategory {
    pub fn label(self) -> &'static str {
        match self {
            PackCategory::All => "All",
            PackCategory::GamingFps => "Gaming / FPS",
            PackCategory::JustChatting => "Just Chatting",
            PackCategory::Kick => "Kick",
            PackCategory::Twitch => "Twitch",
            PackCategory::YouTube => "YouTube",
            PackCategory::PixelRetro => "Pixel / Retro",
            PackCategory::Minimal => "Minimal",
        }
    }

    pub fn all_filters() -> [PackCategory; 8] {
        [
            PackCategory::All,
            PackCategory::GamingFps,
            PackCategory::JustChatting,
            PackCategory::Kick,
            PackCategory::Twitch,
            PackCategory::YouTube,
            PackCategory::PixelRetro,
            PackCategory::Minimal,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplacePack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub category: PackCategory,
    pub tags: Vec<String>,
    /// OverlayTheme slug (e.g. `"esports_sharp"`, `"kick_neon"`, `"twitch_vapor"`, `"pixel_8bit"`, `"frost_matte"`, `"stealth_no_box"`).
    pub overlay_theme: String,
    /// Preview palette hexes: `[bg_hex, card_hex, accent_hex, secondary_hex]`.
    pub preview_colors: [String; 4],
    pub scene_count: usize,
    pub widget_summary: String,
    pub free: bool,
    /// Optional remote `.soxpack` download URL for future web registry entries.
    #[serde(default)]
    pub download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityDesigner {
    pub id: String,
    pub name: String,
    pub handle: String,
    pub monogram: String,
    pub bio: String,
    pub specialties: Vec<String>,
    pub palette_hexes: [String; 3],
    pub free_packs_published: u32,
    pub featured_style: String,
    pub web_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceRegistry {
    pub schema_version: u32,
    pub registry_name: String,
    pub packs: Vec<MarketplacePack>,
    pub designers: Vec<CommunityDesigner>,
}

impl Default for MarketplaceRegistry {
    fn default() -> Self {
        Self::builtin_catalog()
    }
}

impl MarketplaceRegistry {
    /// Parses a remote/local `marketplace.json`, falling back cleanly to the built-in catalog on error.
    pub fn from_json_or_builtin(raw: &str) -> Self {
        serde_json::from_str::<MarketplaceRegistry>(raw)
            .ok()
            .filter(|r| !r.packs.is_empty())
            .unwrap_or_else(Self::builtin_catalog)
    }

    pub fn builtin_catalog() -> Self {
        Self {
            schema_version: 1,
            registry_name: "StreamOx Official Free Registry (Offline Built-in)".into(),
            packs: vec![
                MarketplacePack {
                    id: "pack-broadcast-pro".into(),
                    name: "StreamOx Pro Broadcast Starter".into(),
                    author: "StreamOx Studio".into(),
                    description: "Complete 4-scene broadcast package: Starting Soon (live 05:00 countdown + socials), Be Right Back, Stream Ending, and Gameplay + Webcam Frame with 1-click Pack Color Sync.".into(),
                    category: PackCategory::GamingFps,
                    tags: vec!["4 Scenes".into(), "Countdown".into(), "Color Sync".into()],
                    overlay_theme: "esports_sharp".into(),
                    preview_colors: ["#0A0D14".into(), "#141824".into(), "#2A52BE".into(), "#60A5FA".into()],
                    scene_count: 4,
                    widget_summary: "Starting Soon + BRB + Stream Ending + Gameplay+Cam · Timer, Chat, Goal, Alerts".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-valorant-tac".into(),
                    name: "Valorant Tactical HUD".into(),
                    author: "@kestrel_ui".into(),
                    description: "Sharp esports framing with built-in Valorant Minimap Privacy Mask, compact live telemetry badge, chat & alerts.".into(),
                    category: PackCategory::GamingFps,
                    tags: vec!["FPS".into(), "Valorant".into(), "Privacy Mask".into()],
                    overlay_theme: "esports_sharp".into(),
                    preview_colors: ["#080A10".into(), "#101522".into(), "#2563EB".into(), "#EF4444".into()],
                    scene_count: 2,
                    widget_summary: "Gaming HUD + BRB · Chat, Alert, Minimap Mask, Badge".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-kick-neon".into(),
                    name: "Kick Neon Minimal".into(),
                    author: "@neonforge".into(),
                    description: "High-contrast pitch black broadcast pack tuned for KickOx with punchy #53FC18 neon bars & clean chat.".into(),
                    category: PackCategory::Kick,
                    tags: vec!["Kick".into(), "Neon".into(), "1080p60".into()],
                    overlay_theme: "kick_neon".into(),
                    preview_colors: ["#07080A".into(), "#14171A".into(), "#53FC18".into(), "#22C55E".into()],
                    scene_count: 2,
                    widget_summary: "Kick Live + Starting Soon · Chat, Goal, Alert, Badge".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-twitch-vapor".into(),
                    name: "Twitch Purple Stream Pack".into(),
                    author: "@violetwave".into(),
                    description: "Signature Twitch charcoal & #9146FF vapor glow cards with sub goal bar, alerts, and clean chat overlay.".into(),
                    category: PackCategory::Twitch,
                    tags: vec!["Twitch".into(), "Vapor".into(), "Alerts".into()],
                    overlay_theme: "twitch_vapor".into(),
                    preview_colors: ["#0E0E10".into(), "#18181B".into(), "#9146FF".into(), "#C084FC".into()],
                    scene_count: 2,
                    widget_summary: "Main Stream + Just Chatting · Chat, Sub Goal, Alert".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-pixel-arcade".into(),
                    name: "8-Bit Pixel Arcade".into(),
                    author: "@bitcraft_studio".into(),
                    description: "Authentic 0px retro arcade frames, stepped pixel progress blocks, crisp cyan & amber highlights for retro & indie streams.".into(),
                    category: PackCategory::PixelRetro,
                    tags: vec!["Pixel".into(), "8-Bit".into(), "Retro".into()],
                    overlay_theme: "pixel_8bit".into(),
                    preview_colors: ["#0D0F1A".into(), "#141829".into(), "#38BDF8".into(), "#FBBF24".into()],
                    scene_count: 2,
                    widget_summary: "Arcade Play + Intermission · Pixel Chat, Goal, Alert, Title".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-cozy-glass".into(),
                    name: "Cozy Just Chatting Glass".into(),
                    author: "@luma_overlays".into(),
                    description: "Airy smoked-glass cards with bright hairline borders, oversized readable chat column, and subtle goal bar.".into(),
                    category: PackCategory::JustChatting,
                    tags: vec!["Just Chatting".into(), "Glass".into(), "Cozy".into()],
                    overlay_theme: "frost_matte".into(),
                    preview_colors: ["#0E131B".into(), "#1B2332".into(), "#60A5FA".into(), "#E2E8F0".into()],
                    scene_count: 2,
                    widget_summary: "Just Chatting + BRB · Large Chat, Header, Goal, Alert".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-stealth-fps".into(),
                    name: "Stealth FPS Zero-Clutter".into(),
                    author: "@cleanframe".into(),
                    description: "Transparent floating chat & crisp shadowed telemetry with zero background boxes so 100% of your gameplay shines.".into(),
                    category: PackCategory::Minimal,
                    tags: vec!["Minimal".into(), "No-Box".into(), "Competitive".into()],
                    overlay_theme: "stealth_no_box".into(),
                    preview_colors: ["#050608".into(), "#0B0E14".into(), "#3B82F6".into(), "#94A3B8".into()],
                    scene_count: 1,
                    widget_summary: "Stealth Gameplay · Floating Chat, Live Timer, Alert".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-youtube-red".into(),
                    name: "YouTube Red Studio".into(),
                    author: "@crimson_broadcast".into(),
                    description: "Broadcast-grade YouTube Live pack with #FF0033 animated crimson sweep, Super Chat alerts, countdown & streak counter.".into(),
                    category: PackCategory::YouTube,
                    tags: vec!["YouTube".into(), "Crimson".into(), "Super Chat".into()],
                    overlay_theme: "youtube_crimson".into(),
                    preview_colors: ["#0F0F0F".into(), "#181818".into(), "#FF0033".into(), "#FF6B81".into()],
                    scene_count: 2,
                    widget_summary: "YouTube Live + Starting Countdown · Chat, Alert, Timer, Streak".into(),
                    free: true,
                    download_url: String::new(),
                },
                MarketplacePack {
                    id: "pack-pixel-pet".into(),
                    name: "Retro Pixel Pet Pack".into(),
                    author: "@bitcraft_studio".into(),
                    description: "Interactive 8-bit Mini Ox stream pet that walks, naps & celebrates alerts alongside pixel chat and death/streak counter.".into(),
                    category: PackCategory::PixelRetro,
                    tags: vec!["Pixel".into(), "Stream Pet".into(), "Interactive".into()],
                    overlay_theme: "pixel_8bit".into(),
                    preview_colors: ["#0D0F1A".into(), "#141829".into(), "#38BDF8".into(), "#4ADE80".into()],
                    scene_count: 2,
                    widget_summary: "Pet Arcade + Subathon · Pixel Pet, Chat, Counter, Timer".into(),
                    free: true,
                    download_url: String::new(),
                },
            ],
            designers: vec![
                CommunityDesigner {
                    id: "des-kestrel".into(),
                    name: "Kestrel UI".into(),
                    handle: "@kestrel_ui".into(),
                    monogram: "KU".into(),
                    bio: "Competitive FPS HUD specialist crafting zero-clutter tactical overlays and clean radar masks for Valorant & CS2.".into(),
                    specialties: vec!["Esports HUDs".into(), "Animated Overlays".into(), "Privacy Masks".into()],
                    palette_hexes: ["#2563EB".into(), "#EF4444".into(), "#0F172A".into()],
                    free_packs_published: 8,
                    featured_style: "Esports Sharp".into(),
                    web_url: "https://streamox.dev/designers/kestrel_ui".into(),
                },
                CommunityDesigner {
                    id: "des-bitcraft".into(),
                    name: "BitCraft Studio".into(),
                    handle: "@bitcraft_studio".into(),
                    monogram: "BC".into(),
                    bio: "Hand-crafted 8-bit & 16-bit pixel art frames, retro CRT alerts, and chiptune-ready stream packs.".into(),
                    specialties: vec!["Pixel Art".into(), "Alerts & Emotes".into(), "Retro CRT".into()],
                    palette_hexes: ["#38BDF8".into(), "#FBBF24".into(), "#4ADE80".into()],
                    free_packs_published: 11,
                    featured_style: "Pixel 8-Bit".into(),
                    web_url: "https://streamox.dev/designers/bitcraft".into(),
                },
                CommunityDesigner {
                    id: "des-neonforge".into(),
                    name: "NeonForge".into(),
                    handle: "@neonforge".into(),
                    monogram: "NF".into(),
                    bio: "Kick & Twitch creator branding, punchy high-contrast neon kits, and lightweight .soxpack bundles.".into(),
                    specialties: vec!["Kick/Twitch Branding".into(), "Animated Overlays".into()],
                    palette_hexes: ["#53FC18".into(), "#9146FF".into(), "#14171A".into()],
                    free_packs_published: 6,
                    featured_style: "Kick Neon".into(),
                    web_url: "https://streamox.dev/designers/neonforge".into(),
                },
                CommunityDesigner {
                    id: "des-luma".into(),
                    name: "Luma Overlays".into(),
                    handle: "@luma_overlays".into(),
                    monogram: "LO".into(),
                    bio: "Minimalist frosted glass & cozy Just Chatting layouts designed for crystal-clear typography at 1080p.".into(),
                    specialties: vec!["Minimal Glass".into(), "Just Chatting".into(), "Alerts & Emotes".into()],
                    palette_hexes: ["#60A5FA".into(), "#E2E8F0".into(), "#1E293B".into()],
                    free_packs_published: 9,
                    featured_style: "Frost Matte".into(),
                    web_url: "https://streamox.dev/designers/luma".into(),
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marketplace_catalog_json_roundtrip() {
        let reg = MarketplaceRegistry::builtin_catalog();
        assert_eq!(reg.packs.len(), 9);
        assert_eq!(reg.packs[0].id, "pack-broadcast-pro");
        assert!(reg.packs.iter().all(|p| p.free));
        assert!(reg.designers.len() >= 4);
        let raw = serde_json::to_string_pretty(&reg).unwrap();
        let back = MarketplaceRegistry::from_json_or_builtin(&raw);
        assert_eq!(reg, back);
    }
}
