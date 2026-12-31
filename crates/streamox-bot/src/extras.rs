// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Built-in Streamer Utilities (`!so`, `!title`, `!game`, `!uptime`, `!lurk`, `!commands`, `!permit`),
//! Quote System (`quotes.toml`), Unified Loyalty/Watchtime/Ranks (`loyalty.json`), and Points Chat Games
//! (`!gamble`, `!slots`, `!duel` + `!accept`, `!8ball`, `!coinflip`).

use crate::commands::RoleLevel;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use streamox_core::ChatBadge;

// ============================================================================
// Quote System (`quotes.toml`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuoteItem {
    pub id: u64,
    pub text: String,
    pub added_by: String,
    pub date: String,
    pub game: String,
}

impl Default for QuoteItem {
    fn default() -> Self {
        Self {
            id: 1,
            text: String::new(),
            added_by: "Streamer".into(),
            date: Local::now().format("%Y-%m-%d").to_string(),
            game: "Just Chatting".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuoteStore {
    pub next_id: u64,
    pub quotes: Vec<QuoteItem>,
}

impl Default for QuoteStore {
    fn default() -> Self {
        Self {
            next_id: 1,
            quotes: Vec::new(),
        }
    }
}

impl QuoteStore {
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

    pub fn add_quote(&mut self, text: &str, added_by: &str, game: &str) -> Option<QuoteItem> {
        let clean = text.trim();
        if clean.is_empty() {
            return None;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let item = QuoteItem {
            id,
            text: clean.to_string(),
            added_by: added_by.to_string(),
            date: Local::now().format("%Y-%m-%d").to_string(),
            game: if game.trim().is_empty() {
                "Just Chatting".into()
            } else {
                game.trim().to_string()
            },
        };
        self.quotes.push(item.clone());
        Some(item)
    }

    pub fn get_by_id(&self, id: u64) -> Option<&QuoteItem> {
        self.quotes.iter().find(|q| q.id == id)
    }

    pub fn get_random(&self, seed: u64) -> Option<&QuoteItem> {
        if self.quotes.is_empty() {
            return None;
        }
        let idx = (seed as usize) % self.quotes.len();
        self.quotes.get(idx)
    }

    pub fn delete_by_id(&mut self, id: u64) -> bool {
        let before = self.quotes.len();
        self.quotes.retain(|q| q.id != id);
        self.quotes.len() < before
    }

    pub fn format_quote(q: &QuoteItem) -> String {
        format!("Quote #{}: \"{}\" — {} [{}]", q.id, q.text, q.game, q.date)
    }

    pub fn handle_command(
        &mut self,
        user: &str,
        badges: &[ChatBadge],
        is_local_vip: bool,
        text: &str,
        game: &str,
        rng_seed: u64,
    ) -> Option<(String, bool)> {
        let trimmed = text.trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let cmd = parts.next()?.to_lowercase();
        let arg = parts.next().unwrap_or("").trim();
        match cmd.as_str() {
            "!addquote" => {
                if !RoleLevel::Vip.allows(badges, is_local_vip) {
                    return None;
                }
                if arg.is_empty() {
                    return Some(("Usage: !addquote <text>".into(), false));
                }
                let q = self.add_quote(arg, user, game)?;
                Some((format!("Added Quote #{}: \"{}\"", q.id, q.text), true))
            }
            "!delquote" => {
                if !RoleLevel::Moderator.allows(badges, is_local_vip) {
                    return None;
                }
                let Some(id) = arg.trim_start_matches('#').parse::<u64>().ok() else {
                    return Some(("Usage: !delquote <id>".into(), false));
                };
                if self.delete_by_id(id) {
                    Some((format!("Deleted Quote #{id}."), true))
                } else {
                    Some((format!("Quote #{id} not found."), false))
                }
            }
            "!quote" => {
                if self.quotes.is_empty() {
                    return Some(("No quotes saved yet! Mods/VIPs can add one with !addquote.".into(), false));
                }
                let item = if arg.is_empty() {
                    self.get_random(rng_seed)
                } else if let Ok(id) = arg.trim_start_matches('#').parse::<u64>() {
                    self.get_by_id(id)
                } else {
                    let q = arg.to_lowercase();
                    self.quotes.iter().find(|it| it.text.to_lowercase().contains(&q))
                };
                match item {
                    Some(q) => Some((Self::format_quote(q), false)),
                    None => Some((format!("No quote found matching '{arg}'."), false)),
                }
            }
            _ => None,
        }
    }
}

// ============================================================================
// Unified Loyalty, Watchtime & Custom Ranks (`loyalty.json`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RankTier {
    pub name: String,
    pub min_watch_mins: u64,
    pub min_points: u64,
}

impl Default for RankTier {
    fn default() -> Self {
        Self {
            name: "Newcomer".into(),
            min_watch_mins: 0,
            min_points: 0,
        }
    }
}

pub fn default_rank_tiers() -> Vec<RankTier> {
    vec![
        RankTier { name: "Newcomer".into(), min_watch_mins: 0, min_points: 0 },
        RankTier { name: "Regular".into(), min_watch_mins: 60, min_points: 200 },
        RankTier { name: "Veteran".into(), min_watch_mins: 300, min_points: 1000 },
        RankTier { name: "Legend".into(), min_watch_mins: 1200, min_points: 5000 },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ViewerLoyalty {
    pub username: String,
    pub points: u64,
    pub messages: u64,
    pub watch_mins: u64,
    pub local_vip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoyaltyStore {
    pub ranks: Vec<RankTier>,
    pub viewers: HashMap<String, ViewerLoyalty>,
}

impl Default for LoyaltyStore {
    fn default() -> Self {
        Self {
            ranks: default_rank_tiers(),
            viewers: HashMap::new(),
        }
    }
}

impl LoyaltyStore {
    pub fn load_or_default(path: &Path) -> Self {
        let mut store: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if store.ranks.is_empty() {
            store.ranks = default_rank_tiers();
        }
        store
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn key(user: &str) -> String {
        user.trim().trim_start_matches('@').to_lowercase()
    }

    pub fn get(&self, user: &str) -> Option<&ViewerLoyalty> {
        self.viewers.get(&Self::key(user))
    }

    pub fn get_or_create_mut(&mut self, user: &str) -> &mut ViewerLoyalty {
        let k = Self::key(user);
        let display = user.trim().trim_start_matches('@').to_string();
        self.viewers.entry(k).or_insert_with(|| ViewerLoyalty {
            username: display,
            ..Default::default()
        })
    }

    pub fn is_local_vip(&self, user: &str) -> bool {
        self.get(user).map(|v| v.local_vip).unwrap_or(false)
    }

    pub fn points(&self, user: &str) -> u64 {
        self.get(user).map(|v| v.points).unwrap_or(0)
    }

    pub fn watch_mins(&self, user: &str) -> u64 {
        self.get(user).map(|v| v.watch_mins).unwrap_or(0)
    }

    pub fn record_message(&mut self, user: &str, bonus_points: u64) {
        let k = Self::key(user);
        if k.is_empty() {
            return;
        }
        let v = self.get_or_create_mut(user);
        v.messages = v.messages.saturating_add(1);
        v.points = v.points.saturating_add(bonus_points);
    }

    pub fn add_watch_minute(&mut self, user: &str, bonus_points: u64) {
        let k = Self::key(user);
        if k.is_empty() {
            return;
        }
        let v = self.get_or_create_mut(user);
        v.watch_mins = v.watch_mins.saturating_add(1);
        v.points = v.points.saturating_add(bonus_points);
    }

    pub fn add_points(&mut self, user: &str, amount: u64) -> u64 {
        let v = self.get_or_create_mut(user);
        v.points = v.points.saturating_add(amount);
        v.points
    }

    /// Checked point deduction; returns `false` if balance < cost (never underflows).
    pub fn spend_points(&mut self, user: &str, cost: u64) -> bool {
        if cost == 0 {
            return true;
        }
        let k = Self::key(user);
        let Some(v) = self.viewers.get_mut(&k) else {
            return false;
        };
        if let Some(rem) = v.points.checked_sub(cost) {
            v.points = rem;
            true
        } else {
            false
        }
    }

    /// Computes the highest unlocked loyalty rank for `user`.
    pub fn rank_for(&self, user: &str) -> String {
        let (mins, pts) = self
            .get(user)
            .map(|v| (v.watch_mins, v.points))
            .unwrap_or((0, 0));
        let mut best = self
            .ranks
            .first()
            .map(|r| r.name.as_str())
            .unwrap_or("Newcomer");
        for tier in &self.ranks {
            if mins >= tier.min_watch_mins && pts >= tier.min_points {
                best = tier.name.as_str();
            }
        }
        best.to_string()
    }

    pub fn format_watchtime(mins: u64) -> String {
        let h = mins / 60;
        let m = mins % 60;
        if h > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{m}m")
        }
    }

    pub fn leaderboard(&self, top_n: usize) -> Vec<ViewerLoyalty> {
        let mut list: Vec<ViewerLoyalty> = self.viewers.values().cloned().collect();
        list.sort_by(|a, b| b.points.cmp(&a.points).then_with(|| a.username.cmp(&b.username)));
        list.truncate(top_n);
        list
    }
}

// ============================================================================
// Fun Channel-Points Chat Games (`!gamble`, `!slots`, `!duel`+`!accept`, `!8ball`, `!coinflip`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FunGamesConfig {
    pub gamble_enabled: bool,
    pub slots_enabled: bool,
    pub duel_enabled: bool,
    pub eightball_enabled: bool,
    pub coinflip_enabled: bool,
    pub cooldown_secs: u64,
    pub min_bet: u64,
    pub max_bet: u64,
}

impl Default for FunGamesConfig {
    fn default() -> Self {
        Self {
            gamble_enabled: true,
            slots_enabled: true,
            duel_enabled: true,
            eightball_enabled: true,
            coinflip_enabled: true,
            cooldown_secs: 15,
            min_bet: 10,
            max_bet: 50_000,
        }
    }
}

#[derive(Debug, Clone)]
struct PendingDuel {
    challenger: String,
    target: String,
    wager: u64,
    expires_at: Instant,
}

pub struct FunGamesEngine {
    user_cd: HashMap<String, Instant>,
    pending_duels: HashMap<String, PendingDuel>,
    rng_state: u64,
}

impl Default for FunGamesEngine {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xB075_7777);
        Self {
            user_cd: HashMap::new(),
            pending_duels: HashMap::new(),
            rng_state: seed,
        }
    }
}

impl FunGamesEngine {
    pub fn with_seed(seed: u64) -> Self {
        Self {
            user_cd: HashMap::new(),
            pending_duels: HashMap::new(),
            rng_state: seed.max(1),
        }
    }

    pub fn next_rand(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng_state >> 16
    }

    fn parse_bet(raw: &str, balance: u64, cfg: &FunGamesConfig) -> Result<u64, String> {
        let t = raw.trim().to_lowercase();
        if t.is_empty() {
            return Err(format!("Enter a valid bet ({}..{} or 'all').", cfg.min_bet, cfg.max_bet));
        }
        let amount = if t == "all" || t == "max" {
            balance.min(cfg.max_bet)
        } else if t.starts_with('-') {
            return Err("Bet cannot be negative.".into());
        } else {
            t.parse::<u64>()
                .map_err(|_| "Invalid bet amount.".to_string())?
        };
        if amount == 0 || amount < cfg.min_bet {
            return Err(format!("Minimum bet is {} pts.", cfg.min_bet));
        }
        if amount > cfg.max_bet {
            return Err(format!("Maximum bet is {} pts.", cfg.max_bet));
        }
        if amount > balance {
            return Err(format!("You only have {balance} pts."));
        }
        Ok(amount)
    }

    fn check_cd(&mut self, user: &str, cfg: &FunGamesConfig, now: Instant) -> bool {
        let k = LoyaltyStore::key(user);
        if let Some(&prev) = self.user_cd.get(&k) {
            if now.saturating_duration_since(prev) < Duration::from_secs(cfg.cooldown_secs) {
                return false;
            }
        }
        self.user_cd.insert(k, now);
        true
    }

    /// Evaluates `!gamble`, `!slots`, `!duel`, `!accept`, `!8ball`, `!coinflip`.
    /// Returns `Some((reply, loyalty_modified))`.
    pub fn handle_command(
        &mut self,
        cfg: &FunGamesConfig,
        loyalty: &mut LoyaltyStore,
        user: &str,
        text: &str,
        bot_name: &str,
        now: Instant,
    ) -> Option<(String, bool)> {
        let mut parts = text.trim().split_whitespace();
        let cmd = parts.next()?.to_lowercase();

        match cmd.as_str() {
            "!gamble" | "!roulette" if cfg.gamble_enabled => {
                if !self.check_cd(user, cfg, now) {
                    return None;
                }
                let raw = parts.next().unwrap_or("");
                let bal = loyalty.points(user);
                let bet = match Self::parse_bet(raw, bal, cfg) {
                    Ok(v) => v,
                    Err(e) => return Some((format!("{bot_name}: @{user} {e}"), false)),
                };
                if !loyalty.spend_points(user, bet) {
                    return Some((format!("{bot_name}: @{user} Insufficient points."), false));
                }
                let roll = (self.next_rand() % 100) + 1; // 1..=100
                if roll >= 96 {
                    let payout = bet.saturating_mul(3);
                    let new_bal = loyalty.add_points(user, payout);
                    Some((
                        format!("{bot_name}: @{user} rolled {roll} — JACKPOT! Won +{payout} pts (Balance: {new_bal})"),
                        true,
                    ))
                } else if roll >= 51 {
                    let payout = bet.saturating_mul(2);
                    let new_bal = loyalty.add_points(user, payout);
                    Some((
                        format!("{bot_name}: @{user} rolled {roll} and WON +{bet} pts! (Balance: {new_bal})"),
                        true,
                    ))
                } else {
                    let new_bal = loyalty.points(user);
                    Some((
                        format!("{bot_name}: @{user} rolled {roll} and lost {bet} pts. (Balance: {new_bal})"),
                        true,
                    ))
                }
            }
            "!slots" if cfg.slots_enabled => {
                if !self.check_cd(user, cfg, now) {
                    return None;
                }
                let raw = parts.next().unwrap_or("");
                let bal = loyalty.points(user);
                let bet = match Self::parse_bet(raw, bal, cfg) {
                    Ok(v) => v,
                    Err(e) => return Some((format!("{bot_name}: @{user} {e}"), false)),
                };
                if !loyalty.spend_points(user, bet) {
                    return Some((format!("{bot_name}: @{user} Insufficient points."), false));
                }
                const SYMS: [&str; 5] = ["[7]", "[*]", "[@]", "[#]", "[+]"];
                let r1 = (self.next_rand() % SYMS.len() as u64) as usize;
                let r2 = (self.next_rand() % SYMS.len() as u64) as usize;
                let r3 = (self.next_rand() % SYMS.len() as u64) as usize;
                let reels = format!("{} {} {}", SYMS[r1], SYMS[r2], SYMS[r3]);
                if r1 == 0 && r2 == 0 && r3 == 0 {
                    let payout = bet.saturating_mul(5);
                    let nb = loyalty.add_points(user, payout);
                    Some((format!("{bot_name}: @{user} {reels} TRIPLE 7 JACKPOT! +{payout} pts (Bal: {nb})"), true))
                } else if r1 == r2 && r2 == r3 {
                    let payout = bet.saturating_mul(3);
                    let nb = loyalty.add_points(user, payout);
                    Some((format!("{bot_name}: @{user} {reels} TRIPLE MATCH! +{payout} pts (Bal: {nb})"), true))
                } else if r1 == r2 || r2 == r3 || r1 == r3 {
                    let payout = bet.saturating_add(bet / 2);
                    let nb = loyalty.add_points(user, payout);
                    Some((format!("{bot_name}: @{user} {reels} Pair! Returned {payout} pts (Bal: {nb})"), true))
                } else {
                    let nb = loyalty.points(user);
                    Some((format!("{bot_name}: @{user} {reels} No match — lost {bet} pts (Bal: {nb})"), true))
                }
            }
            "!duel" if cfg.duel_enabled => {
                let target = parts.next().unwrap_or("").trim_start_matches('@');
                let raw = parts.next().unwrap_or("");
                if target.is_empty() || LoyaltyStore::key(target) == LoyaltyStore::key(user) {
                    return Some((format!("{bot_name}: Usage: !duel @user <amount>"), false));
                }
                let bet = match Self::parse_bet(raw, loyalty.points(user), cfg) {
                    Ok(v) => v,
                    Err(e) => return Some((format!("{bot_name}: @{user} {e}"), false)),
                };
                if loyalty.points(target) < bet {
                    return Some((
                        format!("{bot_name}: @{target} does not have {bet} pts for this duel."),
                        false,
                    ));
                }
                self.pending_duels.insert(
                    LoyaltyStore::key(target),
                    PendingDuel {
                        challenger: user.to_string(),
                        target: target.to_string(),
                        wager: bet,
                        expires_at: now + Duration::from_secs(60),
                    },
                );
                Some((
                    format!(
                        "{bot_name}: @{target} was challenged by @{user} for {bet} pts! Type !accept within 60s."
                    ),
                    false,
                ))
            }
            "!accept" if cfg.duel_enabled => {
                let key = LoyaltyStore::key(user);
                let Some(duel) = self.pending_duels.remove(&key) else {
                    return None;
                };
                if now > duel.expires_at {
                    return Some((format!("{bot_name}: @{user} That duel challenge expired."), false));
                }
                if loyalty.points(&duel.challenger) < duel.wager || loyalty.points(&duel.target) < duel.wager {
                    return Some((format!("{bot_name}: Duel cancelled — insufficient points."), false));
                }
                let challenger_wins = (self.next_rand() & 1) == 0;
                let (win, lose) = if challenger_wins {
                    (&duel.challenger, &duel.target)
                } else {
                    (&duel.target, &duel.challenger)
                };
                loyalty.spend_points(lose, duel.wager);
                let wbal = loyalty.add_points(win, duel.wager);
                Some((
                    format!("{bot_name}: @{win} defeated @{lose} in a duel and won {} pts! (Bal: {wbal})", duel.wager),
                    true,
                ))
            }
            "!8ball" if cfg.eightball_enabled => {
                if !self.check_cd(user, cfg, now) {
                    return None;
                }
                const ANSWERS: [&str; 10] = [
                    "It is certain.",
                    "Without a doubt!",
                    "Signs point to yes.",
                    "Ask again later.",
                    "Better not tell you now...",
                    "My sources say no.",
                    "Very doubtful.",
                    "100% YES — full send!",
                    "Not a chance.",
                    "Concentrate and ask again.",
                ];
                let idx = (self.next_rand() % ANSWERS.len() as u64) as usize;
                Some((format!("{bot_name}: @{user} [8-Ball] {}", ANSWERS[idx]), false))
            }
            "!coinflip" | "!flip" if cfg.coinflip_enabled => {
                if !self.check_cd(user, cfg, now) {
                    return None;
                }
                let side = if (self.next_rand() & 1) == 0 { "Heads" } else { "Tails" };
                Some((format!("{bot_name}: @{user} flipped a coin -> {side}!"), false))
            }
            _ => None,
        }
    }
}

// ============================================================================
// Streamer & Mod Utilities (`!so`, `!title`, `!game`, `!uptime`, `!lurk`, `!commands`, `!permit`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UtilityAction {
    Reply(String),
    Shoutout {
        username: String,
        chat_reply: String,
        detail: String,
    },
    UpdateTitle {
        title: String,
        reply: String,
    },
    UpdateCategory {
        category: String,
        reply: String,
    },
    PermitUser {
        username: String,
        reply: String,
    },
}

/// Evaluates built-in streamer/mod utilities and loyalty info commands.
#[allow(clippy::too_many_arguments)]
pub fn handle_utility_command(
    user: &str,
    badges: &[ChatBadge],
    is_local_vip: bool,
    text: &str,
    bot_name: &str,
    uptime_str: &str,
    current_game: &str,
    loyalty: &LoyaltyStore,
    enabled_command_triggers: &[String],
) -> Option<UtilityAction> {
    let trimmed = text.trim();
    let mut split = trimmed.splitn(2, char::is_whitespace);
    let cmd = split.next()?.to_lowercase();
    let arg = split.next().unwrap_or("").trim();
    let is_mod = RoleLevel::Moderator.allows(badges, is_local_vip);

    match cmd.as_str() {
        "!so" | "!shoutout" if is_mod => {
            let target = arg.split_whitespace().next().unwrap_or("").trim_start_matches('@');
            if target.is_empty() {
                return Some(UtilityAction::Reply(format!("{bot_name}: Usage: !so @username")));
            }
            Some(UtilityAction::Shoutout {
                username: target.to_string(),
                chat_reply: format!(
                    "{bot_name}: Go check out @{target}! Show them some love and drop a follow!"
                ),
                detail: format!("Shoutout from @{user}! Go drop a follow!"),
            })
        }
        "!title" if is_mod => {
            if arg.is_empty() {
                return Some(UtilityAction::Reply(format!("{bot_name}: Usage: !title <new stream title>")));
            }
            Some(UtilityAction::UpdateTitle {
                title: arg.to_string(),
                reply: format!("{bot_name}: Stream title updated -> \"{arg}\""),
            })
        }
        "!game" | "!cat" | "!category" if is_mod => {
            if arg.is_empty() {
                return Some(UtilityAction::Reply(format!("{bot_name}: Usage: !game <category>")));
            }
            Some(UtilityAction::UpdateCategory {
                category: arg.to_string(),
                reply: format!("{bot_name}: Stream category updated -> {arg}"),
            })
        }
        "!permit" if is_mod => {
            let target = arg.split_whitespace().next().unwrap_or("").trim_start_matches('@');
            if target.is_empty() {
                return Some(UtilityAction::Reply(format!("{bot_name}: Usage: !permit @username")));
            }
            Some(UtilityAction::PermitUser {
                username: target.to_string(),
                reply: format!("{bot_name}: @{target} has been permitted to post links for 60 seconds."),
            })
        }
        "!uptime" => {
            let g = if current_game.trim().is_empty() { "Live" } else { current_game.trim() };
            Some(UtilityAction::Reply(format!("{bot_name}: Live ({g}) for {uptime_str}.")))
        }
        "!lurk" => Some(UtilityAction::Reply(format!(
            "{bot_name}: Thanks for the lurk, @{user}! Enjoy the stream!"
        ))),
        "!unlurk" => Some(UtilityAction::Reply(format!(
            "{bot_name}: Welcome back from the shadows, @{user}!"
        ))),
        "!commands" | "!cmds" => {
            let mut list: Vec<String> = vec![
                "!uptime".into(),
                "!points".into(),
                "!watchtime".into(),
                "!rank".into(),
                "!quote".into(),
                "!gamble".into(),
                "!slots".into(),
                "!8ball".into(),
            ];
            for trig in enabled_command_triggers {
                if !list.iter().any(|x| x.eq_ignore_ascii_case(trig)) {
                    list.push(trig.clone());
                }
            }
            Some(UtilityAction::Reply(format!(
                "{bot_name} Commands: {}",
                list.join(" · ")
            )))
        }
        "!watchtime" => {
            let mins = loyalty.watch_mins(user);
            let wt = LoyaltyStore::format_watchtime(mins);
            Some(UtilityAction::Reply(format!(
                "{bot_name}: @{user} has watched for {wt}."
            )))
        }
        "!rank" => {
            let rank = loyalty.rank_for(user);
            let pts = loyalty.points(user);
            let wt = LoyaltyStore::format_watchtime(loyalty.watch_mins(user));
            Some(UtilityAction::Reply(format!(
                "{bot_name}: @{user} is [{rank}] · {pts} pts · {wt} watchtime."
            )))
        }
        "!points" | "!pts" => {
            let pts = loyalty.points(user);
            Some(UtilityAction::Reply(format!(
                "{bot_name}: @{user} has {pts} points!"
            )))
        }
        "!top" | "!leaderboard" => {
            let top = loyalty.leaderboard(5);
            if top.is_empty() {
                return Some(UtilityAction::Reply(format!(
                    "{bot_name}: Leaderboard is empty — chat to earn points!"
                )));
            }
            let fmt = top
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{}. {} ({})", i + 1, v.username, v.points))
                .collect::<Vec<_>>()
                .join(" · ");
            Some(UtilityAction::Reply(format!("{bot_name} Top Viewers: {fmt}")))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_crud_works() {
        let mut qs = QuoteStore::default();
        let q1 = qs.add_quote("Never give up!", "Mod1", "Valorant").unwrap();
        let q2 = qs.add_quote("Clutch or kick!", "Mod1", "CS2").unwrap();
        assert_eq!(q1.id, 1);
        assert_eq!(q2.id, 2);
        assert_eq!(qs.get_by_id(2).unwrap().text, "Clutch or kick!");
        assert!(qs.get_random(7).is_some());
        assert!(qs.delete_by_id(1));
        assert!(qs.get_by_id(1).is_none());
        assert!(!qs.delete_by_id(999));
    }

    #[test]
    fn gamble_and_slots_checked_balance_math_prevents_negative_or_overflow() {
        let cfg = FunGamesConfig {
            cooldown_secs: 0,
            min_bet: 10,
            max_bet: 10_000,
            ..Default::default()
        };
        let mut loyalty = LoyaltyStore::default();
        loyalty.add_points("alice", 100);
        let mut eng = FunGamesEngine::with_seed(42);
        let t0 = Instant::now();

        // Negative bet rejected, balance untouched
        let (r_neg, mod_neg) = eng.handle_command(&cfg, &mut loyalty, "alice", "!gamble -50", "StreamOx", t0).unwrap();
        assert!(!mod_neg && r_neg.contains("negative"));
        assert_eq!(loyalty.points("alice"), 100);

        // Overflow / huge number rejected
        let (r_ov, mod_ov) = eng.handle_command(&cfg, &mut loyalty, "alice", "!gamble 99999999999999999999999", "StreamOx", t0).unwrap();
        assert!(!mod_ov && r_ov.contains("Invalid"));
        assert_eq!(loyalty.points("alice"), 100);

        // Over balance rejected
        let (r_over, mod_over) = eng.handle_command(&cfg, &mut loyalty, "alice", "!slots 500", "StreamOx", t0).unwrap();
        assert!(!mod_over && r_over.contains("100 pts"));
        assert_eq!(loyalty.points("alice"), 100);

        // Valid bet executes cleanly without underflow
        let (_r_ok, mod_ok) = eng.handle_command(&cfg, &mut loyalty, "alice", "!gamble 50", "StreamOx", t0).unwrap();
        assert!(mod_ok);
        assert!(loyalty.points("alice") <= 250);
    }

    #[test]
    fn loyalty_rank_promotes_cleanly() {
        let mut loyalty = LoyaltyStore::default();
        assert_eq!(loyalty.rank_for("bob"), "Newcomer");
        loyalty.add_points("bob", 250);
        // Not enough watchtime yet -> stays Newcomer
        assert_eq!(loyalty.rank_for("bob"), "Newcomer");
        for _ in 0..60 {
            loyalty.add_watch_minute("bob", 0);
        }
        assert_eq!(loyalty.rank_for("bob"), "Regular");
        loyalty.add_points("bob", 1000);
        for _ in 0..240 {
            loyalty.add_watch_minute("bob", 0);
        }
        assert_eq!(loyalty.rank_for("bob"), "Veteran");
    }
}
