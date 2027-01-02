// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native Kick live chat reader over Pusher WebSockets (zero browser overhead)
//! with Cloudflare-resilient multi-stage `chatroom_id` auto-resolution:
//!   Step A: Local persisted `kick_chatroom_cache` lookup (0ms, zero network)
//!   Step B: Fast native HTTP API (`/api/v2/channels/<slug>/chatroom` -> `/api/v2/channels/<slug>`)
//!   Step C: Windows native `curl.exe` TLS fallback on HTTP 403 / Cloudflare challenge

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;
use streamox_core::{
    ChatBadge, ChatPlatform, EventBus, KickSubBadgeTier, StreamEvent, TwitchConnectionState,
};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_KICK_PUSHER_APP_KEY: &str = "34bf7a0ff419a2a775b9";
pub const DEFAULT_KICK_PUSHER_CLUSTER: &str = "us2";
pub const KICK_PUSHER_WS: &str =
    "wss://ws-us2.pusher.com/app/34bf7a0ff419a2a775b9?protocol=7&client=js&version=8.4.0-rc2&flash=false";

/// Builds the exact Kick Pusher WebSocket URL for a negotiated `(cluster, app_key)`.
pub fn kick_pusher_ws_url(cluster: &str, app_key: &str) -> String {
    let cl = if cluster.trim().is_empty() {
        DEFAULT_KICK_PUSHER_CLUSTER
    } else {
        cluster.trim()
    };
    let key = if app_key.trim().is_empty() {
        DEFAULT_KICK_PUSHER_APP_KEY
    } else {
        app_key.trim()
    };
    format!("wss://ws-{cl}.pusher.com/app/{key}?protocol=7&client=js&version=8.4.0-rc2&flash=false")
}

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Normalizes any Kick user input (`mikeses`, `@Mikeses`, `kick/noune`, `kick:noune`,
/// `https://kick.com/Mikeses/`, `kick.com/mikeses/videos`,
/// `https://kick.com/api/v2/channels/mikeses/chatroom`) into a clean lowercase Kick channel slug.
pub fn normalize_kick_slug(input: &str) -> String {
    let mut s = input.trim();
    if s.is_empty() {
        return String::new();
    }
    // Strip query string / fragment first
    if let Some((before, _)) = s.split_once(['?', '#']) {
        s = before;
    }
    let lower = s.to_lowercase();
    let mut rest = lower.trim();
    // Strip URL/protocol prefixes and local display prefixes (`kick/`, `kick:`) repeatedly if stacked
    loop {
        let mut changed = false;
        for prefix in [
            "https://www.kick.com/",
            "http://www.kick.com/",
            "https://kick.com/",
            "http://kick.com/",
            "www.kick.com/",
            "kick.com/",
            "kick/",
            "kick:",
            "api/v2/channels/",
            "api/v1/channels/",
        ] {
            if let Some(stripped) = rest.strip_prefix(prefix) {
                rest = stripped.trim();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    let first_seg = rest
        .trim_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('@')
        .trim_start_matches('#');
    first_seg.to_string()
}

/// Extracts a numeric Kick `chatroom_id` from:
/// - Plain numeric string (`"12345"` or `"#12345"`)
/// - `/api/v2/channels/<slug>/chatroom` JSON (`{"id": 12345, ...}`)
/// - `/api/v2/channels/<slug>` JSON (`{"id": 999, "chatroom": {"id": 12345, ...}}`)
/// - Raw pasted JSON snippets containing `"chatroom": {"id": ...}` or `"id": ...`
pub fn extract_kick_chatroom_id(input: &str) -> Option<u64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    // 1. Plain numeric ID (optional leading `#`)
    let numeric_candidate = trimmed.trim_start_matches('#').trim();
    if !numeric_candidate.is_empty() && numeric_candidate.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(id) = numeric_candidate.parse::<u64>() {
            if id > 0 {
                return Some(id);
            }
        }
    }

    // 2. Structured JSON parsing (supports both `/channels` nested `chatroom.id` and `/chatroom` root `id`)
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(id) = val
            .get("chatroom")
            .and_then(|c| c.get("id"))
            .and_then(json_val_to_u64)
        {
            return Some(id);
        }
        if let Some(id) = val.get("id").and_then(json_val_to_u64) {
            return Some(id);
        }
    }

    // 3. Resilient substring fallback if user pasted truncated JSON around `"chatroom": {"id": ...}` or `"id": ...`
    if let Some(idx) = trimmed.find("\"chatroom\"") {
        if let Some(id) = scan_json_id_after(&trimmed[idx..]) {
            return Some(id);
        }
    }
    scan_json_id_after(trimmed)
}

fn json_val_to_u64(v: &serde_json::Value) -> Option<u64> {
    match v {
        serde_json::Value::Number(n) => n.as_u64().filter(|&x| x > 0),
        serde_json::Value::String(s) => s.trim().parse::<u64>().ok().filter(|&x| x > 0),
        _ => None,
    }
}

fn scan_json_id_after(haystack: &str) -> Option<u64> {
    let idx = haystack.find("\"id\"")?;
    let after = &haystack[idx + 4..];
    let colon = after.find(':')?;
    let digits: String = after[colon + 1..]
        .chars()
        .skip_while(|c| c.is_whitespace() || *c == '"')
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u64>().ok().filter(|&x| x > 0)
}

/// Step A local cache lookup (O(1), 0ms, skips network resolution completely on hit).
pub fn resolve_cached_chatroom_id(
    cache: &HashMap<String, u64>,
    slug_or_url: &str,
) -> Option<u64> {
    let slug = normalize_kick_slug(slug_or_url);
    if slug.is_empty() {
        return None;
    }
    cache.get(&slug).copied().filter(|&id| id > 0)
}

/// Direct browser URL for the last-resort 1-click Kick ID helper link.
pub fn kick_chatroom_api_url(slug_or_url: &str) -> String {
    let slug = normalize_kick_slug(slug_or_url);
    format!("https://kick.com/api/v2/channels/{slug}/chatroom")
}

#[derive(Debug, Clone)]
pub struct KickClientConfig {
    pub channel_slug: String,
    pub chatroom_id_override: Option<String>,
    pub chatroom_cache: HashMap<String, u64>,
}

impl KickClientConfig {
    pub fn normalized_slug(&self) -> String {
        normalize_kick_slug(&self.channel_slug)
    }

    /// Returns a resolved numeric chatroom ID immediately if provided via manual override,
    /// pasted directly into `channel_slug`, or already present in `chatroom_cache` (Step A).
    pub fn immediate_chatroom_id(&self) -> Option<u64> {
        if let Some(raw) = self.chatroom_id_override.as_deref() {
            if let Some(id) = extract_kick_chatroom_id(raw) {
                return Some(id);
            }
        }
        if let Some(id) = extract_kick_chatroom_id(&self.channel_slug) {
            return Some(id);
        }
        resolve_cached_chatroom_id(&self.chatroom_cache, &self.channel_slug)
    }
}

pub struct KickClientHandle {
    shutdown: watch::Sender<bool>,
}

impl KickClientHandle {
    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}

impl Drop for KickClientHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Spawns the Kick Pusher WebSocket chat client on the active Tokio runtime.
pub fn spawn_kick_client(config: KickClientConfig, bus: EventBus) -> KickClientHandle {
    let (tx, rx) = watch::channel(false);
    tokio::spawn(run(config, bus, rx));
    KickClientHandle { shutdown: tx }
}

/// Parsed Kick Pusher message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KickPusherEvent {
    ConnectionEstablished,
    Ping,
    SubscriptionSucceeded,
    Error(String),
    ChatMessage {
        id: String,
        user_id: String,
        user: String,
        color: Option<String>,
        badges: Vec<ChatBadge>,
        text: String,
    },
    Other,
}

