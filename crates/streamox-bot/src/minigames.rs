// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Cross-Platform Chat Mini-Games engine (`Chat Race`, `Live Trivia`, `Chat Boss Fight`).
//! Twitch, Kick, and YouTube viewers play together in real time via chat commands and earn
//! local Channel Points automatically.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;
use streamox_core::ChatPlatform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MiniGameKind {
    #[default]
    None,
    ChatRace,
    LiveTrivia,
    ChatBossFight,
}

impl MiniGameKind {
    pub fn label(self) -> &'static str {
        match self {
            MiniGameKind::None => "Off",
            MiniGameKind::ChatRace => "Chat Race",
            MiniGameKind::LiveTrivia => "Live Trivia",
            MiniGameKind::ChatBossFight => "Chat Boss Fight",
        }
    }

    pub fn all_playable() -> [MiniGameKind; 3] {
        [
            MiniGameKind::ChatRace,
            MiniGameKind::LiveTrivia,
            MiniGameKind::ChatBossFight,
        ]
    }
}

/// Editable trivia question persisted in `trivia.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriviaQuestion {
    pub prompt: String,
    pub choices: [String; 4],
    /// `0 = A, 1 = B, 2 = C, 3 = D`
    pub correct_idx: usize,
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriviaPack {
    pub questions: Vec<TriviaQuestion>,
}

impl Default for TriviaPack {
    fn default() -> Self {
        Self {
            questions: vec![
                TriviaQuestion {
                    prompt: "Which engine powers Counter-Strike 2?".into(),
                    choices: ["Unreal 5".into(), "Source 2".into(), "Unity".into(), "Frostbite".into()],
                    correct_idx: 1,
                    category: "Gaming".into(),
                },
                TriviaQuestion {
                    prompt: "What language is StreamOx built in?".into(),
                    choices: ["JavaScript".into(), "Python".into(), "Rust".into(), "C#".into()],
                    correct_idx: 2,
                    category: "Tech".into(),
                },
                TriviaQuestion {
                    prompt: "Which video codec is standard for Twitch 1080p60 RTMP?".into(),
                    choices: ["H.264 (AVC)".into(), "MPEG-2".into(), "ProRes".into(), "MJPEG".into()],
                    correct_idx: 0,
                    category: "Streaming".into(),
                },
                TriviaQuestion {
                    prompt: "How many bits are in 1 byte?".into(),
                    choices: ["4".into(), "8".into(), "16".into(), "32".into()],
                    correct_idx: 1,
                    category: "Tech".into(),
                },
                TriviaQuestion {
                    prompt: "Which game features the map 'Dust II'?".into(),
                    choices: ["VALORANT".into(), "Apex Legends".into(), "Counter-Strike".into(), "Overwatch".into()],
                    correct_idx: 2,
                    category: "Gaming".into(),
                },
                TriviaQuestion {
                    prompt: "What is the standard audio sample rate for RNNoise / broadcast AAC?".into(),
                    choices: ["22.05 kHz".into(), "32 kHz".into(), "48 kHz".into(), "192 kHz".into()],
                    correct_idx: 2,
                    category: "Audio".into(),
                },
                TriviaQuestion {
                    prompt: "Which platform uses the signature neon green #53FC18?".into(),
                    choices: ["Twitch".into(), "Kick".into(), "YouTube".into(), "Rumble".into()],
                    correct_idx: 1,
                    category: "Streaming".into(),
                },
                TriviaQuestion {
                    prompt: "In Minecraft, what ore is needed to craft a Nether Portal?".into(),
                    choices: ["Obsidian".into(), "Bedrock".into(), "Copper".into(), "Redstone".into()],
                    correct_idx: 0,
                    category: "Gaming".into(),
                },
            ],
        }
    }
}

