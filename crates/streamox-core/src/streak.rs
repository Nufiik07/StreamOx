// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! "No Day Off" Daily Stream Streak engine (persisted in `streak.toml`).
//! Tracks daily streaming goal progress, consecutive streak days, freeze tokens,
//! and exposes a clean `/api/streak` JSON payload for StreamOx Mobile push notifications.

use chrono::{DateTime, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreakState {
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    /// ISO `YYYY-MM-DD` of the last day the daily stream goal was completed.
    pub last_completed_date: String,
    /// ISO `YYYY-MM-DD` of the active tracking day for `seconds_streamed_today`.
    pub today_date: String,
    /// Minimum live streaming minutes per calendar day to extend the streak (default 30 min).
    pub daily_goal_minutes: u32,
    /// Accumulated live seconds today.
    pub seconds_streamed_today: u64,
    pub completed_today: bool,
    /// Preferred daily reminder hour (0..23, default 19 = 19:00).
    pub reminder_hour: u8,
    /// Preferred daily reminder minute (0..59, default 0).
    pub reminder_minute: u8,
    /// Optional streak freeze tokens that automatically protect a single missed day.
    pub streak_freeze_tokens: u32,
}

impl Default for StreakState {
    fn default() -> Self {
        let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
        Self {
            current_streak_days: 0,
            longest_streak_days: 0,
            last_completed_date: String::new(),
            today_date: today,
            daily_goal_minutes: 30,
            seconds_streamed_today: 0,
            completed_today: false,
            reminder_hour: 19,
            reminder_minute: 0,
            streak_freeze_tokens: 1,
        }
    }
}

/// JSON payload returned by `GET /api/streak` for StreamOx Mobile push notification scheduling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreakApiPayload {
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub daily_goal_minutes: u32,
    pub minutes_streamed_today: f32,
    pub completed_today: bool,
    pub seconds_until_midnight: u64,
    pub reminder_time: String,
    pub streak_freeze_tokens: u32,
    pub progress_pct: f32,
    pub last_completed_date: String,
}

impl StreakState {
    pub fn load_or_default(path: &Path) -> Self {
        let mut s: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_default();
        s.sync_date(Local::now().date_naive());
        s
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let raw = toml::to_string_pretty(self)?;
        std::fs::write(path, raw)?;
        Ok(())
    }

    /// Synchronizes calendar date rollover and applies Streak Freeze or streak reset cleanly.
    pub fn sync_date(&mut self, today: NaiveDate) {
        let today_str = today.format("%Y-%m-%d").to_string();
        if self.today_date != today_str {
            self.today_date = today_str.clone();
            self.seconds_streamed_today = 0;
            self.completed_today = self.last_completed_date == today_str;
        }

        if let Ok(last) = NaiveDate::parse_from_str(&self.last_completed_date, "%Y-%m-%d") {
            let days_diff = (today - last).num_days();
            if days_diff == 0 {
                self.completed_today = true;
            } else if days_diff == 1 {
                // Yesterday completed -> streak stays alive, waiting for today!
                self.completed_today = false;
            } else if days_diff == 2 && self.current_streak_days > 0 && self.streak_freeze_tokens > 0 {
                // Exactly 1 missed calendar day -> consume 1 freeze token & bridge yesterday!
                self.streak_freeze_tokens -= 1;
                if let Some(yesterday) = today.pred_opt() {
                    self.last_completed_date = yesterday.format("%Y-%m-%d").to_string();
                }
                self.completed_today = false;
            } else if days_diff >= 2 {
                // Streak broken
                self.current_streak_days = 0;
                self.completed_today = false;
            }
        }
    }

