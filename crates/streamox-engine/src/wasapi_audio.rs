// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Real-time Windows WASAPI Audio Engine (`cpal` + `nnnoiseless` RNNoise + Named Pipe FFmpeg feeder).
//!
//! Captures:
//! 1. Real Windows Microphone input (WASAPI) -> resampled to 48 kHz mono `f32`.
//! 2. Real Windows Desktop / Game audio (WASAPI Loopback on selected output device) -> 48 kHz stereo `f32`.
//! 3. Soundboard & Alert PCM injection (decoded via `rodio::Decoder` into 48 kHz stereo `f32`).
//!
//! Mixes all active sources at 48 kHz / 10 ms (480 samples) with genuine RNNoise AI noise
//! cancellation, `-1 dB` peak limiter, smooth auto-ducking envelope, real RMS/Peak dBFS
//! metering, optional live Mic Monitoring, 3-second Mic Signal Diagnostic, and dual Live/VOD
//! 48 kHz stereo `s16le` PCM feeds into FFmpeg over Windows Named Pipes (`\\.\pipe\...`).

use crate::dsp::{
    compute_peak_dbfs, compute_rms_dbfs, dbfs_to_meter, mix_stereo_frame, MicDspProcessor,
    MicDspSettings, AUDIO_FRAME_SAMPLES, AUDIO_SAMPLE_RATE, FLOOR_DBFS,
};
use crate::process_loopback::{run_process_loopback_worker, PROCESS_RING_CAP};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, StreamConfig};
use rodio::Source;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_core::{AppConfig, AudioMonitorMode, ChatHighlightKind};

static PIPE_SEQ: AtomicU64 = AtomicU64::new(1);

/// Real-time RMS & Peak meter reading for one audio bus (zero fake/simulated animation).
#[derive(Debug, Clone, Copy)]
pub struct ChannelMeterState {
    pub rms_l_db: f32,
    pub rms_r_db: f32,
    pub peak_l_db: f32,
    pub peak_r_db: f32,
    pub rms_l_norm: f32,
    pub rms_r_norm: f32,
    pub peak_norm: f32,
    pub has_signal: bool,
}

impl Default for ChannelMeterState {
    fn default() -> Self {
        Self {
            rms_l_db: FLOOR_DBFS,
            rms_r_db: FLOOR_DBFS,
            peak_l_db: FLOOR_DBFS,
            peak_r_db: FLOOR_DBFS,
            rms_l_norm: 0.0,
            rms_r_norm: 0.0,
            peak_norm: 0.0,
            has_signal: false,
        }
    }
}

/// Live mic check & WASAPI engine health diagnostic surfaced in Mixer & Settings.
#[derive(Debug, Clone)]
pub struct AudioDiagnostic {
    pub testing: bool,
    pub remaining_secs: f32,
    pub peak_db: f32,
    pub current_db: f32,
    pub signal_ok: bool,
    pub status_text: String,
    pub mic_stream_active: bool,
    pub desktop_stream_active: bool,
    pub monitor_stream_active: bool,
    pub desktop_feedback_guarded: bool,
    pub active_mic_name: String,
    pub active_desktop_name: String,
    pub active_monitor_name: String,
}

impl Default for AudioDiagnostic {
    fn default() -> Self {
        Self {
            testing: false,
            remaining_secs: 0.0,
            peak_db: FLOOR_DBFS,
            current_db: FLOOR_DBFS,
            signal_ok: false,
            status_text: "Ready — click Test Mic".into(),
            mic_stream_active: false,
            desktop_stream_active: false,
            monitor_stream_active: false,
            desktop_feedback_guarded: false,
            active_mic_name: "System Default".into(),
            active_desktop_name: "System Default".into(),
            active_monitor_name: "Default".into(),
        }
    }
}

/// Snapshot of real-time meters across all buses + per-application Process Loopback strips + current diagnostic.
#[derive(Debug, Clone, Default)]
pub struct AudioMeterSnapshot {
    pub mic: ChannelMeterState,
    pub desktop: ChannelMeterState,
    pub soundboard: ChannelMeterState,
    pub master: ChannelMeterState,
    pub app_meters: HashMap<String, ChannelMeterState>,
    pub duck_gain_linear: f32,
    pub diagnostic: AudioDiagnostic,
}

/// Active per-application Windows 10/11 WASAPI Process Loopback capture slot.
/// Spawned lazily ONLY when an Application Audio / Game Capture (Capture Audio) strip exists.
struct AppLoopbackSlot {
    target_pid: Arc<AtomicU32>,
    ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    gain_pct: f32,
    muted: bool,
    vod_track: bool,
    monitor_mode: AudioMonitorMode,
}

impl Drop for AppLoopbackSlot {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut q) = self.ring.lock() {
            q.clear();
            q.shrink_to_fit();
        }
    }
}

#[derive(Debug, Clone)]
struct AudioEngineControl {
    mic_device: Option<String>,
    desktop_device: Option<String>,
    monitor_device: Option<String>,
    mic_gain_pct: f32,
    mic_muted: bool,
    mic_vod: bool,
    mic_monitor_mode: AudioMonitorMode,
    desktop_gain_pct: f32,
    desktop_muted: bool,
    desktop_vod: bool,
    desktop_monitor_mode: AudioMonitorMode,
    soundboard_gain_pct: f32,
    soundboard_vod: bool,
    dsp: MicDspSettings,
    monitor_active: bool,
    desktop_feedback_guarded: bool,
    mic_test_until: Option<Instant>,
    mic_test_peak_db: f32,
    device_generation: u64,
    monitor_generation: u64,
}

impl Default for AudioEngineControl {
    fn default() -> Self {
        Self {
            mic_device: None,
            desktop_device: None,
            monitor_device: None,
            mic_gain_pct: 100.0,
            mic_muted: false,
            mic_vod: true,
            mic_monitor_mode: AudioMonitorMode::Off,
            desktop_gain_pct: 100.0,
            desktop_muted: false,
            desktop_vod: true,
            desktop_monitor_mode: AudioMonitorMode::Off,
            soundboard_gain_pct: 100.0,
            soundboard_vod: true,
            dsp: MicDspSettings::default(),
            monitor_active: false,
            desktop_feedback_guarded: false,
            mic_test_until: None,
            mic_test_peak_db: FLOOR_DBFS,
            device_generation: 1,
            monitor_generation: 1,
        }
    }
}

/// Detects whether monitoring `Desktop Audio` onto `monitoring_device` would cause an infinite
/// acoustic/loopback feedback echo because both target the exact same Windows playback endpoint.
pub fn is_desktop_monitor_feedback_loop(
    desktop_device: Option<&str>,
    monitoring_device: Option<&str>,
    system_default_output: Option<&str>,
) -> bool {
    let norm = |opt: Option<&str>| -> Option<String> {
        opt.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
    };
    let sys_def = norm(system_default_output);
    let desk = norm(desktop_device).or_else(|| sys_def.clone());
    let mon = norm(monitoring_device).or(sys_def);
    match (desk, mon) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Returns `true` when at least one channel actively routes audio to the lazy WASAPI monitor worker.
pub fn any_monitoring_active(
    mic_mode: AudioMonitorMode,
    desktop_mode: AudioMonitorMode,
    desktop_feedback_blocked: bool,
    app_modes: &[AudioMonitorMode],
) -> bool {
    mic_mode.sends_to_monitor()
        || (desktop_mode.sends_to_monitor() && !desktop_feedback_blocked)
        || app_modes.iter().any(|m| m.sends_to_monitor())
}

/// Pure, zero-allocation stereo channel router enforcing `AudioMonitorMode` semantics:
/// - `Off`: adds post-fader signal to `stream_l/r` only.
/// - `MonitorOnly`: adds post-fader signal to `monitor_l/r` only (muted from `stream_l/r`).
/// - `MonitorAndOutput`: adds post-fader signal to BOTH `stream_l/r` and `monitor_l/r`.
/// - When `feedback_blocked == true`, suppresses routing into `monitor_l/r` to prevent echo.
#[allow(clippy::too_many_arguments)]
pub fn route_channel_stereo(
    mode: AudioMonitorMode,
    muted: bool,
    feedback_blocked: bool,
    src_l: &[f32],
    src_r: &[f32],
    gain: f32,
    stream_l: &mut [f32],
    stream_r: &mut [f32],
    monitor_l: &mut [f32],
    monitor_r: &mut [f32],
) {
    if muted || gain <= 0.0 {
        return;
    }
    let to_stream = mode.sends_to_output();
    let to_monitor = mode.sends_to_monitor() && !feedback_blocked;
    if !to_stream && !to_monitor {
        return;
    }
    let n = src_l
        .len()
        .min(src_r.len())
        .min(stream_l.len())
        .min(stream_r.len())
        .min(monitor_l.len())
        .min(monitor_r.len());
    for i in 0..n {
        let sl = (src_l[i] * gain).clamp(-1.0, 1.0);
        let sr = (src_r[i] * gain).clamp(-1.0, 1.0);
        if to_stream {
            stream_l[i] = (stream_l[i] + sl).clamp(-1.0, 1.0);
            stream_r[i] = (stream_r[i] + sr).clamp(-1.0, 1.0);
        }
        if to_monitor {
            monitor_l[i] = (monitor_l[i] + sl).clamp(-1.0, 1.0);
            monitor_r[i] = (monitor_r[i] + sr).clamp(-1.0, 1.0);
        }
    }
}

struct PcmSubscriber {
    id: u64,
    vod_mix: bool,
    tx: tokio::sync::mpsc::Sender<Vec<u8>>,
}

/// Enumerates real active Windows WASAPI Input Devices (Microphones) with human-readable names.
pub fn list_wasapi_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                let n = name.trim().to_string();
                if !n.is_empty() && !out.iter().any(|x| x == &n) {
                    out.push(n);
                }
            }
        }
    }
    out
}

