//! Pro Studio Mode: Left Sidebar (`248px` Scenes/Sources + Layers/Inspect tabs) +
//! unobstructed 16:9 Stage with ONE minimal floating bottom dock.

use crate::app::{SidebarTab, StreamOxApp};
use crate::icons::{self, Icon};
use crate::logo;
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind,
    TextWrapMode, UiBuilder,
};
use streamox_core::{
    tr, AlertKind, PetAction, SceneTransitionKind, SidebarPosition, StreamState, StudioLayoutKind,
    ToolbarPosition, WorkspaceMode,
};
use streamox_overlay::{
    parse_hex_color, render_clean_surface_with_state, render_overlay_canvas, CountdownMode,
    CounterMode, DrawTool, EntranceAnim, IdleAnim, LayerBlendMode, OverlayPetSpecies,
    OverlayPetStyle, OverlayTheme, PetAccessory, PrivacyMaskMode, PrivacyPreset,
    SceneSourceBinding, StatusBadgeMode, WebcamShape, WidgetKind,
};

fn fit_16_9(avail: Rect) -> Rect {
    let w = avail.width().min(avail.height() * 16.0 / 9.0).max(10.0);
    Rect::from_center_size(avail.center(), vec2(w, w * 9.0 / 16.0))
}

/// Renders the active Studio theme's distinct structural layout (`Modern`, `Classic 4-Col Bottom`,
/// `Pixel Arcade`, `Kick Player Bar`, `Twitch Stream Manager`) or Dashboard / Marketplace / Monitor / ChatOnly.
pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    let mode = app.config.workspace_mode;
    let layout_kind = app.config.effective_studio_layout();
    let p = palette();

    if mode == WorkspaceMode::Studio {
        match layout_kind {
            StudioLayoutKind::ClassicBottomDock => {
                // Classic Easy Mode: spacious 3-block bottom panel designed for effortless readability!
                egui::TopBottomPanel::bottom("classic_easy_3block_dock")
                    .exact_height(248.0)
                    .frame(egui::Frame::new().fill(p.bg_base).inner_margin(Margin::symmetric(14, 10)))
                    .show_separator_line(true)
                    .show(ctx, |ui| {
                        classic_easy_3block_dock(app, ui);
                    });
            }
            StudioLayoutKind::TwitchStreamManager => {
                // Collapsible 230px Scenes/Layers sidebar (Activity Rail already sits at far left!)
                if app.twitch_drawer_open && app.config.layout.sidebar_position != SidebarPosition::Hidden {
                    egui::SidePanel::left("twitch_scenes_drawer")
                        .exact_width(230.0)
                        .resizable(false)
                        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(12, 8)))
                        .show_separator_line(true)
                        .show(ctx, |ui| {
                            left_sidebar(app, ui);
                        });
                }
            }
            StudioLayoutKind::KickPlayerBar | StudioLayoutKind::YouTubeStudio => {
                // Slim 230px collapsible left panel for KickOx / YouTubeOx
                if app.config.layout.sidebar_position != SidebarPosition::Hidden {
                    egui::SidePanel::left("platform_left_sidebar")
                        .exact_width(230.0)
                        .resizable(false)
                        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(12, 8)))
                        .show_separator_line(true)
                        .show(ctx, |ui| {
                            left_sidebar(app, ui);
                        });
                }
            }
            StudioLayoutKind::Modern | StudioLayoutKind::PixelArcade => {
                let sb_pos = app.config.layout.sidebar_position;
                let sb_frame = egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(12, 8));
                let default_sb_w = if (app.config.layout.sidebar_width - 248.0).abs() < 1.0 {
                    230.0
                } else {
                    app.config.layout.sidebar_width.clamp(210.0, 360.0)
                };
                match sb_pos {
                    SidebarPosition::Left => {
                        let resp = egui::SidePanel::left("studio_sidebar_left")
                            .default_width(default_sb_w)
                            .min_width(210.0)
                            .max_width(360.0)
                            .frame(sb_frame)
                            .show(ctx, |ui| {
                                if p.is_pixel {
                                    paint_pixel_bevel(ui.painter(), ui.max_rect().expand(10.0));
                                }
                                left_sidebar(app, ui);
                            });
                        let w = resp.response.rect.width();
                        if (w - app.config.layout.sidebar_width).abs() > 4.0 && w >= 210.0 {
                            app.config.layout.sidebar_width = w;
                        }
                    }
                    SidebarPosition::Right => {
                        let resp = egui::SidePanel::right("studio_sidebar_right")
                            .default_width(default_sb_w)
                            .min_width(210.0)
                            .max_width(360.0)
                            .frame(sb_frame)
                            .show(ctx, |ui| {
                                if p.is_pixel {
                                    paint_pixel_bevel(ui.painter(), ui.max_rect().expand(10.0));
                                }
                                left_sidebar(app, ui);
                            });
                        let w = resp.response.rect.width();
                        if (w - app.config.layout.sidebar_width).abs() > 4.0 && w >= 210.0 {
                            app.config.layout.sidebar_width = w;
                        }
                    }
                    SidebarPosition::BottomStrip => {
                        let resp = egui::TopBottomPanel::bottom("studio_sidebar_bottom")
                            .resizable(true)
                            .default_height(app.config.layout.sidebar_height.clamp(140.0, 300.0))
                            .min_height(140.0)
                            .max_height(300.0)
                            .frame(sb_frame)
                            .show(ctx, |ui| {
                                let half = ((ui.available_width() - 16.0) * 0.5).max(200.0);
                                ui.horizontal_top(|ui| {
                                    ui.allocate_ui(vec2(half, ui.available_height()), |ui| {
                                        sidebar_scenes_section(app, ui);
                                    });
                                    ui.separator();
                                    ui.allocate_ui(vec2(half, ui.available_height()), |ui| {
                                        egui::ScrollArea::vertical().id_salt("sb_bot_layers").show(ui, |ui| {
                                            sidebar_layers_tab(app, ui);
                                        });
                                    });
                                });
                            });
                        let h = resp.response.rect.height();
                        if (h - app.config.layout.sidebar_height).abs() > 4.0 && h >= 140.0 {
                            app.config.layout.sidebar_height = h;
                        }
                    }
                    SidebarPosition::Hidden => {}
                }
            }
        }
    }

    let edge_to_edge_studio = mode == WorkspaceMode::Studio
        && matches!(layout_kind, StudioLayoutKind::Modern | StudioLayoutKind::PixelArcade);
    let margin = match mode {
        WorkspaceMode::ChatOnly => Margin::symmetric(12, 10),
        WorkspaceMode::Dashboard | WorkspaceMode::Marketplace => Margin::same(14),
        WorkspaceMode::Monitor => Margin::same(14),
        WorkspaceMode::Studio if edge_to_edge_studio => Margin::ZERO,
        WorkspaceMode::Studio => Margin::same(12),
    };
    let fill = if mode == WorkspaceMode::ChatOnly { p.bg_elevated } else { p.bg_base };

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(fill).inner_margin(margin))
        .show(ctx, |ui| match mode {
            WorkspaceMode::ChatOnly => chat_only(app, ui),
            WorkspaceMode::Dashboard => crate::ui::dashboard::show(app, ui),
            WorkspaceMode::Marketplace => crate::ui::marketplace::show(app, ui),
            WorkspaceMode::Monitor => {
                ui.horizontal(|ui| {
                    let active_name = app
                        .scenes
                        .active_scene()
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| "No Scene".to_string());
                    ui.label(bold(&active_name, 12.5, p.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let lbl = if app.config.preview_enabled { "Preview" } else { "Preview OFF" };
                        if ghost_toggle(ui, lbl, app.config.preview_enabled).clicked() {
                            app.toggle_preview();
                        }
                    });
                });
                ui.add_space(6.0);
                stage(app, ui);
            }
            WorkspaceMode::Studio => {
                // Edge-to-edge integrated 34px Stage Control Strip (Top when user chose Top)
                if edge_to_edge_studio && app.config.layout.toolbar_position == ToolbarPosition::Top {
                    egui::TopBottomPanel::top("stage_dock_top")
                        .exact_height(34.0)
                        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(10, 0)))
                        .show_separator_line(false)
                        .show_inside(ui, |ui| {
                            stage_dock_bar(app, ui, false);
                        });
                }

                // Optional compact Live Draw / Telestrator toolbar above the 16:9 stage
                if app.draw_editor.enabled && !app.scenes.is_empty() {
                    egui::TopBottomPanel::top("stage_draw_toolbar")
                        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(10, 6)))
                        .show_separator_line(true)
                        .show_inside(ui, |ui| {
                            draw_toolbar(app, ui);
                        });
                }

                // Optional collapsible Soundboard / Blerps drawer
                if app.config.soundboard_open {
                    egui::TopBottomPanel::bottom("studio_soundboard")
                        .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 8)))
                        .show_separator_line(true)
                        .show_inside(ui, |ui| {
                            crate::ui::soundboard::show_card(app, ui);
                        });
                }

                // Optional collapsible Audio Mixer drawer (Classic layout already shows Audio Mixer inline!)
                if app.config.audio_mixer_open && layout_kind != StudioLayoutKind::ClassicBottomDock {
                    egui::TopBottomPanel::bottom("studio_audio_mixer")
                        .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 8)))
                        .show_separator_line(true)
                        .show_inside(ui, |ui| {
                            crate::ui::audio_mixer::show_card(app, ui);
                        });
                }

                // Theme-specific Studio bottom strip under the 16:9 stage!
                match layout_kind {
                    StudioLayoutKind::KickPlayerBar => {
                        egui::TopBottomPanel::bottom("kick_player_info_strip")
                            .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 }))
                            .show_separator_line(false)
                            .show_inside(ui, |ui| {
                                kick_player_info_strip(app, ui);
                            });
                    }
                    StudioLayoutKind::YouTubeStudio => {
                        egui::TopBottomPanel::bottom("youtube_studio_status_strip")
                            .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 }))
                            .show_separator_line(false)
                            .show_inside(ui, |ui| {
                                youtube_studio_status_strip(app, ui);
                            });
                    }
                    StudioLayoutKind::TwitchStreamManager => {
                        egui::TopBottomPanel::bottom("twitch_quick_actions_strip")
                            .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 }))
                            .show_separator_line(false)
                            .show_inside(ui, |ui| {
                                twitch_quick_actions_strip(app, ui);
                            });
                    }
                    StudioLayoutKind::ClassicBottomDock => {
                        // Classic Easy Mode already has all controls in its 3-block bottom dock.
                    }
                    StudioLayoutKind::Modern | StudioLayoutKind::PixelArcade => {
                        if app.config.layout.toolbar_position == ToolbarPosition::Bottom {
                            egui::TopBottomPanel::bottom("stage_dock_bottom")
                                .exact_height(34.0)
                                .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(10, 0)))
                                .show_separator_line(false)
                                .show_inside(ui, |ui| {
                                    stage_dock_bar(app, ui, true);
                                });
                        }
                    }
                }

                // OBS-grade Context Source Action Bar + Stage Zoom & Fit Controls right under the stage
                if !app.scenes.is_empty() && layout_kind != StudioLayoutKind::ClassicBottomDock {
                    egui::TopBottomPanel::bottom("stage_context_zoom_bar")
                        .exact_height(28.0)
                        .frame(egui::Frame::new().fill(p.bg_base).inner_margin(Margin::symmetric(10, 0)))
                        .show_separator_line(false)
                        .show_inside(ui, |ui| {
                            stage_context_and_zoom_bar(app, ui);
                        });
                }

                // Centered 16:9 Stage (or Dual Studio Mode Preview | Transition | Program Live!)
                let pad = if edge_to_edge_studio { 12.0 } else { 4.0 };
                let avail = ui.available_rect_before_wrap().shrink(pad);
                ui.scope_builder(UiBuilder::new().max_rect(avail), |ui| {
                    stage(app, ui);
                });
            }
        });
}

// ============================================================================
// DISTINCT STUDIO LAYOUT #2: Classic Easy 3-Block Bottom Panel (`Old` Theme)
// Beginner- & older-user-friendly: large typography, high contrast, plain words.
// ============================================================================

