//! Far-Left 44px Pro Desktop Activity Rail (Zed / DaVinci Resolve / Blender style).
//! Top group: 5 Workspace icons with 2px left active indicator bar.
//! Bottom group: 5 Utility icons (IRL Mode, Mobile Remote, Ghost HUD, Theme, Settings)
//! with subtle status dots and clean popovers.

use crate::app::{SettingsTab, StreamOxApp};
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Color32, Layout, Margin, Rect, Response, Sense, Stroke, Ui,
};
use streamox_core::{AppThemePreset, GhostHudCorner, LayoutPreset, WorkspaceMode};

fn rail_workspace_btn(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    tooltip: &str,
    rail_left_x: f32,
) -> Response {
    let p = palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let hovered = resp.hovered();

    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, p.ctrl_radius, active_neutral_bg(&p));
        // Crisp 2px active indicator bar flush on the left edge of the rail
        let bar = Rect::from_min_max(
            pos2(rail_left_x, rect.top() + 7.0),
            pos2(rail_left_x + 2.0, rect.bottom() - 7.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::ZERO, p.accent);
    } else if hovered {
        painter.rect_filled(rect, p.ctrl_radius, p.bg_hover);
    }

    let fg = if active || hovered {
        p.text_primary
    } else {
        p.text_muted
    };
    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    icons::paint_icon(painter, icon_rect, icon, fg);
    resp.on_hover_text(tooltip)
}

