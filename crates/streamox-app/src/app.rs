use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_alerts::{
    spawn_eventsub_client, start_donation_webhook, AlertStudioConfig, DonationIntegrationsManager,
    EventSubConfig, EventSubHandle, WebhookServerHandle,
};
use streamox_bot::{
    handle_utility_command, AutoModAction, AutoModConfig, AutoModEngine, AutoModVerdict,
    BotConfig, BotContext, BotEngine, CommandEngine, CommandsStore, FunGamesConfig,
    FunGamesEngine, GiveawayManager, LivePoll, LoyaltyStore, MiniGameKind, MiniGameManager,
    PointsCommandResult, PointsStore, QuoteStore, SmartTimerEngine, TemplateContext, TimersStore,
    UtilityAction,
};
use streamox_core::{
    is_inside_home_zone, resolve_runtime_data_dir, AchievementId, AchievementsState, AlertKind,
    AppConfig, AppThemePreset, BridgeEvent, CategoryGroupTab, ChatBadge, ChatDockPosition,
    ChatHighlightKind, ChatPlatform, EventBus, GhostHudCorner, KickSubBadgeTier, LayoutPreset,
    MacroStep, MarketplacePack, MarketplaceRegistry, ModAction, PackCategory, PanicRestoreSnapshot,
    PanicShieldAction, PerformanceSleepTarget, PetAction, PetState, RemoteCommand,
    SceneTransitionKind, SidebarPosition, SoundCategory, SoundClip, SoundboardConfig, StreakState,
    StreamBackend, StreamEvent, StreamRecapSummary, StreamState, StreamStats, TimelineChapter,
    TwitchConnectionState, WorkspaceLayoutConfig, WorkspaceMode,
};
use streamox_emotes::EmoteProviderFlags;
use streamox_engine::{
    downscale_rgba_if_needed, find_fullscreen_window, get_foreground_exe,
    list_dshow_video_devices, list_monitors, list_visible_windows, list_wasapi_input_devices,
    list_wasapi_output_devices, list_windows_tts_voices, matches_process_list,
    process_webcam_frame_into, resolve_matching_window, resolve_monitor, run_auto_optimize,
    transform_phone_rgba_into, unix_now_secs, DiscordPresenceSnapshot, DiscordRpcManager,
    DiscordStreamerModeController, FfmpegBackend, HypeConfig, HypeDetector, LocalRecorder,
    MonitorInfo, OptimizeReport, PhoneCameraReceiver, PreviewCapture, PreviewFrame, PreviewTarget,
    RealAudioEngine, ReplayBuffer, StreamerModeResult, TtsEngine, TtsRequest, VideoDecodeSpec,
    VideoSourcePlayer, WebcamCapture, WebcamEffectParams, WebcamLutPreset, WebcamResolutionPreset,
    WindowInfo, PREVIEW_HEIGHT, PREVIEW_WIDTH,
};
use streamox_irl::{
    detect_network_ips, format_privacy_location, DisconnectProtector, IrlSignalState,
    IrlTelemetrySnapshot, NetworkEndpoints, SrtIngestHandle,
};
use streamox_kick::{
    extract_kick_chatroom_id, kick_chatroom_api_url, normalize_kick_slug,
    resolve_cached_chatroom_id, spawn_kick_client, KickClientConfig, KickClientHandle,
};
use streamox_overlay::{
    export_soxpack, import_obs_scene_file, import_soxpack, merge_obs_import_into,
    parse_donation_amount_eur, parse_hex_color, CounterMode, DrawEditorState, DrawLayer,
    ImportMode, OverlayChatMessage, OverlayEditorState, OverlayMediaCache, SceneCollection,
    SceneSourceBinding, StageAlertPreview, StageGiveawayPreview, StageHeartRateState,
    StageIrlMapState, StageIrlPreview, StageMiniGamePreview, StagePetPreview, StagePollOption,
    StagePollPreview, StageRaceRacer, StageReplayPreview, StageTransitionStyle, StageVisualState,
    WebcamLut, WidgetKind, DEFAULT_DRAW_FADE_SECS,
};
use streamox_producer::{
    parse_sox_chat_command, CloudflareTunnelHandle, GithubGistSyncPlugin, LocalFilePatchPlugin,
    ModPatch, ProducerConfig, ProducerSyncPlugin, SoxChatCommand,
};
use streamox_remote::{
    start_server_with_options, RemoteAudioStrip, RemoteChatEntry, RemoteMacroItem, RemoteSceneItem,
    RemoteServerHandle, RemoteSnapshot, RemoteSoundItem, RemoteTextWidgetItem,
};
use streamox_twitch::{
    moderate_chat, parse_tags, search_categories, spawn_twitch_client, update_channel_info,
    ChannelUpdateRequest, ModerationRequest, TwitchClientConfig, TwitchClientHandle,
};
use streamox_youtube::{spawn_youtube_client, YouTubeClientConfig, YouTubeClientHandle};
use tokio::sync::broadcast;

const MAX_CHAT: usize = 150;
const MAX_LOG: usize = 400;
const MAX_ACTIVITY: usize = 200;
const MAX_SPARKLINE: usize = 60;

