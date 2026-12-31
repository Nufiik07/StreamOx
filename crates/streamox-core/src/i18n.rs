//! Built-in zero-allocation localization (`EN` / `SK` / `CZ`) for StreamOx v1.3.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppLanguage {
    #[default]
    En,
    Sk,
    Cz,
}

impl AppLanguage {
    pub fn label(self) -> &'static str {
        match self {
            AppLanguage::En => "English",
            AppLanguage::Sk => "Slovenčina",
            AppLanguage::Cz => "Čeština",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            AppLanguage::En => "EN",
            AppLanguage::Sk => "SK",
            AppLanguage::Cz => "CZ",
        }
    }

    pub fn all() -> [AppLanguage; 3] {
        [AppLanguage::En, AppLanguage::Sk, AppLanguage::Cz]
    }
}

/// Translates core UI strings cleanly across English, Slovak, and Czech.
pub fn tr(lang: AppLanguage, key: &str) -> &'static str {
    match (lang, key) {
        // Workspaces & Navigation
        (AppLanguage::En, "studio") => "Studio",
        (AppLanguage::Sk, "studio") => "Štúdio",
        (AppLanguage::Cz, "studio") => "Studio",

        (AppLanguage::En, "dashboard") => "Dashboard",
        (AppLanguage::Sk, "dashboard") => "Prehľad",
        (AppLanguage::Cz, "dashboard") => "Přehled",

        (AppLanguage::En, "marketplace") => "Marketplace",
        (AppLanguage::Sk, "marketplace") => "Obchod",
        (AppLanguage::Cz, "marketplace") => "Tržiště",

        (AppLanguage::En, "monitor") => "Monitor",
        (AppLanguage::Sk, "monitor") => "Náhľad",
        (AppLanguage::Cz, "monitor") => "Náhled",

        (AppLanguage::En, "chat_only") => "Chat Only",
        (AppLanguage::Sk, "chat_only") => "Len Chat",
        (AppLanguage::Cz, "chat_only") => "Jen Chat",

        (AppLanguage::En, "settings") => "Settings",
        (AppLanguage::Sk, "settings") => "Nastavenia",
        (AppLanguage::Cz, "settings") => "Nastavení",

        // Top Bar & Broadcast Controls
        (AppLanguage::En, "go_live") => "Go Live",
        (AppLanguage::Sk, "go_live") => "Spustiť",
        (AppLanguage::Cz, "go_live") => "Vysílat",

        (AppLanguage::En, "end_stream") => "End Stream",
        (AppLanguage::Sk, "end_stream") => "Ukončiť",
        (AppLanguage::Cz, "end_stream") => "Ukončit",

        (AppLanguage::En, "start_streaming") => "Start Streaming",
        (AppLanguage::Sk, "start_streaming") => "Spustiť vysielanie",
        (AppLanguage::Cz, "start_streaming") => "Spustit vysílání",

        (AppLanguage::En, "stop_streaming") => "Stop Streaming",
        (AppLanguage::Sk, "stop_streaming") => "Zastaviť vysielanie",
        (AppLanguage::Cz, "stop_streaming") => "Zastavit vysílání",

        (AppLanguage::En, "rec") => "Rec",
        (AppLanguage::Sk, "rec") => "Nahr.",
        (AppLanguage::Cz, "rec") => "Nahr.",

        (AppLanguage::En, "offline") => "OFFLINE",
        (AppLanguage::Sk, "offline") => "OFFLINE",
        (AppLanguage::Cz, "offline") => "OFFLINE",

        (AppLanguage::En, "live") => "LIVE",
        (AppLanguage::Sk, "live") => "NAŽIVO",
        (AppLanguage::Cz, "live") => "ŽIVĚ",

        // Scenes, Sources & Stage
        (AppLanguage::En, "scenes") => "SCENES",
        (AppLanguage::Sk, "scenes") => "SCÉNY",
        (AppLanguage::Cz, "scenes") => "SCÉNY",

        (AppLanguage::En, "layers") => "Layers",
        (AppLanguage::Sk, "layers") => "Vrstvy",
        (AppLanguage::Cz, "layers") => "Vrstvy",

        (AppLanguage::En, "inspect") => "Inspect",
        (AppLanguage::Sk, "inspect") => "Vlastnosti",
        (AppLanguage::Cz, "inspect") => "Vlastnosti",

        (AppLanguage::En, "add_source") => "Add Source",
        (AppLanguage::Sk, "add_source") => "Pridať zdroj",
        (AppLanguage::Cz, "add_source") => "Přidat zdroj",

        (AppLanguage::En, "add_to_scene") => "Add to Scene",
        (AppLanguage::Sk, "add_to_scene") => "Pridať do scény",
        (AppLanguage::Cz, "add_to_scene") => "Přidat do scény",

        (AppLanguage::En, "recently_existing") => "Recently Added / Existing",
        (AppLanguage::Sk, "recently_existing") => "Nedávne / Existujúce",
        (AppLanguage::Cz, "recently_existing") => "Nedávné / Existující",

        (AppLanguage::En, "properties") => "Properties",
        (AppLanguage::Sk, "properties") => "Vlastnosti",
        (AppLanguage::Cz, "properties") => "Vlastnosti",

        (AppLanguage::En, "filters") => "Filters",
        (AppLanguage::Sk, "filters") => "Filtre",
        (AppLanguage::Cz, "filters") => "Filtry",

        (AppLanguage::En, "fit_to_screen") => "Fit",
        (AppLanguage::Sk, "fit_to_screen") => "Prispôsobiť",
        (AppLanguage::Cz, "fit_to_screen") => "Přizpůsobit",

        (AppLanguage::En, "reset_transform") => "Reset",
        (AppLanguage::Sk, "reset_transform") => "Reset",
        (AppLanguage::Cz, "reset_transform") => "Reset",

        (AppLanguage::En, "no_active_scene") => "No active scene",
        (AppLanguage::Sk, "no_active_scene") => "Žiadna aktívna scéna",
        (AppLanguage::Cz, "no_active_scene") => "Žádná aktivní scéna",

        (AppLanguage::En, "new_scene") => "+ New Scene",
        (AppLanguage::Sk, "new_scene") => "+ Nová scéna",
        (AppLanguage::Cz, "new_scene") => "+ Nová scéna",

        // Studio Mode
        (AppLanguage::En, "studio_mode") => "Studio Mode",
        (AppLanguage::Sk, "studio_mode") => "Štúdio režim",
        (AppLanguage::Cz, "studio_mode") => "Studio režim",

        (AppLanguage::En, "preview") => "PREVIEW",
        (AppLanguage::Sk, "preview") => "NÁHĽAD",
        (AppLanguage::Cz, "preview") => "NÁHLED",

        (AppLanguage::En, "program_live") => "PROGRAM (LIVE)",
        (AppLanguage::Sk, "program_live") => "PROGRAM (NAŽIVO)",
        (AppLanguage::Cz, "program_live") => "PROGRAM (ŽIVĚ)",

        (AppLanguage::En, "transition") => "Transition ->",
        (AppLanguage::Sk, "transition") => "Prechod ->",
        (AppLanguage::Cz, "transition") => "Přechod ->",

        // Mixer & Virtual Cam & Profiles
        (AppLanguage::En, "audio_mixer") => "AUDIO MIXER",
        (AppLanguage::Sk, "audio_mixer") => "ZVUKOVÝ MIXÉR",
        (AppLanguage::Cz, "audio_mixer") => "ZVUKOVÝ MIXÉR",

        (AppLanguage::En, "virtual_cam") => "Virtual Cam",
        (AppLanguage::Sk, "virtual_cam") => "Virt. kamera",
        (AppLanguage::Cz, "virtual_cam") => "Virt. kamera",

        (AppLanguage::En, "start_virtual_cam") => "Start Virtual Camera",
        (AppLanguage::Sk, "start_virtual_cam") => "Spustiť virtuálnu kameru",
        (AppLanguage::Cz, "start_virtual_cam") => "Spustit virtuální kameru",

        (AppLanguage::En, "stop_virtual_cam") => "Stop Virtual Camera",
        (AppLanguage::Sk, "stop_virtual_cam") => "Zastaviť virtuálnu kameru",
        (AppLanguage::Cz, "stop_virtual_cam") => "Zastavit virtuální kameru",

        (AppLanguage::En, "profiles") => "Profiles",
        (AppLanguage::Sk, "profiles") => "Profily",
        (AppLanguage::Cz, "profiles") => "Profily",

        (AppLanguage::En, "collections") => "Collections",
        (AppLanguage::Sk, "collections") => "Kolekcie",
        (AppLanguage::Cz, "collections") => "Kolekce",

        // Classic Easy Mode
        (AppLanguage::En, "choose_scene") => "1. Choose Scene",
        (AppLanguage::Sk, "choose_scene") => "1. Vybrať scénu",
        (AppLanguage::Cz, "choose_scene") => "1. Vybrat scénu",

        (AppLanguage::En, "sound_mic") => "2. Sound & Mic",
        (AppLanguage::Sk, "sound_mic") => "2. Zvuk a mikrofón",
        (AppLanguage::Cz, "sound_mic") => "2. Zvuk a mikrofon",

        (AppLanguage::En, "quick_controls") => "3. Quick Controls",
        (AppLanguage::Sk, "quick_controls") => "3. Rýchle ovládanie",
        (AppLanguage::Cz, "quick_controls") => "3. Rychlé ovládání",

        (AppLanguage::En, "edit") => "Edit",
        (AppLanguage::Sk, "edit") => "Upraviť",
        (AppLanguage::Cz, "edit") => "Upravit",

        (AppLanguage::En, "locked") => "Locked",
        (AppLanguage::Sk, "locked") => "Zamknuté",
        (AppLanguage::Cz, "locked") => "Zamknuto",

        (AppLanguage::En, "draw") => "Draw",
        (AppLanguage::Sk, "draw") => "Kresliť",
        (AppLanguage::Cz, "draw") => "Kreslit",

        (AppLanguage::En, "mixer") => "Mixer",
        (AppLanguage::Sk, "mixer") => "Mixér",
        (AppLanguage::Cz, "mixer") => "Mixér",

        (AppLanguage::En, "privacy") => "Privacy",
        (AppLanguage::Sk, "privacy") => "Súkromie",
        (AppLanguage::Cz, "privacy") => "Soukromí",

        (AppLanguage::En, "language") => "Language",
        (AppLanguage::Sk, "language") => "Jazyk",
        (AppLanguage::Cz, "language") => "Jazyk",

        // Chat Readability & Slow-Read Engine
        (AppLanguage::En, "chat_speed") => "Reading Speed",
        (AppLanguage::Sk, "chat_speed") => "Rýchlosť čítania",
        (AppLanguage::Cz, "chat_speed") => "Rychlost čtení",

        (AppLanguage::En, "chat_display") => "Chat Display",
        (AppLanguage::Sk, "chat_display") => "Zobrazenie chatu",
        (AppLanguage::Cz, "chat_display") => "Zobrazení chatu",

        (AppLanguage::En, "chat_filter_all") => "All",
        (AppLanguage::Sk, "chat_filter_all") => "Všetko",
        (AppLanguage::Cz, "chat_filter_all") => "Vše",

        (AppLanguage::En, "chat_filter_qa") => "Questions & @",
        (AppLanguage::Sk, "chat_filter_qa") => "Otázky & @",
        (AppLanguage::Cz, "chat_filter_qa") => "Otázky & @",

        (AppLanguage::En, "chat_filter_vip") => "VIP / Mod",
        (AppLanguage::Sk, "chat_filter_vip") => "VIP / Mod",
        (AppLanguage::Cz, "chat_filter_vip") => "VIP / Mod",

        (AppLanguage::En, "chat_filter_subs") => "Subs & Alerts",
        (AppLanguage::Sk, "chat_filter_subs") => "Suby & Alerty",
        (AppLanguage::Cz, "chat_filter_subs") => "Suby & Alerty",

        (AppLanguage::En, "chat_hover_paused") => "Paused — hover off to resume",
        (AppLanguage::Sk, "chat_hover_paused") => "Pozastavené — odíď myšou pre obnovenie",
        (AppLanguage::Cz, "chat_hover_paused") => "Pozastaveno — odjeď myší pro obnovení",

        (AppLanguage::En, "chat_jump_live") => "Jump to Live",
        (AppLanguage::Sk, "chat_jump_live") => "Skočiť naživo",
        (AppLanguage::Cz, "chat_jump_live") => "Skočit živě",

        (AppLanguage::En, "chat_unread") => "New messages",
        (AppLanguage::Sk, "chat_unread") => "Nové správy",
        (AppLanguage::Cz, "chat_unread") => "Nové zprávy",

        (AppLanguage::En, "chat_pin") => "Pin",
        (AppLanguage::Sk, "chat_pin") => "Pripnúť",
        (AppLanguage::Cz, "chat_pin") => "Připnout",

        (AppLanguage::En, "chat_pinned") => "Pinned",
        (AppLanguage::Sk, "chat_pinned") => "Pripnuté",
        (AppLanguage::Cz, "chat_pinned") => "Připnuté",

        (AppLanguage::En, "bot_overview") => "Overview & Identity",
        (AppLanguage::Sk, "bot_overview") => "Prehľad a identita",
        (AppLanguage::Cz, "bot_overview") => "Přehled a identita",

        (AppLanguage::En, "bot_commands") => "Commands",
        (AppLanguage::Sk, "bot_commands") => "Príkazy",
        (AppLanguage::Cz, "bot_commands") => "Příkazy",

        (AppLanguage::En, "bot_timers") => "Timers",
        (AppLanguage::Sk, "bot_timers") => "Časovače",
        (AppLanguage::Cz, "bot_timers") => "Časovače",

        (AppLanguage::En, "bot_automod") => "AutoMod & Ban Words",
        (AppLanguage::Sk, "bot_automod") => "AutoMod a zakázané slová",
        (AppLanguage::Cz, "bot_automod") => "AutoMod a zakázaná slova",

        (AppLanguage::En, "bot_loyalty") => "Loyalty, Quotes & Fun",
        (AppLanguage::Sk, "bot_loyalty") => "Vernost, hlášky a hry",
        (AppLanguage::Cz, "bot_loyalty") => "Věrnost, hlášky a hry",

        (AppLanguage::En, "hate_raid_shield") => "Anti-Hate-Raid Shield",
        (AppLanguage::Sk, "hate_raid_shield") => "Anti-Hate-Raid štít",
        (AppLanguage::Cz, "hate_raid_shield") => "Anti-Hate-Raid štít",

        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i18n_en_sk_cz_lookups_return_localized_strings() {
        assert_eq!(tr(AppLanguage::En, "go_live"), "Go Live");
        assert_eq!(tr(AppLanguage::Sk, "go_live"), "Spustiť");
        assert_eq!(tr(AppLanguage::Cz, "go_live"), "Vysílat");

        assert_eq!(tr(AppLanguage::En, "studio_mode"), "Studio Mode");
        assert_eq!(tr(AppLanguage::Sk, "studio_mode"), "Štúdio režim");
        assert_eq!(tr(AppLanguage::Cz, "studio_mode"), "Studio režim");

        assert_eq!(tr(AppLanguage::En, "add_source"), "Add Source");
        assert_eq!(tr(AppLanguage::Sk, "add_source"), "Pridať zdroj");
        assert_eq!(tr(AppLanguage::Cz, "add_source"), "Přidat zdroj");

        assert_eq!(tr(AppLanguage::Sk, "choose_scene"), "1. Vybrať scénu");
        assert_eq!(tr(AppLanguage::Cz, "choose_scene"), "1. Vybrat scénu");
    }
}
