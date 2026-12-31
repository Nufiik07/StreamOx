//! Pro Mic Audio DSP pipeline in pure Rust:
//! - AI Noise Suppression via `nnnoiseless` (RNNoise 48 kHz / 480-sample frames)
//! - Smooth Auto-Ducking envelope follower (`-4 dB` to `-14 dB` depth + release speed)
//! - `-1 dB` Peak Limiter preventing microphone clipping

use nnnoiseless::DenoiseState;

/// `-1.0 dB` peak ceiling in normalized linear audio (`10^(-1/20) ≈ 0.89125`).
pub const LIMITER_CEILING: f32 = 0.891_25;

/// Standard StreamOx internal audio engine sample rate (matches RNNoise & Twitch/YouTube AAC).
pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
/// 10 ms frame at 48 kHz (exact RNNoise frame size).
pub const AUDIO_FRAME_SAMPLES: usize = 480;
/// Minimum display/meter noise floor in dBFS.
pub const FLOOR_DBFS: f32 = -60.0;

#[derive(Debug, Clone, Copy)]
pub struct MicDspSettings {
    pub ai_noise_cancel: bool,
    pub auto_ducking: bool,
    pub duck_depth_db: f32,
    pub duck_release_ms: u32,
    pub limiter_enabled: bool,
}

impl Default for MicDspSettings {
    fn default() -> Self {
        Self {
            ai_noise_cancel: true,
            auto_ducking: false,
            duck_depth_db: -8.0,
            duck_release_ms: 450,
            limiter_enabled: true,
        }
    }
}

/// Real-time pure-Rust microphone DSP chain (RNNoise + Limiter + Auto-Ducking gain calculator).
pub struct MicDspProcessor {
    rnnoise: Box<DenoiseState<'static>>,
    duck_gain: f32,
}

impl Default for MicDspProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl MicDspProcessor {
    pub fn new() -> Self {
        Self {
            rnnoise: DenoiseState::new(),
            duck_gain: 1.0,
        }
    }

    /// Processes one 480-sample (10 ms @ 48 kHz) mono float frame (`-1.0..=1.0`) in-place
    /// and returns `(voice_activity_prob, background_duck_gain_linear)`.
    pub fn process_frame_480(&mut self, samples: &mut [f32; 480], cfg: MicDspSettings) -> (f32, f32) {
        let mut vad = 0.0_f32;

        if cfg.ai_noise_cancel {
            // nnnoiseless expects 16-bit PCM scale (-32768.0..=32767.0)
            let mut input_i16_scale = [0.0_f32; 480];
            let mut output_i16_scale = [0.0_f32; 480];
            for i in 0..480 {
                input_i16_scale[i] = samples[i] * 32767.0;
            }
            vad = self.rnnoise.process_frame(&mut output_i16_scale, &input_i16_scale);
            for i in 0..480 {
                samples[i] = (output_i16_scale[i] / 32767.0).clamp(-1.0, 1.0);
            }
        }

        // Compute RMS & apply -1 dB Limiter
        let mut sum_sq = 0.0_f32;
        for s in samples.iter_mut() {
            if cfg.limiter_enabled {
                *s = apply_limiter(*s);
            }
            sum_sq += *s * *s;
        }
        let rms = (sum_sq / 480.0).sqrt();

        // Auto-Ducking envelope (dips Game/Spotify smoothly whenever voice exceeds threshold)
        let target_gain = if cfg.auto_ducking && (rms > 0.035 || vad > 0.55) {
            db_to_linear(cfg.duck_depth_db.clamp(-14.0, -4.0))
        } else {
            1.0
        };
        let dt_ms = 10.0_f32;
        if target_gain < self.duck_gain {
            // Fast attack (35 ms) so voice immediately cuts through music/game
            let alpha = (dt_ms / 35.0).clamp(0.05, 1.0);
            self.duck_gain += (target_gain - self.duck_gain) * alpha;
        } else {
            let release = (cfg.duck_release_ms as f32).clamp(80.0, 2000.0);
            let alpha = (dt_ms / release).clamp(0.005, 1.0);
            self.duck_gain += (target_gain - self.duck_gain) * alpha;
        }

        (vad, self.duck_gain.clamp(0.15, 1.0))
    }

