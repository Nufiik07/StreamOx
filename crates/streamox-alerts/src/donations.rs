// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Strictly opt-in third-party Donation & Tip integrations:
//! - StreamElements WebSocket (Socket.IO JWT auth)
//! - Streamlabs WebSocket (Socket API token)
//! - Ko-fi / Tipply / Custom local HTTP JSON Webhook (`{ donor, amount, currency, message }`)
//!
//! When disabled (`enabled == false`), spawns ZERO background tasks, ZERO sockets, and ZERO buffers.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Form, Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use streamox_core::{AlertKind, DonationIntegrationsConfig, EventBus, StreamEvent};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;

const STREAMELEMENTS_WS: &str =
    "wss://realtime.streamelements.com/socket.io/?EIO=3&transport=websocket";

/// Normalized donation/tip event parsed from StreamElements, Streamlabs, Ko-fi, Tipply, or Custom Webhook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDonationTip {
    pub donor: String,
    pub amount_label: String,
    pub message: String,
    pub source: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct CustomTipPayload {
    pub donor: Option<String>,
    pub user: Option<String>,
    pub from_name: Option<String>,
    pub username: Option<String>,
    pub name: Option<String>,
    pub amount: Option<serde_json::Value>,
    pub currency: Option<String>,
    pub message: Option<String>,
}

/// Formats `(raw_amount, currency)` into a crisp display label such as `+$10.00` or `+€5.50`.
pub fn format_tip_amount(raw: Option<&serde_json::Value>, currency: Option<&str>) -> String {
    let amt_str = match raw {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Number(n)) => {
            if let Some(f) = n.as_f64() {
                format!("{f:.2}")
            } else {
                n.to_string()
            }
        }
        _ => "5.00".to_string(),
    };
    if amt_str.starts_with('$') || amt_str.starts_with('€') || amt_str.starts_with('£') {
        return format!("+{amt_str}");
    }
    let cur = currency.unwrap_or("USD").trim().to_uppercase();
    match cur.as_str() {
        "EUR" => format!("+€{amt_str}"),
        "GBP" => format!("+£{amt_str}"),
        "USD" | "" => format!("+${amt_str}"),
        other => format!("+{amt_str} {other}"),
    }
}

