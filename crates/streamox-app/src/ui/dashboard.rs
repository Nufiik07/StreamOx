use crate::app::{alert_kind_color, ActivityCategory, ActivityFilter, StreamOxApp};
use crate::i18n::tr;
use crate::theme::*;
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use streamox_core::{
    AlertKind, PetAction, PetArtStyle, PetSpecies, StreamEvent, StreamState, TwitchConnectionState,
    STREAM_CATEGORY_PRESETS,
};

pub fn show(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("dashboard_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            // 1. Top Row: Live Telemetry & Stream Health + Bitrate Sparkline
            telemetry_section(app, ui);

            // 1b. Quick Scene Switcher Strip
            quick_scenes_strip(app, ui);

            // 1c. Collapsible Per-App Audio Mixer + VOD Track
            if app.config.audio_mixer_open {
                crate::ui::audio_mixer::show_card(app, ui);
            }

            // 1d. Collapsible Soundboard / StreamOx Blerps
            if app.config.soundboard_open {
                crate::ui::soundboard::show_card(app, ui);
            }

            // 2. Main 2-column area (strict 50% / 50% split with max_width clamp so nothing clips off the right edge!)
            let avail_w = ui.available_width();
            if avail_w >= 720.0 {
                let gap = 12.0;
                let col_w = ((avail_w - gap) * 0.5).floor().max(320.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_max_width(col_w);
                        ui.spacing_mut().item_spacing.y = 12.0;
                        streak_and_replay_card(app, ui);
                        stream_info_card(app, ui);
                        macros_card(app, ui);
                        quick_actions_card(app, ui);
                        live_poll_card(app, ui);
                        minigames_card(app, ui);
                        counters_and_timers_card(app, ui);
                        if app.bot_panel_open {
                            crate::ui::bot_panel::show_bot_card(app, ui);
                        }
                    });
                    ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_max_width(col_w);
                        ui.spacing_mut().item_spacing.y = 12.0;
                        irl_sensors_and_youtube_card(app, ui);
                        stream_pet_card(app, ui);
                        tts_and_points_card(app, ui);
                        streamox_donates_card(ui);
                        crate::ui::bot_panel::show_giveaway_card(app, ui);
                        activity_feed_card(app, ui);
                    });
                });
            } else {
                streak_and_replay_card(app, ui);
                stream_info_card(app, ui);
                irl_sensors_and_youtube_card(app, ui);
                macros_card(app, ui);
                quick_actions_card(app, ui);
                live_poll_card(app, ui);
                minigames_card(app, ui);
                counters_and_timers_card(app, ui);
                stream_pet_card(app, ui);
                tts_and_points_card(app, ui);
                streamox_donates_card(ui);
                crate::ui::bot_panel::show_giveaway_card(app, ui);
                if app.bot_panel_open {
                    crate::ui::bot_panel::show_bot_card(app, ui);
                }
                activity_feed_card(app, ui);
            }
            ui.add_space(16.0);
        });
}

fn streak_and_replay_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let mut dirty_streak = false;
    let mut trigger_replay: Option<f32> = None;

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Row 1: Title + Streak pill (clean wrap, zero overlap at any width!)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.label(bold(tr(lang, "streak_and_replay"), 11.0, p.text_muted));
            let s_col = if app.streak.completed_today { EMERALD } else { AMBER };
            status_chip(
                ui,
                s_col,
                &format!(
                    "{}d (best {})",
                    app.streak.current_streak_days, app.streak.longest_streak_days
                ),
                p.text_primary,
            );
        });

        // Row 2: Dedicated Instant Replay controls row (never collides with header!)
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            if cta_button(ui, &format!("{} 0.5x (F9)", tr(lang, "instant_replay")), p.accent, p.accent_text, vec2(0.0, 26.0))
                .on_hover_text("Play last 10–20s live on stream in ReplayWidget at 0.5x slow-mo")
                .clicked()
            {
                trigger_replay = Some(0.5);
            }
            if tool_button(ui, "0.75x", false).clicked() {
                trigger_replay = Some(0.75);
            }
            if tool_button(ui, "1.0x", false).clicked() {
                trigger_replay = Some(1.0);
            }
        });

        ui.add_space(6.0);
        let pct = app.streak.progress_pct();
        let mins = app.streak.minutes_streamed_today();
        let goal = app.streak.daily_goal_minutes;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Today: {mins:.1} / {goal} min{}",
                    if app.streak.completed_today { " · COMPLETED" } else { "" }
                ))
                .monospace()
                .size(11.5)
                .color(if app.streak.completed_today { EMERALD } else { p.text_primary }),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Freeze tokens: {} · Reminder: {}",
                    app.streak.streak_freeze_tokens,
                    app.streak.reminder_time_str()
                ))
                .size(11.0)
                .color(p.text_muted),
            );
        });
        let (bar_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        ui.painter().rect_filled(bar_r, CornerRadius::same(3), p.bg_base);
        ui.painter().rect_filled(
            Rect::from_min_size(bar_r.min, vec2(bar_r.width() * pct, bar_r.height())),
            CornerRadius::same(3),
            if app.streak.completed_today { EMERALD } else { AMBER },
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Daily Goal").size(11.0).color(p.text_muted));
            dirty_streak |= ui
                .add(egui::DragValue::new(&mut app.streak.daily_goal_minutes).range(5..=360).suffix(" min"))
                .changed();
            ui.label(RichText::new("Reminder Hr").size(11.0).color(p.text_muted));
            dirty_streak |= ui
                .add(egui::DragValue::new(&mut app.streak.reminder_hour).range(0..=23).suffix(":00"))
                .changed();
        });
    });

    if dirty_streak {
        app.save_streak();
    }
    if let Some(spd) = trigger_replay {
        app.trigger_instant_replay(Some(spd));
    }
}