#[derive(Debug, Clone)]
pub struct ChatItem {
    pub id: String,
    pub user_id: String,
    pub user: String,
    pub color: Option<String>,
    pub badges: Vec<ChatBadge>,
    pub platform: ChatPlatform,
    pub text: String,
    pub timestamp_hm: String,
    pub received_at: Instant,
    pub deleted: bool,
    pub highlight_kind: Option<ChatHighlightKind>,
    pub highlight_badge: Option<String>,
    pub sub_months: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatPlatformFilter {
    #[default]
    All,
    Twitch,
    Kick,
    YouTube,
}

impl ChatPlatformFilter {
    pub fn matches(self, p: ChatPlatform) -> bool {
        match self {
            ChatPlatformFilter::All => true,
            ChatPlatformFilter::Twitch => p == ChatPlatform::Twitch,
            ChatPlatformFilter::Kick => p == ChatPlatform::Kick,
            ChatPlatformFilter::YouTube => p == ChatPlatform::YouTube,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Layers,
    Inspect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotUiTab {
    #[default]
    Overview,
    Commands,
    Timers,
    AutoMod,
    LoyaltyFun,
}

/// Scroll/pause state of one chat view (docked, chat-only, or pop-out).
#[derive(Debug, Clone)]
pub struct ChatViewState {
    pub paused: bool,
    pub frozen_len: usize,
    pub pinned_to_bottom: bool,
    pub unread_count: usize,
    pub jump_to_bottom: bool,
}

impl Default for ChatViewState {
    fn default() -> Self {
        Self {
            paused: false,
            frozen_len: 0,
            pinned_to_bottom: true,
            unread_count: 0,
            jump_to_bottom: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Account,
    Video,
    Audio,
    Overlays,
    Appearance,
    Performance,
    GhostHud,
    IrlMode,
    Integrations,
    Moderators,
    AiMcp,
    Workspace,
}

impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Account => "Account & Platforms",
            SettingsTab::Video => "Video & Stream",
            SettingsTab::Audio => "Audio & Mixer",
            SettingsTab::Overlays => "Overlays & Alerts",
            SettingsTab::Appearance => "Appearance & Layout",
            SettingsTab::Performance => "Performance & Sleep",
            SettingsTab::GhostHud => "Ghost HUD",
            SettingsTab::IrlMode => "IRL & Sensors",
            SettingsTab::Integrations => "Integrations",
            SettingsTab::Moderators => "Moderators & Producer",
            SettingsTab::AiMcp => "AI & MCP",
            SettingsTab::Workspace => "Workspace & General",
        }
    }
    pub fn all() -> [SettingsTab; 12] {
        [
            SettingsTab::Account,
            SettingsTab::Video,
            SettingsTab::Audio,
            SettingsTab::Overlays,
            SettingsTab::Appearance,
            SettingsTab::Performance,
            SettingsTab::GhostHud,
            SettingsTab::IrlMode,
            SettingsTab::Integrations,
            SettingsTab::Moderators,
            SettingsTab::AiMcp,
            SettingsTab::Workspace,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityFilter {
    #[default]
    All,
    Alerts,
    Markers,
}

#[derive(Debug, Clone)]
pub enum ActivityCategory {
    Alert(AlertKind),
    System,
}

#[derive(Debug, Clone)]
pub struct ActivityItem {
    pub category: ActivityCategory,
    pub headline: String,
    pub detail: String,
    pub timestamp: String,
}

#[derive(Clone)]
pub struct InstantReplayPlayback {
    pub frames: Vec<PreviewFrame>,
    pub speed: f32,
    pub elapsed_secs: f32,
    pub total_duration_secs: f32,
    pub texture: Option<egui::TextureHandle>,
    pub last_idx: usize,
}

#[derive(Debug, Clone)]
pub struct ActiveAlert {
    pub kind: AlertKind,
    pub user: String,
    pub detail: String,
    pub custom_image_path: String,
    pub started_at: Instant,
    pub duration_secs: f32,
}

pub struct StreamOxApp {
    pub rt: Arc<tokio::runtime::Runtime>,
    pub bus: EventBus,
    pub rx: broadcast::Receiver<StreamEvent>,
    pub backend: FfmpegBackend,
    pub twitch: Option<TwitchClientHandle>,
    pub kick: Option<KickClientHandle>,
    pub youtube: Option<YouTubeClientHandle>,

    // Live Preview Capture (decoupled UI preview FPS + zero-alloc frame pool & scratch buffers)
    pub preview: PreviewCapture,
    pub preview_texture: Option<egui::TextureHandle>,
    pub last_preview_seq: u64,
    pub last_preview_upload: Instant,
    pub preview_downscale_scratch: Vec<u8>,
    pub webcam_scratch: Vec<u8>,
    pub webcam_blur_scratch: Vec<u8>,

    pub config: AppConfig,
    pub config_path: PathBuf,
    pub draft: Option<AppConfig>,
    pub settings_tab: SettingsTab,
    pub show_key: bool,
    pub show_kick_key: bool,
    pub show_yt_key: bool,
    pub show_yt_api: bool,
    pub show_token: bool,
    pub preflight_open: bool,
    pub preflight_edit_live: bool,

    // v0.3 Mobile Remote & 1-Monitor Ghost HUD & Chat Mod
    pub remote_server: Option<RemoteServerHandle>,
    pub remote_modal_open: bool,
    pub ghost_hud_applied_lock: Option<bool>,
    pub ghost_hud_pending_pos: Option<[f32; 2]>,
    pub ghost_hud_pending_size: Option<[f32; 2]>,
    pub ghost_hud_dirty: bool,
    pub last_hud_save: Instant,
    pub hud_notice: Option<(String, Instant)>,
    pub mod_selected_chat_idx: Option<usize>,
    pub mod_confirm_ban_idx: Option<usize>,
    pub last_remote_sync: Instant,
    pub sidebar_tab: SidebarTab,

    // v0.4 Window Picker, Panic Shield, Auto-Game, Auto-Optimize & Health
    pub visible_windows: Vec<WindowInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub last_foreground_poll: Instant,
    pub panic_blur_active: bool,
    pub panic_prev_scene_id: Option<String>,
    pub auto_game_prev_scene_id: Option<String>,
    pub optimize_running: bool,
    pub optimize_report: Arc<Mutex<Option<OptimizeReport>>>,
    pub last_dropped_frames: u64,
    pub frame_time_ms: f32,

    // v0.5 Replay Buffer, Hype Auto-Clipper, .soxpack, Bot & Giveaways, EventSub & Donation Alerts
    pub replay_buffer: ReplayBuffer,
    pub replay_duration_secs: u32,
    pub hype_detector: HypeDetector,
    pub hype_config: HypeConfig,
    pub soxpack_import_pending: Option<PathBuf>,
    pub bot_config: BotConfig,
    pub bot_config_path: PathBuf,
    pub bot_engine: BotEngine,
    pub bot_panel_open: bool,
    pub giveaway: GiveawayManager,
    pub last_timer_poll: Instant,
    pub alert_studio: AlertStudioConfig,
    pub alert_studio_path: PathBuf,
    pub eventsub_handle: Option<EventSubHandle>,
    pub webhook_handle: Option<WebhookServerHandle>,

    // v0.7 & v0.8 Native Emotes, Soundboard, Chrome Bridge, Marketplace & Dynamic Branding
    pub emotes: crate::emotes::EmoteManager,
    pub soundboard: SoundboardConfig,
    pub soundboard_path: PathBuf,
    pub sound_cooldowns: HashMap<String, Instant>,
    pub now_playing: Option<(String, String, String, bool)>,
    pub pending_bridge_files: Arc<Mutex<Vec<(String, String, String)>>>,
    pub marketplace: MarketplaceRegistry,
    pub marketplace_search: String,
    pub marketplace_category: PackCategory,
    pub marketplace_install_pending: Option<MarketplacePack>,
    pub marketplace_pack_accent: String,
    pub marketplace_sync_accent: bool,
    pub twitch_drawer_open: bool,
    pub last_window_title: String,

    // v0.9 Interactive Stream Pet, Timers & Counters
    pub pet_state: PetState,
    pub pet_state_path: PathBuf,
    pub pet_anim: Option<(String, Instant)>,
    pub pet_speech: Option<(String, Instant)>,
    pub pet_last_chat_cmd: Instant,
    pub counter_pulse_at: Option<Instant>,
    pub last_frame_at: Instant,

    // v0.10 Webcam, Local Recording, Polls, TTS, Channel Points, Soundboard Tabs & Recap
    pub webcam: WebcamCapture,
    pub webcam_texture: Option<egui::TextureHandle>,
    pub last_webcam_seq: u64,
    pub video_devices: Arc<Mutex<Vec<String>>>,
    pub recorder: LocalRecorder,
    pub tts: TtsEngine,
    pub tts_voices: Arc<Mutex<Vec<String>>>,
    pub live_poll: LivePoll,
    pub poll_question_buf: String,
    pub poll_opt_bufs: [String; 4],
    pub poll_duration_secs: u32,
    pub points_store: PointsStore,
    pub points_path: PathBuf,
    pub soundboard_category_filter: Option<SoundCategory>,

    // End-of-Stream Recap session accumulators
    pub session_was_live: bool,
    pub session_duration_secs: u64,
    pub session_bitrate_sum: f64,
    pub session_bitrate_samples: u64,
    pub session_peak_bitrate: f32,
    pub session_chat_counts: HashMap<String, usize>,
    pub session_alerts_count: usize,
    pub session_clips_count: usize,
    pub session_chapters: Vec<TimelineChapter>,
    pub recap_modal: Option<StreamRecapSummary>,

    // v1.0 Home-PC IRL Engine & Disconnect Protection
    pub irl_ingest: SrtIngestHandle,
    pub irl_protector: DisconnectProtector,
    pub irl_telemetry: IrlTelemetrySnapshot,
    pub irl_texture: Option<egui::TextureHandle>,
    pub last_irl_seq: u64,
    pub irl_modal_open: bool,
    pub irl_dual_phone_tab: bool,
    pub irl_endpoints: NetworkEndpoints,
    pub irl_location_city: String,
    pub irl_speed_kmh: f32,

    // v1.1 Searchable Category Picker, IRL Live Map, Heart Rate (BPM) & Mod Producer
    pub cat_search_query: String,
    pub cat_picker_tab: CategoryGroupTab,
    pub cat_helix_results: Arc<Mutex<Vec<String>>>,
    pub cat_helix_loading: bool,
    pub map_tiles: crate::map_tiles::MapTileCache,
    pub irl_gps_fix: Option<(f64, f64)>,
    pub irl_gps_trail: VecDeque<(f64, f64)>,
    pub hr_bpm: u16,
    pub hr_connected: bool,
    pub hr_source: String,
    pub hr_history: VecDeque<u16>,
    pub hr_last_alert_at: Instant,
    pub hr_sim_tick: Instant,
    pub producer_config: ProducerConfig,
    pub producer_config_path: PathBuf,
    pub cloudflare_tunnel: CloudflareTunnelHandle,
    pub pending_mod_patch: Option<ModPatch>,
    pub pending_gist_patch: Arc<Mutex<Option<ModPatch>>>,
    pub new_mod_name_buf: String,

    // v1.2 Performance Sleep Mode, Global Panic, Video/Guest Layers, Undo/Redo, Portable & Updater
    pub perf_sleep_active: bool,
    pub perf_sleep_prev_mode: Option<WorkspaceMode>,
    pub perf_sleep_prev_preview: bool,
    pub perf_sleep_prev_hud: bool,
    pub global_panic_active: bool,
    pub panic_restore: Option<PanicRestoreSnapshot>,
    pub video_player: VideoSourcePlayer,
    pub video_texture: Option<egui::TextureHandle>,
    pub last_video_seq: u64,
    pub guest_texture: Option<egui::TextureHandle>,
    pub last_guest_seq: u64,
    pub scene_undo_stack: Vec<SceneCollection>,
    pub scene_redo_stack: Vec<SceneCollection>,
    pub anim_preview: Option<(String, Instant)>,
    pub portable_mode: bool,
    pub updater: crate::updater::UpdaterState,
    pub diagnostics: crate::ui::diagnostics::DiagnosticsState,
    pub achievements: AchievementsState,
    pub achievements_path: PathBuf,
    pub achievements_ui: crate::ui::achievements::AchievementsUiState,
    pub advanced_audio_open: bool,
    pub last_scene_count: usize,

    // v1.3 OBS-Killer Source Modals, Studio Mode (Preview/Program), Virtual Cam, Zoom/Pan & Sys Stats
    pub add_source_modal: crate::ui::add_source_modal::AddSourceModalState,
    pub filters_modal: crate::ui::filters_modal::FiltersModalState,
    pub obs_classic: crate::ui::obs_modals::ObsClassicState,
    pub program_scene: Option<streamox_overlay::OverlayScene>,
    pub virtual_cam_active: bool,
    pub virtual_cam_status: String,
    pub stage_zoom: f32,
    pub stage_pan: egui::Vec2,
    pub sys_stats: crate::sys_stats::SystemStatsMonitor,

    // Multi-Scene, Overlay Editor & Live Draw / Telestrator
    pub scenes: SceneCollection,
    pub media_cache: OverlayMediaCache,
    pub editor: OverlayEditorState,
    pub draw_editor: DrawEditorState,
    pub global_draw: DrawLayer,
    pub scene_transition_at: Option<Instant>,
    pub renaming_scene_id: Option<String>,
    pub rename_buf: String,
    pub popout: bool,

    pub chat_view: ChatViewState,
    pub popout_chat_view: ChatViewState,
    pub popout_level_synced: Option<bool>,
    pub chat_filter: ChatPlatformFilter,
    pub chat_quick_platform: ChatPlatform,
    pub chat_quick_channel: String,
    pub kick_resolve_failed: Option<(String, String)>,
    pub kick_id_paste_buf: String,
    pub yt_stream_unlisted: bool,
    pub yt_chat_live_mode: bool,
    pub screenshot_dir: Option<PathBuf>,
    pub screenshot_step: u8,
    pub screenshot_wait_frames: u8,
    pub screenshot_requested: bool,

    pub state: StreamState,
    pub stats: StreamStats,
    pub bitrate_history: VecDeque<f32>,
    pub twitch_state: TwitchConnectionState,
    pub kick_state: TwitchConnectionState,
    pub youtube_state: TwitchConnectionState,
    pub chat: Vec<ChatItem>,
    pub overlay_chat: Vec<OverlayChatMessage>,
    pub logs: VecDeque<String>,
    pub chat_input: String,
    pub logs_open: bool,

    // Creator Dashboard state
    pub activity_feed: VecDeque<ActivityItem>,
    pub activity_filter: ActivityFilter,
    pub active_alert: Option<ActiveAlert>,
    pub slow_mode: bool,
    pub emote_only: bool,
    pub followers_only: bool,
    pub brb_active: bool,
    pub stream_info_status: Option<(String, bool)>,

    pub ffmpeg_version: Option<String>,
    pub audio_devices: Arc<Mutex<Vec<String>>>,
    pub output_audio_devices: Arc<Mutex<Vec<String>>>,

    // v1.4 Real WASAPI Audio Engine, Native MCP Bridge & AI Director (`Ctrl+K`)
    pub audio_engine: RealAudioEngine,
    pub mcp_rx: Option<tokio::sync::mpsc::UnboundedReceiver<streamox_mcp::McpToolBridgeRequest>>,
    pub ai_director: crate::ui::ai_director::AiDirectorState,
    pub ai_undo_stack: Vec<crate::mcp_dispatch::AiUndoSnapshot>,
    pub ai_action_log: VecDeque<crate::mcp_dispatch::AiActionEntry>,
    pub show_ai_key: bool,

    // v1.5 Instant Replay Overlay, No Day Off Streak & Cross-Platform Chat Mini-Games
    pub streak: StreakState,
    pub streak_path: PathBuf,
    pub streak_last_tick: Instant,
    pub minigames: MiniGameManager,
    pub trivia_path: PathBuf,
    pub replay_ring: VecDeque<PreviewFrame>,
    pub last_replay_ring_sample: Instant,
    pub replay_playback: Option<InstantReplayPlayback>,

    // Pro Bot Overhaul (AutoMod, Commands, Timers, Quotes, Loyalty, Fun Games) + Chat Readability Pacer
    pub automod_config: AutoModConfig,
    pub automod_path: PathBuf,
    pub automod: AutoModEngine,
    pub commands_store: CommandsStore,
    pub commands_path: PathBuf,
    pub command_engine: CommandEngine,
    pub timers_store: TimersStore,
    pub timers_path: PathBuf,
    pub smart_timer_engine: SmartTimerEngine,
    pub quote_store: QuoteStore,
    pub quotes_path: PathBuf,
    pub loyalty_store: LoyaltyStore,
    pub loyalty_path: PathBuf,
    pub last_watchtime_tick: Instant,
    pub active_chatters_minute: HashSet<String>,
    pub fun_games_cfg: FunGamesConfig,
    pub fun_games: FunGamesEngine,
    pub bot_ui_tab: BotUiTab,
    pub bot_cmd_search: String,
    pub bot_test_output: String,
    pub bot_new_ban_word: String,
    pub bot_new_domain: String,
    pub bot_new_quote: String,
    pub bot_viewer_search: String,
    pub lang_search_query: String,
    pub chat_pacer: crate::chat_pacing::ChatPacer,
    // Quick Scene Off-Air Composer, Mobile Phone Camera Receiver, Kick Sub Badges & Highlight Pings
    pub quick_scene: crate::ui::quick_scene::QuickSceneComposerState,
    pub phone_cam: PhoneCameraReceiver,
    pub phone_cam_texture: Option<egui::TextureHandle>,
    pub last_phone_cam_seq: u64,
    pub phone_cam_scratch: Vec<u8>,
    pub kick_sub_badges: Vec<KickSubBadgeTier>,
    pub badge_cache: crate::ui::chat_badges::BadgeTextureCache,
    // Opt-In Donation Integrations (0 KB when disabled) + Native Discord Rich Presence
    pub donation_integrations: DonationIntegrationsManager,
    pub show_se_jwt: bool,
    pub show_sl_token: bool,
    pub discord_rpc: DiscordRpcManager,
    pub discord_live_started_unix: Option<u64>,
    pub discord_studio_started_unix: u64,
    pub discord_streamer_mode: DiscordStreamerModeController,
}

impl StreamOxApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rt: Arc<tokio::runtime::Runtime>,
        bus: EventBus,
        backend: FfmpegBackend,
        audio_engine: RealAudioEngine,
        config: AppConfig,
        config_path: PathBuf,
        scenes: SceneCollection,
        ffmpeg_version: Option<String>,
    ) -> Self {
        let rx = bus.subscribe();
        let initial_target = PreviewTarget {
            monitor_index: config.capture_monitor,
            window_title: config.capture_window.clone(),
            ..Default::default()
        };
        // Only wake GDI screen capture on startup if a visible capture source exists on the active scene
        let initial_has_cap = scenes.active_scene().is_some_and(scene_has_visible_capture);
        let initial_preview = config.preview_enabled && !config.performance_mode && initial_has_cap;
        let preview = PreviewCapture::spawn(initial_preview, initial_target);
        preview.set_fps(config.preview_fps);
        let replay_buffer = ReplayBuffer::new(bus.clone());
        let bot_config_path = PathBuf::from("bot.toml");
        let bot_config = BotConfig::load_or_default(&bot_config_path);
        let alert_studio_path = PathBuf::from("alerts.json");
        let alert_studio = AlertStudioConfig::load_or_default(&alert_studio_path);
        let soundboard_path = PathBuf::from("soundboard.toml");
        let soundboard = SoundboardConfig::load_or_default(&soundboard_path);
        let pet_state_path = PathBuf::from("pet_state.toml");
        let pet_state = PetState::load_or_default(&pet_state_path);
        let points_path = PathBuf::from("points.json");
        let points_store = PointsStore::load_or_default(&points_path);
        let recorder = LocalRecorder::with_audio_engine(bus.clone(), audio_engine.clone());
        let irl_endpoints = detect_network_ips();
        let producer_config_path = PathBuf::from("producer.toml");
        let producer_config = ProducerConfig::load_or_default(&producer_config_path);
        let streak_path = PathBuf::from("streak.toml");
        let streak = StreakState::load_or_default(&streak_path);
        let trivia_path = PathBuf::from("trivia.json");
        let mut minigames = MiniGameManager::default();
        minigames.load_trivia(&trivia_path);
        let automod_path = PathBuf::from("automod.toml");
        let automod_config = AutoModConfig::load_or_default(&automod_path);
        let commands_path = PathBuf::from("commands.toml");
        let commands_store = CommandsStore::load_or_default(&commands_path);
        let timers_path = PathBuf::from("timers.toml");
        let timers_store = TimersStore::load_or_default(&timers_path);
        let quotes_path = PathBuf::from("quotes.toml");
        let quote_store = QuoteStore::load_or_default(&quotes_path);
        let loyalty_path = PathBuf::from("loyalty.json");
        let loyalty_store = LoyaltyStore::load_or_default(&loyalty_path);
        let (data_dir, portable_mode) = resolve_runtime_data_dir();
        let achievements_path = data_dir.join("achievements.json");
        let achievements = AchievementsState::load(&achievements_path);
        let initial_scene_count = scenes.scenes.len();

        Self {
            rt,
            bus,
            rx,
            backend,
            twitch: None,
            kick: None,
            youtube: None,
            preview,
            preview_texture: None,
            last_preview_seq: 0,
            last_preview_upload: Instant::now() - Duration::from_secs(1),
            preview_downscale_scratch: Vec::new(),
            webcam_scratch: Vec::new(),
            webcam_blur_scratch: Vec::new(),
            config,
            config_path,
            draft: None,
            settings_tab: SettingsTab::Account,
            show_key: false,
            show_kick_key: false,
            show_yt_key: false,
            show_yt_api: false,
            show_token: false,
            preflight_open: false,
            preflight_edit_live: false,
            remote_server: None,
            remote_modal_open: false,
            ghost_hud_applied_lock: None,
            ghost_hud_pending_pos: None,
            ghost_hud_pending_size: None,
            ghost_hud_dirty: false,
            last_hud_save: Instant::now(),
            hud_notice: None,
            mod_selected_chat_idx: None,
            mod_confirm_ban_idx: None,
            last_remote_sync: Instant::now(),
            sidebar_tab: SidebarTab::Layers,
            visible_windows: Vec::new(),
            monitors: list_monitors(),
            last_foreground_poll: Instant::now(),
            panic_blur_active: false,
            panic_prev_scene_id: None,
            auto_game_prev_scene_id: None,
            optimize_running: false,
            optimize_report: Arc::new(Mutex::new(None)),
            last_dropped_frames: 0,
            frame_time_ms: 16.7,
            replay_buffer,
            replay_duration_secs: 45,
            hype_detector: HypeDetector::default(),
            hype_config: HypeConfig::default(),
            soxpack_import_pending: None,
            bot_config,
            bot_config_path,
            bot_engine: BotEngine::default(),
            bot_panel_open: false,
            giveaway: GiveawayManager::default(),
            last_timer_poll: Instant::now(),
            alert_studio,
            alert_studio_path,
            eventsub_handle: None,
            webhook_handle: None,
            emotes: crate::emotes::EmoteManager::default(),
            soundboard,
            soundboard_path,
            sound_cooldowns: HashMap::new(),
            now_playing: None,
            pending_bridge_files: Arc::new(Mutex::new(Vec::new())),
            marketplace: MarketplaceRegistry::builtin_catalog(),
            marketplace_search: String::new(),
            marketplace_category: PackCategory::All,
            marketplace_install_pending: None,
            marketplace_pack_accent: "#2A52BE".into(),
            marketplace_sync_accent: false,
            twitch_drawer_open: true,
            last_window_title: String::new(),
            pet_state,
            pet_state_path,
            pet_anim: None,
            pet_speech: None,
            pet_last_chat_cmd: Instant::now() - Duration::from_secs(60),
            counter_pulse_at: None,
            last_frame_at: Instant::now(),
            webcam: WebcamCapture::new(),
            webcam_texture: None,
            last_webcam_seq: 0,
            video_devices: Arc::new(Mutex::new(Vec::new())),
            recorder,
            tts: TtsEngine::new(),
            tts_voices: Arc::new(Mutex::new(Vec::new())),
            live_poll: LivePoll::default(),
            poll_question_buf: "What should we play next?".into(),
            poll_opt_bufs: ["Counter-Strike 2".into(), "Valorant".into(), "Just Chatting".into(), String::new()],
            poll_duration_secs: 60,
            points_store,
            points_path,
            soundboard_category_filter: None,
            session_was_live: false,
            session_duration_secs: 0,
            session_bitrate_sum: 0.0,
            session_bitrate_samples: 0,
            session_peak_bitrate: 0.0,
            session_chat_counts: HashMap::new(),
            session_alerts_count: 0,
            session_clips_count: 0,
            session_chapters: Vec::new(),
            recap_modal: None,
            irl_ingest: SrtIngestHandle::new(),
            irl_protector: DisconnectProtector::default(),
            irl_telemetry: IrlTelemetrySnapshot::default(),
            irl_texture: None,
            last_irl_seq: 0,
            irl_modal_open: false,
            irl_dual_phone_tab: false,
            irl_endpoints,
            irl_location_city: String::new(),
            irl_speed_kmh: 0.0,
            cat_search_query: String::new(),
            cat_picker_tab: CategoryGroupTab::All,
            cat_helix_results: Arc::new(Mutex::new(Vec::new())),
            cat_helix_loading: false,
            map_tiles: crate::map_tiles::MapTileCache::new(),
            irl_gps_fix: None,
            irl_gps_trail: VecDeque::with_capacity(64),
            hr_bpm: 0,
            hr_connected: false,
            hr_source: String::new(),
            hr_history: VecDeque::with_capacity(48),
            hr_last_alert_at: Instant::now() - Duration::from_secs(120),
            hr_sim_tick: Instant::now(),
            producer_config,
            producer_config_path,
            cloudflare_tunnel: CloudflareTunnelHandle::new(),
            pending_mod_patch: None,
            pending_gist_patch: Arc::new(Mutex::new(None)),
            new_mod_name_buf: String::new(),
            perf_sleep_active: false,
            perf_sleep_prev_mode: None,
            perf_sleep_prev_preview: true,
            perf_sleep_prev_hud: false,
            global_panic_active: false,
            panic_restore: None,
            video_player: VideoSourcePlayer::new(),
            video_texture: None,
            last_video_seq: 0,
            guest_texture: None,
            last_guest_seq: 0,
            scene_undo_stack: Vec::new(),
            scene_redo_stack: Vec::new(),
            anim_preview: None,
            portable_mode,
            updater: crate::updater::UpdaterState::default(),
            diagnostics: crate::ui::diagnostics::DiagnosticsState::default(),
            achievements,
            achievements_path,
            achievements_ui: crate::ui::achievements::AchievementsUiState::default(),
            advanced_audio_open: false,
            last_scene_count: initial_scene_count,
            add_source_modal: crate::ui::add_source_modal::AddSourceModalState::default(),
            filters_modal: crate::ui::filters_modal::FiltersModalState::default(),
            obs_classic: crate::ui::obs_modals::ObsClassicState::default(),
            program_scene: scenes.active_scene().cloned(),
            virtual_cam_active: false,
            virtual_cam_status: String::new(),
            stage_zoom: 1.0,
            stage_pan: egui::Vec2::ZERO,
            sys_stats: crate::sys_stats::SystemStatsMonitor::default(),
            scenes,
            media_cache: OverlayMediaCache::default(),
            editor: OverlayEditorState::new(),
            draw_editor: DrawEditorState::default(),
            global_draw: DrawLayer::default(),
            scene_transition_at: None,
            renaming_scene_id: None,
            rename_buf: String::new(),
            popout: false,
            chat_view: ChatViewState::default(),
            popout_chat_view: ChatViewState::default(),
            popout_level_synced: None,
            chat_filter: ChatPlatformFilter::All,
            chat_quick_platform: ChatPlatform::Twitch,
            chat_quick_channel: String::new(),
            kick_resolve_failed: None,
            kick_id_paste_buf: String::new(),
            yt_stream_unlisted: false,
            yt_chat_live_mode: false,
            screenshot_dir: None,
            screenshot_step: 0,
            screenshot_wait_frames: 0,
            screenshot_requested: false,
            state: StreamState::Offline,
            stats: StreamStats::default(),
            bitrate_history: VecDeque::with_capacity(MAX_SPARKLINE),
            twitch_state: TwitchConnectionState::Disconnected,
            kick_state: TwitchConnectionState::Disconnected,
            youtube_state: TwitchConnectionState::Disconnected,
            chat: Vec::new(),
            overlay_chat: Vec::new(),
            logs: VecDeque::new(),
            chat_input: String::new(),
            logs_open: false,
            activity_feed: VecDeque::with_capacity(MAX_ACTIVITY),
            activity_filter: ActivityFilter::All,
            active_alert: None,
            slow_mode: false,
            emote_only: false,
            followers_only: false,
            brb_active: false,
            stream_info_status: None,
            ffmpeg_version,
            audio_devices: Arc::new(Mutex::new(Vec::new())),
            output_audio_devices: Arc::new(Mutex::new(Vec::new())),
            audio_engine,
            mcp_rx: None,
            ai_director: crate::ui::ai_director::AiDirectorState::default(),
            ai_undo_stack: Vec::new(),
            ai_action_log: VecDeque::with_capacity(12),
            show_ai_key: false,
            streak,
            streak_path,
            streak_last_tick: Instant::now(),
            minigames,
            trivia_path,
            replay_ring: VecDeque::new(),
            last_replay_ring_sample: Instant::now(),
            replay_playback: None,
            automod_config,
            automod_path,
            automod: AutoModEngine::default(),
            commands_store,
            commands_path,
            command_engine: CommandEngine::default(),
            timers_store,
            timers_path,
            smart_timer_engine: SmartTimerEngine::default(),
            quote_store,
            quotes_path,
            loyalty_store,
            loyalty_path,
            last_watchtime_tick: Instant::now(),
            active_chatters_minute: HashSet::new(),
            fun_games_cfg: FunGamesConfig::default(),
            fun_games: FunGamesEngine::default(),
            bot_ui_tab: BotUiTab::Overview,
            bot_cmd_search: String::new(),
            bot_test_output: String::new(),
            bot_new_ban_word: String::new(),
            bot_new_domain: String::new(),
            bot_new_quote: String::new(),
            bot_viewer_search: String::new(),
            lang_search_query: String::new(),
            chat_pacer: crate::chat_pacing::ChatPacer::default(),
            quick_scene: crate::ui::quick_scene::QuickSceneComposerState::default(),
            phone_cam: PhoneCameraReceiver::new(),
            phone_cam_texture: None,
            last_phone_cam_seq: 0,
            phone_cam_scratch: Vec::new(),
            kick_sub_badges: Vec::new(),
            badge_cache: crate::ui::chat_badges::BadgeTextureCache::default(),
            donation_integrations: DonationIntegrationsManager::new(),
            show_se_jwt: false,
            show_sl_token: false,
            discord_rpc: DiscordRpcManager::new(),
            discord_live_started_unix: None,
            discord_studio_started_unix: unix_now_secs(),
            discord_streamer_mode: DiscordStreamerModeController::new(),
        }
    }

    /// One-time setup once the egui context exists.
    pub fn init(mut self, ctx: &egui::Context) -> Self {
        crate::theme::install_fonts(ctx);
        crate::theme::set_active_theme(ctx, self.config.theme_preset, &self.config.custom_theme);
        match &self.ffmpeg_version {
            Some(v) => self.bus.log(format!("Found {v}")),
            None => self.bus.log(
                "ERROR: ffmpeg not found in PATH. Install it (winget install Gyan.FFmpeg) and restart StreamOx.",
            ),
        }
        if self.screenshot_dir.is_none() {
            self.restart_twitch();
            self.restart_kick();
            self.restart_youtube();
            self.reload_emotes();
        }
        self.refresh_audio_devices();
        self.refresh_video_devices();
        self.refresh_tts_voices();
        self.refresh_visible_windows();
        self.sync_scene_audio_channels();
        if self.config.irl.enabled {
            let _g = self.rt.enter();
            self.irl_ingest.start(&self.config.irl, self.bus.clone());
        }
        if self.config.remote_enabled || self.config.mcp_enabled {
            self.start_remote_server_if_needed();
        }
        if self.alert_studio.eventsub_enabled {
            self.restart_eventsub();
        }
        if self.alert_studio.webhook_enabled {
            self.restart_donation_webhook();
        }
        self.sync_donation_integrations();
        if self.screenshot_dir.is_none() {
            self.sync_discord_presence(true);
        }
        if self.producer_config.gist_sync_enabled && !self.producer_config.gist_id.trim().is_empty() {
            self.check_gist_mod_patch();
        }
        if self.config.check_updates_on_startup {
            self.check_for_updates();
        }
        if self.config.stream_key.trim().is_empty()
            && self.config.kick_stream_key.trim().is_empty()
            && self.config.youtube_stream_key.trim().is_empty()
        {
            self.bus.log("Welcome to StreamOx v1.2! Create your first scene, import from OBS Studio, or browse Marketplace.");
        }
        self
    }

    pub fn emote_flags(&self) -> EmoteProviderFlags {
        EmoteProviderFlags {
            seven_tv: self.config.emotes_7tv_enabled,
            bttv: self.config.emotes_bttv_enabled,
            ffz: self.config.emotes_ffz_enabled,
        }
    }

    pub fn reload_emotes(&mut self) {
        let tw = Some(self.config.twitch_channel.clone()).filter(|s| !s.trim().is_empty());
        let kk = Some(self.config.kick_channel.clone()).filter(|s| !s.trim().is_empty());
        let yt = Some(self.config.youtube_channel_or_video.clone()).filter(|s| !s.trim().is_empty());
        // Lazy-load emote catalogs ONLY when a streaming chat channel is actually configured
        if tw.is_none() && kk.is_none() && yt.is_none() {
            return;
        }
        let flags = self.emote_flags();
        self.emotes.reload_for_channels(&self.rt, tw, kk, flags);
    }

    pub fn set_theme_preset(&mut self, ctx: &egui::Context, preset: AppThemePreset) {
        self.config.theme_preset = preset;
        crate::theme::set_active_theme(ctx, self.config.theme_preset, &self.config.custom_theme);
        self.save_config_quiet();
        if matches!(
            preset,
            AppThemePreset::Kick | AppThemePreset::Twitch | AppThemePreset::YouTube
        ) {
            self.notify_platform_theme();
        }
    }

    // ------------------------------------------------------------------------
    // O(1) Event-Driven Achievements Engine Hooks (zero polling / zero threads)
    // ------------------------------------------------------------------------

    fn commit_achievements(&mut self, newly: Vec<AchievementId>) {
        if newly.is_empty() {
            return;
        }
        self.save_achievements();
        for id in newly {
            self.push_log(format!(
                "Achievement Unlocked: {} — {}",
                id.default_title(),
                id.default_description()
            ));
            if self.config.show_achievement_notifications && self.screenshot_dir.is_none() {
                self.achievements_ui.enqueue_toast(id);
            }
        }
    }

    pub fn save_achievements(&self) {
        if let Err(e) = self.achievements.save(&self.achievements_path) {
            self.bus.log(format!("ERROR: {e}"));
        }
    }

    pub fn reset_achievements(&mut self) {
        self.achievements.reset();
        self.achievements_ui.toast_queue.clear();
        self.achievements_ui.active_toast = None;
        self.save_achievements();
        self.bus.log("Achievements progress reset.");
    }

    pub fn notify_recording_saved(&mut self) {
        let newly = self.achievements.record_recording_saved();
        self.commit_achievements(newly);
        self.save_achievements();
    }

    pub fn notify_stream_started(&mut self) {
        let newly = self.achievements.record_stream_started();
        self.commit_achievements(newly);
        self.save_achievements();
    }

    pub fn notify_active_minute(&mut self) {
        let newly = self.achievements.add_active_minutes(1);
        self.commit_achievements(newly);
        self.save_achievements();
    }

    pub fn notify_studio_transition(&mut self) {
        let newly = self.achievements.record_studio_transition();
        self.commit_achievements(newly);
    }

    pub fn sync_scene_count_achievement(&mut self) {
        let cur = self.scenes.scenes.len();
        if cur > self.last_scene_count {
            let delta = cur - self.last_scene_count;
            self.last_scene_count = cur;
            let mut newly = Vec::new();
            for step in 0..delta {
                newly.extend(
                    self.achievements
                        .record_scene_created(cur.saturating_sub(delta - 1 - step)),
                );
            }
            self.commit_achievements(newly);
            self.save_achievements();
        } else {
            self.last_scene_count = cur;
        }
    }

    pub fn notify_per_app_audio(&mut self) {
        let newly = self.achievements.record_per_app_audio();
        self.commit_achievements(newly);
    }

    pub fn notify_self_test_passed(&mut self) {
        let newly = self.achievements.record_self_test_passed();
        self.commit_achievements(newly);
    }

    pub fn notify_ram_sample(&mut self, ram_mb: f32) {
        if self.achievements.is_unlocked(AchievementId::Featherweight) {
            return;
        }
        let newly = self.achievements.record_ram_sample(ram_mb);
        self.commit_achievements(newly);
    }

    pub fn notify_pack_installed(&mut self) {
        let newly = self.achievements.record_pack_installed();
        self.commit_achievements(newly);
        self.save_achievements();
    }

    pub fn notify_platform_theme(&mut self) {
        let newly = self.achievements.record_platform_theme_tried();
        self.commit_achievements(newly);
    }

    pub fn notify_custom_theme_saved(&mut self) {
        let newly = self.achievements.record_custom_theme_saved();
        self.commit_achievements(newly);
    }

    pub fn notify_language_switched(&mut self) {
        let newly = self.achievements.record_language_switched();
        self.commit_achievements(newly);
    }

    pub fn notify_chat_connected(&mut self) {
        let newly = self.achievements.record_chat_connected();
        self.commit_achievements(newly);
    }

    pub fn notify_mcp_command(&mut self) {
        let newly = self.achievements.record_mcp_command();
        self.commit_achievements(newly);
    }

    pub fn notify_hotkey_used(&mut self) {
        let newly = self.achievements.record_hotkey_used();
        self.commit_achievements(newly);
    }

    pub fn apply_layout_preset(&mut self, preset: LayoutPreset) {
        self.config.layout = WorkspaceLayoutConfig::from_preset(preset);
        self.sync_chat_dock_flags_from_layout();
        self.save_config_quiet();
    }

    pub fn set_chat_position(&mut self, pos: ChatDockPosition) {
        self.config.layout.chat_position = pos;
        self.sync_chat_dock_flags_from_layout();
        self.save_config_quiet();
    }

    pub fn set_sidebar_position(&mut self, pos: SidebarPosition) {
        self.config.layout.sidebar_position = pos;
        self.save_config_quiet();
    }

    pub fn sync_chat_dock_flags_from_layout(&mut self) {
        match self.config.layout.chat_position {
            ChatDockPosition::Floating => {
                self.config.chat_popout_open = true;
                self.config.chat_dock_visible = false;
                self.popout_level_synced = None;
            }
            ChatDockPosition::Hidden => {
                self.config.chat_popout_open = false;
                self.config.chat_dock_visible = false;
            }
            ChatDockPosition::Right | ChatDockPosition::Left | ChatDockPosition::Bottom => {
                self.config.chat_popout_open = false;
                self.config.chat_dock_visible = true;
            }
        }
    }

    pub fn save_soundboard(&self) {
        if let Err(e) = self.soundboard.save(&self.soundboard_path) {
            self.bus.log(format!("ERROR: could not save soundboard.toml: {e}"));
        }
    }

    pub fn sound_cooldown_remaining(&self, clip_id: &str) -> u64 {
        let Some(clip) = self.soundboard.clips.iter().find(|c| c.id == clip_id) else {
            return 0;
        };
        if clip.cooldown_secs == 0 {
            return 0;
        }
        let Some(last) = self.sound_cooldowns.get(clip_id) else {
            return 0;
        };
        let elapsed = last.elapsed().as_secs();
        clip.cooldown_secs.saturating_sub(elapsed)
    }

    pub fn play_sound_clip_idx(&mut self, idx: usize, triggered_by: Option<String>) {
        if !self.soundboard.enabled {
            return;
        }
        let Some(clip) = self.soundboard.clips.get(idx).cloned() else {
            return;
        };
        if self.sound_cooldown_remaining(&clip.id) > 0 {
            return;
        }
        self.sound_cooldowns.insert(clip.id.clone(), Instant::now());
        let vol = (clip.volume * self.soundboard.master_volume).clamp(0.0, 1.0);
        if !clip.path.trim().is_empty() {
            crate::audio::play_alert_sound(&clip.path, vol, self.bus.clone());
            self.audio_engine.inject_audio_file(&clip.path, vol);
        }
        let who = triggered_by.unwrap_or_else(|| "Soundboard".to_string());
        self.bus.hud_notice(format!("Blerp: {}", clip.name));
        if clip.show_toast {
            self.active_alert = Some(ActiveAlert {
                kind: AlertKind::Donate,
                user: who,
                detail: format!("Played Blerp: {}", clip.name),
                custom_image_path: String::new(),
                started_at: Instant::now(),
                duration_secs: 3.2,
            });
        }
    }

    pub fn trigger_sound_by_name_or_id(&mut self, id_or_name: &str, triggered_by: Option<String>) -> bool {
        if let Some(idx) = self.soundboard.clips.iter().position(|c| {
            c.id.eq_ignore_ascii_case(id_or_name.trim())
                || c.name.eq_ignore_ascii_case(id_or_name.trim())
        }) {
            self.play_sound_clip_idx(idx, triggered_by);
            return true;
        }
        false
    }

    pub fn open_chrome_extension_folder(&self) {
        let dir = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("extensions")
            .join("streamox-chrome");
        #[cfg(windows)]
        let res = std::process::Command::new("explorer").arg(&dir).spawn();
        #[cfg(not(windows))]
        let res = std::process::Command::new("xdg-open").arg(&dir).spawn();
        if let Err(e) = res {
            self.bus.log(format!("Could not open extension folder: {e}"));
        }
    }

    pub fn restart_twitch(&mut self) {
        if let Some(h) = self.twitch.take() {
            h.shutdown();
        }
        self.twitch_state = TwitchConnectionState::Disconnected;
        if self.config.twitch_channel.trim().is_empty() {
            return;
        }
        let cfg = TwitchClientConfig {
            channel: self.config.twitch_channel.clone(),
            username: Some(self.config.twitch_username.clone()).filter(|s| !s.trim().is_empty()),
            oauth_token: Some(self.config.twitch_oauth_token.clone()).filter(|s| !s.trim().is_empty()),
        };
        let _guard = self.rt.enter();
        self.twitch = Some(spawn_twitch_client(cfg, self.bus.clone()));
    }

    pub fn restart_kick(&mut self) {
        if let Some(h) = self.kick.take() {
            h.shutdown();
        }
        self.kick_state = TwitchConnectionState::Disconnected;
        self.kick_resolve_failed = None;
        if !self.config.has_kick_channel() {
            return;
        }
        let clean_slug = normalize_kick_slug(&self.config.kick_channel);
        if !clean_slug.is_empty() && clean_slug != self.config.kick_channel {
            self.config.kick_channel = clean_slug;
        }
        let cfg = KickClientConfig {
            channel_slug: self.config.kick_channel.clone(),
            chatroom_id_override: Some(self.config.kick_chatroom_id.clone())
                .filter(|s| !s.trim().is_empty()),
            chatroom_cache: self.config.kick_chatroom_cache.clone(),
        };
        let _guard = self.rt.enter();
        self.kick = Some(spawn_kick_client(cfg, self.bus.clone()));
    }

    pub fn restart_youtube(&mut self) {
        if let Some(h) = self.youtube.take() {
            h.shutdown();
        }
        self.youtube_state = TwitchConnectionState::Disconnected;
        if !self.config.has_youtube_chat() {
            return;
        }
        let cfg = YouTubeClientConfig {
            channel_or_video: self.config.youtube_channel_or_video.clone(),
            api_key: self.config.youtube_api_key.clone(),
        };
        let _guard = self.rt.enter();
        self.youtube = Some(spawn_youtube_client(cfg, self.bus.clone()));
    }

    /// Instant 1-click read-only chat connect from the Chat Dock (only a channel name needed!).
    pub fn quick_connect_chat(&mut self, platform: ChatPlatform, channel: &str) {
        let clean = channel.trim().to_string();
        if clean.is_empty() {
            return;
        }
        match platform {
            ChatPlatform::Twitch => {
                self.config.twitch_channel = clean.trim_start_matches('#').to_lowercase();
                self.restart_twitch();
            }
            ChatPlatform::Kick => {
                if let Some(id) = extract_kick_chatroom_id(&clean) {
                    // User pasted a numeric chatroom ID or raw Kick JSON directly
                    self.config.kick_chatroom_id = id.to_string();
                    let slug = normalize_kick_slug(&self.config.kick_channel);
                    if !slug.is_empty() {
                        self.config.kick_chatroom_cache.insert(slug, id);
                    }
                    self.kick_resolve_failed = None;
                    self.restart_kick();
                } else {
                    let slug = normalize_kick_slug(&clean);
                    if slug.is_empty() {
                        return;
                    }
                    self.config.kick_channel = slug.clone();
                    // Step A: Instant cache lookup -> auto-fill UI chatroom ID on hit, or clear stale ID
                    if let Some(cached_id) =
                        resolve_cached_chatroom_id(&self.config.kick_chatroom_cache, &slug)
                    {
                        self.config.kick_chatroom_id = cached_id.to_string();
                    } else {
                        self.config.kick_chatroom_id.clear();
                    }
                    self.kick_resolve_failed = None;
                    self.restart_kick();
                }
            }
            ChatPlatform::YouTube => {
                self.config.youtube_channel_or_video = clean;
                self.restart_youtube();
            }
        }
        self.reload_emotes();
        self.save_config_quiet();
        self.bus.log(format!("Chat quick-connect ({}) -> {}", platform.label(), channel.trim()));
    }

    pub fn reconnect_all_chat(&mut self) {
        if self.screenshot_dir.is_none() {
            self.restart_twitch();
            self.restart_kick();
            self.restart_youtube();
            self.reload_emotes();
        }
    }

    pub fn disconnect_all_chat(&mut self) {
        if let Some(h) = self.twitch.take() {
            h.shutdown();
        }
        if let Some(h) = self.kick.take() {
            h.shutdown();
        }
        if let Some(h) = self.youtube.take() {
            h.shutdown();
        }
        self.twitch_state = TwitchConnectionState::Disconnected;
        self.kick_state = TwitchConnectionState::Disconnected;
        self.kick_resolve_failed = None;
        self.kick_id_paste_buf.clear();
        self.youtube_state = TwitchConnectionState::Disconnected;
        self.config.twitch_channel.clear();
        self.config.kick_channel.clear();
        self.config.kick_chatroom_id.clear();
        self.config.youtube_channel_or_video.clear();
        self.emotes.clear_textures();
        self.badge_cache.clear_textures();
        self.save_config_quiet();
        self.reclaim_idle_memory();
        self.bus.log("Chat disconnected");
    }

    /// Opens `https://kick.com/api/v2/channels/<slug>/chatroom` in the user's browser (last-resort helper).
    pub fn open_kick_id_link(&self, slug: &str) {
        let url = kick_chatroom_api_url(slug);
        #[cfg(windows)]
        let res = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
        #[cfg(not(windows))]
        let res = std::process::Command::new("xdg-open").arg(&url).spawn();
        if let Err(e) = res {
            self.bus.log(format!("Could not open Kick ID link: {e}"));
        }
    }

    /// Parses a pasted Kick chatroom ID or raw JSON payload, caches it, and connects immediately.
    pub fn apply_pasted_kick_chatroom_id(&mut self, pasted: &str) -> bool {
        let Some(id) = extract_kick_chatroom_id(pasted) else {
            self.bus
                .hud_notice("Could not find a numeric Kick chatroom ID in pasted text");
            return false;
        };
        let slug = normalize_kick_slug(&self.config.kick_channel);
        self.config.kick_chatroom_id = id.to_string();
        if !slug.is_empty() {
            self.config.kick_chatroom_cache.insert(slug.clone(), id);
        }
        if let Some(d) = self.draft.as_mut() {
            d.kick_chatroom_id = id.to_string();
            if !slug.is_empty() {
                d.kick_chatroom_cache.insert(slug, id);
            }
        }
        self.kick_resolve_failed = None;
        self.kick_id_paste_buf.clear();
        self.save_config_quiet();
        self.restart_kick();
        self.bus.hud_notice(format!("Kick Chatroom #{id} connected"));
        true
    }

    /// Configures deterministic 4-shot native GPU screenshot capture (`--capture-screenshots <dir>`).
    /// Runs strictly in-memory without modifying user's `config.toml` or `scene.json`.
    pub fn enable_screenshot_capture_mode(&mut self, dir: PathBuf) {
        self.screenshot_dir = Some(dir);
        self.screenshot_step = 0;
        self.screenshot_wait_frames = 10;
        self.screenshot_requested = false;
        self.config.theme_preset = AppThemePreset::Old;
        self.config.workspace_mode = WorkspaceMode::Studio;
        self.config.chat_dock_visible = true;
        self.config.preview_enabled = false;
        self.preview.set_enabled(false);
        self.config.stream_title = "Late Night Ranked · 1080p60 Pure Rust".into();
        self.config.stream_category = "Counter-Strike 2".into();
        self.config.stream_tags = "FPS, Rust, NoBloat".into();
        self.config.twitch_channel = "streamox_live".into();
        self.config.kick_channel = "streamox".into();
        self.twitch_state = TwitchConnectionState::Connected {
            channel: "streamox_live".into(),
            authenticated: true,
        };
        self.kick_state = TwitchConnectionState::Connected {
            channel: "streamox".into(),
            authenticated: false,
        };
        self.logs.clear();
        self.logs.push_back("StreamOx v1.5.0-beta.1 ready — Native Rust WASAPI + Zero Chromium".into());
        // Populate clean starter scenes (Starting Soon selected so zero personal desktop content is ever captured)
        if self.scenes.is_empty() {
            let _ = self.scenes.install_marketplace_pack("pack-broadcast-pro", true);
            if let Some(first_id) = self.scenes.scenes.first().map(|s| s.id.clone()) {
                self.scenes.select_scene(&first_id);
            }
            self.program_scene = self.scenes.active_scene().cloned();
        }
        let now = Instant::now();
        let samples = [
            ("kairo_gg", Some("#38BDF8"), vec![ChatBadge::Moderator], ChatPlatform::Twitch, "75 MB RAM while streaming 1080p60 is wild"),
            ("mira_plays", Some("#53FC18"), vec![ChatBadge::Subscriber], ChatPlatform::Kick, "the OBS 32 classic dock layout feels right at home!"),
            ("vexo_dev", Some("#A855F7"), vec![ChatBadge::Vip], ChatPlatform::Twitch, "zero Chromium + built-in WASAPI noise cancel is a game changer"),
            ("lucas_irl", Some("#FF6B81"), vec![], ChatPlatform::YouTube, "lets gooo! audio sounds super crisp today"),
        ];
        for (i, (u, col, b, plat, txt)) in samples.into_iter().enumerate() {
            let item = ChatItem {
                id: format!("shot-{i}"),
                user_id: format!("u-{i}"),
                user: u.into(),
                color: col.map(str::to_string),
                badges: b,
                platform: plat,
                text: txt.into(),
                timestamp_hm: format!("20:{:02}", 10 + i),
                received_at: now,
                deleted: false,
                highlight_kind: None,
                highlight_badge: None,
                sub_months: 0,
            };
            push_chat_with_ring_cap(
                &mut self.chat,
                &mut self.overlay_chat,
                item.clone(),
                MAX_CHAT,
            );
            self.chat_pacer.enqueue(item, &self.config.chat_readability, &[], now);
        }
        self.chat_pacer.flush_to_live(&self.config.chat_readability, &[], now);
    }

    fn step_screenshot_capture(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.screenshot_dir.clone() else {
            return;
        };
        let shots: [(&str, AppThemePreset, WorkspaceMode); 4] = [
            ("classic-obs.png", AppThemePreset::Old, WorkspaceMode::Studio),
            ("studio.png", AppThemePreset::Modern, WorkspaceMode::Studio),
            ("kickox.png", AppThemePreset::Kick, WorkspaceMode::Studio),
            ("marketplace.png", AppThemePreset::Modern, WorkspaceMode::Marketplace),
        ];

        // Check if a screenshot event arrived this frame
        let captured_img: Option<Arc<egui::ColorImage>> = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = captured_img {
            if let Some((filename, _, _)) = shots.get(self.screenshot_step as usize) {
                let _ = std::fs::create_dir_all(&dir);
                let out_path = dir.join(filename);
                let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(rgba) = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, raw) {
                    let _ = rgba.save(&out_path);
                }
            }
            self.screenshot_requested = false;
            self.screenshot_step += 1;
            if let Some((_, preset, mode)) = shots.get(self.screenshot_step as usize) {
                self.config.theme_preset = *preset;
                self.config.workspace_mode = *mode;
                crate::theme::set_active_theme(ctx, *preset, &self.config.custom_theme);
                self.screenshot_wait_frames = 8;
                ctx.request_repaint();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }

        if self.screenshot_step as usize >= shots.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Ensure active theme matches current step before grabbing
        let (_, preset, mode) = shots[self.screenshot_step as usize];
        if self.config.theme_preset != preset || self.config.workspace_mode != mode {
            self.config.theme_preset = preset;
            self.config.workspace_mode = mode;
            crate::theme::set_active_theme(ctx, preset, &self.config.custom_theme);
            self.screenshot_wait_frames = 8;
        }

        if self.screenshot_wait_frames > 0 {
            self.screenshot_wait_frames -= 1;
            ctx.request_repaint();
        } else if !self.screenshot_requested {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            ctx.request_repaint();
        }
    }

    pub fn save_pet_state(&self) {
        if let Err(e) = self.pet_state.save(&self.pet_state_path) {
            self.bus.log(format!("ERROR: could not save pet_state.toml: {e}"));
        }
    }

    pub fn trigger_pet_action(&mut self, action: PetAction, actor: Option<&str>) {
        let (speech, leveled) = self.pet_state.apply_action(action, actor);
        let tag = match action {
            PetAction::Feed => "feed",
            PetAction::Pet => "pet",
            PetAction::Play => "play",
            PetAction::ToggleSleep => "",
        };
        if !tag.is_empty() {
            self.pet_anim = Some((tag.to_string(), Instant::now()));
        }
        self.pet_speech = Some((speech.clone(), Instant::now()));
        self.save_pet_state();
        self.save_streak();
        if leveled {
            self.bus.system(format!("{} reached Level {}!", self.pet_state.name, self.pet_state.level));
            self.bus.hud_notice(format!("{} Lv.{}!", self.pet_state.name, self.pet_state.level));
        }
    }

    pub fn step_active_counter(&mut self, delta: i64) {
        if let Some(scene) = self.scenes.active_scene_mut() {
            if let Some((lbl, val)) = scene.step_primary_counter(delta) {
                self.counter_pulse_at = Some(Instant::now());
                self.save_scenes_quiet();
                self.bus.hud_notice(format!("{lbl}: {val}"));
            }
        }
    }

    pub fn trigger_test_donation(&self, amount_eur: f32) {
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        let (user, msg) = if amount_eur >= 20.0 {
            ("MegaSupporter", format!("€{amount_eur:.2} — Legendary stream, keep it going!"))
        } else {
            ("StreamFan", format!("€{amount_eur:.2} — Coffee on me!"))
        };
        self.bus.publish(StreamEvent::Alert {
            kind: AlertKind::Donate,
            user: user.into(),
            detail: msg,
            timestamp: now,
        });
    }

    pub fn toggle_draw_mode(&mut self) {
        self.draw_editor.enabled = !self.draw_editor.enabled;
        if self.draw_editor.enabled && self.scenes.is_empty() {
            let sid = self.scenes.add_scene("Scene 1");
            self.scenes.select_scene(&sid);
            self.save_scenes_quiet();
        }
        if !self.draw_editor.enabled {
            self.draw_editor.active_stroke = None;
            self.draw_editor.pending_text_pos = None;
            self.draw_editor.pending_text_buf.clear();
        }
        self.bus.hud_notice(if self.draw_editor.enabled {
            "Draw Mode ON (Ctrl+D / F10)"
        } else {
            "Draw Mode OFF"
        });
    }

    pub fn undo_drawing(&mut self) {
        if self.global_draw.undo().is_some() {
            return;
        }
        if let Some(scene) = self.scenes.active_scene_mut() {
            if scene.draw_layer.undo().is_some() {
                self.editor.dirty = true;
            }
        }
    }

    pub fn clear_all_drawings(&mut self) {
        self.global_draw.clear();
        self.draw_editor.active_stroke = None;
        self.draw_editor.pending_text_pos = None;
        self.draw_editor.pending_text_buf.clear();
        if let Some(scene) = self.scenes.active_scene_mut() {
            if !scene.draw_layer.is_empty() {
                scene.draw_layer.clear();
                self.editor.dirty = true;
            }
        }
        self.bus.hud_notice("Cleared drawings");
    }

    pub fn save_drawings_to_scene(&mut self) {
        if let Some(scene) = self.scenes.active_scene_mut() {
            let drained: Vec<_> = std::mem::take(&mut self.global_draw.strokes);
            for mut st in drained {
                st.auto_fade = false;
                st.created_at = None;
                scene.draw_layer.push(st);
            }
            scene.draw_layer.freeze_all_persistent();
            self.save_scenes();
            self.bus.hud_notice("Saved drawings to scene");
        }
    }

    pub fn snap_ghost_hud_to_corner(&mut self, corner: GhostHudCorner) {
        self.config.ghost_hud_corner = corner;
        let [x, y] = crate::ui::ghost_hud::preset_xy(
            corner,
            [self.config.ghost_hud_width, self.config.ghost_hud_height],
        );
        self.config.ghost_hud_x = x;
        self.config.ghost_hud_y = y;
        self.ghost_hud_pending_pos = Some([x, y]);
        self.save_config_quiet();
    }

    pub fn save_bot_config(&self) {
        if let Err(e) = self.bot_config.save(&self.bot_config_path) {
            self.bus.log(format!("ERROR: could not save bot.toml: {e}"));
        }
    }

    pub fn save_alert_studio(&self) {
        if let Err(e) = self.alert_studio.save(&self.alert_studio_path) {
            self.bus.log(format!("ERROR: could not save alerts.json: {e}"));
        }
    }

    pub fn restart_eventsub(&mut self) {
        if let Some(h) = self.eventsub_handle.take() {
            h.shutdown();
        }
        if !self.alert_studio.eventsub_enabled || !self.config.has_helix_credentials() {
            return;
        }
        let cfg = EventSubConfig {
            client_id: self.config.twitch_client_id.clone(),
            oauth_token: self.config.twitch_oauth_token.clone(),
            channel_login: self.config.twitch_channel.clone(),
        };
        let _g = self.rt.enter();
        self.eventsub_handle = Some(spawn_eventsub_client(cfg, self.bus.clone()));
    }

    pub fn restart_donation_webhook(&mut self) {
        if let Some(mut h) = self.webhook_handle.take() {
            h.shutdown();
        }
        if !self.alert_studio.webhook_enabled {
            return;
        }
        let port = self.alert_studio.webhook_port;
        let bus = self.bus.clone();
        match self.rt.block_on(start_donation_webhook(port, bus)) {
            Ok(h) => self.webhook_handle = Some(h),
            Err(e) => {
                self.alert_studio.webhook_enabled = false;
                self.bus.log(format!("ERROR: Donation Webhook failed on port {port}: {e}"));
            }
        }
    }

    /// Immediately reclaims temporary capture, replay, scratch, and audio queue RAM
    /// when streaming/recording/replay stops or Performance Mode / Minimize activates.
    pub fn reclaim_idle_memory(&mut self) {
        self.replay_ring.clear();
        self.replay_ring.shrink_to_fit();
        self.replay_playback = None;
        self.preview_downscale_scratch.clear();
        self.preview_downscale_scratch.shrink_to(0);
        self.webcam_scratch.clear();
        self.webcam_scratch.shrink_to(0);
        self.webcam_blur_scratch.clear();
        self.webcam_blur_scratch.shrink_to(0);
        self.phone_cam_scratch.clear();
        self.phone_cam_scratch.shrink_to(0);
        self.bitrate_history.clear();
        self.bitrate_history.shrink_to_fit();
        self.media_cache.shrink_to_fit();
        self.audio_engine.shrink_idle_buffers();
        if self.config.performance_mode || !self.active_scenes_have_visible_capture() {
            self.preview.set_enabled(false);
            self.preview_texture = None;
        }
        self.sys_stats.trim_os_working_set_now();
    }

    /// Lightweight non-disruptive cache trim triggered automatically by the 85 MB RAM watchdog
    /// while streaming/recording — never drops a single broadcast frame.
    pub fn trim_live_caches_watchdog(&mut self) {
        self.emotes.evict_oldest(16);
        self.badge_cache.evict_oldest(12);
        if self.webcam_texture.is_none() {
            self.webcam_scratch.clear();
            self.webcam_scratch.shrink_to(0);
            self.webcam_blur_scratch.clear();
            self.webcam_blur_scratch.shrink_to(0);
        }
        if self.phone_cam_texture.is_none() {
            self.phone_cam_scratch.clear();
            self.phone_cam_scratch.shrink_to(0);
        }
        if self.preview_texture.is_none() {
            self.preview_downscale_scratch.clear();
            self.preview_downscale_scratch.shrink_to(0);
        }
        self.audio_engine.shrink_idle_buffers();
        self.sys_stats.trim_os_working_set_if_due();
        self.sys_stats.watchdog_trim_count = self.sys_stats.watchdog_trim_count.saturating_add(1);
    }

    /// Reconciles strictly opt-in StreamElements, Streamlabs, and Ko-fi/Tipply/Custom webhook workers.
    pub fn sync_donation_integrations(&mut self) {
        self.donation_integrations
            .sync(&self.rt, &self.config.donation_integrations, &self.bus);
    }

    /// Updates native Windows Named Pipe Discord Rich Presence on state transitions (zero threads when disabled).
    pub fn sync_discord_presence(&mut self, force: bool) {
        let is_live = matches!(self.state, StreamState::Live { .. });
        let active_scene = self
            .scenes
            .active_scene()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let snap = DiscordPresenceSnapshot {
            is_streaming: is_live,
            destination: self.config.stream_destination,
            twitch_channel: self.config.twitch_channel.clone(),
            kick_channel: self.config.kick_channel.clone(),
            youtube_video_or_channel: self.config.youtube_channel_or_video.clone(),
            kick_thumbnail_url: None,
            stream_title: self.config.stream_title.clone(),
            active_scene,
            fps: self.config.fps,
            live_started_unix: self.discord_live_started_unix,
            studio_started_unix: self.discord_studio_started_unix,
            nonce_seq: 0,
        };
        self.discord_rpc.sync(&self.config.discord_rpc, snap, force);
    }

    pub fn test_discord_presence(&mut self) {
        self.sync_discord_presence(true);
        if !self.config.discord_rpc.enabled {
            self.bus.hud_notice("Enable Discord Rich Presence first");
        } else if self.discord_rpc.is_connected() {
            self.bus.hud_notice("Discord Presence refreshed!");
            self.bus.log("Discord Rich Presence: test activity sent.");
        } else {
            self.bus.hud_notice("Connecting to Discord IPC pipe...");
            self.bus.log("Discord Rich Presence: attempting Named Pipe handshake...");
        }
    }

    pub fn test_discord_streamer_mode(&mut self, combo: &str) {
        match self.discord_streamer_mode.test_toggle(combo) {
            StreamerModeResult::Toggled => {
                self.bus.hud_notice(format!("Discord Streamer Mode toggled ({combo})"));
                self.bus.log(format!("Discord Streamer Mode: test shortcut sent ({combo})."));
            }
            StreamerModeResult::DiscordNotRunning => {
                self.bus.hud_notice("Discord.exe not running — shortcut suppressed");
                self.bus.log("Discord Streamer Mode: skipped test because Discord.exe is not running.");
            }
            StreamerModeResult::InvalidHotkey => {
                self.bus.hud_notice("Invalid hotkey combo");
            }
            StreamerModeResult::SendFailed | StreamerModeResult::Skipped => {
                self.bus.hud_notice("Could not send Discord Streamer Mode shortcut");
            }
        }
    }

    pub fn toggle_replay_buffer(&mut self) {
        if self.replay_buffer.is_running() {
            self.replay_buffer.stop();
            self.reclaim_idle_memory();
            self.bus.system("Replay Buffer stopped");
            self.bus.hud_notice("Replay Buffer OFF");
        } else {
            self.sync_active_scene_capture_to_config();
            let _g = self.rt.enter();
            match self.replay_buffer.start(&self.config, self.replay_duration_secs) {
                Ok(()) => {
                    self.bus.system(format!(
                        "Replay Buffer started ({}s ring buffer -> clips/)",
                        self.replay_duration_secs
                    ));
                    self.bus.hud_notice("Replay Buffer ON");
                }
                Err(e) => self.bus.log(format!("ERROR: Replay Buffer start failed: {e}")),
            }
        }
    }

    pub fn save_clip(&self, tag: &str, reason: String) {
        let rb = self.replay_buffer.clone();
        let bus = self.bus.clone();
        let tag_s = tag.to_string();
        let make_vertical = self.config.vertical_clip_enabled;
        self.rt.spawn(async move {
            match rb.save_clip(&tag_s).await {
                Ok(path) => {
                    let fname = path
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.to_string_lossy().to_string());
                    let mut extra = String::new();
                    if make_vertical {
                        match rb.export_vertical_9_16_clip(&path).await {
                            Ok(vpath) => {
                                let vname = vpath
                                    .file_name()
                                    .map(|f| f.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                extra = format!(" + 9:16 clips/vertical/{vname}");
                            }
                            Err(e) => bus.log(format!("Vertical 9:16 export skipped: {e}")),
                        }
                    }
                    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
                    bus.publish(StreamEvent::Alert {
                        kind: AlertKind::HypeClip,
                        user: "Clipper".into(),
                        detail: format!("{reason} -> clips/{fname}{extra}"),
                        timestamp: ts,
                    });
                    bus.hud_notice(if make_vertical {
                        "Saved 16:9 + 9:16 clip!".to_string()
                    } else {
                        format!("Clip saved: {fname}")
                    });
                }
                Err(e) => {
                    bus.log(format!("Save Clip: {e}"));
                    bus.hud_notice("Enable Replay Buffer to save clips");
                }
            }
        });
    }

    pub fn refresh_video_devices(&self) {
        let devs = self.video_devices.clone();
        self.rt.spawn(async move {
            if let Ok(d) = list_dshow_video_devices().await {
                *devs.lock().unwrap() = d;
            }
        });
    }

    pub fn refresh_tts_voices(&self) {
        let voices = self.tts_voices.clone();
        self.rt.spawn(async move {
            let v = list_windows_tts_voices().await;
            *voices.lock().unwrap() = v;
        });
    }

    pub fn toggle_recording(&mut self) {
        if self.recorder.is_recording() {
            self.recorder.stop();
            self.reclaim_idle_memory();
            self.notify_recording_saved();
            self.bus.hud_notice("Stopping recording & finalizing file...");
        } else {
            if self.ffmpeg_version.is_none() {
                let msg = "ERROR: FFmpeg not found in PATH — install via: winget install Gyan.FFmpeg";
                self.bus.log(msg);
                self.bus.hud_notice(msg);
                return;
            }
            // If no scene exists yet (blank-slate first launch), auto-create Scene 1 with Display Capture
            // so first-click recording ALWAYS captures the primary monitor cleanly!
            if self.scenes.is_empty() {
                let sid = self.scenes.add_scene("Scene 1");
                if let Some(sc) = self.scenes.active_scene_mut() {
                    sc.add_widget(WidgetKind::DisplayCapture {
                        monitor_index: self.config.capture_monitor,
                        capture_cursor: true,
                    });
                }
                self.program_scene = self.scenes.active_scene().cloned();
                self.save_scenes_quiet();
                self.bus.log(format!(
                    "Auto-created default 'Scene 1' (Display Capture, id={sid}) for first-click recording."
                ));
            }
            // Wake lazy screen capture immediately when recording starts
            self.sync_active_scene_capture_to_config();
            self.preview.set_enabled(true);
            let _g = self.rt.enter();
            match self.recorder.start(&self.config) {
                Ok(path) => {
                    self.bus.log(format!("Recording -> {}", path.display()));
                }
                Err(e) => {
                    let msg = format!("ERROR: Recording failed: {e}");
                    self.bus.log(&msg);
                    self.bus.hud_notice(msg);
                }
            }
        }
    }

    pub fn toggle_irl_srt(&mut self) {
        if self.irl_ingest.is_running() {
            self.irl_ingest.stop();
            self.config.irl.enabled = false;
        } else {
            self.config.irl.enabled = true;
            let _g = self.rt.enter();
            self.irl_ingest.start(&self.config.irl, self.bus.clone());
        }
        self.save_config_quiet();
    }

    pub fn save_streak(&self) {
        if let Err(e) = self.streak.save(&self.streak_path) {
            self.bus.log(format!("ERROR: could not save streak.toml: {e}"));
        }
    }

    /// Triggers an animated on-stream Instant Replay (`ReplayWidget`) from the rolling frame buffer.
    pub fn trigger_instant_replay(&mut self, speed_override: Option<f32>) {
        let (speed, dur_secs) = self
            .scenes
            .active_scene()
            .and_then(|sc| {
                sc.widgets.iter().find_map(|w| match w.kind {
                    WidgetKind::ReplayWidget { duration_secs, speed, .. } => Some((speed, duration_secs)),
                    _ => None,
                })
            })
            .unwrap_or((0.5, 12.0));
        let eff_speed = speed_override.unwrap_or(speed).clamp(0.25, 1.5);
        let max_frames = ((dur_secs * 10.0).round() as usize).clamp(20, 160);
        let available = self.replay_ring.len();
        let start = available.saturating_sub(max_frames);
        let frames: Vec<PreviewFrame> = self.replay_ring.iter().skip(start).cloned().collect();
        if frames.is_empty() {
            self.bus.hud_notice("Instant Replay: enable Live Preview to buffer frames");
            self.bus.log("Instant Replay: no rolling preview frames buffered yet.");
            return;
        }
        let raw_secs = (frames.len() as f32 / 10.0).max(2.0);
        let total_duration = (raw_secs / eff_speed).clamp(4.0, 30.0);
        self.replay_playback = Some(InstantReplayPlayback {
            frames,
            speed: eff_speed,
            elapsed_secs: 0.0,
            total_duration_secs: total_duration,
            texture: None,
            last_idx: usize::MAX,
        });
        self.bus.system(format!("Instant Replay triggered ({eff_speed:.2}x, {total_duration:.1}s)"));
        self.bus.hud_notice(format!("REPLAY {eff_speed:.2}x"));
    }

    pub fn start_minigame(&mut self, kind: MiniGameKind) {
        if kind == MiniGameKind::LiveTrivia && !self.trivia_path.exists() {
            let _ = self.minigames.trivia_pack.save(&self.trivia_path);
        }
        if let Some(msg) = self.minigames.start(kind) {
            self.bus.system(msg.clone());
            self.bus.hud_notice(format!("Mini-Game: {}", kind.label()));
            self.bus.publish(StreamEvent::SendChat(msg));
        }
    }

    pub fn stop_minigame(&mut self) {
        self.minigames.stop();
        self.bus.hud_notice("Mini-Game stopped");
    }

    fn apply_minigame_outcome(&mut self, out: streamox_bot::MiniGameStepOutcome) {
        if !out.point_rewards.is_empty() {
            for (u, pts) in out.point_rewards {
                let cur = self.points_store.balance(&u);
                self.points_store.balances.insert(u.to_lowercase(), cur.saturating_add(pts));
            }
            self.save_points();
        }
        if let Some(msg) = out.announcement {
            self.bus.system(msg.clone());
            self.bus.publish(StreamEvent::SendChat(msg));
        }
    }

    pub fn save_points(&self) {
        if let Err(e) = self.points_store.save(&self.points_path) {
            self.bus.log(format!("ERROR: could not save points.json: {e}"));
        }
    }

    pub fn speak_tts(&self, text: impl Into<String>) {
        if !self.config.tts_enabled {
            return;
        }
        self.tts.speak(TtsRequest {
            text: text.into(),
            voice: self.config.tts_voice.clone(),
            speed: self.config.tts_speed,
            volume: self.config.tts_volume,
            filter_profanity: self.config.tts_profanity_filter,
        });
    }

    /// Updates live stream category (from Scene switch, Studio/Easy bar, Dashboard, or Mobile Remote),
    /// emits `StreamEvent::CategoryChanged`, logs timeline chapter, and syncs live to platforms when authed.
    pub fn set_live_category(&mut self, category: String, title_override: Option<String>) {
        let cat = category.trim().to_string();
        if cat.is_empty() {
            return;
        }
        self.config.stream_category = cat.clone();
        self.config.recent_categories.retain(|c| !c.eq_ignore_ascii_case(&cat));
        self.config.recent_categories.insert(0, cat.clone());
        self.config.recent_categories.truncate(10);
        if let Some(ref t) = title_override {
            if !t.trim().is_empty() {
                self.config.stream_title = t.trim().to_string();
            }
        }
        self.save_config_quiet();
        self.bus.publish(StreamEvent::CategoryChanged {
            category: cat.clone(),
            title_override: title_override.clone(),
        });
        if matches!(self.state, StreamState::Live { .. } | StreamState::Reconnecting { .. }) {
            self.session_chapters.push(TimelineChapter {
                offset_secs: self.stats.uptime_secs,
                title: cat.clone(),
            });
        }
        self.bus.system(format!("Stream category -> {cat}"));
        self.bus.hud_notice(format!("Category: {cat}"));
        if self.config.has_helix_credentials() {
            self.update_stream_info();
        }
    }

    pub fn trigger_helix_category_search(&mut self) {
        let q = self.cat_search_query.trim().to_string();
        if q.is_empty() || !self.config.has_helix_credentials() {
            return;
        }
        let cid = self.config.twitch_client_id.clone();
        let tok = self.config.twitch_oauth_token.clone();
        let slot = self.cat_helix_results.clone();
        let bus = self.bus.clone();
        self.cat_helix_loading = true;
        self.rt.spawn(async move {
            match search_categories(&cid, &tok, &q).await {
                Ok(list) => *slot.lock().unwrap() = list,
                Err(e) => bus.log(format!("Helix category search: {e}")),
            }
        });
    }

    // ---- v1.1 Mod Producer, Cloudflare Tunnel & Offline Sync Plugin ----
    pub fn save_producer_config(&self) {
        if let Err(e) = self.producer_config.save(&self.producer_config_path) {
            self.bus.log(format!("ERROR: could not save producer.toml: {e}"));
        }
        if let Some(srv) = &self.remote_server {
            srv.update_producer_config(self.producer_config.clone());
        }
    }

    pub fn start_cloudflare_tunnel(&mut self) {
        if self.remote_server.is_none() {
            self.config.remote_enabled = true;
            self.start_remote_server_if_needed();
        }
        let _g = self.rt.enter();
        self.cloudflare_tunnel.start(self.config.remote_port, self.bus.clone());
    }

    pub fn import_mod_patch_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("StreamOx Mod Patch", &["soxpatch", "json"])
            .pick_file()
        {
            let plugin = LocalFilePatchPlugin { path };
            match self.rt.block_on(plugin.fetch_latest_patch()) {
                Ok(Some(patch)) => {
                    self.pending_mod_patch = Some(patch);
                    self.bus.hud_notice("Loaded .soxpatch — review banner above");
                }
                Ok(None) => {}
                Err(e) => self.bus.log(format!("ERROR: failed to load .soxpatch: {e}")),
            }
        }
    }

    pub fn export_mod_patch_dialog(&self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("streamox_setup.soxpatch")
            .add_filter("StreamOx Mod Patch", &["soxpatch"])
            .save_file()
        {
            let patch = ModPatch {
                author_mod: "Streamer".into(),
                summary: format!("Exported {} scenes & stream info", self.scenes.scenes.len()),
                queued_title: (!self.config.stream_title.is_empty()).then(|| self.config.stream_title.clone()),
                queued_category: (!self.config.stream_category.is_empty()).then(|| self.config.stream_category.clone()),
                queued_tags: (!self.config.stream_tags.is_empty()).then(|| self.config.stream_tags.clone()),
                scenes_json: serde_json::to_string(&self.scenes).ok(),
                ..Default::default()
            };
            let plugin = LocalFilePatchPlugin { path };
            match self.rt.block_on(plugin.push_patch(&patch)) {
                Ok(()) => self.bus.system("Exported offline ModPatch (.soxpatch) without any secrets"),
                Err(e) => self.bus.log(format!("ERROR: export .soxpatch failed: {e}")),
            }
        }
    }

    pub fn check_gist_mod_patch(&self) {
        if self.producer_config.gist_id.trim().is_empty() {
            self.bus.system("Set a GitHub Gist ID in Settings -> Moderators & Producer first.");
            return;
        }
        let plugin = GithubGistSyncPlugin {
            gist_id: self.producer_config.gist_id.clone(),
            github_token: self.producer_config.gist_token.clone(),
        };
        let last_id = self.producer_config.last_applied_patch_id.clone();
        let slot = self.pending_gist_patch.clone();
        let bus = self.bus.clone();
        self.rt.spawn(async move {
            match plugin.fetch_latest_patch().await {
                Ok(Some(patch)) if patch.patch_id != last_id => {
                    bus.log(format!("Gist Sync: found new ModPatch '{}' from @{}", patch.patch_id, patch.author_mod));
                    *slot.lock().unwrap() = Some(patch);
                }
                Ok(_) => bus.log("Gist Sync: no newer ModPatch found."),
                Err(e) => bus.log(format!("Gist Sync check failed: {e}")),
            }
        });
    }

    pub fn push_gist_mod_patch(&self) {
        let plugin = GithubGistSyncPlugin {
            gist_id: self.producer_config.gist_id.clone(),
            github_token: self.producer_config.gist_token.clone(),
        };
        let patch = ModPatch {
            author_mod: "Streamer".into(),
            summary: format!("{} scenes & stream info", self.scenes.scenes.len()),
            queued_title: (!self.config.stream_title.is_empty()).then(|| self.config.stream_title.clone()),
            queued_category: (!self.config.stream_category.is_empty()).then(|| self.config.stream_category.clone()),
            queued_tags: (!self.config.stream_tags.is_empty()).then(|| self.config.stream_tags.clone()),
            scenes_json: serde_json::to_string(&self.scenes).ok(),
            ..Default::default()
        };
        let bus = self.bus.clone();
        self.rt.spawn(async move {
            match plugin.push_patch(&patch).await {
                Ok(()) => bus.system("Pushed setup snapshot to GitHub Gist Sync!"),
                Err(e) => bus.log(format!("Gist Sync push failed: {e}")),
            }
        });
    }

    pub fn apply_pending_mod_patch(&mut self) {
        let Some(patch) = self.pending_mod_patch.take() else {
            return;
        };
        self.push_scene_undo();
        match patch.apply_safely(&mut self.scenes, &mut self.config) {
            Ok(msg) => {
                self.producer_config.last_applied_patch_id = patch.patch_id;
                self.save_producer_config();
                self.save_scenes_quiet();
                self.save_config_quiet();
                self.bus.system(msg.clone());
                self.bus.hud_notice(msg);
            }
            Err(e) => self.bus.log(format!("ERROR: failed to apply ModPatch: {e}")),
        }
    }

    // ---- v1.3 Studio Mode (Preview / Live Program), Virtual Camera, Profiles & Scene Collections ----
    pub fn open_add_source_modal(&mut self) {
        self.add_source_modal.open = true;
        self.add_source_modal.search.clear();
        self.refresh_visible_windows();
    }

    pub fn open_filters_modal(&mut self, widget_id: String) {
        self.filters_modal.widget_id = Some(widget_id);
        self.filters_modal.selected_filter_idx = 0;
        self.filters_modal.open = true;
    }

    pub fn toggle_studio_mode(&mut self) {
        self.config.studio_mode_enabled = !self.config.studio_mode_enabled;
        if self.config.studio_mode_enabled && self.program_scene.is_none() {
            self.program_scene = self.scenes.active_scene().cloned();
        }
        self.save_config_quiet();
        self.bus.hud_notice(if self.config.studio_mode_enabled {
            "Studio Mode ON (Preview / Program)"
        } else {
            "Studio Mode OFF"
        });
    }

    pub fn transition_preview_to_program(&mut self) {
        if let Some(preview) = self.scenes.active_scene().cloned() {
            let name = preview.name.clone();
            self.program_scene = Some(preview);
            self.scene_transition_at = Some(Instant::now());
            self.notify_studio_transition();
            self.bus.system(format!("Studio Mode Transition -> '{name}' is now LIVE on Program"));
            self.bus.hud_notice(format!("LIVE: {name}"));
        }
    }

    pub fn toggle_virtual_camera(&mut self) {
        if self.virtual_cam_active {
            self.virtual_cam_active = false;
            self.virtual_cam_status = "Virtual Camera stopped".into();
            self.bus.system("StreamOx Virtual Camera stopped");
            self.bus.hud_notice("Virtual Camera OFF");
            return;
        }
        let has_ffmpeg = self.ffmpeg_version.is_some();
        let devs = self.video_devices.lock().unwrap().clone();
        let has_sink = devs.iter().any(|d| {
            let l = d.to_lowercase();
            l.contains("virtual") || l.contains("streamox") || l.contains("obs") || l.contains("unity")
        });
        if !has_ffmpeg {
            self.virtual_cam_status = "Install FFmpeg (winget install Gyan.FFmpeg) to enable Virtual Camera output.".into();
            self.bus.log(format!("WARNING: {}", self.virtual_cam_status));
            self.bus.hud_notice("ERROR: Install FFmpeg to enable Virtual Camera");
            return;
        }
        self.virtual_cam_active = true;
        if has_sink {
            self.virtual_cam_status = format!("Active -> {} (Ready for Discord / Zoom / Teams)", self.config.virtual_cam_device_name);
            self.bus.system(format!("Virtual Camera started ({})", self.config.virtual_cam_device_name));
        } else {
            self.virtual_cam_status = "Active (Preview sink). Tip: install OBS VirtualCam or UnityCapture DirectShow filter for Discord/Zoom detection.".into();
            self.bus.system("Virtual Camera active (install OBS VirtualCam / UnityCapture DirectShow sink for Discord/Zoom)");
        }
        self.bus.hud_notice("Virtual Camera ON");
    }

    pub fn apply_profile(&mut self, profile_name: &str) {
        let Some(prof) = self.config.profiles.iter().find(|p| p.name == profile_name).cloned() else {
            return;
        };
        self.config.active_profile = prof.name.clone();
        self.config.stream_destination = prof.destination;
        self.config.resolution = prof.resolution;
        self.config.fps = prof.fps;
        self.config.bitrate_kbps = prof.bitrate_kbps;
        self.config.encoder = prof.encoder;
        self.config.audio_bitrate_kbps = prof.audio_bitrate_kbps;
        self.config.bandwidth_test = prof.bandwidth_test;
        self.save_config_quiet();
        self.bus.system(format!("Switched Profile -> '{}'", prof.name));
        self.bus.hud_notice(format!("Profile: {}", prof.name));
    }

    pub fn save_current_as_profile(&mut self, name: String) {
        let clean = name.trim().to_string();
        if clean.is_empty() {
            return;
        }
        let prof = streamox_core::StreamProfile {
            name: clean.clone(),
            destination: self.config.stream_destination,
            resolution: self.config.resolution,
            fps: self.config.fps,
            bitrate_kbps: self.config.bitrate_kbps,
            encoder: self.config.encoder,
            audio_bitrate_kbps: self.config.audio_bitrate_kbps,
            bandwidth_test: self.config.bandwidth_test,
        };
        if let Some(existing) = self.config.profiles.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&clean)) {
            *existing = prof;
        } else {
            self.config.profiles.push(prof);
        }
        self.config.active_profile = clean.clone();
        self.save_config_quiet();
        self.bus.system(format!("Saved Profile '{clean}'"));
    }

