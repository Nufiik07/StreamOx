// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Real-Time Alerts & Donations:
//! - Twitch EventSub WebSocket client (`wss://eventsub.wss.twitch.tv/ws`) for Follows, Subs, Gift Subs, Cheers, Raids
//! - Local Donation Webhook Listener (`axum`) for Ko-fi, TipeeeStream, StreamElements, and Custom JSON webhooks
//! - Per-alert-type Alert Studio template formatting (`{user}`, `{amount}`, `{detail}`).

pub mod donations;
pub use donations::{
    format_tip_amount, parse_custom_tip_payload, parse_streamelements_frame,
    parse_streamlabs_frame, CustomTipPayload, DonationIntegrationsManager, ParsedDonationTip,
};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Form, Json, Router};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use streamox_core::{AlertKind, EventBus, StreamEvent};
use tokio::sync::{oneshot, watch};
use tokio_tungstenite::tungstenite::Message;

const EVENTSUB_WS: &str = "wss://eventsub.wss.twitch.tv/ws";

/// Customizable per-alert-type template & media configuration (Alert Studio).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertStyleConfig {
    pub template: String,
    pub duration_secs: f32,
    pub image_path: String,
    pub sound_path: String,
}

impl Default for AlertStyleConfig {
    fn default() -> Self {
        Self {
            template: "{user} triggered an alert!".into(),
            duration_secs: 5.0,
            image_path: String::new(),
            sound_path: String::new(),
        }
    }
}

/// Complete Alert Studio configuration persisted in `config.toml` or `alerts.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertStudioConfig {
    pub eventsub_enabled: bool,
    pub webhook_enabled: bool,
    pub webhook_port: u16,
    pub follow: AlertStyleConfig,
    pub sub: AlertStyleConfig,
    pub raid: AlertStyleConfig,
    pub donate: AlertStyleConfig,
}

impl Default for AlertStudioConfig {
    fn default() -> Self {
        Self {
            eventsub_enabled: false,
            webhook_enabled: false,
            webhook_port: 8788,
            follow: AlertStyleConfig {
                template: "{user} just followed!".into(),
                duration_secs: 4.5,
                image_path: String::new(),
                sound_path: String::new(),
            },
            sub: AlertStyleConfig {
                template: "{user} subscribed ({detail})!".into(),
                duration_secs: 6.0,
                image_path: String::new(),
                sound_path: String::new(),
            },
            raid: AlertStyleConfig {
                template: "{user} is raiding with {detail}!".into(),
                duration_secs: 7.0,
                image_path: String::new(),
                sound_path: String::new(),
            },
            donate: AlertStyleConfig {
                template: "{user} just donated {amount}!".into(),
                duration_secs: 6.5,
                image_path: String::new(),
                sound_path: String::new(),
            },
        }
    }
}