fn minigames_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let active = app.minigames.active_kind;
    let mut start_kind: Option<streamox_bot::MiniGameKind> = None;
    let mut stop_now = false;

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(tr(lang, "cross_platform_minigames"), 11.0, p.text_muted));
            status_chip(
                ui,
                if active == streamox_bot::MiniGameKind::None { p.text_dim } else { EMERALD },
                active.label(),
                p.text_primary,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if active != streamox_bot::MiniGameKind::None
                    && cta_button(ui, "Stop Game", LIVE_RED, Color32::WHITE, vec2(86.0, 24.0)).clicked()
                {
                    stop_now = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for kind in streamox_bot::MiniGameKind::all_playable() {
                if tool_button(ui, kind.label(), active == kind).clicked() {
                    start_kind = Some(kind);
                }
            }
        });
        ui.add_space(4.0);
        let hint = match active {
            streamox_bot::MiniGameKind::ChatRace => format!(
                "Racers: {} · Viewers type !join & !boost (Twitch + Kick + YT)",
                app.minigames.race.racers.len()
            ),
            streamox_bot::MiniGameKind::LiveTrivia => format!(
                "Answers: {} · Viewers type !a, !b, !c, or !d (editable trivia.json)",
                app.minigames.trivia.answers.len()
            ),
            streamox_bot::MiniGameKind::ChatBossFight => format!(
                "{} HP: {}/{} · Viewers type !attack or !heal",
                app.minigames.boss.boss_name, app.minigames.boss.hp, app.minigames.boss.max_hp
            ),
            streamox_bot::MiniGameKind::None => {
                "Add a Chat Mini-Game widget to your BRB or Just Chatting scene and launch in 1 click.".into()
            }
        };
        ui.label(RichText::new(hint).size(11.0).color(p.text_muted));
    });

    if let Some(k) = start_kind {
        app.start_minigame(k);
    }
    if stop_now {
        app.stop_minigame();
    }
}

fn quick_scenes_strip(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let active_id = app.scenes.active_scene_id.clone();
    let list: Vec<(String, String, Option<String>)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), s.hotkey.clone()))
        .collect();
    let mut switch_to = None;
    let mut create_first = false;

    // Row 1 Card: Quick Scenes (clean horizontal wrap, never collides with tools)
    let lang = app.config.language;
    card_frame().inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold(tr(lang, "quick_scenes"), 10.5, TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("F1-F6").monospace().size(10.5).color(TEXT_DIM));
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let p = palette();
            if list.is_empty() {
                ui.label(RichText::new(tr(lang, "no_scenes")).size(12.0).color(p.text_muted));
                if cta_button(ui, tr(lang, "create_first_scene"), ACCENT, ACCENT_TEXT, vec2(0.0, 26.0)).clicked() {
                    create_first = true;
                }
            } else {
                for (id, name, hk) in &list {
                    let active = *id == active_id;
                    let lbl = match hk {
                        Some(k) => format!("{name} [{k}]"),
                        None => name.clone(),
                    };
                    let (fill, stroke, col) = if active {
                        (p.accent, Stroke::NONE, p.accent_text)
                    } else {
                        (p.bg_surface, Stroke::new(p.border_w, p.border), p.text_primary)
                    };
                    let b = egui::Button::new(RichText::new(lbl).font(bold_font(12.0)).color(col))
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(p.ctrl_radius)
                        .min_size(vec2(0.0, 26.0));
                    if ui.add(b).clicked() && !active {
                        switch_to = Some(id.clone());
                    }
                }
            }
        });
    });

    // Row 2 Card: Studio Tools (strictly separated, wraps cleanly at every window width)
    card_frame().inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(bold(tr(lang, "studio_tools"), 10.5, TEXT_MUTED));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if tool_button(
                ui,
                if app.config.ghost_hud_locked { "Unlock HUD" } else { "Lock HUD" },
                app.config.ghost_hud_locked,
            )
            .on_hover_text("Toggle Ghost HUD click-through lock (F9)")
            .clicked()
            {
                app.config.ghost_hud_locked = !app.config.ghost_hud_locked;
                app.ghost_hud_applied_lock = None;
                app.save_config_quiet();
            }
            if tool_button(ui, "QR Remote", app.remote_server.is_some()).clicked() {
                app.remote_modal_open = true;
            }
            if tool_button(ui, "IRL Mode", app.irl_ingest.is_running() || app.irl_telemetry.connected)
                .on_hover_text("Open Home-PC IRL Mode & Disconnect Protection Wizard")
                .clicked()
            {
                app.irl_modal_open = true;
            }
            if tool_button(ui, "Live Draw", app.draw_editor.enabled)
                .on_hover_text("Toggle Live Draw / Telestrator on Stage (F10)")
                .clicked()
            {
                app.toggle_draw_mode();
            }
            if tool_button(ui, "Privacy", app.config.privacy_masks_enabled)
                .on_hover_text("Toggle Privacy Blur Masks (F7)")
                .clicked()
            {
                app.toggle_privacy_masks();
            }
            if tool_button(ui, "Mixer", app.config.audio_mixer_open).clicked() {
                app.config.audio_mixer_open = !app.config.audio_mixer_open;
                app.save_config_quiet();
            }
            if tool_button(ui, "Soundboard", app.config.soundboard_open)
                .on_hover_text("Toggle StreamOx Blerps / Soundboard")
                .clicked()
            {
                app.config.soundboard_open = !app.config.soundboard_open;
                app.save_config_quiet();
            }
            if tool_button(ui, "Save Clip", false)
                .on_hover_text("Save last 45s to clips/ (Hotkey: F8)")
                .clicked()
            {
                app.save_clip("Manual", "Dashboard clip".into());
            }
            let rb_on = app.replay_buffer.is_running();
            if tool_button(ui, if rb_on { "Replay ON" } else { "Replay OFF" }, rb_on)
                .on_hover_text("Toggle circular Replay Buffer (45s) for Hype Auto-Clipper")
                .clicked()
            {
                app.toggle_replay_buffer();
            }
            if tool_button(ui, "Bot", app.bot_panel_open)
                .on_hover_text("Toggle Pro Chat Bot, AutoMod, Timers, Quotes & Loyalty")
                .clicked()
            {
                app.bot_panel_open = !app.bot_panel_open;
            }
            if tool_button(
                ui,
                if app.automod.hate_raid_shield { "Raid Shield ON" } else { "Raid Shield" },
                app.automod.hate_raid_shield,
            )
            .on_hover_text("1-Click Anti-Hate-Raid Lockdown (Strict spam filter + /slow + /followers)")
            .clicked()
            {
                app.toggle_hate_raid_shield();
            }
            if tool_button(ui, "Mod Producer", app.producer_config.enabled && !app.producer_config.moderators.is_empty())
                .on_hover_text("Configure €0/month Moderator Remote Producer & Cloudflare Tunnel")
                .clicked()
            {
                app.open_settings_tab(crate::app::SettingsTab::Moderators);
            }
            if tool_button(ui, "Guest Cam Link", false)
                .on_hover_text("Copy 1-Click /guest browser camera invite link")
                .clicked()
            {
                let c = ui.ctx().clone();
                app.copy_guest_cam_invite_link(&c);
            }
            if tool_button(ui, if app.config.irl.map_hidden { "Show Map" } else { "Hide Map" }, app.config.irl.map_hidden)
                .on_hover_text("Instant Anti-Dox IRL Map hide/show toggle")
                .clicked()
            {
                app.config.irl.map_hidden = !app.config.irl.map_hidden;
                app.save_config_quiet();
            }
            if cta_button(
                ui,
                if app.global_panic_active { "ALL CLEAR" } else { "PANIC SHIELD" },
                LIVE_RED,
                Color32::WHITE,
                vec2(108.0, 26.0),
            )
            .clicked()
            {
                if app.global_panic_active {
                    app.resume_from_panic();
                } else {
                    app.trigger_global_panic();
                }
            }
        });
    });

    if create_first {
        app.scenes.add_scene("Scene 1");
        app.save_scenes_quiet();
    }
    if let Some(id) = switch_to {
        app.switch_scene(&id);
    }
}

