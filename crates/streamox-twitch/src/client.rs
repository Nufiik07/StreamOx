use crate::parser::{parse_irc_line, IrcMessage};
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use streamox_core::{ChatPlatform, EventBus, StreamEvent, TwitchConnectionState};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;

const TWITCH_WS: &str = "wss://irc-ws.chat.twitch.tv:443";

#[derive(Debug, Clone)]
pub struct TwitchClientConfig {
    pub channel: String,
    pub username: Option<String>,
    pub oauth_token: Option<String>,
}

/// Normalizes a Twitch OAuth token so users can paste with or without the `oauth:` prefix.
pub fn normalize_oauth_token(raw: &str) -> String {
    let tok = raw.trim();
    if tok.is_empty() {
        return String::new();
    }
    if tok.len() >= 6 && tok[..6].eq_ignore_ascii_case("oauth:") {
        format!("oauth:{}", &tok[6..])
    } else {
        format!("oauth:{tok}")
    }
}

impl TwitchClientConfig {
    pub fn normalized_channel(&self) -> String {
        self.channel.trim().trim_start_matches('#').to_lowercase()
    }

    /// Returns (nick, pass) if authenticated, `None` for anonymous.
    pub fn credentials(&self) -> Option<(String, String)> {
        let user = self.username.as_deref()?.trim().to_lowercase();
        let tok = self.oauth_token.as_deref()?.trim();
        if user.is_empty() || tok.is_empty() {
            return None;
        }
        Some((user, normalize_oauth_token(tok)))
    }
}

fn anon_nick() -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(12345);
    format!("justinfan{}", 10000 + n % 80000)
}

pub struct TwitchClientHandle {
    shutdown: watch::Sender<bool>,
}

impl TwitchClientHandle {
    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}

impl Drop for TwitchClientHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Spawns the client on the current tokio runtime.
pub fn spawn_twitch_client(config: TwitchClientConfig, bus: EventBus) -> TwitchClientHandle {
    let (tx, rx) = watch::channel(false);
    tokio::spawn(run(config, bus, rx));
    TwitchClientHandle { shutdown: tx }
}

enum Exit {
    Shutdown,
    Disconnected,
}

async fn run(config: TwitchClientConfig, bus: EventBus, mut shutdown: watch::Receiver<bool>) {
    let mut attempt: u32 = 0;
    loop {
        if *shutdown.borrow() {
            break;
        }
        if attempt == 0 {
            bus.publish(StreamEvent::TwitchConnection(TwitchConnectionState::Connecting));
        } else {
            bus.publish(StreamEvent::TwitchConnection(TwitchConnectionState::Reconnecting { attempt }));
        }
        match session(&config, &bus, &mut shutdown, &mut attempt).await {
            Ok(Exit::Shutdown) => break,
            Ok(Exit::Disconnected) => bus.log("Twitch: connection closed"),
            Err(e) => bus.log(format!("Twitch: connection error: {e}")),
        }
        attempt += 1;
        let delay = Duration::from_secs(match attempt {
            1 => 2,
            2 => 5,
            _ => 15,
        });
        bus.publish(StreamEvent::TwitchConnection(TwitchConnectionState::Reconnecting { attempt }));
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => {}
        }
    }
    bus.publish(StreamEvent::TwitchConnection(TwitchConnectionState::Disconnected));
}

