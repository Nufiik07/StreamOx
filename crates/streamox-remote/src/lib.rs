// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Local Wi-Fi QR Mobile Remote (axum + WebSockets) for StreamOx.

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, options, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use streamox_core::{
    BridgeEvent, ChatBadge, ChatPlatform, EventBus, RemoteCommand, StreakApiPayload, StreamEvent,
};
use streamox_mcp::{
    handle_mcp_request, mcp_resources_list, mcp_tools_list, sanitize_mcp_value, JsonRpcRequest,
    JsonRpcResponse, McpToolBridgeRequest, MCP_PROTOCOL_VERSION, MCP_SERVER_NAME,
    MCP_SERVER_VERSION,
};
use streamox_producer::{describe_mod_command, ModeratorPermissions, ProducerConfig};
use tokio::sync::{mpsc, oneshot};

const WEB_APP_HTML: &str = include_str!("web_app.html");
const IRL_CAM_HTML: &str = include_str!("irl_cam.html");
const MOD_APP_HTML: &str = include_str!("mod_app.html");
const GUEST_CAM_HTML: &str = include_str!("guest_cam.html");

const MANIFEST_JSON: &str = r##"{
  "name": "StreamOx Remote",
  "short_name": "StreamOx",
  "display": "standalone",
  "background_color": "#050608",
  "theme_color": "#050608",
  "start_url": "."
}"##;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteSceneItem {
    pub id: String,
    pub name: String,
    pub hotkey: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteSoundItem {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteMacroItem {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteTextWidgetItem {
    pub id: String,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteAudioStrip {
    pub id: String,
    pub label: String,
    pub gain_pct: f32,
    pub muted: bool,
    pub vod_track: bool,
}

/// Request payload for `POST /api/remote/go-live`.
/// SAFETY: `confirm_hold` MUST be `true` (sent only after 2-second hold gesture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RemoteGoLiveRequest {
    #[serde(default)]
    pub scene: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub confirm_hold: bool,
}

impl RemoteGoLiveRequest {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.confirm_hold {
            return Err("confirm_hold must be true (hold Go Live button for 2 seconds)");
        }
        Ok(())
    }
}

/// Readiness checklist returned by `GET /api/remote/preflight`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RemotePreflightResponse {
    pub ready: bool,
    pub ffmpeg_ok: bool,
    pub mic_signal_ok: bool,
    pub active_scene_id: String,
    pub active_category: String,
    pub stream_title: String,
    pub configured_platforms: Vec<String>,
    pub sleep_mode_active: bool,
    pub is_live: bool,
}

impl From<&RemoteSnapshot> for RemotePreflightResponse {
    fn from(s: &RemoteSnapshot) -> Self {
        let ready = s.ffmpeg_ok && !s.configured_platforms.is_empty();
        Self {
            ready,
            ffmpeg_ok: s.ffmpeg_ok,
            mic_signal_ok: s.mic_signal_ok,
            active_scene_id: s.active_scene_id.clone(),
            active_category: s.active_category.clone(),
            stream_title: s.stream_title.clone(),
            configured_platforms: s.configured_platforms.clone(),
            sleep_mode_active: s.sleep_mode_active,
            is_live: s.is_live,
        }
    }
}

/// Bridge payload for `POST /bridge/heartrate` (Pulsoid / HypeRate / custom watch webhook).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartRateWebhookPayload {
    pub bpm: u16,
    #[serde(default = "default_hr_source")]
    pub source: String,
}

fn default_hr_source() -> String {
    "Webhook".into()
}

impl HeartRateWebhookPayload {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(30..=240).contains(&self.bpm) {
            return Err("bpm must be between 30 and 240");
        }
        Ok(())
    }
}

/// Parses a standard Bluetooth GATT Heart Rate Measurement characteristic (`0x2A37`) payload into BPM.
/// Bit 0 of flags byte: `0` = UINT8 BPM at byte 1; `1` = UINT16 little-endian BPM at bytes 1..3.
pub fn parse_ble_heart_rate_bytes(bytes: &[u8]) -> Option<u16> {
    let flags = *bytes.first()?;
    let bpm = if (flags & 0x01) != 0 {
        if bytes.len() < 3 {
            return None;
        }
        u16::from_le_bytes([bytes[1], bytes[2]])
    } else {
        if bytes.len() < 2 {
            return None;
        }
        bytes[1] as u16
    };
    (30..=240).contains(&bpm).then_some(bpm)
}

/// Decoded RGBA frame pushed by `/ws/irl-cam` mobile browser camera.
#[derive(Debug, Clone)]
pub struct BrowserIrlFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub approx_kbps: f32,
    pub seq: u64,
}

/// Bridge payload for `POST /bridge/emote-sync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmoteSyncPayload {
    pub provider: String,
    #[serde(default)]
    pub channel: String,
    pub emotes: Vec<BridgeEmoteItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEmoteItem {
    pub code: String,
    pub url: String,
}

/// Bridge payload for `POST /bridge/trigger-sound`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerSoundPayload {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default = "default_bridge_source")]
    pub source: String,
}

fn default_bridge_source() -> String {
    "Chrome".into()
}

/// Bridge payload for `POST /bridge/send-asset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendAssetPayload {
    /// `"image"` or `"audio"`
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
}

/// Bridge payload for `POST /bridge/now-playing`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NowPlayingPayload {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default = "default_bridge_source")]
    pub source: String,
    #[serde(default = "default_true")]
    pub playing: bool,
}

fn default_true() -> bool {
    true
}

impl EmoteSyncPayload {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.provider.trim().is_empty() {
            return Err("provider is required");
        }
        if self.emotes.is_empty() || self.emotes.len() > 2000 {
            return Err("emotes must contain 1..=2000 items");
        }
        Ok(())
    }
}

impl TriggerSoundPayload {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() {
            return Err("sound name is required");
        }
        Ok(())
    }
}

impl SendAssetPayload {
    pub fn validate(&self) -> Result<(), &'static str> {
        let k = self.kind.trim().to_lowercase();
        if k != "image" && k != "audio" {
            return Err("kind must be 'image' or 'audio'");
        }
        let u = self.url.trim();
        if !(u.starts_with("https://") || u.starts_with("http://")) {
            return Err("url must start with http:// or https://");
        }
        Ok(())
    }
}

