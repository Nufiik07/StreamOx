//! Interactive Stream Pet state & persistence (`pet_state.toml`).
//! Shared across overlay rendering, Dashboard controls, Mobile Remote, and Chat Bot commands.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PetSpecies {
    #[default]
    MiniOx,
    CyberCat,
    ArcticFox,
    PixelDragon,
    SlimeBuddy,
}

impl PetSpecies {
    pub fn label(self) -> &'static str {
        match self {
            PetSpecies::MiniOx => "Mini Ox",
            PetSpecies::CyberCat => "Cyber Cat",
            PetSpecies::ArcticFox => "Arctic Fox",
            PetSpecies::PixelDragon => "Pixel Dragon",
            PetSpecies::SlimeBuddy => "Slime Buddy",
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            PetSpecies::MiniOx => "Oxy",
            PetSpecies::CyberCat => "Pixel",
            PetSpecies::ArcticFox => "Frosty",
            PetSpecies::PixelDragon => "Ember",
            PetSpecies::SlimeBuddy => "Bloop",
        }
    }

    pub fn all() -> [PetSpecies; 5] {
        [
            PetSpecies::MiniOx,
            PetSpecies::CyberCat,
            PetSpecies::ArcticFox,
            PetSpecies::PixelDragon,
            PetSpecies::SlimeBuddy,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PetArtStyle {
    #[default]
    PixelArt,
    CuteDrawn,
}

impl PetArtStyle {
    pub fn label(self) -> &'static str {
        match self {
            PetArtStyle::PixelArt => "Pixel Art (8-Bit)",
            PetArtStyle::CuteDrawn => "Cute Drawn (Vector)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PetArtStyle::PixelArt => "Pixel",
            PetArtStyle::CuteDrawn => "Drawn",
        }
    }

    pub fn all() -> [PetArtStyle; 2] {
        [PetArtStyle::PixelArt, PetArtStyle::CuteDrawn]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetAction {
    Feed,
    Pet,
    Play,
    ToggleSleep,
}

impl PetAction {
    pub fn label(self) -> &'static str {
        match self {
            PetAction::Feed => "Feed",
            PetAction::Pet => "Pet",
            PetAction::Play => "Play",
            PetAction::ToggleSleep => "Sleep / Wake",
        }
    }
}

/// Persisted interactive pet companion state (`pet_state.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetState {
    pub name: String,
    pub species: PetSpecies,
    pub style: PetArtStyle,
    /// 0.0 (starving) .. 100.0 (full)
    pub hunger: f32,
    /// 0.0 (sad) .. 100.0 (ecstatic)
    pub happiness: f32,
    pub level: u32,
    pub xp: u32,
    pub sleeping: bool,
    pub chat_commands_enabled: bool,
    pub chat_cooldown_secs: u64,
    pub total_feeds: u64,
    pub total_pets: u64,
    pub total_plays: u64,
}

impl Default for PetState {
    fn default() -> Self {
        Self {
            name: "Oxy".into(),
            species: PetSpecies::MiniOx,
            style: PetArtStyle::PixelArt,
            hunger: 82.0,
            happiness: 86.0,
            level: 1,
            xp: 0,
            sleeping: false,
            chat_commands_enabled: true,
            chat_cooldown_secs: 15,
            total_feeds: 0,
            total_pets: 0,
            total_plays: 0,
        }
    }
}

impl PetState {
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

    pub fn xp_for_next_level(&self) -> u32 {
        50 + (self.level.saturating_sub(1) * 30)
    }

    /// Grants XP and returns `true` if the pet leveled up.
    pub fn add_xp(&mut self, amount: u32) -> bool {
        self.xp = self.xp.saturating_add(amount);
        let mut leveled = false;
        while self.xp >= self.xp_for_next_level() {
            let need = self.xp_for_next_level();
            self.xp -= need;
            self.level = self.level.saturating_add(1);
            leveled = true;
        }
        leveled
    }

    /// Applies an interaction and returns `(speech_bubble, leveled_up)`.
    pub fn apply_action(&mut self, action: PetAction, actor: Option<&str>) -> (String, bool) {
        match action {
            PetAction::Feed => {
                self.sleeping = false;
                self.hunger = (self.hunger + 24.0).clamp(0.0, 100.0);
                self.happiness = (self.happiness + 8.0).clamp(0.0, 100.0);
                self.total_feeds = self.total_feeds.saturating_add(1);
                let lvl = self.add_xp(15);
                let msg = if lvl {
                    format!("LEVEL {}! Yum!!", self.level)
                } else if let Some(who) = actor {
                    format!("Yum! Thx {who}!")
                } else {
                    "Yum! Tasty snack!".into()
                };
                (msg, lvl)
            }
            PetAction::Pet => {
                self.sleeping = false;
                self.happiness = (self.happiness + 20.0).clamp(0.0, 100.0);
                self.total_pets = self.total_pets.saturating_add(1);
                let lvl = self.add_xp(12);
                let msg = if lvl {
                    format!("LEVEL {}! *happy*", self.level)
                } else {
                    match self.species {
                        PetSpecies::CyberCat => "*happy purr*".into(),
                        PetSpecies::MiniOx => "*happy moo!*".into(),
                        PetSpecies::PixelDragon => "*warm puff*".into(),
                        PetSpecies::ArcticFox => "*tail wag!*".into(),
                        PetSpecies::SlimeBuddy => "*squishy bounce*".into(),
                    }
                };
                (msg, lvl)
            }
            PetAction::Play => {
                self.sleeping = false;
                self.happiness = (self.happiness + 26.0).clamp(0.0, 100.0);
                self.hunger = (self.hunger - 6.0).clamp(0.0, 100.0);
                self.total_plays = self.total_plays.saturating_add(1);
                let lvl = self.add_xp(20);
                let msg = if lvl {
                    format!("LEVEL {}! Woohoo!", self.level)
                } else if let Some(who) = actor {
                    format!("Playtime w/ {who}!")
                } else {
                    "Woohoo! Let's play!".into()
                };
                (msg, lvl)
            }
            PetAction::ToggleSleep => {
                self.sleeping = !self.sleeping;
                if self.sleeping {
                    ("Zzz... nap time".into(), false)
                } else {
                    self.happiness = (self.happiness + 5.0).clamp(0.0, 100.0);
                    ("Good morning!".into(), false)
                }
            }
        }
    }

    /// Celebrates an incoming stream alert (Follow / Sub / Donate / Raid).
    pub fn celebrate_alert(&mut self, reaction: &str) -> bool {
        self.sleeping = false;
        self.happiness = (self.happiness + 12.0).clamp(0.0, 100.0);
        let _ = reaction;
        self.add_xp(10)
    }

    /// Gentle real-time decay (slow enough to feel cozy over a multi-hour stream).
    pub fn tick_decay(&mut self, dt_secs: f32) {
        if dt_secs <= 0.0 {
            return;
        }
        let mins = dt_secs / 60.0;
        if self.sleeping {
            self.hunger = (self.hunger - 0.15 * mins).clamp(0.0, 100.0);
            self.happiness = (self.happiness + 0.35 * mins).clamp(0.0, 100.0);
        } else {
            self.hunger = (self.hunger - 0.45 * mins).clamp(0.0, 100.0);
            self.happiness = (self.happiness - 0.25 * mins).clamp(0.0, 100.0);
        }
    }

    pub fn stats_chat_reply(&self) -> String {
        let mood = if self.sleeping {
            "Sleeping"
        } else if self.hunger < 25.0 {
            "Hungry!"
        } else if self.happiness >= 75.0 {
            "Happy"
        } else {
            "Chill"
        };
        format!(
            "{} ({}) · Lv.{} ({}/{} XP) · Hunger {:.0}% · Mood: {} ({:.0}%)",
            self.name,
            self.species.label(),
            self.level,
            self.xp,
            self.xp_for_next_level(),
            self.hunger,
            mood,
            self.happiness
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pet_feed_pet_play_and_level_up_state_machine() {
        let mut pet = PetState {
            hunger: 40.0,
            happiness: 50.0,
            ..Default::default()
        };
        assert_eq!(pet.level, 1);
        assert_eq!(pet.xp_for_next_level(), 50);

        let (msg1, lvl1) = pet.apply_action(PetAction::Feed, Some("alice"));
        assert!(!lvl1);
        assert!(msg1.contains("alice"));
        assert_eq!(pet.hunger, 64.0);
        assert_eq!(pet.xp, 15);
        assert_eq!(pet.total_feeds, 1);

        let (_, lvl2) = pet.apply_action(PetAction::Play, None);
        assert!(!lvl2);
        assert_eq!(pet.xp, 35);
        assert_eq!(pet.hunger, 58.0);
        assert_eq!(pet.total_plays, 1);

        // Next play grants +20 XP -> 55 XP -> crosses 50 -> Level 2 with 5 XP remaining
        let (msg3, lvl3) = pet.apply_action(PetAction::Play, None);
        assert!(lvl3);
        assert!(msg3.contains("LEVEL 2"));
        assert_eq!(pet.level, 2);
        assert_eq!(pet.xp, 5);
        assert_eq!(pet.xp_for_next_level(), 80);

        // Sleep toggle
        let (sleep_msg, _) = pet.apply_action(PetAction::ToggleSleep, None);
        assert!(pet.sleeping);
        assert!(sleep_msg.contains("Zzz"));
        // Petting wakes it up
        pet.apply_action(PetAction::Pet, None);
        assert!(!pet.sleeping);
        assert_eq!(pet.total_pets, 1);

        // TOML roundtrip
        let raw = toml::to_string_pretty(&pet).unwrap();
        let back: PetState = toml::from_str(&raw).unwrap();
        assert_eq!(pet, back);
    }
}
