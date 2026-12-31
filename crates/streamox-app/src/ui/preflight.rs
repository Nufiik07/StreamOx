use crate::app::{SettingsTab, StreamOxApp};
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke};

fn check_row(ui: &mut egui::Ui, dot_col: Color32, label: &str, status: &str, status_col: Color32) {
    egui::Frame::new()
        .fill(BG_BASE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CTRL_RADIUS)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, dot_col);
                ui.label(bold(label, 13.0, TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(status).size(12.5).color(status_col));
                });
            });
        });
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.preflight_open {
        return;
    }

    let key_check = app.config.validate_stream_keys();
    let key_ok = key_check.is_ok();
    let dest_label = app.config.active_destination_label();
    let mic_name = app.config.audio_device.clone();
    let mic_muted = app.config.mic_muted;
    let bw_test = app.config.bandwidth_test && app.config.streams_to_twitch();
    let active_scene_id = app.scenes.active_scene_id.clone();
    let active_scene_name = app
        .scenes
        .active_scene()
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "None (Blank Canvas)".to_string());
    let scene_choices: Vec<(String, String)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();

    let mut close = false;
    let mut go_live = false;
    let mut unmute_and_go = false;
    let mut fix_in_settings = false;
    let mut dont_ask_again = !app.config.preflight_check_enabled;
    let mut switch_scene_to: Option<String> = None;

    let frame = egui::Frame::new()
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CARD_RADIUS)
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
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                ui.label(bold("Pre-Flight Check", 17.5, TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, TEXT_MUTED, TEXT_PRIMARY, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new("Quick sanity check before starting your broadcast.")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(10.0);

            // 1. Stream Key & Destination
            if key_ok {
                check_row(ui, EMERALD, "Destination & Key", &format!("{dest_label} (configured)"), EMERALD);
            } else {
                check_row(ui, LIVE_RED, "Destination & Key", &format!("{dest_label} — missing key"), LIVE_RED);
            }
            ui.add_space(6.0);

            // 2. Active Scene (with quick inline scene selector)
            egui::Frame::new()
                .fill(BG_BASE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, ACCENT_HOVER);
                        ui.label(bold("Active Scene", 13.0, TEXT_PRIMARY));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            egui::ComboBox::from_id_salt("preflight_scene")
                                .selected_text(&active_scene_name)
                                .width(150.0)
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

            // 3. Microphone
            match (mic_name.as_deref(), mic_muted) {
                (Some(dev), false) => check_row(ui, EMERALD, "Microphone", dev, EMERALD),
                (Some(dev), true) => check_row(ui, AMBER, "Microphone", &format!("MUTED ({dev})"), AMBER),
                (None, _) => check_row(ui, AMBER, "Microphone", "None selected (silent audio)", AMBER),
            }
            ui.add_space(6.0);

            // 4. Bandwidth Test status
            if bw_test {
                check_row(
                    ui,
                    AMBER,
                    "Broadcast Mode",
                    "Bandwidth Test (?bandwidthtest=true)",
                    AMBER,
                );
            } else {
                check_row(ui, LIVE_RED, "Broadcast Mode", &format!("LIVE — Public on {dest_label}"), LIVE_RED);
            }

            ui.add_space(12.0);
            ui.checkbox(&mut dont_ask_again, "Don't ask again (re-enable anytime in Settings -> Workspace)");
            ui.add_space(12.0);

            // Action Buttons
            ui.horizontal(|ui| {
                if !key_ok {
                    if cta_button(ui, "Open Settings to Fix", ACCENT, ACCENT_TEXT, vec2(160.0, 34.0)).clicked() {
                        fix_in_settings = true;
                    }
                } else if mic_muted && mic_name.is_some() {
                    if cta_button(ui, "Unmute & Go Live", ACCENT, ACCENT_TEXT, vec2(150.0, 34.0)).clicked() {
                        unmute_and_go = true;
                    }
                    if pill_button(ui, "Go Live Muted", false).clicked() {
                        go_live = true;
                    }
                } else {
                    let lbl = if bw_test { "Start Bandwidth Test" } else { "Go Live Now" };
                    let col = if bw_test { ACCENT } else { LIVE_RED };
                    if cta_button(ui, lbl, col, Color32::WHITE, vec2(160.0, 34.0)).clicked() {
                        go_live = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill_button(ui, "Cancel", false).clicked() {
                        close = true;
                    }
                });
            });
            let _ = CornerRadius::same(0);
        });

    if modal.should_close() {
        close = true;
    }

    if let Some(id) = switch_scene_to {
        app.switch_scene(&id);
    }

    let new_enabled = !dont_ask_again;
    if new_enabled != app.config.preflight_check_enabled {
        app.config.preflight_check_enabled = new_enabled;
        app.save_config_quiet();
    }

    if fix_in_settings {
        app.preflight_open = false;
        app.open_settings_tab(SettingsTab::Account);
    } else if unmute_and_go {
        app.config.mic_muted = false;
        app.save_config_quiet();
        app.start_stream_now();
    } else if go_live {
        app.start_stream_now();
    } else if close {
        app.preflight_open = false;
    }
}