impl NowPlayingPayload {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.title.trim().is_empty() {
            return Err("title is required");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteChatEntry {
    pub id: String,
    pub user_id: String,
    pub user: String,
    pub color: Option<String>,
    pub badges: Vec<ChatBadge>,
    #[serde(default)]
    pub platform: ChatPlatform,
    pub text: String,
    pub timestamp_hm: String,
    pub deleted: bool,
}

/// Live state snapshot synchronized from `StreamOxApp` to all connected mobile decks.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteSnapshot {
    pub state_label: String,
    pub is_live: bool,
    pub is_test: bool,
    #[serde(default)]
    pub is_recording: bool,
    pub uptime_secs: u64,
    pub fps: f32,
    pub bitrate_kbps: f32,
    pub dropped_frames: u64,
    pub latency_ms: f32,
    pub mic_muted: bool,
    pub brb_active: bool,
    pub privacy_masks_active: bool,
    pub giveaway_entrants: usize,
    pub channel: String,
    pub can_send_chat: bool,
    pub can_moderate: bool,
    pub active_scene_id: String,
    #[serde(default)]
    pub active_category: String,
    #[serde(default)]
    pub stream_title: String,
    #[serde(default)]
    pub heart_rate_bpm: u16,
    #[serde(default)]
    pub map_hidden: bool,
    #[serde(default)]
    pub panic_active: bool,
    #[serde(default)]
    pub irl_connected: bool,
    #[serde(default)]
    pub irl_bitrate_kbps: f32,
    #[serde(default)]
    pub irl_signal_quality: u8,
    #[serde(default)]
    pub irl_fallback_active: bool,
    #[serde(default)]
    pub irl_auto_switch: bool,
    pub scenes: Vec<RemoteSceneItem>,
    #[serde(default)]
    pub sound_clips: Vec<RemoteSoundItem>,
    #[serde(default)]
    pub macros: Vec<RemoteMacroItem>,
    #[serde(default)]
    pub text_widgets: Vec<RemoteTextWidgetItem>,
    pub recent_chat: Vec<RemoteChatEntry>,
    pub last_notice: Option<String>,
    // v1.5 Streak, Pre-Flight, Audio Strips, Replay & Mini-Games
    #[serde(default)]
    pub streak: StreakApiPayload,
    #[serde(default)]
    pub ffmpeg_ok: bool,
    #[serde(default)]
    pub mic_signal_ok: bool,
    #[serde(default)]
    pub configured_platforms: Vec<String>,
    #[serde(default)]
    pub sleep_mode_active: bool,
    #[serde(default)]
    pub active_minigame: String,
    #[serde(default)]
    pub replay_active: bool,
    #[serde(default)]
    pub audio_strips: Vec<RemoteAudioStrip>,
    // Pro Bot, AutoMod & Anti-Hate-Raid state (strictly non-secret)
    #[serde(default)]
    pub hate_raid_active: bool,
    #[serde(default)]
    pub bot_commands: Vec<(String, bool)>,
    #[serde(default)]
    pub bot_timers: Vec<(String, bool)>,
    #[serde(default)]
    pub quotes_count: usize,
    #[serde(default)]
    pub mod_log_recent: Vec<String>,
}

/// Strictly sanitized Moderator Producer state snapshot.
/// SECURITY INVARIANT: Never contains `stream_key`, `oauth_token`, `client_id`, or `config.toml` secrets.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModSafeSnapshot {
    pub state_label: String,
    pub is_live: bool,
    pub mic_muted: bool,
    pub brb_active: bool,
    pub map_hidden: bool,
    pub panic_active: bool,
    pub active_scene_id: String,
    pub active_category: String,
    pub stream_title: String,
    pub irl_connected: bool,
    pub irl_bitrate_kbps: f32,
    pub heart_rate_bpm: u16,
    pub scenes: Vec<RemoteSceneItem>,
    pub sound_clips: Vec<RemoteSoundItem>,
    pub text_widgets: Vec<RemoteTextWidgetItem>,
    #[serde(default)]
    pub hate_raid_active: bool,
    #[serde(default)]
    pub bot_commands: Vec<(String, bool)>,
    #[serde(default)]
    pub bot_timers: Vec<(String, bool)>,
    #[serde(default)]
    pub quotes_count: usize,
    #[serde(default)]
    pub mod_log_recent: Vec<String>,
}

impl From<&RemoteSnapshot> for ModSafeSnapshot {
    fn from(s: &RemoteSnapshot) -> Self {
        Self {
            state_label: s.state_label.clone(),
            is_live: s.is_live,
            mic_muted: s.mic_muted,
            brb_active: s.brb_active,
            map_hidden: s.map_hidden,
            panic_active: s.panic_active,
            active_scene_id: s.active_scene_id.clone(),
            active_category: s.active_category.clone(),
            stream_title: s.stream_title.clone(),
            irl_connected: s.irl_connected,
            irl_bitrate_kbps: s.irl_bitrate_kbps,
            heart_rate_bpm: s.heart_rate_bpm,
            scenes: s.scenes.clone(),
            sound_clips: s.sound_clips.clone(),
            text_widgets: s.text_widgets.clone(),
            hate_raid_active: s.hate_raid_active,
            bot_commands: s.bot_commands.clone(),
            bot_timers: s.bot_timers.clone(),
            quotes_count: s.quotes_count,
            mod_log_recent: s.mod_log_recent.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum ServerMessage {
    Snapshot { data: RemoteSnapshot },
    ModSnapshot {
        data: ModSafeSnapshot,
        permissions: ModeratorPermissions,
        mod_name: String,
    },
    Notice { text: String },
    Error { text: String },
}

#[derive(Debug, Deserialize)]
struct AuthQuery {
    token: Option<String>,
}

#[derive(Clone)]
struct AppState {
    token: String,
    guest_token: Arc<RwLock<String>>,
    bus: EventBus,
    snapshot: Arc<RwLock<RemoteSnapshot>>,
    producer: Arc<RwLock<ProducerConfig>>,
    clients: Arc<AtomicUsize>,
    irl_frame: Arc<std::sync::Mutex<Option<BrowserIrlFrame>>>,
    irl_seq: Arc<std::sync::atomic::AtomicU64>,
    guest_frame: Arc<std::sync::Mutex<Option<BrowserIrlFrame>>>,
    guest_seq: Arc<std::sync::atomic::AtomicU64>,
    mcp_enabled: Arc<AtomicBool>,
    mcp_require_pin: Arc<AtomicBool>,
    mcp_tx: mpsc::UnboundedSender<McpToolBridgeRequest>,
}

/// Generates a 6-character uppercase alphanumeric session PIN for local Wi-Fi pairing.
pub fn generate_session_pin() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5A17_9C31)
        ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9);
    let mut out = String::with_capacity(6);
    for _ in 0..6 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let idx = ((seed >> 32) as usize) % CHARS.len();
        out.push(CHARS[idx] as char);
    }
    out
}

