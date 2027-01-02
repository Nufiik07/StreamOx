use crate::app::{ChatPlatformFilter, StreamOxApp};
use crate::chat_pacing::{ChatFilterTab, DisplayChatEntry};
use crate::icons::{self, Icon};
use crate::logo;
use crate::theme::*;
use crate::ui::chat_badges::{paint_platform_logo, paint_role_badge};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, Rect, RichText, Sense,
    Stroke, TextWrapMode, UiBuilder,
};
use std::time::Instant;
use crate::i18n::tr;
use streamox_core::{
    match_kick_sub_badge, AppThemePreset, ChatBadge, ChatDockPosition, ChatHighlightKind,
    ChatLineDensity, ChatPaceMode, ChatPlatform, ModAction, StreamEvent, StreamState,
    TwitchConnectionState, WorkspaceMode,
};
use streamox_emotes::{tokenize_message, EmoteSpan};
use streamox_overlay::{ensure_readable_on_dark, fallback_user_color, parse_hex_color};

fn combined_connection_status(
    twitch: &TwitchConnectionState,
    kick: &TwitchConnectionState,
    youtube: &TwitchConnectionState,
    has_twitch: bool,
    has_kick: bool,
    has_youtube: bool,
) -> (Color32, String) {
    let fmt_one = |plat: &str, s: &TwitchConnectionState| -> String {
        match s {
            TwitchConnectionState::Connected { authenticated: true, channel } => {
                format!("{plat}: connected (#{channel}, auth)")
            }
            TwitchConnectionState::Connected { authenticated: false, channel } => {
                format!("{plat}: connected ({channel}, read-only)")
            }
            TwitchConnectionState::Connecting => format!("{plat}: connecting..."),
            TwitchConnectionState::Reconnecting { attempt } => {
                format!("{plat}: reconnecting (try {attempt})")
            }
            TwitchConnectionState::Disconnected => format!("{plat}: disconnected"),
        }
    };

    let any_live = matches!(twitch, TwitchConnectionState::Connected { .. })
        || matches!(kick, TwitchConnectionState::Connected { .. })
        || matches!(youtube, TwitchConnectionState::Connected { .. });
    let any_conn = matches!(
        twitch,
        TwitchConnectionState::Connecting | TwitchConnectionState::Reconnecting { .. }
    ) || matches!(
        kick,
        TwitchConnectionState::Connecting | TwitchConnectionState::Reconnecting { .. }
    ) || matches!(
        youtube,
        TwitchConnectionState::Connecting | TwitchConnectionState::Reconnecting { .. }
    );

    let dot = if any_live {
        EMERALD
    } else if any_conn {
        AMBER
    } else {
        TEXT_DIM
    };

    let mut parts = Vec::new();
    if has_twitch {
        parts.push(fmt_one("Twitch", twitch));
    }
    if has_kick {
        parts.push(fmt_one("Kick", kick));
    }
    if has_youtube {
        parts.push(fmt_one("YouTube", youtube));
    }
    let tip = if parts.is_empty() {
        "Disconnected — configure Twitch, Kick or YouTube in Settings -> Account & Platforms".to_string()
    } else {
        parts.join("\n")
    };
    (dot, tip)
}

fn format_rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn color32_to_rgb(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}

/// Docked chat panel placed on Right, Left, or Bottom according to `config.layout.chat_position`.
pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if app.config.workspace_mode == WorkspaceMode::ChatOnly
        || !app.config.chat_dock_visible
        || app.config.chat_popout_open
    {
        return;
    }
    let pos = app.config.layout.chat_position;
    if matches!(pos, ChatDockPosition::Hidden | ChatDockPosition::Floating) {
        return;
    }
    let p = palette();
    let is_obs_classic = app.config.theme_preset == streamox_core::AppThemePreset::Old;
    let lang = app.config.language;

    if is_obs_classic {
        let outer_margin = match pos {
            ChatDockPosition::Right => Margin { left: 0, right: 4, top: 4, bottom: 4 },
            ChatDockPosition::Left => Margin { left: 4, right: 0, top: 4, bottom: 4 },
            ChatDockPosition::Bottom => Margin { left: 4, right: 4, top: 0, bottom: 4 },
            _ => Margin::same(4),
        };
        let obs_outer = egui::Frame::new().fill(YAMI_CANVAS).inner_margin(outer_margin);
        let mut undock = false;
        let mut close = false;
        match pos {
            ChatDockPosition::Right => {
                let resp = egui::SidePanel::right("chat_dock_right")
                    .default_width(app.config.layout.chat_width.clamp(240.0, 560.0))
                    .min_width(240.0)
                    .max_width(560.0)
                    .frame(obs_outer)
                    .show_separator_line(false)
                    .show(ctx, |ui| {
                        let avail = ui.available_size();
                        let (u, c) = obs32_dock_chrome(ui, tr(lang, "streamox_chat"), avail.x, avail.y, |ui, bw, bh| {
                            egui::Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                                ui.set_min_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                ui.set_max_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                render_chat_panel(app, ui, "dock", false, false, true);
                            });
                        });
                        undock = u;
                        close = c;
                    });
                let w = resp.response.rect.width();
                if (w - app.config.layout.chat_width).abs() > 4.0 && w >= 240.0 {
                    app.config.layout.chat_width = w;
                }
            }
            ChatDockPosition::Left => {
                let resp = egui::SidePanel::left("chat_dock_left")
                    .default_width(app.config.layout.chat_width.clamp(240.0, 560.0))
                    .min_width(240.0)
                    .max_width(560.0)
                    .frame(obs_outer)
                    .show_separator_line(false)
                    .show(ctx, |ui| {
                        let avail = ui.available_size();
                        let (u, c) = obs32_dock_chrome(ui, tr(lang, "streamox_chat"), avail.x, avail.y, |ui, bw, bh| {
                            egui::Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                                ui.set_min_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                ui.set_max_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                render_chat_panel(app, ui, "dock", false, false, true);
                            });
                        });
                        undock = u;
                        close = c;
                    });
                let w = resp.response.rect.width();
                if (w - app.config.layout.chat_width).abs() > 4.0 && w >= 240.0 {
                    app.config.layout.chat_width = w;
                }
            }
            ChatDockPosition::Bottom => {
                let resp = egui::TopBottomPanel::bottom("chat_dock_bottom")
                    .resizable(true)
                    .default_height(app.config.layout.chat_height.clamp(140.0, 380.0))
                    .min_height(140.0)
                    .max_height(380.0)
                    .frame(obs_outer)
                    .show_separator_line(false)
                    .show(ctx, |ui| {
                        let avail = ui.available_size();
                        let (u, c) = obs32_dock_chrome(ui, tr(lang, "streamox_chat"), avail.x, avail.y, |ui, bw, bh| {
                            egui::Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                                ui.set_min_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                ui.set_max_size(vec2((bw - 16.0).max(100.0), (bh - 12.0).max(80.0)));
                                render_chat_panel(app, ui, "dock", false, false, true);
                            });
                        });
                        undock = u;
                        close = c;
                    });
                let h = resp.response.rect.height();
                if (h - app.config.layout.chat_height).abs() > 4.0 && h >= 140.0 {
                    app.config.layout.chat_height = h;
                }
            }
            ChatDockPosition::Hidden | ChatDockPosition::Floating => {}
        }
        if undock {
            app.open_chat_popout();
        } else if close {
            app.toggle_chat_dock();
        }
        return;
    }

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .inner_margin(Margin::symmetric(10, 8));

    match pos {
        ChatDockPosition::Right => {
            let resp = egui::SidePanel::right("chat_dock_right")
                .default_width(app.config.layout.chat_width.clamp(240.0, 560.0))
                .min_width(240.0)
                .max_width(560.0)
                .frame(frame)
                .show_separator_line(false)
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().vline(
                        r.left() - 9.5,
                        (r.top() - 8.0)..=(r.bottom() + 8.0),
                        Stroke::new(1.0_f32, hairline_border(&p)),
                    );
                    render_chat_panel(app, ui, "dock", false, false, true);
                });
            let w = resp.response.rect.width();
            if (w - app.config.layout.chat_width).abs() > 4.0 && w >= 240.0 {
                app.config.layout.chat_width = w;
            }
        }
        ChatDockPosition::Left => {
            let resp = egui::SidePanel::left("chat_dock_left")
                .default_width(app.config.layout.chat_width.clamp(240.0, 560.0))
                .min_width(240.0)
                .max_width(560.0)
                .frame(frame)
                .show_separator_line(false)
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().vline(
                        r.right() + 9.5,
                        (r.top() - 8.0)..=(r.bottom() + 8.0),
                        Stroke::new(1.0_f32, hairline_border(&p)),
                    );
                    render_chat_panel(app, ui, "dock", false, false, true);
                });
            let w = resp.response.rect.width();
            if (w - app.config.layout.chat_width).abs() > 4.0 && w >= 240.0 {
                app.config.layout.chat_width = w;
            }
        }
        ChatDockPosition::Bottom => {
            let resp = egui::TopBottomPanel::bottom("chat_dock_bottom")
                .resizable(true)
                .default_height(app.config.layout.chat_height.clamp(140.0, 380.0))
                .min_height(140.0)
                .max_height(380.0)
                .frame(frame)
                .show_separator_line(false)
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().hline(
                        (r.left() - 10.0)..=(r.right() + 10.0),
                        r.top() - 7.5,
                        Stroke::new(1.0_f32, hairline_border(&p)),
                    );
                    render_chat_panel(app, ui, "dock", false, false, true);
                });
            let h = resp.response.rect.height();
            if (h - app.config.layout.chat_height).abs() > 4.0 && h >= 140.0 {
                app.config.layout.chat_height = h;
            }
        }
        ChatDockPosition::Floating | ChatDockPosition::Hidden => {}
    }
}