impl AlertStudioConfig {
    pub fn load_or_default(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn style_for(&self, kind: AlertKind) -> &AlertStyleConfig {
        match kind {
            AlertKind::Follow => &self.follow,
            AlertKind::Sub => &self.sub,
            AlertKind::Raid => &self.raid,
            AlertKind::Donate => &self.donate,
            AlertKind::Shoutout | AlertKind::Marker | AlertKind::HypeClip => &self.follow,
        }
    }

    pub fn format_message(&self, kind: AlertKind, user: &str, amount: &str, detail: &str) -> String {
        self.style_for(kind)
            .template
            .replace("{user}", user)
            .replace("{amount}", amount)
            .replace("{detail}", detail)
    }
}

// ============================================================================
// Local Donation Webhook Listener (Ko-fi / StreamElements / TipeeeStream / JSON)
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct GenericDonationPayload {
    pub user: Option<String>,
    pub from_name: Option<String>,
    pub username: Option<String>,
    pub amount: Option<serde_json::Value>,
    pub currency: Option<String>,
    pub message: Option<String>,
}

/// Normalizes Ko-fi / StreamElements / TipeeeStream / custom JSON into `(user, amount_str, message)`.
pub fn parse_donation_payload(p: &GenericDonationPayload) -> (String, String, String) {
    let user = p
        .user
        .as_deref()
        .or(p.from_name.as_deref())
        .or(p.username.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Anonymous")
        .to_string();

    let raw_amt = match &p.amount {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Number(n)) => format!("{n}"),
        _ => "5.00".into(),
    };
    let cur = p.currency.as_deref().unwrap_or("USD").trim();
    let amount = if raw_amt.starts_with('$') || raw_amt.starts_with('€') || raw_amt.starts_with('£') {
        raw_amt
    } else if cur.eq_ignore_ascii_case("EUR") {
        format!("€{raw_amt}")
    } else {
        format!("${raw_amt}")
    };

    let msg = p.message.clone().unwrap_or_default().trim().to_string();
    (user, amount, msg)
}

pub struct WebhookServerHandle {
    pub port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl WebhookServerHandle {
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for WebhookServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[derive(Clone)]
struct WebhookState {
    bus: EventBus,
}

pub async fn start_donation_webhook(port: u16, bus: EventBus) -> anyhow::Result<WebhookServerHandle> {
    let state = WebhookState { bus: bus.clone() };
    let router = Router::new()
        .route("/webhook/donate", post(handle_json_donation))
        .route("/webhook/streamelements", post(handle_json_donation))
        .route("/webhook/kofi", post(handle_kofi_form))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let (tx, rx) = oneshot::channel::<()>();

    bus.log(format!(
        "Donation Webhook listening on http://127.0.0.1:{port}/webhook/donate (also /webhook/kofi, /webhook/streamelements)"
    ));

    tokio::spawn(async move {
        let srv = axum::serve(listener, router).with_graceful_shutdown(async {
            let _ = rx.await;
        });
        if let Err(e) = srv.await {
            bus.log(format!("Donation Webhook error: {e}"));
        }
    });

    Ok(WebhookServerHandle { port, shutdown_tx: Some(tx) })
}

async fn handle_json_donation(
    State(st): State<WebhookState>,
    Json(payload): Json<GenericDonationPayload>,
) -> StatusCode {
    let (user, amount, msg) = parse_donation_payload(&payload);
    let detail = if msg.is_empty() {
        format!("Donated {amount}")
    } else {
        format!("{amount} — {msg}")
    };
    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
    st.bus.publish(StreamEvent::Alert {
        kind: AlertKind::Donate,
        user,
        detail,
        timestamp: ts,
    });
    StatusCode::OK
}

async fn handle_kofi_form(
    State(st): State<WebhookState>,
    Form(form): Form<HashMap<String, String>>,
) -> StatusCode {
    let Some(raw_json) = form.get("data") else {
        return StatusCode::BAD_REQUEST;
    };
    let Ok(payload) = serde_json::from_str::<GenericDonationPayload>(raw_json) else {
        return StatusCode::BAD_REQUEST;
    };
    let (user, amount, msg) = parse_donation_payload(&payload);
    let detail = if msg.is_empty() {
        format!("Ko-fi {amount}")
    } else {
        format!("Ko-fi {amount} — {msg}")
    };
    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
    st.bus.publish(StreamEvent::Alert {
        kind: AlertKind::Donate,
        user,
        detail,
        timestamp: ts,
    });
    StatusCode::OK
}

// ============================================================================
// Twitch EventSub WebSocket Client (`wss://eventsub.wss.twitch.tv/ws`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct EventSubConfig {
    pub client_id: String,
    pub oauth_token: String,
    pub channel_login: String,
}

pub struct EventSubHandle {
    shutdown: watch::Sender<bool>,
}

impl EventSubHandle {
    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}

impl Drop for EventSubHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Spawns the auto-reconnecting Twitch EventSub WebSocket client on the current Tokio runtime.
pub fn spawn_eventsub_client(cfg: EventSubConfig, bus: EventBus) -> EventSubHandle {
    let (tx, rx) = watch::channel(false);
    tokio::spawn(run_eventsub(cfg, bus, rx));
    EventSubHandle { shutdown: tx }
}

async fn run_eventsub(cfg: EventSubConfig, bus: EventBus, mut shutdown: watch::Receiver<bool>) {
    let mut url = EVENTSUB_WS.to_string();
    let mut attempt: u32 = 0;

    loop {
        if *shutdown.borrow() {
            break;
        }
        match eventsub_session(&url, &cfg, &bus, &mut shutdown).await {
            Ok(Some(reconnect_url)) => {
                url = reconnect_url;
                attempt = 0;
                continue;
            }
            Ok(None) => break,
            Err(e) => {
                bus.log(format!("EventSub: {e}"));
                url = EVENTSUB_WS.to_string();
            }
        }
        attempt += 1;
        let delay = Duration::from_secs((2u64 << attempt.min(4)).min(30));
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => {}
        }
    }
}

/// Parses an EventSub notification JSON envelope into a `StreamEvent::Alert`, if recognized.
pub fn parse_eventsub_notification(raw: &str) -> Option<StreamEvent> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let msg_type = v.pointer("/metadata/message_type")?.as_str()?;
    if msg_type != "notification" {
        return None;
    }
    let sub_type = v.pointer("/payload/subscription/type")?.as_str()?;
    let ev = v.pointer("/payload/event")?;
    let ts = chrono::Local::now().format("%H:%M:%S").to_string();

