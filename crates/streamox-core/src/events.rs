use crate::pet::PetAction;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum StreamState {
    #[default]
    Offline,
    Starting,
    Live {
        test_mode: bool,
    },
    Reconnecting {
        attempt: u32,
        test_mode: bool,
    },
    Stopping,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum TwitchConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected {
        channel: String,
        authenticated: bool,
    },
    Reconnecting {
        attempt: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StreamStats {
    pub fps: f32,
    pub bitrate_kbps: f32,
    pub dropped_frames: u64,
    pub total_frames: u64,
    pub uptime_secs: u64,
    pub speed: f32,
    pub encoder_used: String,
}

/// Streaming / chat platform origin for unified multi-platform chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatPlatform {
    #[default]
    Twitch,
    Kick,
    YouTube,
}

impl ChatPlatform {
    pub fn short_label(self) -> &'static str {
        match self {
            ChatPlatform::Twitch => "T",
            ChatPlatform::Kick => "K",
            ChatPlatform::YouTube => "YT",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ChatPlatform::Twitch => "Twitch",
            ChatPlatform::Kick => "Kick",
            ChatPlatform::YouTube => "YouTube",
        }
    }

    pub fn label(self) -> &'static str {
        self.name()
    }
}

/// Chat user badges parsed from Twitch IRCv3 tags, Kick sender identity, or YouTube authorDetails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatBadge {
    Broadcaster,
    Moderator,
    Vip,
    Verified,
    Subscriber,
    SubGifter,
    OgFounder,
    FirstTime,
    Staff,
}

impl ChatBadge {
    pub fn short_label(self) -> &'static str {
        match self {
            ChatBadge::Broadcaster => "HOST",
            ChatBadge::Moderator => "MOD",
            ChatBadge::Vip => "VIP",
            ChatBadge::Verified => "VER",
            ChatBadge::Subscriber => "SUB",
            ChatBadge::SubGifter => "GIFT",
            ChatBadge::OgFounder => "OG",
            ChatBadge::FirstTime => "1ST",
            ChatBadge::Staff => "STAFF",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ChatBadge::Broadcaster => "Broadcaster",
            ChatBadge::Moderator => "Moderator",
            ChatBadge::Vip => "VIP",
            ChatBadge::Verified => "Verified",
            ChatBadge::Subscriber => "Subscriber",
            ChatBadge::SubGifter => "Sub Gifter",
            ChatBadge::OgFounder => "OG / Founder",
            ChatBadge::FirstTime => "First-Time Chatter",
            ChatBadge::Staff => "Platform Staff",
        }
    }
}

/// Custom Kick channel subscriber badge tier fetched from Kick channel metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KickSubBadgeTier {
    pub months: u32,
    pub image_url: String,
}

/// Resolves the highest matching Kick custom subscriber badge tier where `tier.months <= sub_months`.
/// Returns `None` if `tiers` is empty or `sub_months` does not qualify for any tier.
pub fn match_kick_sub_badge(
    tiers: &[KickSubBadgeTier],
    sub_months: u32,
) -> Option<&KickSubBadgeTier> {
    tiers
        .iter()
        .filter(|t| !t.image_url.trim().is_empty() && t.months <= sub_months)
        .max_by_key(|t| t.months)
}

/// Distinct chat highlight & ping alert event categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatHighlightKind {
    Donation,
    Kicks,
    Subscription,
    BitsOrSuperChat,
    MentionOrQuestion,
}

impl ChatHighlightKind {
    pub const ALL: [Self; 5] = [
        Self::Donation,
        Self::Kicks,
        Self::Subscription,
        Self::BitsOrSuperChat,
        Self::MentionOrQuestion,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Donation => "hl_donation",
            Self::Kicks => "hl_kicks",
            Self::Subscription => "hl_subscription",
            Self::BitsOrSuperChat => "hl_bits_superchat",
            Self::MentionOrQuestion => "hl_mention",
        }
    }

    pub fn default_color_hex(self) -> &'static str {
        match self {
            Self::Donation => "#FFB800",
            Self::Kicks => "#53FC18",
            Self::Subscription => "#9146FF",
            Self::BitsOrSuperChat => "#A855F7",
            Self::MentionOrQuestion => "#38BDF8",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::Donation => "Donation",
            Self::Kicks => "Kicks",
            Self::Subscription => "Sub / Gift Sub",
            Self::BitsOrSuperChat => "Bits / SuperChat",
            Self::MentionOrQuestion => "@Mention",
        }
    }
}