/// Shared Kick/Cobalt-style chat panel with badges, 1-click moderation, smart auto-scroll & composer.
pub fn render_chat_panel(
    app: &mut StreamOxApp,
    ui: &mut egui::Ui,
    salt: &str,
    in_popout: bool,
    compact: bool,
    show_collapse: bool,
) {
    let mut view = if in_popout { app.popout_chat_view.clone() } else { app.chat_view.clone() };
    let show_ts = app.config.chat_show_timestamps;
    let can_mod = app.config.has_twitch_auth();
    let lang = app.config.language;
    let (mut do_popout, mut do_ts, mut do_pause, mut do_clear, mut do_collapse, mut do_settings) =
        (false, false, false, false, false, false);
    let mut cfg_dirty = false;
    let mut do_jump_live = false;
    let mut pin_entry: Option<DisplayChatEntry> = None;
    let mut dismiss_pin = false;
    let mut set_chat_pos: Option<ChatDockPosition> = None;
    let mut send_text: Option<String> = None;
    let mut mod_to_run: Option<ModAction> = None;
    let mut test_hl_kind: Option<ChatHighlightKind> = None;
    let p = palette();

    // ---- header (zero-overlap two-zone layout) ----
    if !compact {
        let header_h = 30.0;
        let (header_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), header_h), Sense::hover());

        let btn_count = 6 + usize::from(!in_popout) * 2 + usize::from(show_collapse);
        let buttons_w = (btn_count as f32) * 26.0 + 18.0;
        let right_rect = Rect::from_min_max(
            pos2((header_rect.right() - buttons_w).max(header_rect.left()), header_rect.top()),
            header_rect.max,
        );
        let left_rect = Rect::from_min_max(
            header_rect.min,
            pos2((right_rect.left() - 8.0).max(header_rect.left()), header_rect.bottom()),
        );

        ui.scope_builder(
            UiBuilder::new().max_rect(right_rect).layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if show_collapse
                    && icons::icon_button(ui, Icon::ChevronRight, 23.0, false, "Hide chat panel").clicked()
                {
                    do_collapse = true;
                }
                if icons::icon_button_tinted(ui, Icon::Trash, 23.0, p.text_muted, LIVE_RED, "Clear chat").clicked() {
                    do_clear = true;
                }
                let is_manual_paused = app.chat_pacer.manual_paused || view.paused;
                if icons::icon_button(
                    ui,
                    if is_manual_paused { Icon::Play } else { Icon::Pause },
                    23.0,
                    is_manual_paused,
                    if is_manual_paused { "Resume chat (Ctrl+Shift+P)" } else { "Pause chat (Ctrl+Shift+P)" },
                )
                .clicked()
                {
                    do_pause = true;
                }
                if icons::icon_button(ui, Icon::Clock, 23.0, show_ts, "Toggle timestamps").clicked() {
                    do_ts = true;
                }

                // Highlights & Ping Chimes configuration popover
                let hl_pid = ui.make_persistent_id((salt, "chat_highlights_pop"));
                let hl_any_on = ChatHighlightKind::ALL
                    .iter()
                    .any(|&k| app.config.chat_highlights.rule(k).enabled);
                let hl_resp = icons::icon_button(
                    ui,
                    Icon::Bell,
                    23.0,
                    hl_any_on,
                    tr(lang, "chat_highlights_title"),
                );
                if hl_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(hl_pid));
                }
                egui::popup_below_widget(
                    ui,
                    hl_pid,
                    &hl_resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(310.0);
                        ui.set_max_width(340.0);
                        section_label(ui, tr(lang, "chat_highlights_title"));
                        ui.add_space(4.0);
                        cfg_dirty |= ui
                            .checkbox(
                                &mut app.config.chat_highlights.show_highlights_on_overlay,
                                tr(lang, "chat_hl_show_overlay"),
                            )
                            .changed();
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt((salt, "hl_rules_scroll"))
                            .max_height(330.0)
                            .show(ui, |ui| {
                                for kind in ChatHighlightKind::ALL {
                                    let rule = app.config.chat_highlights.rule_mut(kind);
                                    egui::Frame::new()
                                        .fill(p.bg_surface)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(p.ctrl_radius)
                                        .inner_margin(Margin::symmetric(8, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                cfg_dirty |= ui.checkbox(&mut rule.enabled, bold(kind.default_label(), 11.5, p.text_primary)).changed();
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if ghost_button(ui, tr(lang, "chat_hl_test_ping"), false).clicked() {
                                                        test_hl_kind = Some(kind);
                                                    }
                                                    let mut rgb = color32_to_rgb(parse_hex_color(&rule.color_hex));
                                                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                                                        rule.color_hex = format_rgb_hex(rgb);
                                                        cfg_dirty = true;
                                                    }
                                                });
                                            });
                                            if rule.enabled {
                                                ui.add_space(3.0);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new(tr(lang, "chat_hl_pulse")).size(10.5).color(p.text_muted));
                                                    cfg_dirty |= ui
                                                        .add(egui::Slider::new(&mut rule.pulse_secs, 0.0..=15.0).step_by(0.5).suffix("s"))
                                                        .changed();
                                                });
                                                ui.horizontal(|ui| {
                                                    cfg_dirty |= ui.checkbox(&mut rule.ping_enabled, tr(lang, "chat_hl_ping")).changed();
                                                    if rule.ping_enabled {
                                                        let mut vol_pct = (rule.ping_volume * 100.0).round() as u32;
                                                        if ui.add(egui::Slider::new(&mut vol_pct, 0..=100).suffix("%")).changed() {
                                                            rule.ping_volume = (vol_pct as f32) / 100.0;
                                                            cfg_dirty = true;
                                                        }
                                                    }
                                                });
                                                if rule.ping_enabled {
                                                    ui.horizontal(|ui| {
                                                        let wav_lbl = if rule.custom_wav_path.trim().is_empty() {
                                                            "Built-in Chime".to_string()
                                                        } else {
                                                            std::path::Path::new(&rule.custom_wav_path)
                                                                .file_name()
                                                                .and_then(|s| s.to_str())
                                                                .unwrap_or("Custom WAV")
                                                                .to_string()
                                                        };
                                                        ui.label(RichText::new(wav_lbl).size(10.0).color(p.text_dim));
                                                        if ghost_button(ui, "WAV...", false).clicked() {
                                                            if let Some(path) = rfd::FileDialog::new()
                                                                .add_filter("Audio", &["wav", "mp3", "ogg"])
                                                                .pick_file()
                                                            {
                                                                rule.custom_wav_path = path.to_string_lossy().to_string();
                                                                cfg_dirty = true;
                                                            }
                                                        }
                                                        if !rule.custom_wav_path.trim().is_empty()
                                                            && ghost_button(ui, "×", false).clicked()
                                                        {
                                                            rule.custom_wav_path.clear();
                                                            cfg_dirty = true;
                                                        }
                                                    });
                                                }
                                            }
                                        });
                                    ui.add_space(4.0);
                                }
                            });
                    },
                );

                // `Aa` Chat Display Settings popover (font size, density, zebra, focus mode, unread line)
                let aa_pid = ui.make_persistent_id((salt, "chat_display_pop"));
                let aa_resp = ghost_button(ui, "Aa", false).on_hover_text(tr(lang, "chat_display"));
                if aa_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(aa_pid));
                }
                egui::popup_below_widget(
                    ui,
                    aa_pid,
                    &aa_resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(230.0);
                        section_label(ui, tr(lang, "chat_display"));
                        ui.add_space(4.0);
                        let r = &mut app.config.chat_readability;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Font Size").size(11.5).color(p.text_muted));
                            cfg_dirty |= ui.add(egui::Slider::new(&mut r.font_size, 12.0..=24.0).step_by(0.5).suffix("px")).changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Density").size(11.5).color(p.text_muted));
                            for d in ChatLineDensity::all() {
                                if tool_button(ui, d.label(), r.line_density == d).clicked() {
                                    r.line_density = d;
                                    cfg_dirty = true;
                                }
                            }
                        });
                        cfg_dirty |= ui.checkbox(&mut r.zebra_rows, "Alternating row shading").changed();
                        cfg_dirty |= ui.checkbox(&mut r.focus_hide_badges, "Focus mode: hide badges").changed();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Max emotes/line").size(11.5).color(p.text_muted));
                            cfg_dirty |= ui.add(egui::DragValue::new(&mut r.focus_max_emotes).range(0..=8)).changed();
                            ui.label(RichText::new("(0=all)").size(10.0).color(p.text_dim));
                        });
                        cfg_dirty |= ui.checkbox(&mut r.show_unread_marker, "Unread marker line").changed();
                    },
                );

                // Reading Speed / Slow-Read popover (`Live` / `Smooth` / `Chill` / `Custom`)
                let spd_pid = ui.make_persistent_id((salt, "chat_speed_pop"));
                let spd_active = app.config.chat_readability.pace_mode != ChatPaceMode::Live;
                let spd_lbl = match app.config.chat_readability.pace_mode {
                    ChatPaceMode::Live => "Live",
                    ChatPaceMode::Smooth => "400ms",
                    ChatPaceMode::Chill => "900ms",
                    ChatPaceMode::Custom => "Slow",
                };
                let spd_resp = ghost_button(ui, spd_lbl, spd_active).on_hover_text(tr(lang, "chat_speed"));
                if spd_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(spd_pid));
                }
                egui::popup_below_widget(
                    ui,
                    spd_pid,
                    &spd_resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(220.0);
                        section_label(ui, tr(lang, "chat_speed"));
                        ui.label(
                            RichText::new("Visual reading pace only — Bot, AutoMod & Giveaways stay 0ms real-time.")
                                .size(10.5)
                                .color(p.text_dim),
                        );
                        ui.add_space(4.0);
                        let r = &mut app.config.chat_readability;
                        for pm in ChatPaceMode::all() {
                            if ui.selectable_label(r.pace_mode == pm, pm.label()).clicked() {
                                r.pace_mode = pm;
                                cfg_dirty = true;
                            }
                        }
                        if r.pace_mode == ChatPaceMode::Custom {
                            cfg_dirty |= ui
                                .add(egui::Slider::new(&mut r.custom_pace_ms, 100..=2500).suffix(" ms"))
                                .changed();
                        }
                        ui.separator();
                        cfg_dirty |= ui.checkbox(&mut r.hover_to_pause, "Instant Hover-to-Pause").changed();
                        cfg_dirty |= ui.checkbox(&mut r.collapse_duplicates, "Collapse duplicates (GG ×N)").changed();
                    },
                );

                if !in_popout
                    && icons::icon_button(ui, Icon::Popout, 23.0, false, "Pop out chat to second monitor").clicked()
                {
                    do_popout = true;
                }
                if !in_popout {
                    let pos_pid = ui.make_persistent_id((salt, "chat_pos_pop"));
                    let pos_resp = icons::icon_button(ui, Icon::ChevronDown, 21.0, false, "Move Chat Dock side");
                    if pos_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(pos_pid));
                    }
                    egui::popup_below_widget(
                        ui,
                        pos_pid,
                        &pos_resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(136.0);
                            section_label(ui, "CHAT DOCK");
                            for cp in ChatDockPosition::all() {
                                if ui.selectable_label(app.config.layout.chat_position == cp, cp.label()).clicked() {
                                    set_chat_pos = Some(cp);
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        },
                    );
                }
            },
        );

        ui.scope_builder(
            UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let has_t = app.config.has_twitch_channel();
                let has_k = app.config.has_kick_channel();
                let has_y = app.config.has_youtube_chat();
                let (dot_col, status_tip) = combined_connection_status(
                    &app.twitch_state,
                    &app.kick_state,
                    &app.youtube_state,
                    has_t,
                    has_k,
                    has_y,
                );
                let (dot_rect, dot_resp) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 4.5, dot_col);
                dot_resp.on_hover_text(&status_tip);

                let mut names = Vec::new();
                let t_chan = app.config.twitch_channel.trim().trim_start_matches('#').to_lowercase();
                if !t_chan.is_empty() {
                    names.push(format!("#{t_chan}"));
                }
                let k_chan = streamox_kick::normalize_kick_slug(&app.config.kick_channel);
                if !k_chan.is_empty() {
                    names.push(format!("kick/{k_chan}"));
                } else if !app.config.kick_chatroom_id.trim().is_empty() {
                    names.push(format!("kick/#{}", app.config.kick_chatroom_id.trim()));
                }
                if has_y {
                    names.push("YouTube".to_string());
                }
                let title = if names.is_empty() {
                    tr(lang, "no_channel").to_string()
                } else {
                    names.join(" / ")
                };
                let label_color = if !has_t && !has_k && !has_y { p.text_muted } else { p.text_primary };
                match p.preset {
                    AppThemePreset::Twitch => {
                        ui.add(
                            egui::Label::new(bold("STREAM CHAT", 11.5, p.text_primary))
                                .wrap_mode(TextWrapMode::Truncate),
                        )
                        .on_hover_text(format!("{title} — {status_tip}"));
                    }
                    AppThemePreset::YouTube => {
                        let yt_hdr = if app.yt_chat_live_mode { "Live chat ▾" } else { "Top chat ▾" };
                        if ui
                            .add(
                                egui::Label::new(bold(yt_hdr, 12.5, p.text_primary))
                                    .sense(Sense::click())
                                    .wrap_mode(TextWrapMode::Truncate),
                            )
                            .on_hover_text(format!("Switch Top chat / Live chat ({title})"))
                            .clicked()
                        {
                            app.yt_chat_live_mode = !app.yt_chat_live_mode;
                        }
                    }
                    _ => {
                        ui.add(egui::Label::new(bold(title, 13.0, label_color)).wrap_mode(TextWrapMode::Truncate))
                            .on_hover_text(&status_tip);
                    }
                }
            },
        );

        // Authentic Kick.com Leaderboard / Top Supporters compact pill strip (#191B1F)
        if p.preset == AppThemePreset::Kick {
            ui.add_space(4.0);
            let mut leaders: Vec<(String, usize)> = app
                .session_chat_counts
                .iter()
                .map(|(u, c)| (u.clone(), *c))
                .collect();
            leaders.sort_by_key(|a| std::cmp::Reverse(a.1));
            leaders.truncate(3);

            egui::Frame::new()
                .fill(Color32::from_rgb(0x19, 0x1B, 0x1F))
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(bold("TOP", 9.5, KICK_GREEN));
                        let medal_cols = [
                            Color32::from_rgb(0xF5, 0x9E, 0x0B),
                            Color32::from_rgb(0xCB, 0xD5, 0xE1),
                            Color32::from_rgb(0xD9, 0x77, 0x06),
                        ];
                        if leaders.is_empty() {
                            ui.label(
                                RichText::new("Leaderboard · Top Supporters")
                                    .size(10.5)
                                    .color(p.text_muted),
                            );
                        } else {
                            for (rank, (user, count)) in leaders.iter().enumerate() {
                                let (dr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                                ui.painter().circle_filled(dr.center(), 3.0, medal_cols[rank]);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{user} ({count})"))
                                            .size(10.5)
                                            .color(p.text_primary),
                                    )
                                    .wrap_mode(TextWrapMode::Truncate),
                                );
                            }
                        }
                    });
                });
        }

        // Compact 1-Click Quick-Connect bar when no channel is configured/connected (works read-only with ONLY a channel name!)
        let has_any_chan = app.config.has_twitch_channel()
            || app.config.has_kick_channel()
            || app.config.has_youtube_chat();
        let mut do_quick_connect: Option<(ChatPlatform, String)> = None;
        let mut do_reconnect_chat = false;
        let mut do_disconnect_chat = false;

        if !has_any_chan {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for plat in [ChatPlatform::Twitch, ChatPlatform::Kick, ChatPlatform::YouTube] {
                                if ghost_button(ui, plat.label(), app.chat_quick_platform == plat).clicked() {
                                    app.chat_quick_platform = plat;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            let btn_w = 68.0;
                            let in_w = (ui.available_width() - btn_w - 6.0).max(60.0);
                            let hint = match app.chat_quick_platform {
                                ChatPlatform::Twitch => "Twitch channel...",
                                ChatPlatform::Kick => "Kick channel, URL, or ID...",
                                ChatPlatform::YouTube => "YouTube Video ID / URL...",
                            };
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.chat_quick_channel)
                                    .hint_text(hint)
                                    .desired_width(in_w),
                            );
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let clicked = cta_button(ui, "Connect", p.accent, p.accent_text, vec2(btn_w, 24.0)).clicked();
                            if (enter || clicked) && !app.chat_quick_channel.trim().is_empty() {
                                do_quick_connect = Some((
                                    app.chat_quick_platform,
                                    app.chat_quick_channel.trim().to_string(),
                                ));
                                app.chat_quick_channel.clear();
                            }
                        });
                    });
                });
        } else {
            // Live connection status pill + Reconnect / Disconnect quick controls
            ui.add_space(3.0);
            let kick_connected = matches!(app.kick_state, TwitchConnectionState::Connected { .. });
            let any_connected = matches!(app.twitch_state, TwitchConnectionState::Connected { .. })
                || kick_connected
                || matches!(app.youtube_state, TwitchConnectionState::Connected { .. });
            let (st_col, st_lbl, st_tip): (Color32, String, Option<String>) = if any_connected {
                if kick_connected && !app.config.kick_chatroom_id.trim().is_empty() {
                    (
                        EMERALD,
                        format!("Connected · #{}", app.config.kick_chatroom_id.trim()),
                        None,
                    )
                } else {
                    (EMERALD, "Connected".to_string(), None)
                }
            } else if matches!(app.twitch_state, TwitchConnectionState::Connecting)
                || matches!(app.kick_state, TwitchConnectionState::Connecting)
                || matches!(app.youtube_state, TwitchConnectionState::Connecting)
            {
                (AMBER, "Connecting...".to_string(), None)
            } else if let Some((failed_slug, reason)) = app.kick_resolve_failed.as_ref() {
                (
                    LIVE_RED,
                    format!("Reconnecting... ({reason})"),
                    Some(format!(
                        "Kick chat error for '{failed_slug}': {reason}. Check ENGINE LOGS or paste Chatroom ID below."
                    )),
                )
            } else {
                (LIVE_RED, "Reconnecting...".to_string(), None)
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 3.0, st_col);
                let lbl_resp = ui.add(
                    egui::Label::new(bold(&st_lbl, 10.5, st_col))
                        .wrap_mode(TextWrapMode::Truncate),
                );
                if let Some(tip) = st_tip {
                    lbl_resp.on_hover_text(tip);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Disconnect", false).clicked() {
                        do_disconnect_chat = true;
                    }
                    if ghost_button(ui, "Reconnect", false).clicked() {
                        do_reconnect_chat = true;
                    }
                });
            });

            // Graceful last-resort fallback card (shown ONLY if Cloudflare blocked all automatic stages)
            if !kick_connected {
                if let Some((failed_slug, reason)) = app.kick_resolve_failed.clone() {
                    ui.add_space(4.0);
                    let mut open_link = false;
                    let mut apply_paste = false;
                    egui::Frame::new()
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0_f32, AMBER.gamma_multiply(0.55)))
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.label(
                                    RichText::new(format!(
                                        "Kick ({reason}) for '{failed_slug}'. Open link & paste Chatroom ID or JSON:"
                                    ))
                                    .size(10.5)
                                    .color(AMBER),
                                );
                                if tool_button(ui, "Open Kick ID Link", false).clicked() {
                                    open_link = true;
                                }
                                ui.horizontal(|ui| {
                                    let bw = 62.0;
                                    let iw = (ui.available_width() - bw - 6.0).max(50.0);
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut app.kick_id_paste_buf)
                                            .hint_text("Paste ID or full JSON...")
                                            .desired_width(iw),
                                    );
                                    let enter = resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let clicked = cta_button(
                                        ui,
                                        "Connect",
                                        p.accent,
                                        p.accent_text,
                                        vec2(bw, 22.0),
                                    )
                                    .clicked();
                                    if (enter || clicked) && !app.kick_id_paste_buf.trim().is_empty()
                                    {
                                        apply_paste = true;
                                    }
                                });
                            });
                        });
                    if open_link {
                        app.open_kick_id_link(&failed_slug);
                    }
                    if apply_paste {
                        let raw = app.kick_id_paste_buf.clone();
                        app.apply_pasted_kick_chatroom_id(&raw);
                    }
                }
            }
        }

        if let Some((plat, chan)) = do_quick_connect {
            app.quick_connect_chat(plat, &chan);
        }
        if do_reconnect_chat {
            app.reconnect_all_chat();
        }
        if do_disconnect_chat {
            app.disconnect_all_chat();
        }

        // Compact borderless ghost Quick Filter Strip (`All` | `Questions & @` | `VIP / Mod` | `Subs & Alerts`)
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
            for tab in ChatFilterTab::all() {
                let lbl = match tab {
                    ChatFilterTab::All => tr(lang, "chat_filter_all"),
                    ChatFilterTab::QuestionsAndMentions => tr(lang, "chat_filter_qa"),
                    ChatFilterTab::VipMod => tr(lang, "chat_filter_vip"),
                    ChatFilterTab::SubsAlerts => tr(lang, "chat_filter_subs"),
                };
                if ghost_button(ui, lbl, app.chat_pacer.filter_tab == tab).clicked() {
                    app.chat_pacer.filter_tab = tab;
                }
            }
        });

        // Multi-platform filter row (`All` | `Twitch` | `Kick` | `YT`) when multiple platforms are configured
        if app.config.has_multiple_chat_platforms() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (f, lbl) in [
                    (ChatPlatformFilter::All, tr(lang, "all_platforms")),
                    (ChatPlatformFilter::Twitch, "Twitch"),
                    (ChatPlatformFilter::Kick, "Kick"),
                    (ChatPlatformFilter::YouTube, "YT"),
                ] {
                    if ghost_button(ui, lbl, app.chat_filter == f).clicked() {
                        app.chat_filter = f;
                    }
                }
            });
        }

        // Pinned-to-Reply subtle matte banner with crisp 2px left accent bar (no bright outline)
        if let Some(pinned) = app.chat_pacer.pinned.clone() {
            ui.add_space(4.0);
            let resp = egui::Frame::new()
                .fill(active_neutral_bg(&p))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(bold(tr(lang, "chat_pinned"), 10.0, p.text_muted));
                        ui.label(bold(&pinned.item.user, 11.5, p.text_primary));
                        ui.add(
                            egui::Label::new(RichText::new(&pinned.item.text).size(11.5).color(p.text_primary))
                                .wrap_mode(TextWrapMode::Truncate),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 18.0, p.text_muted, p.text_primary, "Dismiss pinned message").clicked() {
                                dismiss_pin = true;
                            }
                        });
                    });
                });
            let r = resp.response.rect;
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(r.left(), r.top() + 3.0), vec2(2.0, (r.height() - 6.0).max(6.0))),
                CornerRadius::ZERO,
                p.accent,
            );
        }

        // Subtle Hover-to-Pause top indicator
        if app.config.chat_readability.hover_to_pause && app.chat_pacer.hover_paused && !app.chat_pacer.manual_paused {
            ui.add_space(3.0);
            egui::Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr(lang, "chat_hover_paused")).size(10.5).color(AMBER));
                });
        }

        ui.add_space(4.0);
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(p.border_w, p.border));
        ui.add_space(4.0);
    }

    // ---- composer (bottom) ----
    let auth = app.config.has_twitch_auth();
    egui::TopBottomPanel::bottom(Id::new((salt, "composer")))
        .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 8, bottom: 0 }))
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            if auth {
                let input_id = Id::new((salt, "input"));
                let focused = ui.memory(|m| m.has_focus(input_id));
                let hint = match p.preset {
                    AppThemePreset::Kick => "Send a message...",
                    AppThemePreset::Twitch => "Send a message",
                    AppThemePreset::YouTube => "Chat...",
                    _ => "Send a message",
                };
                let send_lbl = match p.preset {
                    AppThemePreset::Twitch => "Chat",
                    _ => tr(lang, "chat_send"),
                };
                egui::Frame::new()
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(p.border_w, if focused { p.accent } else { p.border }))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let send_w = if p.preset == AppThemePreset::Twitch { 52.0 } else { 58.0 };
                            let w = (ui.available_width() - send_w - 10.0).max(40.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.chat_input)
                                    .id(input_id)
                                    .frame(false)
                                    .hint_text(hint)
                                    .desired_width(w),
                            );
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let clicked = cta_button(ui, send_lbl, p.accent, p.accent_text, vec2(send_w, 26.0)).clicked();
                            if (enter || clicked) && !app.chat_input.trim().is_empty() {
                                send_text = Some(app.chat_input.trim().to_string());
                                app.chat_input.clear();
                                resp.request_focus();
                            }
                        });
                    });
            } else {
                egui::Frame::new()
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(p.border_w, p.border))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new("Read-only — add token in Settings to chat")
                                        .size(11.5)
                                        .color(p.text_muted),
                                )
                                .wrap_mode(TextWrapMode::Truncate),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, tr(lang, "settings"), false).clicked() {
                                    do_settings = true;
                                }
                            });
                        });
                    });
            }
        });

    // ---- message list with readability controls, duplicate badges, filters, pin & 1-click moderation ----
    let rcfg = app.config.chat_readability.clone();
    let font_sz = rcfg.font_size.clamp(12.0, 24.0);
    let pad_y = rcfg.line_density.row_pad_y();
    let gap_y = rcfg.line_density.item_gap_y();
    let is_paused_now = app.chat_pacer.is_paused(&rcfg) || view.paused;
    let total = app.chat_pacer.visible.len();
    let mut list_rect = ui.available_rect_before_wrap();
    let mut selected_mod_idx = app.mod_selected_chat_idx;
    let mut confirm_ban_idx = app.mod_confirm_ban_idx;
    let unread_id = app.chat_pacer.unread_marker_id.clone();

    egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
        let jump = std::mem::take(&mut view.jump_to_bottom);
        let out = egui::ScrollArea::vertical()
            .id_salt((salt, "scroll"))
            .auto_shrink([false, false])
            .stick_to_bottom(view.pinned_to_bottom && !is_paused_now)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = gap_y;
                if total == 0 {
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(tr(lang, "chat_waiting")).color(TEXT_DIM));
                    });
                }
                let w = ui.available_width();
                let show_platform_badge = true;
                let emo_flags = app.emote_flags();
                let plat_filter = if app.config.has_multiple_chat_platforms() {
                    app.chat_filter
                } else {
                    ChatPlatformFilter::All
                };
                let tab_filter = app.chat_pacer.filter_tab;
                let mut rendered_row = 0usize;
                let now_time = ui.ctx().input(|i| i.time);
                let custom_icons = app.config.custom_badge_icons.clone();
                let kick_sub_tiers = app.kick_sub_badges.clone();
                let hl_cfg = app.config.chat_highlights.clone();

                for idx in 0..total {
                    let entry = app.chat_pacer.visible[idx].clone();
                    let m = &entry.item;
                    if !plat_filter.matches(m.platform) || !entry.matches_filter(tab_filter) {
                        continue;
                    }

                    // Thin Unread Marker Divider
                    if rcfg.show_unread_marker {
                        if let Some(ref uid) = unread_id {
                            if uid == &m.id {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(bold(format!("── {} ──", tr(lang, "chat_unread")), 10.0, p.accent_hover));
                                });
                                ui.add_space(2.0);
                            }
                        }
                    }

                    let user_col = ensure_readable_on_dark(
                        m.color
                            .as_deref()
                            .map(parse_hex_color)
                            .unwrap_or_else(|| fallback_user_color(&m.user)),
                    );
                    let spans = tokenize_message(&m.text, &app.emotes.catalog, emo_flags);
                    let name_col = if m.deleted { p.text_dim } else { user_col };
                    let text_col = if m.deleted { p.text_dim } else { p.text_primary };
                    let is_selected = selected_mod_idx == Some(idx);
                    let zebra_bg = if rcfg.zebra_rows && (rendered_row % 2 == 1) {
                        Color32::from_rgb(0x14, 0x14, 0x18)
                    } else {
                        Color32::TRANSPARENT
                    };
                    rendered_row += 1;

                    // Compute customizable highlight card tint + pulsing glow for Donations / Kicks / Subs / Bits / Mentions
                    let (hl_rgb, hl_pulse) = if !m.deleted {
                        if let Some(hk) = m.highlight_kind {
                            let rule = hl_cfg.rule(hk);
                            if rule.enabled {
                                let base_c = parse_hex_color(&rule.color_hex);
                                let age = m.received_at.elapsed().as_secs_f32();
                                let pulse = if let Some(decay) = rule.pulse_intensity(age) {
                                    let wave = 0.5 + 0.5 * (now_time as f32 * 5.2).sin();
                                    decay * (0.55 + 0.45 * wave)
                                } else {
                                    0.0
                                };
                                (Some(base_c), pulse)
                            } else {
                                (None, 0.0)
                            }
                        } else {
                            (None, 0.0)
                        }
                    } else {
                        (None, 0.0)
                    };

                    let row_bg = if is_selected {
                        p.bg_row_hover
                    } else if let Some(hc) = hl_rgb {
                        let alpha = (0.12 + hl_pulse * 0.22).clamp(0.10, 0.36);
                        Color32::from_rgba_unmultiplied(hc.r(), hc.g(), hc.b(), (alpha * 255.0) as u8)
                    } else {
                        zebra_bg
                    };
                    let row_stroke = if let Some(hc) = hl_rgb {
                        let sa = (0.30 + hl_pulse * 0.55).clamp(0.25, 0.85);
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(hc.r(), hc.g(), hc.b(), (sa * 255.0) as u8))
                    } else {
                        Stroke::NONE
                    };

                    let yt_avatar_pad = if p.preset == AppThemePreset::YouTube { 24.0 } else { 0.0 };
                    let badge_h = (font_sz + 2.0).clamp(14.0, 20.0);
                    let row_frame = egui::Frame::new()
                        .fill(row_bg)
                        .stroke(row_stroke)
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(8, (pad_y * 0.5 + 1.0).round() as i8));
                    let inner = row_frame.show(ui, |ui| {
                        ui.set_width((w - 18.0).max(20.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
                            if yt_avatar_pad > 0.0 {
                                let (ar, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                ui.painter().circle_filled(ar.center(), 8.5, user_col.gamma_multiply(0.85));
                                let ch = m.user.chars().next().unwrap_or('U').to_uppercase().to_string();
                                ui.painter().text(ar.center(), Align2::CENTER_CENTER, ch, bold_font(9.0), Color32::WHITE);
                            }
                            if show_ts {
                                ui.label(RichText::new(&m.timestamp_hm).size((font_sz - 2.5).max(10.0)).color(p.text_dim));
                            }
                            if !rcfg.focus_hide_badges && show_platform_badge {
                                paint_platform_logo(ui, m.platform, badge_h);
                            }
                            if !rcfg.focus_hide_badges {
                                if entry.is_first_time && !m.badges.contains(&ChatBadge::FirstTime) {
                                    paint_role_badge(ui, ChatBadge::FirstTime, m.platform, None, badge_h, "First-Time Chatter");
                                }
                                for &b in &m.badges {
                                    // 1. Check user local PNG override first
                                    let mut custom_tex = app.badge_cache.texture_for_local_override(b, &custom_icons);
                                    // 2. For Kick Subscribers, check channel's real custom subscriber_badges tier!
                                    if custom_tex.is_none()
                                        && m.platform == ChatPlatform::Kick
                                        && b == ChatBadge::Subscriber
                                    {
                                        if let Some(tier) = match_kick_sub_badge(&kick_sub_tiers, m.sub_months) {
                                            custom_tex = app.badge_cache.texture_for_remote_url(&app.rt, &tier.image_url);
                                        }
                                    }
                                    let tip = if b == ChatBadge::Subscriber && m.sub_months > 0 {
                                        format!("Subscriber ({} mo)", m.sub_months)
                                    } else {
                                        b.display_name().to_string()
                                    };
                                    paint_role_badge(ui, b, m.platform, custom_tex, badge_h, &tip);
                                }
                            }
                            if let Some(ref pill) = m.highlight_badge {
                                let pill_bg = hl_rgb.unwrap_or(p.accent);
                                let lum = 0.299 * pill_bg.r() as f32 + 0.587 * pill_bg.g() as f32 + 0.114 * pill_bg.b() as f32;
                                let pill_fg = if lum > 145.0 { Color32::from_rgb(8, 10, 14) } else { Color32::WHITE };
                                egui::Frame::new()
                                    .fill(pill_bg)
                                    .corner_radius(CornerRadius::same(3))
                                    .inner_margin(Margin::symmetric(5, 1))
                                    .show(ui, |ui| {
                                        ui.label(bold(pill, (font_sz - 2.5).max(9.5), pill_fg));
                                    });
                            }
                            let mut name_rt = bold(&m.user, font_sz, name_col);
                            if m.deleted {
                                name_rt = name_rt.strikethrough();
                            }
                            ui.label(name_rt);
                            let mut emo_count = 0usize;
                            let emo_sz = (font_sz + 8.0).clamp(18.0, 32.0);
                            for sp in &spans {
                                match sp {
                                    EmoteSpan::Text(t) => {
                                        if !t.is_empty() {
                                            let mut rt = RichText::new(t).size(font_sz).color(text_col);
                                            if m.deleted {
                                                rt = rt.strikethrough();
                                            }
                                            ui.label(rt);
                                        }
                                    }
                                    EmoteSpan::Emote(def) => {
                                        if rcfg.focus_max_emotes > 0 && emo_count >= rcfg.focus_max_emotes {
                                            continue;
                                        }
                                        emo_count += 1;
                                        if let Some(tid) = app.emotes.texture_for_url(&app.rt, &def.url) {
                                            ui.add(egui::Image::new((tid, vec2(emo_sz, emo_sz))))
                                                .on_hover_text(format!("{} ({})", def.code, def.provider.label()));
                                        } else {
                                            ui.label(RichText::new(&def.code).size(font_sz).color(p.accent_hover));
                                        }
                                    }
                                }
                            }
                            if entry.repeat_count > 1 {
                                egui::Frame::new()
                                    .fill(p.accent_tint)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(4, 1))
                                    .show(ui, |ui| {
                                        ui.label(bold(format!("×{}", entry.repeat_count), (font_sz - 2.0).max(10.0), p.accent_hover));
                                    });
                            }
                        });
                    });
                    // Crisp left accent bar (glowing 3px for highlighted events, subtle 2px platform/role bar otherwise)
                    if !m.deleted {
                        let r = inner.response.rect;
                        if let Some(hc) = hl_rgb {
                            let bar = Rect::from_min_size(r.min + vec2(0.0, 2.0), vec2(3.0, (r.height() - 4.0).max(6.0)));
                            ui.painter().rect_filled(bar, CornerRadius::same(1), hc);
                        } else if entry.should_highlight() {
                            let bar_col = match m.platform {
                                ChatPlatform::Twitch => TWITCH_PURPLE,
                                ChatPlatform::Kick => KICK_GREEN,
                                ChatPlatform::YouTube => YOUTUBE_RED,
                            };
                            let bar = Rect::from_min_size(r.min + vec2(0.0, 2.0), vec2(2.0, (r.height() - 4.0).max(4.0)));
                            ui.painter().rect_filled(bar, CornerRadius::same(1), bar_col);
                        }
                    }
                    let resp = inner.response.interact(Sense::click());

                    if !m.deleted && resp.clicked() {
                        if is_selected {
                            selected_mod_idx = None;
                            confirm_ban_idx = None;
                        } else {
                            selected_mod_idx = Some(idx);
                            confirm_ban_idx = None;
                        }
                    }

                    // Inline action bar: Pin-to-Reply (always) + 1-click moderation (when Twitch auth present)
                    if is_selected && !m.deleted {
                        egui::Frame::new()
                            .fill(p.bg_base)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(p.ctrl_radius)
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    if pill_button(ui, tr(lang, "chat_pin"), false).clicked() {
                                        pin_entry = Some(entry.clone());
                                        selected_mod_idx = None;
                                    }
                                    if can_mod {
                                        if pill_button(ui, "Delete", false).clicked() {
                                            mod_to_run = Some(ModAction::Delete {
                                                msg_id: m.id.clone(),
                                                username: m.user.clone(),
                                            });
                                            selected_mod_idx = None;
                                        }
                                        if pill_button(ui, "60s", false).on_hover_text("Timeout 60 seconds").clicked() {
                                            mod_to_run = Some(ModAction::Timeout {
                                                user_id: m.user_id.clone(),
                                                username: m.user.clone(),
                                                duration_secs: 60,
                                            });
                                            selected_mod_idx = None;
                                        }
                                        if pill_button(ui, "10m", false).on_hover_text("Timeout 10 minutes").clicked() {
                                            mod_to_run = Some(ModAction::Timeout {
                                                user_id: m.user_id.clone(),
                                                username: m.user.clone(),
                                                duration_secs: 600,
                                            });
                                            selected_mod_idx = None;
                                        }
                                        if confirm_ban_idx == Some(idx) {
                                            if cta_button(ui, "Confirm Ban", LIVE_RED, Color32::WHITE, vec2(84.0, 24.0)).clicked() {
                                                mod_to_run = Some(ModAction::Ban {
                                                    user_id: m.user_id.clone(),
                                                    username: m.user.clone(),
                                                });
                                                selected_mod_idx = None;
                                                confirm_ban_idx = None;
                                            }
                                            if pill_button(ui, "No", false).clicked() {
                                                confirm_ban_idx = None;
                                            }
                                        } else if cta_button(ui, "Ban", LIVE_RED.gamma_multiply(0.85), Color32::WHITE, vec2(44.0, 24.0)).clicked() {
                                            confirm_ban_idx = Some(idx);
                                        }
                                    }
                                });
                            });
                    }
                }
                let end = ui.allocate_space(vec2(0.0, 0.0)).1;
                if jump {
                    ui.scroll_to_rect(end, Some(Align::BOTTOM));
                }
            });
        list_rect = out.inner_rect;
        // Hover-to-Pause detection on the live chat viewport
        let pointer_in_list = ui.ctx().input(|i| {
            i.pointer
                .hover_pos()
                .map(|pos| list_rect.contains(pos))
                .unwrap_or(false)
        });
        app.chat_pacer.set_hover_paused(pointer_in_list, &rcfg);

        let max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let dist_from_bottom = max_scroll - out.state.offset.y;
        if dist_from_bottom > 24.0 && max_scroll > 10.0 {
            view.pinned_to_bottom = false;
        } else if dist_from_bottom <= 10.0 && !is_paused_now {
            view.pinned_to_bottom = true;
            view.unread_count = 0;
        }
    });

    app.mod_selected_chat_idx = selected_mod_idx;
    app.mod_confirm_ban_idx = confirm_ban_idx;

    // Floating "N queued · Jump to Live" pill
    let queued = app.chat_pacer.queued_count();
    let pending = queued.max(view.unread_count);
    if queued > 0 || !view.pinned_to_bottom || app.chat_pacer.manual_paused || view.paused {
        egui::Area::new(Id::new((salt, "newmsg")))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(list_rect.center().x, list_rect.bottom() - 10.0))
            .show(ui.ctx(), |ui| {
                let jump_lbl = tr(lang, "chat_jump_live");
                let label = if queued > 0 {
                    format!("{queued} queued · {jump_lbl}")
                } else if app.chat_pacer.manual_paused || view.paused {
                    format!("Paused · {jump_lbl}")
                } else if pending > 0 {
                    format!("{pending} new · {jump_lbl}")
                } else {
                    jump_lbl.to_string()
                };
                if cta_button(ui, &label, p.accent, p.accent_text, vec2(0.0, 26.0)).clicked() {
                    do_jump_live = true;
                }
            });
    }

    if let Some(entry) = pin_entry {
        app.chat_pacer.pin_entry(entry);
    }
    if dismiss_pin {
        app.chat_pacer.dismiss_pin();
    }
    if do_jump_live {
        let names = app.streamer_mention_names();
        app.chat_pacer.flush_to_live(&app.config.chat_readability, &names, Instant::now());
        app.chat_pacer.clear_unread_marker();
        view.paused = false;
        view.pinned_to_bottom = true;
        view.unread_count = 0;
        view.jump_to_bottom = true;
    }
    if let Some(action) = mod_to_run {
        app.execute_moderation(action);
    }
    if let Some(hk) = test_hl_kind {
        app.test_chat_highlight(hk);
    }
    if do_ts {
        app.config.chat_show_timestamps = !app.config.chat_show_timestamps;
        cfg_dirty = true;
    }
    if cfg_dirty {
        app.save_config_quiet();
    }
    if do_pause {
        let names = app.streamer_mention_names();
        app.chat_pacer.toggle_manual_pause(&app.config.chat_readability, Instant::now(), &names);
        view.paused = app.chat_pacer.manual_paused;
        if !view.paused {
            view.pinned_to_bottom = true;
            view.unread_count = 0;
            view.jump_to_bottom = true;
        }
    }
    if let Some(t) = send_text {
        app.bus.publish(StreamEvent::SendChat(t));
        view.pinned_to_bottom = true;
        view.jump_to_bottom = true;
    }
    if in_popout {
        app.popout_chat_view = view;
    } else {
        app.chat_view = view;
    }
    if do_clear {
        app.chat.clear();
        app.chat_pacer.clear();
        app.overlay_chat.clear();
        app.mod_selected_chat_idx = None;
        app.mod_confirm_ban_idx = None;
        for v in [&mut app.chat_view, &mut app.popout_chat_view] {
            v.frozen_len = 0;
            v.unread_count = 0;
        }
    }
    if do_settings {
        app.open_settings();
    }
    if do_collapse {
        app.set_chat_position(ChatDockPosition::Hidden);
    }
    if do_popout {
        app.open_chat_popout();
    }
    if let Some(cp) = set_chat_pos {
        app.set_chat_position(cp);
    }
}

