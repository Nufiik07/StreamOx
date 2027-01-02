// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native Twitch Chat Bot (commands, timers, variables) & Live Giveaways engine.
//! Persisted cleanly in `bot.toml`.

pub mod automod;
pub mod commands;
pub mod extras;
pub mod minigames;
pub mod timers;

pub use automod::{
    extract_domains, has_zalgo_or_invisible, is_domain_whitelisted, normalize_for_filter,
    wildcard_matches, AutoModAction, AutoModConfig, AutoModEngine, AutoModVerdict, BannedWordRule,
    ModLogEntry, MAX_MOD_LOG_ENTRIES,
};
pub use commands::{
    render_template, CommandEngine, CommandsStore, CustomCommand, RoleLevel, TemplateContext,
};
pub use extras::{
    default_rank_tiers, handle_utility_command, FunGamesConfig, FunGamesEngine, LoyaltyStore,
    QuoteItem, QuoteStore, RankTier, UtilityAction, ViewerLoyalty,
};
pub use minigames::{
    BossFightState, ChatRaceState, LiveTriviaState, MiniGameKind, MiniGameManager,
    MiniGameStepOutcome, RaceEntrant, TriviaPack, TriviaQuestion,
};
pub use timers::{SmartTimer, SmartTimerEngine, TimersStore};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use streamox_core::{ChatBadge, ChatPlatform};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommandPermission {
    #[default]
    Everyone,
    Subscriber,
    Mod,
}

