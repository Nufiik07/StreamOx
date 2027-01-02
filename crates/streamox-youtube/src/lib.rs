// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native YouTube Live Chat & Super Chat client using YouTube Data API v3.

use chrono::{Local, Utc};
use serde::Deserialize;
use std::time::Duration;
use streamox_core::{
    AlertKind, ChatBadge, ChatPlatform, EventBus, StreamEvent, TwitchConnectionState,
};
use tokio::sync::watch;

#[derive(Debug, Clone)]
pub struct YouTubeClientConfig {
    /// Video ID, live broadcast URL (`youtube.com/watch?v=...`, `youtu.be/...`, `youtube.com/live/...`),
    /// or YouTube Channel ID (`UC...`).
    pub channel_or_video: String,
    /// YouTube Data API v3 key.
    pub api_key: String,
}

pub struct YouTubeClientHandle {
    shutdown: watch::Sender<bool>,
}

impl YouTubeClientHandle {
    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}

impl Drop for YouTubeClientHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Spawns the YouTube Live Chat polling client on the active Tokio runtime.
pub fn spawn_youtube_client(config: YouTubeClientConfig, bus: EventBus) -> YouTubeClientHandle {
    let (tx, rx) = watch::channel(false);
    tokio::spawn(run(config, bus, rx));
    YouTubeClientHandle { shutdown: tx }
}

/// Extracts a YouTube Video ID from a full URL or returns the raw ID if valid.
/// Returns `None` for channel IDs (`UC...`) or invalid/empty inputs.
pub fn extract_youtube_video_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    // Check common URL forms
    if let Some(idx) = s.find("v=") {
        let rest = &s[idx + 2..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.len() >= 8 {
            return Some(id);
        }
    }
    for prefix in [
        "youtu.be/",
        "youtube.com/live/",
        "youtube.com/embed/",
        "youtube.com/shorts/",
    ] {
        if let Some(idx) = s.find(prefix) {
            let rest = &s[idx + prefix.len()..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if id.len() >= 8 {
                return Some(id);
            }
        }
    }
    // Raw video ID (typically 11 chars, not starting with UC channel prefix of 24 chars)
    if !s.contains('/')
        && !s.contains('.')
        && !s.contains(' ')
        && !(s.starts_with("UC") && s.len() >= 20)
        && s.len() >= 8
        && s.len() <= 16
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(s.to_string());
    }
    None
}

/// Parsed chat message or Super Chat from YouTube `liveChat/messages`.
#[derive(Debug, Clone, PartialEq)]
pub struct YouTubeChatItem {
    pub id: String,
    pub author_channel_id: String,
    pub author_name: String,
    pub badges: Vec<ChatBadge>,
    pub text: String,
    pub super_chat_amount_display: Option<String>,
    pub super_chat_amount_units: Option<f32>,
    pub super_chat_currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YouTubeChatPage {
    pub next_page_token: Option<String>,
    pub polling_interval_ms: u64,
    pub items: Vec<YouTubeChatItem>,
}

#[derive(Debug, Deserialize)]
struct LiveChatMessagesResponse {
    #[serde(rename = "nextPageToken", default)]
    next_page_token: Option<String>,
    #[serde(rename = "pollingIntervalMillis", default)]
    polling_interval_millis: Option<u64>,
    #[serde(default)]
    items: Vec<RawLiveChatItem>,
}

#[derive(Debug, Deserialize)]
struct RawLiveChatItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    snippet: RawSnippet,
    #[serde(rename = "authorDetails", default)]
    author_details: RawAuthorDetails,
}

#[derive(Debug, Default, Deserialize)]
struct RawSnippet {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(rename = "displayMessage", default)]
    display_message: String,
    #[serde(rename = "textMessageDetails", default)]
    text_message_details: Option<RawTextMessageDetails>,
    #[serde(rename = "superChatDetails", default)]
    super_chat_details: Option<RawSuperChatDetails>,
    #[serde(rename = "superStickerDetails", default)]
    super_sticker_details: Option<RawSuperStickerDetails>,
}

#[derive(Debug, Default, Deserialize)]
struct RawTextMessageDetails {
    #[serde(rename = "messageText", default)]
    message_text: String,
}

