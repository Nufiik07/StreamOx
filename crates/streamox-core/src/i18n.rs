// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! 26-Language European & Global Locale Model + OS Auto-Detection for StreamOx.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppLanguage {
    #[default]
    En,
    De,
    Fr,
    Es,
    It,
    Pt,
    Nl,
    Sk,
    #[serde(alias = "cz")]
    Cs,
    Pl,
    Hu,
    Sl,
    Hr,
    Sv,
    #[serde(alias = "no")]
    Nb,
    Da,
    Fi,
    Et,
    Lv,
    Lt,
    Ro,
    Bg,
    Uk,
    Sr,
    El,
    Tr,
}

impl AppLanguage {
    /// Native display name of the language (shown in language pickers).
    pub fn label(self) -> &'static str {
        match self {
            AppLanguage::En => "English",
            AppLanguage::De => "Deutsch",
            AppLanguage::Fr => "Français",
            AppLanguage::Es => "Español",
            AppLanguage::It => "Italiano",
            AppLanguage::Pt => "Português",
            AppLanguage::Nl => "Nederlands",
            AppLanguage::Sk => "Slovenčina",
            AppLanguage::Cs => "Čeština",
            AppLanguage::Pl => "Polski",
            AppLanguage::Hu => "Magyar",
            AppLanguage::Sl => "Slovenščina",
            AppLanguage::Hr => "Hrvatski",
            AppLanguage::Sv => "Svenska",
            AppLanguage::Nb => "Norsk",
            AppLanguage::Da => "Dansk",
            AppLanguage::Fi => "Suomi",
            AppLanguage::Et => "Eesti",
            AppLanguage::Lv => "Latviešu",
            AppLanguage::Lt => "Lietuvių",
            AppLanguage::Ro => "Română",
            AppLanguage::Bg => "Български",
            AppLanguage::Uk => "Українська",
            AppLanguage::Sr => "Srpski",
            AppLanguage::El => "Ελληνικά",
            AppLanguage::Tr => "Türkçe",
        }
    }

    /// Lowercase ISO 639-1 locale code matching `locales/<code>.json`.
    pub fn iso_code(self) -> &'static str {
        match self {
            AppLanguage::En => "en",
            AppLanguage::De => "de",
            AppLanguage::Fr => "fr",
            AppLanguage::Es => "es",
            AppLanguage::It => "it",
            AppLanguage::Pt => "pt",
            AppLanguage::Nl => "nl",
            AppLanguage::Sk => "sk",
            AppLanguage::Cs => "cs",
            AppLanguage::Pl => "pl",
            AppLanguage::Hu => "hu",
            AppLanguage::Sl => "sl",
            AppLanguage::Hr => "hr",
            AppLanguage::Sv => "sv",
            AppLanguage::Nb => "nb",
            AppLanguage::Da => "da",
            AppLanguage::Fi => "fi",
            AppLanguage::Et => "et",
            AppLanguage::Lv => "lv",
            AppLanguage::Lt => "lt",
            AppLanguage::Ro => "ro",
            AppLanguage::Bg => "bg",
            AppLanguage::Uk => "uk",
            AppLanguage::Sr => "sr",
            AppLanguage::El => "el",
            AppLanguage::Tr => "tr",
        }
    }

    /// Uppercase ISO code (`EN`, `SK`, `CS`, `DE`, ...).
    pub fn code(self) -> &'static str {
        match self {
            AppLanguage::En => "EN",
            AppLanguage::De => "DE",
            AppLanguage::Fr => "FR",
            AppLanguage::Es => "ES",
            AppLanguage::It => "IT",
            AppLanguage::Pt => "PT",
            AppLanguage::Nl => "NL",
            AppLanguage::Sk => "SK",
            AppLanguage::Cs => "CS",
            AppLanguage::Pl => "PL",
            AppLanguage::Hu => "HU",
            AppLanguage::Sl => "SL",
            AppLanguage::Hr => "HR",
            AppLanguage::Sv => "SV",
            AppLanguage::Nb => "NB",
            AppLanguage::Da => "DA",
            AppLanguage::Fi => "FI",
            AppLanguage::Et => "ET",
            AppLanguage::Lv => "LV",
            AppLanguage::Lt => "LT",
            AppLanguage::Ro => "RO",
            AppLanguage::Bg => "BG",
            AppLanguage::Uk => "UK",
            AppLanguage::Sr => "SR",
            AppLanguage::El => "EL",
            AppLanguage::Tr => "TR",
        }
    }

    /// Formatted picker label such as `Slovenčina (SK)`, `Українська (UK)`, `Ελληνικά (EL)`.
    pub fn display_label(self) -> String {
        format!("{} ({})", self.label(), self.code())
    }

    /// All 26 supported languages in regional order.
    pub const fn all() -> [AppLanguage; 26] {
        [
            AppLanguage::En,
            AppLanguage::De,
            AppLanguage::Fr,
            AppLanguage::Es,
            AppLanguage::It,
            AppLanguage::Pt,
            AppLanguage::Nl,
            AppLanguage::Sk,
            AppLanguage::Cs,
            AppLanguage::Pl,
            AppLanguage::Hu,
            AppLanguage::Sl,
            AppLanguage::Hr,
            AppLanguage::Sv,
            AppLanguage::Nb,
            AppLanguage::Da,
            AppLanguage::Fi,
            AppLanguage::Et,
            AppLanguage::Lv,
            AppLanguage::Lt,
            AppLanguage::Ro,
            AppLanguage::Bg,
            AppLanguage::Uk,
            AppLanguage::Sr,
            AppLanguage::El,
            AppLanguage::Tr,
        ]
    }

    /// Parses BCP-47 / POSIX locale tags (e.g. `"sk-SK"`, `"cs_CZ.UTF-8"`, `"nb-NO"`, `"uk-UA"`, `"el-GR"`).
    pub fn from_locale_tag(tag: &str) -> Option<Self> {
        let primary = tag
            .trim()
            .split(['-', '_', '.', '@', ' '])
            .next()?
            .to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(AppLanguage::En),
            "de" => Some(AppLanguage::De),
            "fr" => Some(AppLanguage::Fr),
            "es" => Some(AppLanguage::Es),
            "it" => Some(AppLanguage::It),
            "pt" => Some(AppLanguage::Pt),
            "nl" => Some(AppLanguage::Nl),
            "sk" => Some(AppLanguage::Sk),
            "cs" | "cz" => Some(AppLanguage::Cs),
            "pl" => Some(AppLanguage::Pl),
            "hu" => Some(AppLanguage::Hu),
            "sl" => Some(AppLanguage::Sl),
            "hr" => Some(AppLanguage::Hr),
            "sv" => Some(AppLanguage::Sv),
            "nb" | "no" | "nn" => Some(AppLanguage::Nb),
            "da" => Some(AppLanguage::Da),
            "fi" => Some(AppLanguage::Fi),
            "et" => Some(AppLanguage::Et),
            "lv" => Some(AppLanguage::Lv),
            "lt" => Some(AppLanguage::Lt),
            "ro" => Some(AppLanguage::Ro),
            "bg" => Some(AppLanguage::Bg),
            "uk" => Some(AppLanguage::Uk),
            "sr" => Some(AppLanguage::Sr),
            "el" => Some(AppLanguage::El),
            "tr" => Some(AppLanguage::Tr),
            _ => None,
        }
    }
}