/// Constant-length token check for the local session PIN.
pub fn validate_token(expected: &str, provided: Option<&str>) -> bool {
    let Some(p) = provided else { return false };
    let a = expected.as_bytes();
    let b = p.trim().as_bytes();
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Detects the machine's primary local LAN IPv4 address (no packets actually sent).
pub fn detect_local_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_ipv4() && !ip.is_loopback() {
        Some(ip.to_string())
    } else {
        None
    }
}

/// Running Mobile Remote + Local MCP server handle. Shuts down gracefully on drop or `shutdown()`.
pub struct RemoteServerHandle {
    pub port: u16,
    pub pin: String,
    pub lan_bound: bool,
    pub guest_token: Arc<RwLock<String>>,
    pub lan_ip: String,
    pub snapshot: Arc<RwLock<RemoteSnapshot>>,
    pub producer: Arc<RwLock<ProducerConfig>>,
    pub browser_irl_frame: Arc<std::sync::Mutex<Option<BrowserIrlFrame>>>,
    pub guest_cam_frame: Arc<std::sync::Mutex<Option<BrowserIrlFrame>>>,
    pub mcp_enabled: Arc<AtomicBool>,
    pub mcp_require_pin: Arc<AtomicBool>,
    mcp_rx: Option<mpsc::UnboundedReceiver<McpToolBridgeRequest>>,
    clients: Arc<AtomicUsize>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl RemoteServerHandle {
    pub fn mcp_url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }

    pub fn set_mcp_settings(&self, enabled: bool, require_pin: bool) {
        self.mcp_enabled.store(enabled, Ordering::SeqCst);
        self.mcp_require_pin.store(require_pin, Ordering::SeqCst);
    }

    pub fn take_mcp_receiver(&mut self) -> Option<mpsc::UnboundedReceiver<McpToolBridgeRequest>> {
        self.mcp_rx.take()
    }

    pub fn url(&self) -> String {
        format!("http://{}:{}/?token={}", self.lan_ip, self.port, self.pin)
    }

    pub fn url_for_host(&self, host: &str) -> String {
        format!("http://{}:{}/?token={}", host, self.port, self.pin)
    }

    pub fn irl_cam_url_for_host(&self, host: &str) -> String {
        format!("http://{}:{}/irl-cam?token={}", host, self.port, self.pin)
    }

    pub fn mod_url_for_base(&self, base_url: &str, mod_token: &str) -> String {
        format!("{}/mod?token={}", base_url.trim_end_matches('/'), mod_token)
    }

    pub fn guest_invite_url_for_base(&self, base_url: &str) -> String {
        let gt = self.guest_token.read().unwrap().clone();
        format!("{}/guest?token={}", base_url.trim_end_matches('/'), gt)
    }

    pub fn regenerate_guest_token(&self) -> String {
        let nt = streamox_producer::generate_mod_token("guest");
        *self.guest_token.write().unwrap() = nt.clone();
        nt
    }

    pub fn take_latest_guest_frame(&self) -> Option<BrowserIrlFrame> {
        self.guest_cam_frame.lock().unwrap().take()
    }

    pub fn update_producer_config(&self, cfg: ProducerConfig) {
        if let Ok(mut g) = self.producer.write() {
            *g = cfg;
        }
    }

    pub fn take_latest_browser_irl_frame(&self) -> Option<BrowserIrlFrame> {
        self.browser_irl_frame.lock().unwrap().take()
    }

    pub fn connected_clients(&self) -> usize {
        self.clients.load(Ordering::Relaxed)
    }