fn classic_easy_3block_dock(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let avail = ui.available_width();
    let h = ui.available_height();
    let gap = 12.0;
    let col_w = ((avail - gap * 2.0) / 3.0).max(200.0);

    let lang = app.config.language;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Block 1: 1. Choose Scene (+ Stream Category)
        classic_box(ui, tr(lang, "choose_scene"), col_w, h, |ui| {
            let active_id = app.scenes.active_scene_id.clone();
            let list: Vec<(String, String, String)> = app
                .scenes
                .scenes
                .iter()
                .map(|s| (s.id.clone(), s.name.clone(), s.stream_category.clone().unwrap_or_default()))
                .collect();
            let mut switch_to = None;
            let mut create_new = false;

            egui::ScrollArea::vertical()
                .id_salt("easy_scenes")
                .max_height((h - 120.0).max(66.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    let bw = (ui.available_width() - 4.0).max(120.0);
                    for (id, name, cat) in &list {
                        let sel = *id == active_id;
                        let lbl = if cat.is_empty() {
                            name.clone()
                        } else {
                            format!("{name}  ({cat})")
                        };
                        let btn = egui::Button::new(bold(
                            &lbl,
                            14.5,
                            if sel { p.accent_text } else { p.text_primary },
                        ))
                        .fill(if sel { p.accent } else { p.bg_surface })
                        .stroke(Stroke::new(1.0_f32, if sel { p.accent_hover } else { p.border }))
                        .corner_radius(p.ctrl_radius)
                        .min_size(vec2(bw, 32.0));
                        if ui.add(btn).clicked() && !sel {
                            switch_to = Some(id.clone());
                        }
                    }
                    if list.is_empty() {
                        ui.label(RichText::new("No scenes yet. Click + Add Scene below.").size(13.5).color(p.text_muted));
                    }
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(bold("+ Add Scene", 14.0, p.text_primary))
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0_f32, p.border_hover))
                            .min_size(vec2(114.0, 30.0)),
                    )
                    .clicked()
                {
                    create_new = true;
                }
                let cur_cat = app.config.stream_category.clone();
                if let Some(Some(cat)) = crate::ui::category_picker::show_category_picker_button(
                    app,
                    ui,
                    "easy_cat_pick_v2",
                    &cur_cat,
                    false,
                    30.0,
                ) {
                    app.set_live_category(cat, None);
                }
            });

            if let Some(id) = switch_to {
                app.switch_scene(&id);
            }
            if create_new {
                let n = format!("Scene {}", app.scenes.scenes.len() + 1);
                app.scenes.add_scene(n);
                app.save_scenes_quiet();
            }
        });

        // Block 2: 2. Sound & Mic (Two huge, crystal-clear sliders — zero VOD jargon)
        classic_box(ui, tr(lang, "sound_mic"), col_w, h, |ui| {
            let mut dirty = false;
            ui.spacing_mut().item_spacing.y = 8.0;

            // Row 1: My Microphone
            let mic_gain = app
                .config
                .audio_channels
                .iter_mut()
                .find(|c| c.id == "mic");
            ui.horizontal(|ui| {
                ui.label(bold("My Microphone", 14.5, p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let muted = app.config.mic_muted;
                    let (lbl, bg, fg) = if muted {
                        ("MUTED", LIVE_RED, Color32::WHITE)
                    } else {
                        ("MIC ON", EMERALD, Color32::from_rgb(5, 20, 12))
                    };
                    if cta_button(ui, lbl, bg, fg, vec2(86.0, 28.0)).clicked() {
                        app.config.mic_muted = !muted;
                        dirty = true;
                    }
                });
            });
            if let Some(mic) = mic_gain {
                mic.muted = app.config.mic_muted;
                dirty |= ui.add(egui::Slider::new(&mut mic.gain_pct, 0.0..=150.0).suffix("%")).changed();
            }

            ui.add_space(6.0);

            // Row 2: Computer / Game Sound
            if let Some(desk) = app.config.audio_channels.iter_mut().find(|c| c.id != "mic") {
                ui.horizontal(|ui| {
                    ui.label(bold("Computer / Game Sound", 14.5, p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (lbl, bg, fg) = if desk.muted {
                            ("MUTED", LIVE_RED, Color32::WHITE)
                        } else {
                            ("SOUND ON", p.bg_surface, p.text_primary)
                        };
                        if cta_button(ui, lbl, bg, fg, vec2(86.0, 28.0)).clicked() {
                            desk.muted = !desk.muted;
                            dirty = true;
                        }
                    });
                });
                dirty |= ui.add(egui::Slider::new(&mut desk.gain_pct, 0.0..=150.0).suffix("%")).changed();
            }

            if dirty {
                app.save_config_quiet();
            }
        });

        // Block 3: 3. Quick Controls (4 big comfortable plain-language buttons)
        classic_box(ui, tr(lang, "quick_controls"), col_w, h, |ui| {
            let bw = ui.available_width();
            ui.spacing_mut().item_spacing.y = 8.0;

            let edit_lbl = if app.editor.edit_mode { "Edit Screen: ON" } else { "Edit Screen" };
            if ui
                .add(
                    egui::Button::new(bold(edit_lbl, 14.5, if app.editor.edit_mode { p.accent_text } else { p.text_primary }))
                        .fill(if app.editor.edit_mode { p.accent } else { p.bg_surface })
                        .stroke(Stroke::new(1.0_f32, p.border_hover))
                        .min_size(vec2(bw, 34.0)),
                )
                .clicked()
            {
                app.editor.edit_mode = !app.editor.edit_mode;
            }

            let draw_lbl = if app.draw_editor.enabled { "Drawing: ON" } else { "Draw on Screen" };
            if ui
                .add(
                    egui::Button::new(bold(draw_lbl, 14.5, if app.draw_editor.enabled { p.accent_text } else { p.text_primary }))
                        .fill(if app.draw_editor.enabled { p.accent } else { p.bg_surface })
                        .stroke(Stroke::new(1.0_f32, p.border_hover))
                        .min_size(vec2(bw, 34.0)),
                )
                .clicked()
            {
                app.toggle_draw_mode();
            }

            let chat_lbl = if app.config.chat_dock_visible && !app.config.chat_popout_open {
                "Hide Chat Panel"
            } else {
                "Show Chat Panel"
            };
            if ui
                .add(
                    egui::Button::new(bold(chat_lbl, 14.5, p.text_primary))
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0_f32, p.border_hover))
                        .min_size(vec2(bw, 34.0)),
                )
                .clicked()
            {
                app.toggle_chat_dock();
            }

            if ui
                .add(
                    egui::Button::new(bold("Open Settings", 14.5, p.text_primary))
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0_f32, p.border_hover))
                        .min_size(vec2(bw, 34.0)),
                )
                .clicked()
            {
                app.open_settings();
            }
        });
    });
}

// ============================================================================
// DISTINCT STUDIO LAYOUT #4: Kick Player Info Strip (`KickOx`)
// ============================================================================

fn kick_player_info_strip(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            logo::show_logo(ui, 28.0);
            let live = matches!(app.state, StreamState::Live { .. });
            egui::Frame::new()
                .fill(if live { KICK_GREEN } else { p.bg_surface })
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(bold(
                        if live { "LIVE" } else { "OFFLINE" },
                        11.0,
                        if live { Color32::from_rgb(7, 18, 4) } else { p.text_muted },
                    ));
                });

            let title_w = (ui.available_width() * 0.28).clamp(130.0, 260.0);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut app.config.stream_title)
                        .hint_text("Kick stream title...")
                        .desired_width(title_w),
                )
                .lost_focus()
            {
                app.save_config_quiet();
            }
            if ui
                .add(
                    egui::TextEdit::singleline(&mut app.config.stream_category)
                        .hint_text("Category...")
                        .desired_width(130.0),
                )
                .lost_focus()
            {
                app.save_config_quiet();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if tool_button(ui, "Soundboard", app.config.soundboard_open).clicked() {
                    app.config.soundboard_open = !app.config.soundboard_open;
                    app.save_config_quiet();
                }
                if tool_button(ui, "Mixer", app.config.audio_mixer_open).clicked() {
                    app.config.audio_mixer_open = !app.config.audio_mixer_open;
                    app.save_config_quiet();
                }
                if tool_button(ui, "Privacy", app.config.privacy_masks_enabled).clicked() {
                    app.toggle_privacy_masks();
                }
                if icons::icon_label_button(ui, Icon::Pen, "Draw", 26.0, app.draw_editor.enabled).clicked() {
                    app.toggle_draw_mode();
                }
                if tool_button(ui, if app.editor.edit_mode { "Edit" } else { "Locked" }, app.editor.edit_mode).clicked() {
                    app.editor.edit_mode = !app.editor.edit_mode;
                }
            });
        });
    });
}

// ============================================================================
// DISTINCT STUDIO LAYOUT #6: YouTube Live Studio Status Strip (`YouTubeOx`)
// ============================================================================

fn youtube_studio_status_strip(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            let live = matches!(app.state, StreamState::Live { .. });
            egui::Frame::new()
                .fill(if live { YOUTUBE_RED } else { p.bg_surface })
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(bold(
                        if live { "YOUTUBE LIVE" } else { "STUDIO READY" },
                        11.0,
                        if live { Color32::WHITE } else { p.text_muted },
                    ));
                });

            let title_w = (ui.available_width() * 0.25).clamp(130.0, 240.0);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut app.config.stream_title)
                        .hint_text("YouTube broadcast title...")
                        .desired_width(title_w),
                )
                .lost_focus()
            {
                app.save_config_quiet();
            }
            status_chip(
                ui,
                if live { EMERALD } else { p.text_dim },
                &format!("{} · {:.0}k", app.config.resolution.label(), app.stats.bitrate_kbps),
                p.text_primary,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if tool_button(ui, "Soundboard", app.config.soundboard_open).clicked() {
                    app.config.soundboard_open = !app.config.soundboard_open;
                    app.save_config_quiet();
                }
                if tool_button(ui, "Mixer", app.config.audio_mixer_open).clicked() {
                    app.config.audio_mixer_open = !app.config.audio_mixer_open;
                    app.save_config_quiet();
                }
                if tool_button(ui, "Privacy", app.config.privacy_masks_enabled).clicked() {
                    app.toggle_privacy_masks();
                }
                if icons::icon_label_button(ui, Icon::Pen, "Draw", 26.0, app.draw_editor.enabled).clicked() {
                    app.toggle_draw_mode();
                }
                if tool_button(ui, if app.editor.edit_mode { "Edit" } else { "Locked" }, app.editor.edit_mode).clicked() {
                    app.editor.edit_mode = !app.editor.edit_mode;
                }
            });
        });
    });
}

// ============================================================================
// DISTINCT STUDIO LAYOUT #5: Twitch Quick Actions Strip (`TwitchOx`)
// ============================================================================

fn twitch_quick_actions_strip(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    card_frame().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.label(bold("QUICK ACTIONS", 10.5, p.accent_hover));
            if tool_button(ui, "Edit Info", false).clicked() {
                app.set_workspace_mode(WorkspaceMode::Dashboard);
            }
            if tool_button(ui, "Slow Mode", app.slow_mode).clicked() {
                app.slow_mode = !app.slow_mode;
                let (cmd, desc) = if app.slow_mode { ("/slow 15", "Slow Mode ON") } else { ("/slowoff", "Slow Mode OFF") };
                app.send_chat_command(cmd, desc);
            }
            if tool_button(ui, "Emote-Only", app.emote_only).clicked() {
                app.emote_only = !app.emote_only;
                let (cmd, desc) = if app.emote_only { ("/emoteonly", "Emote-Only ON") } else { ("/emoteonlyoff", "Emote-Only OFF") };
                app.send_chat_command(cmd, desc);
            }
            if tool_button(ui, "Marker", false).clicked() {
                app.add_stream_marker();
            }
            if tool_button(ui, "Draw (F10)", app.draw_editor.enabled).clicked() {
                app.toggle_draw_mode();
            }
            if tool_button(ui, "Save Clip", false).clicked() {
                app.save_clip("Manual", "Twitch Quick Action".into());
            }
            if tool_button(ui, "BRB", app.brb_active).clicked() {
                app.brb_active = !app.brb_active;
            }
            if tool_button(ui, "Mixer", app.config.audio_mixer_open).clicked() {
                app.config.audio_mixer_open = !app.config.audio_mixer_open;
                app.save_config_quiet();
            }
            if tool_button(ui, if app.editor.edit_mode { "Edit" } else { "Locked" }, app.editor.edit_mode).clicked() {
                app.editor.edit_mode = !app.editor.edit_mode;
            }
        });
    });
}

// ============================================================================
// Pro Left Sidebar (230px): Disciplined 4px vertical rhythm, full-width 1px dividers
// ============================================================================

fn sidebar_divider(ui: &mut egui::Ui) {
    let p = palette();
    ui.add_space(6.0);
    let div_y = ui.cursor().top();
    let xr = ui.max_rect().x_range();
    ui.painter().hline((xr.min - 12.0)..=(xr.max + 12.0), div_y, Stroke::new(p.border_w, p.border));
    ui.add_space(8.0);
}

fn left_sidebar(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    // ---- TOP SECTION: SCENES & SOURCE ----
    sidebar_scenes_section(app, ui);

    sidebar_divider(ui);

    // ---- BOTTOM SECTION: LAYERS | INSPECT TABS ----
    let p = palette();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let tab_w = ((ui.available_width() - 4.0) * 0.5).max(76.0);
        for (tab, label) in [(SidebarTab::Layers, "Layers"), (SidebarTab::Inspect, "Inspect")] {
            let active = app.sidebar_tab == tab;
            let (rect, resp) = ui.allocate_exact_size(vec2(tab_w, 24.0), Sense::click());
            if resp.hovered() && !active {
                ui.painter().rect_filled(rect, p.ctrl_radius, p.bg_hover);
            }
            if active {
                ui.painter().hline(
                    (rect.left() + 6.0)..=(rect.right() - 6.0),
                    rect.bottom() - 1.0,
                    Stroke::new(2.0_f32, p.accent),
                );
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                bold_font(12.0),
                if active || resp.hovered() { p.text_primary } else { p.text_muted },
            );
            if resp.clicked() {
                app.sidebar_tab = tab;
            }
        }
    });

    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("sidebar_bottom_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| match app.sidebar_tab {
            SidebarTab::Layers => sidebar_layers_tab(app, ui),
            SidebarTab::Inspect => sidebar_inspect_tab(app, ui),
        });
}

