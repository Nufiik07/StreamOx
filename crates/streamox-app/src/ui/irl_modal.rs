//! StreamOx v1.0 IRL Setup Wizard Modal:
//! - Single Phone Mode (1 QR -> `/irl-cam` browser camera + floating chat)
//! - Dual-Phone Pro Rig (QR #1 SRT/Moblin/Larix + USB-C HDMI tip, QR #2 Pocket Controller)
//! - Automatic Tailscale (`100.x.y.z`) vs Local Wi-Fi 1-click switcher
//! - Built-in Disconnect Protection (NOALBS replacement) controls

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke};
use qrcode::{Color as QrColor, QrCode};
use streamox_irl::build_srt_caller_url;

fn paint_qr(ui: &mut egui::Ui, data: &str, px: f32) {
    let Ok(code) = QrCode::new(data.as_bytes()) else {
        ui.label(RichText::new("QR error").color(LIVE_RED));
        return;
    };
    let width = code.width();
    let (rect, _) = ui.allocate_exact_size(vec2(px, px), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), Color32::WHITE);
    let pad = 10.0;
    let cell = (px - pad * 2.0) / width as f32;
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == QrColor::Dark {
                let r = Rect::from_min_size(
                    pos2(rect.left() + pad + x as f32 * cell, rect.top() + pad + y as f32 * cell),
                    vec2(cell + 0.3, cell + 0.3),
                );
                painter.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(0x05, 0x06, 0x08));
            }
        }
    }
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.irl_modal_open {
        return;
    }

    let p = palette();
    let mut close = false;
    let mut toggle_srt = false;
    let mut start_remote = false;
    let mut dirty = false;

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border_hover))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(18));

    let modal = egui::Modal::new(egui::Id::new("streamox_irl_wizard"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(680.0);
            ui.horizontal(|ui| {
                ui.label(bold("STREAMOX IRL ENGINE (0 EUR / MONTH)", 16.0, p.text_primary));
                let sig_txt = if app.irl_telemetry.connected {
                    format!("SIGNAL {:.0} kbps", app.irl_telemetry.bitrate_kbps)
                } else if app.irl_ingest.is_running() {
                    "SRT LISTENING".to_string()
                } else {
                    "IDLE".to_string()
                };
                status_chip(
                    ui,
                    if app.irl_telemetry.connected { EMERALD } else if app.irl_ingest.is_running() { AMBER } else { p.text_dim },
                    &sig_txt,
                    p.text_primary,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, p.text_muted, p.text_primary, "Close").clicked() {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new("Turn your Home PC + 1 or 2 ordinary phones into a pro IRL rig with built-in Disconnect Protection (NOALBS replacement).")
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(10.0);

            // Network Mode Selector: Local Wi-Fi vs Tailscale 4G/5G
            card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold("NETWORK:", 11.0, p.text_dim));
                    if tool_button(
                        ui,
                        &format!("Local Wi-Fi ({})", app.irl_endpoints.lan_ip),
                        !app.config.irl.use_tailscale,
                    )
                    .clicked()
                    {
                        app.config.irl.use_tailscale = false;
                        dirty = true;
                    }
                    let ts_lbl = match &app.irl_endpoints.tailscale_ip {
                        Some(ip) => format!("Tailscale 4G/5G ({ip})"),
                        None => "Tailscale (Not Detected — install tailscale.com)".into(),
                    };
                    if tool_button(ui, &ts_lbl, app.config.irl.use_tailscale).clicked() {
                        app.config.irl.use_tailscale = true;
                        dirty = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cta_button(
                            ui,
                            if app.irl_ingest.is_running() { "Stop SRT Listener" } else { "Start SRT Listener" },
                            if app.irl_ingest.is_running() { LIVE_RED } else { ACCENT },
                            Color32::WHITE,
                            vec2(138.0, 26.0),
                        )
                        .clicked()
                        {
                            toggle_srt = true;
                        }
                    });
                });
            });
            ui.add_space(8.0);

            // Mode Tabs: Single Phone vs Dual-Phone Pro Rig
            ui.horizontal(|ui| {
                if tool_button(ui, "1. Single Phone Mode (Zero Extra Apps)", !app.irl_dual_phone_tab).clicked() {
                    app.irl_dual_phone_tab = false;
                }
                if tool_button(ui, "2. Dual-Phone Pro Rig (Moblin / Larix / USB-C Cam)", app.irl_dual_phone_tab).clicked() {
                    app.irl_dual_phone_tab = true;
                }
            });
            ui.add_space(8.0);

            let host = app.irl_endpoints.preferred_ip(app.config.irl.use_tailscale).to_string();

            if !app.irl_dual_phone_tab {
                // Single Phone Mode -> /irl-cam
                card_frame().inner_margin(Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(srv) = &app.remote_server {
                        let url = srv.irl_cam_url_for_host(&host);
                        ui.horizontal_top(|ui| {
                            paint_qr(ui, &url, 156.0);
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.label(bold("Single-Phone Browser Camera + Floating Chat", 13.5, p.text_primary));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Scan this QR on your phone to stream front/rear camera directly into StreamOx's IRL Camera widget with floating live chat & BRB button.").size(11.5).color(p.text_muted));
                                ui.add_space(6.0);
                                ui.label(RichText::new(&url).monospace().size(11.0).color(p.accent_hover));
                                ui.add_space(6.0);
                                if tool_button(ui, "Copy /irl-cam URL", false).clicked() {
                                    ctx.copy_text(url);
                                }
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Start the local Mobile Remote server to enable /irl-cam QR.").color(p.text_muted));
                            if cta_button(ui, "Enable Mobile Server", ACCENT, ACCENT_TEXT, vec2(150.0, 28.0)).clicked() {
                                start_remote = true;
                            }
                        });
                    }
                });
            } else {
                // Dual-Phone Pro Rig: QR #1 SRT Camera + QR #2 Controller
                let srt_url = build_srt_caller_url(
                    &host,
                    app.config.irl.srt_port,
                    app.config.irl.srt_latency_ms,
                    &app.config.irl.srt_passphrase,
                );
                let half_w = 310.0;
                ui.horizontal_top(|ui| {
                    card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_min_width(half_w);
                        ui.set_max_width(half_w);
                        ui.vertical_centered(|ui| {
                            ui.label(bold("QR #1: CAMERA PHONE (SRT)", 11.5, p.accent_hover));
                            ui.add_space(4.0);
                            paint_qr(ui, &srt_url, 138.0);
                            ui.add_space(4.0);
                            ui.label(RichText::new(&srt_url).monospace().size(10.0).color(p.text_muted));
                            ui.add_space(4.0);
                            ui.label(RichText::new("Moblin (iOS) / Larix (Android) · 1080p30 or 720p60 adaptive.\nUSB-C Action Cam Tip: Plug Sony/GoPro/DJI via €15 USB-C HDMI capture card into Phone 1!").size(10.5).color(p.text_dim));
                        });
                    });
                    card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_min_width(half_w);
                        ui.set_max_width(half_w);
                        ui.vertical_centered(|ui| {
                            ui.label(bold("QR #2: POCKET CONTROLLER", 11.5, EMERALD));
                            ui.add_space(4.0);
                            if let Some(srv) = &app.remote_server {
                                let ctrl_url = srv.url_for_host(&host);
                                paint_qr(ui, &ctrl_url, 138.0);
                                ui.add_space(4.0);
                                ui.label(RichText::new(&ctrl_url).monospace().size(10.0).color(p.text_muted));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Open the 'IRL Pocket' tab on Phone 2 for sunlight-ready one-thumb BRB Shield, signal monitor & big-font chat.").size(10.5).color(p.text_dim));
                            } else {
                                ui.add_space(30.0);
                                if cta_button(ui, "Enable Pocket Controller", ACCENT, ACCENT_TEXT, vec2(168.0, 30.0)).clicked() {
                                    start_remote = true;
                                }
                                ui.add_space(30.0);
                            }
                        });
                    });
                });
            }

            ui.add_space(10.0);
            // Built-in Disconnect Protection quick strip
            card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold("DISCONNECT PROTECTION:", 11.0, p.text_muted));
                    dirty |= ui.checkbox(&mut app.config.irl.auto_switch_enabled, "Auto-Switch on Low Signal").changed();
                    if tool_button(ui, if app.irl_protector.force_brb { "Release BRB" } else { "Force BRB Now" }, app.irl_protector.force_brb).clicked() {
                        app.irl_protector.force_brb = !app.irl_protector.force_brb;
                    }
                    ui.label(
                        RichText::new(format!(
                            "State: {} · Threshold < {:.0} kbps ({:.0}s)",
                            app.irl_protector.state.label(),
                            app.config.irl.low_bitrate_kbps,
                            app.config.irl.low_bitrate_trigger_secs
                        ))
                        .size(11.0)
                        .color(p.text_dim),
                    );
                });
            });
        });

    if modal.should_close() || close {
        app.irl_modal_open = false;
    }
    if toggle_srt {
        app.toggle_irl_srt();
    }
    if start_remote {
        app.config.remote_enabled = true;
        app.start_remote_server_if_needed();
        dirty = true;
    }
    if dirty {
        app.save_config_quiet();
    }
}