    pub fn update_snapshot(&self, snap: RemoteSnapshot) {
        if let Ok(mut guard) = self.snapshot.write() {
            *guard = snap;
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for RemoteServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Starts the local Wi-Fi Mobile Remote + `/mcp` server on `0.0.0.0:{port}`.
pub async fn start_remote_server(
    port: u16,
    bus: EventBus,
    initial_snapshot: RemoteSnapshot,
) -> anyhow::Result<RemoteServerHandle> {
    start_server_internal(port, true, true, false, bus, initial_snapshot).await
}

/// Starts the server on either `0.0.0.0:{port}` (Mobile Remote + MCP) or strictly `127.0.0.1:{port}` (MCP-only).
pub async fn start_server_with_options(
    port: u16,
    bind_lan: bool,
    mcp_enabled: bool,
    mcp_require_pin: bool,
    bus: EventBus,
    initial_snapshot: RemoteSnapshot,
) -> anyhow::Result<RemoteServerHandle> {
    start_server_internal(port, bind_lan, mcp_enabled, mcp_require_pin, bus, initial_snapshot).await
}

async fn start_server_internal(
    port: u16,
    bind_lan: bool,
    mcp_enabled_init: bool,
    mcp_require_pin_init: bool,
    bus: EventBus,
    initial_snapshot: RemoteSnapshot,
) -> anyhow::Result<RemoteServerHandle> {
    let pin = generate_session_pin();
    let guest_token = Arc::new(RwLock::new(streamox_producer::generate_mod_token("guest-init")));
    let lan_ip = detect_local_ipv4().unwrap_or_else(|| "127.0.0.1".to_string());
    let snapshot = Arc::new(RwLock::new(initial_snapshot));
    let producer = Arc::new(RwLock::new(ProducerConfig::default()));
    let clients = Arc::new(AtomicUsize::new(0));
    let irl_frame = Arc::new(std::sync::Mutex::new(None));
    let irl_seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let guest_frame = Arc::new(std::sync::Mutex::new(None));
    let guest_seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mcp_enabled = Arc::new(AtomicBool::new(mcp_enabled_init));
    let mcp_require_pin = Arc::new(AtomicBool::new(mcp_require_pin_init));
    let (mcp_tx, mcp_rx) = mpsc::unbounded_channel();

    let state = AppState {
        token: pin.clone(),
        guest_token: guest_token.clone(),
        bus: bus.clone(),
        snapshot: snapshot.clone(),
        producer: producer.clone(),
        clients: clients.clone(),
        irl_frame: irl_frame.clone(),
        irl_seq,
        guest_frame: guest_frame.clone(),
        guest_seq,
        mcp_enabled: mcp_enabled.clone(),
        mcp_require_pin: mcp_require_pin.clone(),
        mcp_tx,
    };

    let router = Router::new()
        .route("/", get(serve_index))
        .route("/irl-cam", get(serve_irl_cam))
        .route("/guest", get(serve_guest_cam))
        .route("/mod", get(serve_mod_console))
        .route("/manifest.json", get(serve_manifest))
        .route("/ws", get(ws_handler))
        .route("/ws/irl-cam", get(ws_irl_cam_handler))
        .route("/ws/guest", get(ws_guest_cam_handler))
        .route("/ws/mod", get(ws_mod_handler))
        // Native StreamOx MCP JSON-RPC 2.0 endpoint (localhost / optional Bearer PIN)
        .route("/mcp", post(mcp_jsonrpc_handler).options(bridge_preflight))
        // v1.5 Streak & Safe Remote Go Live REST API (Owner-PIN protected)
        .route("/api/streak", get(api_get_streak).options(bridge_preflight))
        .route("/api/remote/preflight", get(api_remote_preflight).options(bridge_preflight))
        .route("/api/remote/go-live", post(api_remote_go_live).options(bridge_preflight))
        .route("/api/remote/stop-live", post(api_remote_stop_live).options(bridge_preflight))
        .route("/api/{*rest}", options(bridge_preflight))
        // Local Chrome / Edge Extension & Sensor Bridge (`/bridge/*`, PIN-authenticated + CORS)
        .route("/bridge/ping", get(bridge_ping).options(bridge_preflight))
        .route("/bridge/emote-sync", post(bridge_emote_sync).options(bridge_preflight))
        .route("/bridge/trigger-sound", post(bridge_trigger_sound).options(bridge_preflight))
        .route("/bridge/send-asset", post(bridge_send_asset).options(bridge_preflight))
        .route("/bridge/now-playing", post(bridge_now_playing).options(bridge_preflight))
        .route("/bridge/heartrate", post(bridge_heartrate).options(bridge_preflight))
        .route("/bridge/command", post(bridge_command).options(bridge_preflight))
        .route("/bridge/{*rest}", options(bridge_preflight))
        .with_state(state);

    let addr = if bind_lan {
        SocketAddr::from(([0, 0, 0, 0], port))
    } else {
        SocketAddr::from(([127, 0, 0, 1], port))
    };
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let (tx, rx) = oneshot::channel::<()>();

    if bind_lan {
        bus.log(format!("Mobile Remote + MCP listening on http://{lan_ip}:{port} (PIN {pin}, MCP http://127.0.0.1:{port}/mcp)"));
    } else {
        bus.log(format!("StreamOx MCP Server listening on http://127.0.0.1:{port}/mcp"));
    }

    tokio::spawn(async move {
        let svc = router.into_make_service_with_connect_info::<SocketAddr>();
        let server = axum::serve(listener, svc).with_graceful_shutdown(async {
            let _ = rx.await;
        });
        if let Err(e) = server.await {
            bus.log(format!("Remote/MCP server error: {e}"));
        }
    });

    Ok(RemoteServerHandle {
        port,
        pin,
        lan_bound: bind_lan,
        guest_token,
        lan_ip,
        snapshot,
        producer,
        browser_irl_frame: irl_frame,
        guest_cam_frame: guest_frame,
        mcp_enabled,
        mcp_require_pin,
        mcp_rx: Some(mcp_rx),
        clients,
        shutdown_tx: Some(tx),
    })
}

async fn mcp_jsonrpc_handler(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    if !state.mcp_enabled.load(Ordering::SeqCst) {
        return bridge_response(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({
                "jsonrpc": "2.0",
                "id": req.id.unwrap_or(serde_json::Value::Null),
                "error": { "code": -32001, "message": "StreamOx MCP server is disabled in Settings -> AI & MCP." }
            }),
        );
    }

    // Security: strictly require loopback peer OR valid PIN/Bearer token
    let bearer_tok = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")));
    let hdr_tok = headers
        .get("x-streamox-token")
        .and_then(|v| v.to_str().ok());
    let provided = bearer_tok.or(hdr_tok).or(q.token.as_deref());
    let require_pin = state.mcp_require_pin.load(Ordering::SeqCst);

    if (!peer.ip().is_loopback() || require_pin) && !validate_token(&state.token, provided) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({
                "jsonrpc": "2.0",
                "id": req.id.unwrap_or(serde_json::Value::Null),
                "error": { "code": -32002, "message": "Unauthorized MCP request (provide Bearer PIN or connect from localhost)." }
            }),
        );
    }

    let id = req.id.clone().unwrap_or(serde_json::Value::Null);
    match req.method.as_str() {
        "initialize" => (
            StatusCode::OK,
            cors_headers(),
            Json(JsonRpcResponse::ok(
                id,
                serde_json::json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": MCP_SERVER_NAME,
                        "version": MCP_SERVER_VERSION
                    }
                }),
            )),
        )
            .into_response(),
        "notifications/initialized" | "notifications/cancelled" => {
            (StatusCode::NO_CONTENT, cors_headers()).into_response()
        }
        "ping" => (
            StatusCode::OK,
            cors_headers(),
            Json(JsonRpcResponse::ok(id, serde_json::json!({}))),
        )
            .into_response(),
        "tools/list" => (
            StatusCode::OK,
            cors_headers(),
            Json(JsonRpcResponse::ok(
                id,
                serde_json::json!({ "tools": mcp_tools_list() }),
            )),
        )
            .into_response(),
        "resources/list" => (
            StatusCode::OK,
            cors_headers(),
            Json(JsonRpcResponse::ok(
                id,
                serde_json::json!({ "resources": mcp_resources_list() }),
            )),
        )
            .into_response(),
        "tools/call" | "resources/read" => {
            let (tool_name, args) = if req.method == "resources/read" {
                ("streamox_get_state".to_string(), serde_json::json!({}))
            } else {
                let name = req
                    .params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let a = req
                    .params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!({}));
                (name, a)
            };

            if tool_name == "start_stream" || tool_name == "streamox_start_stream" {
                let resp = handle_mcp_request(&req, |_, _| Err("forbidden".into()))
                    .unwrap_or_else(|| JsonRpcResponse::err(id, -32600, "blocked"));
                return (StatusCode::OK, cors_headers(), Json(resp)).into_response();
            }

            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .mcp_tx
                .send(McpToolBridgeRequest {
                    tool_name,
                    arguments: args,
                    reply_tx,
                })
                .is_err()
            {
                return (
                    StatusCode::OK,
                    cors_headers(),
                    Json(JsonRpcResponse::err(
                        id,
                        -32003,
                        "StreamOx UI bridge is not attached",
                    )),
                )
                    .into_response();
            }

            let exec_res = match tokio::time::timeout(std::time::Duration::from_secs(6), reply_rx).await {
                Ok(Ok(r)) => r,
                Ok(Err(_)) => Err("StreamOx UI closed before answering".into()),
                Err(_) => Err("Timed out waiting for StreamOx UI response".into()),
            };

            let resp = handle_mcp_request(&req, |_, _| {
                exec_res.map(|mut v| {
                    sanitize_mcp_value(&mut v);
                    v
                })
            })
            .unwrap_or_else(|| JsonRpcResponse::ok(id, serde_json::json!({})));
            (StatusCode::OK, cors_headers(), Json(resp)).into_response()
        }
        _ => {
            let resp = handle_mcp_request(&req, |_, _| Err("unsupported".into()))
                .unwrap_or_else(|| JsonRpcResponse::ok(id, serde_json::json!({})));
            (StatusCode::OK, cors_headers(), Json(resp)).into_response()
        }
    }
}