fn sidebar_scenes_section(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let active_id = app.scenes.active_scene_id.clone();
    let has_active = app.scenes.active_scene().is_some();
    let list: Vec<(String, String, Option<String>, String)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), s.hotkey.clone(), s.stream_category.clone().unwrap_or_default()))
        .collect();

    let mut switch_to: Option<String> = None;
    let mut create_new = false;
    let mut dup_id: Option<String> = None;
    let mut ren_id: Option<String> = None;
    let mut del_id: Option<String> = None;
    let mut commit_rename = false;
    let mut cancel_rename = false;
    let mut set_hotkey_for: Option<(String, Option<String>)> = None;

    // Clean Scenes header with ONLY `+` (right-click label to move sidebar dock)
    let mut new_sidebar_pos: Option<SidebarPosition> = None;
    ui.horizontal(|ui| {
        let hdr = ui.add(egui::Label::new(bold("SCENES", 10.5, palette().text_muted)).sense(Sense::click()));
        hdr.context_menu(|ui| {
            ui.label(bold("SIDEBAR DOCK", 10.0, palette().text_dim));
            for sp in SidebarPosition::all() {
                if ui.selectable_label(app.config.layout.sidebar_position == sp, sp.label()).clicked() {
                    new_sidebar_pos = Some(sp);
                    ui.close_menu();
                }
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icons::icon_button(ui, Icon::Plus, 22.0, false, "New blank scene").clicked() {
                create_new = true;
            }
        });
    });
    if let Some(sp) = new_sidebar_pos {
        app.set_sidebar_position(sp);
    }
    ui.add_space(4.0);

    let list_h = if has_active { 132.0 } else { 88.0 };
    egui::ScrollArea::vertical()
        .id_salt("scenes_list_scroll")
        .max_height(list_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let pal = palette();
            if list.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("No scenes").size(12.0).color(pal.text_dim));
            }
            for (id, name, hk, cat) in &list {
                let is_active = *id == active_id;
                let is_renaming = app.renaming_scene_id.as_deref() == Some(id.as_str());

                if is_renaming {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut app.rename_buf).desired_width((ui.available_width() - 38.0).max(90.0)),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            commit_rename = true;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel_rename = true;
                        }
                        if ghost_toggle(ui, "OK", true).clicked() {
                            commit_rename = true;
                        }
                    });
                    continue;
                }

                let row_w = ui.available_width();
                let row_h = if cat.is_empty() { 26.0 } else { 34.0 };
                let (rect, row_resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
                let hovered = ui.rect_contains_pointer(rect);
                let bg = if is_active {
                    active_neutral_bg(&pal)
                } else if hovered {
                    pal.bg_row_hover
                } else {
                    Color32::TRANSPARENT
                };
                {
                    let p = ui.painter();
                    if bg != Color32::TRANSPARENT {
                        p.rect_filled(rect, pal.ctrl_radius, bg);
                    }
                    if is_active {
                        let bar = Rect::from_min_size(
                            pos2(rect.left(), rect.top() + 5.0),
                            vec2(2.0, rect.height() - 10.0),
                        );
                        p.rect_filled(bar, egui::CornerRadius::ZERO, pal.accent);
                    }
                }

                // Inline hover actions on right (Duplicate, Rename, Delete) — zero clutter when idle!
                let right_pad = if hovered { 64.0 } else if hk.is_some() { 34.0 } else { 8.0 };
                let text_rect = Rect::from_min_max(
                    pos2(rect.left() + 9.0, rect.top()),
                    pos2((rect.right() - right_pad).max(rect.left() + 24.0), rect.bottom()),
                );
                {
                    let p = ui.painter().with_clip_rect(text_rect);
                    if cat.is_empty() {
                        p.text(
                            pos2(text_rect.left(), text_rect.center().y),
                            Align2::LEFT_CENTER,
                            name,
                            bold_font(12.0),
                            if is_active || hovered { pal.text_primary } else { pal.text_muted },
                        );
                    } else {
                        p.text(
                            pos2(text_rect.left(), text_rect.top() + 10.5),
                            Align2::LEFT_CENTER,
                            name,
                            bold_font(12.0),
                            if is_active || hovered { pal.text_primary } else { pal.text_muted },
                        );
                        p.text(
                            pos2(text_rect.left(), text_rect.bottom() - 8.0),
                            Align2::LEFT_CENTER,
                            cat,
                            egui::FontId::proportional(10.0),
                            pal.text_dim,
                        );
                    }
                }

                let mut icon_clicked = false;
                if hovered {
                    let act_rect = Rect::from_min_max(
                        pos2((rect.right() - 62.0).max(rect.left()), rect.top()),
                        pos2(rect.right() - 2.0, rect.bottom()),
                    );
                    ui.scope_builder(
                        UiBuilder::new().max_rect(act_rect).layout(Layout::right_to_left(Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 1.0;
                            if icons::icon_button_tinted(ui, Icon::Trash, 19.0, pal.text_dim, LIVE_RED, "Delete scene").clicked() {
                                del_id = Some(id.clone());
                                icon_clicked = true;
                            }
                            if icons::icon_button(ui, Icon::Pen, 19.0, false, "Rename scene").clicked() {
                                ren_id = Some(id.clone());
                                icon_clicked = true;
                            }
                            if icons::icon_button(ui, Icon::Duplicate, 19.0, false, "Duplicate scene").clicked() {
                                dup_id = Some(id.clone());
                                icon_clicked = true;
                            }
                        },
                    );
                } else if let Some(k) = hk {
                    ui.painter().text(
                        pos2(rect.right() - 8.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        k,
                        egui::FontId::monospace(10.0),
                        pal.text_dim,
                    );
                }

                if row_resp.clicked() && !icon_clicked && !is_active {
                    switch_to = Some(id.clone());
                }
                row_resp.context_menu(|ui| {
                    ui.menu_button("Assign Hotkey", |ui| {
                        if ui.selectable_label(hk.is_none(), "None").clicked() {
                            set_hotkey_for = Some((id.clone(), None));
                            ui.close_menu();
                        }
                        for k in ["F1", "F2", "F3", "F4", "F5", "F6"] {
                            if ui.selectable_label(hk.as_deref() == Some(k), k).clicked() {
                                set_hotkey_for = Some((id.clone(), Some(k.to_string())));
                                ui.close_menu();
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Duplicate Scene").clicked() {
                        dup_id = Some(id.clone());
                        ui.close_menu();
                    }
                    if ui.button("Rename Scene").clicked() {
                        ren_id = Some(id.clone());
                        ui.close_menu();
                    }
                    if ui.button("Delete Scene").clicked() {
                        del_id = Some(id.clone());
                        ui.close_menu();
                    }
                });
            }
        });

    // Crisp 1px divider -> SOURCE section (when a scene exists)
    if has_active {
        sidebar_divider(ui);
        section_label(ui, "SOURCE");
        ui.add_space(4.0);
        let source_text = match app.scenes.active_scene().map(|s| &s.source_binding) {
            Some(SceneSourceBinding::Display { monitor_index }) => format!("Display {}", monitor_index + 1),
            Some(SceneSourceBinding::Window { exe_name, .. }) => format!("Window: {exe_name}"),
            Some(SceneSourceBinding::AutoGame { exe_name }) => format!("Auto: {exe_name}"),
            None => "Display 1".to_string(),
        };
        ui.horizontal(|ui| {
            let combo_w = (ui.available_width() - 28.0).max(100.0);
            egui::ComboBox::from_id_salt("sb_source")
                .selected_text(source_text)
                .width(combo_w)
                .show_ui(ui, |ui| {
                    if ui.button("Display 1 (Primary)").clicked() {
                        if let Some(s) = app.scenes.active_scene_mut() {
                            s.source_binding = SceneSourceBinding::Display { monitor_index: 0 };
                        }
                        app.apply_active_scene_source();
                        app.save_scenes_quiet();
                    }
                    if ui.button("Display 2 (Secondary)").clicked() {
                        if let Some(s) = app.scenes.active_scene_mut() {
                            s.source_binding = SceneSourceBinding::Display { monitor_index: 1 };
                        }
                        app.apply_active_scene_source();
                        app.save_scenes_quiet();
                    }
                    if !app.visible_windows.is_empty() {
                        ui.separator();
                        let wins = app.visible_windows.clone();
                        for win in wins.iter().take(12) {
                            let lbl = format!(
                                "{} ({})",
                                win.title.chars().take(22).collect::<String>(),
                                win.exe_name
                            );
                            if ui.button(&lbl).clicked() {
                                if let Some(s) = app.scenes.active_scene_mut() {
                                    s.source_binding = SceneSourceBinding::Window {
                                        title: win.title.clone(),
                                        exe_name: win.exe_name.clone(),
                                    };
                                }
                                app.apply_active_scene_source();
                                app.save_scenes_quiet();
                            }
                        }
                    }
                });
            if icons::icon_button(ui, Icon::Refresh, 22.0, false, "Refresh capture windows").clicked() {
                app.refresh_visible_windows();
            }
        });

        // Subtle 1-line scene category binding
        ui.add_space(4.0);
        let cur_scene_cat = app
            .scenes
            .active_scene()
            .and_then(|s| s.stream_category.clone())
            .unwrap_or_default();
        if let Some(choice) = crate::ui::category_picker::show_category_picker_button(
            app,
            ui,
            "sb_scene_cat_picker",
            if cur_scene_cat.is_empty() { "Scene Category" } else { &cur_scene_cat },
            true,
            22.0,
        ) {
            if let Some(s) = app.scenes.active_scene_mut() {
                s.stream_category = choice.clone();
                s.auto_sync_category = choice.is_some();
            }
            app.save_scenes_quiet();
            if let Some(nc) = choice {
                app.set_live_category(nc, None);
            }
        }
    }

    // Apply deferred scene ops
    if let Some(id) = switch_to {
        app.renaming_scene_id = None;
        app.switch_scene(&id);
    }
    if create_new {
        let name = format!("Scene {}", app.scenes.scenes.len() + 1);
        app.scenes.add_scene(name);
        app.editor.selected_widget_id = None;
        app.scene_transition_at = Some(std::time::Instant::now());
        app.save_scenes_quiet();
    }
    if let Some(id) = dup_id {
        app.scenes.duplicate_scene(&id);
        app.editor.selected_widget_id = None;
        app.save_scenes_quiet();
    }
    if let Some(id) = ren_id {
        app.renaming_scene_id = Some(id.clone());
        app.rename_buf = app
            .scenes
            .scenes
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .unwrap_or_default();
    }
    if commit_rename {
        if let Some(id) = app.renaming_scene_id.take() {
            let n = app.rename_buf.clone();
            app.scenes.rename_scene(&id, n);
            app.save_scenes_quiet();
        }
    }
    if cancel_rename {
        app.renaming_scene_id = None;
    }
    if let Some(id) = del_id {
        if app.scenes.delete_scene(&id) {
            app.editor.selected_widget_id = None;
            app.renaming_scene_id = None;
            app.save_scenes_quiet();
        }
    }
    if let Some((sid, hk)) = set_hotkey_for {
        app.scenes.set_hotkey(&sid, hk);
        app.save_scenes_quiet();
    }
}

fn sidebar_layers_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    if app.scenes.is_empty() {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.label(bold("No active scene", 12.5, TEXT_MUTED));
            ui.label(
                RichText::new("Create a scene first to add overlay layers.")
                    .size(11.5)
                    .color(TEXT_DIM),
            );
        });
        return;
    }

        // Top row: Overlay Theme selector + "+ Add Source" modal trigger
    let mut open_add_modal = false;
    ui.horizontal(|ui| {
        let cur_theme = app.scenes.theme;
        egui::ComboBox::from_id_salt("sb_ov_theme")
            .selected_text(cur_theme.label())
            .width(114.0)
            .show_ui(ui, |ui| {
                for t in OverlayTheme::all() {
                    if ui.selectable_value(&mut app.scenes.theme, t, t.label()).changed() {
                        app.editor.dirty = true;
                        app.save_scenes_quiet();
                    }
                }
            });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let p = palette();
            let add_btn = ui.add(
                egui::Button::new(RichText::new("+ Add").font(bold_font(12.0)).color(p.accent_hover))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .corner_radius(p.ctrl_radius)
                    .min_size(vec2(52.0, 22.0)),
            );
            if add_btn.on_hover_text("Open Add Source Modal (Displays, Windows, Games, Nested Scenes, Audio & Widgets)").clicked() {
                open_add_modal = true;
            }
        });
    });
    if open_add_modal {
        app.open_add_source_modal();
    }

    ui.add_space(6.0);

    // Vertical Figma-style layer stack (top-most layer first)
    let layers: Vec<(String, String, bool, bool)> = app
        .scenes
        .active_scene()
        .map(|s| {
            s.widgets
                .iter()
                .rev()
                .map(|w| (w.id.clone(), w.name.clone(), w.visible, w.locked))
                .collect()
        })
        .unwrap_or_default();

    let mut select_id: Option<String> = None;
    let mut inspect_id: Option<String> = None;
    let mut toggle_vis: Option<String> = None;
    let mut toggle_lock: Option<String> = None;
    let mut move_up: Option<String> = None;
    let mut move_down: Option<String> = None;
    let mut delete_id: Option<String> = None;

    if layers.is_empty() {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(bold("Blank scene", 12.0, TEXT_MUTED));
            ui.label(
                RichText::new("Use + Add above to place Chat, Alerts, Goals, Text, Images or Privacy Masks.")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        });
    }

    ui.spacing_mut().item_spacing.y = 4.0;
    let pal = palette();
    for (id, name, vis, locked) in &layers {
        let sel = app.editor.selected_widget_id.as_deref() == Some(id.as_str());
        egui::Frame::new()
            .fill(if sel { active_neutral_bg(&pal) } else { Color32::TRANSPARENT })
            .stroke(Stroke::new(pal.border_w, if sel { pal.border_hover } else { Color32::TRANSPARENT }))
            .corner_radius(pal.ctrl_radius)
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // Right-aligned crisp vector controls first
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if sel {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 20.0, pal.text_muted, LIVE_RED, "Delete layer").clicked() {
                                delete_id = Some(id.clone());
                            }
                            if icons::icon_button(ui, Icon::ArrowDown, 20.0, false, "Send backward").clicked() {
                                move_down = Some(id.clone());
                            }
                            if icons::icon_button(ui, Icon::ArrowUp, 20.0, false, "Bring forward").clicked() {
                                move_up = Some(id.clone());
                            }
                        }
                        if icons::icon_button(
                            ui,
                            if *locked { Icon::LockClosed } else { Icon::LockOpen },
                            20.0,
                            *locked,
                            if *locked { "Unlock layer" } else { "Lock layer" },
                        )
                        .clicked()
                        {
                            toggle_lock = Some(id.clone());
                        }
                        if icons::icon_button_tinted(
                            ui,
                            if *vis { Icon::EyeOpen } else { Icon::EyeOff },
                            20.0,
                            if *vis { pal.text_muted } else { pal.text_dim },
                            pal.text_primary,
                            if *vis { "Hide layer" } else { "Show layer" },
                        )
                        .clicked()
                        {
                            toggle_vis = Some(id.clone());
                        }

                        // Remaining left space: clickable layer name
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let lbl_col = if !*vis {
                                pal.text_dim
                            } else if sel {
                                pal.text_primary
                            } else {
                                pal.text_muted
                            };
                            let resp = ui.add(
                                egui::Label::new(bold(name, 12.0, lbl_col))
                                    .wrap_mode(TextWrapMode::Truncate)
                                    .sense(Sense::click()),
                            );
                            if resp.clicked() {
                                select_id = Some(id.clone());
                            }
                            if resp.double_clicked() {
                                inspect_id = Some(id.clone());
                            }
                        });
                    });
                });
            });
    }

    if let Some(id) = select_id {
        app.editor.selected_widget_id = Some(id);
        app.editor.edit_mode = true;
    }
    if let Some(id) = inspect_id {
        app.editor.selected_widget_id = Some(id);
        app.editor.edit_mode = true;
        app.sidebar_tab = SidebarTab::Inspect;
    }
    if let Some(id) = toggle_vis {
        if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&id)) {
            w.visible = !w.visible;
            app.editor.dirty = true;
        }
    }
    if let Some(id) = toggle_lock {
        if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&id)) {
            w.locked = !w.locked;
            app.editor.dirty = true;
        }
    }
    if let Some(id) = move_up {
        if let Some(s) = app.scenes.active_scene_mut() {
            app.editor.dirty |= s.move_widget_up(&id);
        }
    }
    if let Some(id) = move_down {
        if let Some(s) = app.scenes.active_scene_mut() {
            app.editor.dirty |= s.move_widget_down(&id);
        }
    }
    if let Some(id) = delete_id {
        if let Some(s) = app.scenes.active_scene_mut() {
            s.remove_widget(&id);
        }
        if app.editor.selected_widget_id.as_deref() == Some(id.as_str()) {
            app.editor.selected_widget_id = None;
        }
        app.editor.dirty = true;
    }
}

