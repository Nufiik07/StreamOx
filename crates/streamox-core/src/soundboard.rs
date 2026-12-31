//! Persistent Soundboard ("StreamOx Blerps") clip configuration (`soundboard.toml`).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SoundCategory {
    #[default]
    Memes,
    Hype,
    Alerts,
    Custom,
}

impl SoundCategory {
    pub fn label(self) -> &'static str {
        match self {
            SoundCategory::Memes => "Memes",
            SoundCategory::Hype => "Hype",
            SoundCategory::Alerts => "Alerts",
            SoundCategory::Custom => "Custom",
        }
    }

    pub fn default_color(self) -> &'static str {
        match self {
            SoundCategory::Memes => "#38BDF8",
            SoundCategory::Hype => "#53FC18",
            SoundCategory::Alerts => "#F59E0B",
            SoundCategory::Custom => "#A855F7",
        }
    }

    pub fn all() -> [SoundCategory; 4] {
        [
            SoundCategory::Memes,
            SoundCategory::Hype,
            SoundCategory::Alerts,
            SoundCategory::Custom,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundClip {
    pub id: String,
    pub name: String,
    pub path: String,
    pub category: SoundCategory,
    pub color: String,
    pub volume: f32,
    pub cooldown_secs: u64,
    /// Optional chat command trigger, e.g. `!bruh` or `!gg`.
    pub command: String,
    /// Optional keyboard hotkey, e.g. `Num1`..`Num9` or `F11`/`F12`.
    pub hotkey: String,
    /// When true, fires a sleek mini Sound Alert / Blerp toast on the overlay stage.
    pub show_toast: bool,
}

impl Default for SoundClip {
    fn default() -> Self {
        Self {
            id: "clip-1".into(),
            name: "New Blerp".into(),
            path: String::new(),
            category: SoundCategory::Memes,
            color: "#38BDF8".into(),
            volume: 0.85,
            cooldown_secs: 10,
            command: String::new(),
            hotkey: String::new(),
            show_toast: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundboardConfig {
    pub enabled: bool,
    pub master_volume: f32,
    pub clips: Vec<SoundClip>,
}

impl Default for SoundboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            master_volume: 0.85,
            clips: Vec::new(),
        }
    }
}

impl SoundboardConfig {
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

    pub fn next_clip_id(&self) -> String {
        let mut n = self.clips.len() + 1;
        loop {
            let cand = format!("clip-{n}");
            if !self.clips.iter().any(|c| c.id == cand) {
                return cand;
            }
            n += 1;
        }
    }

    pub fn find_by_command(&self, text: &str) -> Option<&SoundClip> {
        let first = text.split_whitespace().next()?;
        if !first.starts_with('!') {
            return None;
        }
        self.clips.iter().find(|c| {
            let cmd = c.command.trim();
            !cmd.is_empty() && cmd.eq_ignore_ascii_case(first)
        })
    }

    pub fn find_by_id_or_name(&self, needle: &str) -> Option<&SoundClip> {
        let n = needle.trim();
        if n.is_empty() {
            return None;
        }
        self.clips
            .iter()
            .find(|c| c.id.eq_ignore_ascii_case(n) || c.name.eq_ignore_ascii_case(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundboard_toml_roundtrip_and_command_lookup() {
        let mut cfg = SoundboardConfig::default();
        cfg.clips.push(SoundClip {
            id: "clip-1".into(),
            name: "Bruh".into(),
            path: "sounds/bruh.mp3".into(),
            category: SoundCategory::Memes,
            color: "#38BDF8".into(),
            volume: 0.9,
            cooldown_secs: 15,
            command: "!bruh".into(),
            hotkey: "F11".into(),
            show_toast: true,
        });
        let raw = toml::to_string_pretty(&cfg).unwrap();
        let back: SoundboardConfig = toml::from_str(&raw).unwrap();
        assert_eq!(cfg, back);
        assert_eq!(back.find_by_command("!BRUH lmao").unwrap().name, "Bruh");
        assert!(back.find_by_command("hello world").is_none());
    }
}
