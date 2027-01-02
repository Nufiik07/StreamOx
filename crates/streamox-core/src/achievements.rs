// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Lightweight, event-driven native StreamOx Achievements engine.
//!
//! Zero polling loops or background threads: every unlock check runs in O(1)
//! (tiny 16-item `BTreeMap`) strictly when the corresponding user action fires.
//! Persisted as compact JSON in `achievements.json` inside the active app data dir.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::config::write_string_resilient;

/// Grouping categories displayed as filter tabs in the Achievements modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementCategory {
    Broadcast,
    SetupAudio,
    StylePacks,
    PowerUser,
}

impl AchievementCategory {
    pub const ALL: [Self; 4] = [
        Self::Broadcast,
        Self::SetupAudio,
        Self::StylePacks,
        Self::PowerUser,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Broadcast => "ach_cat_broadcast",
            Self::SetupAudio => "ach_cat_setup_audio",
            Self::StylePacks => "ach_cat_style_packs",
            Self::PowerUser => "ach_cat_power_user",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::Broadcast => "Broadcast",
            Self::SetupAudio => "Setup & Audio",
            Self::StylePacks => "Style & Packs",
            Self::PowerUser => "Power User",
        }
    }
}

/// All 16 built-in StreamOx achievements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementId {
    // Broadcast
    FirstRecording,
    FirstStream,
    Marathon1h,
    StudioDirector,
    // Setup & Audio
    SceneArchitect,
    PerAppAudio,
    SelfTestPass,
    Featherweight,
    // Style & Packs
    PackInstaller,
    PlatformChameleon,
    ThemeCrafter,
    Polyglot,
    // Community & Power User
    ChatConnected,
    McpPilot,
    HotkeyNinja,
    AllUnlocked,
}