fn sidebar_inspect_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let Some(sel_id) = app.editor.selected_widget_id.clone() else {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(bold("No layer selected", 12.5, TEXT_MUTED));
            ui.label(
                RichText::new("Click a widget on the stage or in Layers to edit its properties.")
                    .size(11.5)
                    .color(TEXT_DIM),
            );
        });
        return;
    };

    let mut dirty = false;
    let mut delete_widget = false;
    let mut move_up = false;
    let mut move_down = false;
    let mut fire_test_alert = false;
    let mut pet_action_clicked: Option<PetAction> = None;
    let mut counter_pulsed = false;
    let mut pick_img = false;
    let mut pick_alert_img = false;
    let mut pick_alert_snd = false;
    let mut pick_video_file = false;
    let mut dup_layer = false;
    let mut undo_layer = false;
    let mut redo_layer = false;
    let mut align_mode: Option<&'static str> = None;
    let mut preview_anim = false;
    let mut copy_guest_link = false;
    let mut refresh_cams = false;
    let mut open_filters = false;
    let mut pick_pet_img = false;
    let mut add_slideshow_imgs = false;
    let video_devs = app.video_devices.lock().unwrap().clone();
    let other_scenes: Vec<(String, String, bool)> = {
        let active_id = app.scenes.active_scene_id.clone();
        app.scenes
            .scenes
            .iter()
            .map(|s| (s.id.clone(), s.name.clone(), app.scenes.would_create_cycle(&active_id, &s.id)))
            .collect()
    };

    if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
        let pal = palette();
        ui.horizontal(|ui| {
            ui.label(bold(w.kind.badge_name(), 11.0, pal.accent_hover));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icons::icon_button_tinted(ui, Icon::CloseX, 22.0, TEXT_MUTED, LIVE_RED, "Delete widget").clicked() {
                    delete_widget = true;
                }
                if icons::icon_button(ui, Icon::ArrowDown, 22.0, false, "Send backward").clicked() {
                    move_down = true;
                }
                if icons::icon_button(ui, Icon::ArrowUp, 22.0, false, "Bring forward").clicked() {
                    move_up = true;
                }
            });
        });
        ui.add_space(6.0);

        ui.label(RichText::new("Name").size(11.0).color(TEXT_DIM));
        dirty |= ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(ui.available_width())).changed();
        ui.add_space(6.0);

        // Neat 2x2 Transform Grid (X/Y/W/H)
        section_label(ui, "TRANSFORM");
        egui::Grid::new("insp_xywh").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            dirty |= ui.add(egui::DragValue::new(&mut w.x).range(0.0..=1920.0).prefix("X  ")).changed();
            dirty |= ui.add(egui::DragValue::new(&mut w.y).range(0.0..=1080.0).prefix("Y  ")).changed();
            ui.end_row();
            dirty |= ui.add(egui::DragValue::new(&mut w.width).range(60.0..=1920.0).prefix("W  ")).changed();
            dirty |= ui.add(egui::DragValue::new(&mut w.height).range(30.0..=1080.0).prefix("H  ")).changed();
            ui.end_row();
        });

        ui.add_space(6.0);
        ui.label(RichText::new("Opacity").size(11.0).color(TEXT_DIM));
        dirty |= ui.add(egui::Slider::new(&mut w.opacity, 0.05..=1.0)).changed();

        ui.horizontal(|ui| {
            dirty |= ui.checkbox(&mut w.visible, "Visible").changed();
            dirty |= ui.checkbox(&mut w.locked, "Lock").changed();
        });

        // Quick Photoshop-lite Layer Ops: Duplicate, Undo, Redo, Align
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            if tool_button(ui, "Dup", false).on_hover_text("Duplicate layer (Ctrl+D)").clicked() {
                dup_layer = true;
            }
            if tool_button(ui, "Undo", false).on_hover_text("Undo (Ctrl+Z)").clicked() {
                undo_layer = true;
            }
            if tool_button(ui, "Redo", false).on_hover_text("Redo (Ctrl+Y)").clicked() {
                redo_layer = true;
            }
            if tool_button(ui, "Center", false).clicked() {
                align_mode = Some("center");
            }
            if tool_button(ui, "L", false).on_hover_text("Align Left").clicked() {
                align_mode = Some("left");
            }
            if tool_button(ui, "R", false).on_hover_text("Align Right").clicked() {
                align_mode = Some("right");
            }
            if tool_button(ui, "T", false).on_hover_text("Align Top").clicked() {
                align_mode = Some("top");
            }
            if tool_button(ui, "B", false).on_hover_text("Align Bottom").clicked() {
                align_mode = Some("bottom");
            }
            let flt_lbl = if w.filters.is_empty() {
                "Filters".to_string()
            } else {
                format!("Filters ({})", w.filters.len())
            };
            if ghost_toggle(ui, &flt_lbl, !w.filters.is_empty()).clicked() {
                open_filters = true;
            }
        });

        // Collapsible Photoshop-lite STYLE & ANIMATIONS controls
        ui.add_space(4.0);
        egui::CollapsingHeader::new(bold("STYLE (PHOTOSHOP-LITE)", 10.5, pal.text_muted))
            .id_salt(("insp_style", &w.id))
            .default_open(false)
            .show(ui, |ui| {
                dirty |= ui.add(egui::Slider::new(&mut w.style.rotation_deg, -180.0..=180.0).text("Rot°")).changed();
                dirty |= ui.add(egui::Slider::new(&mut w.style.border_width, 0.0..=10.0).text("Border")).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Border Col").size(11.0).color(pal.text_muted));
                    let mut bc = parse_hex_color(&w.style.border_color);
                    if ui.color_edit_button_srgba(&mut bc).changed() {
                        w.style.border_color = format!("#{:02X}{:02X}{:02X}", bc.r(), bc.g(), bc.b());
                        dirty = true;
                    }
                });
                dirty |= ui.add(egui::Slider::new(&mut w.style.shadow_blur, 0.0..=24.0).text("Shadow")).changed();
                dirty |= ui.add(egui::Slider::new(&mut w.style.outer_glow, 0.0..=24.0).text("Glow")).changed();
                ui.horizontal(|ui| {
                    dirty |= ui.checkbox(&mut w.style.flip_h, "Flip H").changed();
                    dirty |= ui.checkbox(&mut w.style.flip_v, "Flip V").changed();
                });
                dirty |= ui.add(egui::Slider::new(&mut w.style.crop_left, 0.0..=0.45).text("Crop L")).changed();
                dirty |= ui.add(egui::Slider::new(&mut w.style.crop_right, 0.0..=0.45).text("Crop R")).changed();
                egui::ComboBox::from_id_salt(("insp_blend", &w.id))
                    .selected_text(w.style.blend_mode.label())
                    .show_ui(ui, |ui| {
                        for bm in LayerBlendMode::all() {
                            dirty |= ui.selectable_value(&mut w.style.blend_mode, bm, bm.label()).changed();
                        }
                    });
            });

        egui::CollapsingHeader::new(bold("ANIMATIONS (NO-CODE)", 10.5, pal.text_muted))
            .id_salt(("insp_anim", &w.id))
            .default_open(false)
            .show(ui, |ui| {
                ui.label(RichText::new("Entrance").size(11.0).color(pal.text_muted));
                egui::ComboBox::from_id_salt(("insp_ent", &w.id))
                    .selected_text(w.anim.entrance.label())
                    .show_ui(ui, |ui| {
                        for e in EntranceAnim::all() {
                            dirty |= ui.selectable_value(&mut w.anim.entrance, e, e.label()).changed();
                        }
                    });
                ui.label(RichText::new("Idle Loop").size(11.0).color(pal.text_muted));
                egui::ComboBox::from_id_salt(("insp_idle", &w.id))
                    .selected_text(w.anim.idle.label())
                    .show_ui(ui, |ui| {
                        for idl in IdleAnim::all() {
                            dirty |= ui.selectable_value(&mut w.anim.idle, idl, idl.label()).changed();
                        }
                    });
                dirty |= ui.add(egui::Slider::new(&mut w.anim.speed, 0.2..=3.0).text("Speed")).changed();
                dirty |= ui.add(egui::Slider::new(&mut w.anim.intensity, 0.1..=2.5).text("Power")).changed();
                if cta_button(ui, "Preview Animation", ACCENT, ACCENT_TEXT, vec2(ui.available_width(), 24.0)).clicked() {
                    preview_anim = true;
                }
            });

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        section_label(ui, "PROPERTIES");

        let full_w = ui.available_width();
        match &mut w.kind {
            WidgetKind::ChatBox { max_messages, font_size, accent_bar } => {
                dirty |= ui.checkbox(accent_bar, "Cobalt accent bar").changed();
                dirty |= ui.add(egui::Slider::new(font_size, 12.0..=48.0).text("Font")).changed();
                dirty |= ui.add(egui::Slider::new(max_messages, 2..=30).text("Lines")).changed();
            }
            WidgetKind::TextLabel { text, font_size, color, pill_backdrop, bg_opacity } => {
                dirty |= ui.add(egui::TextEdit::singleline(text).desired_width(full_w)).changed();
                dirty |= ui.add(egui::Slider::new(font_size, 12.0..=120.0).text("Font")).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Color").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(color).desired_width(84.0)).changed();
                });
                dirty |= ui.checkbox(pill_backdrop, "Frosted glass plate").changed();
                if *pill_backdrop {
                    dirty |= ui.add(egui::Slider::new(bg_opacity, 0.0..=1.0).text("Plate")).changed();
                }
            }
            WidgetKind::ImageWidget { path, lock_aspect, .. } => {
                if tool_button(ui, "Pick PNG / JPG / GIF...", false).clicked() {
                    pick_img = true;
                }
                if !path.is_empty() {
                    let fname = std::path::Path::new(path.as_str())
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    ui.add(egui::Label::new(RichText::new(fname).size(11.5).color(TEXT_MUTED)).truncate());
                    if ghost_button(ui, "Clear Image", false).clicked() {
                        path.clear();
                        dirty = true;
                    }
                }
                dirty |= ui.checkbox(lock_aspect, "Lock aspect ratio").changed();
            }
            WidgetKind::GoalBar { label, current, target, accent_color } => {
                dirty |= ui.add(egui::TextEdit::singleline(label).desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(current).range(0..=1_000_000).prefix("Now ")).changed();
                    dirty |= ui.add(egui::DragValue::new(target).range(1..=1_000_000).prefix("/ ")).changed();
                    if tool_button(ui, "+1", false).clicked() {
                        *current = current.saturating_add(1);
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Fill").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::StatusBadge { mode, custom_label, accent_color } => {
                for m in StatusBadgeMode::all() {
                    if ui.selectable_value(mode, m, m.label()).changed() {
                        dirty = true;
                    }
                }
                if *mode == StatusBadgeMode::CustomLabel {
                    dirty |= ui.add(egui::TextEdit::singleline(custom_label).desired_width(full_w)).changed();
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Accent").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::AlertBox { custom_image_path, custom_sound_path } => {
                if cta_button(ui, "Preview Alert", ACCENT, ACCENT_TEXT, vec2(full_w, 28.0)).clicked() {
                    fire_test_alert = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if tool_button(ui, "Pick Image/GIF", false).clicked() {
                        pick_alert_img = true;
                    }
                    if !custom_image_path.is_empty()
                        && icons::icon_button_tinted(ui, Icon::CloseX, 22.0, TEXT_MUTED, LIVE_RED, "Clear image").clicked()
                    {
                        custom_image_path.clear();
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    if tool_button(ui, "Pick Sound (.wav/.mp3)", false).clicked() {
                        pick_alert_snd = true;
                    }
                    if !custom_sound_path.is_empty()
                        && icons::icon_button_tinted(ui, Icon::CloseX, 22.0, TEXT_MUTED, LIVE_RED, "Clear sound").clicked()
                    {
                        custom_sound_path.clear();
                        dirty = true;
                    }
                });
            }
            WidgetKind::PrivacyMask { mode, preset } => {
                ui.label(RichText::new("Mask Style").size(11.5).color(TEXT_MUTED));
                ui.horizontal(|ui| {
                    for m in PrivacyMaskMode::all() {
                        if tool_button(ui, m.label(), *mode == m).clicked() {
                            *mode = m;
                            dirty = true;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Game Preset").size(11.5).color(TEXT_MUTED));
                egui::ComboBox::from_id_salt("sb_priv_preset")
                    .selected_text(preset.label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for p in PrivacyPreset::all() {
                            if ui.selectable_label(*preset == p, p.label()).clicked() {
                                *preset = p;
                                let (px, py, pw, ph) = p.rect_1080p();
                                w.x = px;
                                w.y = py;
                                w.width = pw;
                                w.height = ph;
                                dirty = true;
                            }
                        }
                    });
            }
            WidgetKind::GiveawayWidget { title, accent_color } => {
                dirty |= ui.add(egui::TextEdit::singleline(title).desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Accent").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::PetWidget {
                species,
                style,
                show_speech_bubble,
                show_stats_bar,
                accessory,
                custom_image_path,
            } => {
                ui.label(RichText::new("Species").size(11.5).color(palette().text_muted));
                egui::ComboBox::from_id_salt("insp_pet_species")
                    .selected_text(species.label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for sp in OverlayPetSpecies::all() {
                            if ui.selectable_value(species, sp, sp.label()).changed() {
                                dirty = true;
                            }
                        }
                    });
                ui.add_space(4.0);
                ui.label(RichText::new("Art Style").size(11.5).color(palette().text_muted));
                ui.horizontal(|ui| {
                    for st in OverlayPetStyle::all() {
                        if ghost_toggle(ui, if st == OverlayPetStyle::PixelArt { "Pixel 16×16" } else { "Cute Drawn" }, *style == st).clicked() {
                            *style = st;
                            dirty = true;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Cosmetic Accessory").size(11.5).color(palette().text_muted));
                egui::ComboBox::from_id_salt("insp_pet_acc")
                    .selected_text(accessory.label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for acc in PetAccessory::all() {
                            if ui.selectable_value(accessory, acc, acc.label()).changed() {
                                dirty = true;
                            }
                        }
                    });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, "Custom PNG/GIF...", false).clicked() {
                        pick_pet_img = true;
                    }
                    if !custom_image_path.is_empty() && ghost_button(ui, "Clear", false).clicked() {
                        custom_image_path.clear();
                        dirty = true;
                    }
                });
                ui.add_space(4.0);
                dirty |= ui.checkbox(show_speech_bubble, "Speech bubbles").changed();
                dirty |= ui.checkbox(show_stats_bar, "Mini name & Lv bar").changed();
                ui.add_space(6.0);
                section_label(ui, "INTERACT");
                ui.horizontal_wrapped(|ui| {
                    if tool_button(ui, "Feed", false).clicked() {
                        pet_action_clicked = Some(PetAction::Feed);
                    }
                    if tool_button(ui, "Pet", false).clicked() {
                        pet_action_clicked = Some(PetAction::Pet);
                    }
                    if tool_button(ui, "Play", false).clicked() {
                        pet_action_clicked = Some(PetAction::Play);
                    }
                    if tool_button(ui, "Sleep", false).clicked() {
                        pet_action_clicked = Some(PetAction::ToggleSleep);
                    }
                });
            }
            WidgetKind::CounterWidget {
                mode,
                label,
                prefix,
                value,
                secondary_value,
                step,
                start_date,
                chat_command,
                accent_color,
            } => {
                egui::ComboBox::from_id_salt("insp_cnt_mode")
                    .selected_text(mode.short_label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for m in CounterMode::all() {
                            if ui.selectable_value(mode, m, m.label()).changed() {
                                *label = m.default_label().into();
                                dirty = true;
                            }
                        }
                    });
                ui.add_space(4.0);
                dirty |= ui.add(egui::TextEdit::singleline(label).hint_text("Label").desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    if tool_button(ui, "-1", false).clicked() {
                        *value = (*value - (*step).max(1)).max(0);
                        counter_pulsed = true;
                        dirty = true;
                    }
                    if cta_button(ui, "+1", ACCENT, ACCENT_TEXT, vec2(44.0, 26.0)).clicked() {
                        *value += (*step).max(1);
                        counter_pulsed = true;
                        dirty = true;
                    }
                    if ghost_button(ui, "Reset", false).clicked() {
                        *value = 0;
                        *secondary_value = 0;
                        counter_pulsed = true;
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(value).prefix(if *mode == CounterMode::WinLoss { "W " } else { "Val " })).changed();
                    if *mode == CounterMode::WinLoss {
                        dirty |= ui.add(egui::DragValue::new(secondary_value).prefix("L ")).changed();
                    } else {
                        dirty |= ui.add(egui::DragValue::new(step).range(1..=100).prefix("Step ")).changed();
                    }
                });
                if *mode == CounterMode::DaysWithoutOff {
                    dirty |= ui.add(egui::TextEdit::singleline(start_date).hint_text("Auto start YYYY-MM-DD (opt)").desired_width(full_w)).changed();
                } else {
                    dirty |= ui.add(egui::TextEdit::singleline(prefix).hint_text("Prefix (optional)").desired_width(full_w)).changed();
                }
                dirty |= ui.add(egui::TextEdit::singleline(chat_command).hint_text("Chat cmd e.g. !deaths").desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Accent").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::CountdownWidget {
                mode,
                label,
                remaining_secs,
                initial_secs,
                running,
                end_message,
                secs_per_sub,
                secs_per_euro,
                accent_color,
            } => {
                egui::ComboBox::from_id_salt("insp_tmr_mode")
                    .selected_text(mode.short_label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for m in CountdownMode::all() {
                            if ui.selectable_value(mode, m, m.label()).changed() {
                                dirty = true;
                            }
                        }
                    });
                ui.add_space(4.0);
                dirty |= ui.add(egui::TextEdit::singleline(label).hint_text("Timer label").desired_width(full_w)).changed();
                ui.horizontal_wrapped(|ui| {
                    if cta_button(ui, if *running { "Pause" } else { "Start" }, if *running { AMBER } else { ACCENT }, Color32::WHITE, vec2(66.0, 26.0)).clicked() {
                        *running = !*running;
                        dirty = true;
                    }
                    if tool_button(ui, "Reset", false).clicked() {
                        *running = false;
                        *remaining_secs = if *mode == CountdownMode::CountUp { 0.0 } else { *initial_secs };
                        dirty = true;
                    }
                    if tool_button(ui, "+1m", false).clicked() {
                        *remaining_secs += 60.0;
                        dirty = true;
                    }
                    if tool_button(ui, "+5m", false).clicked() {
                        *remaining_secs += 300.0;
                        dirty = true;
                    }
                    if tool_button(ui, "-1m", false).clicked() {
                        *remaining_secs = (*remaining_secs - 60.0).max(0.0);
                        dirty = true;
                    }
                });
                let mut mins = (*initial_secs / 60.0).round() as u32;
                if ui.add(egui::DragValue::new(&mut mins).range(1..=600).prefix("Default ").suffix(" min")).changed() {
                    *initial_secs = (mins as f64) * 60.0;
                    if !*running {
                        *remaining_secs = *initial_secs;
                    }
                    dirty = true;
                }
                if *mode == CountdownMode::Subathon {
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(secs_per_sub).range(0..=3600).prefix("+Sub ").suffix("s")).changed();
                        dirty |= ui.add(egui::DragValue::new(secs_per_euro).range(0..=600).prefix("+€/").suffix("s")).changed();
                    });
                }
                dirty |= ui.add(egui::TextEdit::singleline(end_message).hint_text("End text (e.g. STARTING NOW!)").desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Accent").size(12.0).color(TEXT_MUTED));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::WebcamWidget {
                device_name,
                shape,
                flip_h,
                zoom,
                brightness,
                contrast,
                chroma_key_enabled,
                chroma_color,
                chroma_similarity,
                chroma_smoothness,
                lut,
                lut_intensity,
                edge_blur_enabled,
                edge_blur_radius,
                audio_reactive_border,
            } => {
                ui.label(RichText::new("Camera Device").size(11.5).color(palette().text_muted));
                ui.horizontal(|ui| {
                    let cur = if device_name.is_empty() {
                        "(Select webcam)".to_string()
                    } else {
                        device_name.clone()
                    };
                    egui::ComboBox::from_id_salt("insp_cam_dev")
                        .selected_text(cur)
                        .width((full_w - 30.0).max(110.0))
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(device_name.is_empty(), "(None)").clicked() {
                                device_name.clear();
                                dirty = true;
                            }
                            for dev in &video_devs {
                                if ui.selectable_label(device_name == dev, dev).clicked() {
                                    *device_name = dev.clone();
                                    dirty = true;
                                }
                            }
                        });
                    if icons::icon_button(ui, Icon::Refresh, 24.0, false, "Refresh webcams").clicked() {
                        refresh_cams = true;
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Mask Shape").size(11.5).color(palette().text_muted));
                ui.horizontal_wrapped(|ui| {
                    for sh in WebcamShape::all() {
                        if tool_button(ui, sh.label(), *shape == sh).clicked() {
                            *shape = sh;
                            dirty = true;
                        }
                    }
                });
                ui.add_space(4.0);
                dirty |= ui.checkbox(flip_h, "Mirror horizontally").changed();
                dirty |= ui.add(egui::Slider::new(zoom, 1.0..=3.0).text("Zoom")).changed();
                dirty |= ui.add(egui::Slider::new(brightness, -0.5..=0.5).text("Bright")).changed();
                dirty |= ui.add(egui::Slider::new(contrast, 0.5..=2.0).text("Contrast")).changed();
                ui.add_space(4.0);
                dirty |= ui.checkbox(chroma_key_enabled, "Chroma Key (Green Screen)").changed();
                if *chroma_key_enabled {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Key Color").size(11.5).color(palette().text_muted));
                        let mut c = parse_hex_color(chroma_color);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            *chroma_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                            dirty = true;
                        }
                    });
                    dirty |= ui.add(egui::Slider::new(chroma_similarity, 0.05..=0.75).text("Simil.")).changed();
                    dirty |= ui.add(egui::Slider::new(chroma_smoothness, 0.02..=0.40).text("Smooth")).changed();
                }
                ui.add_space(6.0);
                section_label(ui, "CINEMA LUT & EFFECTS");
                egui::ComboBox::from_id_salt("insp_cam_lut")
                    .selected_text(lut.label())
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for preset in streamox_overlay::WebcamLut::all() {
                            if ui.selectable_value(lut, preset, preset.label()).changed() {
                                dirty = true;
                            }
                        }
                    });
                if *lut != streamox_overlay::WebcamLut::Natural {
                    dirty |= ui.add(egui::Slider::new(lut_intensity, 0.0..=1.0).text("LUT Mix")).changed();
                }
                dirty |= ui.checkbox(edge_blur_enabled, "Soft Background Edge Blur").changed();
                if *edge_blur_enabled {
                    dirty |= ui.add(egui::Slider::new(edge_blur_radius, 0.25..=0.85).text("Focus")).changed();
                }
                dirty |= ui.checkbox(audio_reactive_border, "Audio-Reactive Mic Border").changed();
            }
            WidgetKind::PollWidget { title, accent_color } => {
                dirty |= ui.add(egui::TextEdit::singleline(title).desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Accent").size(12.0).color(palette().text_muted));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
                ui.label(
                    RichText::new("Start & end polls from Dashboard or Mobile Remote. Viewers vote with !1 .. !5 across Twitch, Kick & YouTube.")
                        .size(11.0)
                        .color(palette().text_dim),
                );
            }
            WidgetKind::IrlCameraWidget { show_signal_badge } => {
                dirty |= ui.checkbox(show_signal_badge, "Show live SRT signal badge").changed();
                ui.label(
                    RichText::new("Displays your phone's SRT or /irl-cam browser camera live on stage. Configure in Top Bar -> IRL.")
                        .size(11.0)
                        .color(palette().text_dim),
                );
            }
            WidgetKind::IrlTelemetryWidget {
                show_signal,
                show_location,
                show_speed,
                privacy_fuzz,
                custom_location,
            } => {
                dirty |= ui.checkbox(show_signal, "Show signal & kbps").changed();
                dirty |= ui.checkbox(show_location, "Show city / location").changed();
                dirty |= ui.checkbox(show_speed, "Show GPS speed (km/h)").changed();
                dirty |= ui.checkbox(privacy_fuzz, "Privacy fuzz (city only, strips digits)").changed();
                dirty |= ui
                    .add(egui::TextEdit::singleline(custom_location).hint_text("Custom city label (opt)").desired_width(full_w))
                    .changed();
            }
            WidgetKind::IrlMapWidget {
                show_trail,
                show_speed,
                show_city,
                use_osm_tiles,
                zoom_level,
                accent_color,
            } => {
                dirty |= ui.checkbox(show_trail, "Show GPS trail").changed();
                dirty |= ui.checkbox(show_speed, "Show speed (km/h)").changed();
                dirty |= ui.checkbox(show_city, "Show city/area").changed();
                dirty |= ui.checkbox(use_osm_tiles, "Dark OSM map tiles").changed();
                dirty |= ui.add(egui::Slider::new(zoom_level, 8..=16).text("Zoom")).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Pin Col").size(11.5).color(palette().text_muted));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
                ui.label(
                    RichText::new("Anti-Dox Home Privacy Zone is configured in Settings -> IRL & Sensors.")
                        .size(10.5)
                        .color(palette().text_dim),
                );
            }
            WidgetKind::HeartRateWidget {
                show_sparkline,
                show_label,
                label,
                warn_bpm,
                high_bpm,
                accent_color,
            } => {
                dirty |= ui.checkbox(show_sparkline, "Show BPM waveform").changed();
                dirty |= ui.checkbox(show_label, "Show BPM label").changed();
                dirty |= ui.add(egui::TextEdit::singleline(label).desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(warn_bpm).range(70..=200).prefix("Warn ")).changed();
                    dirty |= ui.add(egui::DragValue::new(high_bpm).range(90..=220).prefix("High ")).changed();
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Color").size(11.5).color(palette().text_muted));
                    dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
                });
            }
            WidgetKind::VideoWidget {
                path,
                loop_video,
                speed,
                trim_start_secs,
                trim_end_secs,
                volume,
                vod_exclude,
                chroma_key_enabled,
                chroma_color,
                chroma_similarity,
                chroma_smoothness,
            } => {
                if tool_button(ui, "Pick .mp4 / .webm / .mov / .gif...", false).clicked() {
                    pick_video_file = true;
                }
                if !path.is_empty() {
                    let fname = std::path::Path::new(path.as_str())
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    ui.add(egui::Label::new(RichText::new(fname).size(11.0).color(palette().text_muted)).truncate());
                }
                dirty |= ui.checkbox(loop_video, "Loop video").changed();
                dirty |= ui.checkbox(vod_exclude, "Exclude from Twitch VOD").changed();
                dirty |= ui.add(egui::Slider::new(speed, 0.5..=2.0).text("Speed")).changed();
                dirty |= ui.add(egui::Slider::new(volume, 0.0..=1.0).text("Vol")).changed();
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(trim_start_secs).range(0.0..=3600.0).prefix("In ").suffix("s")).changed();
                    dirty |= ui.add(egui::DragValue::new(trim_end_secs).range(0.0..=3600.0).prefix("Out ").suffix("s")).changed();
                });
                dirty |= ui.checkbox(chroma_key_enabled, "1-Click Green Screen (Chroma Key)").changed();
                if *chroma_key_enabled {
                    ui.horizontal(|ui| {
                        let mut c = parse_hex_color(chroma_color);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            *chroma_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                            dirty = true;
                        }
                        dirty |= ui.add(egui::Slider::new(chroma_similarity, 0.05..=0.75).text("Sim")).changed();
                    });
                    dirty |= ui.add(egui::Slider::new(chroma_smoothness, 0.02..=0.40).text("Smooth")).changed();
                }
            }
            WidgetKind::YouTubeWidget {
                url,
                title,
                queue,
                playing,
                volume,
                vod_exclude,
                audio_only_card,
                allow_chat_sr,
            } => {
                dirty |= ui.add(egui::TextEdit::singleline(url).hint_text("YouTube video or playlist URL...").desired_width(full_w)).changed();
                dirty |= ui.add(egui::TextEdit::singleline(title).hint_text("Display song title (opt)").desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    if cta_button(ui, if *playing { "Pause" } else { "Play" }, ACCENT, ACCENT_TEXT, vec2(68.0, 24.0)).clicked() {
                        *playing = !*playing;
                        dirty = true;
                    }
                    if tool_button(ui, &format!("Next ({})", queue.len()), false).clicked() && !queue.is_empty() {
                        *url = queue.remove(0);
                        *playing = true;
                        dirty = true;
                    }
                });
                dirty |= ui.add(egui::Slider::new(volume, 0.0..=1.0).text("Vol")).changed();
                dirty |= ui.checkbox(vod_exclude, "VOD-Safe (Exclude from Twitch VOD)").changed();
                dirty |= ui.checkbox(audio_only_card, "Audio-Only compact card").changed();
                dirty |= ui.checkbox(allow_chat_sr, "Allow !sr <url> in chat").changed();
            }
            WidgetKind::ShapeWidget {
                fill_color,
                gradient_end_color,
                use_gradient,
                corner_radius,
                border_color,
                border_width,
            } => {
                dirty |= ui.checkbox(use_gradient, "Horizontal Gradient").changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Fill").size(11.5).color(palette().text_muted));
                    let mut c1 = parse_hex_color(fill_color);
                    if ui.color_edit_button_srgba(&mut c1).changed() {
                        *fill_color = format!("#{:02X}{:02X}{:02X}", c1.r(), c1.g(), c1.b());
                        dirty = true;
                    }
                    if *use_gradient {
                        let mut c2 = parse_hex_color(gradient_end_color);
                        if ui.color_edit_button_srgba(&mut c2).changed() {
                            *gradient_end_color = format!("#{:02X}{:02X}{:02X}", c2.r(), c2.g(), c2.b());
                            dirty = true;
                        }
                    }
                });
                dirty |= ui.add(egui::Slider::new(corner_radius, 0.0..=60.0).text("Radius")).changed();
                dirty |= ui.add(egui::Slider::new(border_width, 0.0..=10.0).text("Border")).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Border Col").size(11.5).color(palette().text_muted));
                    let mut bc = parse_hex_color(border_color);
                    if ui.color_edit_button_srgba(&mut bc).changed() {
                        *border_color = format!("#{:02X}{:02X}{:02X}", bc.r(), bc.g(), bc.b());
                        dirty = true;
                    }
                });
            }
            WidgetKind::BrowserSourceWidget { url, width_px, height_px, muted, .. } => {
                dirty |= ui.add(egui::TextEdit::singleline(url).hint_text("https://...").desired_width(full_w)).changed();
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(width_px).range(100..=1920).prefix("W ")).changed();
                    dirty |= ui.add(egui::DragValue::new(height_px).range(60..=1080).prefix("H ")).changed();
                });
                dirty |= ui.checkbox(muted, "Mute browser audio").changed();
            }
            WidgetKind::GuestCamWidget { guest_label, show_badge, rounded } => {
                dirty |= ui.add(egui::TextEdit::singleline(guest_label).desired_width(full_w)).changed();
                dirty |= ui.checkbox(show_badge, "Show name badge").changed();
                dirty |= ui.checkbox(rounded, "Rounded corners").changed();
                if cta_button(ui, "Copy /guest Invite Link", ACCENT, ACCENT_TEXT, vec2(full_w, 26.0)).clicked() {
                    copy_guest_link = true;
                }
            }
            WidgetKind::DisplayCapture { monitor_index, capture_cursor } => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Monitor").size(11.5).color(palette().text_muted));
                    for idx in 0..4u32 {
                        if ghost_toggle(ui, &format!("{}", idx + 1), *monitor_index == idx).clicked() {
                            *monitor_index = idx;
                            dirty = true;
                        }
                    }
                });
                dirty |= ui.checkbox(capture_cursor, "Capture cursor").changed();
            }
            WidgetKind::WindowCapture { title, exe_name, capture_cursor } => {
                dirty |= ui.add(egui::TextEdit::singleline(title).hint_text("Window title").desired_width(full_w)).changed();
                dirty |= ui.add(egui::TextEdit::singleline(exe_name).hint_text("process.exe").desired_width(full_w)).changed();
                dirty |= ui.checkbox(capture_cursor, "Capture cursor").changed();
            }
            WidgetKind::GameCapture { exe_name, auto_detect_foreground, capture_cursor } => {
                dirty |= ui.checkbox(auto_detect_foreground, "Auto-detect foreground game").changed();
                if !*auto_detect_foreground {
                    dirty |= ui.add(egui::TextEdit::singleline(exe_name).hint_text("cs2.exe / valorant.exe").desired_width(full_w)).changed();
                }
                dirty |= ui.checkbox(capture_cursor, "Capture cursor").changed();
            }
            WidgetKind::NestedScene { target_scene_id } => {
                let cur_n = other_scenes
                    .iter()
                    .find(|(id, _, _)| id == target_scene_id)
                    .map(|(_, n, _)| n.clone())
                    .unwrap_or_else(|| "Select scene...".into());
                egui::ComboBox::from_id_salt("insp_nested_sc")
                    .selected_text(cur_n)
                    .width(full_w)
                    .show_ui(ui, |ui| {
                        for (sid, sname, cyc) in &other_scenes {
                            ui.add_enabled_ui(!*cyc, |ui| {
                                let lbl = if *cyc { format!("{sname} (cycle blocked)") } else { sname.clone() };
                                if ui.selectable_label(target_scene_id == sid, lbl).clicked() {
                                    *target_scene_id = sid.clone();
                                    dirty = true;
                                }
                            });
                        }
                    });
            }
            WidgetKind::ImageSlideshow { paths, slide_duration_secs, transition_secs, shuffle } => {
                dirty |= ui.add(egui::Slider::new(slide_duration_secs, 1.0..=30.0).suffix("s").text("Slide")).changed();
                dirty |= ui.add(egui::Slider::new(transition_secs, 0.0..=2.0).suffix("s").text("Crossfade")).changed();
                dirty |= ui.checkbox(shuffle, "Shuffle order").changed();
                ui.label(RichText::new(format!("{} image(s) loaded", paths.len())).size(11.0).color(palette().text_muted));
                ui.horizontal(|ui| {
                    if ghost_button(ui, "+ Add Images...", false).clicked() {
                        add_slideshow_imgs = true;
                    }
                    if !paths.is_empty() && ghost_button(ui, "Clear", false).clicked() {
                        paths.clear();
                        dirty = true;
                    }
                });
            }
            WidgetKind::AudioInputSource { device_name, gain_pct, muted } => {
                dirty |= ui.add(egui::TextEdit::singleline(device_name).hint_text("Microphone device").desired_width(full_w)).changed();
                dirty |= ui.add(egui::Slider::new(gain_pct, 0.0..=150.0).suffix("%").text("Gain")).changed();
                dirty |= ui.checkbox(muted, "Muted").changed();
            }
            WidgetKind::AudioOutputSource { device_name, gain_pct, muted, vod_track } => {
                dirty |= ui.add(egui::TextEdit::singleline(device_name).hint_text("Output device").desired_width(full_w)).changed();
                dirty |= ui.add(egui::Slider::new(gain_pct, 0.0..=150.0).suffix("%").text("Gain")).changed();
                dirty |= ui.checkbox(muted, "Muted").changed();
                dirty |= ui.checkbox(vod_track, "Include in Twitch VOD Track 2").changed();
            }
            WidgetKind::AppAudioSource { app_name, exe_name, gain_pct, muted, vod_track } => {
                dirty |= ui.add(egui::TextEdit::singleline(app_name).hint_text("App name (e.g. Spotify)").desired_width(full_w)).changed();
                dirty |= ui.add(egui::TextEdit::singleline(exe_name).hint_text("Spotify.exe").desired_width(full_w)).changed();
                dirty |= ui.add(egui::Slider::new(gain_pct, 0.0..=150.0).suffix("%").text("Gain")).changed();
                dirty |= ui.checkbox(muted, "Muted").changed();
                dirty |= ui.checkbox(vod_track, "Include in Twitch VOD Track 2").changed();
            }
            WidgetKind::ReplayWidget { duration_secs, speed, show_badge, accent_color } => {
                dirty |= ui.add(egui::Slider::new(duration_secs, 5.0..=20.0).suffix("s").text("Length")).changed();
                ui.horizontal(|ui| {
                    for spd in [0.5_f32, 0.75, 1.0] {
                        if ghost_toggle(ui, &format!("{spd:.2}x"), (*speed - spd).abs() < 0.05).clicked() {
                            *speed = spd;
                            dirty = true;
                        }
                    }
                });
                dirty |= ui.checkbox(show_badge, "Show REPLAY badge").changed();
                dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
            }
            WidgetKind::AudioVisualizerWidget { source, bar_count, accent_color, mirror_bars } => {
                ui.horizontal(|ui| {
                    if ghost_toggle(ui, "Microphone", source == "mic").clicked() {
                        *source = "mic".into();
                        dirty = true;
                    }
                    if ghost_toggle(ui, "Desktop Audio", source == "desktop").clicked() {
                        *source = "desktop".into();
                        dirty = true;
                    }
                });
                dirty |= ui.add(egui::Slider::new(bar_count, 8..=36).text("Bars")).changed();
                dirty |= ui.checkbox(mirror_bars, "Mirror vertical bars").changed();
                dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
            }
            WidgetKind::MiniGameWidget { preferred_game, accent_color } => {
                ui.horizontal(|ui| {
                    for (k, lbl) in [("race", "Race"), ("trivia", "Trivia"), ("boss", "Boss")] {
                        if ghost_toggle(ui, lbl, preferred_game == k).clicked() {
                            *preferred_game = k.into();
                            dirty = true;
                        }
                    }
                });
                dirty |= ui.add(egui::TextEdit::singleline(accent_color).desired_width(84.0)).changed();
            }
        }
    }

    if open_filters {
        app.open_filters_modal(sel_id.clone());
    }
    if pick_pet_img {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Pet Sprite", &["png", "jpg", "jpeg", "gif"])
            .pick_file()
        {
            let ps = p.to_string_lossy().to_string();
            app.media_cache.invalidate(&ps);
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::PetWidget { custom_image_path, .. } = &mut w.kind {
                    *custom_image_path = ps;
                    dirty = true;
                }
            }
        }
    }
    if add_slideshow_imgs {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "gif"])
            .pick_files()
        {
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::ImageSlideshow { paths, .. } = &mut w.kind {
                    for f in files {
                        paths.push(f.to_string_lossy().to_string());
                    }
                    dirty = true;
                }
            }
        }
    }

    if pick_video_file {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Video / Media", &["mp4", "webm", "mov", "gif", "mkv"])
            .pick_file()
        {
            let ps = p.to_string_lossy().to_string();
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::VideoWidget { path, .. } = &mut w.kind {
                    *path = ps;
                    dirty = true;
                }
            }
        }
    }
    if dup_layer {
        app.push_scene_undo();
        if let Some(nid) = app.scenes.active_scene_mut().and_then(|s| s.duplicate_widget(&sel_id)) {
            app.editor.selected_widget_id = Some(nid);
            dirty = true;
        }
    }
    if undo_layer {
        app.undo_scene_edit();
    }
    if redo_layer {
        app.redo_scene_edit();
    }
    if let Some(am) = align_mode {
        app.push_scene_undo();
        if let Some(s) = app.scenes.active_scene_mut() {
            dirty |= s.align_widget(&sel_id, am);
        }
    }
    if preview_anim {
        app.anim_preview = Some((sel_id.clone(), std::time::Instant::now()));
    }
    if copy_guest_link {
        let c = ui.ctx().clone();
        app.copy_guest_cam_invite_link(&c);
    }
    if refresh_cams {
        app.refresh_video_devices();
    }

    if pick_img {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "gif"])
            .pick_file()
        {
            let ps = p.to_string_lossy().to_string();
            app.media_cache.invalidate(&ps);
            let natural = app.media_cache.get_or_load(ui.ctx(), &ps, 0.0).map(|(_, sz)| sz);
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::ImageWidget { path, aspect_ratio, .. } = &mut w.kind {
                    *path = ps;
                    if let Some([nw, nh]) = natural {
                        if nw > 0 && nh > 0 {
                            let ar = nw as f32 / nh as f32;
                            *aspect_ratio = ar;
                            w.height = (w.width / ar).clamp(40.0, 900.0);
                        }
                    }
                    dirty = true;
                }
            }
        }
    }
    if pick_alert_img {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images / GIF", &["png", "jpg", "jpeg", "gif"])
            .pick_file()
        {
            let ps = p.to_string_lossy().to_string();
            app.media_cache.invalidate(&ps);
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::AlertBox { custom_image_path, .. } = &mut w.kind {
                    *custom_image_path = ps;
                    dirty = true;
                }
            }
        }
    }
    if pick_alert_snd {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Audio", &["wav", "mp3"])
            .pick_file()
        {
            let ps = p.to_string_lossy().to_string();
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&sel_id)) {
                if let WidgetKind::AlertBox { custom_sound_path, .. } = &mut w.kind {
                    *custom_sound_path = ps;
                    dirty = true;
                }
            }
        }
    }
    if move_up {
        if let Some(s) = app.scenes.active_scene_mut() {
            dirty |= s.move_widget_up(&sel_id);
        }
    }
    if move_down {
        if let Some(s) = app.scenes.active_scene_mut() {
            dirty |= s.move_widget_down(&sel_id);
        }
    }
    if delete_widget {
        if let Some(s) = app.scenes.active_scene_mut() {
            s.remove_widget(&sel_id);
        }
        app.editor.selected_widget_id = None;
        dirty = true;
    }
    if fire_test_alert {
        app.trigger_test_alert(AlertKind::Follow);
    }
    if let Some(act) = pet_action_clicked {
        app.trigger_pet_action(act, None);
    }
    if counter_pulsed {
        app.counter_pulse_at = Some(std::time::Instant::now());
    }
    if dirty {
        app.editor.dirty = true;
    }
}

