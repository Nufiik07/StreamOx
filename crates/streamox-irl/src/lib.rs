// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! StreamOx v1.0 Home-PC IRL Engine:
//! - Built-in SRT Listener ingest (Moblin / Larix / USB-C capture card)
//! - Automatic Disconnect Protection state machine (NOALBS replacement with hysteresis)
//! - Tailscale (`100.64.0.0/10`) + LAN IP detection
//! - Privacy-safe location formatter

use std::net::{Ipv4Addr, UdpSocket};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use streamox_core::{EventBus, IrlConfig, StreamEvent};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Single-slot decoded RGBA video frame received from SRT or `/irl-cam` browser ingest.
#[derive(Debug, Clone)]
pub struct IrlVideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkEndpoints {
    pub lan_ip: String,
    pub tailscale_ip: Option<String>,
}

impl NetworkEndpoints {
    pub fn preferred_ip(&self, use_tailscale: bool) -> &str {
        if use_tailscale {
            self.tailscale_ip.as_deref().unwrap_or(&self.lan_ip)
        } else {
            &self.lan_ip
        }
    }
}

/// Returns `true` if `ip` is inside Tailscale's CGNAT range (`100.64.0.0/10`: `100.64.0.0` .. `100.127.255.255`).
pub fn is_tailscale_ipv4(ip: &str) -> bool {
    let Ok(addr) = ip.trim().parse::<Ipv4Addr>() else {
        return false;
    };
    let [a, b, _, _] = addr.octets();
    a == 100 && (64..=127).contains(&b)
}

/// Detects the Windows PC's local LAN IPv4 address and any active Tailscale `100.x.y.z` IPv4 address.
pub fn detect_network_ips() -> NetworkEndpoints {
    let lan_ip = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());

    let mut tailscale_ip = if is_tailscale_ipv4(&lan_ip) {
        Some(lan_ip.clone())
    } else {
        None
    };

    #[cfg(windows)]
    if tailscale_ip.is_none() {
        use std::os::windows::process::CommandExt;
        if let Ok(out) = std::process::Command::new("ipconfig")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some((_, rhs)) = line.split_once(':') {
                    let cand = rhs.trim().trim_end_matches("(Preferred)").trim();
                    if is_tailscale_ipv4(cand) {
                        tailscale_ip = Some(cand.to_string());
                        break;
                    }
                }
            }
        }
    }

    NetworkEndpoints { lan_ip, tailscale_ip }
}

/// Builds the SRT listener URL bound by FFmpeg on the Home PC.
pub fn build_srt_listener_url(port: u16, latency_ms: u32, passphrase: &str) -> String {
    let lat_us = latency_ms.clamp(120, 4000) * 1000;
    let mut url = format!("srt://0.0.0.0:{port}?mode=listener&latency={lat_us}&transtype=live");
    let pass = passphrase.trim();
    if pass.len() >= 10 {
        url.push_str(&format!("&passphrase={pass}"));
    }
    url
}

/// Builds the SRT caller URL scanned via QR code into Moblin (iOS) or Larix Broadcaster (Android).
pub fn build_srt_caller_url(host: &str, port: u16, latency_ms: u32, passphrase: &str) -> String {
    let lat_us = latency_ms.clamp(120, 4000) * 1000;
    let h = if host.trim().is_empty() { "127.0.0.1" } else { host.trim() };
    let mut url = format!("srt://{h}:{port}?mode=caller&latency={lat_us}&transtype=live");
    let pass = passphrase.trim();
    if pass.len() >= 10 {
        url.push_str(&format!("&passphrase={pass}"));
    }
    url
}

/// Privacy-safe location formatter: strips digits/street addresses/exact coordinates when `privacy_fuzz` is true,
/// keeping only city/region/country text.
pub fn format_privacy_location(live_city: &str, custom_override: &str, privacy_fuzz: bool) -> String {
    let raw = if !custom_override.trim().is_empty() {
        custom_override.trim()
    } else {
        live_city.trim()
    };
    if raw.is_empty() {
        return "Location Hidden".to_string();
    }
    if !privacy_fuzz {
        return raw.to_string();
    }
    // Strip street numbers, postal codes, and raw numeric coordinates; retain only broad city/country segments
    let parts: Vec<String> = raw
        .split(',')
        .map(|seg| {
            seg.split_whitespace()
                .filter(|w| !w.chars().any(|c| c.is_ascii_digit()))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        "Approximate Area".to_string()
    } else if parts.len() > 2 {
        // Keep last two broad segments (e.g. City, Country)
        parts[parts.len() - 2..].join(", ")
    } else {
        parts.join(", ")
    }
}

/// Disconnect Protection state for IRL streaming (NOALBS replacement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IrlSignalState {
    #[default]
    Live,
    FallbackBrb,
    OfflineEmergency,
}