#[cfg(windows)]
extern "system" {
    fn GetUserDefaultLocaleName(lpLocaleName: *mut u16, cchLocaleName: i32) -> i32;
}

/// Auto-detects the OS UI language on fresh first launch (defaults cleanly to English if unsupported).
pub fn detect_os_language() -> AppLanguage {
    #[cfg(windows)]
    {
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            if let Some(lang) = AppLanguage::from_locale_tag(&tag) {
                return lang;
            }
        }
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(lang) = AppLanguage::from_locale_tag(&val) {
                return lang;
            }
        }
    }
    AppLanguage::En
}

/// Lightweight core lookup helper (full 26-language JSON catalog lives in `streamox-app/src/i18n.rs`).
pub fn tr(lang: AppLanguage, key: &str) -> &'static str {
    match (lang, key) {
        (AppLanguage::Sk, "go_live") => "Spustiť",
        (AppLanguage::Cs, "go_live") => "Vysílat",
        (AppLanguage::De, "go_live") => "Live gehen",
        (_, "go_live") => "Go Live",
        (AppLanguage::Sk, "studio_mode") => "Štúdio režim",
        (AppLanguage::Cs, "studio_mode") => "Studio režim",
        (_, "studio_mode") => "Studio Mode",
        (AppLanguage::Sk, "add_source") => "Pridať zdroj",
        (AppLanguage::Cs, "add_source") => "Přidat zdroj",
        (_, "add_source") => "Add Source",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_all_26_languages_and_parses_os_locale_tags() {
        assert_eq!(AppLanguage::all().len(), 26);
        assert_eq!(AppLanguage::from_locale_tag("sk-SK"), Some(AppLanguage::Sk));
        assert_eq!(AppLanguage::from_locale_tag("cs_CZ.UTF-8"), Some(AppLanguage::Cs));
        assert_eq!(AppLanguage::from_locale_tag("cz"), Some(AppLanguage::Cs));
        assert_eq!(AppLanguage::from_locale_tag("nb-NO"), Some(AppLanguage::Nb));
        assert_eq!(AppLanguage::from_locale_tag("no"), Some(AppLanguage::Nb));
        assert_eq!(AppLanguage::from_locale_tag("uk-UA"), Some(AppLanguage::Uk));
        assert_eq!(AppLanguage::from_locale_tag("el-GR"), Some(AppLanguage::El));
        assert_eq!(AppLanguage::from_locale_tag("tr-TR"), Some(AppLanguage::Tr));
        assert_eq!(AppLanguage::from_locale_tag("xx-ZZ"), None);
        assert_eq!(AppLanguage::Sk.display_label(), "Slovenčina (SK)");
        assert_eq!(AppLanguage::Uk.display_label(), "Українська (UK)");
        assert_eq!(AppLanguage::El.display_label(), "Ελληνικά (EL)");

        // Legacy `language = "cz"` in old config.toml deserializes seamlessly to Cs!
        let parsed: AppLanguage = serde_json::from_str("\"cz\"").unwrap();
        assert_eq!(parsed, AppLanguage::Cs);
    }
}