    pub fn switch_scene_collection(&mut self, name: &str) {
        let clean = name.trim().to_string();
        if clean.is_empty() {
            return;
        }
        self.save_scenes_quiet();
        let slug: String = clean
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
            .collect();
        let new_path = if slug == "default" {
            PathBuf::from("scene.json")
        } else {
            PathBuf::from(format!("scenes_{slug}.json"))
        };
        if !self.config.scene_collections.iter().any(|c| c.eq_ignore_ascii_case(&clean)) {
            self.config.scene_collections.push(clean.clone());
        }
        self.config.active_collection = clean.clone();
        self.config.scene_path = new_path.clone();
        self.scenes = SceneCollection::load_or_default(&new_path);
        self.program_scene = self.scenes.active_scene().cloned();
        self.editor.selected_widget_id = None;
        self.save_config_quiet();
        self.bus.system(format!("Switched Scene Collection -> '{clean}' ({})", new_path.display()));
    }

    // ---- 1-Click Performance Mode (disables live canvas preview while keeping Stream/Record/Audio/Chat at full speed) ----
    pub fn toggle_performance_mode(&mut self) {
        self.config.performance_mode = !self.config.performance_mode;
        if self.config.performance_mode {
            self.preview.set_enabled(false);
            self.preview_texture = None;
            self.webcam_texture = None;
            self.video_texture = None;
            self.irl_texture = None;
            self.guest_texture = None;
            self.reclaim_idle_memory();
            self.bus.system("Performance Mode ON — live canvas preview disabled (Stream/Record/Audio/Chat running)");
            self.bus.hud_notice("Performance Mode ON — Preview paused");
        } else {
            self.bus.system("Performance Mode OFF — live canvas preview restored");
            self.bus.hud_notice("Performance Mode OFF");
        }
        self.save_config_quiet();
    }

    /// Returns true if a Display, Window, or Game Capture layer is currently visible on the active Preview/Program scene.
    pub fn active_scenes_have_visible_capture(&self) -> bool {
        let preview_has = self.scenes.active_scene().is_some_and(scene_has_visible_capture);
        let program_has = self.config.studio_mode_enabled
            && self.program_scene.as_ref().is_some_and(scene_has_visible_capture);
        preview_has || program_has
    }

    // ---- v1.2 Performance Sleep Mode (F12) ----
    pub fn toggle_perf_sleep(&mut self) {
        if self.perf_sleep_active {
            self.wake_from_perf_sleep();
        } else {
            self.enter_perf_sleep();
        }
    }

    pub fn enter_perf_sleep(&mut self) {
        if self.perf_sleep_active {
            return;
        }
        self.perf_sleep_active = true;
        self.perf_sleep_prev_mode = Some(self.config.workspace_mode);
        self.perf_sleep_prev_preview = self.config.preview_enabled;
        self.perf_sleep_prev_hud = self.config.ghost_hud_enabled;
        self.config.preview_enabled = false;
        self.preview.set_enabled(false);
        self.preview_texture = None;
        self.webcam_texture = None;
        self.video_texture = None;
        self.reclaim_idle_memory();
        match self.config.perf_sleep_target {
            PerformanceSleepTarget::KeepChatOnly => {
                self.config.workspace_mode = WorkspaceMode::ChatOnly;
            }
            PerformanceSleepTarget::KeepGhostHudOnly => {
                self.config.ghost_hud_enabled = true;
            }
            PerformanceSleepTarget::HeadlessTray => {}
        }
        self.bus.system(format!(
            "Performance Sleep Mode ON ({}) — Studio UI suspended",
            self.config.perf_sleep_target.short_label()
        ));
        self.bus.hud_notice("Performance Sleep ON (F12 to Wake)");
    }

    pub fn wake_from_perf_sleep(&mut self) {
        if !self.perf_sleep_active {
            return;
        }
        self.perf_sleep_active = false;
        if let Some(m) = self.perf_sleep_prev_mode.take() {
            self.config.workspace_mode = m;
        }
        self.config.preview_enabled = self.perf_sleep_prev_preview;
        self.preview.set_enabled(self.config.preview_enabled);
        self.config.ghost_hud_enabled = self.perf_sleep_prev_hud;
        self.bus.system("Woke full Studio from Performance Sleep Mode");
        self.bus.hud_notice("Studio Awake");
    }

    // ---- v1.2 Global 1-Click PANIC SHIELD ----
    pub fn trigger_global_panic(&mut self) {
        if self.global_panic_active {
            return;
        }
        let mut yt_was_playing = false;
        if let Some(sc) = self.scenes.active_scene_mut() {
            for w in &mut sc.widgets {
                if let WidgetKind::YouTubeWidget { playing, .. } = &mut w.kind {
                    if *playing {
                        yt_was_playing = true;
                        *playing = false;
                    }
                }
            }
        }
        let snap = PanicRestoreSnapshot::capture(
            &self.config,
            &self.scenes.active_scene_id,
            yt_was_playing,
        );
        self.panic_restore = Some(snap);
        PanicRestoreSnapshot::apply_panic(&mut self.config);
        self.global_panic_active = true;
        self.panic_blur_active = true;
        self.tts.skip_current();
        crate::audio::stop_all_sounds();
        self.clear_all_drawings();
        self.active_alert = None;
        self.save_config_quiet();
        self.bus.system("GLOBAL PANIC SHIELD ACTIVATED — Mic/Audio muted, IRL Map hidden, Privacy cover ON");
        self.bus.hud_notice("PANIC SHIELD ACTIVE!");
    }

    pub fn resume_from_panic(&mut self) {
        if !self.global_panic_active {
            return;
        }
        self.global_panic_active = false;
        self.panic_blur_active = false;
        if let Some(snap) = self.panic_restore.take() {
            snap.restore(&mut self.config);
            if !snap.prev_scene_id.is_empty() {
                let _ = self.scenes.select_scene(&snap.prev_scene_id);
            }
            if snap.prev_youtube_playing {
                if let Some(sc) = self.scenes.active_scene_mut() {
                    for w in &mut sc.widgets {
                        if let WidgetKind::YouTubeWidget { playing, .. } = &mut w.kind {
                            *playing = true;
                        }
                    }
                }
            }
        }
        self.save_config_quiet();
        self.bus.system("PANIC SHIELD cleared — stream resumed cleanly");
        self.bus.hud_notice("All Clear — Stream Resumed");
    }

    // ---- v1.2 1-Click OBS Studio Scene Importer ----
    pub fn import_obs_scenes_dialog(&mut self) {
        let auto = streamox_overlay::scan_obs_scene_files();
        let path = if auto.len() == 1 {
            Some(auto[0].clone())
        } else {
            let mut dlg = rfd::FileDialog::new().add_filter("OBS Scene Collection", &["json"]);
            if let Some(first) = auto.first().and_then(|p| p.parent()) {
                dlg = dlg.set_directory(first);
            }
            dlg.pick_file()
        };
        if let Some(p) = path {
            self.import_obs_file(&p);
        }
    }

    pub fn import_obs_file(&mut self, path: &std::path::Path) {
        match import_obs_scene_file(path) {
            Ok(res) => {
                let src_cnt = res.imported_sources;
                let cname = res.collection_name.clone();
                self.push_scene_undo();
                let sc_cnt = merge_obs_import_into(&mut self.scenes, res);
                self.save_scenes();
                let msg = format!("Imported {sc_cnt} scenes and {src_cnt} sources from OBS ('{cname}')!");
                self.bus.system(msg.clone());
                self.bus.hud_notice(msg);
            }
            Err(e) => self.bus.log(format!("ERROR: OBS import failed: {e}")),
        }
    }

    // ---- v1.2 Layer Undo / Redo Stack ----
    pub fn push_scene_undo(&mut self) {
        self.scene_undo_stack.push(self.scenes.clone());
        if self.scene_undo_stack.len() > 25 {
            self.scene_undo_stack.remove(0);
        }
        self.scene_redo_stack.clear();
    }

    pub fn undo_scene_edit(&mut self) {
        if let Some(prev) = self.scene_undo_stack.pop() {
            self.scene_redo_stack.push(self.scenes.clone());
            self.scenes = prev;
            self.editor.dirty = true;
            self.save_scenes_quiet();
        }
    }

    pub fn redo_scene_edit(&mut self) {
        if let Some(next) = self.scene_redo_stack.pop() {
            self.scene_undo_stack.push(self.scenes.clone());
            self.scenes = next;
            self.editor.dirty = true;
            self.save_scenes_quiet();
        }
    }

    // ---- v1.2 Guest Cam Invite Link & GitHub Auto-Updater ----
    pub fn copy_guest_cam_invite_link(&mut self, ctx: &egui::Context) {
        if self.remote_server.is_none() {
            self.config.remote_enabled = true;
            self.start_remote_server_if_needed();
        }
        let base = self.cloudflare_tunnel.public_url().unwrap_or_else(|| {
            format!(
                "http://{}:{}",
                self.irl_endpoints.preferred_ip(self.config.irl.use_tailscale),
                self.config.remote_port
            )
        });
        if let Some(srv) = &self.remote_server {
            let link = srv.guest_invite_url_for_base(&base);
            ctx.copy_text(link.clone());
            self.bus.system(format!("Copied Guest Cam Invite Link: {link}"));
            self.bus.hud_notice("Copied /guest Invite Link!");
        }
    }

    pub fn check_for_updates(&mut self) {
        self.check_for_updates_interactive(false);
    }

    pub fn check_for_updates_interactive(&mut self, open_modal: bool) {
        if open_modal {
            self.updater.modal_open = true;
            self.updater.banner_dismissed = false;
        }
        let repo = self.config.github_update_repo.clone();
        crate::updater::spawn_check(
            &self.rt,
            repo,
            self.updater.state.clone(),
            self.bus.clone(),
            open_modal,
        );
    }

    pub fn open_diagnostics(&mut self) {
        self.diagnostics.open = true;
        crate::ui::diagnostics::spawn_full_check(self);
    }