impl IrlSignalState {
    pub fn label(self) -> &'static str {
        match self {
            IrlSignalState::Live => "LIVE CAM",
            IrlSignalState::FallbackBrb => "AUTO-FALLBACK BRB",
            IrlSignalState::OfflineEmergency => "OFFLINE EMERGENCY",
        }
    }
}

/// Pure hysteresis state machine for Automatic IRL Disconnect Protection.
#[derive(Debug, Clone, Default)]
pub struct DisconnectProtector {
    pub state: IrlSignalState,
    pub force_brb: bool,
    pub low_signal_secs: f32,
    pub disconnected_secs: f32,
    pub stable_secs: f32,
}

impl DisconnectProtector {
    /// Advances protection timers by `dt_secs`. Returns `Some(new_state)` when the active scene should switch.
    pub fn step(
        &mut self,
        connected: bool,
        bitrate_kbps: f32,
        dt_secs: f32,
        cfg: &IrlConfig,
    ) -> Option<IrlSignalState> {
        let prev = self.state;
        if self.force_brb {
            self.state = IrlSignalState::FallbackBrb;
            self.stable_secs = 0.0;
            return (self.state != prev).then_some(self.state);
        }
        if !cfg.auto_switch_enabled {
            return None;
        }

        let healthy = connected && bitrate_kbps >= cfg.low_bitrate_kbps.max(50.0);
        if healthy {
            self.low_signal_secs = 0.0;
            self.disconnected_secs = 0.0;
            if self.state != IrlSignalState::Live {
                self.stable_secs += dt_secs;
                if self.stable_secs >= cfg.auto_return_secs.max(0.5) {
                    self.state = IrlSignalState::Live;
                    self.stable_secs = 0.0;
                }
            }
        } else {
            self.stable_secs = 0.0;
            self.low_signal_secs += dt_secs;
            if !connected {
                self.disconnected_secs += dt_secs;
            } else {
                self.disconnected_secs = 0.0;
            }

            if self.disconnected_secs >= cfg.offline_trigger_secs.max(5.0) {
                self.state = IrlSignalState::OfflineEmergency;
            } else if self.low_signal_secs >= cfg.low_bitrate_trigger_secs.max(0.5)
                && self.state == IrlSignalState::Live
            {
                self.state = IrlSignalState::FallbackBrb;
            }
        }

        (self.state != prev).then_some(self.state)
    }
}

/// Live IRL signal telemetry snapshot stored on the ingest handle.
#[derive(Debug, Clone, Default)]
pub struct IrlTelemetrySnapshot {
    pub connected: bool,
    pub bitrate_kbps: f32,
    pub rtt_ms: f32,
    pub signal_quality: u8,
    pub active_fallback: bool,
}

/// Running local SRT listener ingest process + single-slot preview frame buffer.
#[derive(Clone)]
pub struct SrtIngestHandle {
    running: Arc<AtomicBool>,
    latest_frame: Arc<Mutex<Option<IrlVideoFrame>>>,
    frame_seq: Arc<AtomicU64>,
    telemetry: Arc<Mutex<IrlTelemetrySnapshot>>,
}

impl SrtIngestHandle {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            latest_frame: Arc::new(Mutex::new(None)),
            frame_seq: Arc::new(AtomicU64::new(0)),
            telemetry: Arc::new(Mutex::new(IrlTelemetrySnapshot::default())),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn latest_frame(&self) -> Option<IrlVideoFrame> {
        self.latest_frame.lock().unwrap().clone()
    }

    pub fn telemetry(&self) -> IrlTelemetrySnapshot {
        self.telemetry.lock().unwrap().clone()
    }