#[derive(Debug, Default, Deserialize)]
struct RawSuperChatDetails {
    #[serde(rename = "amountMicros", default)]
    amount_micros: Option<String>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(rename = "amountDisplayString", default)]
    amount_display_string: Option<String>,
    #[serde(rename = "userComment", default)]
    user_comment: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawSuperStickerDetails {
    #[serde(rename = "amountMicros", default)]
    amount_micros: Option<String>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(rename = "amountDisplayString", default)]
    amount_display_string: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawAuthorDetails {
    #[serde(rename = "channelId", default)]
    channel_id: String,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "isChatOwner", default)]
    is_chat_owner: bool,
    #[serde(rename = "isChatModerator", default)]
    is_chat_moderator: bool,
    #[serde(rename = "isChatSponsor", default)]
    is_chat_sponsor: bool,
    #[serde(rename = "isVerified", default)]
    is_verified: bool,
}

fn parse_micros_units(raw: Option<&str>) -> Option<f32> {
    let s = raw?.trim();
    let v: u64 = s.parse().ok()?;
    Some((v as f64 / 1_000_000.0) as f32)
}

/// Pure JSON parser for YouTube Data API v3 `liveChat/messages` responses.
pub fn parse_youtube_live_chat_response(raw: &str) -> anyhow::Result<YouTubeChatPage> {
    let resp: LiveChatMessagesResponse = serde_json::from_str(raw)?;
    let polling_interval_ms = resp.polling_interval_millis.unwrap_or(4500).clamp(2000, 30000);
    let mut items = Vec::new();
    for item in resp.items {
        let author_name = item.author_details.display_name.trim().to_string();
        if author_name.is_empty() {
            continue;
        }
        let mut badges = Vec::new();
        if item.author_details.is_chat_owner {
            badges.push(ChatBadge::Broadcaster);
        }
        if item.author_details.is_chat_moderator {
            badges.push(ChatBadge::Moderator);
        }
        if item.author_details.is_chat_sponsor {
            badges.push(ChatBadge::Subscriber);
        }
        if item.author_details.is_verified {
            badges.push(ChatBadge::Verified);
        }

        let (text, sc_display, sc_units, sc_currency) = match item.snippet.kind.as_str() {
            "superChatEvent" => {
                let d = item.snippet.super_chat_details.unwrap_or_default();
                let comment = d
                    .user_comment
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| item.snippet.display_message.clone());
                let units = parse_micros_units(d.amount_micros.as_deref());
                (comment, d.amount_display_string, units, d.currency)
            }
            "superStickerEvent" => {
                let d = item.snippet.super_sticker_details.unwrap_or_default();
                let units = parse_micros_units(d.amount_micros.as_deref());
                (
                    if item.snippet.display_message.trim().is_empty() {
                        "Sent a Super Sticker!".into()
                    } else {
                        item.snippet.display_message.clone()
                    },
                    d.amount_display_string,
                    units,
                    d.currency,
                )
            }
            _ => {
                let msg = item
                    .snippet
                    .text_message_details
                    .map(|t| t.message_text)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| item.snippet.display_message.clone());
                (msg, None, None, None)
            }
        };

        if text.trim().is_empty() && sc_display.is_none() {
            continue;
        }

        let id = if item.id.trim().is_empty() {
            format!("yt-{}", Utc::now().timestamp_millis())
        } else {
            format!("yt-{}", item.id.trim())
        };

        items.push(YouTubeChatItem {
            id,
            author_channel_id: item.author_details.channel_id,
            author_name,
            badges,
            text,
            super_chat_amount_display: sc_display,
            super_chat_amount_units: sc_units,
            super_chat_currency: sc_currency,
        });
    }
    Ok(YouTubeChatPage {
        next_page_token: resp.next_page_token.filter(|s| !s.trim().is_empty()),
        polling_interval_ms,
        items,
    })
}

