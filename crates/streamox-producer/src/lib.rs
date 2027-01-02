// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! StreamOx v1.1 €0/Month Moderator Remote Producer & Offline Sync Plugin architecture:
//! - Role-based Moderator Access Manager (granular permissions, zero secret exposure)
//! - Cloudflare Quick Tunnel (`cloudflared tunnel --url ...`) auto-URL extractor
//! - Chat Command Mod Fallback (`!sox scene/cat/title/brb/hidemap/skiptts`)
//! - Pluggable `ProducerSyncPlugin` trait + `.soxpatch` local file & GitHub Gist sync

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use streamox_core::{AppConfig, EventBus, RemoteCommand};
use streamox_overlay::{SceneCollection, WidgetKind};
use tokio::io::{AsyncBufReadExt, BufReader};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Granular per-moderator capability flags.
/// SECURITY INVARIANT: Moderators NEVER receive `stream_key`, `oauth_token`, or `config.toml` secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeratorPermissions {
    /// Switch scenes, toggle BRB overlay, toggle Privacy Masks / Panic Blur.
    pub switch_scenes_and_safety: bool,
    /// Edit live Stream Title, Category & Tags.
    pub edit_stream_info: bool,
    /// Hide IRL Map, Mute Mic, Skip TTS, Save Clip.
    pub irl_and_media_controls: bool,
    /// Edit overlay text/goals/counters/timers, launch Polls, manage Giveaways, trigger Soundboard/Alerts.
    pub edit_overlays_and_engagement: bool,
    /// Start / Stop live broadcast (OFF by default for safety!).
    pub start_stop_stream: bool,
}

impl Default for ModeratorPermissions {
    fn default() -> Self {
        Self {
            switch_scenes_and_safety: true,
            edit_stream_info: true,
            irl_and_media_controls: true,
            edit_overlays_and_engagement: true,
            start_stop_stream: false,
        }
    }
}

/// One trusted moderator / co-producer entry persisted in `producer.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeratorAccess {
    pub id: String,
    pub name: String,
    pub token: String,
    pub enabled: bool,
    pub permissions: ModeratorPermissions,
}

impl Default for ModeratorAccess {
    fn default() -> Self {
        Self {
            id: "mod-1".into(),
            name: "ModAlex".into(),
            token: generate_mod_token("mod-1"),
            enabled: true,
            permissions: ModeratorPermissions::default(),
        }
    }
}

/// Generates a 16-character URL-safe uppercase alphanumeric revocable access token.
pub fn generate_mod_token(salt: &str) -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x7711_55AA)
        ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9);
    for b in salt.as_bytes() {
        seed = seed.rotate_left(7) ^ (*b as u64);
    }
    let mut out = String::with_capacity(16);
    for _ in 0..16 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let idx = ((seed >> 32) as usize) % CHARS.len();
        out.push(CHARS[idx] as char);
    }
    out
}

/// Persistent Remote Producer & Offline Sync configuration (`producer.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProducerConfig {
    pub enabled: bool,
    pub chat_commands_enabled: bool,
    pub gist_sync_enabled: bool,
    pub gist_id: String,
    pub gist_token: String,
    pub last_applied_patch_id: String,
    pub moderators: Vec<ModeratorAccess>,
}

impl Default for ProducerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            chat_commands_enabled: true,
            gist_sync_enabled: false,
            gist_id: String::new(),
            gist_token: String::new(),
            last_applied_patch_id: String::new(),
            moderators: Vec::new(),
        }
    }
}

impl ProducerConfig {
    pub fn load_or_default(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let s = toml::to_string_pretty(self)?;
        std::fs::write(path, s)?;
        Ok(())
    }