fn stat_cell(ui: &mut egui::Ui, width: f32, dot: Option<Color32>, title: &str, value: &str, sub: &str) {
    let p = palette();
    ui.allocate_ui(vec2(width.max(96.0), 54.0), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if let Some(dc) = dot {
                    let (r, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.0, dc);
                }
                ui.label(bold(title, 10.0, p.text_muted));
            });
            ui.add(egui::Label::new(bold(value, 16.0, p.text_primary)).truncate());
            ui.add(egui::Label::new(RichText::new(sub).monospace().size(10.5).color(p.text_dim)).truncate());
        });
    });
}

fn telemetry_section(app: &StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold(tr(lang, "broadcast_overview"), 10.5, p.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let target = format!(
                    "{} · Target {} kbps",
                    app.config.active_destination_label(),
                    app.config.bitrate_kbps
                );
                ui.label(RichText::new(target).monospace().size(10.5).color(p.text_dim));
            });
        });
        ui.add_space(8.0);

        // Flat 4-column metric strip separated ONLY by crisp 1px vertical hairlines (zero nested cards, zero neon text soup)
        let col_w = ((ui.available_width() - 36.0) / 4.0).max(104.0);
        let (status_val, status_dot, status_sub) = match &app.state {
            StreamState::Live { test_mode: false } => ("LIVE".to_string(), LIVE_RED, fmt_uptime(app.stats.uptime_secs)),
            StreamState::Live { test_mode: true } => ("TEST".to_string(), AMBER, fmt_uptime(app.stats.uptime_secs)),
            StreamState::Reconnecting { attempt, .. } => ("RECONNECT".to_string(), AMBER, format!("Attempt #{attempt}")),
            StreamState::Starting => ("STARTING".to_string(), AMBER, "Connecting...".into()),
            StreamState::Stopping => ("STOPPING".to_string(), AMBER, "Closing...".into()),
            StreamState::Error(_) => ("ERROR".to_string(), LIVE_RED, "Check logs".into()),
            StreamState::Offline => ("OFFLINE".to_string(), p.text_dim, "Ready to broadcast".into()),
        };

        let live = matches!(app.state, StreamState::Live { .. });
        let bitrate_val = if live {
            format!("{:.0} kbps", app.stats.bitrate_kbps)
        } else {
            "0 kbps".to_string()
        };
        let fps_val = if live {
            format!("{:.1} FPS", app.stats.fps)
        } else {
            format!("{}.0 FPS", app.config.fps)
        };
        let ft = if live {
            app.frame_time_ms
        } else {
            1000.0 / app.config.fps.max(1) as f32
        };
        let enc_sub = if live && !app.stats.encoder_used.is_empty() {
            format!("{ft:.1} ms · {} · {} drop", app.stats.encoder_used, app.stats.dropped_frames)
        } else {
            format!("{ft:.1} ms · {}", app.config.encoder.short_label())
        };
        let twitch_live = matches!(app.twitch_state, TwitchConnectionState::Connected { .. });
        let kick_live = matches!(app.kick_state, TwitchConnectionState::Connected { .. });
        let yt_live = matches!(app.youtube_state, TwitchConnectionState::Connected { .. });
        let live_cnt = usize::from(twitch_live) + usize::from(kick_live) + usize::from(yt_live);
        let (feed_val, feed_dot, feed_sub) = if live_cnt >= 2 {
            ("Multi Live", EMERALD, "Unified Chat Active")
        } else if yt_live {
            ("YouTube", EMERALD, "Live Chat Connected")
        } else if kick_live {
            ("Kick", EMERALD, "Pusher Chat Connected")
        } else {
            match &app.twitch_state {
                TwitchConnectionState::Connected { authenticated: true, .. } => {
                    ("Connected", EMERALD, "Twitch Auth Chat")
                }
                TwitchConnectionState::Connected { authenticated: false, .. } => {
                    ("Read-Only", p.accent, "Twitch Anonymous")
                }
                TwitchConnectionState::Connecting | TwitchConnectionState::Reconnecting { .. } => {
                    ("Connecting", AMBER, "Twitch IRC")
                }
                TwitchConnectionState::Disconnected => match &app.kick_state {
                    TwitchConnectionState::Connecting | TwitchConnectionState::Reconnecting { .. } => {
                        ("Connecting", AMBER, "Kick Chat")
                    }
                    _ => ("Offline", p.text_dim, "Configure channel"),
                },
            }
        };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            stat_cell(ui, col_w, Some(status_dot), tr(lang, "status"), &status_val, &status_sub);
            toolbar_divider(ui, 48.0);
            stat_cell(
                ui,
                col_w,
                None,
                tr(lang, "bitrate"),
                &bitrate_val,
                &format!("{} kbps", app.config.bitrate_kbps),
            );
            toolbar_divider(ui, 48.0);
            stat_cell(ui, col_w, None, tr(lang, "frame_rate"), &fps_val, &enc_sub);
            toolbar_divider(ui, 48.0);
            stat_cell(ui, col_w, Some(feed_dot), tr(lang, "chat_feed"), feed_val, feed_sub);
        });

        ui.add_space(10.0);

        // Clean Bitrate Sparkline Chart
        let spark_h = 64.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), spark_h), Sense::hover());
        paint_sparkline(ui.painter(), rect, &app.bitrate_history, app.config.bitrate_kbps as f32);
    });
}