/// Moderation action triggered from Desktop Chat, Pop-Out Chat, or Mobile Remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ModAction {
    Delete {
        msg_id: String,
        username: String,
    },
    Timeout {
        user_id: String,
        username: String,
        duration_secs: u32,
    },
    Ban {
        user_id: String,
        username: String,
    },
}

/// Category of a viewer/stream alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Follow,
    Sub,
    Raid,
    Donate,
    Shoutout,
    Marker,
    HypeClip,
}

impl AlertKind {
    pub fn label(self) -> &'static str {
        match self {
            AlertKind::Follow => "FOLLOW",
            AlertKind::Sub => "SUB",
            AlertKind::Raid => "RAID",
            AlertKind::Donate => "DONATION",
            AlertKind::Shoutout => "SHOUTOUT",
            AlertKind::Marker => "MARKER",
            AlertKind::HypeClip => "HYPE CLIP",
        }
    }

    pub fn headline(self, user: &str) -> String {
        match self {
            AlertKind::Follow => format!("{user} just followed!"),
            AlertKind::Sub => format!("{user} subscribed!"),
            AlertKind::Raid => format!("{user} is raiding!"),
            AlertKind::Donate => format!("{user} sent a donation!"),
            AlertKind::Shoutout => format!("Shoutout to @{user}!"),
            AlertKind::Marker => "Stream marker".to_string(),
            AlertKind::HypeClip => "Hype Clip Saved!".to_string(),
        }
    }

    pub fn is_alert(self) -> bool {
        !matches!(self, AlertKind::Marker | AlertKind::HypeClip)
    }
}

/// Commands sent from the QR Mobile Remote (or other remote controllers) over `EventBus`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum RemoteCommand {
    SwitchScene { scene_id: String },
    StartStream,
    StopStream,
    ToggleMute,
    ToggleBrb,
    AddMarker,
    TestAlert { kind: AlertKind },
    SendChat { text: String },
    Moderate { mod_action: ModAction },
    SaveClip,
    TogglePrivacyMasks,
    ClearDrawings,
    TriggerSound { id_or_name: String },
    PetAction { action: PetAction },
    CounterStep { delta: i64 },
    TimerToggle,
    TimerReset,
    TimerAddSecs { secs: i64 },
    StartPoll {
        question: String,
        options: Vec<String>,
        duration_secs: u32,
    },
    EndPoll,
    SkipTts,
    RunMacro { macro_id: String },
    ToggleRecord,
    SetCategory { category: String },
    SetStreamInfo {
        title: Option<String>,
        category: Option<String>,
        tags: Option<String>,
    },
    IrlForceBrb { active: bool },
    IrlToggleAutoSwitch,
    IrlLocation { city: String, speed_kmh: f32 },
    IrlGpsUpdate {
        lat: f64,
        lon: f64,
        speed_kmh: f32,
        city: String,
    },
    SetHideMap { hidden: bool },
    ToggleHideMap,
    TogglePanicBlur,
    HeartRateSample { bpm: u16, source: String },
    UpdateTextWidget { widget_id: String, text: String },
    UpdateGoalWidget {
        widget_id: String,
        current: u64,
        target: Option<u64>,
    },
    GiveawayAction { action: String },
    TriggerPanic,
    ResumePanic,
    YouTubeAction {
        action: String,
        url: Option<String>,
    },
    /// v1.5 On-Stream Instant Replay trigger (`0.5x` / `0.75x` / `1.0x`).
    TriggerInstantReplay {
        speed: Option<f32>,
    },
    /// v1.5 Cross-Platform Chat Mini-Game controls (`"race"`, `"trivia"`, `"boss"`).
    StartMiniGame {
        kind: String,
    },
    StopMiniGame,
    /// v1.5 Safe Remote Go Live (owner-PIN authenticated + `confirm_hold: true` guard).
    RemoteGoLive {
        scene: Option<String>,
        category: Option<String>,
        title: Option<String>,
        confirm_hold: bool,
    },
    RemoteStopLive,
    ToggleSleepMode,
    SetStripGain {
        strip_id: String,
        gain_pct: f32,
    },
    ToggleStripMute {
        strip_id: String,
    },
    ToggleStripVod {
        strip_id: String,
    },
    /// Pro Bot & AutoMod remote / moderator actions
    ToggleHateRaidShield,
    BotAddBannedWord {
        word: String,
    },
    BotAddQuote {
        text: String,
    },
    BotToggleCommand {
        trigger: String,
    },
    BotToggleTimer {
        name: String,
    },
}

