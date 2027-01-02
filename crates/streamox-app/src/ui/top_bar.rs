//! Ultra-Minimal 38px Pro Desktop Top Bar (zero overlap even at 800px width).
//! Left: 18px logo + wordmark + tiny inline status indicator + divider + Category selector.
//! Right: Broadcast controls ONLY (Rec, Go Live, Panic, Sleep, Chat toggle).
//! Classic Easy Mode (`AppThemePreset::Old`) preserves its own dedicated beginner-friendly top bar.

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::logo;
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind,
    UiBuilder,
};
use crate::i18n::tr;
use streamox_core::{AppThemePreset, StreamState, WorkspaceMode};

fn status_badge_frame(fill: Color32, stroke: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .corner_radius(PILL_RADIUS)
        .inner_margin(Margin::symmetric(9, 2))
}

/// Ultra-clean flat inline status readout for the 38px Top Bar (`● OFFLINE` or `● LIVE 01:12:04`).
fn inline_status_indicator(app: &StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let t = ui.input(|i| i.time) as f32;
    let pulse = 0.55 + 0.45 * (t * 4.0).sin().abs();
    let live = matches!(app.state, StreamState::Live { .. });
    let reconnecting = matches!(app.state, StreamState::Reconnecting { .. });

    let live_color = match p.preset {
        AppThemePreset::Twitch => Color32::from_rgb(0xEB, 0x04, 0x00),
        AppThemePreset::YouTube => Color32::from_rgb(0xFF, 0x00, 0x00),
        AppThemePreset::Kick => KICK_GREEN,
        _ => LIVE_RED,
    };
    let (col, label) = match &app.state {
        StreamState::Live { test_mode: false } => (live_color, "LIVE"),
        StreamState::Live { test_mode: true } => (AMBER, "TEST"),
        StreamState::Reconnecting { .. } => (AMBER, "RECONNECT"),
        StreamState::Starting => (AMBER, "STARTING"),
        StreamState::Stopping => (AMBER, "STOPPING"),
        StreamState::Error(_) => (LIVE_RED, "ERROR"),
        StreamState::Offline => (p.text_dim, "OFFLINE"),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let is_solid_live_pill = live
            && matches!(app.state, StreamState::Live { test_mode: false })
            && matches!(p.preset, AppThemePreset::Twitch | AppThemePreset::YouTube);
        if is_solid_live_pill {
            let cr = if p.preset == AppThemePreset::YouTube {
                PILL_RADIUS
            } else {
                egui::CornerRadius::same(3)
            };
            egui::Frame::new()
                .fill(live_color)
                .corner_radius(cr)
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(bold("LIVE", 10.0, Color32::WHITE));
                });
        } else {
            let (dr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
            let dot_col = if live || reconnecting { col.gamma_multiply(pulse) } else { col };
            ui.painter().circle_filled(dr.center(), 3.0, dot_col);
            ui.label(bold(label, 11.0, if live || reconnecting { col } else { p.text_dim }));
        }
        if live {
            ui.label(
                RichText::new(fmt_uptime(app.stats.uptime_secs))
                    .monospace()
                    .size(11.0)
                    .color(p.text_primary),
            );
        } else if let StreamState::Reconnecting { attempt, .. } = &app.state {
            ui.label(RichText::new(format!("#{attempt}")).monospace().size(11.0).color(AMBER));
        }
        if !live && app.config.bandwidth_test {
            egui::Frame::new()
                .fill(AMBER.gamma_multiply(0.14))
                .corner_radius(egui::CornerRadius::same(3))
                .inner_margin(Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.label(bold("TEST", 9.5, AMBER))
                        .on_hover_text("Bandwidth test mode enabled (?bandwidthtest=true)");
                });
        }
    });
}