impl TriviaPack {
    pub fn load_or_default(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|p: &Self| !p.questions.is_empty())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

/// One viewer racer in `Chat Race`.
#[derive(Debug, Clone)]
pub struct RaceEntrant {
    pub user: String,
    pub platform: ChatPlatform,
    pub color_hex: String,
    pub progress: f32,
    pub speed: f32,
    pub finished_rank: Option<usize>,
    pub last_boost_at: Option<Instant>,
}

/// Live state for `Chat Race`.
#[derive(Debug, Clone, Default)]
pub struct ChatRaceState {
    pub active: bool,
    pub finished: bool,
    pub remaining_secs: f32,
    pub racers: Vec<RaceEntrant>,
    pub podium: Vec<String>,
    pub rewards_paid: bool,
}

/// Live state for `Live Trivia`.
#[derive(Debug, Clone)]
pub struct LiveTriviaState {
    pub active: bool,
    pub question_idx: usize,
    pub remaining_secs: f32,
    pub reveal_secs: f32,
    pub answers: HashMap<String, usize>,
    pub scores: HashMap<String, u32>,
    pub last_correct_count: usize,
}

impl Default for LiveTriviaState {
    fn default() -> Self {
        Self {
            active: false,
            question_idx: 0,
            remaining_secs: 20.0,
            reveal_secs: 0.0,
            answers: HashMap::new(),
            scores: HashMap::new(),
            last_correct_count: 0,
        }
    }
}

/// Live state for co-op `Chat Boss Fight`.
#[derive(Debug, Clone)]
pub struct BossFightState {
    pub active: bool,
    pub boss_name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub remaining_secs: f32,
    pub victory: Option<bool>,
    pub damage_by_user: HashMap<String, u32>,
    pub last_action_at: HashMap<String, Instant>,
    pub last_hit_flash: f32,
    pub last_event_text: String,
    pub rewards_paid: bool,
}

impl Default for BossFightState {
    fn default() -> Self {
        Self {
            active: false,
            boss_name: "CYBER KRAKEN".into(),
            hp: 1000,
            max_hp: 1000,
            remaining_secs: 90.0,
            victory: None,
            damage_by_user: HashMap::new(),
            last_action_at: HashMap::new(),
            last_hit_flash: 0.0,
            last_event_text: "Type !attack or !heal in chat!".into(),
            rewards_paid: false,
        }
    }
}

/// Outcome returned from `tick` or `on_chat_message` for Channel Points & chat announcements.
#[derive(Debug, Clone, Default)]
pub struct MiniGameStepOutcome {
    pub point_rewards: Vec<(String, u64)>,
    pub announcement: Option<String>,
}

const RACER_COLORS: &[&str] = &[
    "#3B82F6", "#53FC18", "#EF4444", "#F59E0B", "#A855F7", "#06B6D4", "#EC4899", "#10B981",
];

fn deterministic_hash(s: &str) -> usize {
    s.bytes().fold(5381usize, |acc, b| acc.wrapping_mul(33) ^ (b as usize))
}

/// Unified manager driving all 3 cross-platform chat mini-games.
#[derive(Debug, Clone)]
pub struct MiniGameManager {
    pub active_kind: MiniGameKind,
    pub race: ChatRaceState,
    pub trivia: LiveTriviaState,
    pub trivia_pack: TriviaPack,
    pub boss: BossFightState,
    boss_rotation: usize,
}

impl Default for MiniGameManager {
    fn default() -> Self {
        Self {
            active_kind: MiniGameKind::None,
            race: ChatRaceState::default(),
            trivia: LiveTriviaState::default(),
            trivia_pack: TriviaPack::default(),
            boss: BossFightState::default(),
            boss_rotation: 0,
        }
    }
}

impl MiniGameManager {
    pub fn load_trivia(&mut self, path: &Path) {
        self.trivia_pack = TriviaPack::load_or_default(path);
    }

    pub fn start(&mut self, kind: MiniGameKind) -> Option<String> {
        self.active_kind = kind;
        match kind {
            MiniGameKind::None => {
                self.stop();
                None
            }
            MiniGameKind::ChatRace => {
                self.race = ChatRaceState {
                    active: true,
                    finished: false,
                    remaining_secs: 45.0,
                    racers: Vec::new(),
                    podium: Vec::new(),
                    rewards_paid: false,
                };
                Some("Chat Race started! Type !join to enter and !boost to sprint!".into())
            }
            MiniGameKind::LiveTrivia => {
                let idx = if self.trivia_pack.questions.is_empty() {
                    0
                } else {
                    self.trivia.question_idx % self.trivia_pack.questions.len()
                };
                self.trivia = LiveTriviaState {
                    active: true,
                    question_idx: idx,
                    remaining_secs: 20.0,
                    reveal_secs: 0.0,
                    answers: HashMap::new(),
                    scores: HashMap::new(),
                    last_correct_count: 0,
                };
                Some("Live Trivia started! Answer with !a, !b, !c, or !d in chat!".into())
            }
            MiniGameKind::ChatBossFight => {
                let bosses = [("CYBER KRAKEN", 1000), ("GLITCH DRAGON", 1200), ("LAG GOLEM", 900)];
                let (name, hp) = bosses[self.boss_rotation % bosses.len()];
                self.boss_rotation += 1;
                self.boss = BossFightState {
                    active: true,
                    boss_name: name.into(),
                    hp,
                    max_hp: hp,
                    remaining_secs: 90.0,
                    victory: None,
                    damage_by_user: HashMap::new(),
                    last_action_at: HashMap::new(),
                    last_hit_flash: 0.0,
                    last_event_text: format!("{name} appeared! Type !attack or !heal!"),
                    rewards_paid: false,
                };
                Some(format!(
                    "Boss Fight: {name} ({hp} HP) spawned! Type !attack or !heal in chat!"
                ))
            }
        }
    }