impl CommandPermission {
    pub fn label(self) -> &'static str {
        match self {
            CommandPermission::Everyone => "Everyone",
            CommandPermission::Subscriber => "Subscriber",
            CommandPermission::Mod => "Mod",
        }
    }
    pub fn all() -> [CommandPermission; 3] {
        [
            CommandPermission::Everyone,
            CommandPermission::Subscriber,
            CommandPermission::Mod,
        ]
    }
    pub fn allows(self, badges: &[ChatBadge]) -> bool {
        match self {
            CommandPermission::Everyone => true,
            CommandPermission::Subscriber => badges.iter().any(|b| {
                matches!(
                    b,
                    ChatBadge::Subscriber | ChatBadge::Vip | ChatBadge::Moderator | ChatBadge::Broadcaster
                )
            }),
            CommandPermission::Mod => badges
                .iter()
                .any(|b| matches!(b, ChatBadge::Moderator | ChatBadge::Broadcaster)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotCommand {
    pub trigger: String,
    pub response: String,
    pub cooldown_secs: u64,
    pub permission: CommandPermission,
    pub enabled: bool,
    pub use_count: u64,
}

impl Default for BotCommand {
    fn default() -> Self {
        Self {
            trigger: "!cmd".into(),
            response: "Hello {user}!".into(),
            cooldown_secs: 10,
            permission: CommandPermission::Everyone,
            enabled: true,
            use_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotTimer {
    pub name: String,
    pub message: String,
    pub interval_mins: u32,
    pub min_chat_lines: usize,
    pub enabled: bool,
}

impl Default for BotTimer {
    fn default() -> Self {
        Self {
            name: "Socials".into(),
            message: "Enjoying the stream? Drop a follow and hang out in chat!".into(),
            interval_mins: 15,
            min_chat_lines: 5,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotConfig {
    pub enabled: bool,
    /// Custom bot name prefix (always resolved with mandatory `Ox` suffix, e.g. `"Tomi"` -> `"TomiOx"`).
    pub bot_name_prefix: String,
    pub points_enabled: bool,
    pub points_per_message: u64,
    pub redeem_sound_cost: u64,
    pub pet_command_cost: u64,
    pub commands: Vec<BotCommand>,
    pub timers: Vec<BotTimer>,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bot_name_prefix: "Stream".into(),
            points_enabled: true,
            points_per_message: 10,
            redeem_sound_cost: 50,
            pet_command_cost: 0,
            commands: vec![
                BotCommand {
                    trigger: "!discord".into(),
                    response: "Hey {user}! Join our community Discord: https://discord.gg/yourserver".into(),
                    cooldown_secs: 15,
                    permission: CommandPermission::Everyone,
                    enabled: true,
                    use_count: 0,
                },
                BotCommand {
                    trigger: "!specs".into(),
                    response: "Streaming live with StreamOx (Zero-Chromium Rust Studio)!".into(),
                    cooldown_secs: 20,
                    permission: CommandPermission::Everyone,
                    enabled: true,
                    use_count: 0,
                },
                BotCommand {
                    trigger: "!sens".into(),
                    response: "@{user} Current sensitivity: 800 DPI · 0.35 in-game".into(),
                    cooldown_secs: 15,
                    permission: CommandPermission::Everyone,
                    enabled: true,
                    use_count: 0,
                },
                BotCommand {
                    trigger: "!uptime".into(),
                    response: "We've been live playing {game} for {uptime} (checked {count} times)!".into(),
                    cooldown_secs: 10,
                    permission: CommandPermission::Everyone,
                    enabled: true,
                    use_count: 0,
                },
            ],
            timers: vec![BotTimer::default()],
        }
    }
}

impl BotConfig {
    pub fn load_or_default(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, toml::to_string_pretty(self)?)?;
        Ok(())
    }

    /// Resolves the custom bot prefix into a sanitized `<Name>Ox` brand-signature bot name.
    /// Examples: `""` -> `"StreamOx"`, `"Tomi"` -> `"TomiOx"`, `"nightox"` -> `"NightOx"`,
    /// `"My Bot!!"` -> `"MyBotOx"`, `"Ox"` -> `"StreamOx"`.
    pub fn resolved_bot_name(&self) -> String {
        let mut cleaned: String = self
            .bot_name_prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        // Strip any trailing "ox" / "Ox" / "OX" repetitions to prevent duplicates like "NightOxOx"
        while cleaned.len() >= 2 && cleaned[cleaned.len() - 2..].eq_ignore_ascii_case("ox") {
            cleaned.truncate(cleaned.len() - 2);
        }
        if cleaned.is_empty() {
            return "StreamOx".to_string();
        }
        // Capitalize first letter cleanly
        let mut chars = cleaned.chars();
        let formatted = match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => "Stream".to_string(),
        };
        format!("{formatted}Ox")
    }
}

/// Runtime context used when substituting `{user}`, `{uptime}`, `{game}`, `{count}`.
pub struct BotContext<'a> {
    pub user: &'a str,
    pub uptime_str: &'a str,
    pub game: &'a str,
}

/// Stateful command & timed announcement evaluator.
#[derive(Default)]
pub struct BotEngine {
    last_cmd_used: HashMap<String, Instant>,
    last_timer_fired: HashMap<String, Instant>,
    chat_lines_since_timer: HashMap<String, usize>,
}

impl BotEngine {
    /// Evaluates an incoming chat line against enabled `!commands` and updates timer line counters.
    pub fn handle_chat(
        &mut self,
        cfg: &mut BotConfig,
        badges: &[ChatBadge],
        text: &str,
        ctx: &BotContext<'_>,
        now: Instant,
    ) -> Option<String> {
        if !cfg.enabled {
            return None;
        }
        // Increment chat line counter for all enabled timers
        for t in &cfg.timers {
            if t.enabled {
                *self.chat_lines_since_timer.entry(t.name.clone()).or_insert(0) += 1;
            }
        }

        let first_word = text.split_whitespace().next()?;
        if !first_word.starts_with('!') {
            return None;
        }

        let cmd = cfg
            .commands
            .iter_mut()
            .find(|c| c.enabled && c.trigger.trim().eq_ignore_ascii_case(first_word))?;

        if !cmd.permission.allows(badges) {
            return None;
        }

        let key = cmd.trigger.to_lowercase();
        if let Some(&prev) = self.last_cmd_used.get(&key) {
            if now.saturating_duration_since(prev) < Duration::from_secs(cmd.cooldown_secs) {
                return None;
            }
        }

        cmd.use_count += 1;
        self.last_cmd_used.insert(key, now);

        let game = if ctx.game.trim().is_empty() { "Live" } else { ctx.game.trim() };
        let rendered = cmd
            .response
            .replace("{user}", ctx.user)
            .replace("{uptime}", ctx.uptime_str)
            .replace("{game}", game)
            .replace("{count}", &cmd.use_count.to_string());
        Some(rendered)
    }

    /// Checks timed announcements and returns any due message (only when `min_chat_lines` is met).
    pub fn poll_timers(&mut self, cfg: &BotConfig, now: Instant) -> Vec<String> {
        if !cfg.enabled {
            return Vec::new();
        }
        let mut due = Vec::new();
        for t in &cfg.timers {
            if !t.enabled || t.message.trim().is_empty() {
                continue;
            }
            let lines = *self.chat_lines_since_timer.get(&t.name).unwrap_or(&0);
            if lines < t.min_chat_lines {
                continue;
            }
            let interval = Duration::from_secs((t.interval_mins.max(1) as u64) * 60);
            let ready = match self.last_timer_fired.get(&t.name) {
                Some(&prev) => now.saturating_duration_since(prev) >= interval,
                None => true,
            };
            if ready {
                self.last_timer_fired.insert(t.name.clone(), now);
                self.chat_lines_since_timer.insert(t.name.clone(), 0);
                due.push(t.message.clone());
            }
        }
        due
    }
}

#[derive(Debug, Clone)]
pub struct GiveawayEntrant {
    pub username: String,
    pub is_sub: bool,
}

/// Built-in Live Giveaway manager with subscriber luck multiplier and winner draw/reroll.
#[derive(Debug, Clone)]
pub struct GiveawayManager {
    pub keyword: String,
    pub prize: String,
    pub sub_luck_multiplier: u32,
    pub open: bool,
    pub entrants: Vec<GiveawayEntrant>,
    pub winner: Option<String>,
    pub draw_started_at: Option<Instant>,
    pub pending_winner: Option<String>,
    rng_state: u64,
}

impl Default for GiveawayManager {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xCAFE_BABE);
        Self {
            keyword: "!join".into(),
            prize: "Steam Gift Card".into(),
            sub_luck_multiplier: 2,
            open: false,
            entrants: Vec::new(),
            winner: None,
            draw_started_at: None,
            pending_winner: None,
            rng_state: seed,
        }
    }
}

impl GiveawayManager {
    pub fn open_entries(&mut self) {
        self.entrants.clear();
        self.winner = None;
        self.pending_winner = None;
        self.draw_started_at = None;
        self.open = true;
    }

    pub fn close_entries(&mut self) {
        self.open = false;
    }

    /// Collects a unique entrant if giveaway is open and message matches keyword. Returns true if newly added.
    pub fn handle_chat(&mut self, username: &str, badges: &[ChatBadge], text: &str) -> bool {
        if !self.open {
            return false;
        }
        let kw = self.keyword.trim();
        if kw.is_empty() {
            return false;
        }
        let first = text.split_whitespace().next().unwrap_or("");
        if !first.eq_ignore_ascii_case(kw) {
            return false;
        }
        if self
            .entrants
            .iter()
            .any(|e| e.username.eq_ignore_ascii_case(username))
        {
            return false;
        }
        let is_sub = badges
            .iter()
            .any(|b| matches!(b, ChatBadge::Subscriber | ChatBadge::Broadcaster));
        self.entrants.push(GiveawayEntrant {
            username: username.to_string(),
            is_sub,
        });
        true
    }

    fn next_rand(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng_state >> 16
    }

    /// Draws a weighted winner (Subscribers receive `sub_luck_multiplier` tickets) and starts a 2.2s stage spin.
    pub fn draw_winner(&mut self) -> Option<String> {
        if self.entrants.is_empty() {
            return None;
        }
        let mult = self.sub_luck_multiplier.clamp(1, 10) as u64;
        let total_weight: u64 = self
            .entrants
            .iter()
            .map(|e| if e.is_sub { mult } else { 1 })
            .sum();
        if total_weight == 0 {
            return None;
        }
        let mut pick = self.next_rand() % total_weight;
        let mut chosen = self.entrants[0].username.clone();
        for e in &self.entrants {
            let w = if e.is_sub { mult } else { 1 };
            if pick < w {
                chosen = e.username.clone();
                break;
            }
            pick -= w;
        }
        self.open = false;
        self.winner = None;
        self.pending_winner = Some(chosen.clone());
        self.draw_started_at = Some(Instant::now());
        Some(chosen)
    }

    /// Advances the spin animation; returns `(spinning_name, final_winner)`.
    pub fn poll_spin(&mut self) -> (Option<String>, Option<String>) {
        if let Some(started) = self.draw_started_at {
            let elapsed = started.elapsed().as_secs_f32();
            if elapsed < 2.2 && !self.entrants.is_empty() {
                let idx = ((elapsed * 14.0) as usize) % self.entrants.len();
                return (Some(self.entrants[idx].username.clone()), None);
            }
            self.draw_started_at = None;
            if let Some(win) = self.pending_winner.take() {
                self.winner = Some(win);
            }
        }
        (None, self.winner.clone())
    }
}

// ============================================================================
// Cross-Platform Live Polls (Twitch + Kick + YouTube unified voting via !1.. !5)
// ============================================================================

#[derive(Debug, Clone)]
pub struct PollOption {
    pub label: String,
    pub votes: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LivePoll {
    pub active: bool,
    pub question: String,
    pub options: Vec<PollOption>,
    pub duration_secs: u32,
    pub started_at: Option<Instant>,
    pub completed: bool,
    pub winner_label: Option<String>,
    voters: HashSet<String>,
}

impl LivePoll {
    pub fn start(&mut self, question: String, raw_options: Vec<String>, duration_secs: u32) -> bool {
        let opts: Vec<PollOption> = raw_options
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(5)
            .map(|label| PollOption { label, votes: 0 })
            .collect();
        if question.trim().is_empty() || opts.len() < 2 {
            return false;
        }
        self.question = question.trim().to_string();
        self.options = opts;
        self.duration_secs = duration_secs.clamp(10, 1800);
        self.started_at = Some(Instant::now());
        self.active = true;
        self.completed = false;
        self.winner_label = None;
        self.voters.clear();
        true
    }

    /// Processes a chat vote (`!1`..`!5`) from any platform; deduplicates 1 vote per username across platforms.
    pub fn handle_vote(&mut self, username: &str, _platform: ChatPlatform, text: &str) -> bool {
        if !self.active || self.options.is_empty() {
            return false;
        }
        let first = text.split_whitespace().next().unwrap_or("");
        let Some(num_str) = first.strip_prefix('!') else {
            return false;
        };
        let Ok(n) = num_str.parse::<usize>() else {
            return false;
        };
        if n == 0 || n > self.options.len() {
            return false;
        }
        let key = username.trim().to_lowercase();
        if key.is_empty() || !self.voters.insert(key) {
            return false;
        }
        self.options[n - 1].votes += 1;
        true
    }

    pub fn total_votes(&self) -> usize {
        self.options.iter().map(|o| o.votes).sum()
    }

    pub fn remaining_secs(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let Some(start) = self.started_at else {
            return 0.0;
        };
        (self.duration_secs as f32 - start.elapsed().as_secs_f32()).max(0.0)
    }

    /// Ends the poll early or when duration expires; returns `(winner_label, total_votes)` once on transition.
    pub fn finish(&mut self) -> Option<(String, usize)> {
        if !self.active {
            return None;
        }
        self.active = false;
        self.completed = true;
        let total = self.total_votes();
        let winner = self
            .options
            .iter()
            .max_by_key(|o| o.votes)
            .map(|o| o.label.clone())
            .unwrap_or_else(|| "No votes".into());
        self.winner_label = Some(winner.clone());
        Some((winner, total))
    }

    /// Checks timeout and auto-finishes the poll when time runs out.
    pub fn poll_expire(&mut self) -> Option<(String, usize)> {
        if self.active && self.remaining_secs() <= 0.0 {
            return self.finish();
        }
        None
    }
}

// ============================================================================
// Local Cross-Platform Channel Points (`points.json`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointsCommandResult {
    Reply(String),
    RedeemSound {
        user: String,
        query: String,
        reply: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointsStore {
    pub balances: HashMap<String, u64>,
    #[serde(skip)]
    rng_state: u64,
}

impl PointsStore {
    pub fn load_or_default(path: &Path) -> Self {
        let mut store = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<PointsStore>(&s).ok())
            .unwrap_or_default();
        store.rng_state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xDEAD_BEEF);
        store
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    fn key(user: &str) -> String {
        user.trim().trim_start_matches('@').to_lowercase()
    }

    pub fn balance(&self, user: &str) -> u64 {
        *self.balances.get(&Self::key(user)).unwrap_or(&0)
    }

    pub fn award_chat(&mut self, user: &str, amount: u64) -> u64 {
        let k = Self::key(user);
        if k.is_empty() {
            return 0;
        }
        let e = self.balances.entry(k).or_insert(0);
        *e = e.saturating_add(amount);
        *e
    }

    pub fn spend(&mut self, user: &str, cost: u64) -> bool {
        if cost == 0 {
            return true;
        }
        let k = Self::key(user);
        let cur = *self.balances.get(&k).unwrap_or(&0);
        if cur < cost {
            return false;
        }
        self.balances.insert(k, cur - cost);
        true
    }

    pub fn leaderboard(&self, top_n: usize) -> Vec<(String, u64)> {
        let mut list: Vec<(String, u64)> = self
            .balances
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list.truncate(top_n);
        list
    }

    /// Runs a 50/50 point duel between `challenger` and `target` for `wager`.
    /// Returns `(winner_name, loser_name)` on success or an error message if insufficient funds.
    pub fn duel(&mut self, challenger: &str, target: &str, wager: u64) -> Result<(String, String), String> {
        if wager == 0 {
            return Err("Wager must be greater than 0.".into());
        }
        let ck = Self::key(challenger);
        let tk = Self::key(target);
        if ck.is_empty() || tk.is_empty() || ck == tk {
            return Err("Pick another chatter to duel!".into());
        }
        let cb = *self.balances.get(&ck).unwrap_or(&0);
        let tb = *self.balances.get(&tk).unwrap_or(&0);
        if cb < wager {
            return Err(format!("{challenger} only has {cb} pts (need {wager})."));
        }
        if tb < wager {
            return Err(format!("{target} only has {tb} pts (need {wager})."));
        }
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let challenger_wins = ((self.rng_state >> 16) & 1) == 0;
        if challenger_wins {
            self.balances.insert(ck, cb + wager);
            self.balances.insert(tk, tb - wager);
            Ok((challenger.to_string(), target.to_string()))
        } else {
            self.balances.insert(ck, cb - wager);
            self.balances.insert(tk, tb + wager);
            Ok((target.to_string(), challenger.to_string()))
        }
    }

    /// Evaluates `!points`, `!leaderboard`, `!duel @user <amount>`, and `!redeem <sound>`.
    pub fn handle_command(
        &mut self,
        user: &str,
        text: &str,
        bot_name: &str,
        redeem_cost: u64,
    ) -> Option<PointsCommandResult> {
        let mut parts = text.split_whitespace();
        let cmd = parts.next()?.to_lowercase();
        match cmd.as_str() {
            "!points" | "!pts" => {
                let bal = self.balance(user);
                Some(PointsCommandResult::Reply(format!(
                    "{bot_name}: @{user} has {bal} points!"
                )))
            }
            "!leaderboard" | "!top" => {
                let top = self.leaderboard(5);
                if top.is_empty() {
                    return Some(PointsCommandResult::Reply(format!(
                        "{bot_name}: Leaderboard is empty — chat to earn points!"
                    )));
                }
                let formatted = top
                    .iter()
                    .enumerate()
                    .map(|(i, (u, p))| format!("{}. {} ({})", i + 1, u, p))
                    .collect::<Vec<_>>()
                    .join(" · ");
                Some(PointsCommandResult::Reply(format!(
                    "{bot_name} Top Points: {formatted}"
                )))
            }
            "!duel" => {
                let target = parts.next().unwrap_or("").trim_start_matches('@');
                let wager: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                if target.is_empty() || wager == 0 {
                    return Some(PointsCommandResult::Reply(format!(
                        "{bot_name}: Usage: !duel @user <amount>"
                    )));
                }
                match self.duel(user, target, wager) {
                    Ok((win, lose)) => Some(PointsCommandResult::Reply(format!(
                        "{bot_name}: {win} defeated {lose} and won {wager} points!"
                    ))),
                    Err(e) => Some(PointsCommandResult::Reply(format!("{bot_name}: {e}"))),
                }
            }
            "!redeem" => {
                let query: String = parts.collect::<Vec<_>>().join(" ");
                if query.trim().is_empty() {
                    return Some(PointsCommandResult::Reply(format!(
                        "{bot_name}: Usage: !redeem <sound name> ({redeem_cost} pts)"
                    )));
                }
                if !self.spend(user, redeem_cost) {
                    let bal = self.balance(user);
                    return Some(PointsCommandResult::Reply(format!(
                        "{bot_name}: @{user} needs {redeem_cost} pts to redeem '{query}' (have {bal})."
                    )));
                }
                Some(PointsCommandResult::RedeemSound {
                    user: user.to_string(),
                    query: query.clone(),
                    reply: format!("{bot_name}: @{user} redeemed '{query}' for {redeem_cost} pts!"),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_command_variables_and_cooldown() {
        let mut cfg = BotConfig::default();
        let mut eng = BotEngine::default();
        let t0 = Instant::now();
        let ctx = BotContext { user: "Alice", uptime_str: "01:23:45", game: "Valorant" };

        let r1 = eng.handle_chat(&mut cfg, &[], "!uptime", &ctx, t0).unwrap();
        assert!(r1.contains("Valorant") && r1.contains("01:23:45") && r1.contains("1 times"));
        // Within cooldown -> None
        assert!(eng.handle_chat(&mut cfg, &[], "!uptime", &ctx, t0 + Duration::from_secs(2)).is_none());
        // After cooldown -> count 2
        let r2 = eng
            .handle_chat(&mut cfg, &[], "!uptime", &ctx, t0 + Duration::from_secs(12))
            .unwrap();
        assert!(r2.contains("2 times"));
    }

    #[test]
    fn bot_timer_respects_min_chat_lines() {
        let mut cfg = BotConfig::default();
        cfg.timers[0].enabled = true;
        cfg.timers[0].min_chat_lines = 2;
        let mut eng = BotEngine::default();
        let t0 = Instant::now();
        let ctx = BotContext { user: "Bob", uptime_str: "00:05:00", game: "Rust" };

        assert!(eng.poll_timers(&cfg, t0).is_empty());
        eng.handle_chat(&mut cfg, &[], "hi", &ctx, t0);
        assert!(eng.poll_timers(&cfg, t0).is_empty());
        eng.handle_chat(&mut cfg, &[], "hello", &ctx, t0);
        assert_eq!(eng.poll_timers(&cfg, t0).len(), 1);
    }

    #[test]
    fn giveaway_collects_unique_and_draws_winner() {
        let mut g = GiveawayManager::default();
        g.open_entries();
        assert!(g.handle_chat("Alice", &[ChatBadge::Subscriber], "!join"));
        assert!(!g.handle_chat("Alice", &[ChatBadge::Subscriber], "!join"));
        assert!(g.handle_chat("Bob", &[], "!join"));
        assert_eq!(g.entrants.len(), 2);
        let picked = g.draw_winner();
        assert!(picked.is_some());
    }

    #[test]
    fn resolved_bot_name_enforces_ox_suffix() {
        let mut cfg = BotConfig {
            bot_name_prefix: "".into(),
            ..Default::default()
        };
        assert_eq!(cfg.resolved_bot_name(), "StreamOx");

        cfg.bot_name_prefix = "Tomi".into();
        assert_eq!(cfg.resolved_bot_name(), "TomiOx");

        cfg.bot_name_prefix = "nightox".into();
        assert_eq!(cfg.resolved_bot_name(), "NightOx");

        cfg.bot_name_prefix = "My Bot!!".into();
        assert_eq!(cfg.resolved_bot_name(), "MyBotOx");

        cfg.bot_name_prefix = "Ox".into();
        assert_eq!(cfg.resolved_bot_name(), "StreamOx");

        cfg.bot_name_prefix = "PixelOXox".into();
        assert_eq!(cfg.resolved_bot_name(), "PixelOx");
    }

    #[test]
    fn poll_deduplicates_votes_across_platforms() {
        let mut poll = LivePoll::default();
        assert!(poll.start("Next game?".into(), vec!["CS2".into(), "Valorant".into(), "Minecraft".into()], 60));

        assert!(poll.handle_vote("Alice", ChatPlatform::Twitch, "!1"));
        // Same user voting again from Kick or YouTube is ignored!
        assert!(!poll.handle_vote("alice", ChatPlatform::Kick, "!2"));
        assert!(!poll.handle_vote("ALICE", ChatPlatform::YouTube, "!3"));
        assert!(poll.handle_vote("Bob", ChatPlatform::Kick, "!2"));
        assert!(poll.handle_vote("Charlie", ChatPlatform::YouTube, "!2"));

        assert_eq!(poll.total_votes(), 3);
        assert_eq!(poll.options[0].votes, 1);
        assert_eq!(poll.options[1].votes, 2);
        let (winner, total) = poll.finish().unwrap();
        assert_eq!(winner, "Valorant");
        assert_eq!(total, 3);
    }

    #[test]
    fn channel_points_accrual_duel_and_leaderboard() {
        let mut pts = PointsStore::default();
        pts.award_chat("Alice", 100);
        pts.award_chat("Bob", 100);
        pts.award_chat("Charlie", 250);
        assert_eq!(pts.balance("alice"), 100);

        let top = pts.leaderboard(2);
        assert_eq!(top[0], ("charlie".into(), 250));

        let res = pts.duel("Alice", "Bob", 40);
        assert!(res.is_ok());
        // Total conserved across the two players
        assert_eq!(pts.balance("alice") + pts.balance("bob"), 200);
        assert!(pts.balance("alice") == 140 || pts.balance("bob") == 140);

        // Redeem deducts cost
        match pts.handle_command("Charlie", "!redeem Airhorn", "TomiOx", 50) {
            Some(PointsCommandResult::RedeemSound { query, reply, .. }) => {
                assert_eq!(query, "Airhorn");
                assert!(reply.contains("TomiOx"));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(pts.balance("charlie"), 200);
    }
}