    match sub_type {
        "channel.follow" => {
            let user = ev.get("user_name")?.as_str()?.to_string();
            Some(StreamEvent::Alert {
                kind: AlertKind::Follow,
                user,
                detail: "New Twitch Follower".into(),
                timestamp: ts,
            })
        }
        "channel.subscribe" => {
            let user = ev.get("user_name")?.as_str()?.to_string();
            let tier = ev.get("tier").and_then(|t| t.as_str()).unwrap_or("1000");
            let tier_lbl = match tier {
                "2000" => "Tier 2",
                "3000" => "Tier 3",
                _ => "Tier 1",
            };
            Some(StreamEvent::Alert {
                kind: AlertKind::Sub,
                user,
                detail: format!("{tier_lbl} Subscription"),
                timestamp: ts,
            })
        }
        "channel.subscription.gift" => {
            let user = ev
                .get("user_name")
                .and_then(|u| u.as_str())
                .unwrap_or("Anonymous")
                .to_string();
            let total = ev.get("total").and_then(|n| n.as_u64()).unwrap_or(1);
            Some(StreamEvent::Alert {
                kind: AlertKind::Sub,
                user,
                detail: format!("Gifted {total} sub(s)!"),
                timestamp: ts,
            })
        }
        "channel.cheer" => {
            let user = ev
                .get("user_name")
                .and_then(|u| u.as_str())
                .unwrap_or("Anonymous")
                .to_string();
            let bits = ev.get("bits").and_then(|n| n.as_u64()).unwrap_or(0);
            let msg = ev.get("message").and_then(|m| m.as_str()).unwrap_or("");
            Some(StreamEvent::Alert {
                kind: AlertKind::Donate,
                user,
                detail: format!("{bits} Bits — {msg}"),
                timestamp: ts,
            })
        }
        "channel.raid" => {
            let user = ev.get("from_broadcaster_user_name")?.as_str()?.to_string();
            let viewers = ev.get("viewers").and_then(|n| n.as_u64()).unwrap_or(0);
            Some(StreamEvent::Alert {
                kind: AlertKind::Raid,
                user,
                detail: format!("{viewers} viewers"),
                timestamp: ts,
            })
        }
        _ => None,
    }
}