// ============================================================================
// Floating Live Draw / Telestrator Toolbar (shown above 16:9 Stage when active)
// ============================================================================

const DRAW_SWATCHES: [(&str, &str); 6] = [
    ("#3B82F6", "Cobalt"),
    ("#EF4444", "Red"),
    ("#53FC18", "Kick Green"),
    ("#FACC15", "Yellow"),
    ("#FFFFFF", "White"),
    ("#A855F7", "Purple"),
];

fn draw_toolbar(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    ui.vertical_centered(|ui| {
        egui::Frame::new()
            .fill(p.bg_elevated)
            .stroke(Stroke::new(p.border_w, p.accent.gamma_multiply(0.85)))
            .corner_radius(p.card_radius)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);

                    // 1. Tool selector
                    for tool in DrawTool::all() {
                        if tool_button(ui, tool.label(), app.draw_editor.tool == tool).clicked() {
                            app.draw_editor.tool = tool;
                        }
                    }

                    ui.separator();

                    // 2. 6 crisp color swatches + custom color picker
                    for (hex, tip) in DRAW_SWATCHES {
                        let col = parse_hex_color(hex);
                        let selected = app.draw_editor.color.eq_ignore_ascii_case(hex);
                        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 7.0, col);
                        if selected {
                            ui.painter().circle_stroke(r.center(), 9.0, Stroke::new(1.5_f32, Color32::WHITE));
                        }
                        if resp.on_hover_text(tip).clicked() {
                            app.draw_editor.color = hex.to_string();
                        }
                    }
                    let mut custom_c = parse_hex_color(&app.draw_editor.color);
                    if ui.color_edit_button_srgba(&mut custom_c).changed() {
                        app.draw_editor.color = format!("#{:02X}{:02X}{:02X}", custom_c.r(), custom_c.g(), custom_c.b());
                    }

                    ui.separator();

                    // 3. Thickness selector (Thin 2px / Med 4px / Bold 8px)
                    for (lbl, th) in [("2px", 2.0_f32), ("4px", 4.0_f32), ("8px", 8.0_f32)] {
                        if tool_button(ui, lbl, (app.draw_editor.thickness - th).abs() < 0.5).clicked() {
                            app.draw_editor.thickness = th;
                        }
                    }

                    ui.separator();

                    // 4. Stay vs Auto-Fade (5s)
                    if tool_button(ui, "Stay", !app.draw_editor.auto_fade)
                        .on_hover_text("Keep drawings persistent in the scene")
                        .clicked()
                    {
                        app.draw_editor.auto_fade = false;
                    }
                    if tool_button(ui, "Auto-Fade 5s", app.draw_editor.auto_fade)
                        .on_hover_text("Broadcast telestrator mode: strokes smoothly fade out after 5 seconds")
                        .clicked()
                    {
                        app.draw_editor.auto_fade = true;
                    }

                    if app.draw_editor.tool == DrawTool::QuickText {
                        ui.checkbox(&mut app.draw_editor.text_pill, "Pill");
                    }

                    ui.separator();

                    // 5. Undo / Clear / Save to Scene
                    if tool_button(ui, "Undo", false)
                        .on_hover_text("Undo last stroke (Ctrl+Z)")
                        .clicked()
                    {
                        app.undo_drawing();
                    }
                    if tool_button(ui, "Clear", false)
                        .on_hover_text("Clear all drawings (Ctrl+Shift+X)")
                        .clicked()
                    {
                        app.clear_all_drawings();
                    }
                    if cta_button(ui, "Save to Scene", ACCENT, ACCENT_TEXT, vec2(96.0, 26.0))
                        .on_hover_text("Persist current drawings into scene.json")
                        .clicked()
                    {
                        app.save_drawings_to_scene();
                    }
                });
            });
    });
}