async fn resolve_active_live_chat_id(
    client: &reqwest::Client,
    channel_or_video: &str,
    api_key: &str,
) -> anyhow::Result<(String, String)> {
    let trimmed = channel_or_video.trim();
    anyhow::ensure!(!trimmed.is_empty(), "YouTube channel/video ID is empty");
    anyhow::ensure!(!api_key.trim().is_empty(), "YouTube API v3 key is empty");

    let video_id = if let Some(vid) = extract_youtube_video_id(trimmed) {
        vid
    } else {
        // Resolve live video for channel ID via search endpoint
        let search_url = format!(
            "https://www.googleapis.com/youtube/v3/search?part=id&channelId={}&eventType=live&type=video&maxResults=1&key={}",
            trimmed,
            api_key.trim()
        );
        let resp = client.get(&search_url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("YouTube search API returned HTTP {}", resp.status());
        }
        let json: serde_json::Value = resp.json().await?;
        json.get("items")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|it| it.get("id"))
            .and_then(|id| id.get("videoId"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| anyhow::anyhow!("No active live broadcast found for YouTube channel '{trimmed}'"))?
    };

    let vid_url = format!(
        "https://www.googleapis.com/youtube/v3/videos?part=liveStreamingDetails,snippet&id={}&key={}",
        video_id,
        api_key.trim()
    );
    let resp = client.get(&vid_url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("YouTube videos API returned HTTP {}", resp.status());
    }
    let json: serde_json::Value = resp.json().await?;
    let first = json
        .get("items")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .ok_or_else(|| anyhow::anyhow!("YouTube video '{video_id}' not found"))?;
    let chat_id = first
        .get("liveStreamingDetails")
        .and_then(|d| d.get("activeLiveChatId"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("YouTube video '{video_id}' has no active live chat"))?;
    let channel_title = first
        .get("snippet")
        .and_then(|s| s.get("channelTitle"))
        .and_then(|v| v.as_str())
        .unwrap_or(&video_id)
        .to_string();
    Ok((chat_id, channel_title))
}

async fn run(config: YouTubeClientConfig, bus: EventBus, mut shutdown: watch::Receiver<bool>) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            bus.log(format!("YouTube: HTTP client init failed: {e}"));
            return;
        }
    };

    let mut attempt: u32 = 0;
    loop {
        if *shutdown.borrow() {
            break;
        }
        if attempt == 0 {
            bus.publish(StreamEvent::YouTubeConnection(
                TwitchConnectionState::Connecting,
            ));
        } else {
            bus.publish(StreamEvent::YouTubeConnection(
                TwitchConnectionState::Reconnecting { attempt },
            ));
        }

        match poll_session(&client, &config, &bus, &mut shutdown, &mut attempt).await {
            Ok(()) => break,
            Err(e) => bus.log(format!("YouTube: live chat error: {e}")),
        }

        attempt += 1;
        let delay = Duration::from_secs((3u64 << attempt.min(4)).min(45));
        bus.publish(StreamEvent::YouTubeConnection(
            TwitchConnectionState::Reconnecting { attempt },
        ));
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => {}
        }
    }

    bus.publish(StreamEvent::YouTubeConnection(
        TwitchConnectionState::Disconnected,
    ));
}