/// Native pop-out chat window (second monitor ready).
pub fn show_popout(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.config.chat_popout_open {
        return;
    }
    let mut close = false;
    let mut toggle_pin = false;
    let mut toggle_compact = false;
    let pinned = app.config.chat_popout_always_on_top;
    let compact = app.config.chat_popout_compact;
    let sync_level = app.popout_level_synced != Some(pinned);

    let mut builder = egui::ViewportBuilder::default()
        .with_title("StreamOx Chat")
        .with_icon(std::sync::Arc::new(logo::build_window_icon()))
        .with_inner_size([380.0, 640.0])
        .with_min_inner_size([260.0, 220.0]);
    if pinned {
        builder = builder.with_always_on_top();
    }

    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("streamox_popout_chat"),
        builder,
        |ctx, _class| {
            if sync_level {
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if pinned {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            let strip_h = if compact { 30.0 } else { 36.0 };
            egui::TopBottomPanel::top("popout_strip")
                .exact_height(strip_h)
                .frame(egui::Frame::new().fill(BG_BASE).inner_margin(Margin::symmetric(10, 0)))
                .show(ctx, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        logo::show_logo(ui, 16.0);
                        let (txt, col) = match &app.state {
                            StreamState::Live { test_mode: false } => {
                                (format!("LIVE {}", fmt_uptime(app.stats.uptime_secs)), LIVE_RED)
                            }
                            StreamState::Live { test_mode: true } => {
                                (format!("TEST {}", fmt_uptime(app.stats.uptime_secs)), AMBER)
                            }
                            _ => ("Offline".to_string(), TEXT_DIM),
                        };
                        let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, col);
                        ui.label(bold(txt, 11.5, if col == TEXT_DIM { TEXT_MUTED } else { col }));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if pill_button(ui, "Dock", false)
                                .on_hover_text("Dock chat back into main window")
                                .clicked()
                            {
                                close = true;
                            }
                            if pill_button(ui, "Compact", compact)
                                .on_hover_text("Toggle compact mode")
                                .clicked()
                            {
                                toggle_compact = true;
                            }
                            if pill_button(ui, "Pin", pinned)
                                .on_hover_text("Toggle Always on Top")
                                .clicked()
                            {
                                toggle_pin = true;
                            }
                        });
                    });
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG_ELEVATED).inner_margin(Margin::symmetric(12, 10)))
                .show(ctx, |ui| {
                    render_chat_panel(app, ui, "popout", true, compact, false);
                });
            if ctx.input(|i| i.viewport().close_requested()) {
                close = true;
            }
        },
    );

    if sync_level {
        app.popout_level_synced = Some(pinned);
    }
    if toggle_pin {
        app.config.chat_popout_always_on_top = !pinned;
        app.save_config_quiet();
    }
    if toggle_compact {
        app.config.chat_popout_compact = !compact;
        app.save_config_quiet();
    }
    if close {
        app.close_chat_popout();
    }
}