impl AchievementId {
    pub const ALL: [Self; 16] = [
        Self::FirstRecording,
        Self::FirstStream,
        Self::Marathon1h,
        Self::StudioDirector,
        Self::SceneArchitect,
        Self::PerAppAudio,
        Self::SelfTestPass,
        Self::Featherweight,
        Self::PackInstaller,
        Self::PlatformChameleon,
        Self::ThemeCrafter,
        Self::Polyglot,
        Self::ChatConnected,
        Self::McpPilot,
        Self::HotkeyNinja,
        Self::AllUnlocked,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FirstRecording => "first_recording",
            Self::FirstStream => "first_stream",
            Self::Marathon1h => "marathon_1h",
            Self::StudioDirector => "studio_director",
            Self::SceneArchitect => "scene_architect",
            Self::PerAppAudio => "per_app_audio",
            Self::SelfTestPass => "self_test_pass",
            Self::Featherweight => "featherweight",
            Self::PackInstaller => "pack_installer",
            Self::PlatformChameleon => "platform_chameleon",
            Self::ThemeCrafter => "theme_crafter",
            Self::Polyglot => "polyglot",
            Self::ChatConnected => "chat_connected",
            Self::McpPilot => "mcp_pilot",
            Self::HotkeyNinja => "hotkey_ninja",
            Self::AllUnlocked => "all_unlocked",
        }
    }

    pub fn category(self) -> AchievementCategory {
        match self {
            Self::FirstRecording | Self::FirstStream | Self::Marathon1h | Self::StudioDirector => {
                AchievementCategory::Broadcast
            }
            Self::SceneArchitect | Self::PerAppAudio | Self::SelfTestPass | Self::Featherweight => {
                AchievementCategory::SetupAudio
            }
            Self::PackInstaller
            | Self::PlatformChameleon
            | Self::ThemeCrafter
            | Self::Polyglot => AchievementCategory::StylePacks,
            Self::ChatConnected | Self::McpPilot | Self::HotkeyNinja | Self::AllUnlocked => {
                AchievementCategory::PowerUser
            }
        }
    }

    pub fn title_i18n_key(self) -> &'static str {
        match self {
            Self::FirstRecording => "ach_first_recording_title",
            Self::FirstStream => "ach_first_stream_title",
            Self::Marathon1h => "ach_marathon_1h_title",
            Self::StudioDirector => "ach_studio_director_title",
            Self::SceneArchitect => "ach_scene_architect_title",
            Self::PerAppAudio => "ach_per_app_audio_title",
            Self::SelfTestPass => "ach_self_test_pass_title",
            Self::Featherweight => "ach_featherweight_title",
            Self::PackInstaller => "ach_pack_installer_title",
            Self::PlatformChameleon => "ach_platform_chameleon_title",
            Self::ThemeCrafter => "ach_theme_crafter_title",
            Self::Polyglot => "ach_polyglot_title",
            Self::ChatConnected => "ach_chat_connected_title",
            Self::McpPilot => "ach_mcp_pilot_title",
            Self::HotkeyNinja => "ach_hotkey_ninja_title",
            Self::AllUnlocked => "ach_all_unlocked_title",
        }
    }

    pub fn desc_i18n_key(self) -> &'static str {
        match self {
            Self::FirstRecording => "ach_first_recording_desc",
            Self::FirstStream => "ach_first_stream_desc",
            Self::Marathon1h => "ach_marathon_1h_desc",
            Self::StudioDirector => "ach_studio_director_desc",
            Self::SceneArchitect => "ach_scene_architect_desc",
            Self::PerAppAudio => "ach_per_app_audio_desc",
            Self::SelfTestPass => "ach_self_test_pass_desc",
            Self::Featherweight => "ach_featherweight_desc",
            Self::PackInstaller => "ach_pack_installer_desc",
            Self::PlatformChameleon => "ach_platform_chameleon_desc",
            Self::ThemeCrafter => "ach_theme_crafter_desc",
            Self::Polyglot => "ach_polyglot_desc",
            Self::ChatConnected => "ach_chat_connected_desc",
            Self::McpPilot => "ach_mcp_pilot_desc",
            Self::HotkeyNinja => "ach_hotkey_ninja_desc",
            Self::AllUnlocked => "ach_all_unlocked_desc",
        }
    }

    pub fn default_title(self) -> &'static str {
        match self {
            Self::FirstRecording => "First Take",
            Self::FirstStream => "Going Live!",
            Self::Marathon1h => "Hour of Power",
            Self::StudioDirector => "Studio Director",
            Self::SceneArchitect => "Scene Architect",
            Self::PerAppAudio => "Audio Surgeon",
            Self::SelfTestPass => "Ready for Takeoff",
            Self::Featherweight => "Featherweight Studio",
            Self::PackInstaller => "Instant Makeover",
            Self::PlatformChameleon => "Platform Chameleon",
            Self::ThemeCrafter => "Theme Crafter",
            Self::Polyglot => "Polyglot",
            Self::ChatConnected => "Live Crowd",
            Self::McpPilot => "AI Co-Pilot",
            Self::HotkeyNinja => "Hotkey Ninja",
            Self::AllUnlocked => "StreamOx Legend",
        }
    }

    pub fn default_description(self) -> &'static str {
        match self {
            Self::FirstRecording => "Save your first local recording",
            Self::FirstStream => "Start your first livestream",
            Self::Marathon1h => "Stream or record for 60 minutes total",
            Self::StudioDirector => "Use Studio Mode to transition between Preview and Program",
            Self::SceneArchitect => "Create 3 or more scenes",
            Self::PerAppAudio => "Add a Per-Application Audio Capture or Game Capture with Audio",
            Self::SelfTestPass => "Pass Tools -> System Self-Test",
            Self::Featherweight => "Run StreamOx under 120 MB RAM",
            Self::PackInstaller => "Install your first Free Overlay Pack",
            Self::PlatformChameleon => "Try KickOx, TwitchOx, or YouTubeOx theme",
            Self::ThemeCrafter => "Save or export a custom .soxtheme",
            Self::Polyglot => "Switch UI language in Settings",
            Self::ChatConnected => "Connect live Twitch, Kick, or YouTube chat",
            Self::McpPilot => "Execute a command via streamox-mcp",
            Self::HotkeyNinja => "Trigger a scene switch or action via keyboard shortcut",
            Self::AllUnlocked => "Unlock 12 or more achievements",
        }
    }
}