    pub fn stop(&mut self) {
        self.active_kind = MiniGameKind::None;
        self.race.active = false;
        self.trivia.active = false;
        self.boss.active = false;
    }

    pub fn current_trivia_question(&self) -> Option<&TriviaQuestion> {
        self.trivia_pack
            .questions
            .get(self.trivia.question_idx % self.trivia_pack.questions.len().max(1))
    }

    /// Processes an incoming chat message from Twitch, Kick, or YouTube.
    pub fn on_chat_message(
        &mut self,
        user: &str,
        platform: ChatPlatform,
        text: &str,
        now: Instant,
    ) -> MiniGameStepOutcome {
        let mut out = MiniGameStepOutcome::default();
        let trimmed = text.trim();
        let lower = trimmed.to_lowercase();
        let uname = user.trim();
        if uname.is_empty() {
            return out;
        }

        match self.active_kind {
            MiniGameKind::None => {}
            MiniGameKind::ChatRace if self.race.active && !self.race.finished => {
                if lower == "!join" || lower.starts_with("!join ") {
                    if !self.race.racers.iter().any(|r| r.user.eq_ignore_ascii_case(uname))
                        && self.race.racers.len() < 24
                    {
                        let h = deterministic_hash(uname);
                        let color = RACER_COLORS[h % RACER_COLORS.len()].to_string();
                        let base_speed = 0.018 + ((h % 11) as f32) * 0.0014;
                        self.race.racers.push(RaceEntrant {
                            user: uname.to_string(),
                            platform,
                            color_hex: color,
                            progress: 0.02,
                            speed: base_speed,
                            finished_rank: None,
                            last_boost_at: None,
                        });
                    }
                } else if lower == "!boost" || lower.starts_with("!boost ") || lower.contains("gogogo") {
                    if let Some(r) = self
                        .race
                        .racers
                        .iter_mut()
                        .find(|r| r.user.eq_ignore_ascii_case(uname))
                    {
                        let ok = r
                            .last_boost_at
                            .map(|t| now.saturating_duration_since(t).as_secs_f32() >= 3.5)
                            .unwrap_or(true);
                        if ok && r.finished_rank.is_none() {
                            r.last_boost_at = Some(now);
                            r.progress = (r.progress + 0.075).min(1.0);
                            r.speed = (r.speed + 0.008).min(0.065);
                        }
                    }
                }
            }
            MiniGameKind::LiveTrivia if self.trivia.active && self.trivia.reveal_secs <= 0.0 => {
                let choice = match lower.as_str() {
                    "!a" | "a" => Some(0),
                    "!b" | "b" => Some(1),
                    "!c" | "c" => Some(2),
                    "!d" | "d" => Some(3),
                    _ => None,
                };
                if let Some(c) = choice {
                    self.trivia.answers.entry(uname.to_string()).or_insert(c);
                }
            }
            MiniGameKind::ChatBossFight if self.boss.active && self.boss.victory.is_none() => {
                let is_attack = lower == "!attack" || lower.starts_with("!attack ") || lower == "!hit";
                let is_heal = lower == "!heal" || lower.starts_with("!heal ");
                if is_attack || is_heal {
                    let cd_secs = if is_attack { 2.5 } else { 7.0 };
                    let ready = self
                        .boss
                        .last_action_at
                        .get(uname)
                        .map(|t| now.saturating_duration_since(*t).as_secs_f32() >= cd_secs)
                        .unwrap_or(true);
                    if ready {
                        self.boss.last_action_at.insert(uname.to_string(), now);
                        if is_attack {
                            let h = deterministic_hash(&format!("{uname}-{}", self.boss.hp));
                            let dmg = 22 + (h % 28) as i32;
                            self.boss.hp = (self.boss.hp - dmg).max(0);
                            *self.boss.damage_by_user.entry(uname.to_string()).or_insert(0) +=
                                dmg as u32;
                            self.boss.last_hit_flash = 1.0;
                            self.boss.last_event_text = format!("{uname} hit for {dmg} DMG!");
                            if self.boss.hp == 0 {
                                self.boss.victory = Some(true);
                                self.boss.rewards_paid = true;
                                self.boss.last_event_text =
                                    format!("VICTORY! {} defeated!", self.boss.boss_name);
                                let mut attackers: Vec<(String, u32)> = self
                                    .boss
                                    .damage_by_user
                                    .iter()
                                    .map(|(u, d)| (u.clone(), *d))
                                    .collect();
                                attackers.sort_by_key(|a| std::cmp::Reverse(a.1));
                                for (idx, (u, _)) in attackers.iter().take(10).enumerate() {
                                    let pts = if idx == 0 { 200 } else { 80 };
                                    out.point_rewards.push((u.clone(), pts));
                                }
                                let mvp = attackers
                                    .first()
                                    .map(|(u, d)| format!(" MVP: {u} ({d} DMG)"))
                                    .unwrap_or_default();
                                out.announcement = Some(format!(
                                    "BOSS DEFEATED! {} fell!{mvp} (+80–200 pts)",
                                    self.boss.boss_name
                                ));
                            }
                        } else {
                            self.boss.remaining_secs = (self.boss.remaining_secs + 4.0).min(120.0);
                            self.boss.last_event_text =
                                format!("{uname} cast !heal (+4s team timer!)");
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Advances active mini-game physics, timers, and round transitions at 60 FPS.
    pub fn tick(&mut self, dt: f32) -> MiniGameStepOutcome {
        let mut out = MiniGameStepOutcome::default();
        if dt <= 0.0 {
            return out;
        }
        match self.active_kind {
            MiniGameKind::None => {}
            MiniGameKind::ChatRace if self.race.active && !self.race.finished => {
                self.race.remaining_secs = (self.race.remaining_secs - dt).max(0.0);
                let mut next_rank = self.race.podium.len() + 1;
                for r in &mut self.race.racers {
                    if r.finished_rank.is_some() {
                        continue;
                    }
                    r.progress = (r.progress + r.speed * dt).min(1.0);
                    // Gentle speed decay after boost
                    r.speed = (r.speed - 0.002 * dt).max(0.015);
                    if r.progress >= 1.0 {
                        r.finished_rank = Some(next_rank);
                        self.race.podium.push(r.user.clone());
                        next_rank += 1;
                    }
                }
                let all_done = !self.race.racers.is_empty()
                    && (self.race.podium.len() >= 3.min(self.race.racers.len()));
                if all_done || self.race.remaining_secs <= 0.0 {
                    self.race.finished = true;
                    if !self.race.rewards_paid {
                        self.race.rewards_paid = true;
                        // Fill remaining podium slots by progress if timer ended
                        if self.race.podium.len() < 3 {
                            let mut rem: Vec<&RaceEntrant> = self
                                .race
                                .racers
                                .iter()
                                .filter(|r| !self.race.podium.contains(&r.user))
                                .collect();
                            rem.sort_by(|a, b| {
                                b.progress
                                    .partial_cmp(&a.progress)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            });
                            for r in rem {
                                if self.race.podium.len() >= 3 {
                                    break;
                                }
                                self.race.podium.push(r.user.clone());
                            }
                        }
                        let prizes = [150u64, 100, 50];
                        for (i, winner) in self.race.podium.iter().take(3).enumerate() {
                            out.point_rewards.push((winner.clone(), prizes[i]));
                        }
                        if !self.race.podium.is_empty() {
                            out.announcement = Some(format!(
                                "Chat Race finished! Podium: {} (+150/100/50 pts)",
                                self.race.podium.join(" | ")
                            ));
                        }
                    }
                }
            }
            MiniGameKind::LiveTrivia if self.trivia.active => {
                if self.trivia.reveal_secs > 0.0 {
                    self.trivia.reveal_secs = (self.trivia.reveal_secs - dt).max(0.0);
                    if self.trivia.reveal_secs <= 0.0 && !self.trivia_pack.questions.is_empty() {
                        self.trivia.question_idx =
                            (self.trivia.question_idx + 1) % self.trivia_pack.questions.len();
                        self.trivia.remaining_secs = 20.0;
                        self.trivia.answers.clear();
                    }
                } else {
                    self.trivia.remaining_secs = (self.trivia.remaining_secs - dt).max(0.0);
                    if self.trivia.remaining_secs <= 0.0 {
                        let correct = self
                            .current_trivia_question()
                            .map(|q| q.correct_idx)
                            .unwrap_or(0);
                        let mut winners = Vec::new();
                        for (u, &ans) in &self.trivia.answers {
                            if ans == correct {
                                *self.trivia.scores.entry(u.clone()).or_insert(0) += 1;
                                winners.push(u.clone());
                                out.point_rewards.push((u.clone(), 75));
                            }
                        }
                        self.trivia.last_correct_count = winners.len();
                        self.trivia.reveal_secs = 6.0;
                        let letter = ["A", "B", "C", "D"][correct.min(3)];
                        out.announcement = Some(format!(
                            "Trivia time's up! Correct answer: {letter} ({} viewer(s) scored +75 pts)",
                            winners.len()
                        ));
                    }
                }
            }
            MiniGameKind::ChatBossFight if self.boss.active => {
                self.boss.last_hit_flash = (self.boss.last_hit_flash - dt * 3.5).max(0.0);
                if self.boss.victory.is_none() {
                    self.boss.remaining_secs = (self.boss.remaining_secs - dt).max(0.0);
                    if self.boss.remaining_secs <= 0.0 {
                        self.boss.victory = Some(false);
                        self.boss.last_event_text =
                            format!("{} escaped with {} HP left!", self.boss.boss_name, self.boss.hp);
                        out.announcement = Some(self.boss.last_event_text.clone());
                    }
                }
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn chat_race_join_boost_finish_and_podium_rewards() {
        let mut mg = MiniGameManager::default();
        mg.start(MiniGameKind::ChatRace);
        let t0 = Instant::now();
        mg.on_chat_message("Alice", ChatPlatform::Twitch, "!join", t0);
        mg.on_chat_message("Bob", ChatPlatform::Kick, "!join", t0);
        mg.on_chat_message("Cara", ChatPlatform::YouTube, "!join", t0);
        assert_eq!(mg.race.racers.len(), 3);

        // Alice boosts ahead
        mg.on_chat_message("Alice", ChatPlatform::Twitch, "!boost", t0 + Duration::from_secs(4));
        assert!(mg.race.racers[0].progress > mg.race.racers[1].progress);

        // Advance simulation until race finishes
        let mut rewards = Vec::new();
        for _ in 0..800 {
            let step = mg.tick(0.1);
            rewards.extend(step.point_rewards);
            if mg.race.finished {
                break;
            }
        }
        assert!(mg.race.finished);
        assert_eq!(mg.race.podium.len(), 3);
        assert_eq!(rewards.len(), 3);
        assert_eq!(rewards[0].1, 150);
    }

    #[test]
    fn live_trivia_collects_answers_and_awards_correct_viewers() {
        let mut mg = MiniGameManager::default();
        mg.start(MiniGameKind::LiveTrivia);
        let t0 = Instant::now();
        let correct = mg.current_trivia_question().unwrap().correct_idx;
        let correct_cmd = ["!a", "!b", "!c", "!d"][correct];
        let wrong_cmd = ["!a", "!b", "!c", "!d"][(correct + 1) % 4];

        mg.on_chat_message("WinnerOne", ChatPlatform::Twitch, correct_cmd, t0);
        mg.on_chat_message("WrongOne", ChatPlatform::Kick, wrong_cmd, t0);

        let outcome = mg.tick(25.0);
        assert_eq!(mg.trivia.last_correct_count, 1);
        assert_eq!(outcome.point_rewards, vec![("WinnerOne".to_string(), 75)]);
        assert_eq!(mg.trivia.scores.get("WinnerOne"), Some(&1));
    }

    #[test]
    fn chat_boss_fight_coop_damage_heal_and_victory_rewards() {
        let mut mg = MiniGameManager::default();
        mg.start(MiniGameKind::ChatBossFight);
        mg.boss.hp = 60;
        let mut t = Instant::now();
        let initial_timer = mg.boss.remaining_secs;
        mg.on_chat_message("Healer", ChatPlatform::YouTube, "!heal", t);
        assert!(mg.boss.remaining_secs > initial_timer);

        let mut victory_rewards = Vec::new();
        for _ in 0..5 {
            t += Duration::from_secs(4);
            let res = mg.on_chat_message("Striker", ChatPlatform::Twitch, "!attack", t);
            victory_rewards.extend(res.point_rewards);
            if mg.boss.victory == Some(true) {
                break;
            }
        }
        assert_eq!(mg.boss.victory, Some(true));
        assert_eq!(mg.boss.hp, 0);
        assert!(!victory_rewards.is_empty());
        assert_eq!(victory_rewards[0].0, "Striker");
    }
}
