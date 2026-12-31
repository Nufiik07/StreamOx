//! Ultra-slim 24px IDE-style Status Footer (`#0E0E11`, `1px` top hairline `#222226`).
//! Displays live CPU %, RAM MB, FPS, Stream Timer, Recording Timer, Signal Health bars,
//! Encoder/Resolution readout, and latest log preview — all tabular monospace with zero jitter.

use crate::app::StreamOxApp;
use crate::theme::*;
use egui::{pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke};
use streamox_core::StreamState;

fn footer_sep(ui: &mut egui::Ui) {
    ui.label(RichText::new("·").size(11.0).color(palette().text_dim));
}

fn paint_signal_bars(painter: &egui::Painter, rect: Rect, quality: u8, active: bool) {
    let bars = 4usize;
    let bw = 2.5;
    let gap = 1.8;
    let active_bars = if !active {
        0
    } else if quality >= 75 {
        4
    } else if quality >= 50 {
        3
    } else if quality >= 25 {
        2
    } else {
        1
    };
    let col = if active_bars >= 3 {
        EMERALD
    } else if active_bars == 2 {
        AMBER
    } else {
        LIVE_RED
    };
    for i in 0..bars {
        let frac = (i + 1) as f32 / bars as f32;
        let bh = (rect.height() * frac).max(3.0);
        let x = rect.left() + i as f32 * (bw + gap);
        let r = Rect::from_min_size(pos2(x, rect.bottom() - bh), vec2(bw, bh));
        painter.rect_filled(r, CornerRadius::same(1), if i < active_bars { col } else { Color32::from_rgb(0x2A, 0x2A, 0x32) });
    }
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();
    let bg = footer_bg(&p);
    let divider = hairline_border(&p);
    let is_live = matches!(app.state, StreamState::Live { .. });
    let rec_on = app.recorder.is_recording();

    let is_obs_classic = app.config.theme_preset == streamox_core::AppThemePreset::Old;
    let bar_h = if is_obs_classic { 22.0 } else { 24.0 };

    egui::TopBottomPanel::bottom("log_bar")
        .exact_height(bar_h)
        .frame(egui::Frame::new().fill(bg).inner_margin(Margin::symmetric(10, 0)))
        .show_separator_line(false)
        .show(ctx, |ui| {
            if is_obs_classic {
                // Exact OBS 32 22px Bottom Status Bar: flat #1E2028 with right-aligned OBS telemetry:
                // [green signal bars] LIVE 00:00:00  REC 00:00:00  CPU: X.X%  60.00 / 60.00 FPS  RAM: XX MB
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some(last) = app.logs.back() {
                        let color = if last.contains("ERROR") {
                            LIVE_RED
                        } else if last.contains("WARNING") {
                            AMBER
                        } else {
                            p.text_dim
                        };
                        ui.add(egui::Label::new(RichText::new(last).size(10.5).color(color)).truncate());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(
                            RichText::new(format!("RAM: {:.0} MB", app.sys_stats.ram_mb))
                                .monospace()
                                .size(10.5)
                                .color(p.text_muted),
                        );
                        let cur_fps = if is_live && app.stats.fps > 0.1 {
                            app.stats.fps
                        } else {
                            app.config.fps as f32
                        };
                        ui.label(
                            RichText::new(format!("{cur_fps:.2} / {:.2} FPS", app.config.fps as f32))
                                .monospace()
                                .size(10.5)
                                .color(p.text_muted),
                        );
                        ui.label(
                            RichText::new(format!("CPU: {:.1}%", app.sys_stats.cpu_pct))
                                .monospace()
                                .size(10.5)
                                .color(if app.sys_stats.cpu_pct > 55.0 { AMBER } else { p.text_muted }),
                        );
                        ui.label(
                            RichText::new(format!("REC {}", fmt_uptime(if rec_on { app.recorder.elapsed_secs() } else { 0 })))
                                .monospace()
                                .size(10.5)
                                .color(if rec_on { LIVE_RED } else { p.text_muted }),
                        );
                        let (rdr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                        ui.painter().circle_filled(rdr.center(), 2.8, if rec_on { LIVE_RED } else { p.text_dim });
                        ui.label(
                            RichText::new(format!("LIVE {}", fmt_uptime(if is_live { app.stats.uptime_secs } else { 0 })))
                                .monospace()
                                .size(10.5)
                                .color(if is_live { LIVE_RED } else { p.text_muted }),
                        );
                        let (ldr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                        ui.painter().circle_filled(ldr.center(), 2.8, if is_live { LIVE_RED } else { p.text_dim });
                        let sig_q = if is_live {
                            if app.stats.dropped_frames == 0 { 95 } else if app.stats.dropped_frames < 20 { 65 } else { 30 }
                        } else {
                            90
                        };
                        let (srect, _) = ui.allocate_exact_size(vec2(16.0, 11.0), Sense::hover());
                        paint_signal_bars(ui.painter(), srect, sig_q, true);
                    });
                });
                let r = ui.max_rect();
                ui.painter().hline(
                    (r.left() - 10.0)..=(r.right() + 10.0),
                    r.top() + 0.5,
                    Stroke::new(1.0_f32, YAMI_BORDER),
                );
                return;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Signal health bars
                let sig_q = if is_live {
                    if app.stats.dropped_frames == 0 { 95 } else if app.stats.dropped_frames < 20 { 65 } else { 30 }
                } else {
                    0
                };
                let (srect, sresp) = ui.allocate_exact_size(vec2(16.0, 11.0), Sense::hover());
                paint_signal_bars(ui.painter(), srect, sig_q, is_live);
                sresp.on_hover_text(if is_live {
                    format!("Stream Signal · {:.0} kbps · {} dropped frames", app.stats.bitrate_kbps, app.stats.dropped_frames)
                } else {
                    "Stream offline".into()
                });

                // FFmpeg indicator
                let (ff_dot, ff_txt, ff_col) = match &app.ffmpeg_version {
                    Some(_) => (EMERALD, "FFmpeg", p.text_muted),
                    None => (LIVE_RED, "FFmpeg missing", LIVE_RED),
                };
                let (dr, _) = ui.allocate_exact_size(vec2(5.5, 5.5), Sense::hover());
                ui.painter().circle_filled(dr.center(), 2.6, ff_dot);
                ui.label(RichText::new(ff_txt).size(11.0).color(ff_col));

                footer_sep(ui);
                let (_w, h) = app.config.resolution.dimensions();
                ui.label(
                    RichText::new(format!("{} {h}p{}", app.config.encoder.short_label(), app.config.fps))
                        .monospace()
                        .size(10.5)
                        .color(p.text_muted),
                );

                // Live CPU %, RAM MB, Bitrate kbps, FPS & Dropped % (strictly tabular monospace)
                footer_sep(ui);
                ui.label(
                    RichText::new(format!("CPU {:.1}%", app.sys_stats.cpu_pct))
                        .monospace()
                        .size(10.5)
                        .color(if app.sys_stats.cpu_pct > 55.0 { AMBER } else { p.text_muted }),
                );
                footer_sep(ui);
                ui.label(
                    RichText::new(format!("RAM {:.0} MB", app.sys_stats.ram_mb))
                        .monospace()
                        .size(10.5)
                        .color(p.text_muted),
                );
                footer_sep(ui);
                let kbps = if is_live { app.stats.bitrate_kbps } else { app.config.bitrate_kbps as f32 };
                ui.label(
                    RichText::new(format!("{kbps:.0} kbps"))
                        .monospace()
                        .size(10.5)
                        .color(p.text_muted),
                );
                footer_sep(ui);
                let cur_fps = if is_live && app.stats.fps > 0.1 {
                    app.stats.fps
                } else {
                    app.config.fps as f32
                };
                ui.label(
                    RichText::new(format!("{cur_fps:.1} FPS"))
                        .monospace()
                        .size(10.5)
                        .color(p.text_muted),
                );
                footer_sep(ui);
                let drop_pct = if is_live && app.stats.uptime_secs > 0 {
                    let total_f = (app.stats.uptime_secs as f32 * app.config.fps.max(1) as f32).max(1.0);
                    ((app.stats.dropped_frames as f32 / total_f) * 100.0).min(100.0)
                } else {
                    0.0
                };
                ui.label(
                    RichText::new(format!("{drop_pct:.1}% Dropped"))
                        .monospace()
                        .size(10.5)
                        .color(if drop_pct > 1.0 { LIVE_RED } else { p.text_muted }),
                );

                // Stream & Recording Timers with tiny status dots
                footer_sep(ui);
                let (ldr, _) = ui.allocate_exact_size(vec2(5.5, 5.5), Sense::hover());
                ui.painter().circle_filled(ldr.center(), 2.5, if is_live { LIVE_RED } else { p.text_dim });
                ui.label(
                    RichText::new(format!("LIVE {}", fmt_uptime(if is_live { app.stats.uptime_secs } else { 0 })))
                        .monospace()
                        .size(10.5)
                        .color(if is_live { p.text_primary } else { p.text_dim }),
                );
                footer_sep(ui);
                let (rdr, _) = ui.allocate_exact_size(vec2(5.5, 5.5), Sense::hover());
                ui.painter().circle_filled(rdr.center(), 2.5, if rec_on { LIVE_RED } else { p.text_dim });
                ui.label(
                    RichText::new(format!("REC {}", fmt_uptime(if rec_on { app.recorder.elapsed_secs() } else { 0 })))
                        .monospace()
                        .size(10.5)
                        .color(if rec_on { p.text_primary } else { p.text_dim }),
                );

                if app.virtual_cam_active {
                    footer_sep(ui);
                    ui.label(RichText::new("VCAM").monospace().size(10.5).color(EMERALD));
                }
                if app.config.mic_muted {
                    footer_sep(ui);
                    ui.label(RichText::new("Mic muted").size(10.5).color(LIVE_RED));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let label = format!("Logs ({})", app.logs.len());
                    let log_btn = ui.add(
                        egui::Button::new(
                            RichText::new(label)
                                .size(11.0)
                                .color(if app.logs_open { p.text_primary } else { p.text_muted }),
                        )
                        .fill(if app.logs_open { active_neutral_bg(&p) } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(p.ctrl_radius)
                        .min_size(vec2(0.0, 18.0)),
                    );
                    if log_btn.clicked() {
                        app.logs_open = !app.logs_open;
                    }
                    if let Some(last) = app.logs.back() {
                        let color = if last.contains("ERROR") {
                            LIVE_RED
                        } else if last.contains("WARNING") {
                            AMBER
                        } else {
                            p.text_dim
                        };
                        ui.add(
                            egui::Label::new(RichText::new(last).monospace().size(10.5).color(color))
                                .truncate(),
                        );
                    }
                });
            });
            let r = ui.max_rect();
            ui.painter().hline(
                (r.left() - 10.0)..=(r.right() + 10.0),
                r.top() + 0.5,
                Stroke::new(p.border_w, divider),
            );
        });

    if app.logs_open {
        egui::TopBottomPanel::bottom("log_drawer")
            .exact_height(148.0)
            .frame(egui::Frame::new().fill(p.bg_base).inner_margin(Margin::symmetric(12, 8)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().hline(
                    (r.left() - 12.0)..=(r.right() + 12.0),
                    r.top() - 7.5,
                    Stroke::new(p.border_w, divider),
                );
                ui.horizontal(|ui| {
                    section_label(ui, "ENGINE LOGS");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Clear", false).clicked() {
                            app.logs.clear();
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for l in &app.logs {
                            let color = if l.contains("ERROR") {
                                LIVE_RED
                            } else if l.contains("WARNING") {
                                AMBER
                            } else {
                                p.text_muted
                            };
                            ui.label(RichText::new(l).monospace().size(11.0).color(color));
                        }
                    });
            });
    }
}