async fn serve_guest_cam(State(st): State<AppState>, Query(q): Query<AuthQuery>) -> Response {
    let expected = st.guest_token.read().unwrap().clone();
    if !validate_token(&expected, q.token.as_deref()) && !validate_token(&st.token, q.token.as_deref()) {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<h1>401 Unauthorized</h1><p>Guest invite link is invalid or expired.</p>"),
        )
            .into_response();
    }
    Html(GUEST_CAM_HTML).into_response()
}

async fn ws_guest_cam_handler(
    ws: WebSocketUpgrade,
    State(st): State<AppState>,
    Query(q): Query<AuthQuery>,
) -> Response {
    let expected = st.guest_token.read().unwrap().clone();
    if !validate_token(&expected, q.token.as_deref()) && !validate_token(&st.token, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| handle_guest_cam_socket(socket, st))
}

async fn handle_guest_cam_socket(mut socket: WebSocket, st: AppState) {
    st.bus.system("Guest Cam connected (/guest)");
    while let Some(Ok(msg)) = socket.next().await {
        if let Message::Binary(bytes) = msg {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let seq = st.guest_seq.fetch_add(1, Ordering::SeqCst) + 1;
                *st.guest_frame.lock().unwrap() = Some(BrowserIrlFrame {
                    width: w,
                    height: h,
                    rgba: rgba.into_raw(),
                    approx_kbps: 500.0,
                    seq,
                });
            }
        }
    }
    st.bus.system("Guest Cam disconnected");
}

async fn serve_irl_cam(State(st): State<AppState>, Query(q): Query<AuthQuery>) -> Response {
    if !validate_token(&st.token, q.token.as_deref()) {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<h1>401 Unauthorized</h1><p>Scan the StreamOx IRL QR code to connect.</p>"),
        )
            .into_response();
    }
    Html(IRL_CAM_HTML).into_response()
}

async fn ws_irl_cam_handler(
    ws: WebSocketUpgrade,
    State(st): State<AppState>,
    Query(q): Query<AuthQuery>,
) -> Response {
    if !validate_token(&st.token, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| handle_irl_cam_socket(socket, st))
}

async fn handle_irl_cam_socket(mut socket: WebSocket, st: AppState) {
    st.bus.log("IRL Browser Camera connected (/ws/irl-cam)");
    let mut last_t = std::time::Instant::now();
    let mut bytes_acc: usize = 0;
    let mut approx_kbps: f32 = 800.0;
    while let Some(Ok(msg)) = socket.next().await {
        if let Message::Binary(bytes) = msg {
            bytes_acc += bytes.len();
            let elapsed = last_t.elapsed().as_secs_f32();
            if elapsed >= 0.8 {
                approx_kbps = (bytes_acc as f32 * 8.0) / (elapsed * 1000.0);
                bytes_acc = 0;
                last_t = std::time::Instant::now();
            }
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let seq = st.irl_seq.fetch_add(1, Ordering::SeqCst) + 1;
                *st.irl_frame.lock().unwrap() = Some(BrowserIrlFrame {
                    width: w,
                    height: h,
                    rgba: rgba.into_raw(),
                    approx_kbps,
                    seq,
                });
            }
        }
    }
    st.bus.log("IRL Browser Camera disconnected");
}

async fn serve_index(State(state): State<AppState>, Query(q): Query<AuthQuery>) -> Response {
    if !validate_token(&state.token, q.token.as_deref()) {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<!doctype html><body style='background:#050608;color:#F3F6FC;font-family:sans-serif;padding:24px'><h2>StreamOx Remote</h2><p>Invalid or missing session PIN. Scan the QR code inside StreamOx.</p></body>"),
        )
            .into_response();
    }
    Html(WEB_APP_HTML).into_response()
}

async fn serve_manifest() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/manifest+json")], MANIFEST_JSON)
}

