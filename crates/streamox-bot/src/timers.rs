// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Smart Anti-Spam Rotating Timers (`timers.toml`).
//! Respects interval minutes, minimum chat lines threshold, online-only mode, and dynamic `$(...)` variables.

use crate::commands::{render_template, TemplateContext};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartTimer {
    pub name: String,
    pub message: String,
    pub interval_mins: u32,
    pub min_chat_lines: usize,
    pub online_only: bool,
    pub enabled: bool,
}

impl Default for SmartTimer {
    fn default() -> Self {
        Self {
            name: "Discord".into(),
            message: "Join our community Discord & hang out after the stream! $(game) | Streak: $(streak)d".into(),
            interval_mins: 15,
            min_chat_lines: 5,
            online_only: true,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TimersStore {
    pub timers: Vec<SmartTimer>,
}

impl TimersStore {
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

    pub fn add_starter_timers(&mut self) -> usize {
        let presets = [
            SmartTimer {
                name: "Discord".into(),
                message: "Join our Discord server to chat between streams and get live pings!".into(),
                interval_mins: 20,
                min_chat_lines: 8,
                online_only: true,
                enabled: false,
            },
            SmartTimer {
                name: "Follow Reminder".into(),
                message: "Enjoying $(game)? Drop a follow so you never miss the next stream!".into(),
                interval_mins: 25,
                min_chat_lines: 10,
                online_only: true,
                enabled: false,
            },
        ];
        let mut added = 0;
        for p in presets {
            if !self
                .timers
                .iter()
                .any(|t| t.name.eq_ignore_ascii_case(&p.name))
            {
                self.timers.push(p);
                added += 1;
            }
        }
        added
    }
}

#[derive(Default)]
pub struct SmartTimerEngine {
    last_fired: HashMap<String, Instant>,
    chat_lines: HashMap<String, usize>,
    rotate_cursor: usize,
    rng_state: u64,
}

impl SmartTimerEngine {
    /// Call on every non-blocked incoming chat message so timers know chat is active.
    pub fn record_chat_line(&mut self, store: &TimersStore) {
        for t in &store.timers {
            if t.enabled {
                *self.chat_lines.entry(t.name.clone()).or_insert(0) += 1;
            }
        }
    }

    /// Checks enabled timers in rotating order and returns at most ONE due message per poll
    /// (preventing bursts when multiple timers become ready simultaneously).
    pub fn poll(
        &mut self,
        store: &TimersStore,
        is_live: bool,
        ctx: &TemplateContext<'_>,
        now: Instant,
    ) -> Option<String> {
        let n = store.timers.len();
        if n == 0 {
            return None;
        }
        for offset in 0..n {
            let idx = (self.rotate_cursor + offset) % n;
            let t = &store.timers[idx];
            if !t.enabled || t.message.trim().is_empty() {
                continue;
            }
            if t.online_only && !is_live {
                continue;
            }
            let lines = *self.chat_lines.get(&t.name).unwrap_or(&0);
            if lines < t.min_chat_lines {
                continue;
            }
            let interval = Duration::from_secs((t.interval_mins.max(1) as u64) * 60);
            let ready = match self.last_fired.get(&t.name) {
                Some(&prev) => now.saturating_duration_since(prev) >= interval,
                None => true,
            };
            if ready {
                self.last_fired.insert(t.name.clone(), now);
                self.chat_lines.insert(t.name.clone(), 0);
                self.rotate_cursor = (idx + 1) % n;
                return Some(render_template(&t.message, ctx, &mut self.rng_state));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_timer_respects_chat_lines_and_online_only() {
        let mut store = TimersStore::default();
        store.timers.push(SmartTimer {
            name: "Promo".into(),
            message: "Playing $(game) — follow now!".into(),
            interval_mins: 10,
            min_chat_lines: 3,
            online_only: true,
            enabled: true,
        });
        let mut eng = SmartTimerEngine::default();
        let t0 = Instant::now();
        let ctx = TemplateContext {
            game: "CS2",
            ..Default::default()
        };

        // 0 lines -> skips
        assert!(eng.poll(&store, true, &ctx, t0).is_none());
        // 3 lines, offline -> skips because online_only = true
        eng.record_chat_line(&store);
        eng.record_chat_line(&store);
        eng.record_chat_line(&store);
        assert!(eng.poll(&store, false, &ctx, t0).is_none());

        // Online + 3 lines -> fires with rendered variable!
        let msg = eng.poll(&store, true, &ctx, t0).unwrap();
        assert_eq!(msg, "Playing CS2 — follow now!");

        // Immediately after firing, lines reset to 0 and interval hasn't elapsed
        eng.record_chat_line(&store);
        eng.record_chat_line(&store);
        eng.record_chat_line(&store);
        assert!(eng.poll(&store, true, &ctx, t0 + Duration::from_secs(60)).is_none());

        // After interval + 3 lines -> fires again
        assert!(eng.poll(&store, true, &ctx, t0 + Duration::from_secs(601)).is_some());
    }
}