#[derive(Debug, Deserialize)]
struct PusherEnvelope {
    event: String,
    #[serde(default)]
    data: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct KickChatPayload {
    #[serde(default)]
    id: serde_json::Value,
    #[serde(default)]
    content: String,
    sender: KickSender,
}

#[derive(Debug, Deserialize)]
struct KickSender {
    #[serde(default)]
    id: serde_json::Value,
    #[serde(default)]
    username: String,
    #[serde(default)]
    identity: Option<KickIdentity>,
}

#[derive(Debug, Deserialize)]
struct KickIdentity {
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    badges: Vec<KickBadgeRaw>,
}

#[derive(Debug, Deserialize)]
struct KickBadgeRaw {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    #[allow(dead_code)]
    text: String,
    #[serde(default)]
    count: Option<u32>,
}

/// Parses Kick channel metadata JSON (`https://kick.com/api/v2/channels/<slug>`) for custom
/// `subscriber_badges` (`[{ months, badge_image: { src } }]`).
pub fn parse_kick_subscriber_badges(json_text: &str) -> Vec<KickSubBadgeTier> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return Vec::new();
    };
    let Some(arr) = val.get("subscriber_badges").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut tiers: Vec<KickSubBadgeTier> = arr
        .iter()
        .filter_map(|item| {
            let months = item.get("months").and_then(|m| m.as_u64())? as u32;
            let src = item
                .get("badge_image")
                .and_then(|bi| bi.get("src"))
                .and_then(|s| s.as_str())
                .or_else(|| item.get("src").and_then(|s| s.as_str()))?
                .trim()
                .to_string();
            if src.is_empty() {
                None
            } else {
                Some(KickSubBadgeTier {
                    months,
                    image_url: src,
                })
            }
        })
        .collect();
    tiers.sort_by_key(|t| t.months);
    tiers
}

