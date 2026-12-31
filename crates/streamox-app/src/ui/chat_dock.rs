use crate::app::{ChatPlatformFilter, StreamOxApp};
use crate::icons::{self, Icon};
use crate::logo;
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, Rect, RichText, Sense,
    Stroke, TextFormat, TextWrapMode, UiBuilder,
};
use streamox_core::{
    ChatBadge, ChatDockPosition, ChatPlatform, ModAction, StreamEvent, StreamState,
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

fn badge_color(b: ChatBadge) -> Color32 {
    match b {
        ChatBadge::Broadcaster => LIVE_RED,
        ChatBadge::Moderator => EMERALD,
        ChatBadge::Vip => PURPLE,
        ChatBadge::Subscriber => ACCENT_HOVER,
    }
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
    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .inner_margin(Margin::symmetric(12, 10));

    match pos {
        ChatDockPosition::Right => {
            let resp = egui::SidePanel::right("chat_dock_right")
                .default_width(app.config.layout.chat_width.clamp(240.0, 560.0))
                .min_width(240.0)
                .max_width(560.0)
                .frame(frame)
                .show(ctx, |ui| {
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
                .show(ctx, |ui| {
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
                .show(ctx, |ui| {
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
    let (mut do_popout, mut do_ts, mut do_pause, mut do_clear, mut do_collapse, mut do_settings) =
        (false, false, false, false, false, false);
    let mut set_chat_pos: Option<ChatDockPosition> = None;
    let mut send_text: Option<String> = None;
    let mut mod_to_run: Option<ModAction> = None;
    let p = palette();

    // ---- header (zero-overlap two-zone layout) ----
    if !compact {
        let header_h = 30.0;
        let (header_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), header_h), Sense::hover());

        let btn_count = 3 + usize::from(!in_popout) * 2 + usize::from(show_collapse);
        let buttons_w = (btn_count as f32) * 28.0 + 6.0;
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
                ui.spacing_mut().item_spacing.x = 3.0;
                if show_collapse
                    && icons::icon_button(ui, Icon::ChevronRight, 24.0, false, "Hide chat panel").clicked()
                {
                    do_collapse = true;
                }
                if icons::icon_button_tinted(ui, Icon::Trash, 24.0, p.text_muted, LIVE_RED, "Clear chat").clicked() {
                    do_clear = true;
                }
                if icons::icon_button(
                    ui,
                    if view.paused { Icon::Play } else { Icon::Pause },
                    24.0,
                    view.paused,
                    if view.paused { "Resume chat scroll" } else { "Pause chat scroll" },
                )
                .clicked()
                {
                    do_pause = true;
                }
                if icons::icon_button(ui, Icon::Clock, 24.0, show_ts, "Toggle timestamps").clicked() {
                    do_ts = true;
                }
                if !in_popout
                    && icons::icon_button(ui, Icon::Popout, 24.0, false, "Pop out chat to second monitor").clicked()
                {
                    do_popout = true;
                }
                if !in_popout {
                    let pos_pid = ui.make_persistent_id((salt, "chat_pos_pop"));
                    let pos_resp = icons::icon_button(ui, Icon::ChevronDown, 22.0, false, "Move Chat Dock side");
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
                let k_chan = app.config.kick_channel.trim().trim_start_matches('@').to_lowercase();
                if !k_chan.is_empty() {
                    names.push(format!("kick/{k_chan}"));
                } else if !app.config.kick_chatroom_id.trim().is_empty() {
                    names.push(format!("kick/#{}", app.config.kick_chatroom_id.trim()));
                }
                if has_y {
                    names.push("YouTube".to_string());
                }
                let title = if names.is_empty() {
                    "No channel".to_string()
                } else {
                    names.join(" / ")
                };
                let label_color = if !has_t && !has_k && !has_y { p.text_muted } else { p.text_primary };
                ui.add(egui::Label::new(bold(title, 13.5, label_color)).wrap_mode(TextWrapMode::Truncate))
                    .on_hover_text(&status_tip);
            },
        );

        // Multi-platform filter row (`All` | `Twitch` | `Kick` | `YT`) when multiple platforms are configured
        if app.config.has_multiple_chat_platforms() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (f, lbl) in [
                    (ChatPlatformFilter::All, "All"),
                    (ChatPlatformFilter::Twitch, "Twitch"),
                    (ChatPlatformFilter::Kick, "Kick"),
                    (ChatPlatformFilter::YouTube, "YT"),
                ] {
                    if tool_button(ui, lbl, app.chat_filter == f).clicked() {
                        app.chat_filter = f;
                    }
                }
            });
        }

        ui.add_space(4.0);
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(p.border_w, p.border));
        ui.add_space(6.0);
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
                egui::Frame::new()
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(p.border_w, if focused { p.accent } else { p.border }))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let send_w = 58.0;
                            let w = (ui.available_width() - send_w - 10.0).max(40.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.chat_input)
                                    .id(input_id)
                                    .frame(false)
                                    .hint_text("Send a message")
                                    .desired_width(w),
                            );
                            let send_lbl = if app.config.theme_preset == streamox_core::AppThemePreset::Twitch {
                                "Chat"
                            } else {
                                "Send"
                            };
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let clicked = cta_button(ui, send_lbl, ACCENT, ACCENT_TEXT, vec2(send_w, 26.0)).clicked();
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
                            ui.label(RichText::new("Read-only chat").size(12.5).color(p.text_muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, "Connect OAuth", false).clicked() {
                                    do_settings = true;
                                }
                            });
                        });
                    });
            }
        });

    // ---- message list with badges + inline 1-click moderation ----
    let total = app.chat.len();
    let shown = if view.paused { view.frozen_len.min(total) } else { total };
    let mut list_rect = ui.available_rect_before_wrap();
    let mut selected_mod_idx = app.mod_selected_chat_idx;
    let mut confirm_ban_idx = app.mod_confirm_ban_idx;

    egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
        let jump = std::mem::take(&mut view.jump_to_bottom);
        let out = egui::ScrollArea::vertical()
            .id_salt((salt, "scroll"))
            .auto_shrink([false, false])
            .stick_to_bottom(view.pinned_to_bottom && !view.paused)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if shown == 0 {
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Waiting for messages...").color(TEXT_DIM));
                    });
                }
                let w = ui.available_width();
                let regular = egui::FontId::proportional(13.5);
                let show_platform_badge = app.config.has_kick_channel() || app.config.has_youtube_chat();
                let emo_flags = app.emote_flags();
                let filter = if app.config.has_multiple_chat_platforms() {
                    app.chat_filter
                } else {
                    ChatPlatformFilter::All
                };
                for idx in 0..shown {
                    let m = app.chat[idx].clone();
                    if !filter.matches(m.platform) {
                        continue;
                    }
                    let user_col = ensure_readable_on_dark(
                        m.color
                            .as_deref()
                            .map(parse_hex_color)
                            .unwrap_or_else(|| fallback_user_color(&m.user)),
                    );
                    let spans = tokenize_message(&m.text, &app.emotes.catalog, emo_flags);
                    let has_emotes = spans.iter().any(|sp| matches!(sp, EmoteSpan::Emote(_)));
                    let name_col = if m.deleted { p.text_dim } else { user_col };
                    let text_col = if m.deleted { p.text_dim } else { p.text_primary };
                    let strike = if m.deleted { Stroke::new(1.0_f32, p.text_dim) } else { Stroke::NONE };
                    let is_selected = selected_mod_idx == Some(idx);

                    let resp = if !has_emotes {
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = (w - 16.0).max(20.0);
                        if show_ts {
                            job.append(
                                &format!("{}  ", m.timestamp_hm),
                                0.0,
                                TextFormat {
                                    font_id: egui::FontId::proportional(11.0),
                                    color: p.text_dim,
                                    valign: Align::Center,
                                    ..Default::default()
                                },
                            );
                        }
                        if show_platform_badge {
                            let (pbg, pfg) = match m.platform {
                                ChatPlatform::Twitch => (TWITCH_PURPLE, Color32::WHITE),
                                ChatPlatform::Kick => (KICK_GREEN, Color32::from_rgb(0x06, 0x12, 0x04)),
                                ChatPlatform::YouTube => (YOUTUBE_RED, Color32::WHITE),
                            };
                            job.append(
                                &format!(" {} ", m.platform.short_label()),
                                0.0,
                                TextFormat {
                                    font_id: bold_font(9.5),
                                    color: pfg,
                                    background: pbg,
                                    valign: Align::Center,
                                    ..Default::default()
                                },
                            );
                            job.append(" ", 0.0, TextFormat { font_id: regular.clone(), ..Default::default() });
                        }
                        for &b in &m.badges {
                            let bc = badge_color(b);
                            job.append(
                                &format!(" {} ", b.short_label()),
                                0.0,
                                TextFormat {
                                    font_id: bold_font(9.5),
                                    color: Color32::WHITE,
                                    background: bc.gamma_multiply(0.85),
                                    valign: Align::Center,
                                    ..Default::default()
                                },
                            );
                            job.append(" ", 0.0, TextFormat { font_id: regular.clone(), ..Default::default() });
                        }
                        job.append(
                            &format!("{}  ", m.user),
                            0.0,
                            TextFormat { font_id: bold_font(13.5), color: name_col, strikethrough: strike, ..Default::default() },
                        );
                        job.append(
                            &m.text,
                            0.0,
                            TextFormat { font_id: regular.clone(), color: text_col, strikethrough: strike, ..Default::default() },
                        );
                        let galley = ui.painter().layout_job(job);
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, galley.size().y + 10.0), Sense::click());
                        if resp.hovered() || is_selected {
                            ui.painter().rect_filled(rect, p.ctrl_radius, p.bg_row_hover);
                        }
                        ui.painter().galley(rect.min + vec2(8.0, 5.0), galley, p.text_primary);
                        resp
                    } else {
                        // Inline 7TV / BTTV / FFZ emote rendering row
                        let row_frame = egui::Frame::new()
                            .fill(if is_selected { p.bg_row_hover } else { Color32::TRANSPARENT })
                            .corner_radius(p.ctrl_radius)
                            .inner_margin(Margin::symmetric(8, 4));
                        let inner = row_frame.show(ui, |ui| {
                            ui.set_width((w - 16.0).max(20.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                                if show_ts {
                                    ui.label(RichText::new(&m.timestamp_hm).size(11.0).color(p.text_dim));
                                }
                                if show_platform_badge {
                                    let (pbg, pfg) = match m.platform {
                                        ChatPlatform::Twitch => (TWITCH_PURPLE, Color32::WHITE),
                                        ChatPlatform::Kick => (KICK_GREEN, Color32::from_rgb(0x06, 0x12, 0x04)),
                                        ChatPlatform::YouTube => (YOUTUBE_RED, Color32::WHITE),
                                    };
                                    egui::Frame::new().fill(pbg).corner_radius(CornerRadius::same(3)).inner_margin(Margin::symmetric(3, 1)).show(ui, |ui| {
                                        ui.label(bold(m.platform.short_label(), 9.0, pfg));
                                    });
                                }
                                for &b in &m.badges {
                                    egui::Frame::new().fill(badge_color(b)).corner_radius(CornerRadius::same(3)).inner_margin(Margin::symmetric(3, 1)).show(ui, |ui| {
                                        ui.label(bold(b.short_label(), 9.0, Color32::WHITE));
                                    });
                                }
                                ui.label(bold(&m.user, 13.5, name_col));
                                for sp in &spans {
                                    match sp {
                                        EmoteSpan::Text(t) => {
                                            if !t.trim().is_empty() {
                                                ui.label(RichText::new(t.trim()).size(13.5).color(text_col));
                                            }
                                        }
                                        EmoteSpan::Emote(def) => {
                                            if let Some(tid) = app.emotes.texture_for_url(&app.rt, &def.url) {
                                                ui.add(egui::Image::new((tid, vec2(22.0, 22.0))))
                                                    .on_hover_text(format!("{} ({})", def.code, def.provider.label()));
                                            } else {
                                                ui.label(RichText::new(&def.code).size(13.0).color(p.accent_hover));
                                            }
                                        }
                                    }
                                }
                            });
                        });
                        inner.response.interact(Sense::click())
                    };

                    if can_mod && !m.deleted && resp.clicked() {
                        if is_selected {
                            selected_mod_idx = None;
                            confirm_ban_idx = None;
                        } else {
                            selected_mod_idx = Some(idx);
                            confirm_ban_idx = None;
                        }
                    }

                    // Inline 1-click moderation bar below selected chat message
                    if can_mod && is_selected && !m.deleted {
                        egui::Frame::new()
                            .fill(BG_BASE)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CTRL_RADIUS)
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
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
        let max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let dist_from_bottom = max_scroll - out.state.offset.y;
        if dist_from_bottom > 24.0 && max_scroll > 10.0 {
            view.pinned_to_bottom = false;
        } else if dist_from_bottom <= 10.0 && !view.paused {
            view.pinned_to_bottom = true;
            view.unread_count = 0;
        }
    });

    app.mod_selected_chat_idx = selected_mod_idx;
    app.mod_confirm_ban_idx = confirm_ban_idx;

    // Floating "New messages" pill
    let pending = if view.paused { total.saturating_sub(shown) } else { view.unread_count };
    if (!view.pinned_to_bottom || view.paused) && (pending > 0 || view.paused) {
        egui::Area::new(Id::new((salt, "newmsg")))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(list_rect.center().x, list_rect.bottom() - 10.0))
            .show(ui.ctx(), |ui| {
                let label = if view.paused && pending > 0 {
                    format!("Paused ({pending} new)")
                } else if view.paused {
                    "Chat paused - Resume".to_string()
                } else {
                    format!("New messages ({pending})")
                };
                if cta_button(ui, &label, ACCENT, ACCENT_TEXT, vec2(0.0, 28.0)).clicked() {
                    view.paused = false;
                    view.pinned_to_bottom = true;
                    view.unread_count = 0;
                    view.jump_to_bottom = true;
                }
            });
    }

    if let Some(action) = mod_to_run {
        app.execute_moderation(action);
    }
    if do_ts {
        app.config.chat_show_timestamps = !app.config.chat_show_timestamps;
        app.save_config_quiet();
    }
    if do_pause {
        view.paused = !view.paused;
        if view.paused {
            view.frozen_len = total;
        } else {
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
