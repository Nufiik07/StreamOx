// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Pro AutoMod & Anti-Hate-Raid Shield (`automod.toml`).
//! Pure native Rust, zero AI/LLM dependencies, sub-millisecond evaluation, bounded ring buffers.

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};
use streamox_core::{AppLanguage, ChatBadge};

/// Maximum entries retained in the live Moderation Log ring buffer.
pub const MAX_MOD_LOG_ENTRIES: usize = 200;
const MAX_RECENT_WINDOW: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutoModAction {
    #[default]
    Delete,
    Timeout60s,
    Timeout10m,
    Ban,
}

impl AutoModAction {
    pub fn label(self) -> &'static str {
        match self {
            AutoModAction::Delete => "Delete",
            AutoModAction::Timeout60s => "Timeout 60s",
            AutoModAction::Timeout10m => "Timeout 10m",
            AutoModAction::Ban => "Ban",
        }
    }

    pub fn all() -> [AutoModAction; 4] {
        [
            AutoModAction::Delete,
            AutoModAction::Timeout60s,
            AutoModAction::Timeout10m,
            AutoModAction::Ban,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BannedWordRule {
    pub pattern: String,
    /// `None` inherits `AutoModConfig::default_action`.
    pub action: Option<AutoModAction>,
    pub enabled: bool,
}

impl Default for BannedWordRule {
    fn default() -> Self {
        Self {
            pattern: String::new(),
            action: None,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoModConfig {
    pub enabled: bool,
    pub default_action: AutoModAction,
    pub link_blocker_enabled: bool,
    pub allowed_domains: Vec<String>,
    pub caps_guard_enabled: bool,
    pub caps_max_percent: u8,
    pub caps_min_len: usize,
    pub symbol_flood_enabled: bool,
    pub symbol_max_percent: u8,
    pub symbol_min_len: usize,
    pub copypasta_enabled: bool,
    pub copypasta_max_repeat: usize,
    pub zalgo_enabled: bool,
    pub strike_ladder_enabled: bool,
    pub strike_window_secs: u64,
    pub strike_3_ban: bool,
    pub exempt_moderators: bool,
    pub exempt_vips: bool,
    pub exempt_subscribers: bool,
    pub hate_raid_auto_detect: bool,
    pub hate_raid_burst_users: usize,
    pub hate_raid_window_secs: u64,
    pub banned_words: Vec<BannedWordRule>,
}

impl Default for AutoModConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_action: AutoModAction::Delete,
            link_blocker_enabled: true,
            allowed_domains: vec![
                "clips.twitch.tv".into(),
                "youtube.com".into(),
                "youtu.be".into(),
                "kick.com".into(),
            ],
            caps_guard_enabled: true,
            caps_max_percent: 75,
            caps_min_len: 10,
            symbol_flood_enabled: true,
            symbol_max_percent: 65,
            symbol_min_len: 10,
            copypasta_enabled: true,
            copypasta_max_repeat: 3,
            zalgo_enabled: true,
            strike_ladder_enabled: true,
            strike_window_secs: 1800,
            strike_3_ban: false,
            exempt_moderators: true,
            exempt_vips: false,
            exempt_subscribers: false,
            hate_raid_auto_detect: true,
            hate_raid_burst_users: 4,
            hate_raid_window_secs: 8,
            banned_words: Vec::new(),
        }
    }
}

impl AutoModConfig {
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

    pub fn add_banned_word(&mut self, pattern: &str, action: Option<AutoModAction>) -> bool {
        let p = pattern.trim();
        if p.is_empty() {
            return false;
        }
        if self
            .banned_words
            .iter()
            .any(|r| r.pattern.eq_ignore_ascii_case(p))
        {
            return false;
        }
        self.banned_words.push(BannedWordRule {
            pattern: p.to_string(),
            action,
            enabled: true,
        });
        true
    }

    pub fn export_blacklist_txt(&self) -> String {
        self.banned_words
            .iter()
            .map(|r| r.pattern.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn import_blacklist_txt(&mut self, raw: &str) -> usize {
        let mut added = 0usize;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if self.add_banned_word(trimmed, None) {
                added += 1;
            }
        }
        added
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModLogEntry {
    pub timestamp: String,
    pub user: String,
    pub message: String,
    pub reason: String,
    pub action: AutoModAction,
    pub strike: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoModVerdict {
    Allow,
    Block {
        action: AutoModAction,
        reason: String,
        warning_reply: Option<String>,
        strike: u8,
        triggered_hate_raid: bool,
    },
}

#[derive(Default)]
pub struct AutoModEngine {
    pub hate_raid_shield: bool,
    pub mod_log: VecDeque<ModLogEntry>,
    permits: HashMap<String, Instant>,
    strikes: HashMap<String, VecDeque<Instant>>,
    recent_msgs: VecDeque<(Instant, String, String)>,
}

impl AutoModEngine {
    pub fn grant_permit(&mut self, username: &str, now: Instant, duration_secs: u64) {
        let k = normalize_user_key(username);
        if !k.is_empty() {
            self.permits
                .insert(k, now + Duration::from_secs(duration_secs.max(5)));
        }
    }

    pub fn is_permitted(&self, username: &str, now: Instant) -> bool {
        let k = normalize_user_key(username);
        self.permits.get(&k).map(|&exp| now <= exp).unwrap_or(false)
    }

    pub fn toggle_hate_raid_shield(&mut self) -> bool {
        self.hate_raid_shield = !self.hate_raid_shield;
        self.hate_raid_shield
    }

    pub fn push_log(&mut self, entry: ModLogEntry) {
        self.mod_log.push_front(entry);
        while self.mod_log.len() > MAX_MOD_LOG_ENTRIES {
            self.mod_log.pop_back();
        }
    }

    fn is_exempt(cfg: &AutoModConfig, badges: &[ChatBadge], is_local_vip: bool) -> bool {
        if badges.contains(&ChatBadge::Broadcaster) {
            return true;
        }
        if cfg.exempt_moderators && badges.contains(&ChatBadge::Moderator) {
            return true;
        }
        if cfg.exempt_vips && (badges.contains(&ChatBadge::Vip) || is_local_vip) {
            return true;
        }
        if cfg.exempt_subscribers && badges.contains(&ChatBadge::Subscriber) {
            return true;
        }
        false
    }

    fn record_strike(&mut self, user: &str, cfg: &AutoModConfig, now: Instant) -> u8 {
        let key = normalize_user_key(user);
        let window = Duration::from_secs(cfg.strike_window_secs.max(60));
        let q = self.strikes.entry(key).or_default();
        while let Some(&front) = q.front() {
            if now.saturating_duration_since(front) > window {
                q.pop_front();
            } else {
                break;
            }
        }
        q.push_back(now);
        let count = q.len().min(u8::MAX as usize) as u8;
        // Keep strike map bounded
        if self.strikes.len() > 2000 {
            self.strikes.retain(|_, v| !v.is_empty());
        }
        count
    }

    fn resolve_action(
        &self,
        cfg: &AutoModConfig,
        rule_override: Option<AutoModAction>,
        strike: u8,
    ) -> AutoModAction {
        if let Some(ov) = rule_override {
            return ov;
        }
        if cfg.strike_ladder_enabled {
            match strike {
                0 | 1 => AutoModAction::Delete,
                2 => AutoModAction::Timeout60s,
                _ => {
                    if cfg.strike_3_ban {
                        AutoModAction::Ban
                    } else {
                        AutoModAction::Timeout10m
                    }
                }
            }
        } else {
            cfg.default_action
        }
    }

    fn localized_warning(lang: AppLanguage, user: &str, reason: &str, strike: u8) -> String {
        match lang {
            AppLanguage::De => format!("@{user} Nachricht entfernt ({reason}) · Warnung #{strike}."),
            AppLanguage::Fr => format!("@{user} Message supprimé ({reason}) · Avertissement #{strike}."),
            AppLanguage::Es => format!("@{user} Mensaje eliminado ({reason}) · Aviso #{strike}."),
            AppLanguage::It => format!("@{user} Messaggio rimosso ({reason}) · Avviso #{strike}."),
            AppLanguage::Pt => format!("@{user} Mensagem removida ({reason}) · Aviso #{strike}."),
            AppLanguage::Nl => format!("@{user} Bericht verwijderd ({reason}) · Waarschuwing #{strike}."),
            AppLanguage::Sk => format!("@{user} Správa zmazaná ({reason}) · Upozornenie #{strike}."),
            AppLanguage::Cs => format!("@{user} Zpráva smazána ({reason}) · Varování #{strike}."),
            AppLanguage::Pl => format!("@{user} Wiadomość usunięta ({reason}) · Ostrzeżenie #{strike}."),
            AppLanguage::Hu => format!("@{user} Üzenet törölve ({reason}) · Figyelmeztetés #{strike}."),
            AppLanguage::Sl => format!("@{user} Sporočilo izbrisano ({reason}) · Opozorilo #{strike}."),
            AppLanguage::Hr => format!("@{user} Poruka uklonjena ({reason}) · Upozorenje #{strike}."),
            AppLanguage::Sv => format!("@{user} Meddelande borttaget ({reason}) · Varning #{strike}."),
            AppLanguage::Nb => format!("@{user} Melding fjernet ({reason}) · Advarsel #{strike}."),
            AppLanguage::Da => format!("@{user} Besked fjernet ({reason}) · Advarsel #{strike}."),
            AppLanguage::Fi => format!("@{user} Viesti poistettu ({reason}) · Varoitus #{strike}."),
            AppLanguage::Et => format!("@{user} Sõnum eemaldatud ({reason}) · Hoiatus #{strike}."),
            AppLanguage::Lv => format!("@{user} Ziņojums dzēsts ({reason}) · Brīdinājums #{strike}."),
            AppLanguage::Lt => format!("@{user} Žinutė pašalinta ({reason}) · Įspėjimas #{strike}."),
            AppLanguage::Ro => format!("@{user} Mesaj șters ({reason}) · Avertisment #{strike}."),
            AppLanguage::Bg => format!("@{user} Съобщението е изтрито ({reason}) · Предупреждение #{strike}."),
            AppLanguage::Uk => format!("@{user} Повідомлення видалено ({reason}) · Попередження #{strike}."),
            AppLanguage::Sr => format!("@{user} Poruka obrisana ({reason}) · Upozorenje #{strike}."),
            AppLanguage::El => format!("@{user} Το μήνυμα αφαιρέθηκε ({reason}) · Προειδοποίηση #{strike}."),
            AppLanguage::Tr => format!("@{user} Mesaj silindi ({reason}) · Uyarı #{strike}."),
            AppLanguage::En => format!("@{user} Message removed ({reason}) · Warning #{strike}."),
        }
    }

    /// Evaluates an incoming chat message in real time (0 ms latency, independent of visual slow-read).
    #[allow(clippy::too_many_arguments)]
    pub fn check_message(
        &mut self,
        cfg: &AutoModConfig,
        user: &str,
        badges: &[ChatBadge],
        is_local_vip: bool,
        text: &str,
        now: Instant,
        lang: AppLanguage,
    ) -> AutoModVerdict {
        if !cfg.enabled || text.trim().is_empty() {
            return AutoModVerdict::Allow;
        }
        if Self::is_exempt(cfg, badges, is_local_vip) {
            return AutoModVerdict::Allow;
        }

        let norm = normalize_for_filter(text);
        let user_key = normalize_user_key(user);

        // Maintain bounded recent messages window for copy-pasta & Anti-Hate-Raid detection
        let raid_window = Duration::from_secs(cfg.hate_raid_window_secs.max(3));
        while let Some((ts, _, _)) = self.recent_msgs.front() {
            if now.saturating_duration_since(*ts) > Duration::from_secs(45) {
                self.recent_msgs.pop_front();
            } else {
                break;
            }
        }

        // Check Anti-Hate-Raid burst: >= N distinct accounts posting the same normalized message in raid_window
        let mut distinct_raid_users: HashSet<&str> = HashSet::new();
        let mut same_user_repeats = 0usize;
        for (ts, u, n) in &self.recent_msgs {
            if *n == norm && !norm.is_empty() {
                if now.saturating_duration_since(*ts) <= raid_window {
                    distinct_raid_users.insert(u.as_str());
                }
                if *u == user_key {
                    same_user_repeats += 1;
                }
            }
        }
        distinct_raid_users.insert(user_key.as_str());
        let distinct_raid_count = distinct_raid_users.len();

        if self.recent_msgs.len() >= MAX_RECENT_WINDOW {
            self.recent_msgs.pop_front();
        }
        self.recent_msgs
            .push_back((now, user_key.clone(), norm.clone()));

        let mut triggered_hate_raid = false;
        let mut violation: Option<(String, Option<AutoModAction>)> = None;

        // 0. Anti-Hate-Raid auto-detection or active shield
        if cfg.hate_raid_auto_detect
            && norm.len() >= 4
            && distinct_raid_count >= cfg.hate_raid_burst_users.max(3)
        {
            if !self.hate_raid_shield {
                self.hate_raid_shield = true;
                triggered_hate_raid = true;
            }
            violation = Some(("Hate-Raid Burst".into(), Some(AutoModAction::Timeout10m)));
        } else if self.hate_raid_shield && norm.len() >= 4 && distinct_raid_count >= 2 {
            violation = Some(("Shield Mode Spam".into(), Some(AutoModAction::Delete)));
        }

        // 1. Banned words & phrase filter (wildcards + diacritics + leetspeak)
        if violation.is_none() {
            for rule in &cfg.banned_words {
                if !rule.enabled || rule.pattern.trim().is_empty() {
                    continue;
                }
                if wildcard_matches(&rule.pattern, &norm) {
                    violation = Some((format!("Banned word: {}", rule.pattern), rule.action));
                    break;
                }
            }
        }

        // 2. Zalgo / Invisible Unicode
        if violation.is_none() && cfg.zalgo_enabled && has_zalgo_or_invisible(text) {
            violation = Some(("Zalgo / Invisible Unicode".into(), None));
        }

        // 3. Link blocker (with allowed domains whitelist + !permit bypass)
        if violation.is_none() && cfg.link_blocker_enabled && !self.is_permitted(user, now) {
            let domains = extract_domains(text);
            for dom in domains {
                if !is_domain_whitelisted(&dom, &cfg.allowed_domains) {
                    violation = Some((format!("Blocked link ({dom})"), None));
                    break;
                }
            }
        }

        // 4. CAPS LOCK guard
        if violation.is_none() && cfg.caps_guard_enabled && is_caps_spam(text, cfg.caps_min_len, cfg.caps_max_percent) {
            violation = Some(("Excessive CAPS".into(), None));
        }

        // 5. Symbol / Emote flood
        if violation.is_none()
            && cfg.symbol_flood_enabled
            && is_symbol_flood(text, cfg.symbol_min_len, cfg.symbol_max_percent)
        {
            violation = Some(("Symbol / Emote flood".into(), None));
        }

        // 6. Repeated copy-pasta
        if violation.is_none()
            && cfg.copypasta_enabled
            && norm.len() >= 6
            && (same_user_repeats + 1) >= cfg.copypasta_max_repeat.max(2)
        {
            violation = Some(("Repeated copy-pasta".into(), None));
        }

        let Some((reason, rule_override)) = violation else {
            return AutoModVerdict::Allow;
        };

        let strike = self.record_strike(user, cfg, now);
        let action = self.resolve_action(cfg, rule_override, strike);
        let warning_reply = if strike == 1 && action == AutoModAction::Delete {
            Some(Self::localized_warning(lang, user, &reason, strike))
        } else {
            None
        };

        self.push_log(ModLogEntry {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            user: user.to_string(),
            message: text.chars().take(160).collect(),
            reason: reason.clone(),
            action,
            strike,
        });

        AutoModVerdict::Block {
            action,
            reason,
            warning_reply,
            strike,
            triggered_hate_raid,
        }
    }
}

fn normalize_user_key(user: &str) -> String {
    user.trim().trim_start_matches('@').to_lowercase()
}

/// Normalizes text for banned-word matching:
/// lowercases, strips Slovak/Czech/European diacritics, and folds common leetspeak substitutions.
pub fn normalize_for_filter(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = true;
    for ch in text.chars() {
        // Ignore combining diacritical marks (U+0300..=U+036F) and zero-width chars
        let code = ch as u32;
        if (0x0300..=0x036F).contains(&code)
            || matches!(ch, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{2060}')
        {
            continue;
        }
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let folded = match lower {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | '4' | '@' => 'a',
            'č' | 'ć' | 'ç' => 'c',
            'ď' | 'đ' => 'd',
            'é' | 'è' | 'ê' | 'ë' | 'ě' | '3' => 'e',
            'í' | 'ì' | 'î' | 'ï' | '1' => 'i',
            'ľ' | 'ĺ' | 'ł' => 'l',
            'ň' | 'ń' | 'ñ' => 'n',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | '0' => 'o',
            'ř' | 'ŕ' => 'r',
            'š' | 'ś' | '5' | '$' => 's',
            'ť' | '7' => 't',
            'ú' | 'ù' | 'û' | 'ü' | 'ů' => 'u',
            'ý' | 'ÿ' => 'y',
            'ž' | 'ź' | 'ż' => 'z',
            c if c.is_ascii_alphanumeric() || c == '*' => c,
            _ => ' ',
        };
        if folded == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(folded);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Wildcard (`*`) pattern matching against normalized text.
/// - Without `*`: single word matches token boundary (or phrase substring if multi-word).
/// - With `*`: matches glob wildcard across tokens or the full normalized string.
pub fn wildcard_matches(raw_pattern: &str, normalized_text: &str) -> bool {
    let norm_pat = normalize_for_filter(raw_pattern);
    if norm_pat.is_empty() || normalized_text.is_empty() {
        return false;
    }
    if !norm_pat.contains('*') {
        if norm_pat.contains(' ') {
            return normalized_text.contains(&norm_pat);
        }
        return normalized_text.split_whitespace().any(|w| w == norm_pat);
    }
    if norm_pat.contains(' ') {
        return glob_match(&norm_pat, normalized_text);
    }
    normalized_text
        .split_whitespace()
        .any(|w| glob_match(&norm_pat, w))
        || glob_match(&format!("*{norm_pat}*"), normalized_text)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn has_zalgo_or_invisible(text: &str) -> bool {
    let mut combining_run = 0usize;
    let mut total_combining = 0usize;
    for ch in text.chars() {
        if matches!(
            ch,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{2060}' | '\u{034F}' | '\u{202E}'
        ) {
            return true;
        }
        let code = ch as u32;
        if (0x0300..=0x036F).contains(&code) || (0x1AB0..=0x1AFF).contains(&code) {
            combining_run += 1;
            total_combining += 1;
            if combining_run >= 3 || total_combining >= 6 {
                return true;
            }
        } else {
            combining_run = 0;
        }
    }
    false
}

pub fn extract_domains(text: &str) -> Vec<String> {
    const COMMON_TLDS: &[&str] = &[
        "com", "net", "org", "tv", "gg", "io", "co", "sk", "cz", "eu", "de", "uk", "ru", "be",
        "ly", "me", "xyz", "app", "dev", "live", "stream", "to", "cc", "info", "biz",
    ];
    let mut out = Vec::new();
    for raw_tok in text.split_whitespace() {
        let tok = raw_tok
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';' | '!' | '?'))
            .to_lowercase();
        if tok.is_empty() {
            continue;
        }
        let stripped = tok
            .strip_prefix("https://")
            .or_else(|| tok.strip_prefix("http://"))
            .or_else(|| tok.strip_prefix("www."));
        let host = if let Some(rest) = stripped {
            rest.split(&['/', '?', '#', ':'][..]).next().unwrap_or("")
        } else if tok.contains('.') && !tok.contains('@') {
            let candidate = tok.split(&['/', '?', '#', ':'][..]).next().unwrap_or("");
            let valid_tld = candidate
                .rsplit('.')
                .next()
                .map(|tld| COMMON_TLDS.contains(&tld))
                .unwrap_or(false);
            if valid_tld {
                candidate
            } else {
                ""
            }
        } else {
            ""
        };
        let host = host.trim_start_matches("www.").trim_matches('.');
        if host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
            out.push(host.to_string());
        }
    }
    out
}

pub fn is_domain_whitelisted(domain: &str, allowed: &[String]) -> bool {
    let d = domain.trim().trim_start_matches("www.").to_lowercase();
    allowed.iter().any(|entry| {
        let a = entry.trim().trim_start_matches("www.").to_lowercase();
        !a.is_empty() && (d == a || d.ends_with(&format!(".{a}")))
    })
}

fn is_caps_spam(text: &str, min_len: usize, max_percent: u8) -> bool {
    let mut letters = 0usize;
    let mut upper = 0usize;
    for ch in text.chars() {
        if ch.is_alphabetic() {
            letters += 1;
            if ch.is_uppercase() {
                upper += 1;
            }
        }
    }
    if letters < min_len.max(4) {
        return false;
    }
    let pct = (upper * 100) / letters;
    pct > max_percent as usize
}

fn is_symbol_flood(text: &str, min_len: usize, max_percent: u8) -> bool {
    let non_ws: usize = text.chars().filter(|c| !c.is_whitespace()).count();
    if non_ws < min_len.max(4) {
        return false;
    }
    let symbols: usize = text
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_alphanumeric())
        .count();
    let pct = (symbols * 100) / non_ws;
    pct > max_percent as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banned_words_catch_wildcards_diacritics_and_leetspeak() {
        let mut cfg = AutoModConfig::default();
        cfg.add_banned_word("čurák*", None);
        cfg.add_banned_word("scam*", Some(AutoModAction::Ban));
        cfg.add_banned_word("idiot", None);

        let mut eng = AutoModEngine::default();
        let t0 = Instant::now();

        // Slovak/Czech diacritics stripped
        let v1 = eng.check_message(&cfg, "troll1", &[], false, "ty curakisko jeden", t0, AppLanguage::Sk);
        assert!(matches!(v1, AutoModVerdict::Block { action: AutoModAction::Delete, strike: 1, .. }));

        // Leetspeak bypass (1->i, 0->o, 7->t)
        let v2 = eng.check_message(&cfg, "troll2", &[], false, "you are an 1di07!", t0, AppLanguage::En);
        assert!(matches!(v2, AutoModVerdict::Block { .. }));

        // Per-rule override (Ban) + wildcard + leetspeak ($ -> s, @ -> a)
        let v3 = eng.check_message(&cfg, "bot99", &[], false, "free $c@mmers nitro", t0, AppLanguage::En);
        assert!(matches!(v3, AutoModVerdict::Block { action: AutoModAction::Ban, .. }));

        // Broadcaster is always exempt
        let v4 = eng.check_message(&cfg, "host", &[ChatBadge::Broadcaster], false, "idiot", t0, AppLanguage::En);
        assert_eq!(v4, AutoModVerdict::Allow);
    }

    #[test]
    fn link_whitelist_and_permit_expiry() {
        let cfg = AutoModConfig::default();
        let mut eng = AutoModEngine::default();
        let t0 = Instant::now();

        // Whitelisted domain allowed
        assert_eq!(
            eng.check_message(&cfg, "alice", &[], false, "watch https://clips.twitch.tv/EpicClip", t0, AppLanguage::En),
            AutoModVerdict::Allow
        );
        // Unknown domain blocked
        assert!(matches!(
            eng.check_message(&cfg, "alice", &[], false, "click free-skins.evil.com now", t0, AppLanguage::En),
            AutoModVerdict::Block { .. }
        ));
        // !permit grants 60s bypass
        eng.grant_permit("alice", t0, 60);
        assert_eq!(
            eng.check_message(&cfg, "alice", &[], false, "check https://myportfolio.dev/art", t0 + Duration::from_secs(30), AppLanguage::En),
            AutoModVerdict::Allow
        );
        // After 60s permit expires
        assert!(matches!(
            eng.check_message(&cfg, "alice", &[], false, "check https://myportfolio.dev/art", t0 + Duration::from_secs(65), AppLanguage::En),
            AutoModVerdict::Block { .. }
        ));
    }

    #[test]
    fn strike_ladder_escalates_1_2_3() {
        let mut cfg = AutoModConfig::default();
        cfg.add_banned_word("badword", None);
        cfg.strike_3_ban = true;
        let mut eng = AutoModEngine::default();
        let t0 = Instant::now();

        let s1 = eng.check_message(&cfg, "spammer", &[], false, "badword", t0, AppLanguage::En);
        assert!(matches!(s1, AutoModVerdict::Block { action: AutoModAction::Delete, strike: 1, warning_reply: Some(_), .. }));

        let s2 = eng.check_message(&cfg, "spammer", &[], false, "badword", t0 + Duration::from_secs(10), AppLanguage::En);
        assert!(matches!(s2, AutoModVerdict::Block { action: AutoModAction::Timeout60s, strike: 2, .. }));

        let s3 = eng.check_message(&cfg, "spammer", &[], false, "badword", t0 + Duration::from_secs(20), AppLanguage::En);
        assert!(matches!(s3, AutoModVerdict::Block { action: AutoModAction::Ban, strike: 3, .. }));
    }

    #[test]
    fn hate_raid_burst_auto_activates_shield() {
        let cfg = AutoModConfig {
            hate_raid_burst_users: 4,
            ..Default::default()
        };
        let mut eng = AutoModEngine::default();
        let t0 = Instant::now();

        for i in 1..=3 {
            let v = eng.check_message(&cfg, &format!("bot{i}"), &[], false, "buy followers cheap now", t0, AppLanguage::En);
            assert_eq!(v, AutoModVerdict::Allow);
        }
        assert!(!eng.hate_raid_shield);
        let v4 = eng.check_message(&cfg, "bot4", &[], false, "buy followers cheap now", t0 + Duration::from_secs(1), AppLanguage::En);
        assert!(matches!(v4, AutoModVerdict::Block { triggered_hate_raid: true, .. }));
        assert!(eng.hate_raid_shield);
    }
}