// ============================================================================
// Edge-to-Edge Integrated 34px Stage Control Strip (Zero floating box clutter)
// Left: Edit, Draw, Snap, Preview | Right: Privacy, Mixer, Hide Map, More ▾
// ============================================================================

fn stage_dock_bar(app: &mut StreamOxApp, ui: &mut egui::Ui, is_bottom: bool) {
    let p = palette();
    let full = ui.max_rect();
    let line_y = if is_bottom { full.top() + 0.5 } else { full.bottom() - 0.5 };
    ui.painter().hline((full.left() - 10.0)..=(full.right() + 10.0), line_y, Stroke::new(p.border_w, p.border));

    ui.scope_builder(
        UiBuilder::new().max_rect(full).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;

            let edit_lbl = if app.editor.edit_mode { "Edit" } else { "Locked" };
            if ghost_toggle(ui, edit_lbl, app.editor.edit_mode)
                .on_hover_text("Toggle overlay Edit / Lock mode")
                .clicked()
            {
                app.editor.edit_mode = !app.editor.edit_mode;
                if !app.editor.edit_mode {
                    app.editor.selected_widget_id = None;
                }
            }

            if icons::icon_label_button(ui, Icon::Pen, "Draw", 24.0, app.draw_editor.enabled)
                .on_hover_text("Live Draw / Telestrator Mode (F10)")
                .clicked()
            {
                app.toggle_draw_mode();
            }

            toolbar_divider(ui, 16.0);

            if ghost_toggle(ui, "Snap", app.editor.snap_to_grid)
                .on_hover_text("Snap widgets to 20px grid (hold Alt to bypass)")
                .clicked()
            {
                app.editor.snap_to_grid = !app.editor.snap_to_grid;
            }

            if ghost_toggle(ui, "Preview", app.config.preview_enabled)
                .on_hover_text("Toggle live desktop preview (OFF = Performance Mode)")
                .clicked()
            {
                app.toggle_preview();
            }

            toolbar_divider(ui, 16.0);

            let lang = app.config.language;
            if ghost_toggle(ui, tr(lang, "studio_mode"), app.config.studio_mode_enabled)
                .on_hover_text("Dual Preview / Live Program split stage with Transition button")
                .clicked()
            {
                app.toggle_studio_mode();
            }
        },
    );

    ui.scope_builder(
        UiBuilder::new().max_rect(full).layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;

            // Borderless ghost "More ▾" popover
            let more_lbl = if app.editor.dirty { "More *" } else { "More" };
            let more_pid = ui.make_persistent_id("stage_more_popover");
            let more_resp = icons::dropdown_button(ui, more_lbl, 24.0, app.editor.dirty, false);
            if more_resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(more_pid));
            }
            let lang = app.config.language;
            egui::popup_above_or_below_widget(
                ui,
                more_pid,
                &more_resp,
                if is_bottom { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below },
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(226.0);
                    let vcam_lbl = if app.virtual_cam_active {
                        tr(lang, "stop_virtual_cam")
                    } else {
                        tr(lang, "start_virtual_cam")
                    };
                    if ui.button(vcam_lbl).clicked() {
                        app.toggle_virtual_camera();
                        ui.memory_mut(|m| m.close_popup());
                    }
                    ui.separator();
                    ui.menu_button(format!("{}: {}", tr(lang, "profiles"), app.config.active_profile), |ui| {
                        let names: Vec<String> = app.config.profiles.iter().map(|p| p.name.clone()).collect();
                        for name in names {
                            if ui.selectable_label(app.config.active_profile == name, &name).clicked() {
                                app.apply_profile(&name);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Save Current as New Profile").clicked() {
                            let n = format!("Profile {}", app.config.profiles.len() + 1);
                            app.save_current_as_profile(n);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button(format!("{}: {}", tr(lang, "collections"), app.config.active_collection), |ui| {
                        let cols = app.config.scene_collections.clone();
                        for cname in cols {
                            if ui.selectable_label(app.config.active_collection == cname, &cname).clicked() {
                                app.switch_scene_collection(&cname);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("+ New Collection").clicked() {
                            let n = format!("Collection {}", app.config.scene_collections.len() + 1);
                            app.switch_scene_collection(&n);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button(
                        format!("Transition: {}", app.config.scene_transition_kind.label()),
                        |ui| {
                            for tk in SceneTransitionKind::all() {
                                if ui
                                    .selectable_value(&mut app.config.scene_transition_kind, tk, tk.label())
                                    .changed()
                                {
                                    app.save_config_quiet();
                                    ui.close_menu();
                                }
                            }
                        },
                    );
                    ui.separator();
                    if ui.button(if app.config.soundboard_open { "Hide Soundboard (Blerps)" } else { "Show Soundboard (Blerps)" }).clicked() {
                        app.config.soundboard_open = !app.config.soundboard_open;
                        app.save_config_quiet();
                        ui.memory_mut(|m| m.close_popup());
                    }
                    if ui.button(if app.brb_active { "Disable BRB Overlay" } else { "Enable BRB Overlay" }).clicked() {
                        app.brb_active = !app.brb_active;
                        ui.memory_mut(|m| m.close_popup());
                    }
                    if ui.button(if app.popout { "Close Clean Overlay Window" } else { "Open Clean Overlay Window" }).clicked() {
                        app.popout = !app.popout;
                        ui.memory_mut(|m| m.close_popup());
                    }
                    ui.separator();
                    if ui.button("Export .soxpack Bundle...").clicked() {
                        app.export_soxpack_dialog();
                        ui.memory_mut(|m| m.close_popup());
                    }
                    if ui.button("Import .soxpack Bundle...").clicked() {
                        app.prompt_import_soxpack_dialog();
                        ui.memory_mut(|m| m.close_popup());
                    }
                    ui.separator();
                    if ui.button("Save Scenes (scene.json)").clicked() {
                        app.save_scenes();
                        ui.memory_mut(|m| m.close_popup());
                    }
                },
            );

            toolbar_divider(ui, 16.0);

            if ghost_toggle(
                ui,
                if app.config.irl.map_hidden { "Map Hidden" } else { "Hide Map" },
                app.config.irl.map_hidden,
            )
            .on_hover_text("Instant Anti-Dox IRL Map hide/show toggle")
            .clicked()
            {
                app.config.irl.map_hidden = !app.config.irl.map_hidden;
                app.save_config_quiet();
            }

            if ghost_toggle(ui, "Mixer", app.config.audio_mixer_open)
                .on_hover_text("Toggle Per-App Audio Mixer")
                .clicked()
            {
                app.config.audio_mixer_open = !app.config.audio_mixer_open;
                app.save_config_quiet();
            }

            if ghost_toggle(ui, "Privacy", app.config.privacy_masks_enabled)
                .on_hover_text("Toggle Privacy Masks (F7)")
                .clicked()
            {
                app.toggle_privacy_masks();
            }
        },
    );
}

fn chat_only(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    if app.config.chat_popout_open {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            card_frame().show(ui, |ui| {
                ui.label(bold("Chat is popped out", 15.0, TEXT_PRIMARY));
                ui.label(RichText::new("Running in its own native window for your second monitor.").color(TEXT_MUTED));
                ui.add_space(8.0);
                if cta_button(ui, "Dock Chat Back", ACCENT, ACCENT_TEXT, vec2(140.0, 30.0)).clicked() {
                    app.close_chat_popout();
                }
            });
        });
    } else if !app.config.chat_dock_visible {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            card_frame().show(ui, |ui| {
                ui.label(bold("Chat is hidden", 15.0, TEXT_PRIMARY));
                ui.add_space(8.0);
                if cta_button(ui, "Show Chat", ACCENT, ACCENT_TEXT, vec2(110.0, 30.0)).clicked() {
                    app.toggle_chat_dock();
                }
            });
        });
    } else {
        crate::ui::chat_dock::render_chat_panel(app, ui, "chatonly", false, false, false);
    }
}

fn paint_dashed_rect(painter: &egui::Painter, rect: Rect, dash: f32, gap: f32, stroke: Stroke) {
    let step = dash + gap;
    // Top & bottom
    let mut x = rect.left();
    while x < rect.right() {
        let x2 = (x + dash).min(rect.right());
        painter.line_segment([pos2(x, rect.top()), pos2(x2, rect.top())], stroke);
        painter.line_segment([pos2(x, rect.bottom()), pos2(x2, rect.bottom())], stroke);
        x += step;
    }
    // Left & right
    let mut y = rect.top();
    while y < rect.bottom() {
        let y2 = (y + dash).min(rect.bottom());
        painter.line_segment([pos2(rect.left(), y), pos2(rect.left(), y2)], stroke);
        painter.line_segment([pos2(rect.right(), y), pos2(rect.right(), y2)], stroke);
        y += step;
    }
}

fn empty_stage_link(ui: &mut egui::Ui, label: &str, col_idle: Color32, col_hover: Color32) -> egui::Response {
    let p = palette();
    let font = bold_font(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, p.ctrl_radius, p.bg_hover);
    }
    let fg = if resp.hovered() { col_hover } else { col_idle };
    ui.painter().galley(
        pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp
}

fn render_blank_canvas_state(app: &mut StreamOxApp, ui: &mut egui::Ui, rect: Rect) {
    let p = palette();
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(2), p.bg_base);
    painter.rect_stroke(rect, egui::CornerRadius::same(2), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);

    // Subtle muted 1px dashed 16:9 safe-area frame (Blender / DaVinci Resolve / Zed craft)
    let safe_col = if p.preset == streamox_core::AppThemePreset::Modern {
        Color32::from_rgb(0x1F, 0x1F, 0x26)
    } else {
        p.border
    };
    let inset = (rect.width() * 0.03).clamp(12.0, 28.0);
    paint_dashed_rect(painter, rect.shrink(inset), 6.0, 5.0, Stroke::new(1.0_f32, safe_col));

    let block_r = Rect::from_center_size(rect.center(), vec2(520.0_f32.min(rect.width() - 24.0), 68.0));
    let mut create_first = false;
    let mut do_obs_import = false;
    let mut do_import = false;
    let mut open_packs = false;

    ui.scope_builder(UiBuilder::new().max_rect(block_r), |ui| {
        ui.vertical_centered(|ui| {
            let quiet_col = if p.preset == streamox_core::AppThemePreset::Modern {
                Color32::from_rgb(0x8E, 0x8E, 0x98)
            } else {
                p.text_muted
            };
            let lang = app.config.language;
            ui.label(RichText::new(tr(lang, "no_active_scene")).size(14.0).color(quiet_col));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // Center the understated action link row cleanly
                let est_w = 436.0_f32.min(ui.available_width());
                let lead = ((ui.available_width() - est_w) * 0.5).max(0.0);
                if lead > 1.0 {
                    ui.add_space(lead);
                }
                ui.spacing_mut().item_spacing.x = 2.0;

                if empty_stage_link(ui, tr(lang, "new_scene"), p.accent_hover, p.accent_hover).clicked() {
                    create_first = true;
                }
                toolbar_divider(ui, 13.0);
                if empty_stage_link(ui, "Import from OBS", p.text_muted, p.text_primary).clicked() {
                    do_obs_import = true;
                }
                toolbar_divider(ui, 13.0);
                if empty_stage_link(ui, "Import .soxpack", p.text_muted, p.text_primary).clicked() {
                    do_import = true;
                }
                toolbar_divider(ui, 13.0);
                if empty_stage_link(ui, "Browse Free Packs", p.text_muted, p.text_primary).clicked() {
                    open_packs = true;
                }
            });
        });
    });

    if create_first {
        app.scenes.add_scene("Scene 1");
        app.editor.selected_widget_id = None;
        app.editor.edit_mode = true;
        app.scene_transition_at = Some(std::time::Instant::now());
        app.save_scenes_quiet();
    }
    if do_obs_import {
        app.import_obs_scenes_dialog();
    }
    if do_import {
        app.prompt_import_soxpack_dialog();
    }
    if open_packs {
        app.set_workspace_mode(WorkspaceMode::Marketplace);
    }
}