    pub fn add_moderator(&mut self, name: impl Into<String>) -> &ModeratorAccess {
        let n = name.into().trim().trim_start_matches('@').to_string();
        let clean = if n.is_empty() {
            format!("Mod{}", self.moderators.len() + 1)
        } else {
            n
        };
        let id = format!(
            "mod-{}-{}",
            self.moderators.len() + 1,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() % 10000)
                .unwrap_or(1)
        );
        let token = generate_mod_token(&format!("{id}:{clean}"));
        self.moderators.push(ModeratorAccess {
            id,
            name: clean,
            token,
            enabled: true,
            permissions: ModeratorPermissions::default(),
        });
        self.moderators.last().unwrap()
    }

    pub fn find_by_token(&self, token: &str) -> Option<&ModeratorAccess> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.moderators
            .iter()
            .find(|m| m.enabled && constant_time_eq(&m.token, trimmed))
    }

    /// Verifies that `token` belongs to an active moderator AND grants permission for `cmd`.
    pub fn authorize_command<'a>(
        &'a self,
        token: &str,
        cmd: &RemoteCommand,
    ) -> Result<&'a ModeratorAccess, &'static str> {
        if !self.enabled {
            return Err("Moderator Producer is disabled");
        }
        let m = self.find_by_token(token).ok_or("Invalid or revoked moderator token")?;
        if is_command_allowed(&m.permissions, cmd) {
            Ok(m)
        } else {
            Err("Moderator lacks permission for this action")
        }
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() || ab.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Checks whether a given `ModeratorPermissions` set permits executing `cmd`.
pub fn is_command_allowed(perms: &ModeratorPermissions, cmd: &RemoteCommand) -> bool {
    match cmd {
        RemoteCommand::SwitchScene { .. }
        | RemoteCommand::ToggleBrb
        | RemoteCommand::TogglePrivacyMasks
        | RemoteCommand::TogglePanicBlur
        | RemoteCommand::TriggerPanic
        | RemoteCommand::ResumePanic
        | RemoteCommand::IrlForceBrb { .. }
        | RemoteCommand::IrlToggleAutoSwitch
        | RemoteCommand::ToggleHateRaidShield
        | RemoteCommand::RunMacro { .. } => perms.switch_scenes_and_safety,

        RemoteCommand::SetCategory { .. } | RemoteCommand::SetStreamInfo { .. } => {
            perms.edit_stream_info
        }

        RemoteCommand::ToggleHideMap
        | RemoteCommand::SetHideMap { .. }
        | RemoteCommand::ToggleMute
        | RemoteCommand::SkipTts
        | RemoteCommand::SaveClip
        | RemoteCommand::TriggerInstantReplay { .. }
        | RemoteCommand::AddMarker
        | RemoteCommand::ToggleRecord => perms.irl_and_media_controls,

        RemoteCommand::CounterStep { .. }
        | RemoteCommand::TimerToggle
        | RemoteCommand::TimerReset
        | RemoteCommand::TimerAddSecs { .. }
        | RemoteCommand::UpdateTextWidget { .. }
        | RemoteCommand::UpdateGoalWidget { .. }
        | RemoteCommand::StartPoll { .. }
        | RemoteCommand::EndPoll
        | RemoteCommand::StartMiniGame { .. }
        | RemoteCommand::StopMiniGame
        | RemoteCommand::GiveawayAction { .. }
        | RemoteCommand::TriggerSound { .. }
        | RemoteCommand::TestAlert { .. }
        | RemoteCommand::PetAction { .. }
        | RemoteCommand::ClearDrawings
        | RemoteCommand::YouTubeAction { .. }
        | RemoteCommand::SendChat { .. }
        | RemoteCommand::Moderate { .. }
        | RemoteCommand::BotAddBannedWord { .. }
        | RemoteCommand::BotAddQuote { .. }
        | RemoteCommand::BotToggleCommand { .. }
        | RemoteCommand::BotToggleTimer { .. } => perms.edit_overlays_and_engagement,

        RemoteCommand::StartStream
        | RemoteCommand::StopStream
        | RemoteCommand::RemoteGoLive { .. }
        | RemoteCommand::RemoteStopLive => perms.start_stop_stream,

        // Owner-only mixer / sleep & phone telemetry streams
        RemoteCommand::IrlLocation { .. }
        | RemoteCommand::IrlGpsUpdate { .. }
        | RemoteCommand::HeartRateSample { .. }
        | RemoteCommand::ToggleSleepMode
        | RemoteCommand::SetStripGain { .. }
        | RemoteCommand::ToggleStripMute { .. }
        | RemoteCommand::ToggleStripVod { .. } => false,
    }
}

/// Human-readable audit description for a `RemoteCommand`.
pub fn describe_mod_command(cmd: &RemoteCommand) -> String {
    match cmd {
        RemoteCommand::SwitchScene { scene_id } => format!("switched scene ({scene_id})"),
        RemoteCommand::ToggleBrb => "toggled BRB overlay".into(),
        RemoteCommand::TogglePrivacyMasks => "toggled Privacy Masks".into(),
        RemoteCommand::TogglePanicBlur => "toggled Panic Blur".into(),
        RemoteCommand::TriggerPanic => "ACTIVATED GLOBAL PANIC SHIELD".into(),
        RemoteCommand::ResumePanic => "resumed stream from Panic Shield".into(),
        RemoteCommand::ToggleHateRaidShield => "toggled Anti-Hate-Raid Shield".into(),
        RemoteCommand::BotAddBannedWord { word } => format!("added banned word '{word}'"),
        RemoteCommand::BotAddQuote { .. } => "added new stream quote".into(),
        RemoteCommand::BotToggleCommand { trigger } => format!("toggled bot command '{trigger}'"),
        RemoteCommand::BotToggleTimer { name } => format!("toggled bot timer '{name}'"),
        RemoteCommand::YouTubeAction { action, .. } => format!("YouTube player -> {action}"),
        RemoteCommand::SetCategory { category } => format!("changed category to '{category}'"),
        RemoteCommand::SetStreamInfo { title, category, .. } => {
            let mut parts = Vec::new();
            if let Some(c) = category {
                if !c.trim().is_empty() {
                    parts.push(format!("category='{c}'"));
                }
            }
            if let Some(t) = title {
                if !t.trim().is_empty() {
                    parts.push(format!("title='{t}'"));
                }
            }
            format!("updated stream info ({})", parts.join(", "))
        }
        RemoteCommand::ToggleHideMap => "toggled IRL Map visibility".into(),
        RemoteCommand::SetHideMap { hidden } => {
            if *hidden { "hid IRL Map".into() } else { "showed IRL Map".into() }
        }
        RemoteCommand::ToggleMute => "toggled Microphone Mute".into(),
        RemoteCommand::SkipTts => "skipped active TTS".into(),
        RemoteCommand::SaveClip => "saved clip".into(),
        RemoteCommand::AddMarker => "added stream marker".into(),
        RemoteCommand::CounterStep { delta } => format!("adjusted counter ({delta:+})"),
        RemoteCommand::TimerToggle => "toggled countdown timer".into(),
        RemoteCommand::TimerReset => "reset countdown timer".into(),
        RemoteCommand::TimerAddSecs { secs } => format!("adjusted timer ({secs:+}s)"),
        RemoteCommand::UpdateTextWidget { text, .. } => format!("updated text widget -> '{text}'"),
        RemoteCommand::UpdateGoalWidget { current, .. } => format!("updated goal bar -> {current}"),
        RemoteCommand::StartPoll { question, .. } => format!("started poll '{question}'"),
        RemoteCommand::EndPoll => "ended live poll".into(),
        RemoteCommand::GiveawayAction { action } => format!("giveaway -> {action}"),
        RemoteCommand::TriggerSound { id_or_name } => format!("triggered sound '{id_or_name}'"),
        RemoteCommand::TestAlert { kind } => format!("triggered {} alert", kind.label()),
        RemoteCommand::StartStream => "started stream".into(),
        RemoteCommand::StopStream => "stopped stream".into(),
        _ => "executed studio action".into(),
    }
}

// ============================================================================
// 100% Free Chat Command Mod Control Fallback (`!sox ...`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoxChatCommand {
    Scene(String),
    Category(String),
    Title(String),
    Brb,
    HideMap,
    SkipTts,
}