async fn session(
    config: &TwitchClientConfig,
    bus: &EventBus,
    shutdown: &mut watch::Receiver<bool>,
    attempt: &mut u32,
) -> anyhow::Result<Exit> {
    let channel = config.normalized_channel();
    anyhow::ensure!(!channel.is_empty(), "no Twitch channel configured");
    let creds = config.credentials();
    let authenticated = creds.is_some();

    // Subscribe before connecting so no SendChat is missed.
    let mut events = bus.subscribe();

    let (ws, _) = tokio_tungstenite::connect_async(TWITCH_WS).await?;
    let (mut sink, mut stream) = ws.split();

    let (nick, pass) = creds.clone().unwrap_or_else(|| (anon_nick(), "SCHMOOPIIE".into()));
    sink.send(Message::Text("CAP REQ :twitch.tv/tags twitch.tv/commands".into())).await?;
    sink.send(Message::Text(format!("PASS {pass}").into())).await?;
    sink.send(Message::Text(format!("NICK {nick}").into())).await?;
    sink.send(Message::Text(format!("JOIN #{channel}").into())).await?;

    let my_name = config.username.clone().unwrap_or_default();

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                let _ = sink.send(Message::Text("PART".into())).await;
                let _ = sink.close().await;
                return Ok(Exit::Shutdown);
            }
            ev = events.recv() => {
                match ev {
                    Ok(StreamEvent::SendChat(text)) => {
                        let clean: String = text.chars().filter(|c| *c != '\r' && *c != '\n').collect();
                        if clean.trim().is_empty() { continue; }
                        if !authenticated {
                            bus.log("Twitch: chat is read-only (set username + OAuth token in Settings to send)");
                            continue;
                        }
                        sink.send(Message::Text(format!("PRIVMSG #{channel} :{clean}").into())).await?;
                        bus.publish(StreamEvent::ChatMessage {
                            id: format!("local-{}", chrono::Utc::now().timestamp_millis()),
                            user_id: String::new(),
                            user: my_name.clone(),
                            color: None,
                            badges: vec![streamox_core::ChatBadge::Broadcaster],
                            platform: ChatPlatform::Twitch,
                            text: clean,
                            timestamp: chrono::Utc::now(),
                        });
                    }
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return Ok(Exit::Shutdown),
                }
            }
            msg = stream.next() => {
                let Some(msg) = msg else { return Ok(Exit::Disconnected) };
                match msg? {
                    Message::Text(t) => {
                        for line in t.as_str().split("\r\n").filter(|l| !l.is_empty()) {
                            match parse_irc_line(line) {
                                IrcMessage::Ping(p) => {
                                    sink.send(Message::Text(format!("PONG :{p}").into())).await?;
                                }
                                IrcMessage::PrivMsg { id, user_id, user, color, badges, text } => {
                                    bus.publish(StreamEvent::ChatMessage {
                                        id,
                                        user_id,
                                        user,
                                        color,
                                        badges,
                                        platform: ChatPlatform::Twitch,
                                        text,
                                        timestamp: chrono::Utc::now(),
                                    });
                                }
                                IrcMessage::ClearMsg { target_msg_id } => {
                                    bus.publish(StreamEvent::ChatDeleted { msg_id: target_msg_id });
                                }
                                IrcMessage::ClearChat { target_user } => {
                                    if let Some(u) = target_user {
                                        bus.publish(StreamEvent::UserModerated {
                                            username: u,
                                            summary: "Timed out / banned".into(),
                                        });
                                    }
                                }
                                IrcMessage::Notice(n) => {
                                    bus.log(format!("Twitch notice: {n}"));
                                    if n.contains("authentication failed") {
                                        anyhow::bail!("login authentication failed (check username/OAuth token)");
                                    }
                                }
                                IrcMessage::Reconnect => return Ok(Exit::Disconnected),
                                IrcMessage::Other => {
                                    if line.contains(" 366 ") {
                                        *attempt = 0;
                                        bus.publish(StreamEvent::TwitchConnection(
                                            TwitchConnectionState::Connected { channel: channel.clone(), authenticated },
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    Message::Ping(p) => { sink.send(Message::Pong(p)).await?; }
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
    fn oauth_token_normalization_and_anonymous_fallback() {
        assert_eq!(normalize_oauth_token("abc123"), "oauth:abc123");
        assert_eq!(normalize_oauth_token("oauth:abc123"), "oauth:abc123");
        assert_eq!(normalize_oauth_token("OAUTH:abc123"), "oauth:abc123");
        assert_eq!(normalize_oauth_token("   "), "");

        let anon = TwitchClientConfig {
            channel: "#Shroud".into(),
            username: None,
            oauth_token: None,
        };
        assert_eq!(anon.normalized_channel(), "shroud");
        assert!(anon.credentials().is_none());

        let authed = TwitchClientConfig {
            channel: "Nufiiik".into(),
            username: Some("Nufiiik".into()),
            oauth_token: Some("tok_999".into()),
        };
        assert_eq!(
            authed.credentials(),
            Some(("nufiiik".into(), "oauth:tok_999".into()))
        );

        assert_eq!(
            parse_irc_line("PING :tmi.twitch.tv"),
            IrcMessage::Ping("tmi.twitch.tv".into())
        );
    }
}
