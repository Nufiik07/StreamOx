//! Per-App Audio Mixer & 1-Click Twitch VOD Track architecture.
//!
//! Enumerates active Windows audio/game applications and models Windows 10/11
//! WASAPI Process Loopback (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`) routing
//! with clean fallback to FFmpeg `dshow` capture.

use crate::windows_enum::list_visible_windows;
use streamox_core::AudioChannelConfig;

/// Known audio-producing application signatures for quick discovery.
const KNOWN_AUDIO_APPS: &[(&str, &str, bool)] = &[
    ("Spotify.exe", "Spotify (DMCA Safe)", false),
    ("Discord.exe", "Discord", true),
    ("cs2.exe", "Counter-Strike 2", true),
    ("VALORANT-Win64-Shipping.exe", "VALORANT", true),
    ("League of Legends.exe", "League of Legends", true),
    ("RustClient.exe", "Rust", true),
    ("chrome.exe", "Google Chrome", false),
    ("msedge.exe", "Microsoft Edge", false),
    ("firefox.exe", "Firefox", false),
    ("vlc.exe", "VLC Media Player", false),
];

/// Windows 10/11 WASAPI process loopback activation constant (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`).
#[cfg(target_os = "windows")]
pub const WASAPI_PROCESS_LOOPBACK_MODE: u32 = 1;

/// Returns whether the current host supports Windows 10/11 Process Loopback routing.
pub fn supports_process_loopback() -> bool {
    cfg!(target_os = "windows")
}

/// Scans running visible Windows apps and returns newly discovered audio channels not yet in `existing`.
pub fn discover_audio_app_channels(existing: &[AudioChannelConfig]) -> Vec<AudioChannelConfig> {
    let windows = list_visible_windows();
    let mut discovered = Vec::new();

    for w in windows {
        let exe = w.exe_name.trim();
        if exe.is_empty() || exe.eq_ignore_ascii_case("streamox.exe") {
            continue;
        }
        let already = existing.iter().any(|c| c.exe_name.eq_ignore_ascii_case(exe))
            || discovered.iter().any(|c: &AudioChannelConfig| c.exe_name.eq_ignore_ascii_case(exe));
        if already {
            continue;
        }
        if let Some((_, friendly, default_vod)) = KNOWN_AUDIO_APPS
            .iter()
            .find(|(known, _, _)| known.eq_ignore_ascii_case(exe))
        {
            discovered.push(AudioChannelConfig {
                id: format!("app-{}", exe.to_lowercase()),
                label: (*friendly).to_string(),
                exe_name: exe.to_string(),
                gain_pct: 100.0,
                muted: false,
                vod_track: *default_vod,
                window_title: w.title.clone(),
                window_class: w.window_class.clone(),
                target_pid: w.pid,
                ..Default::default()
            });
        }
    }
    discovered
}

/// Computes how many mixer strips are currently excluded from Twitch VOD Track 2.
pub fn vod_excluded_count(channels: &[AudioChannelConfig]) -> usize {
    channels.iter().filter(|c| !c.vod_track && !c.muted).count()
}

/// Legacy compatibility helper (returns `0.0` — real-time WASAPI RMS/Peak dBFS metering
/// is supplied directly by [`crate::wasapi_audio::RealAudioEngine::strip_meter`]).
pub fn compute_strip_meter(_channel: &AudioChannelConfig, _is_active: bool, _time_secs: f64, _idx: usize) -> f32 {
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use streamox_core::default_audio_channels;

    #[test]
    fn default_mixer_starts_with_only_two_os_global_channels() {
        let ch = default_audio_channels();
        assert_eq!(ch.len(), 2, "Fresh mixer must only include Mic/Aux and Desktop Audio");
        assert_eq!(ch[0].id, "mic");
        assert_eq!(ch[0].label, "Mic/Aux");
        assert_eq!(ch[1].id, "desktop");
        assert_eq!(ch[1].label, "Desktop Audio");
        assert!(
            !ch.iter().any(|c| c.id == "spotify" || c.id == "discord" || c.id == "game"),
            "Default mixer must not pre-add Spotify, Discord, or Game Audio"
        );
        assert_eq!(vod_excluded_count(&ch), 0);
    }

    #[test]
    fn muted_strip_meter_is_zero() {
        let ch = AudioChannelConfig {
            muted: true,
            ..Default::default()
        };
        assert_eq!(compute_strip_meter(&ch, true, 1.5, 0), 0.0);
    }
}
