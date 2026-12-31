// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native 7TV, BetterTTV (BTTV), and FrankerFaceZ (FFZ) emote fetcher, parser & tokenizer.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmoteProvider {
    SevenTv,
    Bttv,
    Ffz,
}

impl EmoteProvider {
    pub fn label(self) -> &'static str {
        match self {
            EmoteProvider::SevenTv => "7TV",
            EmoteProvider::Bttv => "BTTV",
            EmoteProvider::Ffz => "FFZ",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "7tv" | "seventv" | "seven_tv" => EmoteProvider::SevenTv,
            "bttv" | "betterttv" => EmoteProvider::Bttv,
            "ffz" | "frankerfacez" => EmoteProvider::Ffz,
            _ => EmoteProvider::SevenTv,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmoteProviderFlags {
    pub seven_tv: bool,
    pub bttv: bool,
    pub ffz: bool,
}

impl Default for EmoteProviderFlags {
    fn default() -> Self {
        Self {
            seven_tv: true,
            bttv: true,
            ffz: true,
        }
    }
}

impl EmoteProviderFlags {
    pub fn is_enabled(self, p: EmoteProvider) -> bool {
        match p {
            EmoteProvider::SevenTv => self.seven_tv,
            EmoteProvider::Bttv => self.bttv,
            EmoteProvider::Ffz => self.ffz,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmoteDef {
    pub code: String,
    pub url: String,
    pub provider: EmoteProvider,
    pub animated: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EmoteCatalog {
    by_code: HashMap<String, EmoteDef>,
}

impl EmoteCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, def: EmoteDef) {
        if !def.code.is_empty() && !def.url.is_empty() {
            self.by_code.insert(def.code.clone(), def);
        }
    }

    pub fn merge(&mut self, other: EmoteCatalog) {
        for (k, v) in other.by_code {
            self.by_code.insert(k, v);
        }
    }

    pub fn get(&self, code: &str) -> Option<&EmoteDef> {
        self.by_code.get(code)
    }

    pub fn len(&self) -> usize {
        self.by_code.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_code.is_empty()
    }
}

/// Tokenized chat message span: either plain text or a resolved third-party emote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmoteSpan {
    Text(String),
    Emote(EmoteDef),
}

/// Splits `text` into coalesced plain-text and emote spans, honoring per-provider toggles.
pub fn tokenize_message(
    text: &str,
    catalog: &EmoteCatalog,
    flags: EmoteProviderFlags,
) -> Vec<EmoteSpan> {
    if text.is_empty() {
        return Vec::new();
    }
    if catalog.is_empty() || (!flags.seven_tv && !flags.bttv && !flags.ffz) {
        return vec![EmoteSpan::Text(text.to_string())];
    }

    let mut out: Vec<EmoteSpan> = Vec::new();
    let mut text_buf = String::new();

    // Preserve exact whitespace runs between tokens
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            text_buf.push_str(&text[start..i]);
            continue;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let word = &text[start..i];
        if let Some(def) = catalog.get(word) {
            if flags.is_enabled(def.provider) {
                if !text_buf.is_empty() {
                    out.push(EmoteSpan::Text(std::mem::take(&mut text_buf)));
                }
                out.push(EmoteSpan::Emote(def.clone()));
                continue;
            }
        }
        text_buf.push_str(word);
    }

    if !text_buf.is_empty() {
        out.push(EmoteSpan::Text(text_buf));
    }
    out
}

/// Parses 7TV v3 emote set JSON (`{"emotes": [{"id": "...", "name": "...", "data": {"animated": bool}}]}`).
pub fn parse_seventv_set_json(raw: &str) -> Vec<EmoteDef> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let arr = val
        .get("emotes")
        .and_then(|v| v.as_array())
        .or_else(|| val.get("emote_set").and_then(|s| s.get("emotes")).and_then(|v| v.as_array()));
    let Some(arr) = arr else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let code = item.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        if code.is_empty() || id.is_empty() {
            continue;
        }
        let animated = item
            .get("data")
            .and_then(|d| d.get("animated"))
            .and_then(|a| a.as_bool())
            .unwrap_or(false);
        // 7TV serves crisp 2x WebP (static or animated) consistently across all emotes.
        let url = format!("https://cdn.7tv.app/emote/{id}/2x.webp");
        out.push(EmoteDef {
            code: code.to_string(),
            url,
            provider: EmoteProvider::SevenTv,
            animated,
        });
    }
    out
}