fn paint_sparkline(
    painter: &egui::Painter,
    rect: Rect,
    history: &std::collections::VecDeque<f32>,
    target_kbps: f32,
) {
    let p = palette();
    painter.rect_filled(rect, p.card_radius, p.bg_base);
    painter.rect_stroke(rect, p.card_radius, Stroke::new(p.border_w, p.border), StrokeKind::Inside);

    let pad_x = 10.0;
    let pad_y = 10.0;
    let inner = Rect::from_min_max(
        pos2(rect.left() + pad_x, rect.top() + pad_y),
        pos2(rect.right() - pad_x, rect.bottom() - pad_y),
    );
    let max_y = (target_kbps * 1.35).max(
        history.iter().copied().fold(0.0_f32, f32::max) * 1.15,
    ).max(1000.0);

    // Subtle target bitrate reference line in active theme accent
    let target_y = inner.bottom() - (target_kbps / max_y).clamp(0.0, 1.0) * inner.height();
    painter.hline(
        inner.left()..=inner.right(),
        target_y,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 80)),
    );
    painter.text(
        pos2(inner.right() - 2.0, target_y - 3.0),
        Align2::RIGHT_BOTTOM,
        format!("target {:.0}k", target_kbps),
        FontId::proportional(10.0),
        p.text_dim,
    );

    if history.len() < 2 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Bitrate history will stream here once live (last 60 samples)",
            FontId::proportional(11.5),
            p.text_dim,
        );
        return;
    }

    let n = history.len();
    let step_x = inner.width() / (n.saturating_sub(1).max(1)) as f32;
    let mut pts = Vec::with_capacity(n);
    for (i, &val) in history.iter().enumerate() {
        let x = inner.left() + i as f32 * step_x;
        let norm = (val / max_y).clamp(0.0, 1.0);
        let y = inner.bottom() - norm * inner.height();
        pts.push(pos2(x, y));
    }

    // Translucent theme-accent area fill under the line
    let fill_col = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 44);
    for seg in pts.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let quad = vec![a, b, pos2(b.x, inner.bottom()), pos2(a.x, inner.bottom())];
        painter.add(egui::Shape::convex_polygon(quad, fill_col, Stroke::NONE));
    }

    painter.add(egui::Shape::line(
        pts.clone(),
        Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 58)),
    ));
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.0_f32, p.accent_hover)));
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 3.5, p.accent_hover);
    }
}

fn stream_info_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold(tr(lang, "stream_info_manager"), 11.0, TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let badge = if app.config.has_helix_credentials() {
                    ("Helix Ready", EMERALD)
                } else {
                    ("Local Save", TEXT_DIM)
                };
                ui.label(RichText::new(badge.0).size(11.0).color(badge.1));
            });
        });
        ui.add_space(6.0);

        // Quick Title Presets
        let presets = app.config.title_presets.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Presets:").size(12.0).color(TEXT_DIM));
            for p in &presets {
                let active = app.config.stream_title == p.title && !p.title.is_empty();
                if pill_button(ui, &p.name, active).clicked() {
                    app.config.stream_title = p.title.clone();
                    app.config.stream_category = p.category.clone();
                    app.config.stream_tags = p.tags.clone();
                    app.save_config_quiet();
                }
            }
        });

        ui.add_space(8.0);
        let input_w = (ui.available_width() - 96.0).max(160.0);
        egui::Grid::new("dash_stream_info").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label(RichText::new("Title").color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut app.config.stream_title)
                    .hint_text("Enter your broadcast title...")
                    .desired_width(input_w),
            );
            ui.end_row();

            ui.label(RichText::new("Category").color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut app.config.stream_category)
                    .hint_text("Just Chatting, Software and Game Development...")
                    .desired_width(input_w),
            );
            ui.end_row();

            ui.label(RichText::new("Tags").color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut app.config.stream_tags)
                    .hint_text("English, Rust, Chill (comma separated)")
                    .desired_width(input_w),
            );
            ui.end_row();
        });

        // Searchable Kick / Twitch-style Category Picker + quick pills
        ui.add_space(6.0);
        let mut quick_cat: Option<String> = None;
        let cur_cat = app.config.stream_category.clone();
        ui.horizontal_wrapped(|ui| {
            if let Some(Some(picked)) = crate::ui::category_picker::show_category_picker_button(
                app,
                ui,
                "dash_cat_picker",
                &cur_cat,
                false,
                26.0,
            ) {
                quick_cat = Some(picked);
            }
            for &cat in STREAM_CATEGORY_PRESETS.iter().take(5) {
                let active = app.config.stream_category.eq_ignore_ascii_case(cat);
                if pill_button(ui, cat, active).clicked() {
                    quick_cat = Some(cat.to_string());
                }
            }
        });
        if let Some(c) = quick_cat {
            app.set_live_category(c, None);
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if cta_button(ui, "Update Stream Info", ACCENT, ACCENT_TEXT, vec2(150.0, 32.0)).clicked() {
                app.update_stream_info();
            }
            if let Some((msg, ok)) = &app.stream_info_status {
                let col = if *ok { EMERALD } else if msg.starts_with("ERROR") { LIVE_RED } else { TEXT_MUTED };
                ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(col)).truncate());
            }
        });
    });
}

fn macros_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let macros = app.config.macros.clone();
    let mut run_id: Option<String> = None;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold("MULTI-ACTION MACROS", 11.5, p.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("1-click chained studio actions").size(11.0).color(p.text_dim));
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            for m in &macros {
                let sub = format!("{} steps", m.steps.len());
                if action_tile(ui, vec2(146.0, 50.0), &m.name, &sub, false, Some(p.accent_hover)).clicked() {
                    run_id = Some(m.id.clone());
                }
            }
        });
    });
    if let Some(id) = run_id {
        app.run_macro_by_id(&id);
    }
}