/// Enumerates real active Windows WASAPI Output Devices (Speakers/Headphones for Desktop Loopback).
pub fn list_wasapi_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                let n = name.trim().to_string();
                if !n.is_empty() && !out.iter().any(|x| x == &n) {
                    out.push(n);
                }
            }
        }
    }
    out
}

pub fn default_wasapi_input_name() -> Option<String> {
    cpal::default_host()
        .default_input_device()
        .and_then(|d| d.name().ok())
}

pub fn default_wasapi_output_name() -> Option<String> {
    cpal::default_host()
        .default_output_device()
        .and_then(|d| d.name().ok())
}

/// Shared real-time Windows WASAPI Audio Engine handle.
#[derive(Clone)]
pub struct RealAudioEngine {
    control: Arc<Mutex<AudioEngineControl>>,
    meters: Arc<Mutex<AudioMeterSnapshot>>,
    app_loopbacks: Arc<Mutex<HashMap<String, AppLoopbackSlot>>>,
    soundboard_queue: Arc<Mutex<VecDeque<f32>>>,
    subscribers: Arc<Mutex<Vec<PcmSubscriber>>>,
    running: Arc<AtomicBool>,
}

impl RealAudioEngine {
    /// Starts the background WASAPI Mic capture, Desktop Loopback capture, Monitor output,
    /// and 48 kHz 10 ms Master Mixer threads. Per-application Process Loopback threads are
    /// spawned lazily ONLY when an App Audio / Game Capture-with-audio strip is present.
    pub fn start(cfg: &AppConfig) -> Self {
        let control = Arc::new(Mutex::new(AudioEngineControl::default()));
        let meters = Arc::new(Mutex::new(AudioMeterSnapshot {
            duck_gain_linear: 1.0,
            ..Default::default()
        }));
        let app_loopbacks: Arc<Mutex<HashMap<String, AppLoopbackSlot>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let mic_ring: Arc<Mutex<VecDeque<f32>>> =
            Arc::new(Mutex::new(VecDeque::with_capacity(AUDIO_FRAME_SAMPLES * 8)));
        let desktop_ring: Arc<Mutex<VecDeque<(f32, f32)>>> =
            Arc::new(Mutex::new(VecDeque::with_capacity(AUDIO_FRAME_SAMPLES * 8)));
        // Lazy stereo monitor ring: 0 initial capacity until at least one channel enables monitoring
        let monitor_ring: Arc<Mutex<VecDeque<(f32, f32)>>> =
            Arc::new(Mutex::new(VecDeque::new()));
        let soundboard_queue: Arc<Mutex<VecDeque<f32>>> =
            Arc::new(Mutex::new(VecDeque::with_capacity(AUDIO_FRAME_SAMPLES * 32)));
        let subscribers: Arc<Mutex<Vec<PcmSubscriber>>> = Arc::new(Mutex::new(Vec::new()));
        let running = Arc::new(AtomicBool::new(true));

        let engine = Self {
            control: control.clone(),
            meters: meters.clone(),
            app_loopbacks: app_loopbacks.clone(),
            soundboard_queue: soundboard_queue.clone(),
            subscribers: subscribers.clone(),
            running: running.clone(),
        };
        engine.sync_from_config(cfg);

        // 1. Mic WASAPI input capture worker
        {
            let ctrl = control.clone();
            let ring = mic_ring.clone();
            let m = meters.clone();
            let run = running.clone();
            let _ = std::thread::Builder::new()
                .name("streamox-wasapi-mic".into())
                .spawn(move || mic_capture_loop(ctrl, ring, m, run));
        }

        // 2. Desktop / Game WASAPI Loopback capture worker
        {
            let ctrl = control.clone();
            let ring = desktop_ring.clone();
            let m = meters.clone();
            let run = running.clone();
            let _ = std::thread::Builder::new()
                .name("streamox-wasapi-loopback".into())
                .spawn(move || desktop_loopback_loop(ctrl, ring, m, run));
        }

        // 3. Lazy low-latency WASAPI Audio Monitor playback worker (opens ONLY when monitoring != Off)
        {
            let ctrl = control.clone();
            let mon = monitor_ring.clone();
            let m = meters.clone();
            let run = running.clone();
            let _ = std::thread::Builder::new()
                .name("streamox-wasapi-monitor".into())
                .spawn(move || monitor_output_loop(ctrl, mon, m, run));
        }

        // 4. 48 kHz 10 ms Master Mixer + DSP + Metering + Named Pipe broadcast thread
        {
            let ctrl = control.clone();
            let m = meters.clone();
            let apps = app_loopbacks.clone();
            let sb = soundboard_queue.clone();
            let subs = subscribers.clone();
            let run = running.clone();
            let _ = std::thread::Builder::new()
                .name("streamox-audio-mixer".into())
                .spawn(move || {
                    master_mixer_loop(
                        ctrl,
                        mic_ring,
                        desktop_ring,
                        monitor_ring,
                        apps,
                        sb,
                        m,
                        subs,
                        run,
                    )
                });
        }

        engine
    }

    /// Synchronizes all mixer gains, mutes, VOD flags, monitor modes, DSP toggles, and device selections from `AppConfig`.
    pub fn sync_from_config(&self, cfg: &AppConfig) {
        let sys_default_out = default_wasapi_output_name();
        let mut g = self.control.lock().unwrap();
        let dev_changed =
            g.mic_device != cfg.audio_device || g.desktop_device != cfg.desktop_audio_device;
        let mon_dev_changed = g.monitor_device != cfg.monitoring_device_id;
        g.mic_device = cfg.audio_device.clone();
        g.desktop_device = cfg.desktop_audio_device.clone();
        g.monitor_device = cfg.monitoring_device_id.clone();
        if dev_changed {
            g.device_generation = g.device_generation.wrapping_add(1);
        }
        if mon_dev_changed {
            g.monitor_generation = g.monitor_generation.wrapping_add(1);
        }

        // Extract Mic strip settings (honor legacy `cfg.mic_monitor_enabled` cleanly too)
        let mic_strip = cfg.audio_channels.iter().find(|c| c.id == "mic");
        g.mic_gain_pct = mic_strip.map(|c| c.gain_pct).unwrap_or(100.0);
        g.mic_muted = cfg.mic_muted || mic_strip.map(|c| c.muted).unwrap_or(false);
        g.mic_vod = mic_strip.map(|c| c.vod_track).unwrap_or(true);
        let strip_mic_mon = mic_strip.map(|c| c.monitor_mode).unwrap_or(AudioMonitorMode::Off);
        g.mic_monitor_mode = if strip_mic_mon != AudioMonitorMode::Off {
            strip_mic_mon
        } else if cfg.mic_monitor_enabled {
            AudioMonitorMode::MonitorAndOutput
        } else {
            AudioMonitorMode::Off
        };

        // Global Desktop Audio strip settings + Feedback Loop Guard
        let desk_strip = cfg.audio_channels.iter().find(|c| c.id == "desktop" || c.id == "game");
        g.desktop_gain_pct = desk_strip.map(|c| c.gain_pct).unwrap_or(100.0);
        g.desktop_muted = desk_strip.map(|c| c.muted).unwrap_or(false);
        g.desktop_vod = if cfg.vod_track_enabled {
            desk_strip.map(|c| c.vod_track).unwrap_or(true)
        } else {
            true
        };
        g.desktop_monitor_mode = desk_strip
            .map(|c| c.monitor_mode)
            .unwrap_or(AudioMonitorMode::Off);
        let feedback_loop = is_desktop_monitor_feedback_loop(
            cfg.desktop_audio_device.as_deref(),
            cfg.monitoring_device_id.as_deref(),
            sys_default_out.as_deref(),
        );
        g.desktop_feedback_guarded =
            g.desktop_monitor_mode.sends_to_monitor() && feedback_loop;

        let app_modes: Vec<AudioMonitorMode> = cfg
            .audio_channels
            .iter()
            .filter(|c| c.id != "mic" && c.id != "desktop")
            .map(|c| c.monitor_mode)
            .collect();
        g.monitor_active = any_monitoring_active(
            g.mic_monitor_mode,
            g.desktop_monitor_mode,
            feedback_loop,
            &app_modes,
        );

        g.dsp = MicDspSettings {
            ai_noise_cancel: cfg.mic_ai_noise_cancel,
            auto_ducking: cfg.mic_auto_ducking,
            duck_depth_db: cfg.mic_duck_depth_db,
            duck_release_ms: cfg.mic_duck_release_ms,
            limiter_enabled: cfg.mic_limiter_enabled,
        };
        let guarded_now = g.desktop_feedback_guarded;
        drop(g);
        if let Ok(mut m) = self.meters.lock() {
            m.diagnostic.desktop_feedback_guarded = guarded_now;
        }

        // Reconcile per-application WASAPI Process Loopback workers lazily (0 threads when none configured)
        let mut wanted_ids: HashSet<String> = HashSet::new();
        let mut slots = self.app_loopbacks.lock().unwrap();
        let is_running = self.running.load(Ordering::SeqCst);
        for ch in &cfg.audio_channels {
            if ch.id == "mic" || ch.id == "desktop" {
                continue;
            }
            wanted_ids.insert(ch.id.clone());
            if let Some(slot) = slots.get_mut(&ch.id) {
                slot.gain_pct = ch.gain_pct;
                slot.muted = ch.muted;
                slot.vod_track = if cfg.vod_track_enabled { ch.vod_track } else { true };
                slot.monitor_mode = ch.monitor_mode;
                slot.target_pid.store(ch.target_pid, Ordering::Relaxed);
            } else {
                let target_pid = Arc::new(AtomicU32::new(ch.target_pid));
                let ring = Arc::new(Mutex::new(VecDeque::with_capacity(PROCESS_RING_CAP)));
                let active = Arc::new(AtomicBool::new(false));
                let stop = Arc::new(AtomicBool::new(false));
                if is_running {
                    let tp = target_pid.clone();
                    let rg = ring.clone();
                    let ac = active.clone();
                    let st = stop.clone();
                    let run = self.running.clone();
                    let tname = format!("streamox-wasapi-app-{}", ch.id);
                    let _ = std::thread::Builder::new()
                        .name(tname)
                        .spawn(move || run_process_loopback_worker(tp, rg, ac, st, run));
                }
                slots.insert(
                    ch.id.clone(),
                    AppLoopbackSlot {
                        target_pid,
                        ring,
                        active,
                        stop,
                        gain_pct: ch.gain_pct,
                        muted: ch.muted,
                        vod_track: if cfg.vod_track_enabled { ch.vod_track } else { true },
                        monitor_mode: ch.monitor_mode,
                    },
                );
            }
        }
        slots.retain(|id, _| wanted_ids.contains(id));
    }

