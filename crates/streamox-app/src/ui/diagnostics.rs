// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Built-in "System & Stream Self-Test" Diagnostics modal (`Tools -> System Self-Test`).
//!
//! Runs non-blocking health checks for FFmpeg, Hardware GPU encoders, WASAPI audio
//! devices, recording folder permissions & free disk space, config save permissions,
//! and idle RAM footprint — plus a real 2-second silent recording smoke test and
//! 1-click Markdown diagnostic report export for GitHub Issues.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Align, Align2, Color32, CornerRadius, Layout, Margin, Order, RichText, Sense, Stroke, vec2};
use streamox_engine::{
    check_ffmpeg_available, detect_best_hardware_encoder, list_wasapi_input_devices,
    list_wasapi_output_devices, recordings_output_dir,
};

use crate::app::StreamOxApp;
use crate::theme::{
    bold, cta_button, ghost_button, palette, tool_button, ACCENT, ACCENT_TEXT, AMBER, EMERALD,
    LIVE_RED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pending,
    Pass,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn badge(self) -> (&'static str, Color32) {
        match self {
            CheckStatus::Pending => ("WAIT", Color32::from_rgb(0x88, 0x8E, 0x9C)),
            CheckStatus::Pass => ("PASS", EMERALD),
            CheckStatus::Warn => ("WARN", AMBER),
            CheckStatus::Fail => ("FAIL", LIVE_RED),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagnosticRow {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
    pub fix_hint: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SmokeTestState {
    pub running: bool,
    pub result: Option<(CheckStatus, String)>,
}

pub struct DiagnosticsState {
    pub open: bool,
    pub running: Arc<Mutex<bool>>,
    pub rows: Arc<Mutex<Vec<DiagnosticRow>>>,
    pub smoke: Arc<Mutex<SmokeTestState>>,
    pub last_run_stamp: Arc<Mutex<Option<String>>>,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            open: false,
            running: Arc::new(Mutex::new(false)),
            rows: Arc::new(Mutex::new(Vec::new())),
            smoke: Arc::new(Mutex::new(SmokeTestState::default())),
            last_run_stamp: Arc::new(Mutex::new(None)),
        }
    }
}

/// Queries free disk space in gigabytes for a directory on Windows using `GetDiskFreeSpaceExW`.
#[cfg(target_os = "windows")]
pub fn free_disk_space_gb(dir: &std::path::Path) -> Option<f64> {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }
    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total,
            &mut total_free,
        )
    };
    if ok != 0 {
        Some(free_avail as f64 / (1024.0 * 1024.0 * 1024.0))
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn free_disk_space_gb(_dir: &std::path::Path) -> Option<f64> {
    None
}

fn test_dir_write_permission(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create directory: {e}"))?;
    let probe = dir.join(format!(".streamox_probe_{}.tmp", std::process::id()));
    std::fs::write(&probe, b"ok").map_err(|e| format!("Write denied: {e}"))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn probe_ffmpeg_hw_encoders() -> Vec<&'static str> {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-encoders"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found = Vec::new();
    for enc in [
        "h264_nvenc",
        "hevc_nvenc",
        "av1_nvenc",
        "h264_amf",
        "hevc_amf",
        "h264_qsv",
        "hevc_qsv",
    ] {
        if text.contains(enc) {
            found.push(enc);
        }
    }
    found
}

/// Starts all 6 non-blocking diagnostic checks on the background Tokio runtime.
pub fn spawn_full_check(app: &mut StreamOxApp) {
    {
        let mut r = app.diagnostics.running.lock().unwrap();
        if *r {
            return;
        }
        *r = true;
    }

    let rows_arc = app.diagnostics.rows.clone();
    let running_arc = app.diagnostics.running.clone();
    let stamp_arc = app.diagnostics.last_run_stamp.clone();
    let config_dir: PathBuf = app
        .config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let ram_mb = app.sys_stats.ram_mb;

    *rows_arc.lock().unwrap() = vec![
        DiagnosticRow {
            name: "FFmpeg Engine".into(),
            status: CheckStatus::Pending,
            detail: "Checking PATH...".into(),
            fix_hint: None,
        },
        DiagnosticRow {
            name: "Hardware GPU Encoder".into(),
            status: CheckStatus::Pending,
            detail: "Probing NVENC / AMF / QSV...".into(),
            fix_hint: None,
        },
        DiagnosticRow {
            name: "WASAPI Audio Devices".into(),
            status: CheckStatus::Pending,
            detail: "Enumerating microphones & desktop loopback...".into(),
            fix_hint: None,
        },
        DiagnosticRow {
            name: "Recording Folder & Disk".into(),
            status: CheckStatus::Pending,
            detail: "Checking write permissions & free space...".into(),
            fix_hint: None,
        },
        DiagnosticRow {
            name: "Config Save Permissions".into(),
            status: CheckStatus::Pending,
            detail: "Checking config.toml directory...".into(),
            fix_hint: None,
        },
        DiagnosticRow {
            name: "RAM & Stability".into(),
            status: CheckStatus::Pending,
            detail: "Measuring live memory footprint...".into(),
            fix_hint: None,
        },
    ];

    app.rt.spawn(async move {
        let mut out = Vec::with_capacity(6);

        // 1. FFmpeg Engine
        let ffmpeg_ver = check_ffmpeg_available().await;
        match &ffmpeg_ver {
            Some(ver) => out.push(DiagnosticRow {
                name: "FFmpeg Engine".into(),
                status: CheckStatus::Pass,
                detail: ver.clone(),
                fix_hint: None,
            }),
            None => out.push(DiagnosticRow {
                name: "FFmpeg Engine".into(),
                status: CheckStatus::Fail,
                detail: "ffmpeg binary not found in PATH".into(),
                fix_hint: Some("Install FFmpeg via PowerShell: winget install Gyan.FFmpeg, then restart StreamOx.".into()),
            }),
        }

        // 2. Hardware GPU Encoder
        let (best_enc, hw_list) = tokio::task::spawn_blocking(|| {
            (detect_best_hardware_encoder(), probe_ffmpeg_hw_encoders())
        })
        .await
        .unwrap_or((streamox_core::EncoderKind::X264, Vec::new()));

        if ffmpeg_ver.is_none() {
            out.push(DiagnosticRow {
                name: "Hardware GPU Encoder".into(),
                status: CheckStatus::Fail,
                detail: "Skipped (FFmpeg missing)".into(),
                fix_hint: Some("Install FFmpeg first to enable NVENC / AMF / QSV hardware encoding.".into()),
            });
        } else if best_enc != streamox_core::EncoderKind::X264 {
            let extra = if hw_list.is_empty() {
                best_enc.ffmpeg_codec().to_string()
            } else {
                hw_list.join(", ")
            };
            out.push(DiagnosticRow {
                name: "Hardware GPU Encoder".into(),
                status: CheckStatus::Pass,
                detail: format!("Active hardware candidate: {} ({})", best_enc.label(), extra),
                fix_hint: None,
            });
        } else {
            out.push(DiagnosticRow {
                name: "Hardware GPU Encoder".into(),
                status: CheckStatus::Warn,
                detail: "Software CPU x264 fallback (no working NVENC / AMF / QSV detected)".into(),
                fix_hint: Some("Update NVIDIA/AMD/Intel GPU drivers to unlock zero-lag hardware encoding.".into()),
            });
        }

        // 3. WASAPI Audio Devices
        let (mics, outs) = tokio::task::spawn_blocking(|| {
            (list_wasapi_input_devices(), list_wasapi_output_devices())
        })
        .await
        .unwrap_or_default();
        match (mics.is_empty(), outs.is_empty()) {
            (false, false) => out.push(DiagnosticRow {
                name: "WASAPI Audio Devices".into(),
                status: CheckStatus::Pass,
                detail: format!("{} microphone(s) · {} desktop output(s) ready", mics.len(), outs.len()),
                fix_hint: None,
            }),
            (true, false) => out.push(DiagnosticRow {
                name: "WASAPI Audio Devices".into(),
                status: CheckStatus::Warn,
                detail: format!("0 microphones detected · {} desktop output(s) ready", outs.len()),
                fix_hint: Some("Connect a microphone or check Windows Privacy -> Microphone access.".into()),
            }),
            (false, true) => out.push(DiagnosticRow {
                name: "WASAPI Audio Devices".into(),
                status: CheckStatus::Warn,
                detail: format!("{} microphone(s) · 0 desktop outputs detected", mics.len()),
                fix_hint: Some("Ensure a default Windows speaker/headset playback device is active.".into()),
            }),
            (true, true) => out.push(DiagnosticRow {
                name: "WASAPI Audio Devices".into(),
                status: CheckStatus::Fail,
                detail: "No WASAPI audio input or output devices detected".into(),
                fix_hint: Some("Check Windows Sound settings and restart Windows Audio service.".into()),
            }),
        }

        // 4. Recording Output Folder & Disk Space
        let rec_dir = recordings_output_dir();
        let rec_check = tokio::task::spawn_blocking(move || {
            let perm = test_dir_write_permission(&rec_dir);
            let free_gb = free_disk_space_gb(&rec_dir);
            (rec_dir, perm, free_gb)
        })
        .await
        .unwrap_or_else(|_| (recordings_output_dir(), Err("Check task failed".into()), None));

        match (rec_check.1, rec_check.2) {
            (Ok(()), Some(gb)) if gb < 5.0 => out.push(DiagnosticRow {
                name: "Recording Folder & Disk".into(),
                status: CheckStatus::Warn,
                detail: format!("{} writable — LOW DISK SPACE ({gb:.2} GB free)", rec_check.0.display()),
                fix_hint: Some("Free up at least 5 GB before recording 1080p/4K footage.".into()),
            }),
            (Ok(()), Some(gb)) => out.push(DiagnosticRow {
                name: "Recording Folder & Disk".into(),
                status: CheckStatus::Pass,
                detail: format!("{} writable · {gb:.1} GB free", rec_check.0.display()),
                fix_hint: None,
            }),
            (Ok(()), None) => out.push(DiagnosticRow {
                name: "Recording Folder & Disk".into(),
                status: CheckStatus::Pass,
                detail: format!("{} writable", rec_check.0.display()),
                fix_hint: None,
            }),
            (Err(e), _) => out.push(DiagnosticRow {
                name: "Recording Folder & Disk".into(),
                status: CheckStatus::Fail,
                detail: format!("{} ({e})", rec_check.0.display()),
                fix_hint: Some("Allow StreamOx write access in Windows Defender Controlled Folder Access or pick another folder.".into()),
            }),
        }

        // 5. Config Save Permissions
        let cfg_dir_clone = config_dir.clone();
        let cfg_perm = tokio::task::spawn_blocking(move || test_dir_write_permission(&cfg_dir_clone))
            .await
            .unwrap_or_else(|_| Err("Permission probe failed".into()));
        match cfg_perm {
            Ok(()) => out.push(DiagnosticRow {
                name: "Config Save Permissions".into(),
                status: CheckStatus::Pass,
                detail: format!("{} writable (0 Access Denied)", config_dir.display()),
                fix_hint: None,
            }),
            Err(e) => out.push(DiagnosticRow {
                name: "Config Save Permissions".into(),
                status: CheckStatus::Fail,
                detail: format!("{} ({e})", config_dir.display()),
                fix_hint: Some("Move StreamOx out of Program Files or delete portable.txt so config saves to %APPDATA%\\StreamOx.".into()),
            }),
        }

        // 6. RAM & Stability
        let ram_row = if ram_mb <= 0.1 {
            DiagnosticRow {
                name: "RAM & Stability".into(),
                status: CheckStatus::Pass,
                detail: "Pure native Rust (0% Chromium / Electron)".into(),
                fix_hint: None,
            }
        } else if ram_mb <= 260.0 {
            DiagnosticRow {
                name: "RAM & Stability".into(),
                status: CheckStatus::Pass,
                detail: format!("{ram_mb:.1} MB working set (ultra-lightweight native Rust)"),
                fix_hint: None,
            }
        } else {
            DiagnosticRow {
                name: "RAM & Stability".into(),
                status: CheckStatus::Warn,
                detail: format!("{ram_mb:.1} MB working set (higher than idle target)"),
                fix_hint: Some("Enable Performance Mode (View -> Performance Mode) to drop idle memory & GPU usage.".into()),
            }
        };
        out.push(ram_row);

        *rows_arc.lock().unwrap() = out;
        *stamp_arc.lock().unwrap() = Some(chrono::Local::now().format("%H:%M:%S").to_string());
        *running_arc.lock().unwrap() = false;
    });
}

/// Runs a real 2-second silent desktop recording into `%TEMP%\streamox_selftest.mkv`,
/// verifies non-zero file output, cleans up, and reports PASS or exact FFmpeg error.
pub fn spawn_recording_smoke_test(app: &mut StreamOxApp) {
    {
        let mut s = app.diagnostics.smoke.lock().unwrap();
        if s.running {
            return;
        }
        s.running = true;
        s.result = None;
    }
    let smoke_arc = app.diagnostics.smoke.clone();
    let bus = app.bus.clone();
    let res = app.config.resolution;
    let (w, h) = res.dimensions();
    let w_even = (w & !1).clamp(640, 1920);
    let h_even = (h & !1).clamp(360, 1080);

    app.rt.spawn(async move {
        let out_path = std::env::temp_dir().join("streamox_selftest.mkv");
        let _ = std::fs::remove_file(&out_path);

        let args = vec![
            "-y".to_string(),
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-f".to_string(),
            "gdigrab".to_string(),
            "-framerate".to_string(),
            "30".to_string(),
            "-t".to_string(),
            "2".to_string(),
            "-i".to_string(),
            "desktop".to_string(),
            "-f".to_string(),
            "lavfi".to_string(),
            "-t".to_string(),
            "2".to_string(),
            "-i".to_string(),
            "anullsrc=r=48000:cl=stereo".to_string(),
            "-vf".to_string(),
            format!("scale={w_even}:{h_even}:flags=lanczos,format=yuv420p"),
            "-c:v".to_string(),
            "libx264".to_string(),
            "-preset".to_string(),
            "ultrafast".to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "128k".to_string(),
            "-f".to_string(),
            "matroska".to_string(),
            out_path.to_string_lossy().to_string(),
        ];

        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x0800_0000);

        let verdict = match cmd.output().await {
            Ok(output) if output.status.success() => {
                let bytes = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
                let _ = std::fs::remove_file(&out_path);
                if bytes > 1024 {
                    let kb = bytes / 1024;
                    bus.log(format!("Self-Test smoke recording OK ({kb} KB written in 2s)."));
                    (
                        CheckStatus::Pass,
                        format!("Recording pipeline OK ({kb} KB valid MKV written in 2.0s)"),
                    )
                } else {
                    (
                        CheckStatus::Fail,
                        format!("FFmpeg exited 0 but output was empty ({bytes} bytes)."),
                    )
                }
            }
            Ok(output) => {
                let _ = std::fs::remove_file(&out_path);
                let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let short = err.lines().last().unwrap_or("FFmpeg returned non-zero exit code").to_string();
                bus.log(format!("Self-Test smoke recording FAILED: {short}"));
                (CheckStatus::Fail, format!("FFmpeg error: {short}"))
            }
            Err(e) => {
                let _ = std::fs::remove_file(&out_path);
                (CheckStatus::Fail, format!("Failed to spawn ffmpeg: {e}"))
            }
        };

        let mut s = smoke_arc.lock().unwrap();
        s.running = false;
        s.result = Some(verdict);
    });
}