/// Parses a Ko-fi / Tipply / Custom JSON tip payload `{ donor, amount, currency, message }`.
pub fn parse_custom_tip_payload(p: &CustomTipPayload, source: &'static str) -> ParsedDonationTip {
    let donor = p
        .donor
        .as_deref()
        .or(p.from_name.as_deref())
        .or(p.user.as_deref())
        .or(p.username.as_deref())
        .or(p.name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Anonymous")
        .to_string();
    let amount_label = format_tip_amount(p.amount.as_ref(), p.currency.as_deref());
    let message = p.message.clone().unwrap_or_default().trim().to_string();
    ParsedDonationTip {
        donor,
        amount_label,
        message,
        source,
    }
}

/// Parses a StreamElements Socket.IO text frame (`42["event", {...}]`) into a tip if it is a donation.
pub fn parse_streamelements_frame(raw: &str) -> Option<ParsedDonationTip> {
    let json_part = raw.strip_prefix("42")?;
    let arr: serde_json::Value = serde_json::from_str(json_part).ok()?;
    let ev_name = arr.get(0)?.as_str()?;
    if ev_name != "event" && ev_name != "event:test" {
        return None;
    }
    let body = arr.get(1)?;
    let kind = body.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind != "tip" {
        return None;
    }
    let data = body.get("data")?;
    let donor = data
        .get("username")
        .or_else(|| data.get("displayName"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Anonymous")
        .to_string();
    let amount_label = format_tip_amount(data.get("amount"), data.get("currency").and_then(|v| v.as_str()));
    let message = data
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    Some(ParsedDonationTip {
        donor,
        amount_label,
        message,
        source: "StreamElements",
    })
}

/// Parses a Streamlabs Socket.IO text frame (`42["event", {...}]`) into one or more donation tips.
pub fn parse_streamlabs_frame(raw: &str) -> Vec<ParsedDonationTip> {
    let mut out = Vec::new();
    let Some(json_part) = raw.strip_prefix("42") else {
        return out;
    };
    let Ok(arr) = serde_json::from_str::<serde_json::Value>(json_part) else {
        return out;
    };
    if arr.get(0).and_then(|v| v.as_str()) != Some("event") {
        return out;
    }
    let Some(body) = arr.get(1) else {
        return out;
    };
    if body.get("type").and_then(|v| v.as_str()) != Some("donation") {
        return out;
    }
    let Some(msgs) = body.get("message").and_then(|v| v.as_array()) else {
        return out;
    };
    for m in msgs {
        let donor = m
            .get("from")
            .or_else(|| m.get("name"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Anonymous")
            .to_string();
        let amount_label = m
            .get("formatted_amount")
            .and_then(|v| v.as_str())
            .map(|s| {
                let t = s.trim();
                if t.starts_with('+') { t.to_string() } else { format!("+{t}") }
            })
            .unwrap_or_else(|| {
                format_tip_amount(m.get("amount"), m.get("currency").and_then(|v| v.as_str()))
            });
        let message = m
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        out.push(ParsedDonationTip {
            donor,
            amount_label,
            message,
            source: "Streamlabs",
        });
    }
    out
}

fn publish_tip(bus: &EventBus, tip: ParsedDonationTip) {
    let detail = if tip.message.is_empty() {
        format!("{} ({})", tip.amount_label, tip.source)
    } else {
        format!("{} — {}", tip.amount_label, tip.message)
    };
    let ts = chrono::Local::now().format("%H:%M:%S").to_string();
    bus.publish(StreamEvent::Alert {
        kind: AlertKind::Donate,
        user: tip.donor,
        detail,
        timestamp: ts,
    });
}

struct WsWorker {
    key: String,
    connected: Arc<AtomicBool>,
    shutdown_tx: watch::Sender<bool>,
    handle: JoinHandle<()>,
}

impl WsWorker {
    fn stop(self) {
        let _ = self.shutdown_tx.send(true);
        self.handle.abort();
    }
}

struct CustomWebhookWorker {
    port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
    handle: JoinHandle<()>,
}

impl CustomWebhookWorker {
    fn stop(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        self.handle.abort();
    }
}

/// Manages strictly opt-in StreamElements, Streamlabs, and Ko-fi/Tipply/Custom webhook workers.
/// Zero tasks, zero sockets, and zero buffers exist while disabled.
#[derive(Default)]
pub struct DonationIntegrationsManager {
    streamelements: Option<WsWorker>,
    streamlabs: Option<WsWorker>,
    custom_webhook: Option<CustomWebhookWorker>,
}

impl DonationIntegrationsManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns exact count of live background tasks (guaranteed `0` when all toggles are OFF).
    pub fn active_worker_count(&self) -> usize {
        usize::from(self.streamelements.is_some())
            + usize::from(self.streamlabs.is_some())
            + usize::from(self.custom_webhook.is_some())
    }

    pub fn streamelements_connected(&self) -> bool {
        self.streamelements
            .as_ref()
            .is_some_and(|w| w.connected.load(Ordering::Relaxed))
    }

    pub fn streamlabs_connected(&self) -> bool {
        self.streamlabs
            .as_ref()
            .is_some_and(|w| w.connected.load(Ordering::Relaxed))
    }

    pub fn custom_webhook_listening(&self) -> bool {
        self.custom_webhook.is_some()
    }

    /// Reconciles live workers strictly against `cfg`.
    /// Toggling any provider OFF immediately aborts its task and releases all buffers/sockets.
    pub fn sync(
        &mut self,
        rt: &tokio::runtime::Runtime,
        cfg: &DonationIntegrationsConfig,
        bus: &EventBus,
    ) {
        // 1. StreamElements WebSocket
        let se_want = cfg.streamelements_enabled && !cfg.streamelements_jwt.trim().is_empty();
        if !se_want {
            if let Some(w) = self.streamelements.take() {
                w.stop();
                bus.log("Donations: StreamElements listener stopped (0 KB idle).");
            }
        } else {
            let jwt = cfg.streamelements_jwt.trim().to_string();
            let needs_spawn = self
                .streamelements
                .as_ref()
                .is_none_or(|w| w.key != jwt);
            if needs_spawn {
                if let Some(old) = self.streamelements.take() {
                    old.stop();
                }
                self.streamelements = Some(spawn_streamelements_worker(rt, jwt, bus.clone()));
            }
        }

        // 2. Streamlabs WebSocket
        let sl_want = cfg.streamlabs_enabled && !cfg.streamlabs_socket_token.trim().is_empty();
        if !sl_want {
            if let Some(w) = self.streamlabs.take() {
                w.stop();
                bus.log("Donations: Streamlabs listener stopped (0 KB idle).");
            }
        } else {
            let tok = cfg.streamlabs_socket_token.trim().to_string();
            let needs_spawn = self.streamlabs.as_ref().is_none_or(|w| w.key != tok);
            if needs_spawn {
                if let Some(old) = self.streamlabs.take() {
                    old.stop();
                }
                self.streamlabs = Some(spawn_streamlabs_worker(rt, tok, bus.clone()));
            }
        }

        // 3. Ko-fi / Tipply / Custom local HTTP Webhook
        if !cfg.custom_webhook_enabled {
            if let Some(w) = self.custom_webhook.take() {
                w.stop();
                bus.log("Donations: Custom/Ko-fi webhook server stopped (0 KB idle).");
            }
        } else {
            let port = if cfg.custom_webhook_port == 0 {
                9850
            } else {
                cfg.custom_webhook_port
            };
            let needs_spawn = self.custom_webhook.as_ref().is_none_or(|w| w.port != port);
            if needs_spawn {
                if let Some(old) = self.custom_webhook.take() {
                    old.stop();
                }
                self.custom_webhook = Some(spawn_custom_webhook_worker(rt, port, bus.clone()));
            }
        }
    }

    /// Stops all donation workers immediately and frees all handles.
    pub fn stop_all(&mut self) {
        if let Some(w) = self.streamelements.take() {
            w.stop();
        }
        if let Some(w) = self.streamlabs.take() {
            w.stop();
        }
        if let Some(w) = self.custom_webhook.take() {
            w.stop();
        }
    }
}

impl Drop for DonationIntegrationsManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn spawn_streamelements_worker(
    rt: &tokio::runtime::Runtime,
    jwt: String,
    bus: EventBus,
) -> WsWorker {
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let connected = Arc::new(AtomicBool::new(false));
    let conn_flag = connected.clone();
    let key = jwt.clone();

    let handle = rt.spawn(async move {
        let mut backoff = Duration::from_secs(3);
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            match tokio_tungstenite::connect_async(STREAMELEMENTS_WS).await {
                Ok((ws, _)) => {
                    backoff = Duration::from_secs(3);
                    let (mut sink, mut stream) = ws.split();
                    let auth = serde_json::json!(["authenticate", {"method": "jwt", "token": jwt}]);
                    let _ = sink.send(Message::Text(format!("42{auth}").into())).await;
                    conn_flag.store(true, Ordering::Relaxed);
                    bus.log("Donations: StreamElements WebSocket connected.");
                    loop {
                        tokio::select! {
                            _ = shutdown_rx.changed() => {
                                conn_flag.store(false, Ordering::Relaxed);
                                return;
                            }
                            item = stream.next() => {
                                match item {
                                    Some(Ok(Message::Text(txt))) => {
                                        let s = txt.as_str();
                                        if s == "2" {
                                            let _ = sink.send(Message::Text("3".into())).await;
                                        } else if let Some(tip) = parse_streamelements_frame(s) {
                                            publish_tip(&bus, tip);
                                        }
                                    }
                                    Some(Ok(Message::Ping(p))) => {
                                        let _ = sink.send(Message::Pong(p)).await;
                                    }
                                    Some(Ok(Message::Close(_))) | None => break,
                                    Some(Err(_)) => break,
                                    _ => {}
                                }
                            }
                        }
                    }
                    conn_flag.store(false, Ordering::Relaxed);
                }
                Err(e) => {
                    conn_flag.store(false, Ordering::Relaxed);
                    bus.log(format!("Donations: StreamElements connect retry in {}s ({e})", backoff.as_secs()));
                }
            }
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                _ = tokio::time::sleep(backoff) => {}
            }
            backoff = (backoff * 2).min(Duration::from_secs(60));
        }
        conn_flag.store(false, Ordering::Relaxed);
    });

    WsWorker {
        key,
        connected,
        shutdown_tx,
        handle,
    }
}

fn spawn_streamlabs_worker(
    rt: &tokio::runtime::Runtime,
    socket_token: String,
    bus: EventBus,
) -> WsWorker {
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let connected = Arc::new(AtomicBool::new(false));
    let conn_flag = connected.clone();
    let key = socket_token.clone();

    let handle = rt.spawn(async move {
        let ws_url = format!(
            "wss://sockets.streamlabs.com/socket.io/?token={socket_token}&EIO=3&transport=websocket"
        );
        let mut backoff = Duration::from_secs(3);
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            match tokio_tungstenite::connect_async(&ws_url).await {
                Ok((ws, _)) => {
                    backoff = Duration::from_secs(3);
                    let (mut sink, mut stream) = ws.split();
                    conn_flag.store(true, Ordering::Relaxed);
                    bus.log("Donations: Streamlabs WebSocket connected.");
                    loop {
                        tokio::select! {
                            _ = shutdown_rx.changed() => {
                                conn_flag.store(false, Ordering::Relaxed);
                                return;
                            }
                            item = stream.next() => {
                                match item {
                                    Some(Ok(Message::Text(txt))) => {
                                        let s = txt.as_str();
                                        if s == "2" {
                                            let _ = sink.send(Message::Text("3".into())).await;
                                        } else {
                                            for tip in parse_streamlabs_frame(s) {
                                                publish_tip(&bus, tip);
                                            }
                                        }
                                    }
                                    Some(Ok(Message::Ping(p))) => {
                                        let _ = sink.send(Message::Pong(p)).await;
                                    }
                                    Some(Ok(Message::Close(_))) | None => break,
                                    Some(Err(_)) => break,
                                    _ => {}
                                }
                            }
                        }
                    }
                    conn_flag.store(false, Ordering::Relaxed);
                }
                Err(e) => {
                    conn_flag.store(false, Ordering::Relaxed);
                    bus.log(format!("Donations: Streamlabs connect retry in {}s ({e})", backoff.as_secs()));
                }
            }
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                _ = tokio::time::sleep(backoff) => {}
            }
            backoff = (backoff * 2).min(Duration::from_secs(60));
        }
        conn_flag.store(false, Ordering::Relaxed);
    });

    WsWorker {
        key,
        connected,
        shutdown_tx,
        handle,
    }
}