/// Parses BetterTTV v3 global array or channel object (`channelEmotes` + `sharedEmotes`).
pub fn parse_bttv_json(raw: &str) -> Vec<EmoteDef> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let mut items: Vec<&serde_json::Value> = Vec::new();
    if let Some(arr) = val.as_array() {
        items.extend(arr.iter());
    } else {
        if let Some(arr) = val.get("channelEmotes").and_then(|v| v.as_array()) {
            items.extend(arr.iter());
        }
        if let Some(arr) = val.get("sharedEmotes").and_then(|v| v.as_array()) {
            items.extend(arr.iter());
        }
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("").trim();
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        if code.is_empty() || id.is_empty() {
            continue;
        }
        let img_type = item.get("imageType").and_then(|v| v.as_str()).unwrap_or("png");
        let animated = img_type.eq_ignore_ascii_case("gif")
            || item.get("animated").and_then(|v| v.as_bool()).unwrap_or(false);
        let url = format!("https://cdn.betterttv.net/emote/{id}/2x");
        out.push(EmoteDef {
            code: code.to_string(),
            url,
            provider: EmoteProvider::Bttv,
            animated,
        });
    }
    out
}

/// Parses FrankerFaceZ v1 global or room JSON (`{"sets": {"...": {"emoticons": [...]}}}`).
pub fn parse_ffz_sets_json(raw: &str) -> Vec<EmoteDef> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(sets) = val.get("sets").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (_set_id, set_obj) in sets {
        let Some(emos) = set_obj.get("emoticons").and_then(|v| v.as_array()) else {
            continue;
        };
        for emo in emos {
            let code = emo.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if code.is_empty() {
                continue;
            }
            let urls = emo.get("urls").and_then(|v| v.as_object());
            let raw_url = urls.and_then(|u| {
                u.get("2")
                    .or_else(|| u.get("4"))
                    .or_else(|| u.get("1"))
                    .and_then(|v| v.as_str())
            });
            let Some(raw_url) = raw_url else {
                continue;
            };
            let url = if raw_url.starts_with("//") {
                format!("https:{raw_url}")
            } else {
                raw_url.to_string()
            };
            out.push(EmoteDef {
                code: code.to_string(),
                url,
                provider: EmoteProvider::Ffz,
                animated: false,
            });
        }
    }
    out
}

