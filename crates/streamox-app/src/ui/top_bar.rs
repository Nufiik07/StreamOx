//! Ultra-clean 46px Pro Desktop Top Bar with flat underline tabs and HUD quick-popover.

use crate::app::{SettingsTab, StreamOxApp};
use crate::icons;
use crate::logo;
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Margin, Rect, RichText, Sense, Stroke, UiBuilder,
};
use streamox_core::{AppThemePreset, GhostHudCorner, LayoutPreset, StreamState, StudioLayoutKind, WorkspaceMode};

const WIDE: f32 = 1080.0;

fn status_badge_frame(fill: Color32, stroke: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .corner_radius(PILL_RADIUS)
        .inner_margin(Margin::symmetric(9, 2))
}

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(6.5, 6.5), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.25, color);
}

pub fn status_pill(app: &StreamOxApp, ui: &mut egui::Ui, compact: bool) {
    let t = ui.input(|i| i.time) as f32;
    let pulse = 0.55 + 0.45 * (t * 4.0).sin().abs();
    let s = &app.stats;

    let (col, label) = match &app.state {
        StreamState::Live { test_mode: false } => (LIVE_RED, "LIVE"),
        StreamState::Live { test_mode: true } => (AMBER, "TEST"),
        StreamState::Reconnecting { .. } => (AMBER, "RECONNECTING"),
        StreamState::Starting => (AMBER, "STARTING"),
        StreamState::Stopping => (AMBER, "STOPPING"),
        StreamState::Error(_) => (LIVE_RED, "ERROR"),
        StreamState::Offline => (TEXT_DIM, "OFFLINE"),
    };
    let p = palette();
    let live = matches!(app.state, StreamState::Live { .. });
    let reconnecting = matches!(app.state, StreamState::Reconnecting { .. });
    let fill = if live || reconnecting { col.gamma_multiply(0.14) } else { p.bg_surface };
    let stroke = if live || reconnecting { col.gamma_multiply(0.45) } else { p.border };

    status_badge_frame(fill, stroke).show(ui, |ui| {
        ui.set_height(16.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            dot(ui, if live || reconnecting { col.gamma_multiply(pulse) } else { col });
            ui.label(bold(label, 11.0, if live || reconnecting { col } else { p.text_muted }));
            if let StreamState::Reconnecting { attempt, .. } = &app.state {
                ui.label(
                    RichText::new(format!("#{attempt}"))
                        .monospace()
                        .size(11.0)
                        .color(p.text_primary),
                );
            }
            if live {
                ui.label(
                    RichText::new(fmt_uptime(s.uptime_secs))
                        .monospace()
                        .size(11.0)
                        .color(p.text_primary),
                );
                if !compact {
                    ui.label(
                        RichText::new(format!("{:.0}k | {:.0}fps", s.bitrate_kbps, s.fps))
                            .size(11.0)
                            .color(p.text_muted),
                    );
                }
            }
        });
    });

    if !live && app.config.bandwidth_test {
        status_badge_frame(AMBER.gamma_multiply(0.12), AMBER.gamma_multiply(0.42)).show(ui, |ui| {
            ui.set_height(16.0);
            ui.label(bold("TEST", 10.5, AMBER))
                .on_hover_text("Bandwidth test mode enabled (?bandwidthtest=true)");
        });
    }
}

/// Clean flat underline tab switcher (Linear/Figma style — zero chunky pill bubbles).
fn underline_mode_tabs(app: &mut StreamOxApp, ui: &mut egui::Ui, bar_bottom_y: f32) {
    let p = palette();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for m in WorkspaceMode::all() {
            let active = app.config.workspace_mode == m;
            let text_col = if active { p.text_primary } else { p.text_muted };
            let txt = m.label();
            let desired_w = if p.is_pixel {
                22.0 + txt.len() as f32 * 8.0
            } else {
                18.0 + txt.len() as f32 * 7.2
            };
            let (rect, resp) = ui.allocate_exact_size(vec2(desired_w, 34.0), Sense::click());
            if resp.hovered() && !active {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 4.0)), p.ctrl_radius, p.bg_surface);
            }
            let draw_col = if active || resp.hovered() { p.text_primary } else { text_col };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, txt, bold_font(12.5), draw_col);
            if active {
                ui.painter().hline(
                    (rect.left() + 6.0)..=(rect.right() - 6.0),
                    bar_bottom_y - 1.5,
                    Stroke::new(2.0_f32, p.accent),
                );
            }
            if resp.clicked() && !active {
                app.set_workspace_mode(m);
            }
        }
    });
}