    /// Pushes an incoming browser-camera frame (from `/ws/irl-cam`) into the same IRL frame buffer!
    pub fn push_browser_frame(&self, width: u32, height: u32, rgba: Vec<u8>, approx_kbps: f32, bus: &EventBus) {
        let seq = self.frame_seq.fetch_add(1, Ordering::SeqCst) + 1;
        *self.latest_frame.lock().unwrap() = Some(IrlVideoFrame { width, height, rgba, seq });
        let q = ((approx_kbps / 25.0).clamp(10.0, 100.0)) as u8;
        let snap = IrlTelemetrySnapshot {
            connected: true,
            bitrate_kbps: approx_kbps,
            rtt_ms: 35.0,
            signal_quality: q,
            active_fallback: false,
        };
        *self.telemetry.lock().unwrap() = snap.clone();
        bus.publish(StreamEvent::IrlTelemetry {
            connected: snap.connected,
            bitrate_kbps: snap.bitrate_kbps,
            rtt_ms: snap.rtt_ms,
            signal_quality: snap.signal_quality,
            active_fallback: snap.active_fallback,
        });
    }

    /// Spawns the local FFmpeg SRT listener loop on the Tokio runtime.
    pub fn start(&self, cfg: &IrlConfig, bus: EventBus) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = self.running.clone();
        let latest = self.latest_frame.clone();
        let seq = self.frame_seq.clone();
        let telem = self.telemetry.clone();
        let url = build_srt_listener_url(cfg.srt_port, cfg.srt_latency_ms, &cfg.srt_passphrase);
        let port = cfg.srt_port;

