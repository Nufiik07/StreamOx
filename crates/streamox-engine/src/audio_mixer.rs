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
            });
        }
    }
    discovered
}

/// Computes how many mixer strips are currently excluded from Twitch VOD Track 2.
pub fn vod_excluded_count(channels: &[AudioChannelConfig]) -> usize {
    channels.iter().filter(|c| !c.vod_track && !c.muted).count()
}

/// Computes a smooth visual meter level (`0.0..=1.0`) for an audio strip based on gain, mute, and live phase.
pub fn compute_strip_meter(channel: &AudioChannelConfig, is_active: bool, time_secs: f64, idx: usize) -> f32 {
    if channel.muted || channel.gain_pct <= 0.5 || !is_active {
        return 0.0;
    }
    let phase = time_secs * (3.2 + (idx as f64) * 0.7) + (idx as f64) * 1.9;
    let wave = 0.35 + 0.30 * phase.sin().abs() + 0.15 * (phase * 2.3).cos().abs();
    ((wave as f32) * (channel.gain_pct / 100.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use streamox_core::default_audio_channels;

    #[test]
    fn default_channels_protect_spotify_from_vod() {
        let ch = default_audio_channels();
        assert_eq!(vod_excluded_count(&ch), 1);
    }

    #[test]
    fn muted_strip_meter_is_zero() {
        let mut ch = AudioChannelConfig::default();
        ch.muted = true;
        assert_eq!(compute_strip_meter(&ch, true, 1.5, 0), 0.0);
    }
}