/// Fetches global + channel emotes concurrently from 7TV, BTTV, and FFZ public APIs.
pub async fn fetch_emotes(
    twitch_channel: Option<&str>,
    kick_slug: Option<&str>,
    flags: EmoteProviderFlags,
) -> (EmoteCatalog, Vec<String>) {
    let mut catalog = EmoteCatalog::new();
    let mut logs = Vec::new();
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("StreamOx/0.7")
        .build()
    else {
        return (catalog, logs);
    };

    let mut twitch_uid: Option<String> = None;

    // 1. FFZ Global + Room (FFZ room API accepts Twitch channel login directly AND gives twitch_id!)
    if flags.ffz {
        if let Ok(resp) = client.get("https://api.frankerfacez.com/v1/set/global").send().await {
            if let Ok(txt) = resp.text().await {
                let list = parse_ffz_sets_json(&txt);
                let n = list.len();
                for e in list {
                    catalog.insert(e);
                }
                if n > 0 {
                    logs.push(format!("Emotes: loaded {n} FFZ global emotes"));
                }
            }
        }
        if let Some(ch) = twitch_channel.map(str::trim).filter(|s| !s.is_empty()) {
            let clean = ch.trim_start_matches('#').to_lowercase();
            let url = format!("https://api.frankerfacez.com/v1/room/{clean}");
            if let Ok(resp) = client.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(txt) = resp.text().await {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                            if let Some(tid) = v
                                .get("room")
                                .and_then(|r| r.get("twitch_id"))
                                .and_then(|i| i.as_u64())
                            {
                                twitch_uid = Some(tid.to_string());
                            }
                        }
                        let list = parse_ffz_sets_json(&txt);
                        let n = list.len();
                        for e in list {
                            catalog.insert(e);
                        }
                        if n > 0 {
                            logs.push(format!("Emotes: loaded {n} FFZ channel emotes for #{clean}"));
                        }
                    }
                }
            }
        }
    } else if let Some(ch) = twitch_channel.map(str::trim).filter(|s| !s.is_empty()) {
        // Still try to resolve twitch_id cheaply if 7TV/BTTV channel emotes are enabled
        let clean = ch.trim_start_matches('#').to_lowercase();
        if let Ok(resp) = client
            .get(format!("https://api.frankerfacez.com/v1/room/{clean}"))
            .send()
            .await
        {
            if let Ok(v) = resp.json::<serde_json::Value>().await {
                if let Some(tid) = v.get("room").and_then(|r| r.get("twitch_id")).and_then(|i| i.as_u64()) {
                    twitch_uid = Some(tid.to_string());
                }
            }
        }
    }

    // 2. BetterTTV Global + Channel
    if flags.bttv {
        if let Ok(resp) = client
            .get("https://api.betterttv.net/3/cached/emotes/global")
            .send()
            .await
        {
            if let Ok(txt) = resp.text().await {
                let list = parse_bttv_json(&txt);
                let n = list.len();
                for e in list {
                    catalog.insert(e);
                }
                if n > 0 {
                    logs.push(format!("Emotes: loaded {n} BTTV global emotes"));
                }
            }
        }
        if let Some(uid) = twitch_uid.as_deref() {
            if let Ok(resp) = client
                .get(format!("https://api.betterttv.net/3/cached/users/twitch/{uid}"))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(txt) = resp.text().await {
                        let list = parse_bttv_json(&txt);
                        let n = list.len();
                        for e in list {
                            catalog.insert(e);
                        }
                        if n > 0 {
                            logs.push(format!("Emotes: loaded {n} BTTV channel emotes"));
                        }
                    }
                }
            }
        }
    }

    // 3. 7TV Global + Twitch/Kick Channel
    if flags.seven_tv {
        if let Ok(resp) = client.get("https://7tv.io/v3/emote-sets/global").send().await {
            if let Ok(txt) = resp.text().await {
                let list = parse_seventv_set_json(&txt);
                let n = list.len();
                for e in list {
                    catalog.insert(e);
                }
                if n > 0 {
                    logs.push(format!("Emotes: loaded {n} 7TV global emotes"));
                }
            }
        }
        if let Some(uid) = twitch_uid.as_deref() {
            if let Ok(resp) = client
                .get(format!("https://7tv.io/v3/users/twitch/{uid}"))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(txt) = resp.text().await {
                        let list = parse_seventv_set_json(&txt);
                        let n = list.len();
                        for e in list {
                            catalog.insert(e);
                        }
                        if n > 0 {
                            logs.push(format!("Emotes: loaded {n} 7TV Twitch channel emotes"));
                        }
                    }
                }
            }
        }
        if let Some(slug) = kick_slug.map(str::trim).filter(|s| !s.is_empty()) {
            let clean = slug.trim_start_matches('@').to_lowercase();
            if let Ok(resp) = client
                .get(format!("https://7tv.io/v3/users/kick/{clean}"))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(txt) = resp.text().await {
                        let list = parse_seventv_set_json(&txt);
                        let n = list.len();
                        for e in list {
                            catalog.insert(e);
                        }
                        if n > 0 {
                            logs.push(format!("Emotes: loaded {n} 7TV Kick channel emotes for {clean}"));
                        }
                    }
                }
            }
        }
    }

    (catalog, logs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_seventv_bttv_and_ffz_payloads() {
        let stv = r#"{"emotes":[{"id":"60ae958e","name":"KEKW","data":{"animated":false}},{"id":"60b1234","name":"catJAM","data":{"animated":true}}]}"#;
        let stv_list = parse_seventv_set_json(stv);
        assert_eq!(stv_list.len(), 2);
        assert_eq!(stv_list[0].code, "KEKW");
        assert_eq!(stv_list[0].provider, EmoteProvider::SevenTv);
        assert!(stv_list[1].animated);

        let bttv = r#"{"channelEmotes":[{"id":"5e0","code":"PogU","imageType":"png"}],"sharedEmotes":[{"id":"5e1","code":"pepeJAM","imageType":"gif"}]}"#;
        let bttv_list = parse_bttv_json(bttv);
        assert_eq!(bttv_list.len(), 2);
        assert_eq!(bttv_list[0].code, "PogU");
        assert_eq!(bttv_list[1].provider, EmoteProvider::Bttv);
        assert!(bttv_list[1].animated);

        let ffz = r#"{"sets":{"3":{"emoticons":[{"name":"OMEGALUL","urls":{"1":"//cdn.frankerfacez.com/1","2":"//cdn.frankerfacez.com/2"}}]}}}"#;
        let ffz_list = parse_ffz_sets_json(ffz);
        assert_eq!(ffz_list.len(), 1);
        assert_eq!(ffz_list[0].code, "OMEGALUL");
        assert_eq!(ffz_list[0].url, "https://cdn.frankerfacez.com/2");
        assert_eq!(ffz_list[0].provider, EmoteProvider::Ffz);
    }

    #[test]
    fn tokenizes_emotes_and_respects_provider_flags() {
        let mut cat = EmoteCatalog::new();
        cat.insert(EmoteDef {
            code: "KEKW".into(),
            url: "https://cdn.7tv.app/emote/1/2x.webp".into(),
            provider: EmoteProvider::SevenTv,
            animated: false,
        });
        cat.insert(EmoteDef {
            code: "PogU".into(),
            url: "https://cdn.betterttv.net/emote/2/2x".into(),
            provider: EmoteProvider::Bttv,
            animated: false,
        });
        cat.insert(EmoteDef {
            code: "OMEGALUL".into(),
            url: "https://cdn.frankerfacez.com/3".into(),
            provider: EmoteProvider::Ffz,
            animated: false,
        });

        let spans = tokenize_message("nice clutch PogU KEKW OMEGALUL !", &cat, EmoteProviderFlags::default());
        assert_eq!(spans.len(), 7);
        assert_eq!(spans[0], EmoteSpan::Text("nice clutch ".into()));
        assert!(matches!(&spans[1], EmoteSpan::Emote(e) if e.code == "PogU"));
        assert_eq!(spans[2], EmoteSpan::Text(" ".into()));
        assert!(matches!(&spans[3], EmoteSpan::Emote(e) if e.code == "KEKW"));
        assert_eq!(spans[4], EmoteSpan::Text(" ".into()));
        assert!(matches!(&spans[5], EmoteSpan::Emote(e) if e.code == "OMEGALUL"));
        assert_eq!(spans[6], EmoteSpan::Text(" !".into()));

        // Disable BTTV -> PogU stays plain text while 7TV & FFZ still resolve
        let no_bttv = EmoteProviderFlags { seven_tv: true, bttv: false, ffz: true };
        let spans2 = tokenize_message("PogU KEKW", &cat, no_bttv);
        assert_eq!(spans2.len(), 2);
        assert_eq!(spans2[0], EmoteSpan::Text("PogU ".into()));
        assert!(matches!(&spans2[1], EmoteSpan::Emote(e) if e.code == "KEKW"));
    }
}