/// OBS-Grade Context Source Action Bar + Stage Zoom & Fit Controls right under the 16:9 stage.
fn stage_context_and_zoom_bar(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let full = ui.max_rect();

    let sel_info = app.editor.selected_widget_id.clone().and_then(|sid| {
        app.scenes
            .active_scene()
            .and_then(|s| s.find_widget(&sid))
            .map(|w| (sid, w.name.clone(), w.kind.badge_name(), w.filters.len()))
    });

    ui.scope_builder(
        UiBuilder::new().max_rect(full).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some((sid, name, badge, flt_cnt)) = sel_info {
                ui.label(RichText::new(badge).monospace().size(10.0).color(p.accent_hover));
                ui.label(bold(&name, 11.5, p.text_primary));
                toolbar_divider(ui, 13.0);
                if ghost_button(ui, tr(lang, "properties"), app.sidebar_tab == SidebarTab::Inspect).clicked() {
                    app.sidebar_tab = SidebarTab::Inspect;
                }
                let flt_lbl = if flt_cnt > 0 {
                    format!("{} ({flt_cnt})", tr(lang, "filters"))
                } else {
                    tr(lang, "filters").to_string()
                };
                if ghost_toggle(ui, &flt_lbl, flt_cnt > 0).clicked() {
                    app.open_filters_modal(sid.clone());
                }
                if ghost_button(ui, tr(lang, "fit_to_screen"), false)
                    .on_hover_text("Fit selected source to full 1920x1080 canvas (Ctrl+F)")
                    .clicked()
                {
                    app.push_scene_undo();
                    if let Some(s) = app.scenes.active_scene_mut() {
                        if s.fit_widget_to_screen(&sid) {
                            app.editor.dirty = true;
                            app.save_scenes_quiet();
                        }
                    }
                }
                if ghost_button(ui, tr(lang, "reset_transform"), false)
                    .on_hover_text("Reset crop, rotation & flips")
                    .clicked()
                {
                    app.push_scene_undo();
                    if let Some(s) = app.scenes.active_scene_mut() {
                        if s.reset_widget_transform(&sid) {
                            app.editor.dirty = true;
                            app.save_scenes_quiet();
                        }
                    }
                }
            } else {
                ui.label(RichText::new("Alt+Drag edge to crop · Middle-drag / Space+drag to pan when zoomed").size(10.5).color(p.text_dim));
            }
        },
    );

    // Stage Zoom & Fit controls on the right (`- | 100% | + | Fit`)
    ui.scope_builder(
        UiBuilder::new().max_rect(full).layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if ghost_button(ui, "Fit", (app.stage_zoom - 1.0).abs() < 0.02 && app.stage_pan == egui::Vec2::ZERO)
                .on_hover_text("Fit canvas to window (100%)")
                .clicked()
            {
                app.stage_zoom = 1.0;
                app.stage_pan = egui::Vec2::ZERO;
            }
            if ghost_button(ui, "+", false).on_hover_text("Zoom in").clicked() {
                app.stage_zoom = (app.stage_zoom + 0.15).clamp(0.5, 2.5);
            }
            ui.label(
                RichText::new(format!("{:.0}%", app.stage_zoom * 100.0))
                    .monospace()
                    .size(10.5)
                    .color(p.text_muted),
            );
            if ghost_button(ui, "-", false).on_hover_text("Zoom out").clicked() {
                app.stage_zoom = (app.stage_zoom - 0.15).clamp(0.5, 2.5);
                if app.stage_zoom <= 1.01 {
                    app.stage_pan = egui::Vec2::ZERO;
                }
            }
        },
    );
}