fn live_poll_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let lang = app.config.language;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.label(bold(tr(lang, "cross_platform_poll"), 11.0, p.text_muted));
            let status = if app.live_poll.active {
                format!("LIVE · {}s · {} votes", app.live_poll.remaining_secs(), app.live_poll.total_votes())
            } else if app.live_poll.completed {
                format!(
                    "Winner: {}",
                    app.live_poll.winner_label.as_deref().unwrap_or("Tie")
                )
            } else {
                "Twitch + Kick + YT (!1 .. !5)".to_string()
            };
            ui.label(RichText::new(status).size(10.5).color(if app.live_poll.active { EMERALD } else { p.text_dim }));
        });
        ui.add_space(6.0);

        if app.live_poll.active {
            ui.label(bold(&app.live_poll.question, 13.0, p.text_primary));
            ui.add_space(4.0);
            let total = app.live_poll.total_votes().max(1);
            for (idx, opt) in app.live_poll.options.iter().enumerate() {
                let pct = opt.votes as f32 / total as f32;
                ui.horizontal(|ui| {
                    ui.label(bold(format!("!{}", idx + 1), 11.5, p.accent_hover));
                    ui.label(RichText::new(&opt.label).size(12.0).color(p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} ({:.0}%)", opt.votes, pct * 100.0))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                });
            }
            ui.add_space(6.0);
            if cta_button(ui, tr(lang, "end_poll"), LIVE_RED, Color32::WHITE, vec2(0.0, 26.0)).clicked() {
                if let Some((win, total_v)) = app.live_poll.finish() {
                    let bot = app.bot_config.resolved_bot_name();
                    let q = app.live_poll.question.clone();
                    app.bus.publish(StreamEvent::PollEnded { question: q, winner: win.clone(), total_votes: total_v });
                    app.bus.publish(StreamEvent::SendChat(format!("{bot}: Poll finished! Winner: {win} ({total_v} votes)")));
                }
            }
        } else {
            let full_w = ui.available_width();
            ui.add(
                egui::TextEdit::singleline(&mut app.poll_question_buf)
                    .hint_text("Poll question (e.g. Next game?)")
                    .desired_width(full_w),
            );
            ui.add_space(4.0);
            let half = ((full_w - 8.0) * 0.5).max(110.0);
            egui::Grid::new("poll_opts_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut app.poll_opt_bufs[0]).hint_text("Option 1 (!1)").desired_width(half));
                ui.add(egui::TextEdit::singleline(&mut app.poll_opt_bufs[1]).hint_text("Option 2 (!2)").desired_width(half));
                ui.end_row();
                ui.add(egui::TextEdit::singleline(&mut app.poll_opt_bufs[2]).hint_text("Option 3 (opt)").desired_width(half));
                ui.add(egui::TextEdit::singleline(&mut app.poll_opt_bufs[3]).hint_text("Option 4 (opt)").desired_width(half));
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut app.poll_duration_secs).range(15..=600).prefix("Dur ").suffix("s"));
                if cta_button(ui, tr(lang, "start_poll"), ACCENT, ACCENT_TEXT, vec2(0.0, 26.0)).clicked() {
                    let opts: Vec<String> = app
                        .poll_opt_bufs
                        .iter()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let q = app.poll_question_buf.trim().to_string();
                    if app.live_poll.start(q.clone(), opts.clone(), app.poll_duration_secs) {
                        let bot = app.bot_config.resolved_bot_name();
                        app.bus.publish(StreamEvent::PollStarted { question: q.clone(), options: opts });
                        app.bus.publish(StreamEvent::SendChat(format!("{bot} Poll: {q} — vote with !1, !2...")));
                    }
                }
            });
        }
    });
}

fn irl_sensors_and_youtube_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.label(bold(tr(lang, "irl_hr_youtube"), 11.0, p.text_muted));
            let bpm_txt = if app.hr_bpm > 0 {
                format!("{} BPM", app.hr_bpm)
            } else {
                "BPM --".to_string()
            };
            let bpm_col = if app.hr_bpm >= app.config.heart_rate.high_bpm_alert_threshold {
                LIVE_RED
            } else if app.hr_bpm > 0 {
                EMERALD
            } else {
                p.text_dim
            };
            ui.label(RichText::new(bpm_txt).monospace().size(11.0).color(bpm_col));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if tool_button(
                ui,
                if app.config.irl.map_hidden { tr(lang, "show_irl_map") } else { tr(lang, "hide_irl_map") },
                app.config.irl.map_hidden,
            )
            .clicked()
            {
                app.config.irl.map_hidden = !app.config.irl.map_hidden;
                app.save_config_quiet();
            }
            if ui.checkbox(&mut app.config.heart_rate.simulator_enabled, "HR Sim").changed() {
                app.save_config_quiet();
            }
            if app.config.heart_rate.simulator_enabled {
                ui.add(egui::Slider::new(&mut app.config.heart_rate.simulator_bpm, 55..=175).suffix(" BPM"));
            }
        });
        // Built-in YouTube Player quick controls when a YouTubeWidget is on the active scene
        let mut yt_dirty = false;
        if let Some(sc) = app.scenes.active_scene_mut() {
            for w in &mut sc.widgets {
                if let streamox_overlay::WidgetKind::YouTubeWidget {
                    url,
                    queue,
                    playing,
                    volume,
                    vod_exclude,
                    ..
                } = &mut w.kind
                {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold("YT Player", 11.5, YOUTUBE_RED));
                        if tool_button(ui, if *playing { "Pause" } else { "Play" }, *playing).clicked() {
                            *playing = !*playing;
                            yt_dirty = true;
                        }
                        if tool_button(ui, &format!("Next ({})", queue.len()), false).clicked() && !queue.is_empty() {
                            *url = queue.remove(0);
                            *playing = true;
                            yt_dirty = true;
                        }
                        yt_dirty |= ui.checkbox(vod_exclude, "VOD-Safe").changed();
                        yt_dirty |= ui.add(egui::Slider::new(volume, 0.0..=1.0).show_value(false)).changed();
                    });
                    break;
                }
            }
        }
        if yt_dirty {
            app.save_scenes_quiet();
        }
    });
}