    /// Triggers a 3-second real microphone signal diagnostic check.
    pub fn start_mic_test(&self) {
        let mut g = self.control.lock().unwrap();
        g.mic_test_until = Some(Instant::now() + Duration::from_secs(3));
        g.mic_test_peak_db = FLOOR_DBFS;
    }

    /// Returns the latest genuine real-time RMS/Peak dBFS meter snapshot and diagnostic state.
    pub fn meters_snapshot(&self) -> AudioMeterSnapshot {
        self.meters.lock().unwrap().clone()
    }

    /// Creates an idle (non-capturing) engine instance for deterministic unit tests.
    #[cfg(test)]
    pub(crate) fn new_idle_for_test() -> Self {
        Self {
            control: Arc::new(Mutex::new(AudioEngineControl::default())),
            meters: Arc::new(Mutex::new(AudioMeterSnapshot {
                duck_gain_linear: 1.0,
                ..Default::default()
            })),
            app_loopbacks: Arc::new(Mutex::new(HashMap::new())),
            soundboard_queue: Arc::new(Mutex::new(VecDeque::new())),
            subscribers: Arc::new(Mutex::new(Vec::new())),
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Returns the real-time meter for a given strip id (`"mic"`, `"desktop"`, or per-app Process Loopback strips).
    /// Strictly returns `0.0` (`-60 dB`) whenever muted, silent, or no live WASAPI capture is active.
    pub fn strip_meter(&self, strip_id: &str, muted: bool, gain_pct: f32) -> ChannelMeterState {
        if muted || gain_pct <= 0.5 {
            return ChannelMeterState::default();
        }
        let snap = self.meters.lock().unwrap();
        if strip_id == "mic" {
            if !snap.diagnostic.mic_stream_active || !snap.mic.has_signal {
                return ChannelMeterState::default();
            }
            snap.mic
        } else if strip_id == "desktop" {
            if !snap.diagnostic.desktop_stream_active || !snap.desktop.has_signal {
                return ChannelMeterState::default();
            }
            snap.desktop
        } else {
            snap.app_meters
                .get(strip_id)
                .copied()
                .filter(|m| m.has_signal)
                .unwrap_or_default()
        }
    }

    /// Returns how many per-app Process Loopback capture slots are currently active.
    pub fn active_app_loopback_count(&self) -> usize {
        self.app_loopbacks
            .lock()
            .unwrap()
            .values()
            .filter(|s| s.active.load(Ordering::Relaxed))
            .count()
    }

    /// Injects interleaved 48 kHz stereo `f32` samples directly into the live stream & recording mix.
    pub fn inject_soundboard_pcm(&self, interleaved_stereo_48k: &[f32]) {
        if interleaved_stereo_48k.is_empty() {
            return;
        }
        let mut q = self.soundboard_queue.lock().unwrap();
        // Cap queue at ~15 seconds of stereo 48 kHz audio so memory stays strictly bounded
        let max_samples = (AUDIO_SAMPLE_RATE as usize) * 2 * 15;
        if q.len() + interleaved_stereo_48k.len() > max_samples {
            let drop_n = (q.len() + interleaved_stereo_48k.len()).saturating_sub(max_samples);
            for _ in 0..drop_n {
                q.pop_front();
            }
        }
        q.extend(interleaved_stereo_48k.iter().copied());
    }

    /// Decodes a local `.wav`, `.mp3`, or `.ogg` file on a background thread and injects it
    /// into the real-time stream/recording mix (at 48 kHz stereo).
    pub fn inject_audio_file(&self, path: &str, volume: f32) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        let owned = trimmed.to_string();
        let vol = volume.clamp(0.0, 1.5);
        let engine = self.clone();
        let _ = std::thread::Builder::new()
            .name("streamox-sb-decode".into())
            .spawn(move || {
                if let Ok(samples) = decode_file_to_stereo_48k(Path::new(&owned), vol) {
                    engine.inject_soundboard_pcm(&samples);
                }
            });
    }

    /// Clears queued soundboard PCM (used by "Stop All Sounds").
    pub fn clear_soundboard_queue(&self) {
        let mut q = self.soundboard_queue.lock().unwrap();
        q.clear();
        q.shrink_to_fit();
    }

    /// Plays a short, clean pure-Rust synthesized notification chime (or optional custom `.wav`)
    /// directly to the user's monitoring/playback device (never leaks into the FFmpeg stream mix).
    pub fn play_highlight_ping(
        &self,
        kind: ChatHighlightKind,
        volume: f32,
        custom_wav_path: &str,
    ) {
        let vol = volume.clamp(0.0, 1.0);
        if vol <= 0.005 {
            return;
        }
        let target_dev = self.control.lock().unwrap().monitor_device.clone();
        let custom_wav = custom_wav_path.trim().to_string();
        let _ = std::thread::Builder::new()
            .name("streamox-chat-ping".into())
            .spawn(move || {
                let pcm = if !custom_wav.is_empty() && Path::new(&custom_wav).exists() {
                    decode_file_to_stereo_48k(Path::new(&custom_wav), vol)
                        .unwrap_or_else(|_| synthesize_chime_stereo_48k(kind, vol))
                } else {
                    synthesize_chime_stereo_48k(kind, vol)
                };
                play_one_shot_stereo_48k(target_dev.as_deref(), &pcm);
            });
    }

    /// Reclaims idle queue capacity after streaming/recording stops.
    pub fn shrink_idle_buffers(&self) {
        {
            let mut sb = self.soundboard_queue.lock().unwrap();
            if sb.is_empty() && sb.capacity() > 0 {
                sb.shrink_to_fit();
            }
        }
        {
            let mut subs = self.subscribers.lock().unwrap();
            if subs.is_empty() && subs.capacity() > 0 {
                subs.shrink_to_fit();
            }
        }
    }

    /// Registers a subscriber receiving continuous 48 kHz stereo `s16le` PCM frames
    /// over a strictly bounded queue (cap = 4 frames / 40 ms anti-OOM backpressure).
    pub fn subscribe_pcm(
        &self,
        vod_mix: bool,
    ) -> (u64, tokio::sync::mpsc::Receiver<Vec<u8>>) {
        let id = PIPE_SEQ.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        self.subscribers
            .lock()
            .unwrap()
            .push(PcmSubscriber { id, vod_mix, tx });
        (id, rx)
    }

    pub fn unsubscribe_pcm(&self, id: u64) {
        self.subscribers.lock().unwrap().retain(|s| s.id != id);
    }

    pub fn shutdown(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

/// Synthesizes a clean, pleasant 2-note notification chime (48 kHz interleaved stereo `f32`, ~260 ms)
/// with distinct musical intervals for Donation, Kicks, Sub, Bits/SuperChat, and @Mention.
pub fn synthesize_chime_stereo_48k(kind: ChatHighlightKind, volume: f32) -> Vec<f32> {
    let vol = (volume.clamp(0.0, 1.0) * 0.35).clamp(0.0, 0.5);
    let (f1, f2): (f32, f32) = match kind {
        ChatHighlightKind::Donation => (880.0, 1318.5),       // Bright A5 -> E6
        ChatHighlightKind::Kicks => (740.0, 1108.7),          // Snappy F#5 -> C#6
        ChatHighlightKind::Subscription => (587.3, 880.0),    // Warm D5 -> A5
        ChatHighlightKind::BitsOrSuperChat => (659.3, 987.8), // Crisp E5 -> B5
        ChatHighlightKind::MentionOrQuestion => (523.3, 659.3), // Gentle C5 -> E5
    };
    let sr = AUDIO_SAMPLE_RATE as f32;
    let total_frames = (AUDIO_SAMPLE_RATE as usize * 260) / 1000;
    let split = total_frames * 42 / 100;
    let mut out = Vec::with_capacity(total_frames * 2);
    for i in 0..total_frames {
        let (freq, local_t) = if i < split {
            (f1, i as f32 / sr)
        } else {
            (f2, (i - split) as f32 / sr)
        };
        let env = (local_t * 95.0).min(1.0) * (-local_t * 14.0).exp();
        let s = (2.0 * std::f32::consts::PI * freq * local_t).sin() * env * vol;
        out.push(s);
        out.push(s);
    }
    out
}

fn play_one_shot_stereo_48k(device_name: Option<&str>, interleaved_stereo_48k: &[f32]) {
    if interleaved_stereo_48k.len() < 2 {
        return;
    }
    let Some((device, _)) = find_output_device(device_name) else {
        return;
    };
    let Ok(supported) = device.default_output_config() else {
        return;
    };
    let channels = supported.channels().max(1) as usize;
    let out_rate = supported.sample_rate().0.max(8000);
    let sample_fmt = supported.sample_format();
    let cfg: StreamConfig = supported.into();

    let src_frames = interleaved_stereo_48k.len() / 2;
    let dst_frames =
        ((src_frames as f64) * (out_rate as f64 / AUDIO_SAMPLE_RATE as f64)).round() as usize;
    let mut resampled: Vec<(f32, f32)> = Vec::with_capacity(dst_frames);
    for df in 0..dst_frames {
        let pos = df as f64 * (AUDIO_SAMPLE_RATE as f64 / out_rate as f64);
        let i0 = (pos.floor() as usize).min(src_frames.saturating_sub(1));
        let i1 = (i0 + 1).min(src_frames.saturating_sub(1));
        let t = (pos - i0 as f64) as f32;
        let l = interleaved_stereo_48k[i0 * 2]
            + (interleaved_stereo_48k[i1 * 2] - interleaved_stereo_48k[i0 * 2]) * t;
        let r = interleaved_stereo_48k[i0 * 2 + 1]
            + (interleaved_stereo_48k[i1 * 2 + 1] - interleaved_stereo_48k[i0 * 2 + 1]) * t;
        resampled.push((l, r));
    }

    let cursor = Arc::new(Mutex::new(0usize));
    let done = Arc::new(AtomicBool::new(false));
    let samples = Arc::new(resampled);
    let cur_cb = cursor.clone();
    let done_cb = done.clone();
    let sam_cb = samples.clone();

    let stream = match sample_fmt {
        SampleFormat::F32 => device.build_output_stream(
            &cfg,
            move |out: &mut [f32], _| {
                let mut idx = cur_cb.lock().unwrap();
                let frames = out.len() / channels;
                for f in 0..frames {
                    let (l, r) = if *idx < sam_cb.len() {
                        let p = sam_cb[*idx];
                        *idx += 1;
                        p
                    } else {
                        done_cb.store(true, Ordering::Relaxed);
                        (0.0, 0.0)
                    };
                    if channels == 1 {
                        out[f] = (l + r) * 0.5;
                    } else {
                        out[f * channels] = l;
                        out[f * channels + 1] = r;
                        for c in 2..channels {
                            out[f * channels + c] = 0.0;
                        }
                    }
                }
            },
            |_| {},
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &cfg,
            move |out: &mut [i16], _| {
                let mut idx = cur_cb.lock().unwrap();
                let frames = out.len() / channels;
                for f in 0..frames {
                    let (l, r) = if *idx < sam_cb.len() {
                        let p = sam_cb[*idx];
                        *idx += 1;
                        p
                    } else {
                        done_cb.store(true, Ordering::Relaxed);
                        (0.0, 0.0)
                    };
                    if channels == 1 {
                        out[f] = (((l + r) * 0.5).clamp(-1.0, 1.0) * 32767.0) as i16;
                    } else {
                        out[f * channels] = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
                        out[f * channels + 1] = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
                        for c in 2..channels {
                            out[f * channels + c] = 0;
                        }
                    }
                }
            },
            |_| {},
            None,
        ),
        _ => return,
    };

    if let Ok(st) = stream {
        if st.play().is_ok() {
            let start = Instant::now();
            while !done.load(Ordering::Relaxed) && start.elapsed() < Duration::from_millis(600) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// Decodes a `.wav`/`.mp3`/`.ogg` file into interleaved 48 kHz stereo `f32` PCM samples.
fn decode_file_to_stereo_48k(path: &Path, volume: f32) -> anyhow::Result<Vec<f32>> {
    let file = File::open(path)?;
    let dec = rodio::Decoder::new(BufReader::new(file))?;
    let src_rate = dec.sample_rate().max(8000);
    let src_ch = dec.channels().max(1) as usize;
    let raw: Vec<f32> = dec.convert_samples::<f32>().collect();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let src_frames = raw.len() / src_ch;
    let dst_frames =
        ((src_frames as f64) * (AUDIO_SAMPLE_RATE as f64 / src_rate as f64)).round() as usize;
    let mut out = Vec::with_capacity(dst_frames * 2);
    for df in 0..dst_frames {
        let pos = (df as f64) * (src_rate as f64 / AUDIO_SAMPLE_RATE as f64);
        let i0 = (pos.floor() as usize).min(src_frames.saturating_sub(1));
        let i1 = (i0 + 1).min(src_frames.saturating_sub(1));
        let frac = (pos - i0 as f64) as f32;
        let l0 = raw[i0 * src_ch];
        let r0 = if src_ch >= 2 { raw[i0 * src_ch + 1] } else { l0 };
        let l1 = raw[i1 * src_ch];
        let r1 = if src_ch >= 2 { raw[i1 * src_ch + 1] } else { l1 };
        out.push(((l0 + (l1 - l0) * frac) * volume).clamp(-1.0, 1.0));
        out.push(((r0 + (r1 - r0) * frac) * volume).clamp(-1.0, 1.0));
    }
    Ok(out)
}

/// Handle for a running Windows Named Pipe FFmpeg audio feeder. Cancels cleanly on drop.
pub struct AudioPipeFeederHandle {
    pub pipe_path: String,
    engine: RealAudioEngine,
    sub_id: u64,
    cancel: Arc<AtomicBool>,
}

impl AudioPipeFeederHandle {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.engine.unsubscribe_pcm(self.sub_id);
    }
}

impl Drop for AudioPipeFeederHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Creates a Windows Named Pipe (`\\.\pipe\streamox_audio_<tag>_<pid>_<seq>`) and spawns
/// a tokio task that feeds real-time 48 kHz stereo `s16le` PCM into FFmpeg once FFmpeg connects.
#[cfg(windows)]
pub fn spawn_named_pipe_audio_feeder(
    engine: &RealAudioEngine,
    tag: &str,
    vod_mix: bool,
) -> anyhow::Result<AudioPipeFeederHandle> {
    use tokio::io::{AsyncWriteExt, BufWriter};
    use tokio::net::windows::named_pipe::ServerOptions;

    let seq = PIPE_SEQ.fetch_add(1, Ordering::SeqCst);
    let pid = std::process::id();
    let pipe_path = format!(r"\\.\pipe\streamox_audio_{tag}_{pid}_{seq}");

    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .access_inbound(false)
        .access_outbound(true)
        .out_buffer_size(65_536)
        .create(&pipe_path)
        .map_err(|e| anyhow::anyhow!("failed to create audio named pipe {pipe_path}: {e}"))?;

    let (sub_id, mut rx) = engine.subscribe_pcm(vod_mix);
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_bg = cancel.clone();
    let eng_bg = engine.clone();

    tokio::spawn(async move {
        // Wait for FFmpeg to open the named pipe (with clean cancellation polling)
        let connected = tokio::select! {
            res = server.connect() => res.is_ok(),
            _ = async {
                while !cancel_bg.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            } => false,
        };
        if !connected {
            eng_bg.unsubscribe_pcm(sub_id);
            return;
        }

        // Wrap Windows Named Pipe in a 16 KB BufWriter to minimize per-frame write syscalls
        let mut pipe = BufWriter::with_capacity(16 * 1024, server);
        // Write one initial 10ms stereo silence frame immediately so FFmpeg stream probe completes instantaneously
        let init_silence = [0u8; AUDIO_FRAME_SAMPLES * 4];
        if pipe.write_all(&init_silence).await.is_err() || pipe.flush().await.is_err() {
            eng_bg.unsubscribe_pcm(sub_id);
            return;
        }
        while !cancel_bg.load(Ordering::SeqCst) {
            match rx.recv().await {
                Some(chunk) => {
                    if pipe.write_all(&chunk).await.is_err() {
                        break;
                    }
                    // Coalesce any immediately ready queued chunks before a single flush syscall
                    while let Ok(next) = rx.try_recv() {
                        if pipe.write_all(&next).await.is_err() {
                            break;
                        }
                    }
                    if pipe.flush().await.is_err() {
                        break;
                    }
                }
                None => break,
            }
        }
        let _ = pipe.flush().await;
        eng_bg.unsubscribe_pcm(sub_id);
    });

    Ok(AudioPipeFeederHandle {
        pipe_path,
        engine: engine.clone(),
        sub_id,
        cancel,
    })
}

#[cfg(not(windows))]
pub fn spawn_named_pipe_audio_feeder(
    engine: &RealAudioEngine,
    tag: &str,
    vod_mix: bool,
) -> anyhow::Result<AudioPipeFeederHandle> {
    let (sub_id, _rx) = engine.subscribe_pcm(vod_mix);
    Ok(AudioPipeFeederHandle {
        pipe_path: format!("/tmp/streamox_audio_{tag}.pcm"),
        engine: engine.clone(),
        sub_id,
        cancel: Arc::new(AtomicBool::new(false)),
    })
}

fn find_input_device(name: Option<&str>) -> Option<(cpal::Device, String)> {
    let host = cpal::default_host();
    if let Some(target) = name.filter(|s| !s.trim().is_empty()) {
        if let Ok(devs) = host.input_devices() {
            for d in devs {
                if let Ok(n) = d.name() {
                    if n.eq_ignore_ascii_case(target.trim()) {
                        return Some((d, n));
                    }
                }
            }
        }
    }
    let d = host.default_input_device()?;
    let n = d.name().unwrap_or_else(|_| "Default Microphone".into());
    Some((d, n))
}

fn find_output_device(name: Option<&str>) -> Option<(cpal::Device, String)> {
    let host = cpal::default_host();
    if let Some(target) = name.filter(|s| !s.trim().is_empty()) {
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                if let Ok(n) = d.name() {
                    if n.eq_ignore_ascii_case(target.trim()) {
                        return Some((d, n));
                    }
                }
            }
        }
    }
    let d = host.default_output_device()?;
    let n = d.name().unwrap_or_else(|_| "Default Output".into());
    Some((d, n))
}

fn push_resampled_mono(ring: &Arc<Mutex<VecDeque<f32>>>, mono: &[f32], src_rate: u32) {
    if mono.is_empty() {
        return;
    }
    let mut q = ring.lock().unwrap();
    let max_buf = AUDIO_FRAME_SAMPLES * 12;
    if src_rate == AUDIO_SAMPLE_RATE {
        q.extend(mono.iter().copied());
    } else {
        let ratio = src_rate as f64 / AUDIO_SAMPLE_RATE as f64;
        let out_len = ((mono.len() as f64) / ratio).round().max(1.0) as usize;
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let i0 = (pos.floor() as usize).min(mono.len() - 1);
            let i1 = (i0 + 1).min(mono.len() - 1);
            let frac = (pos - i0 as f64) as f32;
            q.push_back(mono[i0] + (mono[i1] - mono[i0]) * frac);
        }
    }
    while q.len() > max_buf {
        q.pop_front();
    }
}

fn push_resampled_stereo(
    ring: &Arc<Mutex<VecDeque<(f32, f32)>>>,
    frames: &[(f32, f32)],
    src_rate: u32,
) {
    if frames.is_empty() {
        return;
    }
    let mut q = ring.lock().unwrap();
    let max_buf = AUDIO_FRAME_SAMPLES * 12;
    if src_rate == AUDIO_SAMPLE_RATE {
        q.extend(frames.iter().copied());
    } else {
        let ratio = src_rate as f64 / AUDIO_SAMPLE_RATE as f64;
        let out_len = ((frames.len() as f64) / ratio).round().max(1.0) as usize;
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let i0 = (pos.floor() as usize).min(frames.len() - 1);
            let i1 = (i0 + 1).min(frames.len() - 1);
            let frac = (pos - i0 as f64) as f32;
            let l = frames[i0].0 + (frames[i1].0 - frames[i0].0) * frac;
            let r = frames[i0].1 + (frames[i1].1 - frames[i0].1) * frac;
            q.push_back((l, r));
        }
    }
    while q.len() > max_buf {
        q.pop_front();
    }
}

fn mic_capture_loop(
    control: Arc<Mutex<AudioEngineControl>>,
    mic_ring: Arc<Mutex<VecDeque<f32>>>,
    meters: Arc<Mutex<AudioMeterSnapshot>>,
    running: Arc<AtomicBool>,
) {
    while running.load(Ordering::SeqCst) {
        let (target_name, gen) = {
            let g = control.lock().unwrap();
            (g.mic_device.clone(), g.device_generation)
        };

        let Some((device, active_name)) = find_input_device(target_name.as_deref()) else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.mic_stream_active = false;
                m.diagnostic.active_mic_name = "No Microphone Found".into();
            }
            std::thread::sleep(Duration::from_millis(800));
            continue;
        };

