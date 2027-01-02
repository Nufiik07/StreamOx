// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Streamer Chat Readability & Local Slow-Read Engine.
//! Strictly decoupled from live ingestion so Bot, AutoMod, Giveaways, Polls, Mini-Games,
//! and Alerts ALWAYS execute in real time (0 ms latency) while the streamer reads comfortably.

use crate::app::ChatItem;
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};
use streamox_core::{ChatBadge, ChatPaceMode, ChatReadabilityConfig};

pub const MAX_VISIBLE_CHAT: usize = 150;
pub const MAX_PENDING_QUEUE: usize = 150;
const MAX_SEEN_USERS: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatFilterTab {
    #[default]
    All,
    QuestionsAndMentions,
    VipMod,
    SubsAlerts,
}

impl ChatFilterTab {
    pub fn all() -> [ChatFilterTab; 4] {
        [
            ChatFilterTab::All,
            ChatFilterTab::QuestionsAndMentions,
            ChatFilterTab::VipMod,
            ChatFilterTab::SubsAlerts,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct DisplayChatEntry {
    pub item: ChatItem,
    pub repeat_count: usize,
    pub is_first_time: bool,
    pub is_question: bool,
    pub is_mention: bool,
    pub is_vip_or_mod: bool,
    pub is_sub_or_alert: bool,
}

impl DisplayChatEntry {
    pub fn matches_filter(&self, tab: ChatFilterTab) -> bool {
        match tab {
            ChatFilterTab::All => true,
            ChatFilterTab::QuestionsAndMentions => self.is_question || self.is_mention,
            ChatFilterTab::VipMod => self.is_vip_or_mod,
            ChatFilterTab::SubsAlerts => self.is_sub_or_alert,
        }
    }

    pub fn should_highlight(&self) -> bool {
        self.is_mention || self.is_question || self.is_first_time || self.is_sub_or_alert
    }
}

pub fn normalize_for_duplicate(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn is_mention_for_streamer(text: &str, streamer_names: &[String]) -> bool {
    let lower = text.to_lowercase();
    for raw in streamer_names {
        let name = raw.trim().trim_start_matches(['#', '@']).to_lowercase();
        if name.len() < 2 {
            continue;
        }
        if lower.contains(&format!("@{name}")) {
            return true;
        }
        if lower
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|tok| tok == name)
        {
            return true;
        }
    }
    false
}

pub fn is_priority_item(item: &ChatItem, streamer_names: &[String]) -> bool {
    let has_role = item.badges.iter().any(|b| {
        matches!(
            b,
            ChatBadge::Broadcaster | ChatBadge::Moderator | ChatBadge::Vip | ChatBadge::Subscriber
        )
    });
    has_role || is_mention_for_streamer(&item.text, streamer_names) || item.id.starts_with("alert-")
}

/// Client-side slow-read buffer, duplicate collapser, filter classifier, and Pin-to-Reply state.
pub struct ChatPacer {
    pub visible: VecDeque<DisplayChatEntry>,
    pub pending: VecDeque<ChatItem>,
    pub pinned: Option<DisplayChatEntry>,
    pub filter_tab: ChatFilterTab,
    pub hover_paused: bool,
    pub manual_paused: bool,
    pub unread_marker_id: Option<String>,
    seen_users: HashSet<String>,
    last_release: Instant,
}

impl Default for ChatPacer {
    fn default() -> Self {
        Self {
            visible: VecDeque::with_capacity(MAX_VISIBLE_CHAT),
            pending: VecDeque::with_capacity(MAX_PENDING_QUEUE),
            pinned: None,
            filter_tab: ChatFilterTab::All,
            hover_paused: false,
            manual_paused: false,
            unread_marker_id: None,
            seen_users: HashSet::new(),
            last_release: Instant::now() - Duration::from_secs(10),
        }
    }
}

impl ChatPacer {
    pub fn is_paused(&self, cfg: &ChatReadabilityConfig) -> bool {
        self.manual_paused || (cfg.hover_to_pause && self.hover_paused)
    }

    pub fn queued_count(&self) -> usize {
        self.pending.len()
    }

    pub fn toggle_manual_pause(&mut self, cfg: &ChatReadabilityConfig, now: Instant, streamer_names: &[String]) {
        self.manual_paused = !self.manual_paused;
        if !self.manual_paused && cfg.pace_mode == ChatPaceMode::Live {
            self.flush_to_live(cfg, streamer_names, now);
        }
    }

    pub fn set_hover_paused(&mut self, hovered: bool, cfg: &ChatReadabilityConfig) {
        if !cfg.hover_to_pause {
            self.hover_paused = false;
            return;
        }
        self.hover_paused = hovered;
    }

    pub fn pin_entry(&mut self, entry: DisplayChatEntry) {
        self.pinned = Some(entry);
    }

    pub fn dismiss_pin(&mut self) {
        self.pinned = None;
    }

    pub fn clear_unread_marker(&mut self) {
        self.unread_marker_id = None;
    }

    pub fn clear(&mut self) {
        self.visible.clear();
        self.pending.clear();
        self.pinned = None;
        self.unread_marker_id = None;
    }

    pub fn mark_deleted(&mut self, msg_id: &str) {
        for e in &mut self.visible {
            if e.item.id == msg_id {
                e.item.deleted = true;
            }
        }
        for p in &mut self.pending {
            if p.id == msg_id {
                p.deleted = true;
            }
        }
        if let Some(pin) = &mut self.pinned {
            if pin.item.id == msg_id {
                pin.item.deleted = true;
            }
        }
    }

    fn build_entry(&mut self, item: ChatItem, streamer_names: &[String]) -> DisplayChatEntry {
        let ukey = item.user.trim().to_lowercase();
        let is_first_time = if ukey.is_empty() {
            false
        } else {
            if self.seen_users.len() >= MAX_SEEN_USERS && !self.seen_users.contains(&ukey) {
                self.seen_users.clear();
            }
            self.seen_users.insert(ukey)
        };
        let is_question = item.text.contains('?');
        let is_mention = is_mention_for_streamer(&item.text, streamer_names);
        let is_vip_or_mod = item.badges.iter().any(|b| {
            matches!(
                b,
                ChatBadge::Broadcaster | ChatBadge::Moderator | ChatBadge::Vip
            )
        });
        let is_sub_or_alert = item.badges.contains(&ChatBadge::Subscriber)
            || item.id.starts_with("alert-")
            || item.highlight_kind.is_some();
        DisplayChatEntry {
            item,
            repeat_count: 1,
            is_first_time,
            is_question,
            is_mention,
            is_vip_or_mod,
            is_sub_or_alert,
        }
    }

    fn push_visible(&mut self, item: ChatItem, cfg: &ChatReadabilityConfig, streamer_names: &[String]) {
        if item.deleted {
            return;
        }
        // Consecutive duplicate collapsing across different users (`GG ×24`)
        if cfg.collapse_duplicates {
            let norm_new = normalize_for_duplicate(&item.text);
            if !norm_new.is_empty() {
                if let Some(last) = self.visible.back_mut() {
                    if !last.item.deleted
                        && !last.item.user.eq_ignore_ascii_case(&item.user)
                        && normalize_for_duplicate(&last.item.text) == norm_new
                    {
                        last.repeat_count = last.repeat_count.saturating_add(1);
                        last.item.received_at = item.received_at;
                        return;
                    }
                }
            }
        }

        let entry = self.build_entry(item, streamer_names);
        self.visible.push_back(entry);
        while self.visible.len() > MAX_VISIBLE_CHAT {
            self.visible.pop_front();
        }
    }

    /// Enqueues a newly received chat item.
    /// In `Live` mode (when not paused), renders immediately; otherwise enters the bounded slow-read queue.
    pub fn enqueue(
        &mut self,
        item: ChatItem,
        cfg: &ChatReadabilityConfig,
        streamer_names: &[String],
        now: Instant,
    ) {
        let interval_ms = cfg.pace_mode.interval_ms(cfg.custom_pace_ms);
        let paused = self.is_paused(cfg);

        if paused && cfg.show_unread_marker && self.unread_marker_id.is_none() {
            self.unread_marker_id = Some(item.id.clone());
        }

        if !paused && interval_ms == 0 && self.pending.is_empty() {
            self.push_visible(item, cfg, streamer_names);
            self.last_release = now;
            return;
        }

        // Priority-preserving bounded queue eviction (max 200)
        if self.pending.len() >= MAX_PENDING_QUEUE {
            let incoming_prio = is_priority_item(&item, streamer_names);
            if let Some(drop_idx) = self
                .pending
                .iter()
                .position(|p| !is_priority_item(p, streamer_names))
            {
                self.pending.remove(drop_idx);
            } else if !incoming_prio {
                // Queue is full of priority items and incoming is low-priority spam -> drop incoming
                return;
            } else {
                // All priority items -> evict oldest
                self.pending.pop_front();
            }
        }
        self.pending.push_back(item);
    }

    /// Releases queued messages at the configured reading pace when not paused.
    /// Returns number of messages released on this tick.
    pub fn tick(
        &mut self,
        now: Instant,
        cfg: &ChatReadabilityConfig,
        streamer_names: &[String],
    ) -> usize {
        if self.pending.is_empty() || self.is_paused(cfg) {
            return 0;
        }
        let interval_ms = cfg.pace_mode.interval_ms(cfg.custom_pace_ms);
        if interval_ms == 0 {
            let mut released = 0;
            while let Some(item) = self.pending.pop_front() {
                self.push_visible(item, cfg, streamer_names);
                released += 1;
            }
            self.last_release = now;
            return released;
        }
        let interval = Duration::from_millis(interval_ms as u64);
        if now.saturating_duration_since(self.last_release) >= interval {
            if let Some(item) = self.pending.pop_front() {
                self.push_visible(item, cfg, streamer_names);
                self.last_release = now;
                return 1;
            }
        }
        0
    }

    /// 1-click **"N queued · Jump to Live"** — flushes all pending messages immediately and resumes.
    pub fn flush_to_live(
        &mut self,
        cfg: &ChatReadabilityConfig,
        streamer_names: &[String],
        now: Instant,
    ) -> usize {
        self.manual_paused = false;
        self.hover_paused = false;
        let mut released = 0;
        while let Some(item) = self.pending.pop_front() {
            self.push_visible(item, cfg, streamer_names);
            released += 1;
        }
        self.last_release = now;
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use streamox_core::ChatPlatform;

    fn mk_item(id: &str, user: &str, text: &str, badges: Vec<ChatBadge>) -> ChatItem {
        ChatItem {
            id: id.into(),
            user_id: user.into(),
            user: user.into(),
            color: None,
            badges,
            platform: ChatPlatform::Twitch,
            text: text.into(),
            timestamp_hm: "12:00".into(),
            received_at: Instant::now(),
            deleted: false,
            highlight_kind: None,
            highlight_badge: None,
            sub_months: 0,
        }
    }

    #[test]
    fn slow_read_queue_timing_flush_and_priority_preservation() {
        let mut pacer = ChatPacer::default();
        let cfg = ChatReadabilityConfig {
            pace_mode: ChatPaceMode::Smooth, // 400 ms
            collapse_duplicates: false,
            ..Default::default()
        };
        let names = vec!["nufiiik".to_string()];
        let t0 = Instant::now();

        // Enqueue 1 mention + 1 sub + 220 low-priority spam items -> priority items MUST survive!
        pacer.enqueue(mk_item("m-prio", "vipuser", "hey @nufiiik check this!", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("m-sub", "subuser", "loved the clutch", vec![ChatBadge::Subscriber]), &cfg, &names, t0);
        for i in 0..220 {
            pacer.enqueue(mk_item(&format!("spam-{i}"), &format!("u{i}"), &format!("spam {i}"), vec![]), &cfg, &names, t0);
        }

        assert_eq!(pacer.queued_count(), MAX_PENDING_QUEUE);
        assert!(pacer.pending.iter().any(|x| x.id == "m-prio"), "@mention must NEVER be dropped");
        assert!(pacer.pending.iter().any(|x| x.id == "m-sub"), "Subscriber message must NEVER be dropped");

        // At t0 + 100ms (since last_release was in the past), first tick releases 1 item
        assert_eq!(pacer.tick(t0, &cfg, &names), 1);
        assert_eq!(pacer.visible.len(), 1);
        // 150ms later (< 400ms) -> 0 released
        assert_eq!(pacer.tick(t0 + Duration::from_millis(150), &cfg, &names), 0);
        // 410ms later -> 1 released
        assert_eq!(pacer.tick(t0 + Duration::from_millis(410), &cfg, &names), 1);
        assert_eq!(pacer.visible.len(), 2);

        // Flush to live drains all remaining immediately
        let drained = pacer.flush_to_live(&cfg, &names, t0 + Duration::from_millis(500));
        assert_eq!(drained, MAX_PENDING_QUEUE - 2);
        assert_eq!(pacer.queued_count(), 0);
    }

    #[test]
    fn consecutive_duplicate_collapsing_increments_and_resets() {
        let mut pacer = ChatPacer::default();
        let cfg = ChatReadabilityConfig {
            pace_mode: ChatPaceMode::Live,
            collapse_duplicates: true,
            ..Default::default()
        };
        let names = vec!["host".to_string()];
        let t0 = Instant::now();

        pacer.enqueue(mk_item("1", "alice", "GG", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("2", "bob", "  gg  ", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("3", "charlie", "Gg", vec![]), &cfg, &names, t0);
        assert_eq!(pacer.visible.len(), 1);
        assert_eq!(pacer.visible[0].repeat_count, 3);

        // Different text resets collapse cleanly
        pacer.enqueue(mk_item("4", "dave", "nice shot!", vec![]), &cfg, &names, t0);
        assert_eq!(pacer.visible.len(), 2);
        assert_eq!(pacer.visible[1].repeat_count, 1);

        // New GG starts a fresh entry
        pacer.enqueue(mk_item("5", "eve", "gg", vec![]), &cfg, &names, t0);
        assert_eq!(pacer.visible.len(), 3);
        assert_eq!(pacer.visible[2].repeat_count, 1);
    }

    #[test]
    fn question_mention_filter_and_pin_dismiss_state() {
        let mut pacer = ChatPacer::default();
        let cfg = ChatReadabilityConfig::default();
        let names = vec!["streamox".to_string()];
        let t0 = Instant::now();

        pacer.enqueue(mk_item("1", "u1", "just vibing", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("2", "u2", "what mouse do you use?", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("3", "u3", "yo @streamox great game", vec![]), &cfg, &names, t0);
        pacer.enqueue(mk_item("4", "u4", "mod check", vec![ChatBadge::Moderator]), &cfg, &names, t0);

        let qa: Vec<_> = pacer
            .visible
            .iter()
            .filter(|e| e.matches_filter(ChatFilterTab::QuestionsAndMentions))
            .collect();
        assert_eq!(qa.len(), 2);
        assert_eq!(qa[0].item.id, "2");
        assert_eq!(qa[1].item.id, "3");

        let mods: Vec<_> = pacer
            .visible
            .iter()
            .filter(|e| e.matches_filter(ChatFilterTab::VipMod))
            .collect();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].item.id, "4");

        // Pin & dismiss
        let to_pin = pacer.visible[1].clone();
        pacer.pin_entry(to_pin);
        assert_eq!(pacer.pinned.as_ref().unwrap().item.id, "2");
        pacer.dismiss_pin();
        assert!(pacer.pinned.is_none());
    }
}
