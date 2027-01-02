// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! StreamOx core: event bus, configuration and backend abstraction.

pub mod achievements;
pub mod backend;
pub mod config;
pub mod events;
pub mod i18n;
pub mod marketplace;
pub mod pet;
pub mod recap;
pub mod soundboard;
pub mod streak;

pub use achievements::{
    AchievementCategory, AchievementCounters, AchievementId, AchievementsState,
};
pub use backend::StreamBackend;
pub use config::{
    appdata_data_dir, default_audio_channels, default_macros, default_panic_shield_apps,
    default_profiles, default_title_presets, filter_categories, haversine_distance_meters,
    is_dir_writable, is_inside_home_zone, is_newer_version, resolve_data_dir_with_exe,
    resolve_runtime_data_dir, write_string_resilient, AiProvider, AppConfig,
    AppThemePreset, AudioChannelConfig, AudioMonitorMode, BorderContrast, BrandIdentity,
    CaptureBackend, CategoryGroupTab, ChatDockPosition, ChatHighlightRule, ChatHighlightsConfig,
    ChatLineDensity, ChatPaceMode, ChatReadabilityConfig, CustomBadgeIconsConfig,
    CustomThemeConfig, DiscordRpcConfig, DonationIntegrationsConfig,
    EncoderKind, GameCaptureMode, GhostHudAccent, GhostHudCorner,
    GhostHudLayout, HeartRateConfig, HeartRateSource, IngestServer, IrlConfig, LayoutPreset,
    MacroStep, PanicRestoreSnapshot, PanicShieldAction, PerformanceSleepTarget, Resolution,
    SceneTransitionKind, SidebarPosition, StreamDestination, StreamProfile, StudioLayoutKind,
    StudioMacro, TitlePreset, ToolbarPosition, UiDensity, VideoCodec, WindowMatchPriority,
    WorkspaceLayoutConfig, WorkspaceMode,
    CATEGORY_CREATIVE_TECH, CATEGORY_IRL_LIFESTYLE, CATEGORY_TOP_GAMES, DEFAULT_KICK_STREAM_URL,
    DEFAULT_STREAMOX_DISCORD_APP_ID, DEFAULT_YOUTUBE_RTMP_URL, STREAM_CATEGORY_PRESETS,
};
pub use i18n::{detect_os_language, tr, AppLanguage};
pub use events::{
    match_kick_sub_badge, AlertKind, BridgeEvent, ChatBadge, ChatHighlightKind, ChatPlatform,
    EventBus, KickSubBadgeTier, ModAction, RemoteCommand, StreamEvent, StreamState, StreamStats,
    TwitchConnectionState,
};
pub use marketplace::{CommunityDesigner, MarketplacePack, MarketplaceRegistry, PackCategory};
pub use pet::{PetAction, PetArtStyle, PetSpecies, PetState};
pub use recap::{format_hms, format_youtube_chapters, StreamRecapSummary, TimelineChapter};
pub use soundboard::{SoundCategory, SoundClip, SoundboardConfig};
pub use streak::{StreakApiPayload, StreakState};
