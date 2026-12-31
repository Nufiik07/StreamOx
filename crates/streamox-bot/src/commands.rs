// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Nightbot / StreamElements-grade Custom Commands Engine (`commands.toml`).
//! Supports aliases, role levels, global + per-user cooldowns, points cost, and rich `$(...)` variables.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use streamox_core::ChatBadge;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoleLevel {
    #[default]
    Everyone,
    Subscriber,
    Vip,
    Moderator,
    Broadcaster,
}

impl RoleLevel {
    pub fn label(self) -> &'static str {
        match self {
            RoleLevel::Everyone => "Everyone",
            RoleLevel::Subscriber => "Subscriber",
            RoleLevel::Vip => "VIP",
            RoleLevel::Moderator => "Moderator",
            RoleLevel::Broadcaster => "Broadcaster",
        }
    }

    pub fn all() -> [RoleLevel; 5] {
        [
            RoleLevel::Everyone,
            RoleLevel::Subscriber,
            RoleLevel::Vip,
            RoleLevel::Moderator,
            RoleLevel::Broadcaster,
        ]
    }

    pub fn allows(self, badges: &[ChatBadge], is_local_vip: bool) -> bool {
        let is_host = badges.contains(&ChatBadge::Broadcaster);
        let is_mod = is_host || badges.contains(&ChatBadge::Moderator);
        let is_vip = is_mod || badges.contains(&ChatBadge::Vip) || is_local_vip;
        let is_sub = is_vip || badges.contains(&ChatBadge::Subscriber);
        match self {
            RoleLevel::Everyone => true,
            RoleLevel::Subscriber => is_sub,
            RoleLevel::Vip => is_vip,
            RoleLevel::Moderator => is_mod,
            RoleLevel::Broadcaster => is_host,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomCommand {
    pub trigger: String,
    pub aliases: Vec<String>,
    pub response: String,
    pub role: RoleLevel,
    pub global_cooldown_secs: u64,
    pub user_cooldown_secs: u64,
    pub points_cost: u64,
    pub enabled: bool,
    pub count: u64,
}

impl Default for CustomCommand {
    fn default() -> Self {
        Self {
            trigger: "!cmd".into(),
            aliases: Vec::new(),
            response: "Hello $(user)!".into(),
            role: RoleLevel::Everyone,
            global_cooldown_secs: 5,
            user_cooldown_secs: 15,
            points_cost: 0,
            enabled: true,
            count: 0,
        }
    }
}

impl CustomCommand {
    pub fn matches_trigger(&self, word: &str) -> bool {
        if self.trigger.trim().eq_ignore_ascii_case(word) {
            return true;
        }
        self.aliases
            .iter()
            .any(|a| !a.trim().is_empty() && a.trim().eq_ignore_ascii_case(word))
    }

    pub fn aliases_csv(&self) -> String {
        self.aliases.join(", ")
    }

    pub fn set_aliases_csv(&mut self, csv: &str) {
        self.aliases = csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CommandsStore {
    pub commands: Vec<CustomCommand>,
}

impl CommandsStore {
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

    /// Loads clean editable starter templates (`!discord`, `!pc`, `!uptime`, `!lurk`, `!so`, `!deaths`)
    /// without duplicating any existing triggers.
    pub fn load_starter_pack(&mut self) -> usize {
        let starters = vec![
            CustomCommand {
                trigger: "!discord".into(),
                aliases: vec!["!dc".into(), "!server".into()],
                response: "Hey $(user)! Join our Discord community: https://discord.gg/yourserver".into(),
                role: RoleLevel::Everyone,
                global_cooldown_secs: 15,
                user_cooldown_secs: 30,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
            CustomCommand {
                trigger: "!pc".into(),
                aliases: vec!["!specs".into()],
                response: "$(user) Streaming with StreamOx (Pure Native Rust Studio) — edit !pc with your rig!".into(),
                role: RoleLevel::Everyone,
                global_cooldown_secs: 15,
                user_cooldown_secs: 30,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
            CustomCommand {
                trigger: "!uptime".into(),
                aliases: vec![],
                response: "Live playing $(game) for $(uptime) (streak: $(streak) days)!".into(),
                role: RoleLevel::Everyone,
                global_cooldown_secs: 10,
                user_cooldown_secs: 20,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
            CustomCommand {
                trigger: "!lurk".into(),
                aliases: vec![],
                response: "Thanks for the lurk, $(user)! Grab a drink and enjoy $(game).".into(),
                role: RoleLevel::Everyone,
                global_cooldown_secs: 5,
                user_cooldown_secs: 60,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
            CustomCommand {
                trigger: "!so".into(),
                aliases: vec!["!shoutout".into()],
                response: "Go check out $(touser)! Drop them a follow & show some love!".into(),
                role: RoleLevel::Moderator,
                global_cooldown_secs: 3,
                user_cooldown_secs: 3,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
            CustomCommand {
                trigger: "!deaths".into(),
                aliases: vec!["!rip".into()],
                response: "Deaths in $(game): $(count) — stay strong!".into(),
                role: RoleLevel::Everyone,
                global_cooldown_secs: 5,
                user_cooldown_secs: 10,
                points_cost: 0,
                enabled: true,
                count: 0,
            },
        ];
        let mut added = 0usize;
        for c in starters {
            if !self
                .commands
                .iter()
                .any(|existing| existing.trigger.eq_ignore_ascii_case(&c.trigger))
            {
                self.commands.push(c);
                added += 1;
            }
        }
        added
    }
}

/// Dynamic variable substitution context evaluated per message or timer tick.
#[derive(Debug, Clone)]
pub struct TemplateContext<'a> {
    pub user: &'a str,
    pub touser: &'a str,
    pub game: &'a str,
    pub title: &'a str,
    pub uptime: &'a str,
    pub count: u64,
    pub points: u64,
    pub watchtime: &'a str,
    pub rank: &'a str,
    pub streak: u32,
    pub pet: &'a str,
    pub query: &'a str,
}

impl<'a> Default for TemplateContext<'a> {
    fn default() -> Self {
        Self {
            user: "Viewer",
            touser: "Viewer",
            game: "Just Chatting",
            title: "Live Stream",
            uptime: "Offline",
            count: 0,
            points: 0,
            watchtime: "0m",
            rank: "Newcomer",
            streak: 0,
            pet: "Oxie (Lv.1)",
            query: "",
        }
    }
}

fn next_prng(state: &mut u64) -> u64 {
    if *state == 0 {
        *state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
    }
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 16
}

/// Renders all Nightbot/StreamElements `$(...)` variables and legacy `{...}` tokens.
pub fn render_template(template: &str, ctx: &TemplateContext<'_>, rng_state: &mut u64) -> String {
    let game = if ctx.game.trim().is_empty() {
        "Just Chatting"
    } else {
        ctx.game.trim()
    };
    let title = if ctx.title.trim().is_empty() {
        "Live Stream"
    } else {
        ctx.title.trim()
    };
    let touser = if ctx.touser.trim().is_empty() {
        ctx.user
    } else {
        ctx.touser.trim().trim_start_matches('@')
    };

    let mut out = template
        .replace("$(user)", ctx.user)
        .replace("{user}", ctx.user)
        .replace("$(touser)", touser)
        .replace("$(game)", game)
        .replace("$(category)", game)
        .replace("{game}", game)
        .replace("$(title)", title)
        .replace("$(uptime)", ctx.uptime)
        .replace("{uptime}", ctx.uptime)
        .replace("$(count)", &ctx.count.to_string())
        .replace("{count}", &ctx.count.to_string())
        .replace("$(points)", &ctx.points.to_string())
        .replace("$(watchtime)", ctx.watchtime)
        .replace("$(rank)", ctx.rank)
        .replace("$(streak)", &ctx.streak.to_string())
        .replace("$(pet)", ctx.pet)
        .replace("$(url)", ctx.query)
        .replace("$(query)", ctx.query);

    // Resolve any `$(random MIN MAX)` occurrences
    while let Some(start) = out.find("$(random ") {
        let Some(end_rel) = out[start..].find(')') else {
            break;
        };
        let end = start + end_rel;
        let inner = out[start + "$(random ".len()..end].trim();
        let nums: Vec<i64> = inner
            .split_whitespace()
            .filter_map(|p| p.parse::<i64>().ok())
            .collect();
        let replacement = if nums.len() >= 2 {
            let lo = nums[0].min(nums[1]);
            let hi = nums[0].max(nums[1]);
            let span = (hi - lo).unsigned_abs().saturating_add(1);
            let pick = if span == 0 {
                lo
            } else {
                lo.saturating_add((next_prng(rng_state) % span) as i64)
            };
            pick.to_string()
        } else {
            ((next_prng(rng_state) % 100) + 1).to_string()
        };
        out.replace_range(start..=end, &replacement);
    }

    out
}

pub struct CommandEngine {
    global_cd: HashMap<String, Instant>,
    user_cd: HashMap<(String, String), Instant>,
    rng_state: u64,
}

impl Default for CommandEngine {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xCAFE_1337);
        Self {
            global_cd: HashMap::new(),
            user_cd: HashMap::new(),
            rng_state: seed,
        }
    }
}

impl CommandEngine {
    /// Evaluates an incoming chat command against `CommandsStore`.
    /// Also supports mod counter adjustments: `!deaths reset` and `!deaths set 10`.
    pub fn execute<F>(
        &mut self,
        store: &mut CommandsStore,
        badges: &[ChatBadge],
        is_local_vip: bool,
        text: &str,
        base_ctx: &TemplateContext<'_>,
        now: Instant,
        mut spend_points: F,
    ) -> Option<String>
    where
        F: FnMut(&str, u64) -> bool,
    {
        let trimmed = text.trim();
        let mut split = trimmed.splitn(2, char::is_whitespace);
        let first_word = split.next()?;
        if !first_word.starts_with('!') {
            return None;
        }
        let rest = split.next().unwrap_or("").trim();

        let cmd = store
            .commands
            .iter_mut()
            .find(|c| c.enabled && c.matches_trigger(first_word))?;

        // Mod counter reset / set helper (`!cmd reset` / `!cmd set 10`)
        if RoleLevel::Moderator.allows(badges, is_local_vip) && !rest.is_empty() {
            let mut rparts = rest.split_whitespace();
            let sub = rparts.next().unwrap_or("").to_lowercase();
            if sub == "reset" {
                cmd.count = 0;
                return Some(format!("{} counter reset to 0.", cmd.trigger));
            }
            if sub == "set" {
                if let Some(val) = rparts.next().and_then(|s| s.parse::<u64>().ok()) {
                    cmd.count = val;
                    return Some(format!("{} counter set to {}.", cmd.trigger, cmd.count));
                }
            }
        }

        if !cmd.role.allows(badges, is_local_vip) {
            return None;
        }

        let key = cmd.trigger.to_lowercase();
        let user_key = base_ctx.user.to_lowercase();
        let bypass_cd = RoleLevel::Moderator.allows(badges, is_local_vip);
        if !bypass_cd {
            if let Some(&prev) = self.global_cd.get(&key) {
                if now.saturating_duration_since(prev) < Duration::from_secs(cmd.global_cooldown_secs) {
                    return None;
                }
            }
            if let Some(&prev_u) = self.user_cd.get(&(key.clone(), user_key.clone())) {
                if now.saturating_duration_since(prev_u) < Duration::from_secs(cmd.user_cooldown_secs) {
                    return None;
                }
            }
        }

        if cmd.points_cost > 0 && !spend_points(base_ctx.user, cmd.points_cost) {
            return Some(format!(
                "@{} You need {} pts to use {}.",
                base_ctx.user, cmd.points_cost, cmd.trigger
            ));
        }

        if cmd.response.contains("$(count)") || cmd.response.contains("{count}") {
            cmd.count = cmd.count.saturating_add(1);
        } else {
            cmd.count = cmd.count.saturating_add(1);
        }
        self.global_cd.insert(key.clone(), now);
        self.user_cd.insert((key, user_key), now);

        let touser = rest
            .split_whitespace()
            .next()
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('@'))
            .unwrap_or(base_ctx.user);

        let ctx = TemplateContext {
            touser,
            count: cmd.count,
            query: rest,
            ..*base_ctx
        };
        Some(render_template(&cmd.response, &ctx, &mut self.rng_state))
    }

    /// Runs a dry-run simulation of a command for the in-app **Test Command** button.
    pub fn test_command(
        &mut self,
        cmd: &CustomCommand,
        sample_args: &str,
        base_ctx: &TemplateContext<'_>,
    ) -> String {
        let touser = sample_args
            .split_whitespace()
            .next()
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('@'))
            .unwrap_or(base_ctx.user);
        let ctx = TemplateContext {
            touser,
            count: cmd.count + 1,
            query: sample_args.trim(),
            ..*base_ctx
        };
        render_template(&cmd.response, &ctx, &mut self.rng_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_variables_counter_reset_set_and_random() {
        let mut store = CommandsStore::default();
        store.commands.push(CustomCommand {
            trigger: "!deaths".into(),
            aliases: vec!["!rip".into()],
            response: "$(user) -> $(touser) | $(game) | $(uptime) | #$(count) | $(points) pts | roll=$(random 1 100)".into(),
            role: RoleLevel::Everyone,
            global_cooldown_secs: 0,
            user_cooldown_secs: 0,
            points_cost: 0,
            enabled: true,
            count: 0,
        });
        let mut eng = CommandEngine::default();
        let t0 = Instant::now();
        let ctx = TemplateContext {
            user: "Alice",
            touser: "Alice",
            game: "Elden Ring",
            title: "Boss Run",
            uptime: "1h 24m",
            count: 0,
            points: 450,
            watchtime: "14h 32m",
            rank: "Veteran",
            streak: 7,
            pet: "Oxie (Lv.4)",
            query: "",
        };

        // Trigger via alias + @target
        let out = eng
            .execute(&mut store, &[], false, "!rip @Bob", &ctx, t0, |_, _| true)
            .unwrap();
        assert!(out.contains("Alice -> Bob"));
        assert!(out.contains("Elden Ring"));
        assert!(out.contains("1h 24m"));
        assert!(out.contains("#1"));
        assert!(out.contains("450 pts"));
        let roll_str = out.split("roll=").nth(1).unwrap();
        let roll: i64 = roll_str.parse().unwrap();
        assert!((1..=100).contains(&roll));

        // Mod sets counter to 10
        let set_msg = eng
            .execute(&mut store, &[ChatBadge::Moderator], false, "!deaths set 10", &ctx, t0, |_, _| true)
            .unwrap();
        assert!(set_msg.contains("10"));
        assert_eq!(store.commands[0].count, 10);

        // Next call increments to 11
        let out2 = eng
            .execute(&mut store, &[], false, "!deaths", &ctx, t0, |_, _| true)
            .unwrap();
        assert!(out2.contains("#11"));
        assert!(out2.contains("Alice -> Alice")); // touser falls back to sender

        // Mod resets counter to 0
        let rst_msg = eng
            .execute(&mut store, &[ChatBadge::Broadcaster], false, "!deaths reset", &ctx, t0, |_, _| true)
            .unwrap();
        assert!(rst_msg.contains("0"));
        assert_eq!(store.commands[0].count, 0);
    }

    #[test]
    fn starter_pack_loads_once_without_duplicates() {
        let mut store = CommandsStore::default();
        assert!(store.commands.is_empty());
        let added = store.load_starter_pack();
        assert_eq!(added, 6);
        assert_eq!(store.load_starter_pack(), 0);
    }
}