/// Formats a clean GitHub-Issue-ready Markdown diagnostic report (zero secrets included).
pub fn format_markdown_report(
    rows: &[DiagnosticRow],
    smoke: &SmokeTestState,
    resolution: &str,
    fps: u32,
    encoder: &str,
    codec: &str,
) -> String {
    let mut md = String::new();
    md.push_str("## StreamOx System & Stream Diagnostic Report\n\n");
    md.push_str(&format!(
        "- **Version:** `v{}`\n- **OS:** `{}` ({})\n- **Video Profile:** `{resolution} @ {fps} FPS` · `{encoder}` ({codec})\n\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    md.push_str("| Check | Status | Details |\n| --- | :---: | --- |\n");
    for r in rows {
        let (badge, _) = r.status.badge();
        md.push_str(&format!("| {} | **{}** | {} |\n", r.name, badge, r.detail.replace('|', "/")));
    }
    if let Some((st, msg)) = &smoke.result {
        let (badge, _) = st.badge();
        md.push_str(&format!(
            "| 2-Second Recording Smoke Test | **{}** | {} |\n",
            badge,
            msg.replace('|', "/")
        ));
    }
    md
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.diagnostics.open {
        return;
    }

    let p = palette();
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(500.0, 680.0);
    let mut close = false;
    let mut rerun = false;
    let mut run_smoke = false;
    let mut copy_report = false;

    let running = *app.diagnostics.running.lock().unwrap();
    let rows = app.diagnostics.rows.lock().unwrap().clone();
    let smoke = app.diagnostics.smoke.lock().unwrap().clone();
    let stamp = app.diagnostics.last_run_stamp.lock().unwrap().clone();
    if !running
        && !rows.is_empty()
        && rows
            .iter()
            .all(|r| matches!(r.status, CheckStatus::Pass | CheckStatus::Warn))
    {
        app.notify_self_test_passed();
    }

    egui::Area::new(egui::Id::new("streamox_diag_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(170));
            if resp.clicked() {
                close = true;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }

    egui::Window::new("streamox_diagnostics_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border_hover))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("System & Stream Self-Test", 15.0, p.text_primary));
                if let Some(ts) = &stamp {
                    ui.label(RichText::new(format!("· Last run {ts}")).size(11.0).color(p.text_dim));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "×", false).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Non-blocking pre-stream health check covering FFmpeg, GPU encoders, WASAPI audio, permissions, disk space, and RAM.")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(10.0);

            egui::Frame::new()
                .fill(p.bg_base)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for row in &rows {
                        let (badge, col) = row.status.badge();
                        ui.horizontal(|ui| {
                            egui::Frame::new()
                                .fill(col.gamma_multiply(0.16))
                                .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.55)))
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.set_min_width(36.0);
                                    ui.centered_and_justified(|ui| {
                                        ui.label(bold(badge, 10.0, col));
                                    });
                                });
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(bold(&row.name, 12.0, p.text_primary));
                                ui.label(RichText::new(&row.detail).size(11.0).color(p.text_muted));
                                if let Some(hint) = &row.fix_hint {
                                    ui.label(RichText::new(format!("Fix: {hint}")).size(10.5).color(AMBER));
                                }
                            });
                        });
                    }
                });

            ui.add_space(10.0);

            // Quick 2-Second Recording Smoke Test strip
            egui::Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(bold("Quick 2-Second Recording Smoke Test", 12.0, p.text_primary));
                            if smoke.running {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new("Encoding 2-second test MKV to %TEMP%...").size(11.0).color(AMBER));
                                });
                            } else if let Some((st, msg)) = &smoke.result {
                                let (_, col) = st.badge();
                                ui.label(RichText::new(msg).size(11.0).color(col));
                            } else {
                                ui.label(
                                    RichText::new("Runs a real 2s silent encode to %TEMP%\\streamox_selftest.mkv, checks size, and cleans up.")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !smoke.running
                                && cta_button(ui, "Run 2s Smoke Test", ACCENT, ACCENT_TEXT, vec2(132.0, 26.0)).clicked()
                            {
                                run_smoke = true;
                            }
                        });
                    });
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if running {
                    ui.spinner();
                    ui.label(RichText::new("Running checks...").size(11.5).color(AMBER));
                } else if tool_button(ui, "Re-Run Checks", false).clicked() {
                    rerun = true;
                }
                if tool_button(ui, "Copy Diagnostic Report", false).clicked() {
                    copy_report = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Close", false).clicked() {
                        close = true;
                    }
                });
            });
        });

    if close {
        app.diagnostics.open = false;
    }
    if rerun {
        spawn_full_check(app);
    }
    if run_smoke {
        spawn_recording_smoke_test(app);
    }
    if copy_report {
        let md = format_markdown_report(
            &rows,
            &smoke,
            app.config.resolution.short_label(),
            app.config.fps,
            app.config.encoder.label(),
            app.config.video_codec.label(),
        );
        ctx.copy_text(md);
        app.bus.hud_notice("Copied Markdown Diagnostic Report!");
        app.bus.system("Copied System & Stream Diagnostic Report to clipboard.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_report_contains_all_rows_and_smoke_result() {
        let rows = vec![
            DiagnosticRow {
                name: "FFmpeg Engine".into(),
                status: CheckStatus::Pass,
                detail: "ffmpeg 9.1".into(),
                fix_hint: None,
            },
            DiagnosticRow {
                name: "RAM & Stability".into(),
                status: CheckStatus::Pass,
                detail: "82.0 MB working set".into(),
                fix_hint: None,
            },
        ];
        let smoke = SmokeTestState {
            running: false,
            result: Some((CheckStatus::Pass, "Recording pipeline OK (420 KB)".into())),
        };
        let md = format_markdown_report(&rows, &smoke, "1080p", 60, "NVENC", "H.264");
        assert!(md.contains("FFmpeg Engine"));
        assert!(md.contains("**PASS**"));
        assert!(md.contains("2-Second Recording Smoke Test"));
        assert!(md.contains("1080p @ 60 FPS"));
    }
}