/// Incoming event from the local Chrome / Edge Extension bridge (`/bridge/*`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "bridge_kind", rename_all = "snake_case")]
pub enum BridgeEvent {
    EmoteSync {
        provider: String,
        channel: String,
        emotes: Vec<(String, String)>,
    },
    TriggerSound {
        name: String,
        url: Option<String>,
        user: Option<String>,
        source: String,
    },
    SendAsset {
        kind: String,
        url: String,
        title: String,
    },
    NowPlaying {
        title: String,
        artist: String,
        source: String,
        playing: bool,
    },
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    ChatMessage {
        id: String,
        user_id: String,
        user: String,
        color: Option<String>,
        badges: Vec<ChatBadge>,
        platform: ChatPlatform,
        text: String,
        timestamp: DateTime<Utc>,
    },
    SendChat(String),
    StreamStatus(StreamState),
    Log(String),
    Stats(StreamStats),
    TwitchConnection(TwitchConnectionState),
    KickConnection(TwitchConnectionState),
    KickChatroomResolved {
        slug: String,
        chatroom_id: u64,
    },
    KickResolveFailed {
        slug: String,
        reason: String,
    },
    KickSubscriberBadges {
        slug: String,
        tiers: Vec<KickSubBadgeTier>,
    },
    ChatHighlightEvent {
        platform: ChatPlatform,
        kind: ChatHighlightKind,
        user: String,
        amount_label: String,
        text: String,
        timestamp: DateTime<Utc>,
    },
    YouTubeConnection(TwitchConnectionState),
    Alert {
        kind: AlertKind,
        user: String,
        detail: String,
        timestamp: String,
    },
    System(String),
    RemoteCommand(RemoteCommand),
    Moderate(ModAction),
    ChatDeleted {
        msg_id: String,
    },
    UserModerated {
        username: String,
        summary: String,
    },
    HudNotice(String),
    Bridge(BridgeEvent),
    IrlTelemetry {
        connected: bool,
        bitrate_kbps: f32,
        rtt_ms: f32,
        signal_quality: u8,
        active_fallback: bool,
    },
    CategoryChanged {
        category: String,
        title_override: Option<String>,
    },
    PollStarted {
        question: String,
        options: Vec<String>,
    },
    PollEnded {
        question: String,
        winner: String,
        total_votes: usize,
    },
    HeartRate {
        bpm: u16,
        source: String,
    },
    IrlGps {
        lat: f64,
        lon: f64,
        speed_kmh: f32,
        city: String,
    },
    ModAudit {
        mod_name: String,
        action: String,
        timestamp: String,
    },
    Shoutout {
        username: String,
        detail: String,
    },
}

/// Central async event bus (cheap to clone).
#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<StreamEvent>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { tx }
    }

    pub fn publish(&self, event: StreamEvent) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<StreamEvent> {
        self.tx.subscribe()
    }

    pub fn log(&self, message: impl Into<String>) {
        self.publish(StreamEvent::Log(message.into()));
    }

    pub fn system(&self, message: impl Into<String>) {
        self.publish(StreamEvent::System(message.into()));
    }

    pub fn hud_notice(&self, message: impl Into<String>) {
        self.publish(StreamEvent::HudNotice(message.into()));
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(512)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alert_roundtrip_over_bus() {
        let bus = EventBus::default();
        let mut rx = bus.subscribe();
        bus.publish(StreamEvent::Alert {
            kind: AlertKind::Sub,
            user: "alice".into(),
            detail: "Tier 1".into(),
            timestamp: "12:00:00".into(),
        });
        match rx.try_recv().unwrap() {
            StreamEvent::Alert { kind, user, .. } => {
                assert_eq!(kind, AlertKind::Sub);
                assert_eq!(user, "alice");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn alert_kind_texts() {
        assert_eq!(AlertKind::Follow.headline("bob"), "bob just followed!");
        assert_eq!(AlertKind::Donate.label(), "DONATION");
        assert!(AlertKind::Raid.is_alert());
        assert!(!AlertKind::Marker.is_alert());
        assert!(!AlertKind::HypeClip.is_alert());
    }
}