        let supported = match device.default_input_config() {
            Ok(c) => c,
            Err(_) => {
                if let Ok(mut m) = meters.lock() {
                    m.diagnostic.mic_stream_active = false;
                }
                std::thread::sleep(Duration::from_millis(800));
                continue;
            }
        };

        let channels = supported.channels().max(1) as usize;
        let sample_rate = supported.sample_rate().0;
        let sample_fmt = supported.sample_format();
        let config: StreamConfig = supported.into();
        let ring_cb = mic_ring.clone();

        let err_fn = |_err| {};
        let mut mono_scratch: Vec<f32> = Vec::with_capacity(2048);
        let stream_res = match sample_fmt {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    let frames = data.len() / channels;
                    mono_scratch.clear();
                    for f in 0..frames {
                        let mut sum = 0.0_f32;
                        for c in 0..channels {
                            sum += data[f * channels + c];
                        }
                        mono_scratch.push(sum / channels as f32);
                    }
                    push_resampled_mono(&ring_cb, &mono_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let frames = data.len() / channels;
                    mono_scratch.clear();
                    for f in 0..frames {
                        let mut sum = 0.0_f32;
                        for c in 0..channels {
                            sum += data[f * channels + c] as f32 / 32768.0;
                        }
                        mono_scratch.push(sum / channels as f32);
                    }
                    push_resampled_mono(&ring_cb, &mono_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let frames = data.len() / channels;
                    mono_scratch.clear();
                    for f in 0..frames {
                        let mut sum = 0.0_f32;
                        for c in 0..channels {
                            sum += (data[f * channels + c] as f32 / 32768.0) - 1.0;
                        }
                        mono_scratch.push(sum / channels as f32);
                    }
                    push_resampled_mono(&ring_cb, &mono_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            _ => {
                std::thread::sleep(Duration::from_millis(800));
                continue;
            }
        };

        let Ok(stream) = stream_res else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.mic_stream_active = false;
            }
            std::thread::sleep(Duration::from_millis(800));
            continue;
        };

        if stream.play().is_err() {
            std::thread::sleep(Duration::from_millis(800));
            continue;
        }

        if let Ok(mut m) = meters.lock() {
            m.diagnostic.mic_stream_active = true;
            m.diagnostic.active_mic_name = active_name;
        }

        while running.load(Ordering::SeqCst) {
            let cur_gen = control.lock().unwrap().device_generation;
            if cur_gen != gen {
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
        drop(stream);
    }
}

/// Captures Windows Desktop / Game audio via WASAPI Loopback on the selected Output device.
/// In `cpal` on Windows WASAPI, opening `build_input_stream` on an output `Device` uses
/// `AUDCLNT_STREAMFLAGS_LOOPBACK` natively without virtual audio cables!
fn desktop_loopback_loop(
    control: Arc<Mutex<AudioEngineControl>>,
    desktop_ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    meters: Arc<Mutex<AudioMeterSnapshot>>,
    running: Arc<AtomicBool>,
) {
    while running.load(Ordering::SeqCst) {
        let (target_name, gen) = {
            let g = control.lock().unwrap();
            (g.desktop_device.clone(), g.device_generation)
        };

        let Some((device, active_name)) = find_output_device(target_name.as_deref()) else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.desktop_stream_active = false;
                m.diagnostic.active_desktop_name = "No Output Device Found".into();
            }
            std::thread::sleep(Duration::from_millis(800));
            continue;
        };

        let supported = match device.default_output_config() {
            Ok(c) => c,
            Err(_) => {
                if let Ok(mut m) = meters.lock() {
                    m.diagnostic.desktop_stream_active = false;
                }
                std::thread::sleep(Duration::from_millis(800));
                continue;
            }
        };

        let channels = supported.channels().max(1) as usize;
        let sample_rate = supported.sample_rate().0;
        let sample_fmt = supported.sample_format();
        let config: StreamConfig = supported.into();
        let ring_cb = desktop_ring.clone();

        let err_fn = |_err| {};
        let mut st_scratch: Vec<(f32, f32)> = Vec::with_capacity(2048);
        let stream_res = match sample_fmt {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    let frames = data.len() / channels;
                    st_scratch.clear();
                    for f in 0..frames {
                        let l = data[f * channels];
                        let r = if channels >= 2 { data[f * channels + 1] } else { l };
                        st_scratch.push((l, r));
                    }
                    push_resampled_stereo(&ring_cb, &st_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let frames = data.len() / channels;
                    st_scratch.clear();
                    for f in 0..frames {
                        let l = data[f * channels] as f32 / 32768.0;
                        let r = if channels >= 2 {
                            data[f * channels + 1] as f32 / 32768.0
                        } else {
                            l
                        };
                        st_scratch.push((l, r));
                    }
                    push_resampled_stereo(&ring_cb, &st_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let frames = data.len() / channels;
                    st_scratch.clear();
                    for f in 0..frames {
                        let l = (data[f * channels] as f32 / 32768.0) - 1.0;
                        let r = if channels >= 2 {
                            (data[f * channels + 1] as f32 / 32768.0) - 1.0
                        } else {
                            l
                        };
                        st_scratch.push((l, r));
                    }
                    push_resampled_stereo(&ring_cb, &st_scratch, sample_rate);
                },
                err_fn,
                None,
            ),
            _ => {
                std::thread::sleep(Duration::from_millis(800));
                continue;
            }
        };

        let Ok(stream) = stream_res else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.desktop_stream_active = false;
            }
            std::thread::sleep(Duration::from_millis(800));
            continue;
        };

        if stream.play().is_err() {
            std::thread::sleep(Duration::from_millis(800));
            continue;
        }

        if let Ok(mut m) = meters.lock() {
            m.diagnostic.desktop_stream_active = true;
            m.diagnostic.active_desktop_name = active_name;
        }

        while running.load(Ordering::SeqCst) {
            let cur_gen = control.lock().unwrap().device_generation;
            if cur_gen != gen {
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
        drop(stream);
    }
}