fn rail_utility_btn(
    ui: &mut Ui,
    icon: Icon,
    open_or_active: bool,
    running_dot: Option<Color32>,
    tooltip: &str,
) -> Response {
    let p = palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let hovered = resp.hovered();

    let painter = ui.painter();
    if open_or_active {
        painter.rect_filled(rect, p.ctrl_radius, active_neutral_bg(&p));
    } else if hovered {
        painter.rect_filled(rect, p.ctrl_radius, p.bg_hover);
    }

    let fg = if open_or_active || hovered {
        p.text_primary
    } else {
        p.text_muted
    };
    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    icons::paint_icon(painter, icon_rect, icon, fg);

    if let Some(dot_col) = running_dot {
        painter.circle_filled(pos2(rect.right() - 6.0, rect.top() + 6.0), 2.5, dot_col);
    }
    resp.on_hover_text(tooltip)
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    // Classic Easy Mode (`Old`) keeps its simplified beginner top bar without a rail
    if app.config.theme_preset == AppThemePreset::Old {
        return;
    }

    let p = palette();
    let bg = rail_bg(&p);
    let divider = hairline_border(&p);

    egui::SidePanel::left("activity_rail")
        .exact_width(44.0)
        .resizable(false)
        .frame(egui::Frame::new().fill(bg).inner_margin(Margin::symmetric(0, 8)))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let rail_left_x = full.left();

            // Top group: Workspaces (localized across all 26 languages)
            let lang = app.config.language;
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let modes: [(WorkspaceMode, Icon, &str); 5] = [
                    (WorkspaceMode::Studio, Icon::Studio, crate::i18n::t(lang, crate::i18n::TextKey::Studio)),
                    (WorkspaceMode::Dashboard, Icon::Dashboard, crate::i18n::t(lang, crate::i18n::TextKey::Dashboard)),
                    (WorkspaceMode::Marketplace, Icon::Marketplace, crate::i18n::t(lang, crate::i18n::TextKey::Marketplace)),
                    (WorkspaceMode::Monitor, Icon::Monitor, crate::i18n::t(lang, crate::i18n::TextKey::Monitor)),
                    (WorkspaceMode::ChatOnly, Icon::ChatBubble, crate::i18n::t(lang, crate::i18n::TextKey::ChatOnly)),
                ];
                for (mode, icon, tip) in modes {
                    let active = app.config.workspace_mode == mode;
                    if rail_workspace_btn(ui, icon, active, tip, rail_left_x).clicked() && !active {
                        app.set_workspace_mode(mode);
                    }
                }
            });

            // Bottom group: Utilities (rendered bottom-up so visual order top->bottom is:
            // IRL Mode, Mobile Remote, Ghost HUD, Theme, Settings)
            let hud_pid = ui.make_persistent_id("rail_hud_popover");
            let theme_pid = ui.make_persistent_id("rail_theme_popover");
            let mut hud_btn_resp: Option<Response> = None;
            let mut theme_btn_resp: Option<Response> = None;

            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;

                // 5. Settings (bottom-most)
                let settings_open = app.draft.is_some();
                if rail_utility_btn(
                    ui,
                    Icon::SettingsGear,
                    settings_open,
                    None,
                    crate::i18n::t(lang, crate::i18n::TextKey::Settings),
                )
                .clicked()
                {
                    app.open_settings();
                }

                // 4b. Achievements trophy button
                let ach_tip = format!(
                    "{} ({}/{})",
                    crate::i18n::tr(lang, "achievements_title"),
                    app.achievements.unlocked_count(),
                    streamox_core::AchievementsState::TOTAL_COUNT,
                );
                if rail_utility_btn(
                    ui,
                    Icon::Trophy,
                    app.achievements_ui.open,
                    None,
                    &ach_tip,
                )
                .clicked()
                {
                    app.achievements_ui.open = !app.achievements_ui.open;
                }

                // 4. Theme switcher popover
                let theme_open = ui.memory(|m| m.is_popup_open(theme_pid));
                let tresp = rail_utility_btn(
                    ui,
                    Icon::ThemePalette,
                    theme_open,
                    None,
                    &format!("Theme: {} — Switch App Theme & Layout", app.config.theme_preset.short_label()),
                );
                if tresp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(theme_pid));
                }
                theme_btn_resp = Some(tresp);

                // 3. Ghost HUD popover
                let hud_open = ui.memory(|m| m.is_popup_open(hud_pid));
                let hud_dot = app.config.ghost_hud_enabled.then_some(p.accent);
                let hresp = rail_utility_btn(
                    ui,
                    Icon::GhostHud,
                    hud_open,
                    hud_dot,
                    if app.config.ghost_hud_enabled {
                        "Ghost HUD (Active) — Click to configure or lock (F9)"
                    } else {
                        "Ghost HUD — 1-Monitor Invisible Game Overlay"
                    },
                );
                if hresp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(hud_pid));
                }
                hud_btn_resp = Some(hresp);

                // 2. Mobile Remote
                let rem_running = app.remote_server.is_some();
                let rem_dot = rem_running.then_some(EMERALD);
                if rail_utility_btn(
                    ui,
                    Icon::MobileRemote,
                    app.remote_modal_open,
                    rem_dot,
                    if rem_running {
                        "Mobile Remote (Server Running) — QR Code & Chrome Bridge"
                    } else {
                        "Mobile Remote — QR Deck & Chrome Extension Bridge"
                    },
                )
                .clicked()
                {
                    app.remote_modal_open = !app.remote_modal_open;
                }

                // 1. IRL Mode
                let irl_live = app.irl_ingest.is_running() || app.irl_telemetry.connected;
                let irl_dot = if app.irl_telemetry.connected {
                    Some(EMERALD)
                } else if app.irl_ingest.is_running() {
                    Some(AMBER)
                } else {
                    None
                };
                if rail_utility_btn(
                    ui,
                    Icon::IrlSignal,
                    app.irl_modal_open,
                    irl_dot,
                    if irl_live {
                        "IRL Mode (Active) — SRT Ingest & Disconnect Protection"
                    } else {
                        "IRL Mode — Home-PC Phone Camera Ingest"
                    },
                )
                .clicked()
                {
                    app.irl_modal_open = !app.irl_modal_open;
                }

                // 0b. Pro Chat Bot & AutoMod shortcut
                let bot_dot = app.bot_config.enabled.then_some(EMERALD);
                if rail_utility_btn(
                    ui,
                    Icon::Bot,
                    app.bot_panel_open && app.config.workspace_mode == WorkspaceMode::Dashboard,
                    bot_dot,
                    "Pro Chat Bot & AutoMod — Commands, Timers, Anti-Raid Shield",
                )
                .clicked()
                {
                    app.bot_panel_open = true;
                    app.set_workspace_mode(WorkspaceMode::Dashboard);
                }

                // 0. AI Director (Ctrl+K) & MCP Status
                let mcp_dot = (app.config.mcp_enabled && app.remote_server.is_some()).then_some(p.accent);
                if rail_utility_btn(
                    ui,
                    Icon::AiSparkle,
                    app.ai_director.open,
                    mcp_dot,
                    "AI Director (Ctrl+K) — Natural Language Scene & Audio Control (MCP)",
                )
                .clicked()
                {
                    app.ai_director.open = !app.ai_director.open;
                    if app.ai_director.open {
                        app.ai_director.focus_input = true;
                    }
                }
            });

            // Theme Popover (opens cleanly above the bottom rail button)
            if let Some(tresp) = theme_btn_resp {
                let ctx_clone = ui.ctx().clone();
                egui::popup_above_or_below_widget(
                    ui,
                    theme_pid,
                    &tresp,
                    egui::AboveOrBelow::Above,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(196.0);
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
            }

            // Ghost HUD Popover (opens cleanly above the bottom rail button)
            if let Some(hresp) = hud_btn_resp {
                egui::popup_above_or_below_widget(
                    ui,
                    hud_pid,
                    &hresp,
                    egui::AboveOrBelow::Above,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(256.0);
                        let mut dirty = false;
                        ui.horizontal(|ui| {
                            ui.label(bold("1-Monitor Ghost HUD", 12.5, p.text_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, &mut app.config.ghost_hud_enabled).changed() {
                                    app.ghost_hud_applied_lock = None;
                                    dirty = true;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        let lock_lbl = if app.config.ghost_hud_locked {
                            "Unlock Position (F9)"
                        } else {
                            "Lock Click-Through (F9)"
                        };
                        if ghost_toggle(ui, lock_lbl, !app.config.ghost_hud_locked).clicked() {
                            app.config.ghost_hud_locked = !app.config.ghost_hud_locked;
                            app.ghost_hud_applied_lock = None;
                            dirty = true;
                        }
                        ui.separator();
                        ui.label(bold("QUICK SNAP", 10.0, p.text_dim));
                        ui.horizontal_wrapped(|ui| {
                            for c in GhostHudCorner::snap_presets() {
                                if ghost_toggle(ui, c.label(), app.config.ghost_hud_corner == c).clicked() {
                                    app.snap_ghost_hud_to_corner(c);
                                    dirty = true;
                                }
                            }
                        });
                        ui.separator();
                        ui.label(bold("ELEMENTS", 10.0, p.text_dim));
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
            }

            // Crisp 1px right divider spanning full height
            let x = full.right() - 0.5;
            ui.painter().vline(x, (full.top() - 8.0)..=(full.bottom() + 8.0), Stroke::new(p.border_w, divider));
        });
}