fn json_val_to_id(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn map_kick_badges(raw: &[KickBadgeRaw]) -> (Vec<ChatBadge>, u32) {
    let mut out = Vec::new();
    let mut sub_months = 0u32;
    for b in raw {
        let mapped = match b.kind.to_lowercase().as_str() {
            "broadcaster" => Some(ChatBadge::Broadcaster),
            "moderator" | "mod" => Some(ChatBadge::Moderator),
            "vip" => Some(ChatBadge::Vip),
            "verified" => Some(ChatBadge::Verified),
            "og" | "founder" => Some(ChatBadge::OgFounder),
            "subscriber" => {
                if let Some(m) = b.count {
                    sub_months = sub_months.max(m);
                }
                Some(ChatBadge::Subscriber)
            }
            "sub_gifter" => Some(ChatBadge::SubGifter),
            "staff" => Some(ChatBadge::Staff),
            _ => None,
        };
        if let Some(m) = mapped {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    (out, sub_months)
}

/// Parses a raw Pusher WebSocket JSON frame from Kick's chatroom channel.
pub fn parse_kick_pusher_event(raw: &str) -> Option<KickPusherEvent> {
    let env: PusherEnvelope = serde_json::from_str(raw).ok()?;
    match env.event.as_str() {
        "pusher:connection_established" => Some(KickPusherEvent::ConnectionEstablished),
        "pusher:ping" => Some(KickPusherEvent::Ping),
        "pusher_internal:subscription_succeeded" => Some(KickPusherEvent::SubscriptionSucceeded),
        "pusher:error" => {
            let msg = match &env.data {
                serde_json::Value::String(s) => serde_json::from_str::<serde_json::Value>(s)
                    .ok()
                    .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string))
                    .unwrap_or_else(|| s.clone()),
                obj => obj
                    .get("message")
                    .and_then(|m| m.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| obj.to_string()),
            };
            Some(KickPusherEvent::Error(msg))
        }
        "App\\Events\\ChatMessageEvent" => {
            let payload: KickChatPayload = match &env.data {
                serde_json::Value::String(inner) => serde_json::from_str(inner).ok()?,
                obj => serde_json::from_value(obj.clone()).ok()?,
            };
            let user = payload.sender.username.trim().to_string();
            let text = payload.content;
            if user.is_empty() || text.trim().is_empty() {
                return Some(KickPusherEvent::Other);
            }
            let (color, badges, _sub_months) = match payload.sender.identity {
                Some(id) => {
                    let (b, m) = map_kick_badges(&id.badges);
                    (id.color.filter(|c| !c.trim().is_empty()), b, m)
                }
                None => (None, Vec::new(), 0),
            };
            let id_str = json_val_to_id(&payload.id);
            let id = if id_str.is_empty() {
                format!("kick-{}", Utc::now().timestamp_millis())
            } else {
                format!("kick-{id_str}")
            };
            Some(KickPusherEvent::ChatMessage {
                id,
                user_id: json_val_to_id(&payload.sender.id),
                user,
                color,
                badges,
                text,
            })
        }
        _ => Some(KickPusherEvent::Other),
    }
}

/// Produces a concise human-readable diagnostic tag suitable for the Chat Dock status badge.
pub fn short_kick_error_label(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("404") || lower.contains("not found") {
        "Channel not found".to_string()
    } else if lower.contains("403") || lower.contains("cloudflare") || lower.contains("cf-mitigated") {
        "403 blocked".to_string()
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "WS timeout".to_string()
    } else if lower.contains("pusher error") {
        "Pusher error".to_string()
    } else if lower.contains("no kick channel") {
        "No channel".to_string()
    } else if lower.contains("dns") || lower.contains("connect") || lower.contains("network") {
        "Network error".to_string()
    } else {
        let trimmed = raw.trim();
        if trimmed.len() > 28 {
            format!("{}...", &trimmed[..25])
        } else {
            trimmed.to_string()
        }
    }
}

/// Step B: Fast native HTTP lookup (`/v2/.../chatroom`, `/v2/channels/<slug>`, `/v1/channels/<slug>`).
async fn resolve_via_reqwest(slug: &str) -> Result<u64, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(7))
        .user_agent(BROWSER_UA)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let endpoints = [
        format!("https://kick.com/api/v2/channels/{slug}/chatroom"),
        format!("https://kick.com/api/v2/channels/{slug}"),
        format!("https://kick.com/api/v1/channels/{slug}"),
    ];
    let mut last_err = String::new();

    for url in endpoints {
        match client
            .get(&url)
            .header("Accept", "application/json, text/plain, */*")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Referer", "https://kick.com/")
            .header("Origin", "https://kick.com")
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                if status.is_success() {
                    if let Some(id) = extract_kick_chatroom_id(&body) {
                        return Ok(id);
                    }
                    last_err = format!("HTTP {status} (missing chatroom id in JSON)");
                } else if status.as_u16() == 404 {
                    last_err = "404 Channel not found".to_string();
                } else if status.as_u16() == 403 {
                    last_err = "403 blocked (Cloudflare)".to_string();
                } else {
                    last_err = format!("HTTP {status}");
                }
            }
            Err(e) => {
                last_err = format!("request failed: {e}");
            }
        }
    }
    Err(last_err)
}

/// Parses Kick's dynamic realtime negotiation response
/// (`POST https://web.kick.com/api/v1/realtime/channels/{channel_id}/chat/connection`)
/// and extracts the active Pusher `(cluster, app_key)`.
pub fn parse_pusher_negotiation_json(body: &str) -> Option<(String, String)> {
    let val = serde_json::from_str::<serde_json::Value>(body).ok()?;
    let conns = val.get("data")?.get("connections")?.as_array()?;
    for c in conns {
        if c.get("provider").and_then(|v| v.as_str()) == Some("pusher") {
            let creds = c.get("credentials")?;
            let app_key = creds.get("app_key").and_then(|v| v.as_str())?.trim();
            let cluster = creds
                .get("cluster")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_KICK_PUSHER_CLUSTER);
            if !app_key.is_empty() {
                return Some((cluster.to_string(), app_key.to_string()));
            }
        }
    }
    None
}