fn cors_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type, x-streamox-token, authorization"),
    );
    h
}

fn bridge_response(status: StatusCode, body: serde_json::Value) -> Response {
    (status, cors_headers(), Json(body)).into_response()
}

fn check_bridge_auth(state: &AppState, headers: &HeaderMap, q: &AuthQuery) -> bool {
    let hdr_tok = headers
        .get("x-streamox-token")
        .and_then(|v| v.to_str().ok());
    validate_token(&state.token, hdr_tok.or(q.token.as_deref()))
}

async fn bridge_preflight(_method: Method) -> impl IntoResponse {
    (StatusCode::NO_CONTENT, cors_headers())
}

fn check_owner_api_auth(state: &AppState, headers: &HeaderMap, q: &AuthQuery) -> bool {
    let bearer_tok = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")));
    let hdr_tok = headers
        .get("x-streamox-token")
        .and_then(|v| v.to_str().ok());
    validate_token(&state.token, bearer_tok.or(hdr_tok).or(q.token.as_deref()))
}

async fn api_get_streak(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
) -> Response {
    if !check_owner_api_auth(&state, &headers, &q) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({"ok": false, "error": "owner PIN required"}),
        );
    }
    let snap = state.snapshot.read().ok().map(|g| g.clone()).unwrap_or_default();
    bridge_response(StatusCode::OK, serde_json::json!(snap.streak))
}

async fn api_remote_preflight(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
) -> Response {
    if !check_owner_api_auth(&state, &headers, &q) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({"ok": false, "error": "owner PIN required"}),
        );
    }
    let snap = state.snapshot.read().ok().map(|g| g.clone()).unwrap_or_default();
    let pre = RemotePreflightResponse::from(&snap);
    bridge_response(StatusCode::OK, serde_json::json!(pre))
}

async fn api_remote_go_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(req): Json<RemoteGoLiveRequest>,
) -> Response {
    if !check_owner_api_auth(&state, &headers, &q) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({"ok": false, "error": "unauthorized: valid owner PIN required for Go Live"}),
        );
    }
    if let Err(e) = req.validate() {
        return bridge_response(
            StatusCode::BAD_REQUEST,
            serde_json::json!({"ok": false, "error": e}),
        );
    }
    state.bus.publish(StreamEvent::RemoteCommand(RemoteCommand::RemoteGoLive {
        scene: req.scene,
        category: req.category,
        title: req.title,
        confirm_hold: true,
    }));
    bridge_response(
        StatusCode::OK,
        serde_json::json!({"ok": true, "message": "Remote Go Live dispatched"}),
    )
}

async fn api_remote_stop_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
) -> Response {
    if !check_owner_api_auth(&state, &headers, &q) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({"ok": false, "error": "unauthorized: valid owner PIN required"}),
        );
    }
    state
        .bus
        .publish(StreamEvent::RemoteCommand(RemoteCommand::RemoteStopLive));
    bridge_response(
        StatusCode::OK,
        serde_json::json!({"ok": true, "message": "Remote Stop Live dispatched"}),
    )
}

async fn bridge_ping(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({"ok": false, "error": "invalid session PIN"}),
        );
    }
    let snap = state.snapshot.read().ok().map(|g| g.clone()).unwrap_or_default();
    bridge_response(
        StatusCode::OK,
        serde_json::json!({
            "ok": true,
            "version": env!("CARGO_PKG_VERSION"),
            "state_label": snap.state_label,
            "is_live": snap.is_live,
            "mic_muted": snap.mic_muted,
            "active_scene_id": snap.active_scene_id,
            "scenes": snap.scenes,
            "sound_clips": snap.sound_clips,
        }),
    )
}

async fn bridge_emote_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(payload): Json<EmoteSyncPayload>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    if let Err(e) = payload.validate() {
        return bridge_response(StatusCode::BAD_REQUEST, serde_json::json!({"ok": false, "error": e}));
    }
    let count = payload.emotes.len();
    let emotes = payload.emotes.into_iter().map(|e| (e.code, e.url)).collect();
    state.bus.publish(StreamEvent::Bridge(BridgeEvent::EmoteSync {
        provider: payload.provider,
        channel: payload.channel,
        emotes,
    }));
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true, "synced": count}))
}

async fn bridge_trigger_sound(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(payload): Json<TriggerSoundPayload>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    if let Err(e) = payload.validate() {
        return bridge_response(StatusCode::BAD_REQUEST, serde_json::json!({"ok": false, "error": e}));
    }
    state.bus.publish(StreamEvent::Bridge(BridgeEvent::TriggerSound {
        name: payload.name,
        url: payload.url,
        user: payload.user,
        source: payload.source,
    }));
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true}))
}

async fn bridge_send_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(payload): Json<SendAssetPayload>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    if let Err(e) = payload.validate() {
        return bridge_response(StatusCode::BAD_REQUEST, serde_json::json!({"ok": false, "error": e}));
    }
    state.bus.publish(StreamEvent::Bridge(BridgeEvent::SendAsset {
        kind: payload.kind,
        url: payload.url,
        title: payload.title,
    }));
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true}))
}

async fn bridge_now_playing(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(payload): Json<NowPlayingPayload>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    if let Err(e) = payload.validate() {
        return bridge_response(StatusCode::BAD_REQUEST, serde_json::json!({"ok": false, "error": e}));
    }
    state.bus.publish(StreamEvent::Bridge(BridgeEvent::NowPlaying {
        title: payload.title,
        artist: payload.artist,
        source: payload.source,
        playing: payload.playing,
    }));
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true}))
}

async fn bridge_heartrate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(payload): Json<HeartRateWebhookPayload>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    if let Err(e) = payload.validate() {
        return bridge_response(StatusCode::BAD_REQUEST, serde_json::json!({"ok": false, "error": e}));
    }
    state.bus.publish(StreamEvent::HeartRate {
        bpm: payload.bpm,
        source: payload.source,
    });
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true, "bpm": payload.bpm}))
}