    /// Records `dt_secs` of live streaming on `today`.
    /// Returns `true` on the exact moment today's daily goal is completed and streak increments!
    pub fn record_live_seconds(&mut self, dt_secs: u64, today: NaiveDate) -> bool {
        self.sync_date(today);
        self.seconds_streamed_today = self.seconds_streamed_today.saturating_add(dt_secs);
        let goal_secs = (self.daily_goal_minutes.max(1) as u64) * 60;
        if !self.completed_today && self.seconds_streamed_today >= goal_secs {
            let today_str = today.format("%Y-%m-%d").to_string();
            let is_consecutive = NaiveDate::parse_from_str(&self.last_completed_date, "%Y-%m-%d")
                .map(|last| (today - last).num_days() == 1)
                .unwrap_or(false);
            if is_consecutive {
                self.current_streak_days = self.current_streak_days.saturating_add(1);
            } else {
                self.current_streak_days = 1;
            }
            if self.current_streak_days > self.longest_streak_days {
                self.longest_streak_days = self.current_streak_days;
            }
            self.last_completed_date = today_str;
            self.completed_today = true;
            return true;
        }
        false
    }

    pub fn minutes_streamed_today(&self) -> f32 {
        self.seconds_streamed_today as f32 / 60.0
    }

    pub fn progress_pct(&self) -> f32 {
        let goal_secs = (self.daily_goal_minutes.max(1) as f32) * 60.0;
        (self.seconds_streamed_today as f32 / goal_secs).clamp(0.0, 1.0)
    }

    pub fn reminder_time_str(&self) -> String {
        format!(
            "{:02}:{:02}",
            self.reminder_hour.min(23),
            self.reminder_minute.min(59)
        )
    }

    pub fn to_api_payload(&self, now_local: DateTime<Local>) -> StreakApiPayload {
        let secs_since_midnight = (now_local.hour() as u64) * 3600
            + (now_local.minute() as u64) * 60
            + (now_local.second() as u64);
        let seconds_until_midnight = 86_400u64.saturating_sub(secs_since_midnight);
        StreakApiPayload {
            current_streak_days: self.current_streak_days,
            longest_streak_days: self.longest_streak_days,
            daily_goal_minutes: self.daily_goal_minutes,
            minutes_streamed_today: (self.minutes_streamed_today() * 10.0).round() / 10.0,
            completed_today: self.completed_today,
            seconds_until_midnight,
            reminder_time: self.reminder_time_str(),
            streak_freeze_tokens: self.streak_freeze_tokens,
            progress_pct: self.progress_pct(),
            last_completed_date: self.last_completed_date.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streak_daily_completion_rollover_freeze_and_reset() {
        let d1 = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 6, 2).unwrap();
        let d4 = NaiveDate::from_ymd_opt(2026, 6, 4).unwrap(); // 1 missed day (June 3)
        let d7 = NaiveDate::from_ymd_opt(2026, 6, 7).unwrap(); // 2+ missed days

        let mut st = StreakState {
            daily_goal_minutes: 30,
            streak_freeze_tokens: 1,
            ..Default::default()
        };

        // Day 1: 20 min not enough yet
        assert!(!st.record_live_seconds(20 * 60, d1));
        assert_eq!(st.current_streak_days, 0);
        assert!(!st.completed_today);

        // +10 min crosses 30 min goal -> streak becomes 1!
        assert!(st.record_live_seconds(10 * 60, d1));
        assert_eq!(st.current_streak_days, 1);
        assert_eq!(st.longest_streak_days, 1);
        assert!(st.completed_today);

        // Day 2: consecutive day completion -> streak becomes 2!
        assert!(st.record_live_seconds(30 * 60, d2));
        assert_eq!(st.current_streak_days, 2);
        assert_eq!(st.longest_streak_days, 2);

        // Day 4 (missed Day 3): freeze token automatically saves the 2-day streak!
        st.sync_date(d4);
        assert_eq!(st.streak_freeze_tokens, 0);
        assert_eq!(st.current_streak_days, 2);
        assert!(st.record_live_seconds(30 * 60, d4));
        assert_eq!(st.current_streak_days, 3);
        assert_eq!(st.longest_streak_days, 3);

        // Day 7 (missed multiple days with 0 freeze tokens): resets current streak, keeps longest!
        st.sync_date(d7);
        assert_eq!(st.current_streak_days, 0);
        assert_eq!(st.longest_streak_days, 3);
    }
}