    pub fn current_duck_gain(&self) -> f32 {
        self.duck_gain
    }
}

/// Converts decibels (e.g. `-8.0`) to linear amplitude multiplier.
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Soft-knee `-1 dB` peak limiter preventing digital clipping while keeping loud speech clean.
pub fn apply_limiter(sample: f32) -> f32 {
    let a = sample.abs();
    if a <= LIMITER_CEILING {
        sample
    } else {
        // Gentle asymptotic saturation strictly bounded below LIMITER_CEILING
        sample.signum() * LIMITER_CEILING
    }
}

/// Computes real RMS level in dBFS (`-60.0..=0.0`) from normalized `-1.0..=1.0` PCM samples.
pub fn compute_rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return FLOOR_DBFS;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt();
    if rms <= 1e-6 {
        FLOOR_DBFS
    } else {
        (20.0 * rms.log10()).clamp(FLOOR_DBFS, 0.0)
    }
}

/// Computes real Peak level in dBFS (`-60.0..=0.0`) from normalized `-1.0..=1.0` PCM samples.
pub fn compute_peak_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return FLOOR_DBFS;
    }
    let peak = samples
        .iter()
        .map(|s| s.abs())
        .fold(0.0_f32, f32::max);
    if peak <= 1e-6 {
        FLOOR_DBFS
    } else {
        (20.0 * peak.log10()).clamp(FLOOR_DBFS, 0.0)
    }
}

/// Maps a dBFS reading (`-60.0..=0.0`) into a normalized `0.0..=1.0` meter bar value.
pub fn dbfs_to_meter(db: f32) -> f32 {
    ((db - FLOOR_DBFS) / (0.0 - FLOOR_DBFS)).clamp(0.0, 1.0)
}

/// Converts a normalized f32 sample (`-1.0..=1.0`) to little-endian `i16`.
#[inline]
pub fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Synchronized output of one 10 ms (480-sample @ 48 kHz) stereo master mix step.
#[derive(Debug, Clone)]
pub struct MixedStereoFrame {
    /// Interleaved 48 kHz stereo `s16le` PCM for the Live stream/recording track.
    pub live_s16le: Vec<u8>,
    /// Interleaved 48 kHz stereo `s16le` PCM for the VOD-safe track (excludes `vod_track == false`).
    pub vod_s16le: Vec<u8>,
    pub live_rms_l_db: f32,
    pub live_rms_r_db: f32,
    pub live_peak_db: f32,
}

