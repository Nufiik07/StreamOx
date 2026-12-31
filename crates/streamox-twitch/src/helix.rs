//! Minimal Twitch Helix API helpers for channel info updates and chat moderation.

use serde::Deserialize;
use streamox_core::ModAction;

#[derive(Debug, Clone)]
pub struct ChannelUpdateRequest {
    pub client_id: String,
    pub oauth_token: String,
    pub channel_login: String,
    pub title: String,
    pub category_name: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ModerationRequest {
    pub client_id: String,
    pub oauth_token: String,
    pub channel_login: String,
    pub moderator_login: String,
    pub action: ModAction,
}

#[derive(Deserialize)]
struct UsersResponse {
    data: Vec<UserEntry>,
}

#[derive(Deserialize)]
struct UserEntry {
    id: String,
}

#[derive(Deserialize)]
struct GamesResponse {
    data: Vec<GameEntry>,
}

#[derive(Deserialize)]
struct GameEntry {
    id: String,
}

/// Strips optional `oauth:` prefix from an OAuth token for Helix `Authorization: Bearer`.
pub fn strip_oauth_prefix(token: &str) -> &str {
    let trimmed = token.trim();
    trimmed.strip_prefix("oauth:").unwrap_or(trimmed)
}

/// Parses a comma-separated tag list into up to 10 Twitch-valid tags.
pub fn parse_tags(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| {
            s.trim()
                .chars()
                .filter(|c| c.is_alphanumeric())
                .take(25)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .take(10)
        .collect()
}

async fn resolve_user_id(
    http: &reqwest::Client,
    client_id: &str,
    auth: &str,
    login: &str,
) -> anyhow::Result<String> {
    let clean = login.trim().trim_start_matches('#').to_lowercase();
    anyhow::ensure!(!clean.is_empty(), "empty Twitch login");
    let resp = http
        .get("https://api.twitch.tv/helix/users")
        .query(&[("login", clean.as_str())])
        .header("Client-Id", client_id)
        .header("Authorization", auth)
        .send()
        .await?;
    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Helix /users failed ({code}): {body}");
    }
    let users: UsersResponse = resp.json().await?;
    users
        .data
        .into_iter()
        .next()
        .map(|u| u.id)
        .ok_or_else(|| anyhow::anyhow!("Twitch user '{clean}' not found"))
}

/// Calls Twitch Helix API to resolve broadcaster_id (and optional game_id) and PATCH `/helix/channels`.
pub async fn update_channel_info(req: ChannelUpdateRequest) -> anyhow::Result<String> {
    let token = strip_oauth_prefix(&req.oauth_token);
    let client_id = req.client_id.trim();
    let login = req.channel_login.trim().trim_start_matches('#').to_lowercase();
    anyhow::ensure!(!client_id.is_empty(), "Twitch Client ID is missing");
    anyhow::ensure!(!token.is_empty(), "Twitch OAuth token is missing");
    anyhow::ensure!(!login.is_empty(), "Twitch channel name is missing");

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let auth = format!("Bearer {token}");

    let broadcaster_id = resolve_user_id(&http, client_id, &auth, &login).await?;

    let mut game_id: Option<String> = None;
    let cat = req.category_name.trim();
    if !cat.is_empty() {
        let game_resp = http
            .get("https://api.twitch.tv/helix/games")
            .query(&[("name", cat)])
            .header("Client-Id", client_id)
            .header("Authorization", &auth)
            .send()
            .await?;
        if game_resp.status().is_success() {
            if let Ok(games) = game_resp.json::<GamesResponse>().await {
                game_id = games.data.into_iter().next().map(|g| g.id);
            }
        }
    }

    let mut payload = serde_json::Map::new();
    if !req.title.trim().is_empty() {
        payload.insert("title".into(), serde_json::Value::String(req.title.trim().to_string()));
    }
    if let Some(gid) = &game_id {
        payload.insert("game_id".into(), serde_json::Value::String(gid.clone()));
    }
    if !req.tags.is_empty() {
        payload.insert(
            "tags".into(),
            serde_json::Value::Array(req.tags.into_iter().map(serde_json::Value::String).collect()),
        );
    }

    let patch_resp = http
        .patch("https://api.twitch.tv/helix/channels")
        .query(&[("broadcaster_id", broadcaster_id.as_str())])
        .header("Client-Id", client_id)
        .header("Authorization", &auth)
        .json(&serde_json::Value::Object(payload))
        .send()
        .await?;

    if !patch_resp.status().is_success() {
        let code = patch_resp.status();
        let body = patch_resp.text().await.unwrap_or_default();
        anyhow::bail!("Helix PATCH /channels failed ({code}): {body}");
    }

    if !cat.is_empty() && game_id.is_none() {
        Ok(format!(
            "Updated Twitch channel #{login} (category '{cat}' not matched on Twitch)"
        ))
    } else {
        Ok(format!("Updated Twitch channel #{login} via Helix API"))
    }
}

/// Executes 1-click Delete / Timeout / Ban via Twitch Helix Moderation endpoints.
pub async fn moderate_chat(req: ModerationRequest) -> anyhow::Result<String> {
    let token = strip_oauth_prefix(&req.oauth_token);
    let client_id = req.client_id.trim();
    anyhow::ensure!(!client_id.is_empty(), "Twitch Client ID is required for Helix moderation");
    anyhow::ensure!(!token.is_empty(), "Twitch OAuth token is required for Helix moderation");

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let auth = format!("Bearer {token}");

    let broadcaster_id = resolve_user_id(&http, client_id, &auth, &req.channel_login).await?;
    let mod_login = if req.moderator_login.trim().is_empty() {
        req.channel_login.as_str()
    } else {
        req.moderator_login.as_str()
    };
    let moderator_id = if mod_login.eq_ignore_ascii_case(req.channel_login.trim().trim_start_matches('#')) {
        broadcaster_id.clone()
    } else {
        resolve_user_id(&http, client_id, &auth, mod_login).await?
    };

    match req.action {
        ModAction::Delete { msg_id, username } => {
            anyhow::ensure!(!msg_id.is_empty() && !msg_id.starts_with("local-"), "No Twitch message ID available");
            let resp = http
                .delete("https://api.twitch.tv/helix/moderation/chat")
                .query(&[
                    ("broadcaster_id", broadcaster_id.as_str()),
                    ("moderator_id", moderator_id.as_str()),
                    ("message_id", msg_id.as_str()),
                ])
                .header("Client-Id", client_id)
                .header("Authorization", &auth)
                .send()
                .await?;
            if !resp.status().is_success() {
                let code = resp.status();
                let body = resp.text().await.unwrap_or_default();
                anyhow::bail!("Helix DELETE /moderation/chat failed ({code}): {body}");
            }
            Ok(format!("Deleted message from {username}"))
        }
        ModAction::Timeout { user_id, username, duration_secs } => {
            let uid = if user_id.trim().is_empty() {
                resolve_user_id(&http, client_id, &auth, &username).await?
            } else {
                user_id
            };
            let body = serde_json::json!({
                "data": {
                    "user_id": uid,
                    "duration": duration_secs,
                    "reason": "Timed out via StreamOx"
                }
            });
            let resp = http
                .post("https://api.twitch.tv/helix/moderation/bans")
                .query(&[
                    ("broadcaster_id", broadcaster_id.as_str()),
                    ("moderator_id", moderator_id.as_str()),
                ])
                .header("Client-Id", client_id)
                .header("Authorization", &auth)
                .json(&body)
                .send()
                .await?;
            if !resp.status().is_success() {
                let code = resp.status();
                let text = resp.text().await.unwrap_or_default();
                anyhow::bail!("Helix timeout failed ({code}): {text}");
            }
            Ok(format!("Timed out {username} for {duration_secs}s"))
        }
        ModAction::Ban { user_id, username } => {
            let uid = if user_id.trim().is_empty() {
                resolve_user_id(&http, client_id, &auth, &username).await?
            } else {
                user_id
            };
            let body = serde_json::json!({
                "data": {
                    "user_id": uid,
                    "reason": "Banned via StreamOx"
                }
            });
            let resp = http
                .post("https://api.twitch.tv/helix/moderation/bans")
                .query(&[
                    ("broadcaster_id", broadcaster_id.as_str()),
                    ("moderator_id", moderator_id.as_str()),
                ])
                .header("Client-Id", client_id)
                .header("Authorization", &auth)
                .json(&body)
                .send()
                .await?;
            if !resp.status().is_success() {
                let code = resp.status();
                let text = resp.text().await.unwrap_or_default();
                anyhow::bail!("Helix ban failed ({code}): {text}");
            }
            Ok(format!("Banned {username}"))
        }
    }
}

#[derive(Deserialize)]
struct SearchCategoriesResponse {
    data: Vec<SearchCategoryEntry>,
}

#[derive(Deserialize)]
struct SearchCategoryEntry {
    name: String,
}

/// Searches Twitch categories/games live via `GET /helix/search/categories`.
pub async fn search_categories(
    client_id: &str,
    oauth_token: &str,
    query: &str,
) -> anyhow::Result<Vec<String>> {
    let token = strip_oauth_prefix(oauth_token);
    let cid = client_id.trim();
    let q = query.trim();
    anyhow::ensure!(!cid.is_empty() && !token.is_empty(), "Helix credentials missing");
    anyhow::ensure!(!q.is_empty(), "empty category search query");

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()?;
    let auth = format!("Bearer {token}");
    let resp = http
        .get("https://api.twitch.tv/helix/search/categories")
        .query(&[("query", q), ("first", "15")])
        .header("Client-Id", cid)
        .header("Authorization", &auth)
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Helix /search/categories failed ({})", resp.status());
    }
    let body: SearchCategoriesResponse = resp.json().await?;
    Ok(body.data.into_iter().map(|c| c.name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_prefix_stripped() {
        assert_eq!(strip_oauth_prefix("oauth:abc123"), "abc123");
        assert_eq!(strip_oauth_prefix("  abc123 "), "abc123");
    }

    #[test]
    fn tags_parsed_and_capped() {
        let tags = parse_tags("English, Just Chatting, Rust-Lang, #Gaming");
        assert_eq!(tags, vec!["English", "JustChatting", "RustLang", "Gaming"]);
    }
}
