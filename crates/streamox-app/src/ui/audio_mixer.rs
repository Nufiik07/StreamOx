//! Per-App Audio Mixer + 1-Click Twitch VOD Track + Pro Mic Audio DSP (RNNoise, Auto-Ducking, Limiter).

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use streamox_engine::{compute_strip_meter, discover_audio_app_channels, supports_process_loopback, vod_excluded_count};

pub fn show_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let time = ui.input(|i| i.time);
    let excluded = vod_excluded_count(&app.config.audio_channels);
    let mut dirty = false;
    let mut scan_apps = false;
    let mut remove_idx: Option<usize> = None;

    card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("PER-APP AUDIO MIXER & PRO MIC DSP", 11.5, p.text_muted));
            if supports_process_loopback() {
                status_chip(ui, p.accent_hover, "WASAPI Loopback", p.text_muted);
            }
            if app.config.vod_track_enabled {
                status_chip(
                    ui,
                    EMERALD,
                    &format!("VOD Shield ({excluded} muted from VOD)"),
                    EMERALD,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "Scan Apps", false)
                    .on_hover_text("Discover running audio apps (Spotify, Discord, games)")
                    .clicked()
                {
                    scan_apps = true;
                }
                if pill_button(ui, "VOD Track", app.config.vod_track_enabled)
                    .on_hover_text("Enable Twitch VOD Track 2 separation (excludes unchecked apps from VODs)")
                    .clicked()
                {
                    app.config.vod_track_enabled = !app.config.vod_track_enabled;
                    dirty = true;
                }
            });
        });

        ui.add_space(8.0);
        let is_live = matches!(app.state, streamox_core::StreamState::Live { .. });

        for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
            let is_mic = ch.id == "mic";
            if is_mic {
                ch.muted = app.config.mic_muted;
            }
            let level = compute_strip_meter(ch, is_live || !ch.muted, time, idx);

            egui::Frame::new()
                .fill(p.bg_base)
                .stroke(Stroke::new(p.border_w, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        ui.allocate_ui(vec2(138.0, 22.0), |ui| {
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(bold(&ch.label, 12.5, p.text_primary)).truncate());
                                if !ch.exe_name.is_empty() {
                                    ui.label(RichText::new(&ch.exe_name).size(10.0).color(p.text_dim));
                                }
                            });
                        });

                        let (mrect, _) = ui.allocate_exact_size(vec2(92.0, 10.0), Sense::hover());
                        let painter = ui.painter();
                        painter.rect_filled(mrect, CornerRadius::same(5), p.bg_surface);
                        if level > 0.01 {
                            let fill_col = if level > 0.88 {
                                LIVE_RED
                            } else if level > 0.72 {
                                AMBER
                            } else {
                                p.accent_hover
                            };
                            let fill_r = Rect::from_min_size(
                                mrect.min,
                                vec2((mrect.width() * level).max(5.0), mrect.height()),
                            );
                            painter.rect_filled(fill_r, CornerRadius::same(5), fill_col);
                        }
                        painter.rect_stroke(mrect, CornerRadius::same(5), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);

                        if ui
                            .add(egui::Slider::new(&mut ch.gain_pct, 0.0..=150.0).suffix("%").show_value(true))
                            .changed()
                        {
                            dirty = true;
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if idx >= 4
                                && icons::icon_button_tinted(ui, Icon::CloseX, 22.0, p.text_muted, LIVE_RED, "Remove strip").clicked()
                            {
                                remove_idx = Some(idx);
                            }

                            let vod_lbl = if ch.vod_track { "VOD ON" } else { "NO VOD" };
                            let (vfill, vstroke, vcol) = if ch.vod_track {
                                (p.bg_surface, Stroke::new(1.0_f32, p.border), p.text_muted)
                            } else {
                                (p.accent_tint, Stroke::new(1.0_f32, p.accent_hover), p.accent_hover)
                            };
                            let vb = egui::Button::new(RichText::new(vod_lbl).font(bold_font(11.0)).color(vcol))
                                .fill(vfill)
                                .stroke(vstroke)
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(64.0, 24.0));
                            if ui
                                .add(vb)
                                .on_hover_text("Toggle inclusion in Twitch VOD Track 2 (NO VOD protects against DMCA)")
                                .clicked()
                            {
                                ch.vod_track = !ch.vod_track;
                                dirty = true;
                            }

                            let mlbl = if ch.muted { "Muted" } else { "Mute" };
                            let mb = egui::Button::new(
                                RichText::new(mlbl)
                                    .font(bold_font(11.0))
                                    .color(if ch.muted { Color32::WHITE } else { p.text_primary }),
                            )
                            .fill(if ch.muted { LIVE_RED } else { p.bg_surface })
                            .stroke(Stroke::new(1.0_f32, if ch.muted { LIVE_RED } else { p.border }))
                            .corner_radius(p.ctrl_radius)
                            .min_size(vec2(52.0, 24.0));
                            if ui.add(mb).clicked() {
                                ch.muted = !ch.muted;
                                if is_mic {
                                    app.config.mic_muted = ch.muted;
                                }
                                dirty = true;
                            }
                        });
                    });

                    // Pro Mic Audio DSP bar right beneath the Microphone strip!
                    if is_mic {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                            if tool_button(ui, "AI Noise Cancel", app.config.mic_ai_noise_cancel)
                                .on_hover_text("Pure-Rust RNNoise (nnnoiseless) — kills keyboard clicks & fan hum")
                                .clicked()
                            {
                                app.config.mic_ai_noise_cancel = !app.config.mic_ai_noise_cancel;
                                dirty = true;
                            }
                            if tool_button(ui, "Auto-Ducking", app.config.mic_auto_ducking)
                                .on_hover_text("Smoothly lowers Game & Spotify volume whenever you speak")
                                .clicked()
                            {
                                app.config.mic_auto_ducking = !app.config.mic_auto_ducking;
                                dirty = true;
                            }
                            if tool_button(ui, "Mic Limiter (-1 dB)", app.config.mic_limiter_enabled)
                                .on_hover_text("Peak guard so loud shouts never clip")
                                .clicked()
                            {
                                app.config.mic_limiter_enabled = !app.config.mic_limiter_enabled;
                                dirty = true;
                            }
                            if app.config.mic_auto_ducking {
                                dirty |= ui
                                    .add(egui::Slider::new(&mut app.config.mic_duck_depth_db, -14.0..=-4.0).suffix(" dB"))
                                    .changed();
                                dirty |= ui
                                    .add(egui::DragValue::new(&mut app.config.mic_duck_release_ms).range(100..=1500).prefix("Rel ").suffix("ms"))
                                    .changed();
                            }
                        });
                    }
                });
            ui.add_space(4.0);
        }
        let _ = pos2(0.0, 0.0);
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
    if dirty {
        app.save_config_quiet();
    }
}