/// Parses moderator chat fallback commands:
/// `!sox scene <name>`, `!sox cat <category>`, `!sox title <title>`, `!sox brb`, `!sox hidemap`, `!sox skiptts`.
pub fn parse_sox_chat_command(text: &str) -> Option<SoxChatCommand> {
    let trimmed = text.trim();
    let rest = trimmed
        .strip_prefix("!sox ")
        .or_else(|| trimmed.strip_prefix("!SOX "))
        .or_else(|| trimmed.strip_prefix("!Sox "))?
        .trim();
    if rest.is_empty() {
        return None;
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let sub = parts.next()?.to_lowercase();
    let arg = parts.next().unwrap_or("").trim();
    match sub.as_str() {
        "scene" if !arg.is_empty() => Some(SoxChatCommand::Scene(arg.to_string())),
        "cat" | "category" if !arg.is_empty() => Some(SoxChatCommand::Category(arg.to_string())),
        "title" if !arg.is_empty() => Some(SoxChatCommand::Title(arg.to_string())),
        "brb" => Some(SoxChatCommand::Brb),
        "hidemap" | "map" => Some(SoxChatCommand::HideMap),
        "skiptts" | "tts" => Some(SoxChatCommand::SkipTts),
        _ => None,
    }
}

// ============================================================================
// €0 Online Access: Built-In Cloudflare Quick Tunnel (`cloudflared`)
// ============================================================================

/// Returns `true` if `cloudflared` is available in PATH.
pub fn is_cloudflared_installed() -> bool {
    let mut cmd = std::process::Command::new("cloudflared");
    cmd.arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// Manages a running `cloudflared tunnel --url http://127.0.0.1:{port}` child process.
#[derive(Clone)]
pub struct CloudflareTunnelHandle {
    running: Arc<AtomicBool>,
    public_url: Arc<Mutex<Option<String>>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl CloudflareTunnelHandle {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            public_url: Arc::new(Mutex::new(None)),
            last_error: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn public_url(&self) -> Option<String> {
        self.public_url.lock().unwrap().clone()
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        *self.public_url.lock().unwrap() = None;
    }

    pub fn start(&self, local_port: u16, bus: EventBus) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.public_url.lock().unwrap() = None;
        *self.last_error.lock().unwrap() = None;

        let running = self.running.clone();
        let url_slot = self.public_url.clone();
        let err_slot = self.last_error.clone();

        tokio::spawn(async move {
            let target = format!("http://127.0.0.1:{local_port}");
            let mut cmd = tokio::process::Command::new("cloudflared");
            cmd.args(["tunnel", "--url", &target, "--no-autoupdate"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let Ok(mut child) = cmd.spawn() else {
                *err_slot.lock().unwrap() = Some(
                    "cloudflared not found in PATH — install with: winget install Cloudflare.cloudflared".into(),
                );
                running.store(false, Ordering::SeqCst);
                bus.log("Cloudflare Tunnel failed: cloudflared not found in PATH");
                return;
            };

            bus.log(format!("Starting Cloudflare Quick Tunnel -> {target}..."));
            if let Some(stderr) = child.stderr.take() {
                let url_s = url_slot.clone();
                let bus_s = bus.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if let Some(found) = extract_trycloudflare_url(&line) {
                            *url_s.lock().unwrap() = Some(found.clone());
                            bus_s.system(format!("Cloudflare Tunnel live: {found}"));
                            bus_s.log(format!("Cloudflare Tunnel URL: {found}"));
                        }
                    }
                });
            }

            while running.load(Ordering::SeqCst) {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
            running.store(false, Ordering::SeqCst);
            *url_slot.lock().unwrap() = None;
            bus.log("Cloudflare Quick Tunnel stopped.");
        });
    }
}

impl Default for CloudflareTunnelHandle {
    fn default() -> Self {
        Self::new()
    }
}

pub fn extract_trycloudflare_url(line: &str) -> Option<String> {
    let idx = line.find("https://")?;
    let candidate: String = line[idx..]
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '|' && *c != '"' && *c != '\'')
        .collect();
    if candidate.contains(".trycloudflare.com") {
        Some(candidate.trim_end_matches('/').to_string())
    } else {
        None
    }
}

// ============================================================================
// Offline-PC Scene & Setup Sync Plugin (`ProducerSyncPlugin` + `ModPatch`)
// ============================================================================

/// Serializable Moderator Draft Patch (`.soxpatch` or GitHub Gist JSON).
/// STRICTLY excludes `config.toml`, stream keys, OAuth tokens, and API secrets!
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModPatch {
    pub format_version: u32,
    pub patch_id: String,
    pub author_mod: String,
    pub created_at: String,
    pub summary: String,
    pub queued_title: Option<String>,
    pub queued_category: Option<String>,
    pub queued_tags: Option<String>,
    /// Optional serialized `SceneCollection` JSON prepared offline by a moderator.
    pub scenes_json: Option<String>,
    /// Optional `(widget_label_or_id, new_value)` counter adjustments.
    pub counter_updates: Vec<(String, i64)>,
}

impl Default for ModPatch {
    fn default() -> Self {
        let now = chrono::Utc::now();
        Self {
            format_version: 1,
            patch_id: format!("patch-{}", now.timestamp_millis()),
            author_mod: "Moderator".into(),
            created_at: now.to_rfc3339(),
            summary: "Scene & stream info update".into(),
            queued_title: None,
            queued_category: None,
            queued_tags: None,
            scenes_json: None,
            counter_updates: Vec::new(),
        }
    }
}

impl ModPatch {
    /// Safely applies this offline moderator patch to local `scenes` & stream metadata ONLY.
    /// NEVER modifies `stream_key`, `twitch_oauth_token`, `kick_stream_key`, `youtube_stream_key`, or any secrets!
    pub fn apply_safely(
        &self,
        scenes: &mut SceneCollection,
        cfg: &mut AppConfig,
    ) -> anyhow::Result<String> {
        let mut applied = Vec::new();
        if let Some(raw_scenes) = &self.scenes_json {
            if !raw_scenes.trim().is_empty() {
                let parsed: SceneCollection = serde_json::from_str(raw_scenes)?;
                *scenes = parsed;
                applied.push(format!("{} scenes", scenes.scenes.len()));
            }
        }
        if let Some(title) = &self.queued_title {
            if !title.trim().is_empty() {
                cfg.stream_title = title.trim().to_string();
                applied.push("title".into());
            }
        }
        if let Some(cat) = &self.queued_category {
            if !cat.trim().is_empty() {
                cfg.stream_category = cat.trim().to_string();
                applied.push(format!("category '{}'", cfg.stream_category));
            }
        }
        if let Some(tags) = &self.queued_tags {
            if !tags.trim().is_empty() {
                cfg.stream_tags = tags.trim().to_string();
                applied.push("tags".into());
            }
        }
        if !self.counter_updates.is_empty() {
            let mut hits = 0usize;
            for (target, val) in &self.counter_updates {
                for sc in &mut scenes.scenes {
                    for w in &mut sc.widgets {
                        if let WidgetKind::CounterWidget { label, value, .. } = &mut w.kind {
                            if w.id == *target || label.eq_ignore_ascii_case(target) {
                                *value = *val;
                                hits += 1;
                            }
                        }
                    }
                }
            }
            if hits > 0 {
                applied.push(format!("{hits} counter(s)"));
            }
        }
        let desc = if applied.is_empty() {
            "no changes".to_string()
        } else {
            applied.join(", ")
        };
        Ok(format!(
            "Applied ModPatch '{}' from @{}: {desc}",
            self.patch_id, self.author_mod
        ))
    }
}

/// Pluggable Offline-PC Producer Sync backend (future StreamOx Cloud Account plugs right into this trait!).
#[async_trait]
pub trait ProducerSyncPlugin: Send + Sync {
    fn name(&self) -> &'static str;
    async fn push_patch(&self, patch: &ModPatch) -> anyhow::Result<()>;
    async fn fetch_latest_patch(&self) -> anyhow::Result<Option<ModPatch>>;
}

/// Local `.soxpatch` file plugin (works 100% offline — share via Discord/Drive/USB).
pub struct LocalFilePatchPlugin {
    pub path: PathBuf,
}

#[async_trait]
impl ProducerSyncPlugin for LocalFilePatchPlugin {
    fn name(&self) -> &'static str {
        "Local .soxpatch File"
    }

    async fn push_patch(&self, patch: &ModPatch) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(patch)?;
        std::fs::write(&self.path, json)?;
        Ok(())
    }

    async fn fetch_latest_patch(&self) -> anyhow::Result<Option<ModPatch>> {
        if !self.path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(&self.path)?;
        let patch: ModPatch = serde_json::from_str(&raw)?;
        Ok(Some(patch))
    }
}