async fn eventsub_session(
    ws_url: &str,
    cfg: &EventSubConfig,
    bus: &EventBus,
    shutdown: &mut watch::Receiver<bool>,
) -> anyhow::Result<Option<String>> {
    let token = cfg.oauth_token.trim().strip_prefix("oauth:").unwrap_or(cfg.oauth_token.trim());
    anyhow::ensure!(
        !cfg.client_id.trim().is_empty() && !token.is_empty() && !cfg.channel_login.trim().is_empty(),
        "EventSub requires Client ID, OAuth token, and Channel name in Settings"
    );

    let (ws, _) = tokio_tungstenite::connect_async(ws_url).await?;
    let (_sink, mut stream) = ws.split();
    bus.log("EventSub: WebSocket connected, awaiting session welcome...");

    loop {
        tokio::select! {
            _ = shutdown.changed() => return Ok(None),
            item = stream.next() => {
                let Some(msg) = item else { anyhow::bail!("EventSub socket closed"); };
                if let Message::Text(txt) = msg? {
                    let s = txt.as_str();
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(s) {
                        let mtype = v.pointer("/metadata/message_type").and_then(|x| x.as_str()).unwrap_or("");
                        match mtype {
                            "session_welcome" => {
                                if let Some(sid) = v.pointer("/payload/session/id").and_then(|x| x.as_str()) {
                                    bus.log(format!("EventSub: session active ({sid})"));
                                    if let Err(e) = subscribe_eventsub_topics(cfg, token, sid).await {
                                        bus.log(format!("EventSub subscribe warning: {e}"));
                                    } else {
                                        bus.system("Twitch EventSub alerts live (Follows, Subs, Cheers, Raids)");
                                    }
                                }
                            }
                            "session_reconnect" => {
                                if let Some(rurl) = v.pointer("/payload/session/reconnect_url").and_then(|x| x.as_str()) {
                                    return Ok(Some(rurl.to_string()));
                                }
                            }
                            "notification" => {
                                if let Some(ev) = parse_eventsub_notification(s) {
                                    bus.publish(ev);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

async fn subscribe_eventsub_topics(
    cfg: &EventSubConfig,
    token: &str,
    session_id: &str,
) -> anyhow::Result<()> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(10)).build()?;
    let auth = format!("Bearer {token}");
    let login = cfg.channel_login.trim().trim_start_matches('#').to_lowercase();

    let uresp = http
        .get("https://api.twitch.tv/helix/users")
        .query(&[("login", login.as_str())])
        .header("Client-Id", cfg.client_id.trim())
        .header("Authorization", &auth)
        .send()
        .await?;
    let ujson: serde_json::Value = uresp.json().await?;
    let bid = ujson
        .pointer("/data/0/id")
        .and_then(|x| x.as_str())
        .ok_or_else(|| anyhow::anyhow!("Could not resolve broadcaster_id for {login}"))?;

    let subs = [
        ("channel.follow", "2", serde_json::json!({"broadcaster_user_id": bid, "moderator_user_id": bid})),
        ("channel.subscribe", "1", serde_json::json!({"broadcaster_user_id": bid})),
        ("channel.subscription.gift", "1", serde_json::json!({"broadcaster_user_id": bid})),
        ("channel.cheer", "1", serde_json::json!({"broadcaster_user_id": bid})),
        ("channel.raid", "1", serde_json::json!({"to_broadcaster_user_id": bid})),
    ];

    for (sub_type, version, condition) in subs {
        let body = serde_json::json!({
            "type": sub_type,
            "version": version,
            "condition": condition,
            "transport": {
                "method": "websocket",
                "session_id": session_id
            }
        });
        let _ = http
            .post("https://api.twitch.tv/helix/eventsub/subscriptions")
            .header("Client-Id", cfg.client_id.trim())
            .header("Authorization", &auth)
            .json(&body)
            .send()
            .await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donation_payload_parsing() {
        let p = GenericDonationPayload {
            user: None,
            from_name: Some("KoFiFan".into()),
            username: None,
            amount: Some(serde_json::json!("12.50")),
            currency: Some("EUR".into()),
            message: Some("Great stream!".into()),
        };
        let (u, a, m) = parse_donation_payload(&p);
        assert_eq!(u, "KoFiFan");
        assert_eq!(a, "€12.50");
        assert_eq!(m, "Great stream!");
    }

    #[test]
    fn eventsub_follow_and_raid_parsing() {
        let follow = r#"{"metadata":{"message_type":"notification"},"payload":{"subscription":{"type":"channel.follow"},"event":{"user_name":"CobaltFan"}}}"#;
        match parse_eventsub_notification(follow).unwrap() {
            StreamEvent::Alert { kind, user, .. } => {
                assert_eq!(kind, AlertKind::Follow);
                assert_eq!(user, "CobaltFan");
            }
            other => panic!("unexpected {other:?}"),
        }
        let raid = r#"{"metadata":{"message_type":"notification"},"payload":{"subscription":{"type":"channel.raid"},"event":{"from_broadcaster_user_name":"BigRaider","viewers":77}}}"#;
        match parse_eventsub_notification(raid).unwrap() {
            StreamEvent::Alert { kind, user, detail, .. } => {
                assert_eq!(kind, AlertKind::Raid);
                assert_eq!(user, "BigRaider");
                assert!(detail.contains("77"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