fn right_controls(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    // right-to-left: Chat toggle, Settings, Remote, HUD ▾, Start/Stop CTA
    let chat_active = app.config.chat_dock_visible && !app.config.chat_popout_open;
    if tool_button(ui, "Chat", chat_active)
        .on_hover_text("Toggle docked Twitch chat")
        .clicked()
    {
        app.toggle_chat_dock();
    }
    if tool_button(ui, "Settings", app.draft.is_some())
        .on_hover_text("Open Settings")
        .clicked()
    {
        app.open_settings();
    }
    let rem_active = app.remote_server.is_some() || app.remote_modal_open;
    if tool_button(ui, "Remote", rem_active)
        .on_hover_text("QR Mobile Remote & Chrome Bridge")
        .clicked()
    {
        app.remote_modal_open = !app.remote_modal_open;
    }

    let irl_active = app.irl_ingest.is_running() || app.irl_telemetry.connected || app.irl_modal_open;
    if tool_button(ui, "IRL", irl_active)
        .on_hover_text("Home-PC IRL Mode (1-Phone / Dual-Phone SRT + Disconnect Protection)")
        .clicked()
    {
        app.irl_modal_open = !app.irl_modal_open;
    }

    // Performance Sleep Mode (F12) switcher
    let sleep_lbl = if app.perf_sleep_active { "Wake" } else { "Sleep" };
    if tool_button(ui, sleep_lbl, app.perf_sleep_active)
        .on_hover_text("Performance Sleep Mode (F12): suspends main Studio UI & preview for max Game FPS")
        .clicked()
    {
        app.toggle_perf_sleep();
    }

    // Global 1-Click PANIC SHIELD button (Ctrl+Shift+Backspace)
    if cta_button(
        ui,
        if app.global_panic_active { "RESUME" } else { "PANIC" },
        LIVE_RED,
        Color32::WHITE,
        vec2(64.0, 26.0),
    )
    .on_hover_text("Global Panic Shield (Ctrl+Shift+Backspace): Black screen + Mute all + Hide IRL Map + Stop TTS/Sounds")
    .clicked()
    {
        if app.global_panic_active {
            app.resume_from_panic();
        } else {
            app.trigger_global_panic();
        }
    }

    if app.tts.is_speaking() {
        if cta_button(ui, "Skip TTS", AMBER, Color32::from_rgb(18, 12, 0), vec2(74.0, 26.0))
            .on_hover_text("Skip currently speaking TTS message")
            .clicked()
        {
            app.tts.skip_current();
        }
    }

    // Quick Theme Switcher dropdown (instant live switch between all 6 themes)
    let theme_pid = ui.make_persistent_id("top_bar_theme_popover");
    let theme_resp = icons::dropdown_button(ui, app.config.theme_preset.short_label(), 26.0, false, false)
        .on_hover_text("Switch App Theme instantly");
    if theme_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(theme_pid));
    }
    let ctx_clone = ui.ctx().clone();
    egui::popup_below_widget(
        ui,
        theme_pid,
        &theme_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(180.0);
            section_label(ui, "APP THEME");
            ui.add_space(4.0);
            for preset in AppThemePreset::all() {
                let active = app.config.theme_preset == preset;
                if ui.selectable_label(active, preset.label()).clicked() {
                    app.set_theme_preset(&ctx_clone, preset);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            ui.separator();
            section_label(ui, "LAYOUT PRESET");
            ui.add_space(4.0);
            for lp in LayoutPreset::all() {
                if ui.button(lp.label()).clicked() {
                    app.apply_layout_preset(lp);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            ui.separator();
            if ghost_button(ui, "Customize Theme & Layout...", false).clicked() {
                app.open_settings_tab(SettingsTab::Appearance);
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );

    // HUD quick-popover button with crisp vector down-chevron (no missing Unicode square!)
    let hud_label = if app.config.ghost_hud_enabled {
        if app.config.ghost_hud_locked { "HUD Locked" } else { "HUD Edit" }
    } else {
        "HUD"
    };
    let hud_popup_id = ui.make_persistent_id("top_bar_hud_popover");
    let hud_resp = icons::dropdown_button(ui, hud_label, 26.0, app.config.ghost_hud_enabled, true);
    if hud_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(hud_popup_id));
    }
    egui::popup_below_widget(
        ui,
        hud_popup_id,
        &hud_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(250.0);
            let mut dirty = false;
            ui.horizontal(|ui| {
                ui.label(bold("1-Monitor Ghost HUD", 12.5, TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(ui, &mut app.config.ghost_hud_enabled).changed() {
                        app.ghost_hud_applied_lock = None;
                        dirty = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let lock_lbl = if app.config.ghost_hud_locked {
                    "Unlock Position (F9)"
                } else {
                    "Lock Click-Through (F9)"
                };
                if tool_button(ui, lock_lbl, !app.config.ghost_hud_locked).clicked() {
                    app.config.ghost_hud_locked = !app.config.ghost_hud_locked;
                    app.ghost_hud_applied_lock = None;
                    dirty = true;
                }
            });
            ui.separator();
            ui.label(bold("QUICK SNAP", 10.0, TEXT_DIM));
            ui.horizontal_wrapped(|ui| {
                for c in GhostHudCorner::snap_presets() {
                    if tool_button(ui, c.label(), app.config.ghost_hud_corner == c).clicked() {
                        app.snap_ghost_hud_to_corner(c);
                        dirty = true;
                    }
                }
            });
            ui.separator();
            ui.label(bold("ELEMENTS", 10.0, TEXT_DIM));
            dirty |= ui.checkbox(&mut app.config.ghost_hud_show_status, "Live Status & Uptime").changed();
            dirty |= ui.checkbox(&mut app.config.ghost_hud_show_health, "Stream Health (FPS/kbps/ms)").changed();
            dirty |= ui.checkbox(&mut app.config.ghost_hud_show_viewers, "Viewer Count Badge").changed();
            dirty |= ui.checkbox(&mut app.config.ghost_hud_show_chat, "Mini Live Chat Feed").changed();
            dirty |= ui.checkbox(&mut app.config.ghost_hud_show_alerts, "Alert Toasts").changed();
            ui.add_space(4.0);
            dirty |= ui
                .add(egui::Slider::new(&mut app.config.ghost_hud_opacity, 0.0..=0.90).text("Opacity"))
                .changed();
            ui.separator();
            if ghost_button(ui, "More HUD Settings...", false).clicked() {
                app.open_settings_tab(SettingsTab::GhostHud);
                ui.memory_mut(|m| m.close_popup());
            }
            if dirty {
                app.save_config_quiet();
            }
        },
    );

    // Local Recording button right beside Start/Stop Stream
    let rec_on = app.recorder.is_recording();
    let rec_lbl = if rec_on {
        format!("Rec {}", fmt_uptime(app.recorder.elapsed_secs()))
    } else {
        "Rec".to_string()
    };
    if rec_on {
        if cta_button(ui, &rec_lbl, LIVE_RED, Color32::WHITE, vec2(84.0, 28.0))
            .on_hover_text("Stop local recording (auto-remuxes to .mp4 if enabled)")
            .clicked()
        {
            app.toggle_recording();
        }
    } else if tool_button(ui, "Rec", false)
        .on_hover_text("Start local recording to recordings/ (.mkv -> .mp4)")
        .clicked()
    {
        app.toggle_recording();
    }

    match app.state.clone() {
        StreamState::Offline | StreamState::Error(_) => {
            if cta_button(ui, "Start Stream", ACCENT, ACCENT_TEXT, vec2(104.0, 28.0)).clicked() {
                app.request_start_stream();
            }
        }
        StreamState::Starting | StreamState::Live { .. } | StreamState::Reconnecting { .. } => {
            if cta_button(ui, "Stop Stream", LIVE_RED, Color32::WHITE, vec2(104.0, 28.0)).clicked() {
                app.stop_stream();
            }
        }
        StreamState::Stopping => {
            ui.add_enabled(false, egui::Button::new("Stopping...").min_size(vec2(104.0, 28.0)));
        }
    }
}

/// Dedicated Classic Easy Mode (`AppThemePreset::Old`) top bar:
/// large readable fonts, plain-language labels, zero jargon, optional Advanced Tools menu.
fn show_classic_easy_top_bar(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();
    let brand = app.config.brand_identity();
    let ctx_clone = ctx.clone();

    egui::TopBottomPanel::top("top_bar_easy")
        .exact_height(56.0)
        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(16, 0)))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            ui.scope_builder(
                UiBuilder::new().max_rect(full).layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    logo::show_logo(ui, 24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(bold(brand.prefix, 19.0, p.text_primary));
                        ui.label(bold(brand.suffix, 19.0, p.accent_hover));
                    });
                    ui.add_space(6.0);
                    status_pill(app, ui, false);
                    ui.add_space(12.0);

                    // Clean plain-language navigation (Studio | Chat | Settings)
                    let studio_on = app.config.workspace_mode == WorkspaceMode::Studio;
                    if ui
                        .add(
                            egui::Button::new(bold("Studio", 15.0, if studio_on { p.accent_text } else { p.text_primary }))
                                .fill(if studio_on { p.accent } else { p.bg_surface })
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(78.0, 34.0)),
                        )
                        .clicked()
                    {
                        app.set_workspace_mode(WorkspaceMode::Studio);
                    }
                    let chat_on = app.config.workspace_mode == WorkspaceMode::ChatOnly;
                    if ui
                        .add(
                            egui::Button::new(bold("Chat", 15.0, if chat_on { p.accent_text } else { p.text_primary }))
                                .fill(if chat_on { p.accent } else { p.bg_surface })
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(68.0, 34.0)),
                        )
                        .clicked()
                    {
                        app.set_workspace_mode(WorkspaceMode::ChatOnly);
                    }
                    if ui
                        .add(
                            egui::Button::new(bold("Settings", 15.0, p.text_primary))
                                .fill(p.bg_surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(88.0, 34.0)),
                        )
                        .clicked()
                    {
                        app.open_settings();
                    }

                    ui.menu_button(bold("Advanced Tools", 14.0, p.text_muted), |ui| {
                        if ui.button("Open Creator Dashboard").clicked() {
                            app.set_workspace_mode(WorkspaceMode::Dashboard);
                            ui.close_menu();
                        }
                        if ui.button("Open Free Overlays Marketplace").clicked() {
                            app.set_workspace_mode(WorkspaceMode::Marketplace);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Record Video Locally").clicked() {
                            app.toggle_recording();
                            ui.close_menu();
                        }
                        if ui.button("Mobile Remote / Phone Control").clicked() {
                            app.remote_modal_open = true;
                            ui.close_menu();
                        }
                        if ui.button("IRL Phone Camera Setup").clicked() {
                            app.irl_modal_open = true;
                            ui.close_menu();
                        }
                        if ui.button("Soundboard").clicked() {
                            app.config.soundboard_open = !app.config.soundboard_open;
                            ui.close_menu();
                        }
                        if ui.button("1-Monitor Overlay HUD").clicked() {
                            app.config.ghost_hud_enabled = !app.config.ghost_hud_enabled;
                            app.save_config_quiet();
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button("Switch Theme Style", |ui| {
                            for preset in AppThemePreset::all() {
                                if ui.selectable_label(app.config.theme_preset == preset, preset.label()).clicked() {
                                    app.set_theme_preset(&ctx_clone, preset);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                },
            );

            ui.scope_builder(
                UiBuilder::new().max_rect(full).layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    match app.state.clone() {
                        StreamState::Offline | StreamState::Error(_) => {
                            if cta_button(ui, "Start Streaming", ACCENT, ACCENT_TEXT, vec2(158.0, 38.0)).clicked() {
                                app.request_start_stream();
                            }
                        }
                        StreamState::Starting | StreamState::Live { .. } | StreamState::Reconnecting { .. } => {
                            if cta_button(ui, "Stop Streaming", LIVE_RED, Color32::WHITE, vec2(158.0, 38.0)).clicked() {
                                app.stop_stream();
                            }
                        }
                        StreamState::Stopping => {
                            ui.add_enabled(false, egui::Button::new("Stopping...").min_size(vec2(158.0, 38.0)));
                        }
                    }
                    if cta_button(
                        ui,
                        if app.global_panic_active { "ALL CLEAR" } else { "PANIC" },
                        LIVE_RED,
                        Color32::WHITE,
                        vec2(92.0, 36.0),
                    )
                    .on_hover_text("Emergency Privacy Shield (Mute all + Black Screen + Hide Map)")
                    .clicked()
                    {
                        if app.global_panic_active {
                            app.resume_from_panic();
                        } else {
                            app.trigger_global_panic();
                        }
                    }
                    if app.recorder.is_recording() {
                        let lbl = format!("Stop Rec {}", fmt_uptime(app.recorder.elapsed_secs()));
                        if cta_button(ui, &lbl, LIVE_RED, Color32::WHITE, vec2(126.0, 34.0)).clicked() {
                            app.toggle_recording();
                        }
                    }
                },
            );

            let y = full.bottom() - 0.5;
            ui.painter().hline((full.left() - 16.0)..=(full.right() + 16.0), y, Stroke::new(p.border_w, p.border));
        });
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if app.config.theme_preset == AppThemePreset::Old {
        show_classic_easy_top_bar(app, ctx);
        return;
    }
    let p = palette();
    let brand = app.config.brand_identity();
    let classic = app.config.effective_studio_layout() == StudioLayoutKind::ClassicBottomDock;
    let width = ctx.screen_rect().width();
    let narrow = width < WIDE;
    let height = if narrow { 46.0 + 36.0 } else if classic { 42.0 } else { 46.0 };

    egui::TopBottomPanel::top("top_bar")
        .exact_height(height)
        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(14, 0)))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let row1_h = if classic && !narrow { 42.0 } else { 46.0 };
            let row1 = Rect::from_min_size(full.min, vec2(full.width(), row1_h));
            let line_y = if narrow { full.bottom() } else { row1.bottom() };

            // Left: Dynamic Logo + Wordmark (`StreamOx` / `KickOx` / `TwitchOx`) + Classic menu or Status pill
            ui.scope_builder(
                UiBuilder::new().max_rect(row1).layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    logo::show_logo(ui, 20.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(bold(brand.prefix, 16.5, p.text_primary));
                        ui.label(bold(brand.suffix, 16.5, p.accent_hover));
                    });
                    if classic && !narrow {
                        ui.add_space(6.0);
                        ui.menu_button(RichText::new("File").size(12.0).color(p.text_primary), |ui| {
                            if ui.button("Save Scenes").clicked() {
                                app.save_scenes();
                                ui.close_menu();
                            }
                            if ui.button("Export .soxpack...").clicked() {
                                app.export_soxpack_dialog();
                                ui.close_menu();
                            }
                            if ui.button("Import .soxpack...").clicked() {
                                app.prompt_import_soxpack_dialog();
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Open Config Folder").clicked() {
                                app.open_config_folder();
                                ui.close_menu();
                            }
                        });
                        ui.menu_button(RichText::new("Tools").size(12.0).color(p.text_primary), |ui| {
                            if ui.button("Toggle Ghost HUD").clicked() {
                                app.config.ghost_hud_enabled = !app.config.ghost_hud_enabled;
                                app.save_config_quiet();
                                ui.close_menu();
                            }
                            if ui.button("QR Mobile Remote").clicked() {
                                app.remote_modal_open = true;
                                ui.close_menu();
                            }
                            if ui.button("Soundboard / Blerps").clicked() {
                                app.config.soundboard_open = !app.config.soundboard_open;
                                ui.close_menu();
                            }
                        });
                    }
                    if !narrow {
                        ui.add_space(4.0);
                        status_pill(app, ui, width < 1300.0);
                    }
                },
            );

            // Right: Primary CTA + clean utility buttons
            ui.scope_builder(
                UiBuilder::new().max_rect(row1).layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    right_controls(app, ui);
                },
            );

            // Center: Flat underline workspace tab switcher (5 tabs incl. Marketplace)
            if !narrow {
                let c = Rect::from_center_size(row1.center(), vec2(if p.is_pixel { 460.0 } else { 420.0 }, 42.0));
                ui.scope_builder(
                    UiBuilder::new().max_rect(c).layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        underline_mode_tabs(app, ui, line_y);
                    },
                );
            }

            // Narrow window second row
            if narrow {
                let row2 = Rect::from_min_size(row1.left_bottom(), vec2(full.width(), 36.0));
                ui.scope_builder(
                    UiBuilder::new().max_rect(row2).layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        underline_mode_tabs(app, ui, line_y);
                        status_pill(app, ui, true);
                    },
                );
            }

            let y = full.bottom() - 0.5;
            ui.painter().hline((full.left() - 14.0)..=(full.right() + 14.0), y, Stroke::new(p.border_w, p.border));
            let _ = pos2(0.0, 0.0);
        });
}