async fn bridge_command(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuthQuery>,
    Json(cmd): Json<RemoteCommand>,
) -> Response {
    if !check_bridge_auth(&state, &headers, &q) {
        return bridge_response(StatusCode::UNAUTHORIZED, serde_json::json!({"ok": false, "error": "unauthorized"}));
    }
    state.bus.publish(StreamEvent::RemoteCommand(cmd));
    bridge_response(StatusCode::OK, serde_json::json!({"ok": true}))
}

fn resolve_mod_token(state: &AppState, token: Option<&str>) -> Option<(String, ModeratorPermissions, bool)> {
    let tok = token?.trim();
    if tok.is_empty() {
        return None;
    }
    if let Ok(p) = state.producer.read() {
        if p.enabled {
            if let Some(m) = p.find_by_token(tok) {
                return Some((m.name.clone(), m.permissions.clone(), false));
            }
        }
    }
    // Allow host PIN in local test mode for instant self-testing
    if validate_token(&state.token, Some(tok)) {
        return Some((
            "HostTest".to_string(),
            ModeratorPermissions {
                start_stop_stream: true,
                ..ModeratorPermissions::default()
            },
            true,
        ));
    }
    None
}

async fn serve_mod_console(State(state): State<AppState>, Query(q): Query<AuthQuery>) -> Response {
    if resolve_mod_token(&state, q.token.as_deref()).is_none() {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<!doctype html><body style='background:#050608;color:#F3F6FC;font-family:sans-serif;padding:24px'><h2>StreamOx Moderator Producer</h2><p>Invalid or revoked moderator invite token.</p></body>"),
        )
            .into_response();
    }
    Html(MOD_APP_HTML).into_response()
}

async fn ws_mod_handler(
    State(state): State<AppState>,
    Query(q): Query<AuthQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(tok) = q.token.clone() else {
        return (StatusCode::UNAUTHORIZED, "Missing moderator token").into_response();
    };
    if resolve_mod_token(&state, Some(&tok)).is_none() {
        return (StatusCode::UNAUTHORIZED, "Invalid moderator token").into_response();
    }
    ws.on_upgrade(move |socket| handle_mod_socket(socket, state, tok))
}