fn tts_and_points_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.label(bold(tr(lang, "native_tts_points"), 11.0, p.text_muted));
            if app.tts.is_speaking() {
                if cta_button(ui, tr(lang, "skip_tts"), AMBER, Color32::from_rgb(18, 12, 0), vec2(0.0, 22.0)).clicked() {
                    app.tts.skip_current();
                }
            } else {
                ui.label(
                    RichText::new(if app.config.tts_enabled { "TTS Ready" } else { "TTS Off" })
                        .size(10.5)
                        .color(if app.config.tts_enabled { EMERALD } else { p.text_dim }),
                );
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut app.config.tts_enabled, "Enable TTS").changed() {
                app.save_config_quiet();
            }
            if tool_button(ui, "Test TTS", false).clicked() {
                app.speak_tts("StreamOx native text to speech is ready!".to_string());
            }
            if tool_button(ui, "Skip / Mute TTS", false).clicked() {
                app.tts.skip_current();
            }
        });
        ui.add_space(6.0);
        let top = app.points_store.leaderboard(5);
        if top.is_empty() {
            ui.label(
                RichText::new("Channel Points leaderboard: viewers earn points chatting (!points, !duel, !redeem, !leaderboard).")
                    .size(11.0)
                    .color(p.text_dim),
            );
        } else {
            ui.label(bold("TOP CHANNEL POINTS", 10.5, p.text_dim));
            for (i, (u, pts)) in top.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(bold(format!("#{}", i + 1), 11.5, p.accent_hover));
                    ui.label(RichText::new(u).size(12.0).color(p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{pts} pts")).monospace().size(11.5).color(p.text_muted));
                    });
                });
            }
        }
    });
}

fn action_tile(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    title: &str,
    sub: &str,
    active: bool,
    dot_col: Option<Color32>,
) -> egui::Response {
    let p = palette();
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let fill = if active {
        p.accent_tint
    } else if hovered {
        p.bg_hover
    } else {
        p.bg_surface
    };
    let border = if active {
        p.accent_hover
    } else if hovered {
        p.border_hover
    } else {
        p.border
    };
    let painter = ui.painter();
    painter.rect_filled(rect, p.card_radius, fill);
    painter.rect_stroke(rect, p.card_radius, Stroke::new(p.border_w, border), StrokeKind::Inside);

    if let Some(dc) = dot_col {
        painter.circle_filled(pos2(rect.right() - 12.0, rect.top() + 12.0), 4.0, dc);
    }

    painter.text(
        pos2(rect.left() + 11.0, rect.top() + 12.0),
        Align2::LEFT_TOP,
        title,
        bold_font(12.5),
        p.text_primary,
    );
    painter.text(
        pos2(rect.left() + 11.0, rect.bottom() - 11.0),
        Align2::LEFT_BOTTOM,
        sub,
        FontId::proportional(11.0),
        if active { p.accent_hover } else { p.text_muted },
    );
    resp
}

fn quick_actions_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(bold(tr(lang, "quick_actions"), 11.0, TEXT_MUTED));
        ui.add_space(8.0);

        let gap = 8.0;
        let cols = if ui.available_width() >= 420.0 { 4 } else { 2 };
        let tile_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(90.0);
        let tile_size = vec2(tile_w, 58.0);

        let mut actions: Vec<(&str, &str, bool, Option<Color32>, usize)> = vec![
            (
                "Slow Mode",
                if app.slow_mode { "Active (15s)" } else { "Off" },
                app.slow_mode,
                Some(if app.slow_mode { ACCENT_HOVER } else { TEXT_DIM }),
                0,
            ),
            (
                "Emote-Only",
                if app.emote_only { "Active" } else { "Off" },
                app.emote_only,
                Some(if app.emote_only { ACCENT_HOVER } else { TEXT_DIM }),
                1,
            ),
            (
                "Followers-Only",
                if app.followers_only { "Active (10m)" } else { "Off" },
                app.followers_only,
                Some(if app.followers_only { ACCENT_HOVER } else { TEXT_DIM }),
                2,
            ),
            ("Clear Chat", "Wipe feed", false, None, 3),
            ("Stream Marker", "Log timestamp", false, Some(AMBER), 4),
            (
                "BRB Overlay",
                if app.brb_active { "Showing on stage" } else { "Hidden" },
                app.brb_active,
                Some(if app.brb_active { LIVE_RED } else { TEXT_DIM }),
                5,
            ),
            ("Test Follow", "Fire alert", false, Some(ACCENT_HOVER), 6),
            ("Test Sub", "Fire alert", false, Some(PURPLE), 7),
            ("Donate €5", "Highlight tier", false, Some(EMERALD), 8),
            ("Donate €25", "Epic gold tier", false, Some(AMBER), 9),
        ];

        let mut triggered = None;
        for row in actions.chunks_mut(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(title, sub, active, dot, id) in row.iter() {
                    if action_tile(ui, tile_size, title, sub, active, dot).clicked() {
                        triggered = Some(id);
                    }
                }
            });
            ui.add_space(gap);
        }

        if let Some(id) = triggered {
            match id {
                0 => {
                    app.slow_mode = !app.slow_mode;
                    if app.slow_mode {
                        app.send_chat_command("/slow 15", "Enabled Slow Mode (15s)");
                    } else {
                        app.send_chat_command("/slowoff", "Disabled Slow Mode");
                    }
                }
                1 => {
                    app.emote_only = !app.emote_only;
                    if app.emote_only {
                        app.send_chat_command("/emoteonly", "Enabled Emote-Only chat");
                    } else {
                        app.send_chat_command("/emoteonlyoff", "Disabled Emote-Only chat");
                    }
                }
                2 => {
                    app.followers_only = !app.followers_only;
                    if app.followers_only {
                        app.send_chat_command("/followers 10m", "Enabled Followers-Only (10m)");
                    } else {
                        app.send_chat_command("/followersoff", "Disabled Followers-Only");
                    }
                }
                3 => app.clear_chat_local_and_remote(),
                4 => app.add_stream_marker(),
                5 => {
                    app.brb_active = !app.brb_active;
                    let state = if app.brb_active { "enabled" } else { "disabled" };
                    app.bus.system(format!("BRB overlay banner {state}"));
                }
                6 => app.trigger_test_alert(AlertKind::Follow),
                7 => app.trigger_test_alert(AlertKind::Sub),
                8 => app.trigger_test_donation(5.0),
                9 => app.trigger_test_donation(25.0),
                _ => {}
            }
        }
    });
}

