// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native Kick live chat reader over Pusher WebSockets (zero browser overhead).

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::Duration;
use streamox_core::{ChatBadge, ChatPlatform, EventBus, StreamEvent, TwitchConnectionState};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;

pub const KICK_PUSHER_WS: &str =
    "wss://ws-us2.pusher.com/app/32cbd69e4b950bf97679?protocol=7&client=js&version=8.4.0&flash=false";

#[derive(Debug, Clone)]
pub struct KickClientConfig {
    pub channel_slug: String,
    pub chatroom_id_override: Option<String>,
}

impl KickClientConfig {
    pub fn normalized_slug(&self) -> String {
        self.channel_slug
            .trim()
            .trim_start_matches("https://kick.com/")
            .trim_start_matches("http://kick.com/")
            .trim_start_matches("kick.com/")
            .trim_start_matches('@')
            .trim_matches('/')
            .to_lowercase()
    }

    pub fn manual_chatroom_id(&self) -> Option<String> {
        let s = self.chatroom_id_override.as_deref()?.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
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
    Ping,
    SubscriptionSucceeded,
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
}

fn json_val_to_id(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn map_kick_badges(raw: &[KickBadgeRaw]) -> Vec<ChatBadge> {
    let mut out = Vec::new();
    for b in raw {
        let mapped = match b.kind.to_lowercase().as_str() {
            "broadcaster" => Some(ChatBadge::Broadcaster),
            "moderator" | "mod" => Some(ChatBadge::Moderator),
            "vip" | "og" => Some(ChatBadge::Vip),
            "subscriber" | "sub_gifter" | "founder" => Some(ChatBadge::Subscriber),
            _ => None,
        };
        if let Some(m) = mapped {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    out
}

/// Parses a raw Pusher WebSocket JSON frame from Kick's chatroom channel.
pub fn parse_kick_pusher_event(raw: &str) -> Option<KickPusherEvent> {
    let env: PusherEnvelope = serde_json::from_str(raw).ok()?;
    match env.event.as_str() {
        "pusher:ping" => Some(KickPusherEvent::Ping),
        "pusher_internal:subscription_succeeded" => Some(KickPusherEvent::SubscriptionSucceeded),
        "App\\Events\\ChatMessageEvent" => {
            // Pusher double-encodes `data` as a JSON string in normal wire messages,
            // though some tests or relays pass an inline object. Support both.
            let payload: KickChatPayload = match &env.data {
                serde_json::Value::String(inner) => serde_json::from_str(inner).ok()?,
                obj => serde_json::from_value(obj.clone()).ok()?,
            };
            let user = payload.sender.username.trim().to_string();
            let text = payload.content;
            if user.is_empty() || text.trim().is_empty() {
                return Some(KickPusherEvent::Other);
            }
            let (color, badges) = match payload.sender.identity {
                Some(id) => (
                    id.color.filter(|c| !c.trim().is_empty()),
                    map_kick_badges(&id.badges),
                ),
                None => (None, Vec::new()),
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

async fn resolve_chatroom_id(slug: &str) -> anyhow::Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()?;
    let url = format!("https://kick.com/api/v2/channels/{slug}");
    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!(
            "HTTP {} looking up Kick channel '{}' (if Cloudflare blocked it, set Manual Chatroom ID in Settings -> Account & Platforms)",
            resp.status(),
            slug
        );
    }
    let val: serde_json::Value = resp.json().await?;
    let id = val
        .get("chatroom")
        .and_then(|c| c.get("id"))
        .map(json_val_to_id)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Kick API response missing chatroom.id for '{slug}'"))?;
    Ok(id)
}

enum Exit {
    Shutdown,
    Disconnected,
}

async fn run(config: KickClientConfig, bus: EventBus, mut shutdown: watch::Receiver<bool>) {
    let mut attempt: u32 = 0;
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
        match session(&config, &bus, &mut shutdown, &mut attempt).await {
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
) -> anyhow::Result<Exit> {
    let slug = config.normalized_slug();
    let chatroom_id = match config.manual_chatroom_id() {
        Some(id) => id,
        None => {
            anyhow::ensure!(!slug.is_empty(), "no Kick channel slug or chatroom ID configured");
            resolve_chatroom_id(&slug).await?
        }
    };

    let display_name = if slug.is_empty() {
        format!("room-{chatroom_id}")
    } else {
        slug
    };

    let (ws, _) = tokio_tungstenite::connect_async(KICK_PUSHER_WS).await?;
    let (mut sink, mut stream) = ws.split();

    let sub_payload = serde_json::json!({
        "event": "pusher:subscribe",
        "data": {
            "auth": "",
            "channel": format!("chatrooms.{chatroom_id}.v2")
        }
    })
    .to_string();
    sink.send(Message::Text(sub_payload.into())).await?;

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                let _ = sink.close().await;
                return Ok(Exit::Shutdown);
            }
            msg = stream.next() => {
                let Some(msg) = msg else { return Ok(Exit::Disconnected) };
                match msg? {
                    Message::Text(t) => {
                        if let Some(ev) = parse_kick_pusher_event(t.as_str()) {
                            match ev {
                                KickPusherEvent::Ping => {
                                    sink.send(Message::Text(r#"{"event":"pusher:pong","data":{}}"#.into())).await?;
                                }
                                KickPusherEvent::SubscriptionSucceeded => {
                                    *attempt = 0;
                                    bus.log(format!("Kick: connected to chatrooms.{chatroom_id}.v2 ({display_name})"));
                                    bus.publish(StreamEvent::KickConnection(
                                        TwitchConnectionState::Connected {
                                            channel: display_name.clone(),
                                            authenticated: false,
                                        },
                                    ));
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
            Some(KickPusherEvent::Other)
        );
    }

    #[test]
    fn normalizes_kick_slug() {
        let cfg = KickClientConfig {
            channel_slug: "https://kick.com/MyChannel/".into(),
            chatroom_id_override: None,
        };
        assert_eq!(cfg.normalized_slug(), "mychannel");
    }
}