/// Dynamically negotiates Kick's current Pusher `(cluster, app_key)` so future Kick key rotations
/// self-heal automatically without breaking StreamOx.
async fn negotiate_kick_pusher_credentials(channel_or_chatroom_id: u64) -> Option<(String, String)> {
    // Use the requested channel_id (or public channel 668 fallback if only a chatroom_id was supplied)
    let payload = r#"{"client":{"id":"12345678-1234-5678-1234-567812345678","type":"web"},"capabilities":{"accepted_providers":[{"provider":"pusher"}]}}"#;
    let ids: Vec<u64> = if channel_or_chatroom_id == 668 || channel_or_chatroom_id == 0 {
        vec![668]
    } else {
        vec![channel_or_chatroom_id, 668]
    };

    for cid in ids {
        let url = format!("https://web.kick.com/api/v1/realtime/channels/{cid}/chat/connection");

        // Try native reqwest POST first (web.kick.com does not Cloudflare-block JSON POST)
        if let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent(BROWSER_UA)
            .build()
        {
            if let Ok(resp) = client
                .post(&url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .header("Origin", "https://kick.com")
                .header("Referer", "https://kick.com/")
                .body(payload)
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if let Some(creds) = parse_pusher_negotiation_json(&body) {
                            return Some(creds);
                        }
                    }
                }
            }
        }

        // Windows native curl.exe Schannel fallback
        #[cfg(target_os = "windows")]
        {
            use tokio::io::AsyncWriteExt;
            let mut cmd = tokio::process::Command::new("curl.exe");
            cmd.args([
                "-sL",
                "--max-time",
                "6",
                "-X",
                "POST",
                "-A",
                BROWSER_UA,
                "-H",
                "Content-Type: application/json",
                "-H",
                "Accept: application/json",
                "-H",
                "Origin: https://kick.com",
                "-H",
                "Referer: https://kick.com/",
                "--data-binary",
                "@-",
                &url,
            ]);
            cmd.stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Ok(mut child) = cmd.spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(payload.as_bytes()).await;
                    let _ = stdin.shutdown().await;
                }
                if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(7), child.wait_with_output()).await {
                    let body = String::from_utf8_lossy(&out.stdout);
                    if let Some(creds) = parse_pusher_negotiation_json(&body) {
                        return Some(creds);
                    }
                }
            }
        }
    }
    None
}

