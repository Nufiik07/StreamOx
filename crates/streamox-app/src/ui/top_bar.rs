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
use streamox_core::{tr, AppThemePreset, StreamState, WorkspaceMode};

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

/// Compact pill status badge (used by Classic Easy Mode & Pop-out Chat strip).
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

/// Ultra-clean flat inline status readout for the 38px Top Bar (`● OFFLINE` or `● LIVE 01:12:04`).
fn inline_status_indicator(app: &StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let t = ui.input(|i| i.time) as f32;
    let pulse = 0.55 + 0.45 * (t * 4.0).sin().abs();
    let live = matches!(app.state, StreamState::Live { .. });
    let reconnecting = matches!(app.state, StreamState::Reconnecting { .. });

    let (col, label) = match &app.state {
        StreamState::Live { test_mode: false } => (LIVE_RED, "LIVE"),
        StreamState::Live { test_mode: true } => (AMBER, "TEST"),
        StreamState::Reconnecting { .. } => (AMBER, "RECONNECT"),
        StreamState::Starting => (AMBER, "STARTING"),
        StreamState::Stopping => (AMBER, "STOPPING"),
        StreamState::Error(_) => (LIVE_RED, "ERROR"),
        StreamState::Offline => (p.text_dim, "OFFLINE"),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (dr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
        let dot_col = if live || reconnecting { col.gamma_multiply(pulse) } else { col };
        ui.painter().circle_filled(dr.center(), 3.0, dot_col);
        ui.label(bold(label, 11.0, if live || reconnecting { col } else { p.text_dim }));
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

    // 4. Performance Sleep Mode (F12) moon icon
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

    toolbar_divider(ui, 16.0);

    // 2. Primary Go Live / End Stream CTA (ONLY solid accent-filled button in the top bar!)
    let lang = app.config.language;
    match app.state.clone() {
        StreamState::Offline | StreamState::Error(_) => {
            if cta_button(ui, tr(lang, "go_live"), ACCENT, ACCENT_TEXT, vec2(78.0, 26.0)).clicked() {
                app.request_start_stream();
            }
        }
        StreamState::Starting | StreamState::Live { .. } | StreamState::Reconnecting { .. } => {
            if cta_button(ui, tr(lang, "end_stream"), LIVE_RED, Color32::WHITE, vec2(88.0, 26.0)).clicked() {
                app.stop_stream();
            }
        }
        StreamState::Stopping => {
            ui.add_enabled(false, egui::Button::new("Stopping...").min_size(vec2(84.0, 26.0)));
        }
    }

    // 1. Compact Rec button
    rec_button(app, ui);

    // Conditional subtle Skip TTS button only while TTS is actively speaking
    if app.tts.is_speaking() {
        if ghost_toggle(ui, "Skip TTS", true)
            .on_hover_text("Skip currently speaking TTS message")
            .clicked()
        {
            app.tts.skip_current();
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
                    let lang = app.config.language;
                    let studio_on = app.config.workspace_mode == WorkspaceMode::Studio;
                    if ui
                        .add(
                            egui::Button::new(bold(tr(lang, "studio"), 15.0, if studio_on { p.accent_text } else { p.text_primary }))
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
                            egui::Button::new(bold(tr(lang, "settings"), 15.0, p.text_primary))
                                .fill(p.bg_surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(96.0, 34.0)),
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
                    let lang = app.config.language;
                    match app.state.clone() {
                        StreamState::Offline | StreamState::Error(_) => {
                            if cta_button(ui, tr(lang, "start_streaming"), ACCENT, ACCENT_TEXT, vec2(158.0, 38.0)).clicked() {
                                app.request_start_stream();
                            }
                        }
                        StreamState::Starting | StreamState::Live { .. } | StreamState::Reconnecting { .. } => {
                            if cta_button(ui, tr(lang, "stop_streaming"), LIVE_RED, Color32::WHITE, vec2(158.0, 38.0)).clicked() {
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
    let divider = hairline_border(&p);

    egui::TopBottomPanel::top("top_bar")
        .exact_height(38.0)
        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(12, 0)))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let right_reserve = 286.0_f32.min(full.width() * 0.48);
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
                        ui.label(bold(brand.prefix, 14.5, p.text_primary));
                        ui.label(bold(brand.suffix, 14.5, p.accent));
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