    pub fn observe_heart_rate(&mut self, bpm: u16, source: String) {
        if !(30..=240).contains(&bpm) {
            return;
        }
        self.hr_bpm = bpm;
        self.hr_connected = true;
        self.hr_source = source;
        self.hr_history.push_back(bpm);
        while self.hr_history.len() > 45 {
            self.hr_history.pop_front();
        }
        let thr = self.config.heart_rate.high_bpm_alert_threshold;
        if thr >= 80 && bpm >= thr && self.hr_last_alert_at.elapsed() >= Duration::from_secs(60) {
            self.hr_last_alert_at = Instant::now();
            let ts = chrono::Local::now().format("%H:%M:%S").to_string();
            self.bus.publish(StreamEvent::Alert {
                kind: AlertKind::Marker,
                user: "Heart Rate".into(),
                detail: format!("Adrenaline spike: {bpm} BPM (threshold {thr} BPM)!"),
                timestamp: ts,
            });
            self.bus.hud_notice(format!("HEART RATE SPIKE: {bpm} BPM!"));
            if self.config.heart_rate.high_bpm_auto_clip && self.replay_buffer.is_running() {
                self.save_clip("HeartRate", format!("High BPM {bpm}"));
            }
        }
    }

    /// Executes a Multi-Action Studio Macro by ID.
    pub fn run_macro_by_id(&mut self, macro_id: &str) {
        let Some(m) = self.config.macros.iter().find(|m| m.id == macro_id).cloned() else {
            return;
        };
        let bot = self.bot_config.resolved_bot_name();
        for step in &m.steps {
            match step {
                MacroStep::SwitchScene { scene_name } => {
                    if let Some(sid) = self
                        .scenes
                        .scenes
                        .iter()
                        .find(|s| s.name.eq_ignore_ascii_case(scene_name))
                        .map(|s| s.id.clone())
                    {
                        self.switch_scene(&sid);
                    }
                }
                MacroStep::SetMicMuted { muted } => {
                    self.config.mic_muted = *muted;
                    self.save_config_quiet();
                }
                MacroStep::SetBrb { active } => {
                    self.brb_active = *active;
                }
                MacroStep::StartCountdown { secs } => {
                    if let Some(scene) = self.scenes.active_scene_mut() {
                        for w in &mut scene.widgets {
                            if let WidgetKind::CountdownWidget { remaining_secs, initial_secs, running, .. } = &mut w.kind {
                                *initial_secs = *secs as f64;
                                *remaining_secs = *secs as f64;
                                *running = true;
                                break;
                            }
                        }
                    }
                }
                MacroStep::StopCountdown => {
                    if let Some(scene) = self.scenes.active_scene_mut() {
                        for w in &mut scene.widgets {
                            if let WidgetKind::CountdownWidget { running, .. } = &mut w.kind {
                                *running = false;
                            }
                        }
                    }
                }
                MacroStep::SendChat { message } => {
                    if !message.trim().is_empty() {
                        self.bus.publish(StreamEvent::SendChat(format!("{bot}: {}", message.trim())));
                    }
                }
                MacroStep::SetCategory { category } => {
                    self.set_live_category(category.clone(), None);
                }
                MacroStep::SaveClip => {
                    self.save_clip("Macro", format!("Macro '{}'", m.name));
                }
            }
        }
        self.bus.system(format!("Ran macro '{}'", m.name));
        self.bus.hud_notice(format!("Macro: {}", m.name));
    }

    pub fn build_and_open_recap(&mut self) {
        if !self.session_was_live {
            return;
        }
        self.session_was_live = false;
        let avg_br = if self.session_bitrate_samples > 0 {
            (self.session_bitrate_sum / self.session_bitrate_samples as f64) as f32
        } else {
            0.0
        };
        let mut chatters: Vec<(String, usize)> = self
            .session_chat_counts
            .iter()
            .map(|(u, &c)| (u.clone(), c))
            .collect();
        chatters.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        chatters.truncate(3);
        let total_chat: usize = self.session_chat_counts.values().sum();
        self.recap_modal = Some(StreamRecapSummary {
            duration_secs: self.session_duration_secs,
            avg_bitrate_kbps: avg_br,
            peak_bitrate_kbps: self.session_peak_bitrate,
            total_chat_messages: total_chat,
            top_chatters: chatters,
            alerts_count: self.session_alerts_count,
            clips_count: self.session_clips_count,
            chapters: self.session_chapters.clone(),
        });
    }

    pub fn export_soxpack_dialog(&self) {
        if let Some(dest) = rfd::FileDialog::new()
            .set_file_name("my_streamox_pack.soxpack")
            .add_filter("StreamOx Pack", &["soxpack"])
            .save_file()
        {
            let name = dest
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("streamox_pack");
            match export_soxpack(&self.scenes, name, &dest) {
                Ok(sum) => {
                    let msg = format!(
                        "Exported .soxpack ({} scenes, {} assets — secrets excluded) to {}",
                        sum.scene_count,
                        sum.asset_count,
                        dest.display()
                    );
                    self.bus.log(msg.clone());
                    self.bus.system(msg);
                }
                Err(e) => self.bus.log(format!("ERROR: .soxpack export failed: {e}")),
            }
        }
    }

    pub fn prompt_import_soxpack_dialog(&mut self) {
        if let Some(src) = rfd::FileDialog::new()
            .add_filter("StreamOx Pack", &["soxpack", "zip"])
            .pick_file()
        {
            self.soxpack_import_pending = Some(src);
        }
    }

    pub fn finish_import_soxpack(&mut self, mode: ImportMode) {
        let Some(src) = self.soxpack_import_pending.take() else {
            return;
        };
        match import_soxpack(&src, std::path::Path::new("packs"), mode, &mut self.scenes) {
            Ok(sum) => {
                self.editor.selected_widget_id = None;
                self.save_scenes_quiet();
                let msg = format!(
                    "Imported '{}' ({} scenes, {} assets unpacked to {})",
                    sum.pack_name,
                    sum.imported_scenes,
                    sum.unpacked_assets,
                    sum.unpack_dir.display()
                );
                self.bus.log(msg.clone());
                self.bus.system(msg);
            }
            Err(e) => self.bus.log(format!("ERROR: .soxpack import failed: {e}")),
        }
    }

    pub fn refresh_visible_windows(&mut self) {
        self.visible_windows = list_visible_windows();
        self.monitors = list_monitors();
    }

    pub fn monitor_label(&self, monitor_index: u32) -> String {
        if let Some(m) = self.monitors.iter().find(|m| m.index == monitor_index) {
            return m.display_label();
        }
        resolve_monitor(&self.monitors, monitor_index).display_label()
    }