/// €0/month Free GitHub Gist Sync Plugin (`streamox_mod_patch.json` inside a private or unlisted Gist).
pub struct GithubGistSyncPlugin {
    pub gist_id: String,
    pub github_token: String,
}

const GIST_PATCH_FILENAME: &str = "streamox_mod_patch.json";

#[async_trait]
impl ProducerSyncPlugin for GithubGistSyncPlugin {
    fn name(&self) -> &'static str {
        "GitHub Gist Free Sync"
    }

    async fn push_patch(&self, patch: &ModPatch) -> anyhow::Result<()> {
        anyhow::ensure!(!self.gist_id.trim().is_empty(), "Gist ID is empty");
        anyhow::ensure!(!self.github_token.trim().is_empty(), "GitHub token is empty");
        let content = serde_json::to_string_pretty(patch)?;
        let body = serde_json::json!({
            "files": {
                GIST_PATCH_FILENAME: { "content": content }
            }
        });
        let http = reqwest::Client::builder()
            .user_agent("StreamOx-Producer/1.1")
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let url = format!("https://api.github.com/gists/{}", self.gist_id.trim());
        let resp = http
            .patch(url)
            .header("Authorization", format!("Bearer {}", self.github_token.trim()))
            .json(&body)
            .send()
            .await?;
        anyhow::ensure!(resp.status().is_success(), "GitHub Gist PATCH failed ({})", resp.status());
        Ok(())
    }

    async fn fetch_latest_patch(&self) -> anyhow::Result<Option<ModPatch>> {
        let gid = self.gist_id.trim();
        anyhow::ensure!(!gid.is_empty(), "Gist ID is empty");
        let http = reqwest::Client::builder()
            .user_agent("StreamOx-Producer/1.1")
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let mut req = http.get(format!("https://api.github.com/gists/{gid}"));
        if !self.github_token.trim().is_empty() {
            req = req.header("Authorization", format!("Bearer {}", self.github_token.trim()));
        }
        let resp = req.send().await?;
        anyhow::ensure!(resp.status().is_success(), "GitHub Gist GET failed ({})", resp.status());
        let val: serde_json::Value = resp.json().await?;
        let Some(content) = val
            .pointer(&format!("/files/{GIST_PATCH_FILENAME}/content"))
            .and_then(|v| v.as_str())
        else {
            return Ok(None);
        };
        let patch: ModPatch = serde_json::from_str(content)?;
        Ok(Some(patch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_permissions_enforced_and_start_stop_denied_by_default() {
        let mut cfg = ProducerConfig::default();
        let tok = cfg.add_moderator("@ModAlex").token.clone();
        assert_eq!(cfg.moderators[0].name, "ModAlex");

        // Allowed by default: Scene switch, Category change, Hide Map, Counter edit
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::SwitchScene { scene_id: "s1".into() })
            .is_ok());
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::SetCategory { category: "IRL".into() })
            .is_ok());
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::ToggleHideMap)
            .is_ok());

        // Start/Stop Stream is OFF by default for safety!
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::StartStream)
            .is_err());
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::StopStream)
            .is_err());

        // Invalid token rejected
        assert!(cfg
            .authorize_command("WRONG_TOKEN", &RemoteCommand::ToggleBrb)
            .is_err());

        // Revoking a specific permission rejects immediately
        cfg.moderators[0].permissions.edit_stream_info = false;
        assert!(cfg
            .authorize_command(&tok, &RemoteCommand::SetCategory { category: "VALORANT".into() })
            .is_err());
    }

    #[test]
    fn mod_patch_roundtrip_and_safe_apply_preserves_all_secrets() {
        let mut scenes = SceneCollection::default();
        scenes.add_scene("IRL Walk");
        let scenes_json = serde_json::to_string(&scenes).unwrap();

        let patch = ModPatch {
            patch_id: "patch-42".into(),
            author_mod: "ModSara".into(),
            summary: "Prepared IRL Walk scene & title".into(),
            queued_title: Some("Exploring Tokyo Live!".into()),
            queued_category: Some("Travel & Outdoors".into()),
            queued_tags: Some("IRL, Tokyo, Live".into()),
            scenes_json: Some(scenes_json),
            ..Default::default()
        };
        let raw = serde_json::to_string_pretty(&patch).unwrap();
        let decoded: ModPatch = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded, patch);

        // Local AppConfig with sensitive secrets must remain 100% untouched!
        let mut app_cfg = AppConfig {
            stream_key: "live_TOP_SECRET_TWITCH".into(),
            twitch_oauth_token: "oauth:SECRET_OAUTH".into(),
            kick_stream_key: "sk_SECRET_KICK".into(),
            youtube_stream_key: "yt-SECRET-KEY".into(),
            ..Default::default()
        };

        let mut target_scenes = SceneCollection::default();
        let msg = decoded.apply_safely(&mut target_scenes, &mut app_cfg).unwrap();
        assert!(msg.contains("@ModSara"));
        assert_eq!(target_scenes.scenes.len(), 1);
        assert_eq!(target_scenes.scenes[0].name, "IRL Walk");
        assert_eq!(app_cfg.stream_title, "Exploring Tokyo Live!");
        assert_eq!(app_cfg.stream_category, "Travel & Outdoors");

        // Verify ALL secrets remained untouched
        assert_eq!(app_cfg.stream_key, "live_TOP_SECRET_TWITCH");
        assert_eq!(app_cfg.twitch_oauth_token, "oauth:SECRET_OAUTH");
        assert_eq!(app_cfg.kick_stream_key, "sk_SECRET_KICK");
        assert_eq!(app_cfg.youtube_stream_key, "yt-SECRET-KEY");
    }

    #[test]
    fn parses_sox_mod_chat_commands_and_cloudflare_url() {
        assert_eq!(
            parse_sox_chat_command("!sox scene BRB Screen"),
            Some(SoxChatCommand::Scene("BRB Screen".into()))
        );
        assert_eq!(
            parse_sox_chat_command("!sox cat Just Chatting"),
            Some(SoxChatCommand::Category("Just Chatting".into()))
        );
        assert_eq!(
            parse_sox_chat_command("!sox title Late Night Coding"),
            Some(SoxChatCommand::Title("Late Night Coding".into()))
        );
        assert_eq!(parse_sox_chat_command("!sox brb"), Some(SoxChatCommand::Brb));
        assert_eq!(parse_sox_chat_command("!sox hidemap"), Some(SoxChatCommand::HideMap));
        assert_eq!(parse_sox_chat_command("!sox skiptts"), Some(SoxChatCommand::SkipTts));
        assert_eq!(parse_sox_chat_command("hello chat"), None);

        let log = "2026-12-30 INF |  https://cobalt-stream-ox.trycloudflare.com  |";
        assert_eq!(
            extract_trycloudflare_url(log).as_deref(),
            Some("https://cobalt-stream-ox.trycloudflare.com")
        );
    }
}