async fn handle_mod_socket(socket: WebSocket, state: AppState, mod_token: String) {
    state.clients.fetch_add(1, Ordering::Relaxed);
    let (mut sender, mut receiver) = socket.split();
    let mut bus_rx = state.bus.subscribe();
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(850));

    let build_msg = |st: &AppState, tok: &str| -> Option<String> {
        let (name, perms, _) = resolve_mod_token(st, Some(tok))?;
        let snap = st.snapshot.read().ok().map(|g| ModSafeSnapshot::from(&*g))?;
        serde_json::to_string(&ServerMessage::ModSnapshot {
            data: snap,
            permissions: perms,
            mod_name: name,
        })
        .ok()
    };

    if let Some(txt) = build_msg(&state, &mod_token) {
        let _ = sender.send(Message::Text(txt.into())).await;
    }

    loop {
        tokio::select! {
            _ = tick.tick() => {
                if let Some(txt) = build_msg(&state, &mod_token) {
                    if sender.send(Message::Text(txt.into())).await.is_err() {
                        break;
                    }
                } else {
                    break;
                }
            }
            ev = bus_rx.recv() => {
                if let Ok(StreamEvent::HudNotice(n)) = ev {
                    if let Ok(txt) = serde_json::to_string(&ServerMessage::Notice { text: n }) {
                        if sender.send(Message::Text(txt.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(txt))) => {
                        if let Ok(cmd) = serde_json::from_str::<RemoteCommand>(txt.as_str()) {
                            let is_host = validate_token(&state.token, Some(&mod_token));
                            let auth_res: Result<String, &'static str> = if is_host {
                                Ok("HostTest".into())
                            } else if let Ok(p) = state.producer.read() {
                                p.authorize_command(&mod_token, &cmd).map(|m| m.name.clone())
                            } else {
                                Err("Producer lock error")
                            };
                            match auth_res {
                                Ok(who) => {
                                    let desc = describe_mod_command(&cmd);
                                    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
                                    state.bus.publish(StreamEvent::ModAudit {
                                        mod_name: who.clone(),
                                        action: desc,
                                        timestamp: ts,
                                    });
                                    state.bus.publish(StreamEvent::RemoteCommand(cmd));
                                }
                                Err(reason) => {
                                    if let Ok(err_txt) = serde_json::to_string(&ServerMessage::Error { text: reason.into() }) {
                                        let _ = sender.send(Message::Text(err_txt.into())).await;
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
    state.clients.fetch_sub(1, Ordering::Relaxed);
}

async fn ws_handler(
    State(state): State<AppState>,
    Query(q): Query<AuthQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !validate_token(&state.token, q.token.as_deref()) {
        return (StatusCode::UNAUTHORIZED, "Invalid session token").into_response();
    }
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    state.clients.fetch_add(1, Ordering::Relaxed);
    let (mut sender, mut receiver) = socket.split();
    let mut bus_rx = state.bus.subscribe();
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(750));

    // Send immediate snapshot (drop RwLockReadGuard before `.await`)
    let initial = state.snapshot.read().ok().map(|g| g.clone());
    if let Some(snap) = initial {
        if let Ok(txt) = serde_json::to_string(&ServerMessage::Snapshot { data: snap }) {
            let _ = sender.send(Message::Text(txt.into())).await;
        }
    }

    loop {
        tokio::select! {
            _ = tick.tick() => {
                let snap = state.snapshot.read().ok().map(|g| g.clone());
                if let Some(s) = snap {
                    if let Ok(txt) = serde_json::to_string(&ServerMessage::Snapshot { data: s }) {
                        if sender.send(Message::Text(txt.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
            ev = bus_rx.recv() => {
                match ev {
                    Ok(StreamEvent::HudNotice(n)) => {
                        if let Ok(txt) = serde_json::to_string(&ServerMessage::Notice { text: n }) {
                            if sender.send(Message::Text(txt.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Ok(StreamEvent::ChatMessage { .. })
                    | Ok(StreamEvent::StreamStatus(_))
                    | Ok(StreamEvent::ChatDeleted { .. })
                    | Ok(StreamEvent::UserModerated { .. }) => {
                        let snap = state.snapshot.read().ok().map(|g| g.clone());
                        if let Some(s) = snap {
                            if let Ok(txt) = serde_json::to_string(&ServerMessage::Snapshot { data: s }) {
                                if sender.send(Message::Text(txt.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(txt))) => {
                        if let Ok(cmd) = serde_json::from_str::<RemoteCommand>(txt.as_str()) {
                            state.bus.publish(StreamEvent::RemoteCommand(cmd));
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    state.clients.fetch_sub(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use streamox_core::{AlertKind, ModAction};

    #[test]
    fn pin_and_token_validation() {
        let pin = generate_session_pin();
        assert_eq!(pin.len(), 6);
        assert!(pin.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert!(validate_token(&pin, Some(&pin)));
        assert!(!validate_token(&pin, Some("WRONG1")));
        assert!(!validate_token(&pin, None));
        assert!(!validate_token("", Some("")));
    }

    #[test]
    fn remote_protocol_roundtrip() {
        let cmds = [
            RemoteCommand::SwitchScene { scene_id: "scene-gaming".into() },
            RemoteCommand::ToggleMute,
            RemoteCommand::ToggleBrb,
            RemoteCommand::SaveClip,
            RemoteCommand::ClearDrawings,
            RemoteCommand::TriggerSound { id_or_name: "clip-1".into() },
            RemoteCommand::TestAlert { kind: AlertKind::Sub },
            RemoteCommand::Moderate {
                mod_action: ModAction::Timeout {
                    user_id: "42".into(),
                    username: "troll".into(),
                    duration_secs: 60,
                },
            },
        ];
        for c in cmds {
            let j = serde_json::to_string(&c).unwrap();
            let back: RemoteCommand = serde_json::from_str(&j).unwrap();
            assert_eq!(c, back);
        }
    }

    #[test]
    fn bridge_payload_validation() {
        let ok_emote = EmoteSyncPayload {
            provider: "7tv".into(),
            channel: "demo".into(),
            emotes: vec![BridgeEmoteItem {
                code: "KEKW".into(),
                url: "https://cdn.7tv.app/emote/1/2x.webp".into(),
            }],
        };
        assert!(ok_emote.validate().is_ok());

        let bad_emote = EmoteSyncPayload {
            provider: "7tv".into(),
            channel: "".into(),
            emotes: vec![],
        };
        assert!(bad_emote.validate().is_err());

        let ok_asset = SendAssetPayload {
            kind: "image".into(),
            url: "https://example.com/pic.png".into(),
            title: "pic".into(),
        };
        assert!(ok_asset.validate().is_ok());

        let bad_asset = SendAssetPayload {
            kind: "script".into(),
            url: "javascript:alert(1)".into(),
            title: "".into(),
        };
        assert!(bad_asset.validate().is_err());

        let ok_snd = TriggerSoundPayload {
            name: "Bruh".into(),
            url: None,
            user: Some("viewer".into()),
            source: "Blerp".into(),
        };
        assert!(ok_snd.validate().is_ok());

        let ok_np = NowPlayingPayload {
            title: "Synthwave".into(),
            artist: "FM-84".into(),
            source: "Spotify".into(),
            playing: true,
        };
        assert!(ok_np.validate().is_ok());
    }

    #[test]
    fn heart_rate_ble_and_webhook_payload_parsing() {
        // 8-bit BLE GATT HR measurement (flags bit 0 = 0, BPM = 92)
        assert_eq!(parse_ble_heart_rate_bytes(&[0x00, 92]), Some(92));
        // 16-bit BLE GATT HR measurement (flags bit 0 = 1, BPM = 148 LE)
        assert_eq!(parse_ble_heart_rate_bytes(&[0x01, 148, 0]), Some(148));
        // Out of physiological bounds rejected
        assert_eq!(parse_ble_heart_rate_bytes(&[0x00, 10]), None);
        assert_eq!(parse_ble_heart_rate_bytes(&[]), None);

        let ok_hr = HeartRateWebhookPayload { bpm: 134, source: "Pulsoid".into() };
        assert!(ok_hr.validate().is_ok());
        let bad_hr = HeartRateWebhookPayload { bpm: 5, source: "Noise".into() };
        assert!(bad_hr.validate().is_err());
    }

    #[test]
    fn mod_safe_snapshot_never_exposes_secrets() {
        let snap = RemoteSnapshot {
            state_label: "LIVE".into(),
            is_live: true,
            active_category: "IRL".into(),
            stream_title: "Walking Downtown".into(),
            heart_rate_bpm: 112,
            ..Default::default()
        };
        let safe = ModSafeSnapshot::from(&snap);
        let json = serde_json::to_string(&safe).unwrap();
        assert!(!json.contains("stream_key"));
        assert!(!json.contains("oauth_token"));
        assert!(!json.contains("client_id"));
        assert!(json.contains("\"heart_rate_bpm\":112"));
        assert!(json.contains("\"active_category\":\"IRL\""));
    }

    #[test]
    fn safe_remote_go_live_auth_and_preflight_validation() {
        // Go Live strictly rejects requests without confirm_hold == true
        let bad = RemoteGoLiveRequest {
            scene: Some("Gaming".into()),
            category: Some("Counter-Strike 2".into()),
            title: None,
            confirm_hold: false,
        };
        assert!(bad.validate().is_err());

        let ok = RemoteGoLiveRequest {
            confirm_hold: true,
            ..bad
        };
        assert!(ok.validate().is_ok());

        // Owner PIN check rejects mod token or empty token
        assert!(validate_token("A7K9P2", Some("A7K9P2")));
        assert!(!validate_token("A7K9P2", Some("mod_token_123")));
        assert!(!validate_token("A7K9P2", None));

        // Preflight readiness requires FFmpeg + at least one configured platform
        let mut snap = RemoteSnapshot::default();
        assert!(!RemotePreflightResponse::from(&snap).ready);
        snap.ffmpeg_ok = true;
        assert!(!RemotePreflightResponse::from(&snap).ready);
        snap.configured_platforms = vec!["Twitch".into()];
        let pre = RemotePreflightResponse::from(&snap);
        assert!(pre.ready);
        assert!(pre.ffmpeg_ok);
        assert_eq!(pre.configured_platforms, vec!["Twitch".to_string()]);
    }
}