fn stream_pet_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.label(bold(tr(lang, "stream_pet_companion"), 11.0, p.text_muted));
            ui.label(
                RichText::new(format!(
                    "Lv.{} ({}/{})",
                    app.pet_state.level,
                    app.pet_state.xp,
                    app.pet_state.xp_for_next_level()
                ))
                .monospace()
                .size(10.5)
                .color(p.text_primary),
            );
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            if ui
                .add(egui::TextEdit::singleline(&mut app.pet_state.name).desired_width(96.0))
                .lost_focus()
            {
                app.save_pet_state();
            }
            egui::ComboBox::from_id_salt("dash_pet_sp")
                .selected_text(app.pet_state.species.label())
                .width(106.0)
                .show_ui(ui, |ui| {
                    for sp in PetSpecies::all() {
                        if ui.selectable_value(&mut app.pet_state.species, sp, sp.label()).changed() {
                            // Sync any PetWidget in active scene too
                            if let Some(scene) = app.scenes.active_scene_mut() {
                                let mapped = match sp {
                                    PetSpecies::MiniOx => streamox_overlay::OverlayPetSpecies::MiniOx,
                                    PetSpecies::CyberCat => streamox_overlay::OverlayPetSpecies::CyberCat,
                                    PetSpecies::ArcticFox => streamox_overlay::OverlayPetSpecies::ArcticFox,
                                    PetSpecies::PixelDragon => streamox_overlay::OverlayPetSpecies::PixelDragon,
                                    PetSpecies::SlimeBuddy => streamox_overlay::OverlayPetSpecies::SlimeBuddy,
                                };
                                for w in &mut scene.widgets {
                                    if let streamox_overlay::WidgetKind::PetWidget { species, .. } = &mut w.kind {
                                        *species = mapped;
                                    }
                                }
                            }
                            app.save_pet_state();
                        }
                    }
                });
            if tool_button(ui, app.pet_state.style.short_label(), false)
                .on_hover_text("Switch between 8-Bit Pixel Art & Cute Drawn vector style")
                .clicked()
            {
                app.pet_state.style = match app.pet_state.style {
                    PetArtStyle::PixelArt => PetArtStyle::CuteDrawn,
                    PetArtStyle::CuteDrawn => PetArtStyle::PixelArt,
                };
                if let Some(scene) = app.scenes.active_scene_mut() {
                    let mapped = match app.pet_state.style {
                        PetArtStyle::PixelArt => streamox_overlay::OverlayPetStyle::PixelArt,
                        PetArtStyle::CuteDrawn => streamox_overlay::OverlayPetStyle::CuteDrawn,
                    };
                    for w in &mut scene.widgets {
                        if let streamox_overlay::WidgetKind::PetWidget { style, .. } = &mut w.kind {
                            *style = mapped;
                        }
                    }
                }
                app.save_pet_state();
            }
        });

        ui.add_space(6.0);
        // Hunger & Happiness bars (strict width budgeting so right % NEVER clips!)
        for (lbl, val, col) in [
            (tr(lang, "hunger"), app.pet_state.hunger, EMERALD),
            (tr(lang, "mood"), app.pet_state.happiness, p.accent),
        ] {
            let row_w = ui.available_width();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.allocate_ui(vec2(58.0, 16.0), |ui| {
                    ui.add(egui::Label::new(RichText::new(lbl).size(11.0).color(p.text_muted)).truncate());
                });
                let bar_w = (row_w - 58.0 - 40.0 - 16.0).max(48.0);
                let (r, _) = ui.allocate_exact_size(vec2(bar_w, 7.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(2), p.bg_surface);
                let fw = r.width() * (val / 100.0).clamp(0.0, 1.0);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(fw, 7.0)), CornerRadius::same(2), col);
                ui.allocate_ui(vec2(36.0, 16.0), |ui| {
                    ui.label(RichText::new(format!("{val:.0}%")).monospace().size(10.5).color(p.text_muted));
                });
            });
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            if cta_button(ui, tr(lang, "feed_pet"), ACCENT, ACCENT_TEXT, vec2(0.0, 26.0)).clicked() {
                app.trigger_pet_action(PetAction::Feed, None);
            }
            if tool_button(ui, tr(lang, "pet_pet"), false).clicked() {
                app.trigger_pet_action(PetAction::Pet, None);
            }
            if tool_button(ui, tr(lang, "play_pet"), false).clicked() {
                app.trigger_pet_action(PetAction::Play, None);
            }
            if tool_button(ui, if app.pet_state.sleeping { "Wake" } else { "Sleep" }, app.pet_state.sleeping).clicked() {
                app.trigger_pet_action(PetAction::ToggleSleep, None);
            }
            if ui.checkbox(&mut app.pet_state.chat_commands_enabled, "Chat !feed/!pet/!play").changed() {
                app.save_pet_state();
            }
        });
    });
}