async fn poll_session(
    client: &reqwest::Client,
    config: &YouTubeClientConfig,
    bus: &EventBus,
    shutdown: &mut watch::Receiver<bool>,
    attempt: &mut u32,
) -> anyhow::Result<()> {
    let (live_chat_id, channel_title) =
        resolve_active_live_chat_id(client, &config.channel_or_video, &config.api_key).await?;
    *attempt = 0;
    bus.log(format!("YouTube: connected to live chat ({channel_title})"));
    bus.publish(StreamEvent::YouTubeConnection(
        TwitchConnectionState::Connected {
            channel: channel_title.clone(),
            authenticated: false,
        },
    ));

    let mut page_token: Option<String> = None;
    let mut first_page = true;

    loop {
        if *shutdown.borrow() {
            return Ok(());
        }
        let mut url = format!(
            "https://www.googleapis.com/youtube/v3/liveChat/messages?liveChatId={}&part=snippet,authorDetails&key={}",
            live_chat_id,
            config.api_key.trim()
        );
        if let Some(tok) = &page_token {
            url.push_str(&format!("&pageToken={tok}"));
        }
        let resp = client.get(&url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("YouTube liveChat/messages HTTP {}", resp.status());
        }
        let raw = resp.text().await?;
        let page = parse_youtube_live_chat_response(&raw)?;
        page_token = page.next_page_token;

        // Avoid replaying old history alerts on initial connect; still emit recent chat lines cleanly
        for item in page.items {
            let is_super = item.super_chat_amount_display.is_some();
            let display_text = if let Some(amt) = &item.super_chat_amount_display {
                if item.text.trim().is_empty() {
                    format!("[Super Chat {amt}]")
                } else {
                    format!("[Super Chat {amt}] {}", item.text)
                }
            } else {
                item.text.clone()
            };

            bus.publish(StreamEvent::ChatMessage {
                id: item.id,
                user_id: item.author_channel_id,
                user: item.author_name.clone(),
                color: Some(if is_super {
                    "#FACC15".into()
                } else {
                    "#FF4D6D".into()
                }),
                badges: item.badges,
                platform: ChatPlatform::YouTube,
                text: display_text,
                timestamp: Utc::now(),
            });

            if !first_page {
                if let Some(amt) = item.super_chat_amount_display {
                    let detail = if item.text.trim().is_empty() {
                        format!("{} (YouTube Super Chat)", amt)
                    } else {
                        format!("{} — {}", amt, item.text.trim())
                    };
                    bus.publish(StreamEvent::Alert {
                        kind: AlertKind::Donate,
                        user: item.author_name,
                        detail,
                        timestamp: Local::now().format("%H:%M:%S").to_string(),
                    });
                }
            }
        }
        first_page = false;

        let wait = Duration::from_millis(page.polling_interval_ms);
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = shutdown.changed() => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_youtube_video_ids_from_all_url_variants() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=12s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/abcDEF12345").as_deref(),
            Some("abcDEF12345")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/live/LiveId_9876?feature=share").as_deref(),
            Some("LiveId_9876")
        );
        assert_eq!(
            extract_youtube_video_id("dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        // Channel ID returns None so resolver searches active live broadcast for channel
        assert_eq!(extract_youtube_video_id("UC_x5XG1OV2P6uZZ5FSM9Ttw"), None);
    }

    #[test]
    fn parses_youtube_live_chat_and_super_chat_events() {
        let sample = r#"{
            "nextPageToken": "NEXT_TOKEN_42",
            "pollingIntervalMillis": 5000,
            "items": [
                {
                    "id": "LCC.msg1",
                    "snippet": {
                        "type": "textMessageEvent",
                        "displayMessage": "Hello from YouTube!",
                        "textMessageDetails": { "messageText": "Hello from YouTube!" }
                    },
                    "authorDetails": {
                        "channelId": "UC111",
                        "displayName": "YTModUser",
                        "isChatOwner": false,
                        "isChatModerator": true,
                        "isChatSponsor": true
                    }
                },
                {
                    "id": "LCC.sc2",
                    "snippet": {
                        "type": "superChatEvent",
                        "displayMessage": "€25.00 from BigFan: Keep grinding!",
                        "superChatDetails": {
                            "amountMicros": "25000000",
                            "currency": "EUR",
                            "amountDisplayString": "€25.00",
                            "userComment": "Keep grinding!"
                        }
                    },
                    "authorDetails": {
                        "channelId": "UC222",
                        "displayName": "BigFan",
                        "isChatOwner": false,
                        "isChatModerator": false,
                        "isChatSponsor": false
                    }
                }
            ]
        }"#;

        let page = parse_youtube_live_chat_response(sample).unwrap();
        assert_eq!(page.next_page_token.as_deref(), Some("NEXT_TOKEN_42"));
        assert_eq!(page.polling_interval_ms, 5000);
        assert_eq!(page.items.len(), 2);

        let m1 = &page.items[0];
        assert_eq!(m1.id, "yt-LCC.msg1");
        assert_eq!(m1.author_name, "YTModUser");
        assert_eq!(m1.text, "Hello from YouTube!");
        assert_eq!(m1.badges, vec![ChatBadge::Moderator, ChatBadge::Subscriber]);
        assert!(m1.super_chat_amount_display.is_none());

        let m2 = &page.items[1];
        assert_eq!(m2.id, "yt-LCC.sc2");
        assert_eq!(m2.author_name, "BigFan");
        assert_eq!(m2.text, "Keep grinding!");
        assert_eq!(m2.super_chat_amount_display.as_deref(), Some("€25.00"));
        assert_eq!(m2.super_chat_amount_units, Some(25.0));
        assert_eq!(m2.super_chat_currency.as_deref(), Some("EUR"));
    }
}