/// Compact `Rec` button: flat ghost with red dot at rest; active red border + dot + elapsed timer when recording.
fn rec_button(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let rec_on = app.recorder.is_recording();
    let label = if rec_on {
        fmt_uptime(app.recorder.elapsed_secs())
    } else {
        tr(lang, "rec").to_string()
    };
    let font = bold_font(12.0);
    let galley = ui.painter().layout_no_wrap(label, font, Color32::WHITE);
    let pad_x = 8.0;
    let dot_space = 12.0;
    let w = pad_x + dot_space + galley.size().x + pad_x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());

    let (bg, border, fg) = if rec_on {
        (LIVE_RED.gamma_multiply(0.14), LIVE_RED, p.text_primary)
    } else if resp.hovered() {
        (p.bg_hover, Color32::TRANSPARENT, p.text_primary)
    } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, p.text_muted)
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(rect, p.ctrl_radius, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    let dot_c = pos2(rect.left() + pad_x + 4.0, rect.center().y);
    let t = ui.input(|i| i.time) as f32;
    let dot_col = if rec_on {
        LIVE_RED.gamma_multiply(0.6 + 0.4 * (t * 4.5).sin().abs())
    } else if resp.hovered() {
        LIVE_RED
    } else {
        LIVE_RED.gamma_multiply(0.78)
    };
    painter.circle_filled(dot_c, 3.5, dot_col);
    painter.galley(
        pos2(rect.left() + pad_x + dot_space, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );

    let tip = if rec_on {
        "Stop local recording"
    } else {
        "Start local recording to recordings/"
    };
    if resp.on_hover_text(tip).clicked() {
        app.toggle_recording();
    }
}

/// Compact Panic shield icon button: muted ghost with subtle red shield at rest; solid red ONLY when active.
fn panic_icon_button(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let active = app.global_panic_active;
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let painter = ui.painter();

    let (bg, fg) = if active {
        (LIVE_RED, Color32::WHITE)
    } else if resp.hovered() {
        (LIVE_RED.gamma_multiply(0.16), LIVE_RED)
    } else {
        (Color32::TRANSPARENT, LIVE_RED.gamma_multiply(0.72))
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, p.ctrl_radius, bg);
    }
    icons::paint_icon(painter, rect.shrink(4.0), Icon::PanicShield, fg);

    let tip = if active {
        "PANIC SHIELD ACTIVE — Click to resume stream (Ctrl+Shift+Backspace)"
    } else {
        "Panic Shield (Ctrl+Shift+Backspace): Black screen + Mute all + Hide IRL Map"
    };
    if resp.on_hover_text(tip).clicked() {
        if active {
            app.resume_from_panic();
        } else {
            app.trigger_global_panic();
        }
    }
}