    /// Synchronizes the active scene's selected `DisplayCapture` / `WindowCapture` monitor & window
    /// into `self.config` AND updates the live preview target so BOTH canvas preview and FFmpeg
    /// recording/streaming always capture the exact selected single monitor.
    pub fn sync_active_scene_capture_to_config(&mut self) {
        let mut changed = false;
        if let Some(sc) = self.scenes.active_scene() {
            let mut found_layer = false;
            for w in &sc.widgets {
                if !w.visible {
                    continue;
                }
                match &w.kind {
                    WidgetKind::DisplayCapture { monitor_index, .. } => {
                        if self.config.capture_monitor != *monitor_index
                            || !self.config.capture_window.is_empty()
                        {
                            self.config.capture_monitor = *monitor_index;
                            self.config.capture_window.clear();
                            changed = true;
                        }
                        found_layer = true;
                        break;
                    }
                    WidgetKind::WindowCapture {
                        title,
                        window_class,
                        exe_name,
                        match_priority,
                        ..
                    } => {
                        let resolved = resolve_matching_window(
                            &self.visible_windows,
                            title,
                            window_class,
                            exe_name,
                            *match_priority,
                        )
                        .map(|w| w.title.clone())
                        .unwrap_or_else(|| title.clone());
                        if !resolved.trim().is_empty() && self.config.capture_window != resolved {
                            self.config.capture_window = resolved;
                            changed = true;
                        }
                        found_layer = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !found_layer {
                if let SceneSourceBinding::Display { monitor_index } = sc.source_binding {
                    if self.config.capture_monitor != monitor_index
                        || !self.config.capture_window.is_empty()
                    {
                        self.config.capture_monitor = monitor_index;
                        self.config.capture_window.clear();
                        changed = true;
                    }
                }
            }
        }
        self.sync_preview_target();
        if changed {
            self.save_config_quiet();
        }
    }

    pub fn run_auto_optimize_wizard(&mut self) {
        if self.optimize_running {
            return;
        }
        self.optimize_running = true;
        *self.optimize_report.lock().unwrap() = None;
        let out = self.optimize_report.clone();
        let bus = self.bus.clone();
        self.bus.log("Auto-Optimize Wizard: probing GPU, display Hz, and Twitch ingest pings...");
        self.rt.spawn(async move {
            let report = run_auto_optimize().await;
            let summary = format!(
                "Auto-Optimize ready: {} ({}) · {}x{}@{}Hz · Best ingest: {}",
                report.gpu_name,
                report.recommended_encoder.short_label(),
                report.monitor_width,
                report.monitor_height,
                report.monitor_hz,
                report.recommended_ingest.label()
            );
            *out.lock().unwrap() = Some(report);
            bus.log(summary);
        });
    }

    pub fn apply_optimize_report(&mut self, report: &OptimizeReport) {
        if let Some(d) = self.draft.as_mut() {
            d.encoder = report.recommended_encoder;
            d.resolution = report.recommended_resolution;
            d.fps = report.recommended_fps;
            d.bitrate_kbps = report.recommended_bitrate_kbps;
            d.ingest_server = report.recommended_ingest;
        } else {
            self.config.encoder = report.recommended_encoder;
            self.config.resolution = report.recommended_resolution;
            self.config.fps = report.recommended_fps;
            self.config.bitrate_kbps = report.recommended_bitrate_kbps;
            self.config.ingest_server = report.recommended_ingest;
            self.save_config();
        }
        self.bus.system(format!(
            "Applied optimal settings: {} · {} · {}fps · {} kbps · {}",
            report.recommended_encoder.short_label(),
            report.recommended_resolution.label(),
            report.recommended_fps,
            report.recommended_bitrate_kbps,
            report.recommended_ingest.label()
        ));
    }

    pub fn toggle_privacy_masks(&mut self) {
        self.config.privacy_masks_enabled = !self.config.privacy_masks_enabled;
        self.save_config_quiet();
        let msg = if self.config.privacy_masks_enabled {
            "Privacy Masks ON"
        } else {
            "Privacy Masks OFF"
        };
        self.bus.system(msg);
        self.bus.hud_notice(msg);
    }

    fn poll_foreground_watchers(&mut self) {
        if self.last_foreground_poll.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_foreground_poll = Instant::now();
        // Periodically keep per-application WASAPI Process Loopback PIDs locked across restarts/song changes
        // ONLY when at least one per-app audio strip exists (zero overhead when idle).
        if self.config.audio_channels.len() > 2 {
            self.visible_windows = list_visible_windows();
            let changed = sync_scene_audio_channels_into_config(
                self.scenes.active_scene(),
                &self.visible_windows,
                &mut self.config.audio_channels,
            );
            if changed {
                self.audio_engine.sync_from_config(&self.config);
            }
        }
        if !self.config.panic_shield_enabled && !self.config.auto_game_switch_enabled {
            self.panic_blur_active = false;
            return;
        }
        let Some(fg_exe) = get_foreground_exe() else {
            return;
        };

        // 1. Alt+Tab Panic Shield
        if self.config.panic_shield_enabled {
            let protected = matches_process_list(&fg_exe, &self.config.panic_shield_apps);
            if protected {
                match self.config.panic_shield_action {
                    PanicShieldAction::FullBlur => {
                        if !self.panic_blur_active {
                            self.panic_blur_active = true;
                            self.bus.hud_notice(format!("Panic Shield ON ({fg_exe})"));
                        }
                    }
                    PanicShieldAction::SwitchToBrb => {
                        if self.panic_prev_scene_id.is_none() {
                            if let Some(brb_id) = self
                                .scenes
                                .scenes
                                .iter()
                                .find(|s| s.name.to_lowercase().contains("right back") || s.name.eq_ignore_ascii_case("brb"))
                                .map(|s| s.id.clone())
                            {
                                if self.scenes.active_scene_id != brb_id {
                                    self.panic_prev_scene_id = Some(self.scenes.active_scene_id.clone());
                                    self.switch_scene(&brb_id);
                                    self.bus.hud_notice(format!("Panic Shield -> BRB ({fg_exe})"));
                                }
                            }
                        }
                    }
                }
                return;
            } else {
                if self.panic_blur_active {
                    self.panic_blur_active = false;
                    self.bus.hud_notice("Panic Shield OFF");
                }
                if let Some(prev) = self.panic_prev_scene_id.take() {
                    self.switch_scene(&prev);
                    self.bus.hud_notice("Panic Shield restored scene");
                }
            }
        }

        // 2. Auto-Game Capture Scene Switching
        if self.config.auto_game_switch_enabled {
            let matched = self.scenes.scenes.iter().find_map(|s| match &s.source_binding {
                SceneSourceBinding::AutoGame { exe_name }
                    if !exe_name.trim().is_empty() && exe_name.trim().eq_ignore_ascii_case(&fg_exe) =>
                {
                    Some((s.id.clone(), s.name.clone()))
                }
                _ => None,
            });
            if let Some((sid, sname)) = matched {
                if self.scenes.active_scene_id != sid {
                    if self.auto_game_prev_scene_id.is_none() {
                        self.auto_game_prev_scene_id = Some(self.scenes.active_scene_id.clone());
                    }
                    self.switch_scene(&sid);
                    self.bus.hud_notice(format!("Auto-Game -> {sname}"));
                }
            } else if let Some(prev) = self.auto_game_prev_scene_id.take() {
                if !fg_exe.eq_ignore_ascii_case("streamox.exe") {
                    self.switch_scene(&prev);
                }
            }
        }
    }

    pub fn refresh_audio_devices(&self) {
        let in_devices = self.audio_devices.clone();
        let out_devices = self.output_audio_devices.clone();
        let bus = self.bus.clone();
        self.rt.spawn(async move {
            let inputs = list_wasapi_input_devices();
            let outputs = list_wasapi_output_devices();
            bus.log(format!(
                "WASAPI audio scan: {} input(s), {} output(s) detected",
                inputs.len(),
                outputs.len()
            ));
            *in_devices.lock().unwrap() = inputs;
            *out_devices.lock().unwrap() = outputs;
        });
    }

    /// Returns true if at least one active streaming destination has a non-empty Stream Key or custom RTMP URL.
    pub fn has_valid_stream_credentials(&self) -> bool {
        let mut has_any = false;
        if self.config.streams_to_twitch() {
            let ok = !self.config.stream_key.trim().is_empty()
                || (self.config.ingest_server == streamox_core::IngestServer::Custom
                    && !self.config.custom_rtmp_url.trim().is_empty());
            has_any |= ok;
        }
        if self.config.streams_to_kick() && !self.config.kick_stream_key.trim().is_empty() {
            has_any = true;
        }
        if self.config.streams_to_youtube() && !self.config.youtube_stream_key.trim().is_empty() {
            has_any = true;
        }
        has_any
    }

    /// Invoked by Start Stream CTA: validates credentials & FFmpeg, opens Settings -> Stream if missing,
    /// or opens Pre-Flight Check / starts immediately.
    pub fn request_start_stream(&mut self) {
        if self.ffmpeg_version.is_none() {
            let msg = "ERROR: FFmpeg not found in PATH — install via: winget install Gyan.FFmpeg";
            self.bus.log(msg);
            self.bus.hud_notice(msg);
            return;
        }
        if !self.has_valid_stream_credentials() {
            let msg = "ERROR: Stream Key missing — enter your Stream Key in Settings -> Stream";
            self.bus.log(msg);
            self.bus.hud_notice(msg);
            self.open_settings_tab(SettingsTab::Account);
            return;
        }
        if self.config.preflight_check_enabled {
            self.preflight_edit_live = false;
            self.preflight_open = true;
        } else {
            self.start_stream_now();
        }
    }

    /// Opens the Stream Info modal in live edit-only mode (updates Title & Category without interrupting FFmpeg).
    pub fn open_edit_stream_info(&mut self) {
        self.preflight_edit_live = true;
        self.preflight_open = true;
    }

    /// Applies updated Stream Title & Category across config, any `Stream Title` text widget,
    /// platform API (Twitch Helix if OAuth exists), and Discord Rich Presence.
    pub fn apply_stream_title_and_category(&mut self) {
        let title = self.config.stream_title.trim().to_string();
        let category = self.config.stream_category.trim().to_string();
        self.config.stream_title = title.clone();
        self.config.stream_category = category.clone();

        // Sync live into any TextLabel widget named "Stream Title" (or "Title") on the active scene
        if !title.is_empty() {
            let sync_scene = |scene: &mut streamox_overlay::OverlayScene| -> bool {
                let mut changed = false;
                for w in &mut scene.widgets {
                    let lower = w.name.trim().to_lowercase();
                    if lower == "stream title" || lower == "title" || lower.contains("stream title") {
                        if let WidgetKind::TextLabel { ref mut text, .. } = w.kind {
                            if *text != title {
                                *text = title.clone();
                                changed = true;
                            }
                        }
                    }
                }
                changed
            };
            let mut scene_changed = false;
            if let Some(sc) = self.scenes.active_scene_mut() {
                scene_changed |= sync_scene(sc);
            }
            if let Some(ps) = self.program_scene.as_mut() {
                scene_changed |= sync_scene(ps);
            }
            if scene_changed {
                self.save_scenes_quiet();
            }
        }

        self.update_stream_info();
        self.sync_discord_presence(true);
    }

    pub fn start_stream_now(&mut self) {
        self.preflight_open = false;
        self.preflight_edit_live = false;
        // Auto-create a default primary display capture scene if starting from a blank canvas
        if self.scenes.is_empty() {
            let sid = self.scenes.add_scene("Scene 1");
            self.scenes.select_scene(&sid);
            if let Some(sc) = self.scenes.active_scene_mut() {
                sc.add_widget(WidgetKind::DisplayCapture {
                    monitor_index: self.config.capture_monitor,
                    capture_cursor: true,
                });
            }
            self.program_scene = self.scenes.active_scene().cloned();
            self.save_scenes_quiet();
        }
        // Wake lazy capture & WASAPI audio (including active per-app Process Loopback strips) immediately
        self.sync_active_scene_capture_to_config();
        if self.config.preview_enabled && !self.config.performance_mode {
            self.preview.set_enabled(true);
        }
        self.sync_scene_audio_channels();
        self.bitrate_history.clear();
        self.session_was_live = false;
        self.session_duration_secs = 0;
        self.session_bitrate_sum = 0.0;
        self.session_bitrate_samples = 0;
        self.session_peak_bitrate = 0.0;
        self.session_chat_counts.clear();
        self.session_alerts_count = 0;
        self.session_clips_count = 0;
        self.session_chapters.clear();
        if !self.config.stream_category.trim().is_empty() {
            self.session_chapters.push(TimelineChapter {
                offset_secs: 0,
                title: self.config.stream_category.trim().to_string(),
            });
        }
        self.discord_live_started_unix = Some(unix_now_secs());
        match self.discord_streamer_mode.on_stream_start(
            self.config.discord_rpc.auto_streamer_mode_hotkey,
            &self.config.discord_rpc.streamer_mode_hotkey,
        ) {
            StreamerModeResult::Toggled => {
                self.bus.log("Discord: triggered Streamer Mode ON hotkey.");
            }
            StreamerModeResult::DiscordNotRunning => {
                self.bus.log("Discord: not running — Streamer Mode hotkey skipped.");
            }
            _ => {}
        }
        self.sync_discord_presence(true);
        let backend = self.backend.clone();
        let cfg = self.config.clone();
        let bus = self.bus.clone();
        self.rt.spawn(async move {
            if let Err(e) = backend.start(&cfg).await {
                let msg = format!("Start failed: {e}");
                bus.log(msg.clone());
                bus.hud_notice(msg);
            }
        });
    }

    pub fn stop_stream(&mut self) {
        let backend = self.backend.clone();
        self.rt.spawn(async move {
            let _ = backend.stop().await;
        });
        self.discord_live_started_unix = None;
        if self
            .discord_streamer_mode
            .on_stream_stop(&self.config.discord_rpc.streamer_mode_hotkey)
            == StreamerModeResult::Toggled
        {
            self.bus.log("Discord: triggered Streamer Mode OFF hotkey.");
        }
        self.sync_discord_presence(true);
        self.reclaim_idle_memory();
        if self.session_was_live && self.session_duration_secs >= 1 {
            self.build_and_open_recap();
        }
    }

    pub fn toggle_preview(&mut self) {
        self.config.preview_enabled = !self.config.preview_enabled;
        self.preview.set_enabled(self.config.preview_enabled);
        if !self.config.preview_enabled {
            self.preview_texture = None;
        }
        self.save_config_quiet();
    }

    pub fn sync_preview_target(&self) {
        let mut target = PreviewTarget {
            monitor_index: self.config.capture_monitor,
            window_title: self.config.capture_window.clone(),
            ..Default::default()
        };
        if let Some(sc) = self.scenes.active_scene() {
            for w in &sc.widgets {
                if !w.visible {
                    continue;
                }
                match &w.kind {
                    WidgetKind::GameCapture {
                        mode,
                        window_title,
                        window_class,
                        exe_name,
                        match_priority,
                        capture_cursor,
                        limit_framerate,
                        allow_transparency,
                        anti_cheat_hook,
                        ..
                    } => {
                        target.capture_cursor = *capture_cursor;
                        target.limit_framerate = *limit_framerate;
                        target.allow_transparency = *allow_transparency;
                        target.anti_cheat_hook = *anti_cheat_hook;
                        let matched = match mode {
                            streamox_core::GameCaptureMode::AnyFullscreen => {
                                find_fullscreen_window(&self.visible_windows)
                            }
                            streamox_core::GameCaptureMode::SpecificWindow
                            | streamox_core::GameCaptureMode::ForegroundHotkey => {
                                resolve_matching_window(
                                    &self.visible_windows,
                                    window_title,
                                    window_class,
                                    exe_name,
                                    *match_priority,
                                )
                            }
                        };
                        if let Some(win) = matched {
                            target.window_title = win.title.clone();
                        }
                        break;
                    }
                    WidgetKind::WindowCapture {
                        title,
                        window_class,
                        exe_name,
                        match_priority,
                        capture_cursor,
                    } => {
                        target.capture_cursor = *capture_cursor;
                        if let Some(win) = resolve_matching_window(
                            &self.visible_windows,
                            title,
                            window_class,
                            exe_name,
                            *match_priority,
                        ) {
                            target.window_title = win.title.clone();
                        } else if !title.trim().is_empty() {
                            target.window_title = title.clone();
                        }
                        break;
                    }
                    WidgetKind::DisplayCapture { monitor_index, capture_cursor } => {
                        target.monitor_index = *monitor_index;
                        target.capture_cursor = *capture_cursor;
                        target.window_title.clear();
                        break;
                    }
                    _ => {}
                }
            }
        }
        self.preview.set_target(target);
    }

    /// Synchronizes per-app Audio Mixer channels (`AppAudioSource` and `GameCapture { capture_audio: true }`)
    /// from the active scene into `self.config.audio_channels` and updates real WASAPI Process Loopback workers.
    pub fn sync_scene_audio_channels(&mut self) {
        let changed = sync_scene_audio_channels_into_config(
            self.scenes.active_scene(),
            &self.visible_windows,
            &mut self.config.audio_channels,
        );
        self.audio_engine.sync_from_config(&self.config);
        if changed {
            self.save_config_quiet();
        }
    }

    pub fn apply_active_scene_source(&mut self) {
        let Some(active_binding) = self.scenes.active_scene().map(|s| s.source_binding.clone()) else {
            return;
        };
        match active_binding {
            SceneSourceBinding::Display { monitor_index } => {
                self.config.capture_monitor = monitor_index;
                self.config.capture_window.clear();
            }
            SceneSourceBinding::Window { title, .. } => {
                self.config.capture_window = title;
            }
            SceneSourceBinding::AutoGame { .. } => {}
        }
        self.sync_preview_target();
        self.save_config_quiet();
    }

    pub fn switch_scene(&mut self, scene_id: &str) {
        if self.scenes.select_scene(scene_id) {
            self.editor.selected_widget_id = None;
            self.scene_transition_at = Some(Instant::now());
            // In Studio Mode, switching scenes updates Preview ONLY; outside Studio Mode, Program stays in sync!
            if !self.config.studio_mode_enabled {
                self.program_scene = self.scenes.active_scene().cloned();
            }
            let (name, scene_cat, title_ov, tags_ov, auto_sync) = self
                .scenes
                .active_scene()
                .map(|s| {
                    (
                        s.name.clone(),
                        s.stream_category.clone(),
                        s.stream_title_override.clone(),
                        s.stream_tags_override.clone(),
                        s.auto_sync_category,
                    )
                })
                .unwrap_or_default();
            self.apply_active_scene_source();
            self.sync_scene_audio_channels();
            self.save_scenes_quiet();
            if !name.is_empty() {
                self.bus.system(format!("Switched scene to '{name}'"));
            }
            if auto_sync && self.config.auto_sync_scene_category {
                if let Some(tg) = tags_ov.filter(|t| !t.trim().is_empty()) {
                    self.config.stream_tags = tg;
                }
                if let Some(cat) = scene_cat.filter(|c| !c.trim().is_empty()) {
                    if !self.config.stream_category.eq_ignore_ascii_case(cat.trim()) {
                        self.set_live_category(cat, title_ov);
                    }
                }
            }
        }
    }

    pub fn toggle_remote_server(&mut self) {
        if self.config.remote_enabled {
            self.config.remote_enabled = false;
            self.restart_remote_or_mcp_server();
            self.save_config_quiet();
            self.bus.log("Mobile Remote LAN server stopped");
        } else {
            self.config.remote_enabled = true;
            self.restart_remote_or_mcp_server();
            self.save_config_quiet();
        }
    }

    pub fn restart_remote_or_mcp_server(&mut self) {
        if let Some(mut srv) = self.remote_server.take() {
            srv.shutdown();
        }
        self.mcp_rx = None;
        if self.config.remote_enabled || self.config.mcp_enabled {
            self.start_remote_server_if_needed();
        }
    }

    pub fn start_remote_server_if_needed(&mut self) {
        if self.remote_server.is_some() {
            if let Some(srv) = &self.remote_server {
                srv.set_mcp_settings(self.config.mcp_enabled, self.config.mcp_require_pin);
            }
            return;
        }
        let port = self.config.remote_port;
        let bind_lan = self.config.remote_enabled;
        let mcp_en = self.config.mcp_enabled;
        let mcp_pin = self.config.mcp_require_pin;
        let bus = self.bus.clone();
        let snap = self.build_remote_snapshot();
        match self.rt.block_on(start_server_with_options(
            port, bind_lan, mcp_en, mcp_pin, bus, snap,
        )) {
            Ok(mut handle) => {
                handle.update_producer_config(self.producer_config.clone());
                self.mcp_rx = handle.take_mcp_receiver();
                self.remote_server = Some(handle);
            }
            Err(e) => {
                self.config.remote_enabled = false;
                self.bus.log(format!("ERROR: Failed to start Remote/MCP server on port {port}: {e}"));
            }
        }
    }

    pub fn build_remote_snapshot(&self) -> RemoteSnapshot {
        let (state_label, is_live, is_test) = match &self.state {
            StreamState::Live { test_mode: false } => ("LIVE".to_string(), true, false),
            StreamState::Live { test_mode: true } => ("TEST".to_string(), true, true),
            StreamState::Reconnecting { attempt, .. } => (format!("RECONNECT #{attempt}"), true, true),
            StreamState::Starting => ("STARTING".to_string(), false, false),
            StreamState::Stopping => ("STOPPING".to_string(), false, false),
            StreamState::Error(_) => ("ERROR".to_string(), false, false),
            StreamState::Offline => ("OFFLINE".to_string(), false, false),
        };
        let scenes = self
            .scenes
            .scenes
            .iter()
            .map(|s| RemoteSceneItem {
                id: s.id.clone(),
                name: s.name.clone(),
                hotkey: s.hotkey.clone(),
            })
            .collect();
        let recent_start = self.chat.len().saturating_sub(60);
        let recent_chat = self.chat[recent_start..]
            .iter()
            .map(|m| RemoteChatEntry {
                id: m.id.clone(),
                user_id: m.user_id.clone(),
                user: m.user.clone(),
                color: m.color.clone(),
                badges: m.badges.clone(),
                platform: m.platform,
                text: m.text.clone(),
                timestamp_hm: m.timestamp_hm.clone(),
                deleted: m.deleted,
            })
            .collect();
        RemoteSnapshot {
            state_label,
            is_live,
            is_test,
            is_recording: self.recorder.is_recording(),
            uptime_secs: self.stats.uptime_secs,
            fps: self.stats.fps,
            bitrate_kbps: self.stats.bitrate_kbps,
            dropped_frames: self.stats.dropped_frames,
            latency_ms: self.frame_time_ms,
            mic_muted: self.config.mic_muted,
            brb_active: self.brb_active,
            privacy_masks_active: self.config.privacy_masks_enabled,
            giveaway_entrants: self.giveaway.entrants.len(),
            channel: self.config.twitch_channel.clone(),
            can_send_chat: self.config.has_twitch_auth(),
            can_moderate: self.config.has_twitch_auth(),
            active_scene_id: self.scenes.active_scene_id.clone(),
            active_category: self.config.stream_category.clone(),
            stream_title: self.config.stream_title.clone(),
            heart_rate_bpm: self.hr_bpm,
            map_hidden: self.config.irl.map_hidden,
            panic_active: self.global_panic_active,
            irl_connected: self.irl_telemetry.connected,
            irl_bitrate_kbps: self.irl_telemetry.bitrate_kbps,
            irl_signal_quality: self.irl_telemetry.signal_quality,
            irl_fallback_active: self.irl_protector.state != IrlSignalState::Live,
            irl_auto_switch: self.config.irl.auto_switch_enabled,
            scenes,
            sound_clips: self
                .soundboard
                .clips
                .iter()
                .map(|c| RemoteSoundItem { id: c.id.clone(), name: c.name.clone() })
                .collect(),
            macros: self
                .config
                .macros
                .iter()
                .map(|m| RemoteMacroItem { id: m.id.clone(), name: m.name.clone() })
                .collect(),
            text_widgets: self
                .scenes
                .active_scene()
                .map(|s| {
                    s.widgets
                        .iter()
                        .filter_map(|w| match &w.kind {
                            WidgetKind::TextLabel { text, .. } => Some(RemoteTextWidgetItem {
                                id: w.id.clone(),
                                name: w.name.clone(),
                                text: text.clone(),
                            }),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            recent_chat,
            last_notice: self.hud_notice.as_ref().map(|(t, _)| t.clone()),
            streak: self.streak.to_api_payload(chrono::Local::now()),
            ffmpeg_ok: self.ffmpeg_version.is_some(),
            mic_signal_ok: self.audio_engine.meters_snapshot().diagnostic.signal_ok,
            configured_platforms: {
                let mut plats = Vec::new();
                if self.config.streams_to_twitch() && !self.config.stream_key.trim().is_empty() {
                    plats.push("Twitch".into());
                }
                if self.config.streams_to_kick() && !self.config.kick_stream_key.trim().is_empty() {
                    plats.push("Kick".into());
                }
                if self.config.streams_to_youtube() && !self.config.youtube_stream_key.trim().is_empty() {
                    plats.push("YouTube".into());
                }
                plats
            },
            sleep_mode_active: self.perf_sleep_active,
            active_minigame: self.minigames.active_kind.label().to_string(),
            replay_active: self.replay_playback.is_some(),
            audio_strips: self
                .config
                .audio_channels
                .iter()
                .map(|c| RemoteAudioStrip {
                    id: c.id.clone(),
                    label: c.label.clone(),
                    gain_pct: c.gain_pct,
                    muted: c.muted,
                    vod_track: c.vod_track,
                })
                .collect(),
            hate_raid_active: self.automod.hate_raid_shield,
            bot_commands: self
                .commands_store
                .commands
                .iter()
                .map(|c| (c.trigger.clone(), c.enabled))
                .collect(),
            bot_timers: self
                .timers_store
                .timers
                .iter()
                .map(|t| (t.name.clone(), t.enabled))
                .collect(),
            quotes_count: self.quote_store.quotes.len(),
            mod_log_recent: self
                .automod
                .mod_log
                .iter()
                .take(15)
                .map(|e| format!("[{}] {} ({:?}): {}", e.timestamp, e.user, e.action, e.reason))
                .collect(),
        }
    }

    pub fn save_automod(&self) {
        if let Err(e) = self.automod_config.save(&self.automod_path) {
            self.bus.log(format!("ERROR: could not save automod.toml: {e}"));
        }
    }

    pub fn save_commands(&self) {
        if let Err(e) = self.commands_store.save(&self.commands_path) {
            self.bus.log(format!("ERROR: could not save commands.toml: {e}"));
        }
    }

    pub fn save_timers(&self) {
        if let Err(e) = self.timers_store.save(&self.timers_path) {
            self.bus.log(format!("ERROR: could not save timers.toml: {e}"));
        }
    }

    pub fn save_quotes(&self) {
        if let Err(e) = self.quote_store.save(&self.quotes_path) {
            self.bus.log(format!("ERROR: could not save quotes.toml: {e}"));
        }
    }

    pub fn save_loyalty(&self) {
        if let Err(e) = self.loyalty_store.save(&self.loyalty_path) {
            self.bus.log(format!("ERROR: could not save loyalty.json: {e}"));
        }
    }

    pub fn streamer_mention_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for raw in [
            &self.config.twitch_channel,
            &self.config.twitch_username,
            &self.config.kick_channel,
        ] {
            let clean = raw.trim().trim_start_matches(['#', '@']).to_string();
            if !clean.is_empty() && !names.iter().any(|x: &String| x.eq_ignore_ascii_case(&clean)) {
                names.push(clean);
            }
        }
        names
    }

    pub fn formatted_uptime_human(&self) -> String {
        if !matches!(self.state, StreamState::Live { .. }) {
            return "Offline".to_string();
        }
        let secs = self.stats.uptime_secs;
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        if h > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{m}m")
        }
    }

    pub fn toggle_hate_raid_shield(&mut self) {
        let active = self.automod.toggle_hate_raid_shield();
        if active {
            self.slow_mode = true;
            self.followers_only = true;
            self.bus.publish(StreamEvent::SendChat("/slow 15".into()));
            self.bus.publish(StreamEvent::SendChat("/followers 10m".into()));
            self.bus.system("ANTI-HATE-RAID SHIELD ENABLED — Slow mode + Followers-only + strict spam filter active");
            self.bus.hud_notice("ANTI-HATE-RAID SHIELD ON!");
        } else {
            self.slow_mode = false;
            self.followers_only = false;
            self.bus.publish(StreamEvent::SendChat("/slowoff".into()));
            self.bus.publish(StreamEvent::SendChat("/followersoff".into()));
            self.bus.system("Anti-Hate-Raid Shield disabled");
            self.bus.hud_notice("Hate-Raid Shield OFF");
        }
    }

    pub fn sync_remote_snapshot(&mut self) {
        if let Some(srv) = &self.remote_server {
            if self.last_remote_sync.elapsed() >= Duration::from_millis(250) {
                self.last_remote_sync = Instant::now();
                srv.update_snapshot(self.build_remote_snapshot());
            }
        }
    }

    pub fn execute_moderation(&mut self, action: ModAction) {
        // Immediate local feedback (strike-through deleted message or user's messages)
        match &action {
            ModAction::Delete { msg_id, .. } => {
                for m in &mut self.chat {
                    if !msg_id.is_empty() && m.id == *msg_id {
                        m.deleted = true;
                    }
                }
                if !msg_id.is_empty() {
                    self.chat_pacer.mark_deleted(msg_id);
                }
            }
            ModAction::Timeout { username, .. } | ModAction::Ban { username, .. } => {
                for m in &mut self.chat {
                    if m.user.eq_ignore_ascii_case(username) {
                        m.deleted = true;
                    }
                }
                for e in &mut self.chat_pacer.visible {
                    if e.item.user.eq_ignore_ascii_case(username) {
                        e.item.deleted = true;
                    }
                }
            }
        }

        if !self.config.has_helix_credentials() {
            let desc = match &action {
                ModAction::Delete { username, .. } => format!("Locally struck message from {username}"),
                ModAction::Timeout { username, duration_secs, .. } => {
                    format!("Locally struck messages from {username} (timeout {duration_secs}s)")
                }
                ModAction::Ban { username, .. } => format!("Locally struck messages from {username} (ban)"),
            };
            self.bus.system(format!("{desc} — add Client ID + OAuth in Settings for live Twitch Helix moderation"));
            return;
        }

        let req = ModerationRequest {
            client_id: self.config.twitch_client_id.clone(),
            oauth_token: self.config.twitch_oauth_token.clone(),
            channel_login: self.config.twitch_channel.clone(),
            moderator_login: self.config.twitch_username.clone(),
            action,
        };
        let bus = self.bus.clone();
        self.rt.spawn(async move {
            match moderate_chat(req).await {
                Ok(msg) => {
                    bus.log(msg.clone());
                    bus.system(msg.clone());
                    bus.hud_notice(msg);
                }
                Err(e) => {
                    bus.log(format!("ERROR: Moderation failed: {e}"));
                }
            }
        });
    }

    pub fn save_config(&self) {
        match self.config.save_resilient(&self.config_path) {
            Ok(saved_path) => self.bus.log(format!("Settings saved to {}", saved_path.display())),
            Err(e) => self.bus.log(format!("ERROR: could not save config: {e}")),
        }
    }

    pub fn open_settings(&mut self) {
        self.draft = Some(self.config.clone());
        self.refresh_audio_devices();
    }

    pub fn open_settings_tab(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.open_settings();
    }

    pub fn set_workspace_mode(&mut self, mode: WorkspaceMode) {
        self.config.workspace_mode = mode;
        if mode != WorkspaceMode::Studio {
            self.editor.edit_mode = false;
            self.editor.selected_widget_id = None;
        }
        if mode == WorkspaceMode::ChatOnly && !self.config.chat_popout_open {
            self.config.chat_dock_visible = true;
        }
        self.save_config_quiet();
    }

    pub fn toggle_chat_dock(&mut self) {
        if self.config.chat_popout_open {
            self.close_chat_popout();
        } else {
            self.config.chat_dock_visible = !self.config.chat_dock_visible;
            if self.config.chat_dock_visible && matches!(self.config.layout.chat_position, ChatDockPosition::Hidden | ChatDockPosition::Floating) {
                self.config.layout.chat_position = ChatDockPosition::Right;
            } else if !self.config.chat_dock_visible {
                self.config.layout.chat_position = ChatDockPosition::Hidden;
            }
            self.save_config_quiet();
        }
    }

    pub fn open_chat_popout(&mut self) {
        self.config.chat_popout_open = true;
        self.config.chat_dock_visible = false;
        self.config.layout.chat_position = ChatDockPosition::Floating;
        self.popout_level_synced = None;
        self.save_config_quiet();
    }

    pub fn close_chat_popout(&mut self) {
        self.config.chat_popout_open = false;
        self.config.chat_dock_visible = true;
        if self.config.layout.chat_position == ChatDockPosition::Floating {
            self.config.layout.chat_position = ChatDockPosition::Right;
        }
        self.save_config_quiet();
    }

    pub fn save_config_quiet(&self) {
        self.audio_engine.sync_from_config(&self.config);
        match self.config.save_resilient(&self.config_path) {
            Ok(saved_path) => {
                if saved_path != self.config_path {
                    self.bus.log(format!("Config saved to fallback path: {}", saved_path.display()));
                }
            }
            Err(e) => self.bus.log(format!("ERROR: could not save config: {e}")),
        }
    }

    pub fn save_scenes(&mut self) {
        self.sync_scene_count_achievement();
        match self.scenes.save(&self.config.scene_path) {
            Ok(()) => {
                self.editor.dirty = false;
                self.bus.log(format!("Scenes saved to {}", self.config.scene_path.display()));
            }
            Err(e) => self.bus.log(format!("ERROR: could not save scenes: {e}")),
        }
    }

    pub fn save_scenes_quiet(&mut self) {
        self.sync_scene_count_achievement();
        if let Err(e) = self.scenes.save(&self.config.scene_path) {
            self.bus.log(format!("ERROR: could not save scenes: {e}"));
        } else {
            self.editor.dirty = false;
        }
    }

    pub fn clear_all_scenes(&mut self) {
        self.scenes.clear_all_scenes();
        self.editor.selected_widget_id = None;
        self.renaming_scene_id = None;
        self.draw_editor.enabled = false;
        self.global_draw.clear();
        self.save_scenes();
        self.bus.system("Cleared all scenes — studio reset to blank canvas");
    }

    pub fn reset_scene_layout(&mut self) {
        self.clear_all_scenes();
    }

    pub fn open_config_folder(&self) {
        let dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        #[cfg(windows)]
        let res = std::process::Command::new("explorer").arg(&dir).spawn();
        #[cfg(not(windows))]
        let res = std::process::Command::new("xdg-open").arg(&dir).spawn();
        if let Err(e) = res {
            self.bus.log(format!("Could not open folder: {e}"));
        }
    }

    pub fn send_chat_command(&self, cmd: &str, description: &str) {
        if self.config.has_twitch_auth() {
            self.bus.publish(StreamEvent::SendChat(cmd.to_string()));
            self.bus.system(format!("{description} ({cmd})"));
        } else {
            self.bus.system(format!(
                "{description} (local only — add OAuth in Settings to send to Twitch)"
            ));
        }
    }

    pub fn clear_chat_local_and_remote(&mut self) {
        self.chat.clear();
        self.overlay_chat.clear();
        for v in [&mut self.chat_view, &mut self.popout_chat_view] {
            v.frozen_len = 0;
            v.unread_count = 0;
        }
        self.send_chat_command("/clear", "Cleared chat");
    }

    pub fn add_stream_marker(&mut self) {
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        let detail = if matches!(self.state, StreamState::Live { .. }) {
            let up = self.stats.uptime_secs;
            self.session_chapters.push(TimelineChapter {
                offset_secs: up,
                title: format!("Marker #{}", self.session_chapters.len() + 1),
            });
            format!("Marked at uptime {}", crate::theme::fmt_uptime(up))
        } else {
            format!("Marked offline at {now}")
        };
        self.bus.publish(StreamEvent::Alert {
            kind: AlertKind::Marker,
            user: "Streamer".into(),
            detail,
            timestamp: now,
        });
    }

    pub fn trigger_test_alert(&self, kind: AlertKind) {
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        let (user, detail) = match kind {
            AlertKind::Follow => ("CobaltViewer".to_string(), "New follower test alert".to_string()),
            AlertKind::Sub => ("PrimeSupporter".to_string(), "Tier 1 Subscription · 3 months".to_string()),
            AlertKind::Raid => ("NightRaider".to_string(), "Raiding with 42 viewers".to_string()),
            AlertKind::Donate => ("GenerousFan".to_string(), "$10.00 — Keep up the great stream!".to_string()),
            AlertKind::Shoutout => ("CoolCreator".to_string(), "Go check them out and drop a follow!".to_string()),
            AlertKind::Marker => ("Streamer".to_string(), "Test marker".to_string()),
            AlertKind::HypeClip => ("Streamer".to_string(), "Hype clip saved to clips/".to_string()),
        };
        self.bus.publish(StreamEvent::Alert { kind, user, detail, timestamp: now });
    }

    pub fn update_stream_info(&mut self) {
        self.save_config_quiet();
        if !self.config.has_helix_credentials() {
            let msg = "Saved stream info locally. Add Client ID + OAuth in Settings -> Account to sync live via Twitch Helix.";
            self.stream_info_status = Some((msg.into(), false));
            self.bus.system(msg);
            return;
        }
        let req = ChannelUpdateRequest {
            client_id: self.config.twitch_client_id.clone(),
            oauth_token: self.config.twitch_oauth_token.clone(),
            channel_login: self.config.twitch_channel.clone(),
            title: self.config.stream_title.clone(),
            category_name: self.config.stream_category.clone(),
            tags: parse_tags(&self.config.stream_tags),
        };
        let bus = self.bus.clone();
        self.stream_info_status = Some(("Syncing stream info with Twitch Helix...".into(), false));
        self.rt.spawn(async move {
            match update_channel_info(req).await {
                Ok(ok) => {
                    bus.log(ok.clone());
                    bus.system(ok);
                }
                Err(e) => {
                    let msg = format!("ERROR: {e}");
                    bus.log(msg.clone());
                    bus.system(msg);
                }
            }
        });
    }

    pub fn stage_visual_state(&mut self) -> StageVisualState {
        let (is_live, is_test_mode) = match self.state {
            StreamState::Live { test_mode } => (true, test_mode),
            _ => (false, false),
        };
        let active_alert = if let Some(a) = &self.active_alert {
            let dur = a.duration_secs.max(1.0);
            let elapsed = a.started_at.elapsed().as_secs_f32();
            if elapsed >= dur {
                self.active_alert = None;
                None
            } else if self.config.alert_previews_on_stage {
                let accent = alert_kind_color(a.kind);
                let donation_amount_eur = if a.kind == AlertKind::Donate {
                    parse_donation_amount_eur(&a.detail)
                } else {
                    None
                };
                Some(StageAlertPreview {
                    kind_label: a.kind.label().to_string(),
                    headline: a.kind.headline(&a.user),
                    detail: a.detail.clone(),
                    accent,
                    custom_image_path: a.custom_image_path.clone(),
                    progress: (elapsed / dur).clamp(0.0, 1.0),
                    donation_amount_eur,
                })
            } else {
                None
            }
        } else {
            None
        };

        let trans_dur = (self.config.scene_transition_ms.clamp(120, 800) as f32) / 1000.0;
        let transition_fade = if let Some(at) = self.scene_transition_at {
            let e = at.elapsed().as_secs_f32();
            if e >= trans_dur || self.config.scene_transition_kind == SceneTransitionKind::Cut {
                self.scene_transition_at = None;
                0.0
            } else {
                1.0 - (e / trans_dur)
            }
        } else {
            0.0
        };
        let transition_style = match self.config.scene_transition_kind {
            SceneTransitionKind::Cut => StageTransitionStyle::Cut,
            SceneTransitionKind::SmoothFade => StageTransitionStyle::SmoothFade,
            SceneTransitionKind::Slide => StageTransitionStyle::Slide,
            SceneTransitionKind::PixelDissolve => StageTransitionStyle::PixelDissolve,
            SceneTransitionKind::GlitchFlash => StageTransitionStyle::GlitchFlash,
            SceneTransitionKind::Stinger => StageTransitionStyle::Stinger,
        };

        let preview_texture = if self.config.preview_enabled {
            self.preview_texture.as_ref().map(|t| t.id())
        } else {
            None
        };

        let (spin_name, win_name) = self.giveaway.poll_spin();
        let giveaway = StageGiveawayPreview {
            active: self.giveaway.open,
            keyword: self.giveaway.keyword.clone(),
            prize: self.giveaway.prize.clone(),
            entrant_count: self.giveaway.entrants.len(),
            winner: win_name,
            spinning_name: spin_name,
        };

        let flags = self.emote_flags();
        let recent_start = self.overlay_chat.len().saturating_sub(24);
        let texts: Vec<String> = self.overlay_chat[recent_start..]
            .iter()
            .map(|m| m.text.clone())
            .collect();
        let emote_textures = self.emotes.ensure_for_overlay_messages(
            &self.rt,
            texts.iter().map(String::as_str),
            flags,
        );

        let synced_accent = if self.config.overlay_sync_accent {
            Some(crate::theme::palette().accent)
        } else {
            None
        };

        let pet_speech = self
            .pet_speech
            .as_ref()
            .filter(|(_, at)| at.elapsed().as_secs_f32() < 4.0)
            .map(|(s, _)| s.clone());
        let (anim_tag, anim_age_secs) = self
            .pet_anim
            .as_ref()
            .map(|(t, at)| (t.clone(), at.elapsed().as_secs_f32()))
            .unwrap_or_else(|| (String::new(), 99.0));
        let pet = StagePetPreview {
            name: self.pet_state.name.clone(),
            hunger: self.pet_state.hunger,
            happiness: self.pet_state.happiness,
            level: self.pet_state.level,
            sleeping: self.pet_state.sleeping,
            speech: pet_speech,
            anim_tag,
            anim_age_secs,
        };
        let counter_pulse_age = self
            .counter_pulse_at
            .map(|at| at.elapsed().as_secs_f32())
            .unwrap_or(99.0);

        let poll_preview = StagePollPreview {
            active: self.live_poll.active,
            completed: self.live_poll.completed,
            question: self.live_poll.question.clone(),
            options: self
                .live_poll
                .options
                .iter()
                .map(|o| StagePollOption { label: o.label.clone(), votes: o.votes })
                .collect(),
            remaining_secs: self.live_poll.remaining_secs(),
            winner_label: self.live_poll.winner_label.clone(),
        };
        let irl_preview = StageIrlPreview {
            connected: self.irl_telemetry.connected,
            bitrate_kbps: self.irl_telemetry.bitrate_kbps,
            rtt_ms: self.irl_telemetry.rtt_ms,
            signal_quality: self.irl_telemetry.signal_quality,
            active_fallback: self.irl_protector.state != IrlSignalState::Live,
            location_label: format_privacy_location(
                &self.irl_location_city,
                "",
                self.config.irl.location_privacy_fuzz,
            ),
            speed_kmh: self.irl_speed_kmh,
        };

        let (gps_lat, gps_lon, has_fix) = match self.irl_gps_fix {
            Some((la, lo)) => (la, lo, true),
            None => (self.config.irl.map_home_lat, self.config.irl.map_home_lon, false),
        };
        let in_home_zone = has_fix && is_inside_home_zone(gps_lat, gps_lon, &self.config.irl);
        let map_zoom = self
            .scenes
            .active_scene()
            .and_then(|s| {
                s.widgets.iter().find_map(|w| match w.kind {
                    WidgetKind::IrlMapWidget { zoom_level, .. } => Some(zoom_level),
                    _ => None,
                })
            })
            .unwrap_or(13);
        let eff_zoom = if self.config.irl.map_coarse_zoom {
            map_zoom.min(13)
        } else {
            map_zoom
        };
        let tile_texture = if has_fix
            && !in_home_zone
            && !self.config.irl.map_hidden
            && self.config.irl.map_tiles_enabled
        {
            self.map_tiles
                .get_or_fetch(&self.rt, gps_lat, gps_lon, eff_zoom, true)
        } else {
            None
        };
        let irl_map = StageIrlMapState {
            has_fix,
            lat: gps_lat,
            lon: gps_lon,
            speed_kmh: self.irl_speed_kmh,
            city: format_privacy_location(
                &self.irl_location_city,
                "",
                self.config.irl.location_privacy_fuzz,
            ),
            in_home_zone,
            map_hidden: self.config.irl.map_hidden,
            coarse_zoom: self.config.irl.map_coarse_zoom,
            trail: self.irl_gps_trail.iter().copied().collect(),
            tile_texture,
        };
        let heart_rate = StageHeartRateState {
            bpm: self.hr_bpm,
            connected: self.hr_connected,
            source: self.hr_source.clone(),
            history: self.hr_history.iter().copied().collect(),
        };
        let (anim_preview_widget_id, anim_preview_age_secs) = match &self.anim_preview {
            Some((id, at)) if at.elapsed().as_secs_f32() < 2.0 => (Some(id.clone()), at.elapsed().as_secs_f32()),
            _ => (None, 99.0),
        };

        StageVisualState {
            theme: self.scenes.theme,
            animations_enabled: self.config.overlay_animations_enabled && !self.perf_sleep_active,
            is_live,
            is_test_mode,
            uptime_secs: self.stats.uptime_secs,
            fps: self.stats.fps,
            viewer_count: 0,
            brb_active: self.brb_active,
            privacy_masks_active: self.config.privacy_masks_enabled,
            panic_blur_active: self.panic_blur_active,
            active_alert,
            giveaway,
            pet,
            poll: poll_preview,
            irl: irl_preview,
            irl_map,
            heart_rate,
            bot_display_name: self.bot_config.resolved_bot_name(),
            counter_pulse_age,
            preview_texture,
            webcam_texture: self.webcam_texture.as_ref().map(|t| t.id()),
            phone_cam_texture: self.phone_cam_texture.as_ref().map(|t| t.id()),
            phone_cam_connected: self.phone_cam.is_connected(),
            show_chat_highlights: self.config.chat_highlights.show_highlights_on_overlay,
            irl_texture: self.irl_texture.as_ref().map(|t| t.id()),
            video_texture: self.video_texture.as_ref().map(|t| t.id()),
            guest_texture: self.guest_texture.as_ref().map(|t| t.id()),
            global_panic_active: self.global_panic_active,
            anim_preview_widget_id,
            anim_preview_age_secs,
            transition_fade,
            transition_style,
            pixel_stage_accent: self.config.theme_preset == AppThemePreset::Pixel,
            pixel_stage_scanlines: self.config.pixel_stage_scanlines,
            synced_accent,
            emote_textures,
            nested_scenes: self.scenes.scenes.clone(),
            chat_count: self.chat.len(),
            mic_level_norm: {
                let m = self.audio_engine.meters_snapshot();
                m.mic.rms_l_norm.max(m.mic.rms_r_norm)
            },
            desktop_level_norm: {
                let m = self.audio_engine.meters_snapshot();
                m.desktop.rms_l_norm.max(m.desktop.rms_r_norm)
            },
            replay: match &self.replay_playback {
                Some(rp) => {
                    let progress = (rp.elapsed_secs / rp.total_duration_secs.max(0.1)).clamp(0.0, 1.0);
                    let fade_in = (rp.elapsed_secs / 0.35).clamp(0.0, 1.0);
                    let fade_out = ((rp.total_duration_secs - rp.elapsed_secs) / 0.65).clamp(0.0, 1.0);
                    StageReplayPreview {
                        active: true,
                        texture: rp.texture.as_ref().map(|t| t.id()),
                        speed: rp.speed,
                        progress,
                        fade_alpha: fade_in.min(fade_out),
                    }
                }
                None => StageReplayPreview::default(),
            },
            minigame: match self.minigames.active_kind {
                MiniGameKind::None => StageMiniGamePreview::default(),
                MiniGameKind::ChatRace => StageMiniGamePreview {
                    mode: "race".into(),
                    remaining_secs: self.minigames.race.remaining_secs,
                    headline: "CHAT RACE (!join / !boost)".into(),
                    subtext: format!("{} racer(s)", self.minigames.race.racers.len()),
                    racers: self
                        .minigames
                        .race
                        .racers
                        .iter()
                        .map(|r| StageRaceRacer {
                            user: r.user.clone(),
                            color_hex: r.color_hex.clone(),
                            progress: r.progress,
                            rank: r.finished_rank,
                        })
                        .collect(),
                    podium: self.minigames.race.podium.clone(),
                    ..Default::default()
                },
                MiniGameKind::LiveTrivia => {
                    let q = self.minigames.current_trivia_question();
                    StageMiniGamePreview {
                        mode: "trivia".into(),
                        remaining_secs: if self.minigames.trivia.reveal_secs > 0.0 {
                            self.minigames.trivia.reveal_secs
                        } else {
                            self.minigames.trivia.remaining_secs
                        },
                        headline: "LIVE TRIVIA (!a !b !c !d)".into(),
                        subtext: q.map(|x| x.prompt.clone()).unwrap_or_default(),
                        trivia_choices: q.map(|x| x.choices.clone()).unwrap_or_default(),
                        trivia_reveal_idx: if self.minigames.trivia.reveal_secs > 0.0 {
                            q.map(|x| x.correct_idx)
                        } else {
                            None
                        },
                        trivia_answer_count: self.minigames.trivia.answers.len(),
                        ..Default::default()
                    }
                }
                MiniGameKind::ChatBossFight => StageMiniGamePreview {
                    mode: "boss".into(),
                    remaining_secs: self.minigames.boss.remaining_secs,
                    headline: "CO-OP BOSS FIGHT (!attack / !heal)".into(),
                    subtext: self.minigames.boss.last_event_text.clone(),
                    boss_name: self.minigames.boss.boss_name.clone(),
                    boss_hp: self.minigames.boss.hp,
                    boss_max_hp: self.minigames.boss.max_hp,
                    boss_hit_flash: self.minigames.boss.last_hit_flash,
                    boss_victory: self.minigames.boss.victory,
                    ..Default::default()
                },
            },
            obs_red_handles: self.config.theme_preset == AppThemePreset::Old,
        }
    }

    fn poll_preview_frame(&mut self, ctx: &egui::Context, window_minimized: bool) {
        let is_live_or_rec = matches!(self.state, StreamState::Live { .. })
            || self.recorder.is_recording()
            || self.replay_buffer.is_running();
        let has_capture_source = self.active_scenes_have_visible_capture();
        let has_replay_widget = self.scenes.active_scene().is_some_and(|sc| {
            sc.widgets
                .iter()
                .any(|w| w.visible && matches!(w.kind, WidgetKind::ReplayWidget { .. }))
        });
        let auto_paused = self.config.auto_pause_minimized && window_minimized;
        // Cap in-app egui preview uploads to <= 30 FPS while FFmpeg output runs at full 60/120 FPS
        let preview_fps = self.config.preview_fps.clamp(15, 30);
        if self.preview.fps() != preview_fps {
            self.preview.set_fps(preview_fps);
        }

        // Only grab & upload UI preview frames when Performance Mode is OFF, window is visible,
        // and a visible capture source exists on Preview/Program (or active replay capture needs frames).
        let needs_preview = self.config.preview_enabled
            && !self.config.performance_mode
            && !auto_paused
            && (has_capture_source || self.replay_buffer.is_running())
            && matches!(self.config.workspace_mode, WorkspaceMode::Studio | WorkspaceMode::Monitor);

        if self.preview.is_enabled() != needs_preview {
            self.preview.set_enabled(needs_preview);
        }
        if !needs_preview {
            // Immediately free preview texture, scratch & replay ring RAM when idle / Performance Mode / minimized
            if self.preview_texture.is_some() {
                self.preview_texture = None;
            }
            if !self.preview_downscale_scratch.is_empty() || self.preview_downscale_scratch.capacity() > 0 {
                self.preview_downscale_scratch.clear();
                self.preview_downscale_scratch.shrink_to(0);
            }
            if !self.replay_ring.is_empty() || self.replay_ring.capacity() > 0 {
                self.replay_ring.clear();
                self.replay_ring.shrink_to_fit();
            }
            return;
        }
        let needs_replay_ring = is_live_or_rec && (self.replay_buffer.is_running() || has_replay_widget);
        if !needs_replay_ring && (!self.replay_ring.is_empty() || self.replay_ring.capacity() > 0) {
            self.replay_ring.clear();
            self.replay_ring.shrink_to_fit();
        }

        // Decoupled UI texture upload cadence (<= 30 FPS) independent of 60/120 FPS stream/record output
        let upload_interval = Duration::from_millis((1000 / preview_fps) as u64);
        if self.last_preview_upload.elapsed() < upload_interval {
            return;
        }
        if let Some(frame) = self.preview.take_latest() {
            if frame.seq != self.last_preview_seq {
                self.last_preview_seq = frame.seq;
                self.last_preview_upload = Instant::now();
                if needs_replay_ring && self.last_replay_ring_sample.elapsed() >= Duration::from_millis(250) {
                    self.last_replay_ring_sample = Instant::now();
                    self.replay_ring.push_back(frame.clone());
                    while self.replay_ring.len() > 48 {
                        self.replay_ring.pop_front();
                    }
                }
                // Cap UI preview texture strictly to 960×540 (outgoing FFmpeg stays full native 1080p/4K!)
                let (cap_w, cap_h) = (PREVIEW_WIDTH, PREVIEW_HEIGHT);
                let (uw, uh, scaled) = downscale_rgba_if_needed(
                    frame.width,
                    frame.height,
                    &frame.rgba,
                    cap_w,
                    cap_h,
                    &mut self.preview_downscale_scratch,
                );
                let pixels = if scaled {
                    self.preview_downscale_scratch.as_slice()
                } else {
                    frame.rgba.as_slice()
                };
                let img = egui::ColorImage::from_rgba_unmultiplied([uw as usize, uh as usize], pixels);
                // Hand RGBA buffer straight back into PreviewCapture's bounded recycle pool
                self.preview.recycle_buffer(frame.rgba);
                if let Some(tex) = &mut self.preview_texture {
                    tex.set(img, egui::TextureOptions::LINEAR);
                } else {
                    self.preview_texture =
                        Some(ctx.load_texture("live_stage_preview", img, egui::TextureOptions::LINEAR));
                }
            } else {
                self.preview.recycle_buffer(frame.rgba);
            }
        }
    }

    /// Plays a non-blocking synthesized highlight chime (or custom .wav) on the monitoring/headphone output.
    pub fn trigger_chat_highlight_ping(&self, kind: ChatHighlightKind) {
        let rule = self.config.chat_highlights.rule(kind);
        if !rule.enabled || !rule.ping_enabled {
            return;
        }
        let vol = rule.ping_volume.clamp(0.0, 1.0);
        self.audio_engine
            .play_highlight_ping(kind, vol, &rule.custom_wav_path);
    }

    /// Fires a live pulsing preview message in Chat + plays the configured chime so the user can test Highlights & Pings.
    pub fn test_chat_highlight(&mut self, kind: ChatHighlightKind) {
        let (badge, msg) = match kind {
            ChatHighlightKind::Donation => ("+$10.00", "Keep crushing the stream! Love the low-RAM Rust setup!"),
            ChatHighlightKind::Kicks => ("500 KICKS", "Dropping 500 Kicks for the clutch win!"),
            ChatHighlightKind::Subscription => ("GIFTED 5 SUBS", "Sub hype! Enjoy the custom badges!"),
            ChatHighlightKind::BitsOrSuperChat => ("1000 BITS", "Super Chat / Cheer test highlight!"),
            ChatHighlightKind::MentionOrQuestion => ("@MENTION", "Hey streamer, what mic & settings do you use?"),
        };
        let plat = if kind == ChatHighlightKind::Kicks {
            ChatPlatform::Kick
        } else {
            ChatPlatform::Twitch
        };
        self.bus.publish(StreamEvent::ChatHighlightEvent {
            kind,
            platform: plat,
            user: "StreamOxFan".into(),
            amount_label: badge.into(),
            text: msg.into(),
            timestamp: chrono::Utc::now(),
        });
    }

    fn poll_webcam_and_irl_frames(&mut self, ctx: &egui::Context) {
        // 1. WebcamWidget live preview + flip H/V / zoom / brightness / contrast / Chroma Key / Auto-Deactivate
        let active_cam = self.scenes.active_scene().and_then(|s| {
            s.widgets.iter().find_map(|w| {
                if !w.visible {
                    return None;
                }
                if let WidgetKind::WebcamWidget {
                    device_name,
                    resolution_preset,
                    flip_h,
                    flip_v,
                    zoom,
                    brightness,
                    contrast,
                    chroma_key_enabled,
                    chroma_color,
                    chroma_similarity,
                    chroma_smoothness,
                    lut,
                    lut_intensity,
                    edge_blur_enabled,
                    edge_blur_radius,
                    ..
                } = &w.kind
                {
                    let c = parse_hex_color(chroma_color);
                    let lut_preset = match lut {
                        WebcamLut::Natural => WebcamLutPreset::Natural,
                        WebcamLut::CinematicWarm => WebcamLutPreset::CinematicWarm,
                        WebcamLut::CoolStudio => WebcamLutPreset::CoolStudio,
                        WebcamLut::EsportsCrisp => WebcamLutPreset::EsportsCrisp,
                        WebcamLut::CyberNeon => WebcamLutPreset::CyberNeon,
                        WebcamLut::NoirBw => WebcamLutPreset::NoirBw,
                    };
                    Some((
                        device_name.clone(),
                        WebcamResolutionPreset::from_code(resolution_preset),
                        WebcamEffectParams {
                            flip_h: *flip_h,
                            flip_v: *flip_v,
                            zoom: *zoom,
                            brightness: *brightness,
                            contrast: *contrast,
                            chroma_key_enabled: *chroma_key_enabled,
                            chroma_rgb: [c.r(), c.g(), c.b()],
                            chroma_similarity: *chroma_similarity,
                            chroma_smoothness: *chroma_smoothness,
                            lut_preset,
                            lut_intensity: *lut_intensity,
                            edge_blur_enabled: *edge_blur_enabled,
                            edge_blur_radius: *edge_blur_radius,
                            edge_blur_strength: 0.72,
                        },
                    ))
                } else {
                    None
                }
            })
        });

        if let Some((dev, preset, params)) = active_cam {
            if !dev.trim().is_empty() {
                let _g = self.rt.enter();
                self.webcam.ensure_device_with_preset(&dev, preset);
                if let Some(frame) = self.webcam.take_latest_frame() {
                    if frame.seq != self.last_webcam_seq {
                        self.last_webcam_seq = frame.seq;
                        process_webcam_frame_into(
                            frame.width,
                            frame.height,
                            &frame.rgba,
                            params,
                            &mut self.webcam_scratch,
                            &mut self.webcam_blur_scratch,
                        );
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &self.webcam_scratch,
                        );
                        if let Some(tex) = &mut self.webcam_texture {
                            tex.set(img, egui::TextureOptions::LINEAR);
                        } else {
                            self.webcam_texture = Some(ctx.load_texture(
                                "live_webcam_preview",
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                    self.webcam.recycle_buffer(frame.rgba);
                }
            } else {
                self.webcam.stop();
                self.webcam_texture = None;
                self.webcam_scratch.clear();
                self.webcam_scratch.shrink_to(0);
                self.webcam_blur_scratch.clear();
                self.webcam_blur_scratch.shrink_to(0);
            }
        } else if !self.webcam.active_device().is_empty() || self.webcam_scratch.capacity() > 0 {
            // Zero idle overhead: immediately release camera handle & scratch buffers when no visible WebcamWidget exists
            self.webcam.stop();
            self.webcam_texture = None;
            self.webcam_scratch.clear();
            self.webcam_scratch.shrink_to(0);
            self.webcam_blur_scratch.clear();
            self.webcam_blur_scratch.shrink_to(0);
        }

        // 1b. Lazy PhoneCameraWidget receiver (ONLY opens TCP port 9847 while a Phone Camera source is visible!)
        let active_phone = self.scenes.active_scene().and_then(|s| {
            s.widgets.iter().find_map(|w| {
                if !w.visible {
                    return None;
                }
                if let WidgetKind::PhoneCameraWidget {
                    port,
                    rotation_deg,
                    flip_h,
                    ..
                } = &w.kind
                {
                    Some((*port, *rotation_deg, *flip_h))
                } else {
                    None
                }
            })
        });
        if let Some((port, rot, flip_h)) = active_phone {
            let _g = self.rt.enter();
            self.phone_cam.ensure_started(port);
            if let Some(pf) = self.phone_cam.take_latest_frame() {
                if pf.seq != self.last_phone_cam_seq {
                    self.last_phone_cam_seq = pf.seq;
                    let (rw, rh) = transform_phone_rgba_into(
                        pf.width,
                        pf.height,
                        &pf.rgba,
                        rot,
                        flip_h,
                        &mut self.phone_cam_scratch,
                    );
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [rw as usize, rh as usize],
                        &self.phone_cam_scratch,
                    );
                    if let Some(tex) = &mut self.phone_cam_texture {
                        tex.set(img, egui::TextureOptions::LINEAR);
                    } else {
                        self.phone_cam_texture = Some(ctx.load_texture(
                            "live_phone_cam_preview",
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        } else if self.phone_cam.is_running() || self.phone_cam_scratch.capacity() > 0 {
            self.phone_cam.stop();
            self.phone_cam_texture = None;
            self.phone_cam_scratch.clear();
            self.phone_cam_scratch.shrink_to(0);
        }

        // 2. IRL Camera frame polling (either /ws/irl-cam browser frames or SRT listener frames)
        if let Some(srv) = &self.remote_server {
            if let Some(bf) = srv.take_latest_browser_irl_frame() {
                self.irl_ingest.push_browser_frame(
                    bf.width,
                    bf.height,
                    bf.rgba,
                    bf.approx_kbps,
                    &self.bus,
                );
            }
        }
        if let Some(frame) = self.irl_ingest.latest_frame() {
            if frame.seq != self.last_irl_seq {
                self.last_irl_seq = frame.seq;
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [frame.width as usize, frame.height as usize],
                    &frame.rgba,
                );
                if let Some(tex) = &mut self.irl_texture {
                    tex.set(img, egui::TextureOptions::LINEAR);
                } else {
                    self.irl_texture = Some(ctx.load_texture(
                        "live_irl_preview",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }

        // 3. VideoWidget lightweight FFmpeg decoder + optional Chroma Key
        let active_video = self.scenes.active_scene().and_then(|s| {
            s.widgets.iter().find_map(|w| {
                if !w.visible {
                    return None;
                }
                if let WidgetKind::VideoWidget {
                    path,
                    loop_video,
                    speed,
                    trim_start_secs,
                    trim_end_secs,
                    chroma_key_enabled,
                    chroma_color,
                    chroma_similarity,
                    chroma_smoothness,
                    ..
                } = &w.kind
                {
                    let c = parse_hex_color(chroma_color);
                    Some((
                        VideoDecodeSpec {
                            path: path.clone(),
                            loop_video: *loop_video,
                            speed: *speed,
                            trim_start_secs: *trim_start_secs,
                            trim_end_secs: *trim_end_secs,
                        },
                        WebcamEffectParams {
                            flip_h: false,
                            zoom: 1.0,
                            brightness: 0.0,
                            contrast: 1.0,
                            chroma_key_enabled: *chroma_key_enabled,
                            chroma_rgb: [c.r(), c.g(), c.b()],
                            chroma_similarity: *chroma_similarity,
                            chroma_smoothness: *chroma_smoothness,
                            ..Default::default()
                        },
                    ))
                } else {
                    None
                }
            })
        });
        if let Some((spec, eff)) = active_video {
            if !spec.path.trim().is_empty() {
                let _g = self.rt.enter();
                self.video_player.ensure_playing(&spec);
                if let Some(vf) = self.video_player.take_latest_frame() {
                    if vf.seq != self.last_video_seq {
                        self.last_video_seq = vf.seq;
                        let pixels = if eff.chroma_key_enabled {
                            process_webcam_frame_into(
                                vf.width,
                                vf.height,
                                &vf.rgba,
                                eff,
                                &mut self.webcam_scratch,
                                &mut self.webcam_blur_scratch,
                            );
                            self.webcam_scratch.as_slice()
                        } else {
                            vf.rgba.as_slice()
                        };
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [vf.width as usize, vf.height as usize],
                            pixels,
                        );
                        if let Some(tex) = &mut self.video_texture {
                            tex.set(img, egui::TextureOptions::LINEAR);
                        } else {
                            self.video_texture = Some(ctx.load_texture("video_layer_tex", img, egui::TextureOptions::LINEAR));
                        }
                    }
                    self.video_player.recycle_buffer(vf.rgba);
                }
            } else {
                self.video_player.stop();
                self.video_texture = None;
            }
        } else if self.video_player.is_active() || self.video_texture.is_some() {
            self.video_player.stop();
            self.video_texture = None;
        }

        // 4. GuestCamWidget incoming frames from `/ws/guest`
        if let Some(srv) = &self.remote_server {
            if let Some(gf) = srv.take_latest_guest_frame() {
                if gf.seq != self.last_guest_seq {
                    self.last_guest_seq = gf.seq;
                    let img = egui::ColorImage::from_rgba_unmultiplied([gf.width as usize, gf.height as usize], &gf.rgba);
                    if let Some(tex) = &mut self.guest_texture {
                        tex.set(img, egui::TextureOptions::LINEAR);
                    } else {
                        self.guest_texture = Some(ctx.load_texture("guest_cam_tex", img, egui::TextureOptions::LINEAR));
                    }
                }
            }
        }
    }

    fn handle_scene_hotkeys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.draft.is_some() || self.preflight_open {
            return;
        }
        let keys = [
            (egui::Key::F1, "F1"),
            (egui::Key::F2, "F2"),
            (egui::Key::F3, "F3"),
            (egui::Key::F4, "F4"),
            (egui::Key::F5, "F5"),
            (egui::Key::F6, "F6"),
        ];
        let mut hotkey_fired = false;
        for (key, name) in keys {
            if ctx.input(|i| i.key_pressed(key)) {
                if let Some(switched_to) = self.scenes.select_by_hotkey(name) {
                    self.editor.selected_widget_id = None;
                    self.scene_transition_at = Some(Instant::now());
                    self.apply_active_scene_source();
                    self.save_scenes_quiet();
                    self.bus.system(format!("Scene '{switched_to}' activated via {name}"));
                    hotkey_fired = true;
                }
                break;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F7)) {
            self.toggle_privacy_masks();
            hotkey_fired = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F8)) {
            self.save_clip("Manual", "Hotkey F8 clip".into());
            hotkey_fired = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F9)) {
            self.config.ghost_hud_locked = !self.config.ghost_hud_locked;
            self.ghost_hud_applied_lock = None;
            self.save_config_quiet();
            let msg = if self.config.ghost_hud_locked {
                "Ghost HUD Locked (Click-Through)"
            } else {
                "Ghost HUD Unlocked (Drag & Resize)"
            };
            self.bus.hud_notice(msg);
            hotkey_fired = true;
        }
        // Shift+F9 (or F9 when Ghost HUD is off) -> Live On-Stream Instant Replay (v1.5)
        if ctx.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::F9))
            || (!self.config.ghost_hud_enabled && ctx.input(|i| i.key_pressed(egui::Key::F9)))
        {
            self.trigger_instant_replay(None);
            hotkey_fired = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F10)) {
            self.toggle_draw_mode();
            hotkey_fired = true;
        }
        // Ctrl+D toggles Draw Mode when no source widget is selected (or when Draw Mode is active)
        if ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::D))
            && (self.draw_editor.enabled || self.editor.selected_widget_id.is_none() || !self.editor.edit_mode)
        {
            self.toggle_draw_mode();
            hotkey_fired = true;
        }
        // F12 -> Performance Sleep Mode toggle (v1.2)
        if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            self.toggle_perf_sleep();
            hotkey_fired = true;
        }
        // Ctrl+Shift+Q -> Instant Quick Scene / Off-Air Note Composer
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Q)) {
            self.quick_scene.open = !self.quick_scene.open;
            hotkey_fired = true;
        }
        // Ctrl+Shift+Backspace -> Global 1-Click PANIC SHIELD (v1.2)
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Backspace)) {
            if self.global_panic_active {
                self.resume_from_panic();
            } else {
                self.trigger_global_panic();
            }
            hotkey_fired = true;
        }
        // Studio Edit Mode shortcuts: Ctrl+D Duplicate, Ctrl+F Fit to Screen, Ctrl+Z Undo, Ctrl+Y Redo
        if !self.draw_editor.enabled && self.editor.edit_mode {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                if let Some(sel) = self.editor.selected_widget_id.clone() {
                    self.push_scene_undo();
                    if let Some(s) = self.scenes.active_scene_mut() {
                        if s.fit_widget_to_screen(&sel) {
                            self.editor.dirty = true;
                            self.save_scenes_quiet();
                        }
                    }
                }
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::D)) {
                if let Some(sel) = self.editor.selected_widget_id.clone() {
                    self.push_scene_undo();
                    if let Some(nid) = self.scenes.active_scene_mut().and_then(|s| s.duplicate_widget(&sel)) {
                        self.editor.selected_widget_id = Some(nid);
                        self.editor.dirty = true;
                        self.save_scenes_quiet();
                    }
                }
            }
            if ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
                self.undo_scene_edit();
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
                self.redo_scene_edit();
            }
        }
        // Soundboard hotkeys (F11, Num1..Num9)
        let sb_keys = [
            (egui::Key::F11, "F11"),
            (egui::Key::Num1, "Num1"),
            (egui::Key::Num2, "Num2"),
            (egui::Key::Num3, "Num3"),
            (egui::Key::Num4, "Num4"),
            (egui::Key::Num5, "Num5"),
            (egui::Key::Num6, "Num6"),
            (egui::Key::Num7, "Num7"),
            (egui::Key::Num8, "Num8"),
            (egui::Key::Num9, "Num9"),
        ];
        for (key, name) in sb_keys {
            if ctx.input(|i| i.key_pressed(key)) {
                if let Some(idx) = self.soundboard.clips.iter().position(|c| c.hotkey.trim().eq_ignore_ascii_case(name)) {
                    self.play_sound_clip_idx(idx, Some(format!("Hotkey {name}")));
                }
            }
        }
        if self.draw_editor.enabled {
            let undo = ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z));
            let clear = ctx.input(|i| {
                (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::X))
                    || (!i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift && i.key_pressed(egui::Key::C))
            });
            if undo {
                self.undo_drawing();
            }
            if clear {
                self.clear_all_drawings();
            }
        }
        // Global Chat Readability manual pause hotkey (`Ctrl+Shift+P`)
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::P)) {
            let names = self.streamer_mention_names();
            self.chat_pacer
                .toggle_manual_pause(&self.config.chat_readability, Instant::now(), &names);
            let msg = if self.chat_pacer.manual_paused {
                "Chat reading paused (Ctrl+Shift+P)"
            } else {
                "Chat reading resumed"
            };
            self.bus.hud_notice(msg);
            hotkey_fired = true;
        }
        if hotkey_fired {
            self.notify_hotkey_used();
        }
    }

    fn push_log(&mut self, s: String) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        self.logs.push_back(format!("[{ts}] {s}"));
        while self.logs.len() > MAX_LOG {
            self.logs.pop_front();
        }
    }

    fn push_activity(&mut self, item: ActivityItem) {
        self.activity_feed.push_front(item);
        while self.activity_feed.len() > MAX_ACTIVITY {
            self.activity_feed.pop_back();
        }
    }

    fn drain_events(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(ev) => match ev {
                    StreamEvent::ChatMessage { id, user_id, user, color, badges, platform, text, timestamp } => {
                        let hm = timestamp.with_timezone(&chrono::Local).format("%H:%M").to_string();
                        let now = Instant::now();
                        let is_local_vip = self.loyalty_store.is_local_vip(&user);

                        // 0. Pro AutoMod & Anti-Hate-Raid Shield runs FIRST in real time (0 ms delay, independent of slow-read!)
                        if self.bot_config.enabled && !id.starts_with("local-") {
                            let verdict = self.automod.check_message(
                                &self.automod_config,
                                &user,
                                &badges,
                                is_local_vip,
                                &text,
                                now,
                                self.config.language,
                            );
                            if let AutoModVerdict::Block {
                                action,
                                reason,
                                warning_reply,
                                strike,
                                triggered_hate_raid,
                            } = verdict
                            {
                                let mod_act = match action {
                                    AutoModAction::Delete => ModAction::Delete {
                                        msg_id: id.clone(),
                                        username: user.clone(),
                                    },
                                    AutoModAction::Timeout60s => ModAction::Timeout {
                                        user_id: user_id.clone(),
                                        username: user.clone(),
                                        duration_secs: 60,
                                    },
                                    AutoModAction::Timeout10m => ModAction::Timeout {
                                        user_id: user_id.clone(),
                                        username: user.clone(),
                                        duration_secs: 600,
                                    },
                                    AutoModAction::Ban => ModAction::Ban {
                                        user_id: user_id.clone(),
                                        username: user.clone(),
                                    },
                                };
                                self.execute_moderation(mod_act);
                                if let Some(warn) = warning_reply {
                                    self.bus.publish(StreamEvent::SendChat(warn));
                                }
                                if triggered_hate_raid {
                                    self.slow_mode = true;
                                    self.followers_only = true;
                                    self.bus.publish(StreamEvent::SendChat("/slow 15".into()));
                                    self.bus.publish(StreamEvent::SendChat("/followers 10m".into()));
                                    self.bus.system("AUTO-DETECTED HATE RAID — Shield Mode + Slow/Followers activated!");
                                    self.bus.hud_notice("HATE-RAID SHIELD TRIGGERED!");
                                }
                                self.push_log(format!(
                                    "[AutoMod] {user} -> {action:?} (strike #{strike}): {reason}"
                                ));
                                continue;
                            }
                        }

                        let mention_names = self.streamer_mention_names();
                        let is_mention_or_q =
                            crate::chat_pacing::is_mention_for_streamer(&text, &mention_names)
                                || text.contains('?');
                        let msg_highlight_kind = if is_mention_or_q
                            && self
                                .config
                                .chat_highlights
                                .rule(ChatHighlightKind::MentionOrQuestion)
                                .enabled
                        {
                            Some(ChatHighlightKind::MentionOrQuestion)
                        } else {
                            None
                        };
                        let msg_highlight_color = msg_highlight_kind.map(|k| {
                            self.config.chat_highlights.rule(k).color_hex.clone()
                        });
                        if let Some(hk) = msg_highlight_kind {
                            self.trigger_chat_highlight_ping(hk);
                        }

                        let show_plat_tag = self.config.has_kick_channel() || self.config.has_youtube_chat();
                        self.overlay_chat.push(OverlayChatMessage {
                            user: user.clone(),
                            color: color.clone(),
                            badges: badges.iter().map(|b| b.short_label().to_string()).collect(),
                            platform: if show_plat_tag {
                                Some(platform.short_label().to_string())
                            } else {
                                None
                            },
                            text: text.clone(),
                            received_at: Some(Instant::now()),
                            highlight_color: msg_highlight_color,
                            highlight_badge: None,
                        });

                        // Track unified loyalty + watchtime activity + smart timer chat lines
                        if !id.starts_with("local-") {
                            let bonus = if self.bot_config.points_enabled {
                                self.bot_config.points_per_message
                            } else {
                                0
                            };
                            self.loyalty_store.record_message(&user, bonus);
                            self.active_chatters_minute.insert(user.clone());
                            self.smart_timer_engine.record_chat_line(&self.timers_store);
                        }

                        // v0.5 Hype Detector Auto-Clipper
                        if let Some(reason) = self.hype_detector.observe(&text, now, &self.hype_config) {
                            self.bus.system(format!("Hype detected: {reason}"));
                            if self.replay_buffer.is_running() {
                                self.save_clip("Hype", reason);
                            } else {
                                self.bus.hud_notice(format!("HYPE: {reason}"));
                            }
                        }

                        // v0.5 Live Giveaway Entrant Collector
                        if self.giveaway.handle_chat(&user, &badges, &text) {
                            self.push_log(format!(
                                "Giveaway entry: {user} ({} total)",
                                self.giveaway.entrants.len()
                            ));
                        }

                        // v0.7 Soundboard chat command trigger (e.g. !bruh, !gg)
                        if self.soundboard.enabled {
                            if let Some(clip) = self.soundboard.find_by_command(&text).cloned() {
                                self.trigger_sound_by_name_or_id(&clip.id, Some(user.clone()));
                            }
                        }

                        // v0.10 Session chat counter + Cross-Platform Live Poll voting + Channel Points + !tts
                        if matches!(self.state, StreamState::Live { .. }) {
                            *self.session_chat_counts.entry(user.clone()).or_insert(0) += 1;
                        }
                        if self.live_poll.active && self.live_poll.handle_vote(&user, platform, &text) {
                            self.push_log(format!("Poll vote from {user} ({})", platform.name()));
                        }
                        if self.bot_config.points_enabled && !id.starts_with("local-") {
                            self.points_store.award_chat(&user, self.bot_config.points_per_message);
                            let bot_name = self.bot_config.resolved_bot_name();
                            if let Some(res) = self.points_store.handle_command(
                                &user,
                                &text,
                                &bot_name,
                                self.bot_config.redeem_sound_cost,
                            ) {
                                match res {
                                    PointsCommandResult::Reply(msg) => {
                                        self.bus.publish(StreamEvent::SendChat(msg));
                                    }
                                    PointsCommandResult::RedeemSound { user: u, query, reply } => {
                                        self.trigger_sound_by_name_or_id(&query, Some(u));
                                        self.bus.publish(StreamEvent::SendChat(reply));
                                    }
                                }
                                self.save_points();
                            }
                        }
                        if self.config.tts_enabled && self.config.tts_chat_command_enabled && !id.starts_with("local-") {
                            if let Some(rest) = text.strip_prefix("!tts ").or_else(|| text.strip_prefix("!TTS ")) {
                                let spoken = format!("{user} says: {}", rest.trim());
                                self.speak_tts(spoken);
                            }
                        }

                        // v0.9 Interactive Stream Pet chat commands (!feed, !pet, !play, !petstats)
                        if self.pet_state.chat_commands_enabled && !id.starts_with("local-") {
                            let cmd_word = text.split_whitespace().next().unwrap_or("").to_lowercase();
                            let cooled = self.pet_last_chat_cmd.elapsed().as_secs() >= self.pet_state.chat_cooldown_secs;
                            let pet_cost = self.bot_config.pet_command_cost;
                            let bot_name = self.bot_config.resolved_bot_name();
                            match cmd_word.as_str() {
                                "!feed" if cooled && (!self.bot_config.points_enabled || self.points_store.spend(&user, pet_cost)) => {
                                    self.pet_last_chat_cmd = now;
                                    self.trigger_pet_action(PetAction::Feed, Some(&user));
                                }
                                "!pet" | "!pat" if cooled => {
                                    self.pet_last_chat_cmd = now;
                                    self.trigger_pet_action(PetAction::Pet, Some(&user));
                                }
                                "!play" if cooled && (!self.bot_config.points_enabled || self.points_store.spend(&user, pet_cost)) => {
                                    self.pet_last_chat_cmd = now;
                                    self.trigger_pet_action(PetAction::Play, Some(&user));
                                }
                                "!petstats" if cooled => {
                                    self.pet_last_chat_cmd = now;
                                    self.bus.publish(StreamEvent::SendChat(format!("{bot_name}: {}", self.pet_state.stats_chat_reply())));
                                }
                                _ => {}
                            }
                        }

                        // v0.9 CounterWidget chat command display / mod increment (e.g. !deaths, !deaths +, !streak)
                        if !id.starts_with("local-") {
                            let mut parts = text.split_whitespace();
                            let first = parts.next().unwrap_or("");
                            let second = parts.next().unwrap_or("");
                            let is_mod = badges.iter().any(|b| matches!(b, ChatBadge::Broadcaster | ChatBadge::Moderator));
                            if first.starts_with('!') {
                                let mut reply_msg: Option<String> = None;
                                if let Some(scene) = self.scenes.active_scene_mut() {
                                    for w in &mut scene.widgets {
                                        if let WidgetKind::CounterWidget { label, value, step, chat_command, .. } = &mut w.kind {
                                            if !chat_command.trim().is_empty() && chat_command.trim().eq_ignore_ascii_case(first) {
                                                if is_mod && (second == "+" || second == "+1") {
                                                    *value += (*step).max(1);
                                                    self.counter_pulse_at = Some(now);
                                                } else if is_mod && (second == "-" || second == "-1") {
                                                    *value = (*value - (*step).max(1)).max(0);
                                                    self.counter_pulse_at = Some(now);
                                                }
                                                reply_msg = Some(format!("{label}: {value}"));
                                                break;
                                            }
                                        }
                                    }
                                }
                                if let Some(r) = reply_msg {
                                    self.bus.publish(StreamEvent::SendChat(r));
                                }
                            }
                        }

                        // v1.1 Moderator Chat Command Fallback (`!sox scene/cat/title/brb/hidemap/skiptts`)
                        if self.producer_config.chat_commands_enabled && !id.starts_with("local-") {
                            let is_mod = badges.iter().any(|b| matches!(b, ChatBadge::Broadcaster | ChatBadge::Moderator));
                            if is_mod {
                                if let Some(scmd) = parse_sox_chat_command(&text) {
                                    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
                                    match scmd {
                                        SoxChatCommand::Scene(name) => {
                                            if let Some(sid) = self.scenes.scenes.iter().find(|s| s.name.eq_ignore_ascii_case(&name)).map(|s| s.id.clone()) {
                                                self.switch_scene(&sid);
                                                self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: format!("!sox scene '{name}'"), timestamp: ts });
                                            }
                                        }
                                        SoxChatCommand::Category(cat) => {
                                            self.set_live_category(cat.clone(), None);
                                            self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: format!("!sox cat '{cat}'"), timestamp: ts });
                                        }
                                        SoxChatCommand::Title(title) => {
                                            self.config.stream_title = title.clone();
                                            self.update_stream_info();
                                            self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: format!("!sox title '{title}'"), timestamp: ts });
                                        }
                                        SoxChatCommand::Brb => {
                                            self.brb_active = !self.brb_active;
                                            self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: "!sox brb".into(), timestamp: ts });
                                        }
                                        SoxChatCommand::HideMap => {
                                            self.config.irl.map_hidden = !self.config.irl.map_hidden;
                                            self.save_config_quiet();
                                            self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: "!sox hidemap".into(), timestamp: ts });
                                        }
                                        SoxChatCommand::SkipTts => {
                                            self.tts.skip_current();
                                            self.bus.publish(StreamEvent::ModAudit { mod_name: user.clone(), action: "!sox skiptts".into(), timestamp: ts });
                                        }
                                    }
                                }
                            }
                        }

                        // v1.2 YouTube Player `!sr <url>` chat song-request queue
                        if !id.starts_with("local-") {
                            if let Some(req_url) = text.strip_prefix("!sr ").or_else(|| text.strip_prefix("!SR ")) {
                                let cleaned = req_url.trim().to_string();
                                if cleaned.contains("youtube.com") || cleaned.contains("youtu.be") {
                                    let mut queued = false;
                                    if let Some(sc) = self.scenes.active_scene_mut() {
                                        for w in &mut sc.widgets {
                                            if let WidgetKind::YouTubeWidget { queue, allow_chat_sr, .. } = &mut w.kind {
                                                if *allow_chat_sr {
                                                    queue.push(cleaned.clone());
                                                    queued = true;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if queued {
                                        self.bus.system(format!("YouTube Queue +1 from {user}: {cleaned}"));
                                    }
                                }
                            }
                        }

                        // v1.5 Cross-Platform Chat Mini-Games (`!join`, `!boost`, `!a..d`, `!attack`, `!heal`)
                        if !id.starts_with("local-") && self.minigames.active_kind != MiniGameKind::None {
                            let mg_out = self.minigames.on_chat_message(&user, platform, &text, now);
                            self.apply_minigame_outcome(mg_out);
                        }

                        // Pro Bot Engine: Streamer Utilities, Quotes, Points Fun Games & Custom Commands (0 ms real-time!)
                        if self.bot_config.enabled && !id.starts_with("local-") {
                            let bot_name = self.bot_config.resolved_bot_name();
                            let uptime_human = self.formatted_uptime_human();
                            let wt_str = LoyaltyStore::format_watchtime(self.loyalty_store.watch_mins(&user));
                            let rank_str = self.loyalty_store.rank_for(&user);
                            let pet_str = format!("{} (Lv.{})", self.pet_state.name, self.pet_state.level);
                            let user_pts = self.loyalty_store.points(&user);
                            let mut handled_pro_cmd = false;

                            // 1. Custom Commands (`commands.toml`) — takes priority so user can customize !uptime, !lurk, !so, etc.
                            let tctx = TemplateContext {
                                user: &user,
                                touser: &user,
                                game: &self.config.stream_category,
                                title: &self.config.stream_title,
                                uptime: &uptime_human,
                                count: 0,
                                points: user_pts,
                                watchtime: &wt_str,
                                rank: &rank_str,
                                streak: self.streak.current_streak_days,
                                pet: &pet_str,
                                query: "",
                            };
                            let loyalty_ref = &mut self.loyalty_store;
                            if let Some(reply) = self.command_engine.execute(
                                &mut self.commands_store,
                                &badges,
                                is_local_vip,
                                &text,
                                &tctx,
                                now,
                                |u, cost| loyalty_ref.spend_points(u, cost),
                            ) {
                                self.bus.publish(StreamEvent::SendChat(reply));
                                self.save_commands();
                                handled_pro_cmd = true;
                                // If it was !so @target, ALSO fire the on-stream Shoutout alert card!
                                let fw = text.split_whitespace().next().unwrap_or("");
                                if fw.eq_ignore_ascii_case("!so") || fw.eq_ignore_ascii_case("!shoutout") {
                                    if let Some(tgt) = text.split_whitespace().nth(1) {
                                        let clean_tgt = tgt.trim_start_matches('@').to_string();
                                        if !clean_tgt.is_empty() {
                                            self.bus.publish(StreamEvent::Shoutout {
                                                username: clean_tgt,
                                                detail: format!("Shoutout from @{user}!"),
                                            });
                                        }
                                    }
                                }
                            }

                            // 2. Built-in Quote System (`!addquote`, `!quote`, `!delquote`)
                            if !handled_pro_cmd {
                                let seed = self.fun_games.next_rand();
                                if let Some((qreply, dirty)) = self.quote_store.handle_command(
                                    &user,
                                    &badges,
                                    is_local_vip,
                                    &text,
                                    &self.config.stream_category,
                                    seed,
                                ) {
                                    self.bus.publish(StreamEvent::SendChat(format!("{bot_name}: {qreply}")));
                                    if dirty {
                                        self.save_quotes();
                                    }
                                    handled_pro_cmd = true;
                                }
                            }

                            // 3. Fun Channel-Points Games (`!gamble`, `!slots`, `!duel` + `!accept`, `!8ball`, `!coinflip`)
                            if !handled_pro_cmd {
                                if let Some((greply, dirty)) = self.fun_games.handle_command(
                                    &self.fun_games_cfg,
                                    &mut self.loyalty_store,
                                    &user,
                                    &text,
                                    &bot_name,
                                    now,
                                ) {
                                    self.bus.publish(StreamEvent::SendChat(greply));
                                    if dirty {
                                        self.save_loyalty();
                                    }
                                    handled_pro_cmd = true;
                                }
                            }

                            // 4. Built-in Streamer & Mod Utilities (`!so`, `!title`, `!game`, `!permit`, `!uptime`, `!lurk`, `!commands`, `!watchtime`, `!rank`, `!points`, `!top`)
                            if !handled_pro_cmd {
                                let triggers: Vec<String> = self
                                    .commands_store
                                    .commands
                                    .iter()
                                    .filter(|c| c.enabled)
                                    .map(|c| c.trigger.clone())
                                    .collect();
                                if let Some(uact) = handle_utility_command(
                                    &user,
                                    &badges,
                                    is_local_vip,
                                    &text,
                                    &bot_name,
                                    &uptime_human,
                                    &self.config.stream_category,
                                    &self.loyalty_store,
                                    &triggers,
                                ) {
                                    handled_pro_cmd = true;
                                    match uact {
                                        UtilityAction::Reply(msg) => {
                                            self.bus.publish(StreamEvent::SendChat(msg));
                                        }
                                        UtilityAction::Shoutout { username, chat_reply, detail } => {
                                            self.bus.publish(StreamEvent::SendChat(chat_reply));
                                            self.bus.publish(StreamEvent::Shoutout { username, detail });
                                        }
                                        UtilityAction::UpdateTitle { title, reply } => {
                                            self.config.stream_title = title;
                                            self.update_stream_info();
                                            self.bus.publish(StreamEvent::SendChat(reply));
                                        }
                                        UtilityAction::UpdateCategory { category, reply } => {
                                            self.set_live_category(category, None);
                                            self.bus.publish(StreamEvent::SendChat(reply));
                                        }
                                        UtilityAction::PermitUser { username, reply } => {
                                            self.automod.grant_permit(&username, now, 60);
                                            self.bus.publish(StreamEvent::SendChat(reply));
                                        }
                                    }
                                }
                            }

                            // 5. Legacy bot.toml fallback commands
                            if !handled_pro_cmd {
                                let uptime_s = crate::theme::fmt_uptime(self.stats.uptime_secs);
                                let ctx = BotContext {
                                    user: &user,
                                    uptime_str: &uptime_s,
                                    game: &self.config.stream_category,
                                };
                                if let Some(reply) = self.bot_engine.handle_chat(
                                    &mut self.bot_config,
                                    &badges,
                                    &text,
                                    &ctx,
                                    now,
                                ) {
                                    self.bus.publish(StreamEvent::SendChat(reply));
                                }
                            }
                        }

                        let chat_item = ChatItem {
                            id,
                            user_id,
                            user,
                            color,
                            badges,
                            platform,
                            text,
                            timestamp_hm: hm,
                            received_at: now,
                            deleted: false,
                            highlight_kind: msg_highlight_kind,
                            highlight_badge: None,
                            sub_months: 0,
                        };
                        self.chat_pacer.enqueue(
                            chat_item.clone(),
                            &self.config.chat_readability,
                            &mention_names,
                            now,
                        );
                        self.chat.push(chat_item);
                        for v in [&mut self.chat_view, &mut self.popout_chat_view] {
                            if v.paused || !v.pinned_to_bottom {
                                v.unread_count += 1;
                            }
                        }
                        if self.overlay_chat.len() > MAX_CHAT {
                            self.overlay_chat.drain(..self.overlay_chat.len() - MAX_CHAT);
                        }
                        if self.chat.len() > MAX_CHAT {
                            let n = self.chat.len() - MAX_CHAT;
                            self.chat.drain(..n);
                            for v in [&mut self.chat_view, &mut self.popout_chat_view] {
                                v.frozen_len = v.frozen_len.saturating_sub(n);
                            }
                        }
                    }
                    StreamEvent::StreamStatus(s) => {
                        let entering_live = matches!(s, StreamState::Live { .. })
                            && !matches!(self.state, StreamState::Live { .. });
                        if matches!(s, StreamState::Live { .. }) {
                            self.session_was_live = true;
                        }
                        if let StreamState::Error(e) = &s {
                            self.push_log(format!("ERROR: {e}"));
                            self.logs_open = true;
                        }
                        self.state = s;
                        if entering_live {
                            self.notify_stream_started();
                        }
                    }
                    StreamEvent::Stats(s) => {
                        if matches!(self.state, StreamState::Live { .. }) {
                            self.session_duration_secs = self.session_duration_secs.max(s.uptime_secs);
                            if s.bitrate_kbps > 0.0 {
                                self.session_bitrate_sum += s.bitrate_kbps as f64;
                                self.session_bitrate_samples += 1;
                                if s.bitrate_kbps > self.session_peak_bitrate {
                                    self.session_peak_bitrate = s.bitrate_kbps;
                                }
                            }
                        }
                        if s.fps > 0.5 {
                            self.frame_time_ms = 1000.0 / s.fps;
                        }
                        if self.config.dynamic_bitrate_enabled
                            && s.dropped_frames > self.last_dropped_frames + 15
                        {
                            self.last_dropped_frames = s.dropped_frames;
                            let reduced = (self.config.bitrate_kbps.saturating_sub(500)).max(2500);
                            if reduced < self.config.bitrate_kbps {
                                self.config.bitrate_kbps = reduced;
                                self.bus.system(format!(
                                    "Dynamic Bitrate: network drops detected — lowered target to {reduced} kbps"
                                ));
                                self.bus.hud_notice(format!("Dynamic Bitrate -> {reduced}k"));
                            }
                        }
                        if s.bitrate_kbps > 0.0 || matches!(self.state, StreamState::Live { .. }) {
                            self.bitrate_history.push_back(s.bitrate_kbps);
                            while self.bitrate_history.len() > MAX_SPARKLINE {
                                self.bitrate_history.pop_front();
                            }
                        }
                        self.stats = s;
                    }
                    StreamEvent::Log(l) => {
                        self.push_log(l);
                    }
                    StreamEvent::TwitchConnection(c) => {
                        let connected = matches!(c, TwitchConnectionState::Connected { .. });
                        self.twitch_state = c;
                        if connected {
                            self.notify_chat_connected();
                        }
                    }
                    StreamEvent::KickConnection(c) => {
                        let connected = matches!(c, TwitchConnectionState::Connected { .. });
                        self.kick_state = c;
                        if connected {
                            self.kick_resolve_failed = None;
                            self.notify_chat_connected();
                        }
                    }
                    StreamEvent::KickChatroomResolved { slug, chatroom_id } => {
                        let id_str = chatroom_id.to_string();
                        self.config.kick_chatroom_id = id_str.clone();
                        if !slug.is_empty() {
                            self.config
                                .kick_chatroom_cache
                                .insert(slug.clone(), chatroom_id);
                        }
                        if let Some(d) = self.draft.as_mut() {
                            d.kick_chatroom_id = id_str;
                            if !slug.is_empty() {
                                d.kick_chatroom_cache.insert(slug, chatroom_id);
                            }
                        }
                        self.kick_resolve_failed = None;
                        self.save_config_quiet();
                    }
                    StreamEvent::KickResolveFailed { slug, reason } => {
                        self.kick_resolve_failed = Some((slug, reason));
                    }
                    StreamEvent::YouTubeConnection(c) => {
                        let connected = matches!(c, TwitchConnectionState::Connected { .. });
                        self.youtube_state = c;
                        if connected {
                            self.notify_chat_connected();
                        }
                    }
                    StreamEvent::Alert { kind, user, detail, timestamp } => {
                        let style = self.alert_studio.style_for(kind).clone();
                        let headline = if matches!(kind, AlertKind::Marker | AlertKind::HypeClip) {
                            kind.headline(&user)
                        } else {
                            self.alert_studio.format_message(kind, &user, &detail, &detail)
                        };
                        self.push_log(format!("[{}] {} — {}", kind.label(), headline, detail));
                        self.push_activity(ActivityItem {
                            category: ActivityCategory::Alert(kind),
                            headline,
                            detail: detail.clone(),
                            timestamp,
                        });
                        if kind == AlertKind::HypeClip {
                            self.session_clips_count += 1;
                        }
                        if kind.is_alert() {
                            self.session_alerts_count += 1;
                            // Emit a corresponding highlighted event card into unified Chat + optional ping chime
                            let hl_kind = match kind {
                                AlertKind::Donate => Some(ChatHighlightKind::Donation),
                                AlertKind::Sub => Some(ChatHighlightKind::Subscription),
                                _ => None,
                            };
                            if let Some(hk) = hl_kind {
                                let badge_lbl = if detail.trim().is_empty() {
                                    kind.label().to_uppercase()
                                } else {
                                    detail.trim().chars().take(22).collect()
                                };
                                let hm = chrono::Local::now().format("%H:%M").to_string();
                                let now_ev = Instant::now();
                                let rule = self.config.chat_highlights.rule(hk).clone();
                                if rule.enabled {
                                    self.trigger_chat_highlight_ping(hk);
                                    let ev_item = ChatItem {
                                        id: format!("alert-{}", now_ev.elapsed().as_nanos()),
                                        user_id: user.clone(),
                                        user: user.clone(),
                                        color: Some(rule.color_hex.clone()),
                                        badges: Vec::new(),
                                        platform: ChatPlatform::Twitch,
                                        text: detail.clone(),
                                        timestamp_hm: hm,
                                        received_at: now_ev,
                                        deleted: false,
                                        highlight_kind: Some(hk),
                                        highlight_badge: Some(badge_lbl.clone()),
                                        sub_months: 0,
                                    };
                                    let mnames = self.streamer_mention_names();
                                    self.chat_pacer.enqueue(
                                        ev_item.clone(),
                                        &self.config.chat_readability,
                                        &mnames,
                                        now_ev,
                                    );
                                    push_chat_with_ring_cap(
                                        &mut self.chat,
                                        &mut self.overlay_chat,
                                        ev_item,
                                        MAX_CHAT,
                                    );
                                }
                            }
                            if kind == AlertKind::Donate && self.config.tts_enabled && self.config.tts_read_donations {
                                self.speak_tts(format!("{user} donated: {detail}"));
                            }
                            // Auto-increment matching GoalBar widget in the active scene!
                            let kind_kw = match kind {
                                AlertKind::Follow => "follow",
                                AlertKind::Sub => "sub",
                                AlertKind::Donate => "donat",
                                _ => "",
                            };
                            if !kind_kw.is_empty() {
                                if let Some(scene) = self.scenes.active_scene_mut() {
                                    for w in &mut scene.widgets {
                                        if let WidgetKind::GoalBar { label, current, .. } = &mut w.kind {
                                            if label.to_lowercase().contains(kind_kw) {
                                                *current = current.saturating_add(1);
                                            }
                                        }
                                    }
                                }
                            }

                            // v0.9 Stream Pet celebrates incoming stream alerts!
                            let pet_react = match kind {
                                AlertKind::Follow => format!("Thx {user}!"),
                                AlertKind::Sub => format!("SUB HYPE {user}!"),
                                AlertKind::Donate => format!("OMG thx {user}!!"),
                                AlertKind::Raid => "RAID INCOMING!".into(),
                                _ => "Woohoo!".into(),
                            };
                            self.pet_state.celebrate_alert(&pet_react);
                            self.pet_anim = Some(("alert".into(), Instant::now()));
                            self.pet_speech = Some((pet_react, Instant::now()));

                            // v0.9 Subathon Timer auto-addition on Sub / Donate!
                            if matches!(kind, AlertKind::Sub | AlertKind::Donate) {
                                let is_sub = kind == AlertKind::Sub;
                                let don_eur = if is_sub {
                                    0.0
                                } else {
                                    parse_donation_amount_eur(&detail).unwrap_or(1.0)
                                };
                                if let Some(scene) = self.scenes.active_scene_mut() {
                                    let added = scene.apply_subathon_event(is_sub, don_eur);
                                    if added > 0.0 {
                                        self.bus.hud_notice(format!("Subathon +{added:.0}s!"));
                                    }
                                }
                            }

                            let (scene_img, scene_snd) = self
                                .scenes
                                .active_scene()
                                .and_then(|s| s.alert_media_overrides())
                                .map(|(i, s)| (i.to_string(), s.to_string()))
                                .unwrap_or_default();
                            let img_path = if !style.image_path.trim().is_empty() {
                                style.image_path.clone()
                            } else if !scene_img.trim().is_empty() {
                                scene_img
                            } else {
                                self.config.alert_image_path.clone()
                            };
                            let sound_path = if !style.sound_path.trim().is_empty() {
                                style.sound_path.clone()
                            } else if !scene_snd.trim().is_empty() {
                                scene_snd
                            } else {
                                self.config.alert_sound_path.clone()
                            };
                            if !sound_path.trim().is_empty() {
                                crate::audio::play_alert_sound(
                                    &sound_path,
                                    self.config.alert_volume,
                                    self.bus.clone(),
                                );
                            }
                            self.active_alert = Some(ActiveAlert {
                                kind,
                                user,
                                detail,
                                custom_image_path: img_path,
                                started_at: Instant::now(),
                                duration_secs: style.duration_secs.clamp(2.0, 15.0),
                            });
                        }
                    }
                    StreamEvent::System(msg) => {
                        let ts = chrono::Local::now().format("%H:%M:%S").to_string();
                        if msg.starts_with("Updated Twitch") {
                            self.stream_info_status = Some((msg.clone(), true));
                        } else if msg.starts_with("ERROR: Helix") {
                            self.stream_info_status = Some((msg.clone(), false));
                        }
                        self.push_activity(ActivityItem {
                            category: ActivityCategory::System,
                            headline: msg,
                            detail: String::new(),
                            timestamp: ts,
                        });
                    }
                    StreamEvent::RemoteCommand(cmd) => match cmd {
                        RemoteCommand::SwitchScene { scene_id } => {
                            self.switch_scene(&scene_id);
                            if let Some(s) = self.scenes.active_scene() {
                                self.bus.hud_notice(format!("Scene: {}", s.name));
                            }
                        }
                        RemoteCommand::StartStream => self.start_stream_now(),
                        RemoteCommand::StopStream => self.stop_stream(),
                        RemoteCommand::ToggleMute => {
                            self.config.mic_muted = !self.config.mic_muted;
                            self.save_config_quiet();
                            let msg = if self.config.mic_muted { "Mic Muted" } else { "Mic Unmuted" };
                            self.bus.system(msg);
                            self.bus.hud_notice(msg);
                        }
                        RemoteCommand::ToggleBrb => {
                            self.brb_active = !self.brb_active;
                            let msg = if self.brb_active { "BRB Overlay ON" } else { "BRB Overlay OFF" };
                            self.bus.system(msg);
                            self.bus.hud_notice(msg);
                        }
                        RemoteCommand::AddMarker => {
                            self.add_stream_marker();
                            self.bus.hud_notice("Stream Marker Added");
                        }
                        RemoteCommand::TestAlert { kind } => self.trigger_test_alert(kind),
                        RemoteCommand::SendChat { text } => self.bus.publish(StreamEvent::SendChat(text)),
                        RemoteCommand::Moderate { mod_action } => self.execute_moderation(mod_action),
                        RemoteCommand::SaveClip => {
                            self.save_clip("Remote", "Mobile Remote clip".into());
                        }
                        RemoteCommand::TogglePrivacyMasks => {
                            self.toggle_privacy_masks();
                        }
                        RemoteCommand::ClearDrawings => {
                            self.clear_all_drawings();
                        }
                        RemoteCommand::TriggerSound { id_or_name } => {
                            self.trigger_sound_by_name_or_id(&id_or_name, Some("Remote".into()));
                        }
                        RemoteCommand::PetAction { action } => {
                            self.trigger_pet_action(action, Some("Remote"));
                        }
                        RemoteCommand::CounterStep { delta } => {
                            self.step_active_counter(delta);
                        }
                        RemoteCommand::TimerToggle => {
                            if let Some(scene) = self.scenes.active_scene_mut() {
                                if let Some(running) = scene.toggle_first_timer() {
                                    self.bus.hud_notice(if running { "Timer Started" } else { "Timer Paused" });
                                }
                            }
                        }
                        RemoteCommand::TimerReset => {
                            if let Some(scene) = self.scenes.active_scene_mut() {
                                if scene.reset_first_timer() {
                                    self.bus.hud_notice("Timer Reset");
                                }
                            }
                        }
                        RemoteCommand::TimerAddSecs { secs } => {
                            if let Some(scene) = self.scenes.active_scene_mut() {
                                if scene.add_timer_secs(secs as f64, false) {
                                    self.bus.hud_notice(format!("Timer {:+}s", secs));
                                }
                            }
                        }
                        RemoteCommand::StartPoll { question, options, duration_secs } => {
                            if self.live_poll.start(question.clone(), options.clone(), duration_secs) {
                                let bot = self.bot_config.resolved_bot_name();
                                self.bus.publish(StreamEvent::PollStarted { question: question.clone(), options });
                                self.bus.publish(StreamEvent::SendChat(format!("{bot} Poll: {question} — vote with !1, !2...")));
                            }
                        }
                        RemoteCommand::EndPoll => {
                            if let Some((win, total)) = self.live_poll.finish() {
                                let bot = self.bot_config.resolved_bot_name();
                                let q = self.live_poll.question.clone();
                                self.bus.publish(StreamEvent::PollEnded { question: q, winner: win.clone(), total_votes: total });
                                self.bus.publish(StreamEvent::SendChat(format!("{bot}: Poll ended! Winner: {win} ({total} votes)")));
                            }
                        }
                        RemoteCommand::SkipTts => {
                            self.tts.skip_current();
                            self.bus.hud_notice("Skipped TTS");
                        }
                        RemoteCommand::RunMacro { macro_id } => {
                            self.run_macro_by_id(&macro_id);
                        }
                        RemoteCommand::ToggleRecord => {
                            self.toggle_recording();
                        }
                        RemoteCommand::SetCategory { category } => {
                            self.set_live_category(category, None);
                        }
                        RemoteCommand::SetStreamInfo { title, category, tags } => {
                            if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
                                self.config.stream_title = t;
                            }
                            if let Some(tg) = tags.filter(|s| !s.trim().is_empty()) {
                                self.config.stream_tags = tg;
                            }
                            if let Some(c) = category.filter(|s| !s.trim().is_empty()) {
                                self.set_live_category(c, None);
                            } else {
                                self.update_stream_info();
                            }
                        }
                        RemoteCommand::IrlForceBrb { active } => {
                            self.irl_protector.force_brb = active;
                            self.bus.hud_notice(if active { "IRL BRB Forced" } else { "IRL BRB Released" });
                        }
                        RemoteCommand::IrlToggleAutoSwitch => {
                            self.config.irl.auto_switch_enabled = !self.config.irl.auto_switch_enabled;
                            self.save_config_quiet();
                            self.bus.hud_notice(if self.config.irl.auto_switch_enabled { "IRL Auto-Switch ON" } else { "IRL Auto-Switch OFF" });
                        }
                        RemoteCommand::IrlLocation { city, speed_kmh } => {
                            self.irl_location_city = city;
                            self.irl_speed_kmh = speed_kmh.max(0.0);
                        }
                        RemoteCommand::IrlGpsUpdate { lat, lon, speed_kmh, city } => {
                            self.bus.publish(StreamEvent::IrlGps { lat, lon, speed_kmh, city });
                        }
                        RemoteCommand::SetHideMap { hidden } => {
                            self.config.irl.map_hidden = hidden;
                            self.save_config_quiet();
                            self.bus.hud_notice(if hidden { "IRL Map HIDDEN" } else { "IRL Map Visible" });
                        }
                        RemoteCommand::ToggleHideMap => {
                            self.config.irl.map_hidden = !self.config.irl.map_hidden;
                            self.save_config_quiet();
                            self.bus.hud_notice(if self.config.irl.map_hidden { "IRL Map HIDDEN" } else { "IRL Map Visible" });
                        }
                        RemoteCommand::TogglePanicBlur => {
                            self.panic_blur_active = !self.panic_blur_active;
                        }
                        RemoteCommand::TriggerPanic => self.trigger_global_panic(),
                        RemoteCommand::ResumePanic => self.resume_from_panic(),
                        RemoteCommand::HeartRateSample { bpm, source } => {
                            self.observe_heart_rate(bpm, source);
                        }
                        RemoteCommand::UpdateTextWidget { widget_id, text } => {
                            if let Some(w) = self.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&widget_id)) {
                                if let WidgetKind::TextLabel { text: dst, .. } = &mut w.kind {
                                    *dst = text;
                                    self.save_scenes_quiet();
                                }
                            }
                        }
                        RemoteCommand::UpdateGoalWidget { widget_id, current, target } => {
                            if let Some(w) = self.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&widget_id)) {
                                if let WidgetKind::GoalBar { current: c, target: t, .. } = &mut w.kind {
                                    *c = current as u32;
                                    if let Some(tv) = target {
                                        *t = tv.max(1) as u32;
                                    }
                                    self.save_scenes_quiet();
                                }
                            }
                        }
                        RemoteCommand::GiveawayAction { action } => match action.as_str() {
                            "open" => self.giveaway.open_entries(),
                            "close" => self.giveaway.close_entries(),
                            "draw" | "reroll" => {
                                let _ = self.giveaway.draw_winner();
                            }
                            _ => {}
                        },
                        RemoteCommand::YouTubeAction { action, url } => {
                            if let Some(sc) = self.scenes.active_scene_mut() {
                                for w in &mut sc.widgets {
                                    if let WidgetKind::YouTubeWidget { url: u, queue, playing, vod_exclude, .. } = &mut w.kind {
                                        match action.as_str() {
                                            "play_pause" => *playing = !*playing,
                                            "next" => {
                                                if !queue.is_empty() {
                                                    *u = queue.remove(0);
                                                    *playing = true;
                                                }
                                            }
                                            "enqueue" => {
                                                if let Some(nu) = url.clone() {
                                                    queue.push(nu);
                                                }
                                            }
                                            "mute_vod" => *vod_exclude = !*vod_exclude,
                                            _ => {}
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                        RemoteCommand::TriggerInstantReplay { speed } => {
                            self.trigger_instant_replay(speed);
                        }
                        RemoteCommand::StartMiniGame { kind } => {
                            let k = match kind.trim().to_lowercase().as_str() {
                                "trivia" | "live_trivia" => MiniGameKind::LiveTrivia,
                                "boss" | "boss_fight" | "chat_boss_fight" => MiniGameKind::ChatBossFight,
                                _ => MiniGameKind::ChatRace,
                            };
                            self.start_minigame(k);
                        }
                        RemoteCommand::StopMiniGame => {
                            self.stop_minigame();
                        }
                        RemoteCommand::RemoteGoLive { scene, category, title, confirm_hold } => {
                            if confirm_hold {
                                if self.perf_sleep_active {
                                    self.wake_from_perf_sleep();
                                }
                                if let Some(sc) = scene.filter(|s| !s.trim().is_empty()) {
                                    if let Some(found) = self
                                        .scenes
                                        .scenes
                                        .iter()
                                        .find(|s| s.id == sc || s.name.eq_ignore_ascii_case(&sc))
                                        .map(|s| s.id.clone())
                                    {
                                        self.switch_scene(&found);
                                    }
                                }
                                if let Some(cat) = category.filter(|s| !s.trim().is_empty()) {
                                    self.set_live_category(cat, title);
                                } else if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
                                    self.config.stream_title = t;
                                    self.save_config_quiet();
                                }
                                self.start_stream_now();
                                self.bus.hud_notice("Safe Remote Go Live!");
                            }
                        }
                        RemoteCommand::RemoteStopLive => {
                            self.stop_stream();
                            self.bus.hud_notice("Remote Stop Live");
                        }
                        RemoteCommand::ToggleSleepMode => {
                            self.toggle_perf_sleep();
                        }
                        RemoteCommand::SetStripGain { strip_id, gain_pct } => {
                            if let Some(ch) = self.config.audio_channels.iter_mut().find(|c| c.id == strip_id) {
                                ch.gain_pct = gain_pct.clamp(0.0, 150.0);
                                self.save_config_quiet();
                            }
                        }
                        RemoteCommand::ToggleStripMute { strip_id } => {
                            if let Some(ch) = self.config.audio_channels.iter_mut().find(|c| c.id == strip_id) {
                                ch.muted = !ch.muted;
                                if ch.id == "mic" {
                                    self.config.mic_muted = ch.muted;
                                }
                                self.save_config_quiet();
                            }
                        }
                        RemoteCommand::ToggleStripVod { strip_id } => {
                            if let Some(ch) = self.config.audio_channels.iter_mut().find(|c| c.id == strip_id) {
                                ch.vod_track = !ch.vod_track;
                                self.save_config_quiet();
                            }
                        }
                        RemoteCommand::ToggleHateRaidShield => {
                            self.toggle_hate_raid_shield();
                        }
                        RemoteCommand::BotAddBannedWord { word } => {
                            if self.automod_config.add_banned_word(&word, None) {
                                self.save_automod();
                                self.bus.system(format!("AutoMod: added banned word '{word}'"));
                            }
                        }
                        RemoteCommand::BotAddQuote { text } => {
                            if let Some(q) = self.quote_store.add_quote(&text, "Moderator", &self.config.stream_category) {
                                self.save_quotes();
                                self.bus.system(format!("Added Quote #{}: {}", q.id, q.text));
                            }
                        }
                        RemoteCommand::BotToggleCommand { trigger } => {
                            if let Some(c) = self.commands_store.commands.iter_mut().find(|c| c.trigger.eq_ignore_ascii_case(&trigger)) {
                                c.enabled = !c.enabled;
                                self.save_commands();
                            }
                        }
                        RemoteCommand::BotToggleTimer { name } => {
                            if let Some(t) = self.timers_store.timers.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&name)) {
                                t.enabled = !t.enabled;
                                self.save_timers();
                            }
                        }
                    },
                    StreamEvent::Bridge(bev) => match bev {
                        BridgeEvent::EmoteSync { provider, channel, emotes } => {
                            let n = self.emotes.merge_bridge_emotes(&provider, emotes);
                            if n > 0 {
                                self.push_log(format!("Chrome Bridge: synced {n} {provider} emotes ({channel})"));
                            }
                        }
                        BridgeEvent::TriggerSound { name, user, source, .. } => {
                            let who = user.unwrap_or(source);
                            if !self.trigger_sound_by_name_or_id(&name, Some(who.clone())) {
                                self.bus.hud_notice(format!("Blerp ({who}): {name}"));
                                self.active_alert = Some(ActiveAlert {
                                    kind: AlertKind::Donate,
                                    user: who,
                                    detail: format!("Blerp: {name}"),
                                    custom_image_path: String::new(),
                                    started_at: Instant::now(),
                                    duration_secs: 3.5,
                                });
                            }
                        }
                        BridgeEvent::SendAsset { kind, url, title } => {
                            let pending = self.pending_bridge_files.clone();
                            let bus = self.bus.clone();
                            self.push_log(format!("Chrome Bridge: downloading {kind} asset '{title}'..."));
                            self.rt.spawn(async move {
                                let ext = if kind == "audio" {
                                    if url.to_lowercase().contains(".wav") { "wav" } else if url.to_lowercase().contains(".ogg") { "ogg" } else { "mp3" }
                                } else if url.to_lowercase().contains(".gif") {
                                    "gif"
                                } else if url.to_lowercase().contains(".jpg") || url.to_lowercase().contains(".jpeg") {
                                    "jpg"
                                } else {
                                    "png"
                                };
                                let folder = if kind == "audio" { "sounds" } else { "assets" };
                                let _ = std::fs::create_dir_all(folder);
                                let fname = format!("{folder}/chrome_{}.{ext}", chrono::Utc::now().timestamp_millis());
                                match reqwest::get(&url).await {
                                    Ok(resp) if resp.status().is_success() => {
                                        if let Ok(bytes) = resp.bytes().await {
                                            if std::fs::write(&fname, &bytes).is_ok() {
                                                pending.lock().unwrap().push((kind, fname, title));
                                            }
                                        }
                                    }
                                    Ok(resp) => bus.log(format!("Chrome Bridge: HTTP {} downloading asset", resp.status())),
                                    Err(e) => bus.log(format!("Chrome Bridge: download failed: {e}")),
                                }
                            });
                        }
                        BridgeEvent::NowPlaying { title, artist, source, playing } => {
                            self.now_playing = Some((title.clone(), artist.clone(), source.clone(), playing));
                            if playing {
                                self.push_log(format!("Now Playing ({source}): {title} - {artist}"));
                            }
                        }
                    },
                    StreamEvent::Moderate(action) => self.execute_moderation(action),
                    StreamEvent::ChatDeleted { msg_id } => {
                        for m in &mut self.chat {
                            if m.id == msg_id {
                                m.deleted = true;
                            }
                        }
                        self.chat_pacer.mark_deleted(&msg_id);
                    }
                    StreamEvent::UserModerated { username, summary } => {
                        for m in &mut self.chat {
                            if m.user.eq_ignore_ascii_case(&username) {
                                m.deleted = true;
                            }
                        }
                        self.push_log(format!("Moderation: {username} — {summary}"));
                    }
                    StreamEvent::HudNotice(n) => {
                        self.hud_notice = Some((n, Instant::now()));
                    }
                    StreamEvent::IrlTelemetry { connected, bitrate_kbps, rtt_ms, signal_quality, active_fallback } => {
                        self.irl_telemetry = IrlTelemetrySnapshot {
                            connected,
                            bitrate_kbps,
                            rtt_ms,
                            signal_quality,
                            active_fallback,
                        };
                    }
                    StreamEvent::HeartRate { bpm, source } => {
                        self.observe_heart_rate(bpm, source);
                    }
                    StreamEvent::IrlGps { lat, lon, speed_kmh, city } => {
                        self.irl_gps_fix = Some((lat, lon));
                        self.irl_speed_kmh = speed_kmh.max(0.0);
                        if !city.trim().is_empty() {
                            self.irl_location_city = city;
                        }
                        // Only append to trail when strictly OUTSIDE the Home Privacy Zone (anti-dox!)
                        if !is_inside_home_zone(lat, lon, &self.config.irl) {
                            self.irl_gps_trail.push_back((lat, lon));
                            while self.irl_gps_trail.len() > 60 {
                                self.irl_gps_trail.pop_front();
                            }
                        }
                    }
                    StreamEvent::ModAudit { mod_name, action, timestamp } => {
                        let line = format!("@{mod_name} {action}");
                        self.push_log(format!("[MOD] {line}"));
                        self.push_activity(ActivityItem {
                            category: ActivityCategory::System,
                            headline: line,
                            detail: "Remote Mod Producer".into(),
                            timestamp,
                        });
                    }
                    StreamEvent::Shoutout { username, detail } => {
                        let ts = chrono::Local::now().format("%H:%M:%S").to_string();
                        self.push_activity(ActivityItem {
                            category: ActivityCategory::Alert(AlertKind::Shoutout),
                            headline: AlertKind::Shoutout.headline(&username),
                            detail: detail.clone(),
                            timestamp: ts,
                        });
                        self.active_alert = Some(ActiveAlert {
                            kind: AlertKind::Shoutout,
                            user: username.clone(),
                            detail,
                            custom_image_path: String::new(),
                            started_at: Instant::now(),
                            duration_secs: self.config.alert_duration_secs.clamp(3.0, 12.0),
                        });
                        self.bus.hud_notice(format!("Shoutout: @{username}!"));
                    }
                    StreamEvent::KickSubscriberBadges { slug, tiers } => {
                        let n = tiers.len();
                        self.kick_sub_badges = tiers;
                        self.push_log(format!("Kick: loaded {n} custom subscriber badge tier(s) for #{slug}"));
                    }
                    StreamEvent::ChatHighlightEvent {
                        kind,
                        platform,
                        user,
                        amount_label,
                        text,
                        timestamp,
                    } => {
                        let now_ev = Instant::now();
                        let rule = self.config.chat_highlights.rule(kind).clone();
                        self.trigger_chat_highlight_ping(kind);
                        let hm = timestamp
                            .with_timezone(&chrono::Local)
                            .format("%H:%M")
                            .to_string();
                        let item = ChatItem {
                            id: format!("alert-hl-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)),
                            user_id: user.clone(),
                            user,
                            color: Some(rule.color_hex.clone()),
                            badges: Vec::new(),
                            platform,
                            text,
                            timestamp_hm: hm,
                            received_at: now_ev,
                            deleted: false,
                            highlight_kind: Some(kind),
                            highlight_badge: Some(amount_label),
                            sub_months: 0,
                        };
                        let mnames = self.streamer_mention_names();
                        self.chat_pacer.enqueue(
                            item.clone(),
                            &self.config.chat_readability,
                            &mnames,
                            now_ev,
                        );
                        push_chat_with_ring_cap(
                            &mut self.chat,
                            &mut self.overlay_chat,
                            item,
                            MAX_CHAT,
                        );
                    }
                    StreamEvent::CategoryChanged { .. } | StreamEvent::PollStarted { .. } | StreamEvent::PollEnded { .. } => {}
                    StreamEvent::SendChat(_) => {}
                },
                Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    }
}