        bus.log(format!("IRL SRT Listener starting on udp/srt port {port}..."));
        tokio::spawn(async move {
            const W: u32 = 640;
            const H: u32 = 360;
            const FRAME_BYTES: usize = (W as usize) * (H as usize) * 4;

            while running.load(Ordering::SeqCst) {
                let mut cmd = tokio::process::Command::new("ffmpeg");
                cmd.args([
                    "-hide_banner",
                    "-loglevel",
                    "info",
                    "-stats",
                    "-i",
                    &url,
                    "-vf",
                    "scale=640:360:flags=fast_bilinear",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgba",
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                let Ok(mut child) = cmd.spawn() else {
                    bus.log("IRL SRT Listener: ffmpeg not found in PATH");
                    running.store(false, Ordering::SeqCst);
                    break;
                };

                let Some(mut stdout) = child.stdout.take() else { break };
                let Some(stderr) = child.stderr.take() else { break };

                let telem_err = telem.clone();
                let bus_err = bus.clone();
                let err_task = tokio::spawn(async move {
                    let mut reader = BufReader::new(stderr).lines();
                    let mut last_emit = Instant::now() - Duration::from_secs(1);
                    while let Ok(Some(line)) = reader.next_line().await {
                        if let Some(kbps) = parse_ffmpeg_bitrate_kbps(&line) {
                            if last_emit.elapsed() >= Duration::from_millis(500) {
                                last_emit = Instant::now();
                                let q = ((kbps / 35.0).clamp(5.0, 100.0)) as u8;
                                let snap = IrlTelemetrySnapshot {
                                    connected: true,
                                    bitrate_kbps: kbps,
                                    rtt_ms: 42.0,
                                    signal_quality: q,
                                    active_fallback: false,
                                };
                                *telem_err.lock().unwrap() = snap.clone();
                                bus_err.publish(StreamEvent::IrlTelemetry {
                                    connected: true,
                                    bitrate_kbps: kbps,
                                    rtt_ms: 42.0,
                                    signal_quality: q,
                                    active_fallback: false,
                                });
                            }
                        }
                    }
                });

                let mut buf = vec![0u8; FRAME_BYTES];
                while running.load(Ordering::SeqCst) {
                    match stdout.read_exact(&mut buf).await {
                        Ok(_) => {
                            let s = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            *latest.lock().unwrap() = Some(IrlVideoFrame {
                                width: W,
                                height: H,
                                rgba: buf.clone(),
                                seq: s,
                            });
                        }
                        Err(_) => break,
                    }
                }

                let _ = child.kill().await;
                let _ = child.wait().await;
                err_task.abort();

                // Emit disconnected telemetry cleanly while listener loops for next mobile caller
                let snap = IrlTelemetrySnapshot {
                    connected: false,
                    bitrate_kbps: 0.0,
                    rtt_ms: 0.0,
                    signal_quality: 0,
                    active_fallback: true,
                };
                *telem.lock().unwrap() = snap;
                bus.publish(StreamEvent::IrlTelemetry {
                    connected: false,
                    bitrate_kbps: 0.0,
                    rtt_ms: 0.0,
                    signal_quality: 0,
                    active_fallback: true,
                });

                if running.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(800)).await;
                }
            }
            bus.log("IRL SRT Listener stopped");
        });
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

impl Default for SrtIngestHandle {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_ffmpeg_bitrate_kbps(line: &str) -> Option<f32> {
    let idx = line.find("bitrate=")?;
    let rest = line[idx + 8..].trim_start();
    let token = rest.split_whitespace().next()?;
    let num = token.trim_end_matches("kbits/s");
    num.parse::<f32>().ok().filter(|v| *v >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnect_protector_low_bitrate_hysteresis_and_manual_override() {
        let cfg = IrlConfig {
            low_bitrate_kbps: 450.0,
            low_bitrate_trigger_secs: 3.0,
            offline_trigger_secs: 10.0,
            auto_return_secs: 2.0,
            auto_switch_enabled: true,
            ..Default::default()
        };
        let mut p = DisconnectProtector::default();
        assert_eq!(p.state, IrlSignalState::Live);

        // Brief 1.5s dip below 450 kbps should NOT trigger fallback yet
        assert_eq!(p.step(true, 200.0, 1.5, &cfg), None);
        assert_eq!(p.state, IrlSignalState::Live);

        // Sustained dip past 3.0s -> switches to FallbackBrb
        assert_eq!(p.step(true, 200.0, 2.0, &cfg), Some(IrlSignalState::FallbackBrb));
        assert_eq!(p.state, IrlSignalState::FallbackBrb);

        // Brief 1.0s recovery should NOT flicker back yet (needs 2.0s stable!)
        assert_eq!(p.step(true, 2200.0, 1.0, &cfg), None);
        assert_eq!(p.state, IrlSignalState::FallbackBrb);

        // Another 1.2s stable -> smoothly returns to Live
        assert_eq!(p.step(true, 2500.0, 1.2, &cfg), Some(IrlSignalState::Live));

        // Full disconnect for >10s escalates to OfflineEmergency
        let _ = p.step(false, 0.0, 4.0, &cfg);
        assert_eq!(p.state, IrlSignalState::FallbackBrb);
        assert_eq!(p.step(false, 0.0, 7.0, &cfg), Some(IrlSignalState::OfflineEmergency));

        // Manual BRB override forces FallbackBrb even on strong signal
        p.force_brb = true;
        assert_eq!(p.step(true, 6000.0, 5.0, &cfg), Some(IrlSignalState::FallbackBrb));
    }

    #[test]
    fn srt_urls_and_tailscale_ip_detection() {
        assert!(is_tailscale_ipv4("100.64.0.1"));
        assert!(is_tailscale_ipv4("100.115.42.9"));
        assert!(!is_tailscale_ipv4("192.168.1.50"));
        assert!(!is_tailscale_ipv4("100.63.255.255"));

        let caller = build_srt_caller_url("100.90.12.34", 9000, 600, "supersecretpass");
        assert!(caller.starts_with("srt://100.90.12.34:9000?mode=caller&latency=600000"));
        assert!(caller.contains("passphrase=supersecretpass"));

        let listener = build_srt_listener_url(9000, 600, "");
        assert!(!listener.contains("passphrase"));
    }

    #[test]
    fn privacy_safe_location_strips_exact_addresses() {
        assert_eq!(
            format_privacy_location("142 Main St, 81101 Bratislava, Slovakia", "", true),
            "Bratislava, Slovakia"
        );
        assert_eq!(
            format_privacy_location("48.1486, 17.1077", "", true),
            "Approximate Area"
        );
        assert_eq!(
            format_privacy_location("Prague", "Tokyo, Japan", true),
            "Tokyo, Japan"
        );
    }
}