/// Right-aligned Broadcast Controls ONLY (max 5 crisp compact items):
/// Visually left-to-right: `[Rec] [Go Live] [Panic] [Sleep] [Chat]`
fn right_broadcast_controls(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    // Layout is right-to-left, so emit in reverse visual order:
    // 5. Chat panel toggle (flat ghost icon, tiny dot when active)
    let chat_active = app.config.chat_dock_visible && !app.config.chat_popout_open;
    if icons::icon_button(
        ui,
        Icon::ChatBubble,
        26.0,
        chat_active,
        if chat_active { "Hide docked chat panel" } else { "Show docked chat panel" },
    )
    .clicked()
    {
        app.toggle_chat_dock();
    }

    // 4. Performance Mode (1-click disable live canvas preview) + Sleep Mode (F12)
    if ghost_toggle(ui, "Perf", app.config.performance_mode)
        .on_hover_text("Performance Mode — Disable live canvas preview while keeping Stream, Recording, Audio & Chat at full speed")
        .clicked()
    {
        app.toggle_performance_mode();
    }

    if icons::icon_button(
        ui,
        Icon::SleepMoon,
        26.0,
        app.perf_sleep_active,
        if app.perf_sleep_active {
            "Wake Studio from Performance Sleep (F12)"
        } else {
            "Performance Sleep Mode (F12) — Suspend UI & preview for max Game FPS"
        },
    )
    .clicked()
    {
        app.toggle_perf_sleep();
    }

    // 3. Panic Shield icon button
    panic_icon_button(app, ui);

    // 2b. Virtual Camera quick toggle (crisp 16x16 camera vector icon)
    if icons::icon_button(
        ui,
        Icon::VirtualCam,
        26.0,
        app.virtual_cam_active,
        if app.virtual_cam_active {
            "Stop Virtual Camera"
        } else {
            "Start Virtual Camera"
        },
    )
    .clicked()
    {
        app.toggle_virtual_camera();
    }

    toolbar_divider(ui, 16.0);

    // 2. Primary Go Live / End Stream CTA (ONLY solid accent-filled button in the top bar!)
    let lang = app.config.language;
    match app.state.clone() {
        StreamState::Offline | StreamState::Error(_) => {
            if cta_button(ui, tr(lang, "go_live"), ACCENT, ACCENT_TEXT, vec2(0.0, 26.0))
                .on_hover_text(tr(lang, "start_streaming"))
                .clicked()
            {
                app.request_start_stream();
            }
        }
        StreamState::Starting | StreamState::Live { .. } | StreamState::Reconnecting { .. } => {
            if cta_button(ui, tr(lang, "end_stream"), LIVE_RED, Color32::WHITE, vec2(0.0, 26.0))
                .on_hover_text(tr(lang, "stop_streaming"))
                .clicked()
            {
                app.stop_stream();
            }
            if ghost_button(ui, "Edit Info", false)
                .on_hover_text("Edit live Stream Title & Category without stopping stream")
                .clicked()
            {
                app.open_edit_stream_info();
            }
        }
        StreamState::Stopping => {
            ui.add_enabled(false, egui::Button::new(tr(lang, "stopping")).min_size(vec2(0.0, 26.0)));
        }
    }

    // 1. Compact Rec button
    rec_button(app, ui);

    // Conditional subtle Skip TTS button only while TTS is actively speaking
    if app.tts.is_speaking()
        && ghost_toggle(ui, "Skip TTS", true)
            .on_hover_text("Skip currently speaking TTS message")
            .clicked()
        {
            app.tts.skip_current();
        }
}