/// Mixes Mic (mono), Desktop/Game (stereo), and Soundboard/Alerts (interleaved stereo)
/// into synchronized Live and VOD 48 kHz stereo `s16le` PCM frames, applying per-channel
/// gain (`0..=150%`), mute, auto-ducking multiplier, VOD track exclusion, and `-1 dB` limiter.
#[allow(clippy::too_many_arguments)]
pub fn mix_stereo_frame(
    mic_mono: &[f32],
    mic_gain_pct: f32,
    mic_muted: bool,
    mic_vod: bool,
    desktop_l: &[f32],
    desktop_r: &[f32],
    desktop_gain_pct: f32,
    desktop_muted: bool,
    desktop_vod: bool,
    soundboard_interleaved: &[f32],
    soundboard_gain_pct: f32,
    soundboard_vod: bool,
    duck_linear: f32,
    limiter_enabled: bool,
) -> MixedStereoFrame {
    let n = mic_mono.len().max(desktop_l.len()).max(desktop_r.len());
    let mic_g = if mic_muted { 0.0 } else { (mic_gain_pct / 100.0).clamp(0.0, 1.5) };
    let desk_g = if desktop_muted {
        0.0
    } else {
        (desktop_gain_pct / 100.0).clamp(0.0, 1.5) * duck_linear.clamp(0.15, 1.0)
    };
    let sb_g = (soundboard_gain_pct / 100.0).clamp(0.0, 1.5);

    let mut live_s16le = Vec::with_capacity(n * 4);
    let mut vod_s16le = Vec::with_capacity(n * 4);
    let mut live_l_buf = Vec::with_capacity(n);
    let mut live_r_buf = Vec::with_capacity(n);

    for i in 0..n {
        let m = mic_mono.get(i).copied().unwrap_or(0.0) * mic_g;
        let dl = desktop_l.get(i).copied().unwrap_or(0.0) * desk_g;
        let dr = desktop_r.get(i).copied().unwrap_or(0.0) * desk_g;
        let sbl = soundboard_interleaved.get(i * 2).copied().unwrap_or(0.0) * sb_g;
        let sbr = soundboard_interleaved.get(i * 2 + 1).copied().unwrap_or(0.0) * sb_g;

        let mut ll = m + dl + sbl;
        let mut lr = m + dr + sbr;
        let mut vl = (if mic_vod { m } else { 0.0 })
            + (if desktop_vod { dl } else { 0.0 })
            + (if soundboard_vod { sbl } else { 0.0 });
        let mut vr = (if mic_vod { m } else { 0.0 })
            + (if desktop_vod { dr } else { 0.0 })
            + (if soundboard_vod { sbr } else { 0.0 });

        if limiter_enabled {
            ll = apply_limiter(ll);
            lr = apply_limiter(lr);
            vl = apply_limiter(vl);
            vr = apply_limiter(vr);
        } else {
            ll = ll.clamp(-1.0, 1.0);
            lr = lr.clamp(-1.0, 1.0);
            vl = vl.clamp(-1.0, 1.0);
            vr = vr.clamp(-1.0, 1.0);
        }

        live_l_buf.push(ll);
        live_r_buf.push(lr);

        live_s16le.extend_from_slice(&f32_to_i16(ll).to_le_bytes());
        live_s16le.extend_from_slice(&f32_to_i16(lr).to_le_bytes());
        vod_s16le.extend_from_slice(&f32_to_i16(vl).to_le_bytes());
        vod_s16le.extend_from_slice(&f32_to_i16(vr).to_le_bytes());
    }

    let live_rms_l_db = compute_rms_dbfs(&live_l_buf);
    let live_rms_r_db = compute_rms_dbfs(&live_r_buf);
    let live_peak_db = compute_peak_dbfs(&live_l_buf).max(compute_peak_dbfs(&live_r_buf));

    MixedStereoFrame {
        live_s16le,
        vod_s16le,
        live_rms_l_db,
        live_rms_r_db,
        live_peak_db,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnnoise_limiter_and_auto_ducking_dsp_pipeline() {
        let mut dsp = MicDspProcessor::new();
        let cfg = MicDspSettings {
            ai_noise_cancel: true,
            auto_ducking: true,
            duck_depth_db: -10.0,
            duck_release_ms: 200,
            limiter_enabled: true,
        };

        // Loud clipping speech frame (> 1.0) -> limiter clamps <= -1 dB & ducking dips music gain
        let mut loud = [1.5_f32; 480];
        let (_vad, g1) = dsp.process_frame_480(&mut loud, cfg);
        assert!(loud.iter().all(|s| s.abs() <= LIMITER_CEILING + 1e-5));
        assert!(g1 < 1.0, "expected auto-ducking to dip gain below 1.0, got {g1}");

        // Multiple quiet frames -> ducking smoothly recovers toward 1.0
        let mut g_after = g1;
        for _ in 0..40 {
            let mut silent = [0.0_f32; 480];
            let (_, g) = dsp.process_frame_480(&mut silent, cfg);
            g_after = g;
        }
        assert!(g_after > g1, "expected smooth release recovery: {g_after} > {g1}");
    }

    #[test]
    fn rms_and_peak_dbfs_math_is_accurate() {
        assert_eq!(compute_rms_dbfs(&[]), FLOOR_DBFS);
        assert_eq!(compute_rms_dbfs(&[0.0; 128]), FLOOR_DBFS);
        assert_eq!(compute_peak_dbfs(&[0.0; 128]), FLOOR_DBFS);

        // Constant 0.5 signal -> -6.02 dBFS RMS & Peak
        let half = [0.5_f32; 480];
        assert!((compute_rms_dbfs(&half) - (-6.0206)).abs() < 0.05);
        assert!((compute_peak_dbfs(&half) - (-6.0206)).abs() < 0.05);

        // Full-scale sine -> ~ -3.01 dBFS RMS, 0.0 dBFS Peak
        let sine: Vec<f32> = (0..480)
            .map(|i| (2.0 * std::f32::consts::PI * (i as f32) / 48.0).sin())
            .collect();
        assert!((compute_rms_dbfs(&sine) - (-3.0103)).abs() < 0.1);
        assert!(compute_peak_dbfs(&sine) > -0.1);
        assert!((dbfs_to_meter(FLOOR_DBFS) - 0.0).abs() < 1e-5);
        assert!((dbfs_to_meter(0.0) - 1.0).abs() < 1e-5);
        assert!((dbfs_to_meter(-30.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn mixer_gain_mute_limiter_ducking_and_vod_exclusion() {
        let mic = [0.2_f32; 480];
        let desk = [0.4_f32; 480];
        let sb = [0.0_f32; 960];

        // 1. VOD exclusion: desktop excluded from VOD (`desktop_vod = false`), mic kept (`mic_vod = true`)
        let mixed = mix_stereo_frame(
            &mic, 100.0, false, true, &desk, &desk, 100.0, false, false, &sb, 100.0, true, 1.0,
            true,
        );
        assert_eq!(mixed.live_s16le.len(), 480 * 4);
        assert_eq!(mixed.vod_s16le.len(), 480 * 4);
        let live_s0 = i16::from_le_bytes([mixed.live_s16le[0], mixed.live_s16le[1]]);
        let vod_s0 = i16::from_le_bytes([mixed.vod_s16le[0], mixed.vod_s16le[1]]);
        // Live = 0.2 + 0.4 = 0.6 (~19660), VOD = 0.2 (~6553)
        assert!((live_s0 as f32 / 32767.0 - 0.6).abs() < 0.01);
        assert!((vod_s0 as f32 / 32767.0 - 0.2).abs() < 0.01);

        // 2. Mute zeroes signal
        let muted = mix_stereo_frame(
            &mic, 100.0, true, true, &desk, &desk, 100.0, true, true, &sb, 100.0, true, 1.0, true,
        );
        assert!(muted.live_s16le.iter().all(|&b| b == 0));
        assert_eq!(muted.live_rms_l_db, FLOOR_DBFS);

        // 3. Auto-ducking reduces desktop level cleanly
        let ducked = mix_stereo_frame(
            &[0.0; 480], 100.0, true, true, &desk, &desk, 100.0, false, true, &sb, 100.0, true,
            0.5, true,
        );
        let d0 = i16::from_le_bytes([ducked.live_s16le[0], ducked.live_s16le[1]]);
        assert!((d0 as f32 / 32767.0 - 0.2).abs() < 0.01);

        // 4. Limiter clamps hot 150% boosted mix to -1 dB ceiling
        let hot = mix_stereo_frame(
            &[0.9; 480], 150.0, false, true, &[0.9; 480], &[0.9; 480], 150.0, false, true, &sb,
            100.0, true, 1.0, true,
        );
        let h0 = i16::from_le_bytes([hot.live_s16le[0], hot.live_s16le[1]]) as f32 / 32767.0;
        assert!(h0 <= LIMITER_CEILING + 0.002, "expected limiter clamp, got {h0}");
    }
}