fn counters_and_timers_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(bold("COUNTERS, STREAKS & TIMERS", 11.5, p.text_muted));
        ui.add_space(6.0);

        let mut changed = false;
        let mut pulsed = false;
        let mut has_counter = false;
        let mut has_timer = false;

        if let Some(scene) = app.scenes.active_scene_mut() {
            for w in &mut scene.widgets {
                match &mut w.kind {
                    streamox_overlay::WidgetKind::CounterWidget {
                        mode,
                        label,
                        value,
                        secondary_value,
                        step,
                        start_date,
                        ..
                    } => {
                        has_counter = true;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(bold(label.as_str(), 12.0, p.text_primary));
                            if *mode == streamox_overlay::CounterMode::WinLoss {
                                let wr = streamox_overlay::win_rate_pct(*value, *secondary_value);
                                ui.label(RichText::new(format!("W:{value}  L:{secondary_value} ({wr:.0}%)")).monospace().color(p.accent_hover));
                                if tool_button(ui, "+W", false).clicked() {
                                    *value += 1;
                                    pulsed = true;
                                    changed = true;
                                }
                                if tool_button(ui, "+L", false).clicked() {
                                    *secondary_value += 1;
                                    pulsed = true;
                                    changed = true;
                                }
                            } else {
                                let shown = streamox_overlay::days_since_date_str(start_date).unwrap_or(*value);
                                ui.label(bold(format!("{shown}"), 14.0, p.accent_hover));
                                if tool_button(ui, "-1", false).clicked() {
                                    start_date.clear();
                                    *value = (*value - (*step).max(1)).max(0);
                                    pulsed = true;
                                    changed = true;
                                }
                                if cta_button(ui, "+1", ACCENT, ACCENT_TEXT, vec2(38.0, 24.0)).clicked() {
                                    start_date.clear();
                                    *value += (*step).max(1);
                                    pulsed = true;
                                    changed = true;
                                }
                            }
                        });
                    }
                    streamox_overlay::WidgetKind::CountdownWidget {
                        mode,
                        label,
                        remaining_secs,
                        initial_secs,
                        running,
                        ..
                    } => {
                        has_timer = true;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(bold(label.as_str(), 12.0, p.text_primary));
                            ui.label(
                                bold(
                                    streamox_overlay::format_timer_secs(*remaining_secs),
                                    13.5,
                                    if *running { EMERALD } else { p.text_muted },
                                ),
                            );
                            if cta_button(ui, if *running { "Pause" } else { "Start" }, if *running { AMBER } else { ACCENT }, Color32::WHITE, vec2(58.0, 24.0)).clicked() {
                                *running = !*running;
                                changed = true;
                            }
                            if tool_button(ui, "+1m", false).clicked() {
                                *remaining_secs += 60.0;
                                changed = true;
                            }
                            if tool_button(ui, "+5m", false).clicked() {
                                *remaining_secs += 300.0;
                                changed = true;
                            }
                            if tool_button(ui, "-1m", false).clicked() {
                                *remaining_secs = (*remaining_secs - 60.0).max(0.0);
                                changed = true;
                            }
                            if ghost_button(ui, "Reset", false).clicked() {
                                *running = false;
                                *remaining_secs = if *mode == streamox_overlay::CountdownMode::CountUp { 0.0 } else { *initial_secs };
                                changed = true;
                            }
                        });
                    }
                    _ => {}
                }
            }
        }

        if !has_counter && !has_timer {
            ui.label(
                RichText::new("Add a Counter / Streak or Countdown / Subathon widget in Studio -> Layers -> + Add to control it live here.")
                    .size(11.5)
                    .color(p.text_dim),
            );
        }
        if pulsed {
            app.counter_pulse_at = Some(std::time::Instant::now());
        }
        if changed {
            app.save_scenes_quiet();
        }
    });
}

fn streamox_donates_card(ui: &mut egui::Ui) {
    let p = palette();
    card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("STREAMOX DONATES", 12.0, p.text_primary));
            egui::Frame::new()
                .fill(AMBER.gamma_multiply(0.18))
                .stroke(Stroke::new(1.0_f32, AMBER))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::symmetric(7, 2))
                .show(ui, |ui| {
                    ui.label(bold("COMING SOON", 10.0, AMBER));
                });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Native low-fee EU/Global donations with instant tiered StreamOx alerts — in development.")
                .size(11.5)
                .color(p.text_muted),
        );
    });
}

fn activity_feed_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold("LIVE ACTIVITY FEED", 11.5, TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if pill_button(ui, "Markers", app.activity_filter == ActivityFilter::Markers).clicked() {
                    app.activity_filter = ActivityFilter::Markers;
                }
                if pill_button(ui, "Alerts", app.activity_filter == ActivityFilter::Alerts).clicked() {
                    app.activity_filter = ActivityFilter::Alerts;
                }
                if pill_button(ui, "All", app.activity_filter == ActivityFilter::All).clicked() {
                    app.activity_filter = ActivityFilter::All;
                }
            });
        });

        // Show subtle live toast indicator if an alert is actively playing on stage
        if let Some(a) = &app.active_alert {
            let col = alert_kind_color(a.kind);
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(col.gamma_multiply(0.14))
                .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.6)))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(bold("ON STAGE", 10.5, col));
                        ui.label(RichText::new(a.kind.headline(&a.user)).size(12.5).color(TEXT_PRIMARY));
                    });
                });
        }

        ui.add_space(8.0);
        let feed_h = (ui.available_height().max(260.0)).min(460.0);
        egui::ScrollArea::vertical()
            .id_salt("activity_feed_scroll")
            .max_height(feed_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown_any = false;
                for item in &app.activity_feed {
                    let matches = match (app.activity_filter, &item.category) {
                        (ActivityFilter::All, _) => true,
                        (ActivityFilter::Alerts, ActivityCategory::Alert(k)) => k.is_alert(),
                        (ActivityFilter::Markers, ActivityCategory::Alert(AlertKind::Marker | AlertKind::HypeClip)) => true,
                        _ => false,
                    };
                    if !matches {
                        continue;
                    }
                    shown_any = true;
                    let (badge_txt, badge_col) = match item.category {
                        ActivityCategory::Alert(k) => (k.label(), alert_kind_color(k)),
                        ActivityCategory::System => ("SYSTEM", TEXT_MUTED),
                    };

                    egui::Frame::new()
                        .fill(BG_BASE)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CTRL_RADIUS)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                egui::Frame::new()
                                    .fill(badge_col.gamma_multiply(0.18))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(bold(badge_txt, 10.0, badge_col));
                                    });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(&item.timestamp).monospace().size(11.0).color(TEXT_DIM));
                                });
                            });
                            ui.add_space(3.0);
                            ui.label(bold(&item.headline, 13.0, TEXT_PRIMARY));
                            if !item.detail.is_empty() {
                                ui.label(RichText::new(&item.detail).size(11.5).color(TEXT_MUTED));
                            }
                        });
                    ui.add_space(6.0);
                }

                if !shown_any {
                    ui.add_space(36.0);
                    ui.vertical_centered(|ui| {
                        ui.label(bold("No activity yet", 13.5, TEXT_MUTED));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Trigger Test Follow / Test Sub or add a Stream Marker to preview live events.")
                                .size(12.0)
                                .color(TEXT_DIM),
                        );
                    });
                }
            });
    });
}