#[derive(Clone)]
struct TipWebhookState {
    bus: EventBus,
}

fn spawn_custom_webhook_worker(
    rt: &tokio::runtime::Runtime,
    port: u16,
    bus: EventBus,
) -> CustomWebhookWorker {
    let (tx, rx) = oneshot::channel::<()>();
    let handle = rt.spawn(async move {
        let state = TipWebhookState { bus: bus.clone() };
        let router = Router::new()
            .route("/", post(handle_custom_tip_json))
            .route("/webhook/donate", post(handle_custom_tip_json))
            .route("/webhook/tip", post(handle_custom_tip_json))
            .route("/webhook/kofi", post(handle_kofi_tip_form))
            .with_state(state);

        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                bus.log(format!(
                    "Donations: Ko-fi / Tipply / Custom Webhook listening on http://127.0.0.1:{port}/webhook/tip"
                ));
                let srv = axum::serve(listener, router).with_graceful_shutdown(async {
                    let _ = rx.await;
                });
                let _ = srv.await;
            }
            Err(e) => {
                bus.log(format!("Donations: failed to bind custom webhook port {port}: {e}"));
            }
        }
    });

    CustomWebhookWorker {
        port,
        shutdown_tx: Some(tx),
        handle,
    }
}

async fn handle_custom_tip_json(
    State(st): State<TipWebhookState>,
    Json(payload): Json<CustomTipPayload>,
) -> StatusCode {
    let tip = parse_custom_tip_payload(&payload, "Webhook");
    publish_tip(&st.bus, tip);
    StatusCode::OK
}

