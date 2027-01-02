use crate::app::{SettingsTab, StreamOxApp};
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Color32, Layout, Margin, RichText, Stroke};

const QUICK_CATEGORIES: &[&str] = &[
    "Just Chatting",
    "IRL",
    "Counter-Strike 2",
    "VALORANT",
    "League of Legends",
    "Minecraft",
    "Grand Theft Auto V",
];

fn check_row(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    dot_col: Color32,
    label: &str,
    status: &str,
    status_col: Color32,
) {
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, dot_col);
                ui.label(bold(label, 12.0, p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(status).size(11.5).color(status_col));
                });
            });
        });
}

fn platform_channel_summary(app: &StreamOxApp) -> String {
    let mut parts = Vec::new();
    let dest = app.config.active_destination_label();
    if app.config.streams_to_kick() {
        let ch = streamox_kick::normalize_kick_slug(&app.config.kick_channel);
        if !ch.is_empty() {
            parts.push(format!("kick/{ch}"));
        } else {
            parts.push("Kick".to_string());
        }
    }
    if app.config.streams_to_twitch() {
        let ch = app.config.twitch_channel.trim().trim_start_matches('#');
        if !ch.is_empty() {
            parts.push(format!("#{ch}"));
        } else {
            parts.push("Twitch".to_string());
        }
    }
    if app.config.streams_to_youtube() {
        parts.push("YouTube Live".to_string());
    }
    let ch_str = if parts.is_empty() {
        dest.to_string()
    } else {
        parts.join(" + ")
    };
    let (w, h) = app.config.resolution.dimensions();
    format!(
        "{ch_str}  ·  {w}×{h} @ {} FPS  ·  {} kbps  ·  {}",
        app.config.fps,
        app.config.bitrate_kbps,
        app.config.encoder.label()
    )
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.preflight_open {
        return;
    }

    let p = palette();
    let edit_only = app.preflight_edit_live;
    let key_ok = app.config.validate_stream_keys().is_ok();
    let dest_label = app.config.active_destination_label();
    let target_summary = platform_channel_summary(app);
    let has_oauth_write = app.config.has_helix_credentials();
    let mic_name = app.config.audio_device.clone();
    let mic_muted = app.config.mic_muted;
    let bw_test = app.config.bandwidth_test && app.config.streams_to_twitch();
    let active_scene_id = app.scenes.active_scene_id.clone();
    let active_scene_name = app
        .scenes
        .active_scene()
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "Scene 1 (Auto Display Capture)".to_string());
    let scene_choices: Vec<(String, String)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();

    let mut close = false;
    let mut go_live = false;
    let mut apply_only = false;
    let mut unmute_and_go = false;
    let mut fix_in_settings = false;
    let mut copy_title = false;
    let mut dont_ask_again = !app.config.preflight_check_enabled;
    let mut switch_scene_to: Option<String> = None;

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(18))
        .shadow(egui::Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(180),
        });

    let modal = egui::Modal::new(egui::Id::new("preflight_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(476.0);
            ui.horizontal(|ui| {
                let heading = if edit_only {
                    "Edit Stream Info"
                } else {
                    "Go Live — Stream Setup"
                };
                ui.label(bold(heading, 16.5, p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::icon_button_tinted(
                        ui,
                        Icon::CloseX,
                        24.0,
                        p.text_muted,
                        p.text_primary,
                        "Cancel",
                    )
                    .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new(if edit_only {
                    "Update title & category live without interrupting your stream."
                } else {
                    "Set your stream title & category before going live."
                })
                .size(11.5)
                .color(p.text_muted),
            );
            ui.add_space(10.0);

            // 1. Stream Title (`Názov streamu`) + 1-click Copy Title
            ui.label(bold("Stream Title", 11.5, p.text_muted));
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                let copy_w = 84.0;
                let input_w = (ui.available_width() - copy_w - 6.0).max(160.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.config.stream_title)
                        .hint_text("e.g. Ranked grind to Immortal! | !commands")
                        .desired_width(input_w),
                );
                if pill_button(ui, "Copy Title", false)
                    .on_hover_text("Copy stream title to clipboard (handy for Kick/YouTube RTMP stream key mode)")
                    .clicked()
                {
                    copy_title = true;
                }
            });
            if !has_oauth_write {
                ui.label(
                    RichText::new(
                        "Synced to Discord RPC, Recording metadata & Title widget. Use Copy Title to paste on Kick/YouTube dashboard.",
                    )
                    .size(10.0)
                    .color(p.text_dim),
                );
            }
            ui.add_space(8.0);

            // 2. Category / Game (`Kategória / Hra`) + quick preset pills
            ui.label(bold("Category / Game", 11.5, p.text_muted));
            ui.add_space(3.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.config.stream_category)
                    .hint_text("e.g. Just Chatting, Counter-Strike 2, IRL...")
                    .desired_width(ui.available_width()),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for &cat in QUICK_CATEGORIES {
                    let active = app.config.stream_category.eq_ignore_ascii_case(cat);
                    if tool_button(ui, cat, active).clicked() {
                        app.config.stream_category = cat.to_string();
                    }
                }
            });
            ui.add_space(10.0);

            // 3. Platform Target Summary (active destination, resolution, FPS, bitrate, encoder)
            egui::Frame::new()
                .fill(p.bg_base)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let dot = if key_ok { EMERALD } else { LIVE_RED };
                        let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, dot);
                        ui.label(bold(&dest_label, 12.0, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let badge = if !key_ok {
                                ("Missing Stream Key", LIVE_RED)
                            } else if bw_test {
                                ("Bandwidth Test", AMBER)
                            } else {
                                ("Ready", EMERALD)
                            };
                            ui.label(bold(badge.0, 11.0, badge.1));
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(RichText::new(&target_summary).size(11.0).color(p.text_muted));
                });

            if !edit_only {
                ui.add_space(6.0);
                // Active Scene quick selector (if user has scenes)
                if !scene_choices.is_empty() {
                    egui::Frame::new()
                        .fill(p.bg_base)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.5, p.accent);
                                ui.label(bold("Active Scene", 12.0, p.text_primary));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    egui::ComboBox::from_id_salt("preflight_scene")
                                        .selected_text(&active_scene_name)
                                        .width(165.0)
                                        .show_ui(ui, |ui| {
                                            for (id, name) in &scene_choices {
                                                if ui.selectable_label(*id == active_scene_id, name).clicked() {
                                                    switch_scene_to = Some(id.clone());
                                                }
                                            }
                                        });
                                });
                            });
                        });
                    ui.add_space(6.0);
                }

                // Microphone sanity check
                match (mic_name.as_deref(), mic_muted) {
                    (Some(dev), false) => check_row(ui, &p, EMERALD, "Microphone", dev, EMERALD),
                    (Some(dev), true) => check_row(ui, &p, AMBER, "Microphone", &format!("MUTED ({dev})"), AMBER),
                    (None, _) => check_row(ui, &p, EMERALD, "Audio Engine", "WASAPI System Default", EMERALD),
                }

                ui.add_space(10.0);
                ui.checkbox(&mut dont_ask_again, "Don't ask again — start immediately");
            }

            ui.add_space(12.0);

            // Action Buttons
            ui.horizontal(|ui| {
                if edit_only {
                    if cta_button(ui, "Apply Changes", p.accent, p.accent_text, vec2(148.0, 32.0)).clicked() {
                        apply_only = true;
                    }
                } else if !key_ok {
                    if cta_button(ui, "Open Settings to Fix", p.accent, p.accent_text, vec2(168.0, 32.0)).clicked() {
                        fix_in_settings = true;
                    }
                } else if mic_muted && mic_name.is_some() {
                    if cta_button(ui, "Unmute & Go Live", p.accent, p.accent_text, vec2(150.0, 32.0)).clicked() {
                        unmute_and_go = true;
                    }
                    if pill_button(ui, "Go Live Muted", false).clicked() {
                        go_live = true;
                    }
                } else {
                    let lbl = if bw_test { "Start Bandwidth Test" } else { "Go Live Now" };
                    let col = if bw_test { p.accent } else { LIVE_RED };
                    let txt = if bw_test { p.accent_text } else { Color32::WHITE };
                    if cta_button(ui, lbl, col, txt, vec2(162.0, 32.0)).clicked() {
                        go_live = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cancel_lbl = if edit_only { "Close" } else { "Cancel" };
                    if pill_button(ui, cancel_lbl, false).clicked() {
                        close = true;
                    }
                });
            });
        });

    if modal.should_close() {
        close = true;
    }

    if copy_title {
        let txt = app.config.stream_title.trim().to_string();
        if txt.is_empty() {
            app.bus.hud_notice("Enter a stream title first");
        } else {
            ctx.copy_text(txt);
            app.bus.hud_notice("Stream title copied to clipboard!");
        }
    }

    if let Some(id) = switch_scene_to {
        app.switch_scene(&id);
    }

    if !edit_only {
        let new_enabled = !dont_ask_again;
        if new_enabled != app.config.preflight_check_enabled {
            app.config.preflight_check_enabled = new_enabled;
            app.save_config_quiet();
        }
    }

    if fix_in_settings {
        app.preflight_open = false;
        app.preflight_edit_live = false;
        app.open_settings_tab(SettingsTab::Account);
    } else if apply_only {
        app.apply_stream_title_and_category();
        app.preflight_open = false;
        app.preflight_edit_live = false;
        app.bus.hud_notice("Stream info updated");
    } else if unmute_and_go {
        app.config.mic_muted = false;
        app.apply_stream_title_and_category();
        app.start_stream_now();
    } else if go_live {
        app.apply_stream_title_and_category();
        app.start_stream_now();
    } else if close {
        app.preflight_open = false;
        app.preflight_edit_live = false;
    }
}