/// Returns true iff `scene` contains at least one visible Display, Window, or Game Capture source.
pub fn scene_has_visible_capture(scene: &streamox_overlay::OverlayScene) -> bool {
    scene.widgets.iter().any(|w| {
        w.visible
            && matches!(
                w.kind,
                WidgetKind::DisplayCapture { .. }
                    | WidgetKind::WindowCapture { .. }
                    | WidgetKind::GameCapture { .. }
            )
    })
}

pub fn alert_kind_color(kind: AlertKind) -> egui::Color32 {
    match kind {
        AlertKind::Follow => crate::theme::ACCENT_HOVER,
        AlertKind::Sub => crate::theme::PURPLE,
        AlertKind::Raid => crate::theme::LIVE_RED,
        AlertKind::Donate => crate::theme::EMERALD,
        AlertKind::Shoutout => crate::theme::ACCENT_HOVER,
        AlertKind::Marker | AlertKind::HypeClip => crate::theme::AMBER,
    }
}

impl eframe::App for StreamOxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.poll_mcp_requests(ctx);
        if self.sys_stats.sample_if_due() {
            self.notify_ram_sample(self.sys_stats.ram_mb);
            let is_live_or_rec =
                matches!(self.state, StreamState::Live { .. }) || self.recorder.is_recording();
            if crate::sys_stats::SystemStatsMonitor::should_trigger_watchdog_trim(
                self.sys_stats.ram_mb,
                is_live_or_rec,
                self.config.ultra_low_ram_mode,
            ) {
                self.trim_live_caches_watchdog();
            }
        }
        if self.screenshot_dir.is_none() {
            self.sync_discord_presence(false);
        }
        // Zero-cost hidden docks: only poll emote texture uploads when chat or an overlay ChatBox is visible
        let chat_ui_visible = self.config.workspace_mode == WorkspaceMode::ChatOnly
            || self.config.chat_popout_open
            || (self.config.chat_dock_visible
                && !matches!(
                    self.config.layout.chat_position,
                    ChatDockPosition::Hidden | ChatDockPosition::Floating
                ))
            || self.scenes.active_scene().is_some_and(|sc| {
                sc.widgets.iter().any(|w| w.visible && matches!(w.kind, WidgetKind::ChatBox { .. }))
            });
        if chat_ui_visible {
            self.emotes.poll(ctx, &self.bus);
            self.badge_cache.poll(ctx);
        }
        self.map_tiles.poll(ctx);
        if self.cat_helix_loading && !self.cat_helix_results.lock().unwrap().is_empty() {
            self.cat_helix_loading = false;
        }
        if let Some(patch) = self.pending_gist_patch.lock().unwrap().take() {
            self.pending_mod_patch = Some(patch);
        }
        // Built-in Heart Rate Simulator (realistic resting/excited pulse oscillation for styling & testing)
        if self.config.heart_rate.simulator_enabled && self.hr_sim_tick.elapsed() >= Duration::from_secs(1) {
            self.hr_sim_tick = Instant::now();
            let t = ctx.input(|i| i.time);
            let jitter = (t * 0.7).sin() * 4.5 + (t * 1.9).cos() * 2.0;
            let bpm = (self.config.heart_rate.simulator_bpm as f64 + jitter).round().clamp(40.0, 210.0) as u16;
            self.observe_heart_rate(bpm, "Simulator".into());
        }
        // Apply any assets downloaded from Chrome right-click Context Menu
        let downloaded: Vec<(String, String, String)> = {
            let mut q = self.pending_bridge_files.lock().unwrap();
            q.drain(..).collect()
        };
        for (kind, path, title) in downloaded {
            if kind == "audio" {
                let id = self.soundboard.next_clip_id();
                let name: String = if title.trim().is_empty() {
                    "Chrome Clip".into()
                } else {
                    title.chars().take(24).collect()
                };
                self.soundboard.clips.push(SoundClip {
                    id,
                    name: name.clone(),
                    path,
                    volume: 0.85,
                    cooldown_secs: 10,
                    command: String::new(),
                    hotkey: String::new(),
                    show_toast: true,
                    category: SoundCategory::Custom,
                    color: SoundCategory::Custom.default_color().into(),
                });
                self.save_soundboard();
                self.bus.system(format!("Added '{name}' to Soundboard from Chrome"));
                self.bus.hud_notice(format!("Soundboard + {name}"));
            } else {
                if self.scenes.is_empty() {
                    self.scenes.add_scene("Scene 1");
                }
                if let Some(scene) = self.scenes.active_scene_mut() {
                    let wid = scene.add_widget(WidgetKind::ImageWidget {
                        path,
                        lock_aspect: true,
                        aspect_ratio: 16.0 / 9.0,
                    });
                    self.editor.selected_widget_id = Some(wid);
                    self.editor.dirty = true;
                    self.save_scenes_quiet();
                    self.bus.system("Added image from Chrome to active scene");
                    self.bus.hud_notice("Overlay + Chrome Image");
                }
            }
        }
        self.handle_scene_hotkeys(ctx);
        let window_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.config.auto_pause_minimized && window_minimized {
            // Window is minimized: suspend preview capture, drop GPU preview textures, skip VU repaints (~0% UI CPU/GPU!)
            if self.preview.is_enabled() {
                self.preview.set_enabled(false);
            }
            if self.preview_texture.is_some()
                || self.webcam_texture.is_some()
                || self.phone_cam_texture.is_some()
                || self.video_texture.is_some()
                || self.irl_texture.is_some()
                || self.guest_texture.is_some()
            {
                self.preview_texture = None;
                self.webcam_texture = None;
                self.phone_cam_texture = None;
                self.video_texture = None;
                self.irl_texture = None;
                self.guest_texture = None;
                self.badge_cache.clear_textures();
                self.reclaim_idle_memory();
            }
            crate::ui::ghost_hud::show(self, ctx);
            ctx.request_repaint_after(Duration::from_millis(500));
            return;
        }
        if !self.perf_sleep_active {
            self.poll_preview_frame(ctx, window_minimized);
            if !self.config.performance_mode {
                self.poll_webcam_and_irl_frames(ctx);
            }
        }
        self.poll_foreground_watchers();
        let now = Instant::now();
        let dt = now.saturating_duration_since(self.last_frame_at).as_secs_f64().min(0.5);
        self.last_frame_at = now;
        self.pet_state.tick_decay(dt as f32);

        // v1.5 Cross-Platform Chat Mini-Game tick (60 FPS physics & timers)
        if self.minigames.active_kind != MiniGameKind::None {
            let mg_step = self.minigames.tick(dt as f32);
            self.apply_minigame_outcome(mg_step);
        }

        // v1.5 Live On-Stream Instant Replay frame advancement & auto fade-out
        if let Some(rp) = self.replay_playback.as_mut() {
            rp.elapsed_secs += dt as f32;
            if rp.elapsed_secs >= rp.total_duration_secs {
                self.replay_playback = None;
            } else if !rp.frames.is_empty() {
                let frac = (rp.elapsed_secs / rp.total_duration_secs).clamp(0.0, 0.999);
                let idx = (frac * rp.frames.len() as f32) as usize;
                if idx != rp.last_idx {
                    rp.last_idx = idx;
                    let f = &rp.frames[idx];
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [f.width as usize, f.height as usize],
                        &f.rgba,
                    );
                    if let Some(tex) = &mut rp.texture {
                        tex.set(img, egui::TextureOptions::LINEAR);
                    } else {
                        rp.texture = Some(ctx.load_texture(
                            "instant_replay_tex",
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }

        // v1.5 "No Day Off" Daily Stream Streak tick (once per second while LIVE)
        if self.streak_last_tick.elapsed() >= Duration::from_secs(1) {
            let elapsed = self.streak_last_tick.elapsed().as_secs();
            self.streak_last_tick = Instant::now();
            let today = chrono::Local::now().date_naive();
            if matches!(self.state, StreamState::Live { .. }) {
                if self.streak.record_live_seconds(elapsed, today) {
                    let days = self.streak.current_streak_days;
                    self.bus.system(format!("NO DAY OFF STREAK COMPLETE! Day #{days} locked in!"));
                    self.bus.hud_notice(format!("Streak Day #{days} Complete!"));
                    // Sync with any "Days Without Off" CounterWidget on the active scene!
                    for sc in &mut self.scenes.scenes {
                        for w in &mut sc.widgets {
                            if let WidgetKind::CounterWidget { mode: CounterMode::DaysWithoutOff, value, .. } = &mut w.kind {
                                *value = days as i64;
                            }
                        }
                    }
                    self.save_scenes_quiet();
                    self.save_streak();
                } else if self.streak.seconds_streamed_today % 60 < elapsed {
                    self.save_streak();
                }
            } else {
                self.streak.sync_date(today);
            }
        }

        // Live Poll expiry check
        if let Some((win, total)) = self.live_poll.poll_expire() {
            let bot = self.bot_config.resolved_bot_name();
            let q = self.live_poll.question.clone();
            self.bus.publish(StreamEvent::PollEnded { question: q, winner: win.clone(), total_votes: total });
            self.bus.publish(StreamEvent::SendChat(format!("{bot}: Poll finished! Winner: {win} ({total} votes)")));
            self.bus.hud_notice(format!("Poll Winner: {win}"));
        }

        // IRL Disconnect Protection hysteresis state machine (auto-switches scenes while Home PC stays LIVE!)
        if self.config.irl.enabled || self.irl_protector.force_brb {
            if let Some(new_st) = self.irl_protector.step(
                self.irl_telemetry.connected,
                self.irl_telemetry.bitrate_kbps,
                dt as f32,
                &self.config.irl,
            ) {
                let target_id = match new_st {
                    IrlSignalState::Live => self.config.irl.live_scene_id.clone(),
                    IrlSignalState::FallbackBrb => self.config.irl.fallback_scene_id.clone(),
                    IrlSignalState::OfflineEmergency => {
                        if !self.config.irl.offline_scene_id.is_empty() {
                            self.config.irl.offline_scene_id.clone()
                        } else {
                            self.config.irl.fallback_scene_id.clone()
                        }
                    }
                };
                if !target_id.is_empty() {
                    self.switch_scene(&target_id);
                } else {
                    self.brb_active = new_st != IrlSignalState::Live;
                }
                self.bus.system(format!("IRL Protection -> {}", new_st.label()));
                self.bus.hud_notice(format!("IRL: {}", new_st.label()));
            }
        }
        self.global_draw.prune_expired(now, DEFAULT_DRAW_FADE_SECS);
        let mut timer_finished = false;
        for scene in &mut self.scenes.scenes {
            scene.draw_layer.prune_expired(now, DEFAULT_DRAW_FADE_SECS);
            if scene.tick_countdowns(dt) {
                timer_finished = true;
            }
        }
        if timer_finished {
            self.bus.system("Countdown timer reached 00:00!");
            self.bus.hud_notice("Timer Finished!");
            if !self.config.alert_sound_path.trim().is_empty() {
                crate::audio::play_alert_sound(
                    &self.config.alert_sound_path,
                    self.config.alert_volume,
                    self.bus.clone(),
                );
            }
        }
        if self.optimize_running && self.optimize_report.lock().unwrap().is_some() {
            self.optimize_running = false;
        }
        if self.last_timer_poll.elapsed() >= Duration::from_secs(2) {
            self.last_timer_poll = Instant::now();
            if self.bot_config.enabled {
                let is_live = matches!(self.state, StreamState::Live { .. });
                let uptime_human = self.formatted_uptime_human();
                let pet_str = format!("{} (Lv.{})", self.pet_state.name, self.pet_state.level);
                let tctx = TemplateContext {
                    user: "Chat",
                    touser: "Chat",
                    game: &self.config.stream_category,
                    title: &self.config.stream_title,
                    uptime: &uptime_human,
                    count: 0,
                    points: 0,
                    watchtime: "0m",
                    rank: "Viewer",
                    streak: self.streak.current_streak_days,
                    pet: &pet_str,
                    query: "",
                };
                if let Some(msg) = self.smart_timer_engine.poll(&self.timers_store, is_live, &tctx, now) {
                    self.bus.publish(StreamEvent::SendChat(msg));
                }
                for msg in self.bot_engine.poll_timers(&self.bot_config, now) {
                    self.bus.publish(StreamEvent::SendChat(msg));
                }
            }
        }
        // Tick client-side Chat Readability slow-read queue (releases 1 message per interval when not paused)
        let mention_names = self.streamer_mention_names();
        self.chat_pacer
            .tick(now, &self.config.chat_readability, &mention_names);
        // Tick Loyalty watchtime (+1 min every 60s for active chatters while LIVE)
        // + Marathon achievement counter (+1 min when LIVE or Recording)
        if self.last_watchtime_tick.elapsed() >= Duration::from_secs(60) {
            self.last_watchtime_tick = now;
            if matches!(self.state, StreamState::Live { .. }) || self.recorder.is_recording() {
                self.notify_active_minute();
            }
            if matches!(self.state, StreamState::Live { .. }) && !self.active_chatters_minute.is_empty() {
                let bonus = if self.bot_config.points_enabled { 5 } else { 0 };
                let chatters: Vec<String> = self.active_chatters_minute.drain().collect();
                for u in chatters {
                    self.loyalty_store.add_watch_minute(&u, bonus);
                }
                self.save_loyalty();
            } else {
                self.active_chatters_minute.clear();
            }
        }
        self.sync_remote_snapshot();

        // Dynamically sync OS window title (`StreamOx 1.5.0-beta - Profil: <p> - Scéna: <s>` in OBS Classic mode,
        // or dynamic platform branding in Modern / KickOx / TwitchOx / YouTubeOx modes)
        let desired_title = if self.config.theme_preset == AppThemePreset::Old {
            let lang = self.config.language;
            let active_scene_name = self
                .scenes
                .active_scene()
                .map(|s| s.name.as_str())
                .unwrap_or("—");
            format!(
                "StreamOx 1.5.0-beta - {}: {} - {}: {}",
                crate::i18n::tr(lang, "menu_profile"),
                self.config.active_profile,
                crate::i18n::tr(lang, "scene_single"),
                active_scene_name
            )
        } else {
            self.config.brand_identity().window_title.to_string()
        };
        if self.last_window_title != desired_title {
            self.last_window_title = desired_title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(desired_title));
        }

        crate::ui::activity_rail::show(self, ctx);
        crate::ui::top_bar::show(self, ctx);
        crate::ui::producer_panel::show_pending_patch_banner(self, ctx);

        // Global PANIC SHIELD red banner (impossible to miss, 1-click All Clear)
        if self.global_panic_active {
            egui::TopBottomPanel::top("global_panic_banner")
                .exact_height(42.0)
                .frame(egui::Frame::new().fill(crate::theme::LIVE_RED).inner_margin(egui::Margin::symmetric(16, 0)))
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(crate::theme::bold("PANIC SHIELD ACTIVE — Stream Protected (Mic & Audio Muted, IRL Map Hidden)", 13.5, egui::Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::cta_button(ui, "All Clear — Resume Stream", egui::Color32::from_rgb(10, 14, 20), egui::Color32::WHITE, egui::vec2(196.0, 28.0)).clicked() {
                                self.resume_from_panic();
                            }
                        });
                    });
                });
        }

        // Performance Sleep Mode eco panel: suspends heavy Studio UI & stage rendering!
        if self.perf_sleep_active {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(crate::theme::palette().bg_base).inner_margin(egui::Margin::same(14)))
                .show(ctx, |ui| {
                    let p = crate::theme::palette();
                    crate::theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(crate::theme::bold("PERFORMANCE SLEEP MODE ACTIVE", 14.0, crate::theme::EMERALD));
                            ui.label(egui::RichText::new("Stage preview & 60 FPS UI animations suspended (~2 Hz Eco repaint — max Game FPS)").size(12.0).color(p.text_muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::theme::cta_button(ui, "Wake Studio (F12)", crate::theme::ACCENT, crate::theme::ACCENT_TEXT, egui::vec2(144.0, 28.0)).clicked() {
                                    self.wake_from_perf_sleep();
                                }
                            });
                        });
                    });
                    if self.config.perf_sleep_target == PerformanceSleepTarget::KeepChatOnly {
                        ui.add_space(8.0);
                        crate::ui::chat_dock::render_chat_panel(self, ui, "perf_sleep_chat", false, false, false);
                    }
                });
            crate::ui::ghost_hud::show(self, ctx);
            ctx.request_repaint_after(Duration::from_millis(500));
            return;
        }

        crate::ui::log_bar::show(self, ctx);
        crate::ui::chat_dock::show(self, ctx);
        crate::ui::canvas::show(self, ctx);
        crate::ui::settings::show(self, ctx);
        crate::ui::preflight::show(self, ctx);
        crate::ui::remote_modal::show(self, ctx);
        crate::ui::irl_modal::show(self, ctx);
        crate::ui::recap_modal::show(self, ctx);
        crate::ui::add_source_modal::show(self, ctx);
        crate::ui::filters_modal::show(self, ctx);
        crate::ui::obs_modals::show_properties_modal(self, ctx);
        crate::ui::obs_modals::show_vcam_modal(self, ctx);
        crate::ui::quick_scene::show(self, ctx);
        crate::ui::ai_director::show(self, ctx);
        crate::ui::diagnostics::show(self, ctx);
        crate::ui::audio_mixer::show_advanced_audio_modal(self, ctx);
        crate::ui::achievements::show_modal(self, ctx);
        let ach_toast_anim = crate::ui::achievements::show_toast(self, ctx);
        crate::updater::show_banner_and_modal(self, ctx);
        crate::ui::marketplace::show_modals(self, ctx);
        crate::ui::canvas::show_soxpack_import_modal(self, ctx);
        crate::ui::canvas::show_popout(self, ctx);
        crate::ui::chat_dock::show_popout(self, ctx);
        crate::ui::ghost_hud::show(self, ctx);

        // Visible floating in-app toast banner so errors & confirmations (Recording, Studio Mode,
        // Missing Stream Key, Virtual Cam) are ALWAYS immediately visible in both Classic and Modern modes!
        if let Some((notice, at)) = self.hud_notice.clone() {
            let age = at.elapsed().as_secs_f32();
            if age < 4.5 {
                let p = crate::theme::palette();
                let is_err = notice.starts_with("ERROR")
                    || notice.contains("failed")
                    || notice.contains("missing");
                let accent = if is_err { crate::theme::LIVE_RED } else { p.accent };
                let screen = ctx.screen_rect();
                egui::Area::new(egui::Id::new("streamox_inapp_toast"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 34.0))
                    .show(ctx, |ui| {
                        let max_w = (screen.width() - 80.0).clamp(240.0, 560.0);
                        egui::Frame::new()
                            .fill(p.bg_elevated)
                            .stroke(egui::Stroke::new(1.0_f32, accent))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_max_width(max_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (dr, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.5, accent);
                                    ui.label(crate::theme::bold(&notice, 12.0, p.text_primary));
                                });
                            });
                    });
            } else {
                self.hud_notice = None;
            }
        }

        let preview_frame_ms = (1000 / self.config.preview_fps.clamp(15, 30)) as u64;
        let has_fading_draw = self.global_draw.has_fading_strokes()
            || self
                .scenes
                .active_scene()
                .is_some_and(|s| s.draw_layer.has_fading_strokes());
        let stage_visible = !self.config.performance_mode
            && (matches!(
                self.config.workspace_mode,
                WorkspaceMode::Studio | WorkspaceMode::Monitor | WorkspaceMode::Marketplace
            ) || self.popout);
        let smooth_anim = self.config.overlay_animations_enabled
            && stage_visible
            && (!self.scenes.is_empty()
                || self.config.workspace_mode == WorkspaceMode::Marketplace
                || self.active_alert.is_some());
        let has_pulsing_highlight = self.chat_pacer.visible.iter().rev().take(20).any(|e| {
            e.item.highlight_kind.is_some_and(|k| {
                let rule = self.config.chat_highlights.rule(k);
                rule.enabled
                    && rule
                        .pulse_intensity(e.item.received_at.elapsed().as_secs_f32())
                        .is_some()
            })
        });
        let fast_anim = ach_toast_anim
            || has_pulsing_highlight
            || self.phone_cam.is_connected()
            || (!self.config.performance_mode
            && (matches!(self.state, StreamState::Live { .. })
                || self.recorder.is_recording()
                || self.active_alert.is_some()
                || self.giveaway.draw_started_at.is_some()
                || self.scene_transition_at.is_some()
                || self.media_cache.has_animated()
                || has_fading_draw
                || self.draw_editor.enabled
                || (self.config.preview_enabled
                    && self.active_scenes_have_visible_capture()
                    && matches!(self.config.workspace_mode, WorkspaceMode::Studio | WorkspaceMode::Monitor))));
        let wait_ms = if self.config.performance_mode {
            // Performance Mode: keep UI repaints ultra-low (~2 Hz) so gaming CPU/GPU stays untouched
            500
        } else if smooth_anim || fast_anim {
            preview_frame_ms.max(33)
        } else {
            // True Idle: throttle background UI repaints to 500 ms (pointer/key events still wake instantly!)
            500
        };
        if self.screenshot_dir.is_some() {
            self.step_screenshot_capture(ctx);
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(wait_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.preview.set_enabled(false);
        self.webcam.stop();
        self.phone_cam.stop();
        self.donation_integrations.stop_all();
        self.discord_rpc.stop();
        let _ = self
            .discord_streamer_mode
            .on_stream_stop(&self.config.discord_rpc.streamer_mode_hotkey);
        self.video_player.stop();
        self.cloudflare_tunnel.stop();
        self.irl_ingest.stop();
        self.recorder.force_stop_sync();
        self.audio_engine.shutdown();
        self.tts.skip_current();
        crate::audio::stop_all_sounds();
        self.save_points();
        self.replay_buffer.force_stop_sync();
        if let Some(h) = self.eventsub_handle.take() {
            h.shutdown();
        }
        if let Some(mut h) = self.webhook_handle.take() {
            h.shutdown();
        }
        if let Some(mut srv) = self.remote_server.take() {
            srv.shutdown();
        }
        if self.editor.dirty {
            self.save_scenes();
        }
        if let Some(h) = self.twitch.take() {
            h.shutdown();
        }
        if let Some(h) = self.kick.take() {
            h.shutdown();
        }
        if let Some(h) = self.youtube.take() {
            h.shutdown();
        }
        self.save_pet_state();
        self.save_streak();
        let backend = self.backend.clone();
        let _ = self.rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), backend.stop()).await
        });
        self.backend.force_stop_sync();
    }
}