async fn handle_kofi_tip_form(
    State(st): State<TipWebhookState>,
    Form(fields): Form<HashMap<String, String>>,
) -> StatusCode {
    if let Some(raw) = fields.get("data") {
        if let Ok(payload) = serde_json::from_str::<CustomTipPayload>(raw) {
            let tip = parse_custom_tip_payload(&payload, "Ko-fi");
            publish_tip(&st.bus, tip);
            return StatusCode::OK;
        }
    }
    StatusCode::BAD_REQUEST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_donation_integrations_spawn_zero_workers_and_zero_buffers() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let bus = EventBus::new(64);
        let cfg = DonationIntegrationsConfig::default();

        assert!(!cfg.streamelements_enabled);
        assert!(!cfg.streamlabs_enabled);
        assert!(!cfg.custom_webhook_enabled);
        assert!(!cfg.any_enabled());

        let mut mgr = DonationIntegrationsManager::new();
        mgr.sync(&rt, &cfg, &bus);

        assert_eq!(mgr.active_worker_count(), 0);
        assert!(!mgr.streamelements_connected());
        assert!(!mgr.streamlabs_connected());
        assert!(!mgr.custom_webhook_listening());

        // Even if enabled flag is true with empty token, SE/SL must NOT spawn dead sockets
        let mut empty_tok = cfg.clone();
        empty_tok.streamelements_enabled = true;
        empty_tok.streamlabs_enabled = true;
        mgr.sync(&rt, &empty_tok, &bus);
        assert_eq!(mgr.active_worker_count(), 0);
    }

    #[test]
    fn parses_streamelements_streamlabs_and_custom_json_tips() {
        let se = r#"42["event",{"type":"tip","data":{"username":"SE_Donor","amount":15,"currency":"EUR","message":"Nice clutch!"}}]"#;
        let parsed_se = parse_streamelements_frame(se).expect("SE tip");
        assert_eq!(parsed_se.donor, "SE_Donor");
        assert_eq!(parsed_se.amount_label, "+€15.00");
        assert_eq!(parsed_se.message, "Nice clutch!");
        assert_eq!(parsed_se.source, "StreamElements");

        let sl = r#"42["event",{"type":"donation","message":[{"from":"SL_Fan","formatted_amount":"$25.00","message":"Keep grinding!"}]}]"#;
        let parsed_sl = parse_streamlabs_frame(sl);
        assert_eq!(parsed_sl.len(), 1);
        assert_eq!(parsed_sl[0].donor, "SL_Fan");
        assert_eq!(parsed_sl[0].amount_label, "+$25.00");
        assert_eq!(parsed_sl[0].message, "Keep grinding!");

        let custom: CustomTipPayload = serde_json::from_str(
            r#"{"donor":"TipplyUser","amount":7.5,"currency":"USD","message":"GG!"}"#,
        )
        .unwrap();
        let parsed_c = parse_custom_tip_payload(&custom, "Webhook");
        assert_eq!(parsed_c.donor, "TipplyUser");
        assert_eq!(parsed_c.amount_label, "+$7.50");
        assert_eq!(parsed_c.message, "GG!");
    }
}