/// Lightweight numeric progression counters persisted inside `achievements.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AchievementCounters {
    pub total_streams_started: u64,
    pub total_recordings_saved: u64,
    pub total_scenes_created: u64,
    pub total_packs_installed: u64,
    pub total_minutes_active: u64,
}

/// Persistent StreamOx Achievements state (`achievements.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AchievementsState {
    /// Map of achievement ID string -> unlock timestamp (`YYYY-MM-DD HH:MM`).
    pub unlocked: BTreeMap<String, String>,
    pub counters: AchievementCounters,
}

impl AchievementsState {
    pub const TOTAL_COUNT: usize = AchievementId::ALL.len();
    pub const MARATHON_TARGET_MINS: u64 = 60;
    pub const SCENE_ARCHITECT_TARGET: u64 = 3;
    pub const LEGEND_TARGET_UNLOCKS: usize = 12;
    pub const FEATHERWEIGHT_MAX_RAM_MB: f32 = 120.0;

    /// Loads `achievements.json`, returning a clean default state if missing or invalid.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Saves `achievements.json` cleanly using resilient atomic-like write.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize achievements: {e}"))?;
        write_string_resilient(path, &json)
            .map(|_| ())
            .map_err(|e| format!("Failed to save achievements: {e}"))
    }

    #[inline]
    pub fn is_unlocked(&self, id: AchievementId) -> bool {
        self.unlocked.contains_key(id.as_str())
    }

    #[inline]
    pub fn unlock_timestamp(&self, id: AchievementId) -> Option<&str> {
        self.unlocked.get(id.as_str()).map(|s| s.as_str())
    }

    #[inline]
    pub fn unlocked_count(&self) -> usize {
        AchievementId::ALL
            .iter()
            .filter(|id| self.is_unlocked(**id))
            .count()
    }

    #[inline]
    pub fn unlocked_non_legend_count(&self) -> usize {
        AchievementId::ALL
            .iter()
            .filter(|id| **id != AchievementId::AllUnlocked && self.is_unlocked(**id))
            .count()
    }

    #[inline]
    pub fn completion_ratio(&self) -> f32 {
        self.unlocked_count() as f32 / Self::TOTAL_COUNT as f32
    }

    #[inline]
    pub fn completion_percent(&self) -> u8 {
        ((self.completion_ratio() * 100.0).round() as u8).min(100)
    }

    /// Returns `(current, target)` for counter-based achievements so the UI can show progress bars.
    pub fn progress(&self, id: AchievementId) -> Option<(u64, u64)> {
        match id {
            AchievementId::Marathon1h => Some((
                self.counters.total_minutes_active.min(Self::MARATHON_TARGET_MINS),
                Self::MARATHON_TARGET_MINS,
            )),
            AchievementId::SceneArchitect => Some((
                self.counters.total_scenes_created.min(Self::SCENE_ARCHITECT_TARGET),
                Self::SCENE_ARCHITECT_TARGET,
            )),
            AchievementId::AllUnlocked => Some((
                (self.unlocked_non_legend_count() as u64).min(Self::LEGEND_TARGET_UNLOCKS as u64),
                Self::LEGEND_TARGET_UNLOCKS as u64,
            )),
            _ => None,
        }
    }

    /// Idempotently unlocks `id` with `now_stamp`. Returns `Some(id)` ONLY on first unlock.
    pub fn unlock_single(&mut self, id: AchievementId, now_stamp: &str) -> Option<AchievementId> {
        let key = id.as_str();
        if self.unlocked.contains_key(key) {
            return None;
        }
        self.unlocked.insert(key.to_string(), now_stamp.to_string());
        Some(id)
    }

    /// Unlocks `id` (if not already unlocked) and automatically checks `AllUnlocked` (`12+`).
    /// Returns every newly unlocked achievement (0, 1, or 2 items).
    pub fn unlock_with_stamp(&mut self, id: AchievementId, now_stamp: &str) -> Vec<AchievementId> {
        let mut newly = Vec::new();
        if let Some(u) = self.unlock_single(id, now_stamp) {
            newly.push(u);
            if id != AchievementId::AllUnlocked
                && self.unlocked_non_legend_count() >= Self::LEGEND_TARGET_UNLOCKS
            {
                if let Some(legend) = self.unlock_single(AchievementId::AllUnlocked, now_stamp) {
                    newly.push(legend);
                }
            }
        }
        newly
    }

    fn current_timestamp() -> String {
        chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
    }

    pub fn unlock(&mut self, id: AchievementId) -> Vec<AchievementId> {
        let ts = Self::current_timestamp();
        self.unlock_with_stamp(id, &ts)
    }

    // ------------------------------------------------------------------------
    // Event-driven O(1) action hooks
    // ------------------------------------------------------------------------

    pub fn record_recording_saved(&mut self) -> Vec<AchievementId> {
        self.counters.total_recordings_saved = self.counters.total_recordings_saved.saturating_add(1);
        self.unlock(AchievementId::FirstRecording)
    }

    pub fn record_stream_started(&mut self) -> Vec<AchievementId> {
        self.counters.total_streams_started = self.counters.total_streams_started.saturating_add(1);
        self.unlock(AchievementId::FirstStream)
    }

    pub fn add_active_minutes(&mut self, mins: u64) -> Vec<AchievementId> {
        if mins == 0 {
            return Vec::new();
        }
        self.counters.total_minutes_active = self.counters.total_minutes_active.saturating_add(mins);
        if self.counters.total_minutes_active >= Self::MARATHON_TARGET_MINS {
            self.unlock(AchievementId::Marathon1h)
        } else {
            Vec::new()
        }
    }

    pub fn record_studio_transition(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::StudioDirector)
    }

    pub fn record_scene_created(&mut self, current_scene_count: usize) -> Vec<AchievementId> {
        self.counters.total_scenes_created = self
            .counters
            .total_scenes_created
            .saturating_add(1)
            .max(current_scene_count as u64);
        if self.counters.total_scenes_created >= Self::SCENE_ARCHITECT_TARGET {
            self.unlock(AchievementId::SceneArchitect)
        } else {
            Vec::new()
        }
    }

    pub fn record_per_app_audio(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::PerAppAudio)
    }

    pub fn record_self_test_passed(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::SelfTestPass)
    }

    pub fn record_ram_sample(&mut self, ram_mb: f32) -> Vec<AchievementId> {
        if ram_mb > 1.0 && ram_mb < Self::FEATHERWEIGHT_MAX_RAM_MB {
            self.unlock(AchievementId::Featherweight)
        } else {
            Vec::new()
        }
    }

    pub fn record_pack_installed(&mut self) -> Vec<AchievementId> {
        self.counters.total_packs_installed = self.counters.total_packs_installed.saturating_add(1);
        self.unlock(AchievementId::PackInstaller)
    }

    pub fn record_platform_theme_tried(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::PlatformChameleon)
    }

    pub fn record_custom_theme_saved(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::ThemeCrafter)
    }

    pub fn record_language_switched(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::Polyglot)
    }

    pub fn record_chat_connected(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::ChatConnected)
    }

    pub fn record_mcp_command(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::McpPilot)
    }

    pub fn record_hotkey_used(&mut self) -> Vec<AchievementId> {
        self.unlock(AchievementId::HotkeyNinja)
    }

    /// Resets all unlocked achievements and counters back to zero.
    pub fn reset(&mut self) {
        self.unlocked.clear();
        self.counters = AchievementCounters::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_is_idempotent_and_never_duplicates() {
        let mut st = AchievementsState::default();
        assert!(!st.is_unlocked(AchievementId::FirstRecording));

        let first = st.unlock_single(AchievementId::FirstRecording, "2026-06-01 12:00");
        assert_eq!(first, Some(AchievementId::FirstRecording));
        assert!(st.is_unlocked(AchievementId::FirstRecording));
        assert_eq!(
            st.unlock_timestamp(AchievementId::FirstRecording),
            Some("2026-06-01 12:00")
        );

        // Second trigger MUST return None and keep original timestamp
        let second = st.unlock_single(AchievementId::FirstRecording, "2026-06-02 18:30");
        assert_eq!(second, None);
        assert_eq!(
            st.unlock_timestamp(AchievementId::FirstRecording),
            Some("2026-06-01 12:00")
        );
        assert_eq!(st.unlocked_count(), 1);
    }

    #[test]
    fn counter_based_progression_marathon_scenes_and_legend() {
        let mut st = AchievementsState::default();

        // Scene Architect requires 3 scenes
        assert!(st.record_scene_created(1).is_empty());
        assert_eq!(st.progress(AchievementId::SceneArchitect), Some((1, 3)));
        assert!(st.record_scene_created(2).is_empty());
        assert_eq!(st.progress(AchievementId::SceneArchitect), Some((2, 3)));
        let unlocked = st.record_scene_created(3);
        assert_eq!(unlocked, vec![AchievementId::SceneArchitect]);
        assert_eq!(st.progress(AchievementId::SceneArchitect), Some((3, 3)));
        // 4th scene does not re-trigger
        assert!(st.record_scene_created(4).is_empty());

        // Marathon 1h requires 60 minutes total
        assert!(st.add_active_minutes(30).is_empty());
        assert_eq!(st.progress(AchievementId::Marathon1h), Some((30, 60)));
        assert!(st.add_active_minutes(29).is_empty());
        assert_eq!(st.progress(AchievementId::Marathon1h), Some((59, 60)));
        assert_eq!(st.add_active_minutes(1), vec![AchievementId::Marathon1h]);
        assert!(st.add_active_minutes(15).is_empty());

        // Unlock 10 more distinct achievements -> 12th non-legend MUST auto-unlock AllUnlocked!
        let others = [
            AchievementId::FirstRecording,
            AchievementId::FirstStream,
            AchievementId::StudioDirector,
            AchievementId::PerAppAudio,
            AchievementId::SelfTestPass,
            AchievementId::Featherweight,
            AchievementId::PackInstaller,
            AchievementId::PlatformChameleon,
            AchievementId::ThemeCrafter,
            AchievementId::Polyglot,
        ];
        for (idx, id) in others.iter().enumerate() {
            let res = st.unlock_with_stamp(*id, "2026-06-01 14:00");
            if idx < others.len() - 1 {
                assert_eq!(res, vec![*id]);
                assert!(!st.is_unlocked(AchievementId::AllUnlocked));
            } else {
                // 12th achievement unlocks BOTH Polyglot AND AllUnlocked!
                assert_eq!(res, vec![*id, AchievementId::AllUnlocked]);
                assert!(st.is_unlocked(AchievementId::AllUnlocked));
            }
        }
        assert_eq!(st.unlocked_non_legend_count(), 12);
        assert_eq!(st.unlocked_count(), 13);
        assert_eq!(st.progress(AchievementId::AllUnlocked), Some((12, 12)));
    }

    #[test]
    fn serialization_round_trip_and_file_persistence() {
        let mut st = AchievementsState::default();
        st.record_recording_saved();
        st.record_stream_started();
        st.add_active_minutes(42);
        st.record_pack_installed();
        st.record_scene_created(3);

        let json = serde_json::to_string_pretty(&st).expect("serialize");
        let parsed: AchievementsState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, st);
        assert_eq!(parsed.counters.total_recordings_saved, 1);
        assert_eq!(parsed.counters.total_streams_started, 1);
        assert_eq!(parsed.counters.total_minutes_active, 42);
        assert_eq!(parsed.counters.total_packs_installed, 1);
        assert_eq!(parsed.counters.total_scenes_created, 3);
        assert!(parsed.is_unlocked(AchievementId::FirstRecording));
        assert!(parsed.is_unlocked(AchievementId::FirstStream));
        assert!(parsed.is_unlocked(AchievementId::PackInstaller));
        assert!(parsed.is_unlocked(AchievementId::SceneArchitect));

        // File round-trip in temp directory
        let path = std::env::temp_dir().join(format!(
            "streamox_ach_test_{}.json",
            std::process::id()
        ));
        st.save(&path).expect("save file");
        let loaded = AchievementsState::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, st);
    }
}