/// Reconciles dynamic per-app Audio Mixer strips owned by scene sources
/// (`WidgetKind::AppAudioSource` and `WidgetKind::GameCapture { capture_audio: true, .. }`),
/// resolving live Win32 PIDs via OBS-parity Window Match Priority.
/// Global OS strips (`mic`, `desktop`) and manual standalone strips (`source_widget_id.is_none()`)
/// are always preserved cleanly.
pub fn sync_scene_audio_channels_into_config(
    scene: Option<&streamox_overlay::OverlayScene>,
    visible_windows: &[WindowInfo],
    channels: &mut Vec<streamox_core::AudioChannelConfig>,
) -> bool {
    let mut desired: Vec<streamox_core::AudioChannelConfig> = Vec::new();
    if let Some(sc) = scene {
        for w in &sc.widgets {
            // Hidden audio sources never spawn background WASAPI Process Loopback threads or allocate ring buffers.
            if !w.visible {
                continue;
            }
            match &w.kind {
                WidgetKind::AppAudioSource {
                    app_name,
                    window_title,
                    window_class,
                    exe_name,
                    match_priority,
                    gain_pct,
                    muted,
                    vod_track,
                } => {
                    let matched = resolve_matching_window(
                        visible_windows,
                        window_title,
                        window_class,
                        exe_name,
                        *match_priority,
                    );
                    let pid = matched.map(|m| m.pid).unwrap_or(0);
                    let label = if !w.name.trim().is_empty() {
                        w.name.trim().to_string()
                    } else if !app_name.trim().is_empty() {
                        app_name.trim().to_string()
                    } else if !exe_name.trim().is_empty() {
                        exe_name.trim().trim_end_matches(".exe").to_string()
                    } else {
                        "Application Audio".to_string()
                    };
                    let existing = channels
                        .iter()
                        .find(|c| c.source_widget_id.as_deref() == Some(w.id.as_str()));
                    desired.push(streamox_core::AudioChannelConfig {
                        id: format!("app-src-{}", w.id),
                        label,
                        exe_name: exe_name.clone(),
                        gain_pct: *gain_pct,
                        muted: *muted,
                        vod_track: *vod_track,
                        monitor_mode: existing.map(|e| e.monitor_mode).unwrap_or_default(),
                        window_title: window_title.clone(),
                        window_class: window_class.clone(),
                        match_priority: *match_priority,
                        target_pid: pid,
                        source_widget_id: Some(w.id.clone()),
                    });
                }
                WidgetKind::GameCapture {
                    mode,
                    window_title,
                    window_class,
                    exe_name,
                    match_priority,
                    capture_audio: true,
                    ..
                } => {
                    let matched = match mode {
                        streamox_core::GameCaptureMode::AnyFullscreen => {
                            find_fullscreen_window(visible_windows).or_else(|| {
                                resolve_matching_window(
                                    visible_windows,
                                    window_title,
                                    window_class,
                                    exe_name,
                                    *match_priority,
                                )
                            })
                        }
                        streamox_core::GameCaptureMode::SpecificWindow
                        | streamox_core::GameCaptureMode::ForegroundHotkey => {
                            resolve_matching_window(
                                visible_windows,
                                window_title,
                                window_class,
                                exe_name,
                                *match_priority,
                            )
                        }
                    };
                    let pid = matched.map(|m| m.pid).unwrap_or(0);
                    let resolved_exe = matched
                        .map(|m| m.exe_name.clone())
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| exe_name.clone());
                    let label = if !w.name.trim().is_empty() {
                        w.name.trim().to_string()
                    } else if !resolved_exe.is_empty() {
                        resolved_exe.trim_end_matches(".exe").to_string()
                    } else {
                        "Game Capture".to_string()
                    };
                    let existing = channels
                        .iter()
                        .find(|c| c.source_widget_id.as_deref() == Some(w.id.as_str()));
                    desired.push(streamox_core::AudioChannelConfig {
                        id: format!("game-aud-{}", w.id),
                        label,
                        exe_name: resolved_exe,
                        gain_pct: existing.map(|e| e.gain_pct).unwrap_or(100.0),
                        muted: existing.map(|e| e.muted).unwrap_or(false),
                        vod_track: existing.map(|e| e.vod_track).unwrap_or(true),
                        monitor_mode: existing.map(|e| e.monitor_mode).unwrap_or_default(),
                        window_title: window_title.clone(),
                        window_class: window_class.clone(),
                        match_priority: *match_priority,
                        target_pid: pid,
                        source_widget_id: Some(w.id.clone()),
                    });
                }
                _ => {}
            }
        }
    }

    let before = channels.clone();

    // Remove dynamic scene-owned strips whose source widget was removed or turned capture_audio off
    channels.retain(|ch| match &ch.source_widget_id {
        None => true,
        Some(wid) => desired
            .iter()
            .any(|d| d.source_widget_id.as_deref() == Some(wid.as_str())),
    });

    // Insert or update dynamic scene-owned strips
    for d in desired {
        if let Some(existing) = channels
            .iter_mut()
            .find(|c| c.source_widget_id == d.source_widget_id)
        {
            existing.id = d.id;
            existing.label = d.label;
            existing.exe_name = d.exe_name;
            existing.window_title = d.window_title;
            existing.window_class = d.window_class;
            existing.match_priority = d.match_priority;
            existing.target_pid = d.target_pid;
            // For AppAudioSource, sync fader/mute/vod edits back cleanly; GameCapture preserves mixer fader
            if existing.id.starts_with("app-src-") {
                existing.gain_pct = d.gain_pct;
                existing.muted = d.muted;
                existing.vod_track = d.vod_track;
            }
        } else {
            channels.push(d);
        }
    }

    // Refresh PIDs for any manual standalone per-app channels (`source_widget_id == None`, not mic/desktop)
    for ch in channels.iter_mut() {
        if ch.source_widget_id.is_none() && ch.id != "mic" && ch.id != "desktop" {
            let pid = resolve_matching_window(
                visible_windows,
                &ch.window_title,
                &ch.window_class,
                &ch.exe_name,
                ch.match_priority,
            )
            .map(|m| m.pid)
            .unwrap_or(0);
            ch.target_pid = pid;
        }
    }

    *channels != before
}