fn stage(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let avail = ui.available_rect_before_wrap();
    if app.scenes.is_empty() {
        let rect = fit_16_9(avail.shrink(4.0));
        ui.allocate_rect(rect, Sense::hover());
        render_blank_canvas_state(app, ui, rect);
        return;
    }

    // Studio Mode: Dual Preview (Left) | Transition Controls (Center) | Program Live (Right)
    if app.config.studio_mode_enabled && app.config.workspace_mode == WorkspaceMode::Studio {
        let p = palette();
        let lang = app.config.language;
        let center_w = 132.0;
        let side_w = ((avail.width() - center_w - 16.0) * 0.5).max(160.0);
        let label_h = 20.0;

        let left_area = Rect::from_min_size(avail.min, vec2(side_w, avail.height()));
        let mid_area = Rect::from_min_size(pos2(left_area.right() + 8.0, avail.top()), vec2(center_w, avail.height()));
        let right_area = Rect::from_min_size(pos2(mid_area.right() + 8.0, avail.top()), vec2(side_w, avail.height()));

        // Left header + editable Preview canvas
        ui.painter().text(
            pos2(left_area.center().x, left_area.top() + 8.0),
            Align2::CENTER_CENTER,
            tr(lang, "preview"),
            bold_font(10.5),
            p.accent_hover,
        );
        let prev_rect = fit_16_9(Rect::from_min_max(pos2(left_area.left(), left_area.top() + label_h), left_area.max));
        let prev_sel = app.editor.selected_widget_id.clone();
        let stage_state = app.stage_visual_state();
        if let Some(scene) = app.scenes.active_scene_mut() {
            render_overlay_canvas(
                ui,
                prev_rect,
                scene,
                &mut app.global_draw,
                &mut app.draw_editor,
                &app.overlay_chat,
                &mut app.editor,
                &stage_state,
                &mut app.media_cache,
            );
        }
        if app.editor.selected_widget_id != prev_sel && app.editor.selected_widget_id.is_some() {
            app.sidebar_tab = SidebarTab::Inspect;
        }

        // Center Transition Column
        ui.scope_builder(UiBuilder::new().max_rect(mid_area), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((mid_area.height() * 0.5 - 64.0).max(16.0));
                if cta_button(ui, tr(lang, "transition"), ACCENT, ACCENT_TEXT, vec2(center_w - 8.0, 32.0)).clicked() {
                    app.transition_preview_to_program();
                }
                ui.add_space(10.0);
                egui::ComboBox::from_id_salt("studio_mode_trans")
                    .selected_text(app.config.scene_transition_kind.label())
                    .width(center_w - 10.0)
                    .show_ui(ui, |ui| {
                        for tk in SceneTransitionKind::all() {
                            if ui.selectable_value(&mut app.config.scene_transition_kind, tk, tk.label()).changed() {
                                app.save_config_quiet();
                            }
                        }
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Dur").size(10.5).color(p.text_dim));
                    if ui
                        .add(egui::DragValue::new(&mut app.config.scene_transition_ms).range(50..=1500).suffix(" ms"))
                        .changed()
                    {
                        app.save_config_quiet();
                    }
                });
            });
        });

        // Right header + Program (Live) read-only broadcast canvas
        ui.painter().text(
            pos2(right_area.center().x, right_area.top() + 8.0),
            Align2::CENTER_CENTER,
            tr(lang, "program_live"),
            bold_font(10.5),
            LIVE_RED,
        );
        let prog_rect = fit_16_9(Rect::from_min_max(pos2(right_area.left(), right_area.top() + label_h), right_area.max));
        ui.painter().rect_filled(prog_rect, egui::CornerRadius::same(4), p.bg_base);
        if let Some(tex_id) = stage_state.preview_texture {
            ui.painter().image(tex_id, prog_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let prog_scene = app.program_scene.clone().or_else(|| app.scenes.active_scene().cloned());
        if let Some(ps) = &prog_scene {
            render_clean_surface_with_state(
                ui.ctx(),
                ui.painter(),
                prog_rect,
                ps,
                Some(&app.global_draw),
                &app.overlay_chat,
                &stage_state,
                &mut app.media_cache,
            );
        }
        ui.painter().rect_stroke(prog_rect, egui::CornerRadius::same(4), Stroke::new(1.5_f32, LIVE_RED.gamma_multiply(0.7)), StrokeKind::Inside);
        return;
    }

    // Standard Single-Stage View with Stage Zoom & Middle-Mouse / Space+Drag Panning
    let base_rect = fit_16_9(avail.shrink(4.0));
    let zoom = app.stage_zoom.clamp(0.5, 2.5);
    if zoom > 1.01 {
        let pan_resp = ui.interact(avail, ui.id().with("stage_pan_area"), Sense::drag());
        let middle = ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
        let space = ui.input(|i| i.key_down(egui::Key::Space));
        if pan_resp.dragged() && (middle || space) {
            app.stage_pan += pan_resp.drag_delta();
            let lim_x = base_rect.width() * (zoom - 1.0) * 0.6;
            let lim_y = base_rect.height() * (zoom - 1.0) * 0.6;
            app.stage_pan.x = app.stage_pan.x.clamp(-lim_x, lim_x);
            app.stage_pan.y = app.stage_pan.y.clamp(-lim_y, lim_y);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }
    let rect = Rect::from_center_size(base_rect.center() + app.stage_pan, base_rect.size() * zoom);
    ui.set_clip_rect(avail);

    let prev_sel = app.editor.selected_widget_id.clone();
    let stage_state = app.stage_visual_state();
    if let Some(scene) = app.scenes.active_scene_mut() {
        render_overlay_canvas(
            ui,
            rect,
            scene,
            &mut app.global_draw,
            &mut app.draw_editor,
            &app.overlay_chat,
            &mut app.editor,
            &stage_state,
            &mut app.media_cache,
        );
    }
    // Auto-switch left sidebar to Inspect when clicking a widget on canvas
    if app.editor.selected_widget_id != prev_sel && app.editor.selected_widget_id.is_some() {
        app.sidebar_tab = SidebarTab::Inspect;
    }
}

/// Modal letting the user choose "Merge Scenes" or "Replace Scene Collection" when importing a `.soxpack`.
pub fn show_soxpack_import_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    let Some(path) = app.soxpack_import_pending.clone() else {
        return;
    };
    let fname = path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let mut choice: Option<streamox_overlay::ImportMode> = None;
    let mut cancel = false;

    let frame = egui::Frame::new()
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(18));

    let modal = egui::Modal::new(egui::Id::new("soxpack_import_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(bold("Import .soxpack Bundle", 16.0, TEXT_PRIMARY));
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Unpack '{fname}' into packs/ and remap all local overlay images & alert sounds."
                ))
                .size(12.5)
                .color(TEXT_MUTED),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if cta_button(ui, "Merge Scenes", ACCENT, ACCENT_TEXT, vec2(120.0, 30.0)).clicked() {
                    choice = Some(streamox_overlay::ImportMode::Merge);
                }
                if tool_button(ui, "Replace Collection", false).clicked() {
                    choice = Some(streamox_overlay::ImportMode::Replace);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Cancel", false).clicked() {
                        cancel = true;
                    }
                });
            });
        });
    if modal.should_close() || cancel {
        app.soxpack_import_pending = None;
    } else if let Some(mode) = choice {
        app.finish_import_soxpack(mode);
    }
}

/// Optional separate window with the clean (broadcast-ready) overlay.
pub fn show_popout(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.popout {
        return;
    }
    let stage_state = app.stage_visual_state();
    let mut close = false;
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("overlay_popout"),
        egui::ViewportBuilder::default()
            .with_title("StreamOx Overlay")
            .with_icon(std::sync::Arc::new(logo::build_window_icon()))
            .with_inner_size([960.0, 540.0]),
        |ctx, _class| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::from_rgb(0, 0, 0)))
                .show(ctx, |ui| {
                    let rect = fit_16_9(ui.max_rect());
                    if let Some(scene) = app.scenes.active_scene() {
                        render_clean_surface_with_state(
                            ctx,
                            ui.painter(),
                            rect,
                            scene,
                            Some(&app.global_draw),
                            &app.overlay_chat,
                            &stage_state,
                            &mut app.media_cache,
                        );
                    }
                });
            if ctx.input(|i| i.viewport().close_requested()) {
                close = true;
            }
        },
    );
    if close {
        app.popout = false;
    }
}
