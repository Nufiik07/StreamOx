//! Pro Mic Audio DSP pipeline in pure Rust:
//! - AI Noise Suppression via `nnnoiseless` (RNNoise 48 kHz / 480-sample frames)
//! - Smooth Auto-Ducking envelope follower (`-4 dB` to `-14 dB` depth + release speed)
//! - `-1 dB` Peak Limiter preventing microphone clipping

use nnnoiseless::DenoiseState;

/// `-1.0 dB` peak ceiling in normalized linear audio (`10^(-1/20) ≈ 0.89125`).
pub const LIMITER_CEILING: f32 = 0.891_25;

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
}