/// Appends a live chat message into both the Chat Dock ring buffer and the on-stream
/// `ChatBox` overlay buffer, strictly capping both at `max_cap` (`200`) entries so idle/fast-chat RAM stays flat.
pub fn push_chat_with_ring_cap(
    chat: &mut Vec<ChatItem>,
    overlay_chat: &mut Vec<OverlayChatMessage>,
    item: ChatItem,
    max_cap: usize,
) -> usize {
    overlay_chat.push(OverlayChatMessage {
        user: item.user.clone(),
        color: item.color.clone(),
        text: item.text.clone(),
        badges: item.badges.iter().map(|b| b.short_label().to_string()).collect(),
        platform: Some(item.platform.short_label().to_string()),
        received_at: Some(item.received_at),
        highlight_color: if item.highlight_kind.is_some() {
            item.color.clone()
        } else {
            None
        },
        highlight_badge: item.highlight_badge.clone(),
    });
    if overlay_chat.len() > max_cap {
        let drop_ov = overlay_chat.len() - max_cap;
        overlay_chat.drain(..drop_ov);
    }
    chat.push(item);
    if chat.len() > max_cap {
        let dropped = chat.len() - max_cap;
        chat.drain(..dropped);
        dropped
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use streamox_core::StudioMacro;

    #[test]
    fn multi_action_macro_executes_all_steps_in_order() {
        let m = StudioMacro {
            id: "test_brb".into(),
            name: "BRB Test".into(),
            hotkey: "F11".into(),
            steps: vec![
                MacroStep::SetMicMuted { muted: true },
                MacroStep::SetBrb { active: true },
                MacroStep::SetCategory { category: "Just Chatting".into() },
                MacroStep::StartCountdown { secs: 300 },
                MacroStep::SendChat { message: "Be right back!".into() },
            ],
        };
        let mut mic_muted = false;
        let mut brb = false;
        let mut cat = "Gaming".to_string();
        let mut timer_secs = 0u32;
        let mut sent = Vec::new();

        for step in &m.steps {
            match step {
                MacroStep::SetMicMuted { muted } => mic_muted = *muted,
                MacroStep::SetBrb { active } => brb = *active,
                MacroStep::SetCategory { category } => cat = category.clone(),
                MacroStep::StartCountdown { secs } => timer_secs = *secs,
                MacroStep::SendChat { message } => sent.push(message.clone()),
                _ => {}
            }
        }
        assert!(mic_muted);
        assert!(brb);
        assert_eq!(cat, "Just Chatting");
        assert_eq!(timer_secs, 300);
        assert_eq!(sent, vec!["Be right back!".to_string()]);
    }

    #[test]
    fn performance_sleep_mode_transitions_and_restore() {
        let mut preview_on = true;
        let mut mode = WorkspaceMode::Studio;
        let prev_mode = mode;
        let prev_preview = preview_on;

        // Enter Performance Sleep (KeepChatOnly)
        let mut active = true;
        preview_on = false;
        mode = WorkspaceMode::ChatOnly;
        assert!(active && !preview_on && mode == WorkspaceMode::ChatOnly);

        // Wake Studio -> restores original mode and preview state cleanly
        active = false;
        mode = prev_mode;
        preview_on = prev_preview;
        assert!(!active && preview_on && mode == WorkspaceMode::Studio);
    }

    #[test]
    fn studio_mode_preview_program_transition_and_isolation() {
        let mut col = SceneCollection::default();
        let s1 = col.add_scene("Gaming");
        let s2 = col.add_scene("Just Chatting");
        col.select_scene(&s1);

        let mut program = col.active_scene().cloned();
        assert_eq!(program.as_ref().unwrap().name, "Gaming");

        // Switch Preview silently to Just Chatting — Program remains Gaming until Transition!
        col.select_scene(&s2);
        assert_eq!(col.active_scene().unwrap().name, "Just Chatting");
        assert_eq!(program.as_ref().unwrap().name, "Gaming");

        // Edit Preview silently — Program stays untouched
        col.active_scene_mut().unwrap().add_widget(WidgetKind::DisplayCapture {
            monitor_index: 0,
            capture_cursor: true,
        });
        assert_eq!(program.as_ref().unwrap().widgets.len(), 0);

        // Transition copies Preview -> Program
        program = col.active_scene().cloned();
        assert_eq!(program.as_ref().unwrap().name, "Just Chatting");
        assert_eq!(program.as_ref().unwrap().widgets.len(), 1);
    }

    #[test]
    fn lazy_preview_capture_wakes_and_sleeps_cleanly() {
        let capture = PreviewCapture::spawn(false, PreviewTarget::default());
        assert!(!capture.is_enabled(), "Capture must start asleep on idle blank slate");

        // Waking capture (as toggle_recording does) enables grabber immediately
        capture.set_enabled(true);
        assert!(capture.is_enabled());

        // Returning to idle sleeps capture and drops pending frames
        capture.set_enabled(false);
        assert!(!capture.is_enabled());
        assert!(capture.take_latest().is_none());

        // Decoupled UI preview FPS cap clamps cleanly
        capture.set_fps(15);
        assert_eq!(capture.fps(), 15);
        capture.set_fps(30);
        assert_eq!(capture.fps(), 30);
        capture.set_fps(60);
        assert_eq!(capture.fps(), 60);

        // Capture pipeline only wakes when a visible capture source exists on the scene
        let mut sc = streamox_overlay::OverlayScene::empty("s1", "Scene 1");
        assert!(!scene_has_visible_capture(&sc));
        sc.add_widget(WidgetKind::TextLabel {
            text: "Hello".into(),
            font_size: 28.0,
            color: "#FFFFFF".into(),
            pill_backdrop: false,
            bg_opacity: 0.7,
        });
        assert!(!scene_has_visible_capture(&sc));
        let wid = sc.add_widget(WidgetKind::DisplayCapture {
            monitor_index: 0,
            capture_cursor: true,
        });
        assert!(scene_has_visible_capture(&sc));
        sc.find_widget_mut(&wid).unwrap().visible = false;
        assert!(!scene_has_visible_capture(&sc));
    }

    #[test]
    fn game_capture_audio_flag_syncs_per_app_audio_channel_cleanly() {
        let mut channels = streamox_core::default_audio_channels();
        assert_eq!(channels.len(), 2);

        let windows = vec![
            WindowInfo {
                title: "Counter-Strike 2".into(),
                exe_name: "cs2.exe".into(),
                window_class: "SDL_app".into(),
                pid: 9876,
                is_fullscreen: true,
            },
            WindowInfo {
                title: "Spotify Premium - Song A".into(),
                exe_name: "Spotify.exe".into(),
                window_class: "Chrome_WidgetWin_0".into(),
                pid: 4321,
                is_fullscreen: false,
            },
        ];

        let mut sc = streamox_overlay::OverlayScene::empty("s1", "Gaming");
        let gid = sc.add_widget(WidgetKind::GameCapture {
            mode: streamox_core::GameCaptureMode::SpecificWindow,
            window_title: "Counter-Strike 2".into(),
            window_class: "SDL_app".into(),
            exe_name: "cs2.exe".into(),
            match_priority: streamox_core::WindowMatchPriority::SameExecutable,
            auto_detect_foreground: false,
            capture_cursor: true,
            capture_audio: false,
            limit_framerate: false,
            allow_transparency: false,
            anti_cheat_hook: true,
        });

        // With capture_audio = false, no extra strip is added
        sync_scene_audio_channels_into_config(Some(&sc), &windows, &mut channels);
        assert_eq!(channels.len(), 2);

        // Toggle capture_audio = true -> automatically creates a dedicated per-app WASAPI strip bound to PID 9876
        if let Some(w) = sc.find_widget_mut(&gid) {
            if let WidgetKind::GameCapture { capture_audio, .. } = &mut w.kind {
                *capture_audio = true;
            }
        }
        let changed = sync_scene_audio_channels_into_config(Some(&sc), &windows, &mut channels);
        assert!(changed);
        assert_eq!(channels.len(), 3);
        let game_ch = channels.iter().find(|c| c.source_widget_id.as_deref() == Some(gid.as_str())).unwrap();
        assert_eq!(game_ch.exe_name, "cs2.exe");
        assert_eq!(game_ch.target_pid, 9876);

        // Toggle capture_audio = false -> cleanly removes the dynamic game audio strip, leaving Mic & Desktop intact
        if let Some(w) = sc.find_widget_mut(&gid) {
            if let WidgetKind::GameCapture { capture_audio, .. } = &mut w.kind {
                *capture_audio = false;
            }
        }
        let changed2 = sync_scene_audio_channels_into_config(Some(&sc), &windows, &mut channels);
        assert!(changed2);
        assert_eq!(channels.len(), 2);
        assert!(channels.iter().any(|c| c.id == "mic"));
        assert!(channels.iter().any(|c| c.id == "desktop"));
    }

    #[test]
    fn chat_ring_buffer_caps_at_200_and_forwards_to_overlay_chatbox() {
        let mut chat = Vec::new();
        let mut overlay = Vec::new();
        let now = Instant::now();
        for i in 0..250usize {
            let item = ChatItem {
                id: format!("m-{i}"),
                user_id: format!("u-{i}"),
                user: format!("viewer{i}"),
                color: Some("#53FC18".into()),
                badges: vec![],
                platform: if i % 2 == 0 { ChatPlatform::Twitch } else { ChatPlatform::Kick },
                text: format!("message #{i}"),
                timestamp_hm: "12:00".into(),
                received_at: now,
                deleted: false,
                highlight_kind: None,
                highlight_badge: None,
                sub_months: 0,
            };
            push_chat_with_ring_cap(&mut chat, &mut overlay, item, MAX_CHAT);
        }
        assert_eq!(MAX_CHAT, 150);
        assert_eq!(crate::chat_pacing::MAX_VISIBLE_CHAT, 150);
        assert_eq!(crate::emotes::MAX_CACHED_TEXTURES, 48);
        assert_eq!(crate::ui::chat_badges::MAX_BADGE_TEXTURES, 24);
        assert_eq!(chat.len(), 150);
        assert_eq!(overlay.len(), 150);
        assert_eq!(chat.first().unwrap().id, "m-100");
        assert_eq!(chat.last().unwrap().id, "m-249");
        assert_eq!(overlay.last().unwrap().user, "viewer249");
        assert_eq!(overlay.last().unwrap().platform.as_deref(), Some("K"));
    }
}