/// Exact OBS Studio 32 (Yami Dark) 24px Top Menu Bar (`AppThemePreset::Old`):
/// `Súbor | Upraviť | Zobraziť | Doky | Profil | Sada scén | Nástroje | Pomoc`
fn show_classic_easy_top_bar(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();
    let ctx_clone = ctx.clone();
    let lang = app.config.language;
    let divider = hairline_border(&p);

    egui::TopBottomPanel::top("top_bar_easy")
        .exact_height(24.0)
        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(6, 0)))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            ui.scope_builder(
                UiBuilder::new().max_rect(full).layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    // Flat borderless OBS 32 menu items: transparent at rest, #2B2E3B on hover, #2A52BE when open
                    ui.spacing_mut().item_spacing.x = 1.0;
                    ui.spacing_mut().button_padding = vec2(7.0, 2.0);
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    w.inactive.bg_fill = Color32::TRANSPARENT;
                    w.inactive.bg_stroke = Stroke::NONE;
                    w.inactive.corner_radius = egui::CornerRadius::same(3);
                    w.hovered.weak_bg_fill = YAMI_CTRL;
                    w.hovered.bg_fill = YAMI_CTRL;
                    w.hovered.bg_stroke = Stroke::NONE;
                    w.hovered.corner_radius = egui::CornerRadius::same(3);
                    w.active.weak_bg_fill = YAMI_COBALT;
                    w.active.bg_fill = YAMI_COBALT;
                    w.active.bg_stroke = Stroke::NONE;
                    w.active.corner_radius = egui::CornerRadius::same(3);
                    w.open.weak_bg_fill = YAMI_COBALT;
                    w.open.bg_fill = YAMI_COBALT;
                    w.open.bg_stroke = Stroke::NONE;
                    w.open.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
                    w.open.corner_radius = egui::CornerRadius::same(3);

                    // 1. Súbor / File
                    ui.menu_button(RichText::new(tr(lang, "menu_file")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(210.0);
                        if ui.button(tr(lang, "show_recordings")).clicked() {
                            let rec_dir = streamox_engine::recordings_output_dir();
                            let _ = std::fs::create_dir_all(&rec_dir);
                            #[cfg(target_os = "windows")]
                            {
                                let _ = std::process::Command::new("explorer").arg(&rec_dir).spawn();
                            }
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "remux_recordings")).clicked() {
                            let rec_dir = streamox_engine::recordings_output_dir();
                            let _ = std::fs::create_dir_all(&rec_dir);
                            if let Some(mkv) = rfd::FileDialog::new()
                                .set_directory(&rec_dir)
                                .add_filter("Matroska Video", &["mkv"])
                                .pick_file()
                            {
                                let mp4 = mkv.with_extension("mp4");
                                let bus = app.bus.clone();
                                app.rt.spawn(async move {
                                    let mut cmd = tokio::process::Command::new("ffmpeg");
                                    cmd.args([
                                        "-hide_banner", "-loglevel", "error", "-y",
                                        "-i", &mkv.to_string_lossy(),
                                        "-c", "copy", "-movflags", "+faststart",
                                        &mp4.to_string_lossy(),
                                    ]);
                                    #[cfg(windows)]
                                    cmd.creation_flags(0x0800_0000);
                                    match cmd.output().await {
                                        Ok(out) if out.status.success() => {
                                            bus.hud_notice(format!("Remuxed -> {}", mp4.file_name().unwrap_or_default().to_string_lossy()));
                                        }
                                        Ok(out) => {
                                            let err = String::from_utf8_lossy(&out.stderr);
                                            bus.hud_notice(format!("ERROR: Remux failed: {}", err.trim()));
                                        }
                                        Err(e) => {
                                            bus.hud_notice(format!("ERROR: Remux failed (FFmpeg missing?): {e}"));
                                        }
                                    }
                                });
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr(lang, "settings")).clicked() {
                            app.open_settings();
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "show_settings_folder")).clicked() {
                            let dir = app
                                .config_path
                                .parent()
                                .filter(|p| !p.as_os_str().is_empty())
                                .map(|p| p.to_path_buf())
                                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));
                            #[cfg(target_os = "windows")]
                            {
                                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                            }
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "show_profile_folder")).clicked() {
                            let dir = app
                                .config_path
                                .parent()
                                .filter(|p| !p.as_os_str().is_empty())
                                .map(|p| p.to_path_buf())
                                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));
                            #[cfg(target_os = "windows")]
                            {
                                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr(lang, "exit_app")).clicked() {
                            ctx_clone.send_viewport_cmd(egui::ViewportCommand::Close);
                            ui.close_menu();
                        }
                    });

                    // 2. Upraviť / Edit
                    ui.menu_button(RichText::new(tr(lang, "menu_edit")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(190.0);
                        if ui.button("Undo (Ctrl+Z)").clicked() {
                            app.undo_scene_edit();
                            ui.close_menu();
                        }
                        if ui.button("Redo (Ctrl+Y)").clicked() {
                            app.redo_scene_edit();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr(lang, "advanced_audio_properties")).clicked() {
                            app.advanced_audio_open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if let Some(sid) = app.editor.selected_widget_id.clone() {
                            if ui.button(tr(lang, "fit_to_screen")).clicked() {
                                app.push_scene_undo();
                                if let Some(s) = app.scenes.active_scene_mut() {
                                    s.fit_widget_to_screen(&sid);
                                    app.save_scenes_quiet();
                                }
                                ui.close_menu();
                            }
                            if ui.button(tr(lang, "reset_transform")).clicked() {
                                app.push_scene_undo();
                                if let Some(s) = app.scenes.active_scene_mut() {
                                    s.reset_widget_transform(&sid);
                                    app.save_scenes_quiet();
                                }
                                ui.close_menu();
                            }
                        }
                        ui.checkbox(&mut app.editor.edit_mode, tr(lang, "edit")).changed();
                        if ui.checkbox(&mut app.editor.snap_to_grid, tr(lang, "snap")).changed() {}
                    });

                    // 3. Zobraziť / View
                    ui.menu_button(RichText::new(tr(lang, "menu_view")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(204.0);
                        let mut perf_on = app.config.performance_mode;
                        if ui.checkbox(&mut perf_on, tr(lang, "performance_mode")).changed() {
                            app.toggle_performance_mode();
                        }
                        ui.separator();
                        if ui.selectable_label(app.config.workspace_mode == WorkspaceMode::Studio, tr(lang, "studio")).clicked() {
                            app.set_workspace_mode(WorkspaceMode::Studio);
                            ui.close_menu();
                        }
                        if ui.selectable_label(app.config.workspace_mode == WorkspaceMode::Dashboard, tr(lang, "dashboard")).clicked() {
                            app.set_workspace_mode(WorkspaceMode::Dashboard);
                            ui.close_menu();
                        }
                        if ui.selectable_label(app.config.workspace_mode == WorkspaceMode::Marketplace, tr(lang, "marketplace")).clicked() {
                            app.set_workspace_mode(WorkspaceMode::Marketplace);
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button(tr(lang, "theme"), |ui| {
                            for preset in AppThemePreset::all() {
                                if ui.selectable_label(app.config.theme_preset == preset, preset.label()).clicked() {
                                    app.set_theme_preset(&ctx_clone, preset);
                                    ui.close_menu();
                                }
                            }
                        });
                    });

                    // 4. Doky / Docks (Toggle every OBS dock + StreamOx Unified Chat)
                    ui.menu_button(RichText::new(tr(lang, "menu_docks")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(204.0);
                        ui.checkbox(&mut app.obs_classic.show_scenes, obs_title_case(tr(lang, "scenes")));
                        ui.checkbox(&mut app.obs_classic.show_sources, obs_title_case(tr(lang, "sources")));
                        ui.checkbox(&mut app.obs_classic.show_mixer, obs_title_case(tr(lang, "audio_mixer")));
                        ui.checkbox(&mut app.obs_classic.show_transitions, obs_title_case(tr(lang, "scene_transitions")));
                        ui.checkbox(&mut app.obs_classic.show_controls, obs_title_case(tr(lang, "controls")));
                        ui.separator();
                        let mut chat_on = app.config.chat_dock_visible && !app.config.chat_popout_open;
                        if ui.checkbox(&mut chat_on, tr(lang, "streamox_chat")).changed() {
                            app.toggle_chat_dock();
                        }
                    });

                    // 5. Profil / Profile
                    ui.menu_button(RichText::new(tr(lang, "menu_profile")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(180.0);
                        let names: Vec<String> = app.config.profiles.iter().map(|pr| pr.name.clone()).collect();
                        for name in names {
                            if ui.selectable_label(app.config.active_profile == name, &name).clicked() {
                                app.apply_profile(&name);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("+ Save New Profile").clicked() {
                            let n = format!("Profile {}", app.config.profiles.len() + 1);
                            app.save_current_as_profile(n);
                            ui.close_menu();
                        }
                    });

                    // 6. Sada scén / Scene Collection
                    ui.menu_button(RichText::new(tr(lang, "menu_scene_collection")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(200.0);
                        let cols = app.config.scene_collections.clone();
                        for cname in cols {
                            if ui.selectable_label(app.config.active_collection == cname, &cname).clicked() {
                                app.switch_scene_collection(&cname);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button(tr(lang, "import_obs")).clicked() {
                            app.import_obs_scenes_dialog();
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "import_soxpack")).clicked() {
                            app.prompt_import_soxpack_dialog();
                            ui.close_menu();
                        }
                    });

                    // 7. Nástroje / Tools
                    ui.menu_button(RichText::new(tr(lang, "menu_tools")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(210.0);
                        if ui.button(tr(lang, "system_self_test")).clicked() {
                            app.open_diagnostics();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr(lang, "irl_mode")).clicked() {
                            app.irl_modal_open = true;
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "mobile_remote")).clicked() {
                            app.remote_modal_open = true;
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "ghost_hud")).clicked() {
                            app.config.ghost_hud_enabled = !app.config.ghost_hud_enabled;
                            app.save_config_quiet();
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "soundboard")).clicked() {
                            app.config.soundboard_open = !app.config.soundboard_open;
                            app.save_config_quiet();
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "panic_shield")).clicked() {
                            if app.global_panic_active {
                                app.resume_from_panic();
                            } else {
                                app.trigger_global_panic();
                            }
                            ui.close_menu();
                        }
                    });

                    // 8. Pomoc / Help
                    ui.menu_button(RichText::new(tr(lang, "menu_help")).size(12.0).color(p.text_primary), |ui| {
                        ui.set_min_width(220.0);
                        ui.label(RichText::new(concat!("StreamOx v", env!("CARGO_PKG_VERSION"))).size(11.5).color(p.text_muted));
                        ui.separator();
                        if ui.button(tr(lang, "check_for_updates")).clicked() {
                            app.check_for_updates_interactive(true);
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "system_self_test")).clicked() {
                            app.open_diagnostics();
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "achievements_title")).clicked() {
                            app.achievements_ui.open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Logs").clicked() {
                            app.logs_open = !app.logs_open;
                            ui.close_menu();
                        }
                        if ui.button(tr(lang, "settings")).clicked() {
                            app.open_settings();
                            ui.close_menu();
                        }
                    });
                },
            );

            let y = full.bottom() - 0.5;
            ui.painter().hline((full.left() - 6.0)..=(full.right() + 6.0), y, Stroke::new(1.0_f32, divider));
        });
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if app.config.theme_preset == AppThemePreset::Old {
        show_classic_easy_top_bar(app, ctx);
        return;
    }
    let p = palette();
    let brand = app.config.brand_identity();
    let divider = hairline_border(&p);

    egui::TopBottomPanel::top("top_bar")
        .exact_height(38.0)
        .frame(egui::Frame::new().fill(bar_bg(&p)).inner_margin(Margin::symmetric(12, 0)))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let right_reserve = 374.0_f32.min(full.width() * 0.52);
            let left_rect = Rect::from_min_max(
                full.min,
                pos2((full.right() - right_reserve).max(full.left() + 80.0), full.bottom()),
            );

            // Left: 18px logo + wordmark + tiny inline status + divider + Category selector
            ui.scope_builder(
                UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    logo::show_logo(ui, 18.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let prefix_col = if p.preset == AppThemePreset::Kick {
                            KICK_GREEN
                        } else {
                            p.text_primary
                        };
                        let suffix_col = if p.preset == AppThemePreset::Kick {
                            Color32::WHITE
                        } else {
                            p.accent
                        };
                        ui.label(bold(brand.prefix, 14.5, prefix_col));
                        ui.label(bold(brand.suffix, 14.5, suffix_col));
                    });
                    status_badge_frame(AMBER.gamma_multiply(0.12), AMBER.gamma_multiply(0.42))
                        .show(ui, |ui| {
                            ui.set_height(15.0);
                            ui.label(bold("BETA", 9.0, AMBER))
                                .on_hover_text(concat!(
                                    "StreamOx v",
                                    env!("CARGO_PKG_VERSION"),
                                    " (Public Beta) — feedback welcome on GitHub!"
                                ));
                        });
                    ui.add_space(4.0);
                    inline_status_indicator(app, ui);

                    if left_rect.width() > 300.0 {
                        toolbar_divider(ui, 16.0);
                        let cur_cat = app.config.stream_category.clone();
                        if let Some(Some(cat)) = crate::ui::category_picker::show_category_picker_button(
                            app,
                            ui,
                            "top_bar_cat_picker",
                            &cur_cat,
                            false,
                            24.0,
                        ) {
                            app.set_live_category(cat, None);
                        }
                    }
                },
            );

            // Right: Broadcast Controls ONLY (Rec, Go Live, Panic, Sleep, Chat)
            ui.scope_builder(
                UiBuilder::new().max_rect(full).layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    right_broadcast_controls(app, ui);
                },
            );

            let y = full.bottom() - 0.5;
            ui.painter().hline((full.left() - 12.0)..=(full.right() + 12.0), y, Stroke::new(p.border_w, divider));
        });
}