/// Lazy low-latency WASAPI Shared-Mode stereo monitor playback worker (~10–20 ms target buffer).
/// Opens the Windows playback stream ONLY while at least one channel has `monitor_mode != Off`;
/// closes and releases all buffers immediately when all channels return to `Off` (0% idle CPU/RAM).
fn monitor_output_loop(
    control: Arc<Mutex<AudioEngineControl>>,
    monitor_ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    meters: Arc<Mutex<AudioMeterSnapshot>>,
    running: Arc<AtomicBool>,
) {
    while running.load(Ordering::SeqCst) {
        let (enabled, target_dev, mon_gen) = {
            let g = control.lock().unwrap();
            (g.monitor_active, g.monitor_device.clone(), g.monitor_generation)
        };
        if !enabled {
            {
                let mut q = monitor_ring.lock().unwrap();
                if !q.is_empty() || q.capacity() > 0 {
                    q.clear();
                    q.shrink_to_fit();
                }
            }
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.monitor_stream_active = false;
            }
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }

        let Some((device, active_name)) = find_output_device(target_dev.as_deref()) else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.monitor_stream_active = false;
                m.diagnostic.active_monitor_name = "No Playback Device".into();
            }
            std::thread::sleep(Duration::from_millis(400));
            continue;
        };
        let Ok(supported) = device.default_output_config() else {
            std::thread::sleep(Duration::from_millis(400));
            continue;
        };

        let channels = supported.channels().max(1) as usize;
        let out_rate = supported.sample_rate().0.max(8000);
        let sample_fmt = supported.sample_format();
        let base_cfg: StreamConfig = supported.into();
        // Target ~10 ms low-latency shared-mode buffer; fall back to driver default if rejected
        let low_lat_frames = (out_rate / 100).clamp(256, 960);
        let low_lat_cfg = StreamConfig {
            buffer_size: BufferSize::Fixed(low_lat_frames),
            ..base_cfg.clone()
        };

        let build_for_cfg = |cfg: &StreamConfig| {
            let ring_cb = monitor_ring.clone();
            let err_fn = |_| {};
            // Linear step ratio for exact pitch if headset runs at 44.1 kHz instead of 48 kHz
            let step = AUDIO_SAMPLE_RATE as f64 / out_rate as f64;
            let mut frac_pos: f64 = 0.0;
            let mut cur_sample = (0.0_f32, 0.0_f32);
            let mut next_sample = (0.0_f32, 0.0_f32);
            match sample_fmt {
                SampleFormat::F32 => device.build_output_stream(
                    cfg,
                    move |out: &mut [f32], _| {
                        let mut q = ring_cb.lock().unwrap();
                        let frames = out.len() / channels;
                        for f in 0..frames {
                            let (l, r) = if out_rate == AUDIO_SAMPLE_RATE {
                                q.pop_front().unwrap_or((0.0, 0.0))
                            } else {
                                while frac_pos >= 1.0 {
                                    cur_sample = next_sample;
                                    next_sample = q.pop_front().unwrap_or((0.0, 0.0));
                                    frac_pos -= 1.0;
                                }
                                let t = frac_pos as f32;
                                let l = cur_sample.0 + (next_sample.0 - cur_sample.0) * t;
                                let r = cur_sample.1 + (next_sample.1 - cur_sample.1) * t;
                                frac_pos += step;
                                (l, r)
                            };
                            if channels == 1 {
                                out[f] = ((l + r) * 0.5).clamp(-1.0, 1.0);
                            } else {
                                out[f * channels] = l.clamp(-1.0, 1.0);
                                out[f * channels + 1] = r.clamp(-1.0, 1.0);
                                for c in 2..channels {
                                    out[f * channels + c] = 0.0;
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_output_stream(
                    cfg,
                    move |out: &mut [i16], _| {
                        let mut q = ring_cb.lock().unwrap();
                        let frames = out.len() / channels;
                        for f in 0..frames {
                            let (l, r) = q.pop_front().unwrap_or((0.0, 0.0));
                            let li = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
                            let ri = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
                            if channels == 1 {
                                out[f] = (((l + r) * 0.5).clamp(-1.0, 1.0) * 32767.0) as i16;
                            } else {
                                out[f * channels] = li;
                                out[f * channels + 1] = ri;
                                for c in 2..channels {
                                    out[f * channels + c] = 0;
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
            }
        };

        let Ok(stream) = build_for_cfg(&low_lat_cfg).or_else(|_| build_for_cfg(&base_cfg)) else {
            if let Ok(mut m) = meters.lock() {
                m.diagnostic.monitor_stream_active = false;
            }
            std::thread::sleep(Duration::from_millis(400));
            continue;
        };
        if stream.play().is_err() {
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        if let Ok(mut m) = meters.lock() {
            m.diagnostic.monitor_stream_active = true;
            m.diagnostic.active_monitor_name = active_name;
        }

        while running.load(Ordering::SeqCst) {
            let (still_on, cur_gen) = {
                let g = control.lock().unwrap();
                (g.monitor_active, g.monitor_generation)
            };
            if !still_on || cur_gen != mon_gen {
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        drop(stream);
        if let Ok(mut m) = meters.lock() {
            m.diagnostic.monitor_stream_active = false;
        }
    }
}

/// Silence floor threshold in dBFS below which low-level ADC hiss / digital noise
/// is clamped cleanly to `-60 dB` (`0.0` linear) so idle meters stay completely flat.
const SILENCE_FLOOR_DBFS: f32 = -54.0;

fn remove_dc_offset(samples: &mut [f32]) {
    if samples.is_empty() {
        return;
    }
    let mean = samples.iter().copied().sum::<f32>() / samples.len() as f32;
    if mean.abs() > 1e-6 {
        for s in samples.iter_mut() {
            *s -= mean;
        }
    }
}

fn update_meter_state(
    prev: ChannelMeterState,
    l_buf: &[f32],
    r_buf: &[f32],
    stream_active: bool,
) -> ChannelMeterState {
    if !stream_active {
        return ChannelMeterState::default();
    }
    let raw_rms_l = compute_rms_dbfs(l_buf);
    let raw_rms_r = compute_rms_dbfs(r_buf);
    let raw_peak_l = compute_peak_dbfs(l_buf);
    let raw_peak_r = compute_peak_dbfs(r_buf);

    let l_silent = raw_rms_l <= SILENCE_FLOOR_DBFS && raw_peak_l <= SILENCE_FLOOR_DBFS + 4.0;
    let r_silent = raw_rms_r <= SILENCE_FLOOR_DBFS && raw_peak_r <= SILENCE_FLOOR_DBFS + 4.0;

    let rms_l_db = if l_silent { FLOOR_DBFS } else { raw_rms_l };
    let rms_r_db = if r_silent { FLOOR_DBFS } else { raw_rms_r };
    let cur_peak_l = if l_silent { FLOOR_DBFS } else { raw_peak_l };
    let cur_peak_r = if r_silent { FLOOR_DBFS } else { raw_peak_r };

    // Smooth peak-hold decay (~35 dB/sec = 0.35 dB per 10 ms frame) strictly down to FLOOR_DBFS (-60 dB)
    let peak_l_db = cur_peak_l.max((prev.peak_l_db - 0.35).max(FLOOR_DBFS));
    let peak_r_db = cur_peak_r.max((prev.peak_r_db - 0.35).max(FLOOR_DBFS));
    let rms_l_norm = dbfs_to_meter(rms_l_db);
    let rms_r_norm = dbfs_to_meter(rms_r_db);
    let peak_norm = dbfs_to_meter(peak_l_db.max(peak_r_db));
    let has_signal = rms_l_norm > 0.0 || rms_r_norm > 0.0 || peak_norm > 0.0;
    ChannelMeterState {
        rms_l_db,
        rms_r_db,
        peak_l_db,
        peak_r_db,
        rms_l_norm,
        rms_r_norm,
        peak_norm,
        has_signal,
    }
}

#[allow(clippy::too_many_arguments)]
fn master_mixer_loop(
    control: Arc<Mutex<AudioEngineControl>>,
    mic_ring: Arc<Mutex<VecDeque<f32>>>,
    desktop_ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    monitor_ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    app_loopbacks: Arc<Mutex<HashMap<String, AppLoopbackSlot>>>,
    soundboard_queue: Arc<Mutex<VecDeque<f32>>>,
    meters: Arc<Mutex<AudioMeterSnapshot>>,
    subscribers: Arc<Mutex<Vec<PcmSubscriber>>>,
    running: Arc<AtomicBool>,
) {
    let mut dsp = MicDspProcessor::new();
    let frame_dur = Duration::from_millis(10);
    let mut next_tick = Instant::now();

    let mut mic_frame = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut desk_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut desk_r = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut sb_interleaved = [0.0_f32; AUDIO_FRAME_SAMPLES * 2];
    let mut sb_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut sb_r = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_l_scratch = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_r_scratch = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_live_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_live_r = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_vod_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut app_vod_r = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut mon_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut mon_r = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut dummy_stream_l = [0.0_f32; AUDIO_FRAME_SAMPLES];
    let mut dummy_stream_r = [0.0_f32; AUDIO_FRAME_SAMPLES];

    while running.load(Ordering::SeqCst) {
        let now = Instant::now();
        if next_tick > now {
            std::thread::sleep(next_tick - now);
        }
        next_tick += frame_dur;
        if Instant::now().saturating_duration_since(next_tick) > Duration::from_millis(100) {
            next_tick = Instant::now() + frame_dur;
        }

        // Snapshot control settings
        let ctrl = control.lock().unwrap().clone();

        // 1. Pop 480 mono mic samples (track whether real WASAPI audio arrived)
        let mut mic_got_samples = false;
        {
            let mut q = mic_ring.lock().unwrap();
            if q.is_empty() {
                mic_frame.fill(0.0);
            } else {
                mic_got_samples = true;
                for s in &mut mic_frame {
                    *s = q.pop_front().unwrap_or(0.0);
                }
            }
        }
        if mic_got_samples {
            remove_dc_offset(&mut mic_frame);
        }

        // 2. Pop 480 stereo desktop loopback samples
        let mut desk_got_samples = false;
        {
            let mut q = desktop_ring.lock().unwrap();
            if q.is_empty() {
                desk_l.fill(0.0);
                desk_r.fill(0.0);
            } else {
                desk_got_samples = true;
                for i in 0..AUDIO_FRAME_SAMPLES {
                    let (l, r) = q.pop_front().unwrap_or((0.0, 0.0));
                    desk_l[i] = l;
                    desk_r[i] = r;
                }
            }
        }

        // 3. Pop 480 interleaved stereo soundboard/alert samples
        let mut sb_got_samples = false;
        {
            let mut q = soundboard_queue.lock().unwrap();
            if q.is_empty() {
                sb_interleaved.fill(0.0);
                sb_l.fill(0.0);
                sb_r.fill(0.0);
            } else {
                sb_got_samples = true;
                for i in 0..AUDIO_FRAME_SAMPLES {
                    let l = q.pop_front().unwrap_or(0.0);
                    let r = q.pop_front().unwrap_or(0.0);
                    sb_interleaved[i * 2] = l;
                    sb_interleaved[i * 2 + 1] = r;
                    sb_l[i] = l;
                    sb_r[i] = r;
                }
            }
        }

        // 4. Run real Mic DSP only when live non-muted mic samples arrived (zero RNNoise residual on silence)
        let (_vad, duck_linear) = if mic_got_samples && !ctrl.mic_muted {
            dsp.process_frame_480(&mut mic_frame, ctrl.dsp)
        } else {
            mic_frame.fill(0.0);
            (0.0, 1.0)
        };

        // 5. Route post-DSP Mic & Desktop channels into the stereo Monitor mix (respecting feedback-loop guard)
        mon_l.fill(0.0);
        mon_r.fill(0.0);
        if ctrl.monitor_active {
            if ctrl.mic_monitor_mode.sends_to_monitor() && !ctrl.mic_muted {
                let mg = (ctrl.mic_gain_pct / 100.0).clamp(0.0, 1.5);
                route_channel_stereo(
                    AudioMonitorMode::MonitorOnly,
                    false,
                    false,
                    &mic_frame,
                    &mic_frame,
                    mg,
                    &mut dummy_stream_l,
                    &mut dummy_stream_r,
                    &mut mon_l,
                    &mut mon_r,
                );
            }
            if ctrl.desktop_monitor_mode.sends_to_monitor()
                && !ctrl.desktop_muted
                && !ctrl.desktop_feedback_guarded
            {
                let dg = (ctrl.desktop_gain_pct / 100.0).clamp(0.0, 1.5) * duck_linear;
                route_channel_stereo(
                    AudioMonitorMode::MonitorOnly,
                    false,
                    ctrl.desktop_feedback_guarded,
                    &desk_l,
                    &desk_r,
                    dg,
                    &mut dummy_stream_l,
                    &mut dummy_stream_r,
                    &mut mon_l,
                    &mut mon_r,
                );
            }
        }

        // 6. Compute real per-bus post-fader buffers for genuine RMS/Peak dBFS metering
        let mic_g = if ctrl.mic_muted {
            0.0
        } else {
            (ctrl.mic_gain_pct / 100.0).clamp(0.0, 1.5)
        };
        let mut mic_metered = [0.0_f32; AUDIO_FRAME_SAMPLES];
        for i in 0..AUDIO_FRAME_SAMPLES {
            mic_metered[i] = (mic_frame[i] * mic_g).clamp(-1.0, 1.0);
        }

        let desk_g = if ctrl.desktop_muted {
            0.0
        } else {
            (ctrl.desktop_gain_pct / 100.0).clamp(0.0, 1.5) * duck_linear
        };
        let mut desk_l_m = [0.0_f32; AUDIO_FRAME_SAMPLES];
        let mut desk_r_m = [0.0_f32; AUDIO_FRAME_SAMPLES];
        for i in 0..AUDIO_FRAME_SAMPLES {
            desk_l_m[i] = (desk_l[i] * desk_g).clamp(-1.0, 1.0);
            desk_r_m[i] = (desk_r[i] * desk_g).clamp(-1.0, 1.0);
        }

        // 6b. Drain active per-application WASAPI Process Loopback rings & meter each strip independently
        app_live_l.fill(0.0);
        app_live_r.fill(0.0);
        app_vod_l.fill(0.0);
        app_vod_r.fill(0.0);
        let mut updated_app_meters: Vec<(String, ChannelMeterState)> = Vec::new();
        {
            let slots = app_loopbacks.lock().unwrap();
            if !slots.is_empty() {
                let prev_map = meters.lock().unwrap().app_meters.clone();
                for (id, slot) in slots.iter() {
                    let mut got = false;
                    {
                        let mut q = slot.ring.lock().unwrap();
                        if q.is_empty() {
                            app_l_scratch.fill(0.0);
                            app_r_scratch.fill(0.0);
                        } else {
                            got = true;
                            for i in 0..AUDIO_FRAME_SAMPLES {
                                let (l, r) = q.pop_front().unwrap_or((0.0, 0.0));
                                app_l_scratch[i] = l;
                                app_r_scratch[i] = r;
                            }
                        }
                    }
                    let g = if slot.muted {
                        0.0
                    } else {
                        (slot.gain_pct / 100.0).clamp(0.0, 1.5) * duck_linear
                    };
                    if got && g > 0.0 {
                        let send_out = slot.monitor_mode.sends_to_output();
                        let send_mon = ctrl.monitor_active && slot.monitor_mode.sends_to_monitor();
                        for i in 0..AUDIO_FRAME_SAMPLES {
                            let sl = (app_l_scratch[i] * g).clamp(-1.0, 1.0);
                            let sr = (app_r_scratch[i] * g).clamp(-1.0, 1.0);
                            app_l_scratch[i] = sl;
                            app_r_scratch[i] = sr;
                            if send_out {
                                app_live_l[i] = (app_live_l[i] + sl).clamp(-1.0, 1.0);
                                app_live_r[i] = (app_live_r[i] + sr).clamp(-1.0, 1.0);
                                if slot.vod_track {
                                    app_vod_l[i] = (app_vod_l[i] + sl).clamp(-1.0, 1.0);
                                    app_vod_r[i] = (app_vod_r[i] + sr).clamp(-1.0, 1.0);
                                }
                            }
                            if send_mon {
                                mon_l[i] = (mon_l[i] + sl).clamp(-1.0, 1.0);
                                mon_r[i] = (mon_r[i] + sr).clamp(-1.0, 1.0);
                            }
                        }
                    } else {
                        app_l_scratch.fill(0.0);
                        app_r_scratch.fill(0.0);
                    }
                    let is_live = slot.active.load(Ordering::Relaxed) && !slot.muted && got;
                    let prev = prev_map.get(id).copied().unwrap_or_default();
                    let st = update_meter_state(prev, &app_l_scratch, &app_r_scratch, is_live);
                    updated_app_meters.push((id.clone(), st));
                }
            }
        }

        // 6c. Push low-latency stereo monitor frame (~20 ms max ring ceiling) ONLY when monitoring is active
        if ctrl.monitor_active {
            let mut mon = monitor_ring.lock().unwrap();
            for i in 0..AUDIO_FRAME_SAMPLES {
                mon.push_back((mon_l[i], mon_r[i]));
            }
            // Cap at 20 ms (960 frames @ 48 kHz) so voice monitoring stays ultra-responsive
            while mon.len() > AUDIO_FRAME_SAMPLES * 2 {
                mon.pop_front();
            }
        }

        // 7. Only allocate & serialize s16le PCM frames when FFmpeg stream/recording subscribers are active
        let has_subs = !subscribers.lock().unwrap().is_empty();
        let mic_muted_for_stream = ctrl.mic_muted || !ctrl.mic_monitor_mode.sends_to_output();
        let desk_muted_for_stream = ctrl.desktop_muted || !ctrl.desktop_monitor_mode.sends_to_output();
        let mixed = if has_subs {
            let mut mx = mix_stereo_frame(
                &mic_frame,
                ctrl.mic_gain_pct,
                mic_muted_for_stream,
                ctrl.mic_vod,
                &desk_l,
                &desk_r,
                ctrl.desktop_gain_pct,
                desk_muted_for_stream,
                ctrl.desktop_vod,
                &sb_interleaved,
                ctrl.soundboard_gain_pct,
                ctrl.soundboard_vod,
                duck_linear,
                ctrl.dsp.limiter_enabled,
            );
            // Sum active per-app Process Loopback PCM into live & VOD tracks
            if !updated_app_meters.is_empty() {
                for i in 0..AUDIO_FRAME_SAMPLES {
                    let al = app_live_l[i];
                    let ar = app_live_r[i];
                    if al != 0.0 || ar != 0.0 {
                        let base_l = i16::from_le_bytes([mx.live_s16le[i * 4], mx.live_s16le[i * 4 + 1]]) as f32 / 32767.0;
                        let base_r = i16::from_le_bytes([mx.live_s16le[i * 4 + 2], mx.live_s16le[i * 4 + 3]]) as f32 / 32767.0;
                        let nl = ((base_l + al).clamp(-1.0, 1.0) * 32767.0) as i16;
                        let nr = ((base_r + ar).clamp(-1.0, 1.0) * 32767.0) as i16;
                        mx.live_s16le[i * 4..i * 4 + 2].copy_from_slice(&nl.to_le_bytes());
                        mx.live_s16le[i * 4 + 2..i * 4 + 4].copy_from_slice(&nr.to_le_bytes());
                    }
                    let vl = app_vod_l[i];
                    let vr = app_vod_r[i];
                    if vl != 0.0 || vr != 0.0 {
                        let base_l = i16::from_le_bytes([mx.vod_s16le[i * 4], mx.vod_s16le[i * 4 + 1]]) as f32 / 32767.0;
                        let base_r = i16::from_le_bytes([mx.vod_s16le[i * 4 + 2], mx.vod_s16le[i * 4 + 3]]) as f32 / 32767.0;
                        let nl = ((base_l + vl).clamp(-1.0, 1.0) * 32767.0) as i16;
                        let nr = ((base_r + vr).clamp(-1.0, 1.0) * 32767.0) as i16;
                        mx.vod_s16le[i * 4..i * 4 + 2].copy_from_slice(&nl.to_le_bytes());
                        mx.vod_s16le[i * 4 + 2..i * 4 + 4].copy_from_slice(&nr.to_le_bytes());
                    }
                }
            }
            Some(mx)
        } else {
            None
        };

        // 8. Update genuine real-time meters & 3-second Mic Check diagnostic
        let raw_mic_db = compute_peak_dbfs(&mic_frame);
        let raw_mic_rms = compute_rms_dbfs(&mic_frame);
        {
            let mut m = meters.lock().unwrap();
            let mic_live = m.diagnostic.mic_stream_active && !ctrl.mic_muted;
            let desk_live = m.diagnostic.desktop_stream_active && !ctrl.desktop_muted;
            m.mic = update_meter_state(m.mic, &mic_metered, &mic_metered, mic_live && mic_got_samples);
            m.desktop = update_meter_state(m.desktop, &desk_l_m, &desk_r_m, desk_live && desk_got_samples);
            m.soundboard = update_meter_state(m.soundboard, &sb_l, &sb_r, sb_got_samples);
            m.app_meters.clear();
            for (id, st) in updated_app_meters {
                m.app_meters.insert(id, st);
            }
            if let Some(ref mx) = mixed {
                m.master.rms_l_db = mx.live_rms_l_db;
                m.master.rms_r_db = mx.live_rms_r_db;
                m.master.peak_l_db = mx
                    .live_peak_db
                    .max((m.master.peak_l_db - 0.35).max(FLOOR_DBFS));
                m.master.peak_r_db = m.master.peak_l_db;
            } else {
                m.master.rms_l_db = m.mic.rms_l_db.max(m.desktop.rms_l_db).max(m.soundboard.rms_l_db);
                m.master.rms_r_db = m.mic.rms_r_db.max(m.desktop.rms_r_db).max(m.soundboard.rms_r_db);
                m.master.peak_l_db = m.mic.peak_l_db.max(m.desktop.peak_l_db).max(m.soundboard.peak_l_db);
                m.master.peak_r_db = m.mic.peak_r_db.max(m.desktop.peak_r_db).max(m.soundboard.peak_r_db);
            }
            m.master.rms_l_norm = dbfs_to_meter(m.master.rms_l_db);
            m.master.rms_r_norm = dbfs_to_meter(m.master.rms_r_db);
            m.master.peak_norm = dbfs_to_meter(m.master.peak_l_db.max(m.master.peak_r_db));
            m.master.has_signal = m.master.rms_l_norm > 0.0 || m.master.rms_r_norm > 0.0;
            m.duck_gain_linear = duck_linear;

            // Update diagnostic state
            m.diagnostic.current_db = raw_mic_rms;
            if let Some(until) = ctrl.mic_test_until {
                let mut cg = control.lock().unwrap();
                cg.mic_test_peak_db = cg.mic_test_peak_db.max(raw_mic_db);
                let peak = cg.mic_test_peak_db;
                let now_t = Instant::now();
                if now_t < until {
                    let rem = (until - now_t).as_secs_f32();
                    m.diagnostic.testing = true;
                    m.diagnostic.remaining_secs = rem;
                    m.diagnostic.peak_db = peak;
                    m.diagnostic.signal_ok = peak > -45.0;
                    m.diagnostic.status_text = format!("Listening... ({rem:.1}s) peak {peak:.1} dB");
                } else {
                    cg.mic_test_until = None;
                    m.diagnostic.testing = false;
                    m.diagnostic.remaining_secs = 0.0;
                    m.diagnostic.peak_db = peak;
                    m.diagnostic.signal_ok = peak > -45.0;
                    m.diagnostic.status_text = if m.diagnostic.signal_ok {
                        format!("Audio OK — Signal Detected ({peak:.1} dB)")
                    } else if !m.diagnostic.mic_stream_active {
                        "No Mic Device Active — check Windows Sound Settings".into()
                    } else {
                        "No Mic Signal — check mute / Windows mic permissions".into()
                    };
                }
            } else if m.diagnostic.mic_stream_active && raw_mic_db > -45.0 {
                m.diagnostic.signal_ok = true;
                m.diagnostic.peak_db = m.diagnostic.peak_db.max(raw_mic_db);
                if m.diagnostic.status_text.starts_with("Ready") {
                    m.diagnostic.status_text =
                        format!("Audio OK — Signal Detected ({raw_mic_db:.1} dB)");
                }
            }
        }

        // 9. Broadcast synchronized PCM frames to all FFmpeg Named Pipe subscribers (non-blocking)
        if let Some(mixed) = mixed {
            let mut subs = subscribers.lock().unwrap();
            subs.retain(|s| {
                let data = if s.vod_mix {
                    mixed.vod_s16le.clone()
                } else {
                    mixed.live_s16le.clone()
                };
                match s.tx.try_send(data) {
                    Ok(()) => true,
                    Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => true, // Drop oldest frame, never block audio thread
                    Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => false,
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_and_idle_channels_report_zero_meter_level() {
        let eng = RealAudioEngine::new_idle_for_test();

        // Idle engine with no WASAPI capture active must report exact 0.0 (-60 dB) even at 150% gain
        let mic = eng.strip_meter("mic", false, 150.0);
        assert_eq!(mic.rms_l_norm, 0.0);
        assert_eq!(mic.rms_r_norm, 0.0);
        assert_eq!(mic.peak_norm, 0.0);
        assert_eq!(mic.rms_l_db, FLOOR_DBFS);
        assert!(!mic.has_signal);

        let desk = eng.strip_meter("desktop", false, 150.0);
        assert_eq!(desk.rms_l_norm, 0.0);
        assert_eq!(desk.rms_r_norm, 0.0);
        assert_eq!(desk.peak_norm, 0.0);
        assert_eq!(desk.rms_l_db, FLOOR_DBFS);
        assert!(!desk.has_signal);

        // Even with stream_active=true, pure zero silence & sub-floor ADC hiss must stay strictly 0.0
        let zeros = [0.0_f32; AUDIO_FRAME_SAMPLES];
        let m_zero = update_meter_state(ChannelMeterState::default(), &zeros, &zeros, true);
        assert_eq!(m_zero.rms_l_norm, 0.0);
        assert_eq!(m_zero.rms_r_norm, 0.0);
        assert_eq!(m_zero.peak_norm, 0.0);
        assert_eq!(m_zero.rms_l_db, FLOOR_DBFS);
        assert!(!m_zero.has_signal);

        // Tiny -58 dB thermal noise must also stay flat at 0.0
        let hiss = [0.001_f32; AUDIO_FRAME_SAMPLES];
        let m_hiss = update_meter_state(ChannelMeterState::default(), &hiss, &hiss, true);
        assert_eq!(m_hiss.rms_l_norm, 0.0);
        assert_eq!(m_hiss.peak_norm, 0.0);
        assert!(!m_hiss.has_signal);

        // Real audible signal (-12 dB) must register genuinely > 0.0
        let loud = [0.25_f32; AUDIO_FRAME_SAMPLES];
        let m_loud = update_meter_state(ChannelMeterState::default(), &loud, &loud, true);
        assert!(m_loud.rms_l_norm > 0.5);
        assert!(m_loud.has_signal);
    }

    #[test]
    fn audio_monitor_mode_routing_off_only_and_output() {
        let src_l = [0.4_f32; 8];
        let src_r = [0.2_f32; 8];

        // 1. Off -> stream mix ONLY, monitor mix stays silent
        let (mut sl, mut sr, mut ml, mut mr) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
        route_channel_stereo(AudioMonitorMode::Off, false, false, &src_l, &src_r, 1.0, &mut sl, &mut sr, &mut ml, &mut mr);
        assert!((sl[0] - 0.4).abs() < 1e-5 && (sr[0] - 0.2).abs() < 1e-5);
        assert_eq!(ml[0], 0.0);
        assert_eq!(mr[0], 0.0);

        // 2. MonitorOnly -> monitor mix ONLY, stream mix stays silent
        let (mut sl, mut sr, mut ml, mut mr) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
        route_channel_stereo(AudioMonitorMode::MonitorOnly, false, false, &src_l, &src_r, 1.0, &mut sl, &mut sr, &mut ml, &mut mr);
        assert_eq!(sl[0], 0.0);
        assert_eq!(sr[0], 0.0);
        assert!((ml[0] - 0.4).abs() < 1e-5 && (mr[0] - 0.2).abs() < 1e-5);

        // 3. MonitorAndOutput -> BOTH stream mix AND monitor mix receive post-fader audio
        let (mut sl, mut sr, mut ml, mut mr) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
        route_channel_stereo(AudioMonitorMode::MonitorAndOutput, false, false, &src_l, &src_r, 0.5, &mut sl, &mut sr, &mut ml, &mut mr);
        assert!((sl[0] - 0.2).abs() < 1e-5 && (sr[0] - 0.1).abs() < 1e-5);
        assert!((ml[0] - 0.2).abs() < 1e-5 && (mr[0] - 0.1).abs() < 1e-5);

        // 4. Muted channel sends to NEITHER stream nor monitor
        let (mut sl, mut sr, mut ml, mut mr) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
        route_channel_stereo(AudioMonitorMode::MonitorAndOutput, true, false, &src_l, &src_r, 1.0, &mut sl, &mut sr, &mut ml, &mut mr);
        assert_eq!(sl[0], 0.0);
        assert_eq!(ml[0], 0.0);
    }

    #[test]
    fn desktop_feedback_loop_guard_detects_same_endpoint_and_allows_separate_headphones() {
        // Both Default -> feedback loop detected!
        assert!(is_desktop_monitor_feedback_loop(None, None, Some("Speakers (Realtek)")));
        // Explicit Desktop matches Default Monitoring endpoint -> feedback loop detected!
        assert!(is_desktop_monitor_feedback_loop(
            Some("Speakers (Realtek)"),
            None,
            Some("speakers (realtek)")
        ));
        // Explicit same endpoint -> feedback loop detected!
        assert!(is_desktop_monitor_feedback_loop(
            Some("Headphones (USB)"),
            Some("headphones (usb)"),
            Some("Speakers (Realtek)")
        ));
        // Separate Headphones for monitoring vs Speakers for desktop -> SAFE!
        assert!(!is_desktop_monitor_feedback_loop(
            Some("Speakers (Realtek)"),
            Some("Headphones (USB)"),
            Some("Speakers (Realtek)")
        ));

        // When feedback_blocked = true, Desktop Audio MonitorAndOutput still goes to stream but NEVER echoes into monitor!
        let src = [0.5_f32; 8];
        let (mut sl, mut sr, mut ml, mut mr) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
        route_channel_stereo(AudioMonitorMode::MonitorAndOutput, false, true, &src, &src, 1.0, &mut sl, &mut sr, &mut ml, &mut mr);
        assert!((sl[0] - 0.5).abs() < 1e-5);
        assert_eq!(ml[0], 0.0, "feedback guard must suppress monitor loopback");

        // Lazy monitor worker stays OFF if the only monitored channel is feedback-blocked Desktop Audio
        assert!(!any_monitoring_active(
            AudioMonitorMode::Off,
            AudioMonitorMode::MonitorAndOutput,
            true,
            &[]
        ));
        assert!(any_monitoring_active(
            AudioMonitorMode::MonitorAndOutput,
            AudioMonitorMode::Off,
            true,
            &[]
        ));
    }
}
