//! Pro Broadcast Audio Mixer (Vertical Stereo dB VU Meters + Compact Horizontal Bars toggle)
//! + 1-Click Twitch VOD Track + Pro Mic Audio DSP (RNNoise, Auto-Ducking, Limiter).

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use streamox_core::tr;
use streamox_engine::{discover_audio_app_channels, supports_process_loopback, vod_excluded_count};

fn gain_pct_to_db(pct: f32) -> f32 {
    if pct <= 0.5 {
        -60.0
    } else {
        (20.0 * (pct / 100.0).log10()).clamp(-60.0, 6.0)
    }
}

fn paint_vertical_stereo_vu(
    painter: &egui::Painter,
    rect: Rect,
    left_lvl: f32,
    right_lvl: f32,
    peak_lvl: f32,
    p: &ThemePalette,
) {
    let scale_w = 24.0;
    let meter_area = Rect::from_min_max(pos2(rect.left() + scale_w, rect.top()), rect.max);
    let col_gap = 3.0;
    let col_w = ((meter_area.width() - col_gap) * 0.5).max(6.0);

    // Crisp dB scale markings (0, -12, -24, -40, -60)
    for (frac, lbl) in [(0.0, "0"), (0.22, "-12"), (0.46, "-24"), (0.72, "-40"), (0.98, "-60")] {
        let y = rect.top() + frac * rect.height();
        painter.text(
            pos2(rect.left() + scale_w - 4.0, y),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::monospace(8.5),
            p.text_dim,
        );
        painter.hline((rect.left() + scale_w - 2.0)..=rect.right(), y, Stroke::new(0.6_f32, p.border));
    }

    for (ci, lvl) in [left_lvl, right_lvl].iter().enumerate() {
        let x0 = meter_area.left() + ci as f32 * (col_w + col_gap);
        let col_r = Rect::from_min_size(pos2(x0, meter_area.top()), vec2(col_w, meter_area.height()));
        painter.rect_filled(col_r, CornerRadius::same(2), p.bg_base);

        // Segmented green -> yellow -> red VU blocks
        let segs = 20usize;
        let seg_h = col_r.height() / segs as f32;
        let lit = (*lvl * segs as f32).round() as usize;
        for s_i in 0..lit.min(segs) {
            let norm = (s_i + 1) as f32 / segs as f32;
            let col = if norm > 0.85 {
                LIVE_RED
            } else if norm > 0.65 {
                AMBER
            } else {
                EMERALD
            };
            let sy = col_r.bottom() - (s_i + 1) as f32 * seg_h;
            let sr = Rect::from_min_size(pos2(col_r.left() + 1.0, sy + 0.6), vec2((col_w - 2.0).max(2.0), (seg_h - 1.4).max(1.5)));
            painter.rect_filled(sr, CornerRadius::ZERO, col);
        }

        // Peak-hold line
        if peak_lvl > 0.02 {
            let py = col_r.bottom() - peak_lvl.clamp(0.0, 1.0) * col_r.height();
            let pcol = if peak_lvl > 0.85 { LIVE_RED } else if peak_lvl > 0.65 { AMBER } else { Color32::WHITE };
            painter.hline((col_r.left() + 1.0)..=(col_r.right() - 1.0), py, Stroke::new(1.5_f32, pcol));
        }
        painter.rect_stroke(col_r, CornerRadius::same(2), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
    }
}

pub fn show_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let excluded = vod_excluded_count(&app.config.audio_channels);
    let meters_snap = app.audio_engine.meters_snapshot();
    let diag = meters_snap.diagnostic;
    let mut dirty = false;
    let mut scan_apps = false;
    let mut run_mic_test = false;
    let mut remove_idx: Option<usize> = None;

    card_frame().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            ui.label(bold(tr(lang, "audio_mixer"), 11.0, p.text_muted));
            if supports_process_loopback() {
                ui.label(
                    RichText::new(if diag.mic_stream_active || diag.desktop_stream_active {
                        "WASAPI LIVE"
                    } else {
                        "WASAPI"
                    })
                    .monospace()
                    .size(10.0)
                    .color(if diag.mic_stream_active || diag.desktop_stream_active {
                        EMERALD
                    } else {
                        p.text_dim
                    }),
                );
            }
            if app.config.vod_track_enabled {
                ui.label(RichText::new(format!("VOD Shield ({excluded})")).monospace().size(10.5).color(EMERALD));
            }
            let diag_col = if diag.testing {
                p.accent
            } else if diag.signal_ok {
                EMERALD
            } else {
                AMBER
            };
            ui.label(RichText::new(&diag.status_text).size(10.5).color(diag_col));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ghost_toggle(
                    ui,
                    if app.config.mixer_vertical_meters { "Vertical dB" } else { "Horizontal" },
                    app.config.mixer_vertical_meters,
                )
                .on_hover_text("Switch between Vertical Stereo dB VU Meters and Compact Horizontal Bars")
                .clicked()
                {
                    app.config.mixer_vertical_meters = !app.config.mixer_vertical_meters;
                    dirty = true;
                }
                if ghost_button(ui, "Scan Apps", false)
                    .on_hover_text("Discover running audio apps (Spotify, Discord, games)")
                    .clicked()
                {
                    scan_apps = true;
                }
                if ghost_toggle(ui, "VOD Track", app.config.vod_track_enabled)
                    .on_hover_text("Enable Twitch VOD Track 2 separation (excludes unchecked apps from VODs)")
                    .clicked()
                {
                    app.config.vod_track_enabled = !app.config.vod_track_enabled;
                    dirty = true;
                }
                if ghost_toggle(ui, "Monitor Mic", app.config.mic_monitor_enabled)
                    .on_hover_text("Play real-time processed microphone loopback to your headphones")
                    .clicked()
                {
                    app.config.mic_monitor_enabled = !app.config.mic_monitor_enabled;
                    dirty = true;
                }
                if ghost_button(
                    ui,
                    if diag.testing { "Testing Mic..." } else { "Test Mic" },
                    diag.testing,
                )
                .on_hover_text("Run a 3-second real WASAPI microphone signal check")
                .clicked()
                {
                    run_mic_test = true;
                }
            });
        });

        ui.add_space(6.0);

        if app.config.mixer_vertical_meters {
            // Pro Broadcast Vertical Stereo dB Console (Real WASAPI RMS & Peak dBFS!)
            egui::ScrollArea::horizontal()
                .id_salt("mixer_vert_scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                            let is_mic = ch.id == "mic";
                            if is_mic {
                                ch.muted = app.config.mic_muted;
                            }
                            let rm = app.audio_engine.strip_meter(&ch.id, ch.muted, ch.gain_pct);
                            let lvl_l = rm.rms_l_norm;
                            let lvl_r = rm.rms_r_norm;
                            let peak = rm.peak_norm;
                            let db = gain_pct_to_db(ch.gain_pct);

                            egui::Frame::new()
                                .fill(p.bg_base)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(p.ctrl_radius)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(114.0);
                                    ui.vertical(|ui| {
                                        // Strip title + remove
                                        ui.horizontal(|ui| {
                                            ui.add(egui::Label::new(bold(&ch.label, 11.5, p.text_primary)).truncate());
                                            if idx >= 4 {
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if icons::icon_button_tinted(ui, Icon::CloseX, 16.0, p.text_dim, LIVE_RED, "Remove strip").clicked() {
                                                        remove_idx = Some(idx);
                                                    }
                                                });
                                            }
                                        });
                                        ui.label(
                                            RichText::new(if ch.muted { "-inf dB".to_string() } else { format!("{db:+.1} dB") })
                                                .monospace()
                                                .size(10.0)
                                                .color(if ch.muted { LIVE_RED } else { p.text_muted }),
                                        );
                                        ui.add_space(4.0);

                                        // Vertical stereo VU meter + vertical fader side-by-side
                                        ui.horizontal(|ui| {
                                            let (mrect, _) = ui.allocate_exact_size(vec2(54.0, 92.0), Sense::hover());
                                            paint_vertical_stereo_vu(ui.painter(), mrect, lvl_l, lvl_r, peak, &p);
                                            ui.add_space(4.0);
                                            let slider = egui::Slider::new(&mut ch.gain_pct, 0.0..=150.0)
                                                .vertical()
                                                .show_value(false);
                                            if ui.add_sized(vec2(20.0, 92.0), slider).changed() {
                                                dirty = true;
                                            }
                                        });

                                        ui.add_space(5.0);
                                        // Mute + VOD Shield row
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let mb = egui::Button::new(
                                                RichText::new(if ch.muted { "M" } else { "ON" })
                                                    .font(bold_font(10.0))
                                                    .color(if ch.muted { Color32::WHITE } else { p.text_primary }),
                                            )
                                            .fill(if ch.muted { LIVE_RED } else { p.bg_surface })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(p.ctrl_radius)
                                            .min_size(vec2(34.0, 20.0));
                                            if ui.add(mb).on_hover_text("Mute / Unmute").clicked() {
                                                ch.muted = !ch.muted;
                                                if is_mic {
                                                    app.config.mic_muted = ch.muted;
                                                }
                                                dirty = true;
                                            }

                                            let vod_lbl = if ch.vod_track { "VOD" } else { "NO-VOD" };
                                            let vb = egui::Button::new(
                                                RichText::new(vod_lbl)
                                                    .font(bold_font(9.5))
                                                    .color(if ch.vod_track { p.text_muted } else { EMERALD }),
                                            )
                                            .fill(if ch.vod_track { p.bg_surface } else { active_neutral_bg(&p) })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(p.ctrl_radius)
                                            .min_size(vec2(54.0, 20.0));
                                            if ui.add(vb).on_hover_text("Toggle Twitch VOD Track 2 shield").clicked() {
                                                ch.vod_track = !ch.vod_track;
                                                dirty = true;
                                            }
                                        });
                                    });
                                });
                        }
                    });
                });

            // Compact Pro Mic DSP row beneath the vertical strips
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                ui.label(bold("MIC DSP:", 10.0, p.text_dim));
                if ghost_toggle(ui, "RNNoise AI", app.config.mic_ai_noise_cancel).clicked() {
                    app.config.mic_ai_noise_cancel = !app.config.mic_ai_noise_cancel;
                    dirty = true;
                }
                if ghost_toggle(ui, "Auto-Duck", app.config.mic_auto_ducking).clicked() {
                    app.config.mic_auto_ducking = !app.config.mic_auto_ducking;
                    dirty = true;
                }
                if ghost_toggle(ui, "Limiter -1 dB", app.config.mic_limiter_enabled).clicked() {
                    app.config.mic_limiter_enabled = !app.config.mic_limiter_enabled;
                    dirty = true;
                }
                if app.config.mic_auto_ducking {
                    dirty |= ui.add(egui::Slider::new(&mut app.config.mic_duck_depth_db, -14.0..=-4.0).suffix(" dB")).changed();
                }
            });
        } else {
            // Compact Horizontal Bars mode (Real WASAPI RMS dBFS!)
            for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                let is_mic = ch.id == "mic";
                if is_mic {
                    ch.muted = app.config.mic_muted;
                }
                let rm = app.audio_engine.strip_meter(&ch.id, ch.muted, ch.gain_pct);
                let level = rm.rms_l_norm.max(rm.rms_r_norm);
                let db = gain_pct_to_db(ch.gain_pct);

                egui::Frame::new()
                    .fill(p.bg_base)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            ui.allocate_ui(vec2(120.0, 20.0), |ui| {
                                ui.add(egui::Label::new(bold(&ch.label, 12.0, p.text_primary)).truncate());
                            });

                            let (mrect, _) = ui.allocate_exact_size(vec2(96.0, 8.0), Sense::hover());
                            let painter = ui.painter();
                            painter.rect_filled(mrect, CornerRadius::same(4), p.bg_surface);
                            if level > 0.01 {
                                let fill_col = if level > 0.85 { LIVE_RED } else if level > 0.65 { AMBER } else { EMERALD };
                                let fill_r = Rect::from_min_size(mrect.min, vec2((mrect.width() * level).max(4.0), mrect.height()));
                                painter.rect_filled(fill_r, CornerRadius::same(4), fill_col);
                            }

                            if ui.add(egui::Slider::new(&mut ch.gain_pct, 0.0..=150.0).show_value(false)).changed() {
                                dirty = true;
                            }
                            ui.label(RichText::new(format!("{db:+.1} dB")).monospace().size(10.5).color(p.text_muted));

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if idx >= 4 && icons::icon_button_tinted(ui, Icon::CloseX, 20.0, p.text_muted, LIVE_RED, "Remove strip").clicked() {
                                    remove_idx = Some(idx);
                                }
                                if ghost_toggle(ui, if ch.vod_track { "VOD ON" } else { "NO VOD" }, !ch.vod_track).clicked() {
                                    ch.vod_track = !ch.vod_track;
                                    dirty = true;
                                }
                                let mb = egui::Button::new(
                                    RichText::new(if ch.muted { "Muted" } else { "Mute" })
                                        .font(bold_font(11.0))
                                        .color(if ch.muted { Color32::WHITE } else { p.text_primary }),
                                )
                                .fill(if ch.muted { LIVE_RED } else { p.bg_surface })
                                .stroke(Stroke::NONE)
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(50.0, 22.0));
                                if ui.add(mb).clicked() {
                                    ch.muted = !ch.muted;
                                    if is_mic {
                                        app.config.mic_muted = ch.muted;
                                    }
                                    dirty = true;
                                }
                            });
                        });
                    });
                ui.add_space(3.0);
            }
        }
    });

    if let Some(idx) = remove_idx {
        app.config.audio_channels.remove(idx);
        dirty = true;
    }
    if scan_apps {
        let found = discover_audio_app_channels(&app.config.audio_channels);
        let n = found.len();
        app.config.audio_channels.extend(found);
        if n > 0 {
            dirty = true;
            app.bus.system(format!("Audio Mixer discovered {n} running audio app(s)"));
        } else {
            app.bus.log("Audio Mixer: no new known audio apps detected");
        }
    }
    if run_mic_test {
        app.audio_engine.start_mic_test();
    }
    if dirty {
        app.audio_engine.sync_from_config(&app.config);
        app.save_config_quiet();
    }
}