/// Primary (Windows): System `curl.exe` using Schannel TLS (NO `--http2`, which stock Windows
/// `curl.exe` rejects) to avoid Rust TLS fingerprinting blocks from Cloudflare.
/// Also returns any parsed `subscriber_badges` from `/api/v2/channels/<slug>`.
#[cfg(target_os = "windows")]
async fn resolve_via_windows_curl(slug: &str) -> Result<(u64, Vec<KickSubBadgeTier>), String> {
    let endpoints = [
        format!("https://kick.com/api/v2/channels/{slug}"),
        format!("https://kick.com/api/v2/channels/{slug}/chatroom"),
        format!("https://kick.com/api/v1/channels/{slug}"),
    ];
    let mut last_err = String::new();

    for url in endpoints {
        let mut cmd = tokio::process::Command::new("curl.exe");
        cmd.args([
            "-sL",
            "--max-time",
            "10",
            "-w",
            "\n__HTTP_CODE__:%{http_code}",
            "-A",
            BROWSER_UA,
            "-H",
            "Accept: application/json",
            "-H",
            "Accept-Language: en-US,en;q=0.9",
            "-H",
            "Referer: https://kick.com/",
            &url,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);

        match tokio::time::timeout(Duration::from_secs(11), cmd.output()).await {
            Ok(Ok(out)) => {
                let raw = String::from_utf8_lossy(&out.stdout);
                let (body, http_code) = match raw.rsplit_once("\n__HTTP_CODE__:") {
                    Some((b, code)) => (b, code.trim().parse::<u16>().unwrap_or(0)),
                    None => (raw.as_ref(), 0),
                };
                if (200..300).contains(&http_code) || http_code == 0 {
                    if let Some(id) = extract_kick_chatroom_id(body) {
                        let badges = parse_kick_subscriber_badges(body);
                        return Ok((id, badges));
                    }
                }
                let snippet: String = body
                    .trim()
                    .replace(['\r', '\n'], " ")
                    .chars()
                    .take(120)
                    .collect();
                if http_code == 404 {
                    last_err = format!("HTTP 404 Channel not found ({snippet})");
                } else if http_code == 403
                    || body.contains("Just a moment")
                    || body.contains("cf-mitigated")
                    || body.contains("Cloudflare")
                {
                    last_err = format!("HTTP {http_code} 403 blocked (Cloudflare: {snippet})");
                } else {
                    let stderr_s = String::from_utf8_lossy(&out.stderr);
                    last_err = format!(
                        "curl HTTP {http_code} (exit {:?}) {}{}",
                        out.status.code(),
                        snippet,
                        if stderr_s.trim().is_empty() {
                            String::new()
                        } else {
                            format!(" | stderr: {}", stderr_s.trim())
                        }
                    );
                }
            }
            Ok(Err(e)) => {
                last_err = format!("curl.exe spawn failed: {e}");
            }
            Err(_) => {
                last_err = "curl.exe timed out (10s)".to_string();
            }
        }
    }
    Err(last_err)
}

#[cfg(not(target_os = "windows"))]
async fn resolve_via_windows_curl(_slug: &str) -> Result<(u64, Vec<KickSubBadgeTier>), String> {
    Err("curl.exe resolver is Windows-only".to_string())
}

/// Public helper for resolving a Kick channel slug (`noune`, `kick/noune`, `https://kick.com/xqc`)
/// into `(chatroom_id, resolver_stage, subscriber_badges)` using the exact production pipeline:
/// Step A (Cache / Manual / Direct Numeric ID) -> Step B (Windows `curl.exe` Schannel TLS) -> Step C (`reqwest` fallback).
pub async fn resolve_kick_chatroom_id(
    config: &KickClientConfig,
    bus: &EventBus,
) -> Result<(u64, &'static str, Vec<KickSubBadgeTier>), String> {
    resolve_chatroom_id_staged(config, bus).await
}

/// Multi-stage Kick `chatroom_id` resolver:
/// Step A (Cache / Manual / Direct Paste) -> Step B (Windows `curl.exe` Schannel TLS) -> Step C (`reqwest` HTTP API).
async fn resolve_chatroom_id_staged(
    config: &KickClientConfig,
    bus: &EventBus,
) -> Result<(u64, &'static str, Vec<KickSubBadgeTier>), String> {
    if let Some(id) = config.immediate_chatroom_id() {
        return Ok((id, "cache/manual", Vec::new()));
    }

    let slug = config.normalized_slug();
    if slug.is_empty() {
        return Err("no Kick channel slug or chatroom ID configured".to_string());
    }
    bus.log(format!("Kick: Resolving slug '{slug}'..."));

    // Step B (Primary on Windows): native curl.exe (Schannel TLS avoids Cloudflare 403 TLS fingerprint blocks)
    #[cfg(target_os = "windows")]
    match resolve_via_windows_curl(&slug).await {
        Ok((id, badges)) => Ok((id, "curl.exe", badges)),
        Err(curl_err) => {
            bus.log(format!(
                "Kick: curl.exe lookup for '{slug}' returned ({curl_err}) — trying reqwest fallback..."
            ));
            match resolve_via_reqwest(&slug).await {
                Ok(id) => Ok((id, "http-api", Vec::new())),
                Err(http_err) => Err(format!("curl: {curl_err}; http: {http_err}")),
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    match resolve_via_reqwest(&slug).await {
        Ok(id) => Ok((id, "http-api", Vec::new())),
        Err(http_err) => Err(format!("http: {http_err}")),
    }
}

enum Exit {
    Shutdown,
    Disconnected,
}

async fn run(config: KickClientConfig, bus: EventBus, mut shutdown: watch::Receiver<bool>) {
    let mut attempt: u32 = 0;
    let mut resolved_id_mem: Option<u64> = None;

    loop {
        if *shutdown.borrow() {
            break;
        }
        if attempt == 0 {
            bus.publish(StreamEvent::KickConnection(TwitchConnectionState::Connecting));
        } else {
            bus.publish(StreamEvent::KickConnection(TwitchConnectionState::Reconnecting {
                attempt,
            }));
        }
        match session(&config, &bus, &mut shutdown, &mut attempt, &mut resolved_id_mem).await {
            Ok(Exit::Shutdown) => break,
            Ok(Exit::Disconnected) => bus.log("Kick: chat connection closed"),
            Err(e) => bus.log(format!("Kick: chat error: {e}")),
        }
        attempt += 1;
        let delay = Duration::from_secs((1u64 << attempt.min(5)).min(30));
        bus.publish(StreamEvent::KickConnection(TwitchConnectionState::Reconnecting {
            attempt,
        }));
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => {}
        }
    }
    bus.publish(StreamEvent::KickConnection(TwitchConnectionState::Disconnected));
}

async fn session(
    config: &KickClientConfig,
    bus: &EventBus,
    shutdown: &mut watch::Receiver<bool>,
    attempt: &mut u32,
    resolved_id_mem: &mut Option<u64>,
) -> anyhow::Result<Exit> {
    let slug = config.normalized_slug();
    bus.log(format!("Kick: connecting channel slug='{slug}' (raw='{}')", config.channel_slug.trim()));
    let chatroom_id = if let Some(id) = *resolved_id_mem {
        id
    } else {
        match resolve_chatroom_id_staged(config, bus).await {
            Ok((id, via, badges)) => {
                *resolved_id_mem = Some(id);
                bus.log(format!("Kick: Resolved chatroom_id #{id} for '{slug}' via {via}"));
                bus.publish(StreamEvent::KickChatroomResolved {
                    slug: slug.clone(),
                    chatroom_id: id,
                });
                if !badges.is_empty() && !slug.is_empty() {
                    bus.publish(StreamEvent::KickSubscriberBadges {
                        slug: slug.clone(),
                        tiers: badges,
                    });
                }
                id
            }
            Err(reason) => {
                let short = short_kick_error_label(&reason);
                bus.log(format!("Kick: chatroom_id resolve failed for '{slug}' ({short}): {reason}"));
                bus.publish(StreamEvent::KickResolveFailed {
                    slug: slug.clone(),
                    reason: short,
                });
                anyhow::bail!("Could not resolve Kick chatroom_id for '{slug}': {reason}");
            }
        }
    };

    let display_name = if slug.is_empty() {
        format!("#{chatroom_id}")
    } else {
        format!("{slug} · #{chatroom_id}")
    };

    // Best-effort async fetch of Kick channel custom `subscriber_badges` (non-blocking)
    if !slug.is_empty() {
        let slug_bg = slug.clone();
        let bus_bg = bus.clone();
        tokio::spawn(async move {
            let url = format!("https://kick.com/api/v2/channels/{slug_bg}");
            if let Ok(client) = reqwest::Client::builder()
                .timeout(Duration::from_secs(6))
                .user_agent(BROWSER_UA)
                .build()
            {
                if let Ok(resp) = client
                    .get(&url)
                    .header("Accept", "application/json")
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(body) = resp.text().await {
                            let tiers = parse_kick_subscriber_badges(&body);
                            if !tiers.is_empty() {
                                bus_bg.publish(StreamEvent::KickSubscriberBadges {
                                    slug: slug_bg,
                                    tiers,
                                });
                            }
                        }
                    }
                }
            }
        });
    }

    let (cluster, app_key) = match negotiate_kick_pusher_credentials(chatroom_id).await {
        Some((cl, key)) => {
            bus.log(format!("Kick: negotiated live Pusher cluster={cl} app_key={key}"));
            (cl, key)
        }
        None => (
            DEFAULT_KICK_PUSHER_CLUSTER.to_string(),
            DEFAULT_KICK_PUSHER_APP_KEY.to_string(),
        ),
    };
    let ws_url = kick_pusher_ws_url(&cluster, &app_key);

    bus.log(format!("Kick: connecting Pusher WS ({cluster}) for chatrooms.{chatroom_id}.v2..."));
    let (ws, _) = match tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::connect_async(&ws_url),
    )
    .await
    {
        Ok(Ok(conn)) => conn,
        Ok(Err(e)) => {
            bus.publish(StreamEvent::KickResolveFailed {
                slug: slug.clone(),
                reason: short_kick_error_label(&e.to_string()),
            });
            return Err(e.into());
        }
        Err(_) => {
            bus.publish(StreamEvent::KickResolveFailed {
                slug: slug.clone(),
                reason: "WS timeout".to_string(),
            });
            anyhow::bail!("Pusher WebSocket connect timeout (10s)");
        }
    };
    let (mut sink, mut stream) = ws.split();
    let sub_payload = serde_json::json!({
        "event": "pusher:subscribe",
        "data": {
            "auth": "",
            "channel": format!("chatrooms.{chatroom_id}.v2")
        }
    })
    .to_string();
    let mut subscribed_sent = false;
    bus.log("Kick: Pusher WS open — waiting for pusher:connection_established...");

    // Wait up to 10s for Pusher's initial `pusher:connection_established` frame before subscribing.
    let handshake_deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !subscribed_sent {
        let rem = handshake_deadline.saturating_duration_since(tokio::time::Instant::now());
        if rem.is_zero() {
            // Fallback: send subscribe if server didn't emit connection_established in time
            bus.log(format!(
                "Kick: handshake frame slow — sending pusher:subscribe for chatrooms.{chatroom_id}.v2"
            ));
            sink.send(Message::Text(sub_payload.clone().into())).await?;
            subscribed_sent = true;
            break;
        }
        tokio::select! {
            _ = shutdown.changed() => {
                let _ = sink.close().await;
                return Ok(Exit::Shutdown);
            }
            msg = tokio::time::timeout(rem, stream.next()) => {
                match msg {
                    Err(_) => {
                        bus.publish(StreamEvent::KickResolveFailed {
                            slug: slug.clone(),
                            reason: "WS timeout".to_string(),
                        });
                        anyhow::bail!("Pusher handshake timeout waiting for connection_established");
                    }
                    Ok(None) => return Ok(Exit::Disconnected),
                    Ok(Some(Ok(Message::Text(t)))) => {
                        if let Some(ev) = parse_kick_pusher_event(t.as_str()) {
                            match ev {
                                KickPusherEvent::ConnectionEstablished => {
                                    bus.log(format!(
                                        "Kick: pusher:connection_established — subscribing to chatrooms.{chatroom_id}.v2"
                                    ));
                                    sink.send(Message::Text(sub_payload.clone().into())).await?;
                                    subscribed_sent = true;
                                }
                                KickPusherEvent::Ping => {
                                    sink.send(Message::Text(r#"{"event":"pusher:pong","data":{}}"#.into())).await?;
                                }
                                KickPusherEvent::Error(err) => {
                                    bus.log(format!("Kick: Pusher error during handshake: {err}"));
                                    bus.publish(StreamEvent::KickResolveFailed {
                                        slug: slug.clone(),
                                        reason: format!("Pusher error: {}", short_kick_error_label(&err)),
                                    });
                                    anyhow::bail!("Pusher error: {err}");
                                }
                                _ => {}
                            }
                        }
                    }
                    Ok(Some(Ok(Message::Ping(p)))) => {
                        sink.send(Message::Pong(p)).await?;
                    }
                    Ok(Some(Ok(Message::Close(_)))) => return Ok(Exit::Disconnected),
                    Ok(Some(Err(e))) => return Err(e.into()),
                    _ => {}
                }
            }
        }
    }

    let mut keepalive = tokio::time::interval(Duration::from_secs(30));
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    keepalive.tick().await; // consume immediate first tick

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                let _ = sink.close().await;
                return Ok(Exit::Shutdown);
            }
            _ = keepalive.tick() => {
                sink.send(Message::Text(r#"{"event":"pusher:ping","data":{}}"#.into())).await?;
            }
            msg = stream.next() => {
                let Some(msg) = msg else { return Ok(Exit::Disconnected) };
                match msg? {
                    Message::Text(t) => {
                        if let Some(ev) = parse_kick_pusher_event(t.as_str()) {
                            match ev {
                                KickPusherEvent::ConnectionEstablished => {
                                    if !subscribed_sent {
                                        sink.send(Message::Text(sub_payload.clone().into())).await?;
                                        subscribed_sent = true;
                                    }
                                }
                                KickPusherEvent::Ping => {
                                    sink.send(Message::Text(r#"{"event":"pusher:pong","data":{}}"#.into())).await?;
                                }
                                KickPusherEvent::SubscriptionSucceeded => {
                                    *attempt = 0;
                                    bus.log(format!("Kick: subscribed to chatrooms.{chatroom_id}.v2 ({display_name})"));
                                    bus.publish(StreamEvent::KickConnection(
                                        TwitchConnectionState::Connected {
                                            channel: display_name.clone(),
                                            authenticated: false,
                                        },
                                    ));
                                }
                                KickPusherEvent::Error(err) => {
                                    bus.log(format!("Kick: Pusher error: {err}"));
                                    bus.publish(StreamEvent::KickResolveFailed {
                                        slug: slug.clone(),
                                        reason: format!("Pusher error: {}", short_kick_error_label(&err)),
                                    });
                                }
                                KickPusherEvent::ChatMessage { id, user_id, user, color, badges, text } => {
                                    bus.publish(StreamEvent::ChatMessage {
                                        id,
                                        user_id,
                                        user,
                                        color,
                                        badges,
                                        platform: ChatPlatform::Kick,
                                        text,
                                        timestamp: Utc::now(),
                                    });
                                }
                                KickPusherEvent::Other => {}
                            }
                        }
                    }
                    Message::Ping(p) => {
                        sink.send(Message::Pong(p)).await?;
                    }
                    Message::Close(_) => return Ok(Exit::Disconnected),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_double_encoded_kick_chat_message() {
        let inner = serde_json::json!({
            "id": "abc-123",
            "content": "Let's go!!",
            "sender": {
                "id": 99421,
                "username": "KickViewer",
                "identity": {
                    "color": "#53FC18",
                    "badges": [
                        { "type": "moderator" },
                        { "type": "subscriber" }
                    ]
                }
            }
        })
        .to_string();
        let frame = serde_json::json!({
            "event": "App\\Events\\ChatMessageEvent",
            "channel": "chatrooms.12345.v2",
            "data": inner
        })
        .to_string();

        match parse_kick_pusher_event(&frame) {
            Some(KickPusherEvent::ChatMessage {
                id,
                user_id,
                user,
                color,
                badges,
                text,
            }) => {
                assert_eq!(id, "kick-abc-123");
                assert_eq!(user_id, "99421");
                assert_eq!(user, "KickViewer");
                assert_eq!(color.as_deref(), Some("#53FC18"));
                assert_eq!(badges, vec![ChatBadge::Moderator, ChatBadge::Subscriber]);
                assert_eq!(text, "Let's go!!");
            }
            other => panic!("expected ChatMessage, got {other:?}"),
        }
    }

    #[test]
    fn parses_pusher_ping_and_sub_ack() {
        assert_eq!(
            parse_kick_pusher_event(r#"{"event":"pusher:ping","data":{}}"#),
            Some(KickPusherEvent::Ping)
        );
        assert_eq!(
            parse_kick_pusher_event(r#"{"event":"pusher_internal:subscription_succeeded","data":"{}"}"#),
            Some(KickPusherEvent::SubscriptionSucceeded)
        );
        assert_eq!(
            parse_kick_pusher_event(r#"{"event":"pusher:connection_established","data":"{}"}"#),
            Some(KickPusherEvent::ConnectionEstablished)
        );
        assert_eq!(
            parse_kick_pusher_event(r#"{"event":"pusher:error","data":{"message":"App key invalid"}}"#),
            Some(KickPusherEvent::Error("App key invalid".into()))
        );
    }

    #[test]
    fn normalizes_kick_slug_from_url_at_sign_and_plain() {
        assert_eq!(normalize_kick_slug("https://kick.com/Mikeses/"), "mikeses");
        assert_eq!(normalize_kick_slug("http://www.kick.com/Mikeses?ref=home"), "mikeses");
        assert_eq!(normalize_kick_slug("@Mikeses"), "mikeses");
        assert_eq!(normalize_kick_slug("mikeses"), "mikeses");
        assert_eq!(normalize_kick_slug("kick/noune"), "noune");
        assert_eq!(normalize_kick_slug("kick:noune33"), "noune33");
        assert_eq!(normalize_kick_slug("  kick/kick/Noune33  "), "noune33");
        assert_eq!(
            normalize_kick_slug("https://kick.com/api/v2/channels/Mikeses/chatroom"),
            "mikeses"
        );
        assert_eq!(
            normalize_kick_slug("https://kick.com/api/v1/channels/Noune33"),
            "noune33"
        );
    }

    #[test]
    fn parses_chatroom_id_from_chatroom_and_channel_json_payloads() {
        // `/api/v2/channels/<slug>/chatroom` payload
        assert_eq!(
            extract_kick_chatroom_id(r#"{"id": 12345, "slow_mode": {"enabled": false}}"#),
            Some(12345)
        );
        // `/api/v2/channels/<slug>` payload (must pick nested chatroom.id, NOT outer channel id!)
        assert_eq!(
            extract_kick_chatroom_id(r#"{"id": 99999, "slug": "mikeses", "chatroom": {"id": 12345}}"#),
            Some(12345)
        );
        // Direct numeric string or `#id`
        assert_eq!(extract_kick_chatroom_id("54321"), Some(54321));
        assert_eq!(extract_kick_chatroom_id("#54321"), Some(54321));
    }

    #[tokio::test]
    async fn cache_hit_skips_network_resolution_and_auto_fills_id() {
        let mut cache = HashMap::new();
        cache.insert("mikeses".to_string(), 778899);

        let cfg = KickClientConfig {
            channel_slug: "https://kick.com/Mikeses/".into(),
            chatroom_id_override: None,
            chatroom_cache: cache,
        };
        assert_eq!(cfg.immediate_chatroom_id(), Some(778899));

        let bus = EventBus::default();
        let (resolved_id, via, _badges) = resolve_chatroom_id_staged(&cfg, &bus)
            .await
            .expect("cache hit must resolve immediately without network");
        assert_eq!(resolved_id, 778899);
        assert_eq!(via, "cache/manual");
    }

    #[tokio::test]
    #[ignore = "Live end-to-end test resolving real Kick channels and receiving a live Pusher ChatMessageEvent"]
    async fn live_test_b_real_kick_resolver_and_pusher_websocket() {
        let bus = EventBus::default();

        // 1. Check noune33 and noune resolution
        for probe_slug in ["noune33", "noune"] {
            let cfg = KickClientConfig {
                channel_slug: format!("kick/{probe_slug}"),
                chatroom_id_override: None,
                chatroom_cache: HashMap::new(),
            };
            match resolve_kick_chatroom_id(&cfg, &bus).await {
                Ok((id, via, badges)) => {
                    println!("PROBE {probe_slug}: RESOLVED chatroom_id={id} via {via} (badges={})", badges.len());
                }
                Err(e) => {
                    println!("PROBE {probe_slug}: FAILED ({e})");
                }
            }
        }

        // 2. Connect production Kick client to an active public Kick channel, verify subscription + live message
        let candidates = ["xqc", "adinross", "trainwreckstv", "westcol", "n3on", "jynxzi"];
        let mut got_sub = false;
        let mut got_msg: Option<(String, String, usize)> = None;
        let mut last_channel = String::new();

        for slug in candidates {
            let cfg = KickClientConfig {
                channel_slug: slug.into(),
                chatroom_id_override: None,
                chatroom_cache: HashMap::new(),
            };
            let Ok((chatroom_id, via, _)) = resolve_kick_chatroom_id(&cfg, &bus).await else {
                println!("CANDIDATE {slug}: resolve failed, trying next...");
                continue;
            };
            println!("CANDIDATE {slug}: resolved chatroom_id={chatroom_id} via {via} -> connecting Pusher WS...");
            last_channel = format!("{slug} (#{chatroom_id})");

            let mut rx = bus.subscribe();
            let handle = spawn_kick_client(cfg, bus.clone());
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            let mut sub_ok = false;

            while tokio::time::Instant::now() < deadline {
                let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
                match tokio::time::timeout(rem, rx.recv()).await {
                    Ok(Ok(StreamEvent::KickConnection(TwitchConnectionState::Connected { channel, .. }))) => {
                        println!("PUSHER SUBSCRIBED: {channel}");
                        sub_ok = true;
                        got_sub = true;
                    }
                    Ok(Ok(StreamEvent::ChatMessage { platform: ChatPlatform::Kick, user, text, .. })) => {
                        println!("LIVE KICK MSG [{slug}]: user={user}, len={} chars", text.chars().count());
                        got_msg = Some((slug.into(), user, text.chars().count()));
                        break;
                    }
                    Ok(Ok(StreamEvent::Log(l))) => {
                        println!("  [log] {l}");
                    }
                    Ok(Ok(StreamEvent::KickResolveFailed { slug: fs, reason })) => {
                        println!("  [fail] {fs}: {reason}");
                    }
                    Ok(Ok(_)) => {}
                    Ok(Err(_)) | Err(_) => break,
                }
            }
            handle.shutdown();
            if sub_ok && got_msg.is_some() {
                break;
            }
        }

        assert!(got_sub, "Failed to receive pusher_internal:subscription_succeeded on any candidate ({last_channel})");
        let (ch, user, len) = got_msg.expect("Subscribed to Pusher but received 0 live ChatMessageEvent messages across all candidate channels");
        println!("LIVE TEST B PASSED: channel={ch}, user={user}, msg_len={len}");
    }

    #[test]
    fn parses_all_kick_badges_and_subscriber_tiers() {
        let raw_badges = vec![
            KickBadgeRaw { kind: "broadcaster".into(), text: "Broadcaster".into(), count: None },
            KickBadgeRaw { kind: "verified".into(), text: "Verified".into(), count: None },
            KickBadgeRaw { kind: "og".into(), text: "OG".into(), count: None },
            KickBadgeRaw { kind: "subscriber".into(), text: "Sub".into(), count: Some(9) },
            KickBadgeRaw { kind: "sub_gifter".into(), text: "Gifter".into(), count: Some(5) },
            KickBadgeRaw { kind: "staff".into(), text: "Staff".into(), count: None },
        ];
        let (mapped, months) = map_kick_badges(&raw_badges);
        assert_eq!(months, 9);
        assert_eq!(
            mapped,
            vec![
                ChatBadge::Broadcaster,
                ChatBadge::Verified,
                ChatBadge::OgFounder,
                ChatBadge::Subscriber,
                ChatBadge::SubGifter,
                ChatBadge::Staff,
            ]
        );

        let channel_json = r#"{
            "slug": "mikeses",
            "subscriber_badges": [
                { "months": 12, "badge_image": { "src": "https://cdn.kick.com/12m.png" } },
                { "months": 1, "badge_image": { "src": "https://cdn.kick.com/1m.png" } },
                { "months": 6, "badge_image": { "src": "https://cdn.kick.com/6m.png" } }
            ]
        }"#;
        let tiers = parse_kick_subscriber_badges(channel_json);
        assert_eq!(tiers.len(), 3);
        assert_eq!(streamox_core::match_kick_sub_badge(&tiers, 9).unwrap().months, 6);
        assert_eq!(streamox_core::match_kick_sub_badge(&tiers, 12).unwrap().months, 12);
    }
}
