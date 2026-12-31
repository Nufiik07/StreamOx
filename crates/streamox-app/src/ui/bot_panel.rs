use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke};
use streamox_bot::{BotCommand, BotTimer, CommandPermission};

/// Live Giveaway Manager card + collapsible Native Chat Bot commands/timers card for the Dashboard.
pub fn show_giveaway_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let (spinning, winner) = app.giveaway.poll_spin();

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold("LIVE GIVEAWAY MANAGER", 11.5, TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = app.giveaway.entrants.len();
                status_chip(
                    ui,
                    if app.giveaway.open { EMERALD } else { TEXT_DIM },
                    &format!("{count} entrants"),
                    TEXT_PRIMARY,
                );
            });
        });
        ui.add_space(8.0);

        let w = (ui.available_width() - 90.0).max(140.0);
        egui::Grid::new("dash_giveaway_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(RichText::new("Prize").color(TEXT_MUTED));
            ui.add(egui::TextEdit::singleline(&mut app.giveaway.prize).desired_width(w));
            ui.end_row();

            ui.label(RichText::new("Keyword").color(TEXT_MUTED));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.giveaway.keyword).desired_width(100.0));
                ui.label(RichText::new("Sub luck").color(TEXT_MUTED));
                ui.add(
                    egui::DragValue::new(&mut app.giveaway.sub_luck_multiplier)
                        .range(1..=5)
                        .suffix("x"),
                );
            });
            ui.end_row();
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if !app.giveaway.open {
                if cta_button(ui, "Open Entries", ACCENT, ACCENT_TEXT, vec2(114.0, 28.0)).clicked() {
                    app.giveaway.open_entries();
                    let kw = app.giveaway.keyword.clone();
                    let prize = app.giveaway.prize.clone();
                    app.bus.system(format!("Giveaway opened for '{prize}' — type {kw} to enter!"));
                    app.bus.hud_notice(format!("Giveaway OPEN ({kw})"));
                }
            } else if cta_button(ui, "Close Entries", LIVE_RED, Color32::WHITE, vec2(114.0, 28.0)).clicked() {
                app.giveaway.close_entries();
                app.bus.system(format!("Giveaway entries closed ({} entrants)", app.giveaway.entrants.len()));
            }

            let has_entrants = !app.giveaway.entrants.is_empty();
            if ui
                .add_enabled(
                    has_entrants,
                    egui::Button::new(RichText::new("Draw Winner").font(bold_font(12.5)).color(TEXT_PRIMARY))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0_f32, ACCENT_HOVER))
                        .corner_radius(PILL_RADIUS)
                        .min_size(vec2(98.0, 28.0)),
                )
                .clicked()
            {
                if let Some(chosen) = app.giveaway.draw_winner() {
                    let bot = app.bot_config.resolved_bot_name();
                    app.bus.system(format!("{bot}: Winner is @{chosen}!"));
                    app.bus.publish(streamox_core::StreamEvent::SendChat(format!("{bot}: Winner is @{chosen}!")));
                    app.bus.hud_notice(format!("Giveaway Winner: {chosen}!"));
                }
            }

            if winner.is_some()
                && has_entrants
                && pill_button(ui, "Reroll", false).clicked()
            {
                if let Some(chosen) = app.giveaway.draw_winner() {
                    app.bus.system(format!("Giveaway rerolled -> {chosen}"));
                }
            }
        });

        if let Some(spin) = spinning {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(ACCENT_TINT)
                .stroke(Stroke::new(1.0_f32, ACCENT_HOVER))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold(format!("Spinning...  {spin}"), 13.5, ACCENT_HOVER));
                });
        } else if let Some(win) = winner {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(EMERALD.gamma_multiply(0.16))
                .stroke(Stroke::new(1.0_f32, EMERALD))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold(format!("WINNER: {win}!"), 14.0, EMERALD));
                });
        }
    });
}

pub fn show_bot_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty = false;
    let mut remove_cmd: Option<usize> = None;
    let mut remove_timer: Option<usize> = None;

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold("NATIVE CHAT BOT & POINTS (bot.toml)", 11.5, p.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, &mut app.bot_config.enabled).changed() {
                    dirty = true;
                }
                ui.label(
                    RichText::new(if app.bot_config.enabled { "Active" } else { "Paused" })
                        .size(11.5)
                        .color(if app.bot_config.enabled { EMERALD } else { p.text_dim }),
                );
            });
        });

        // Prominent Bot Identity section with mandatory locked `Ox` suffix
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(p.bg_base)
            .stroke(Stroke::new(p.border_w, p.border))
            .corner_radius(p.ctrl_radius)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.label(bold("Bot Identity:", 12.0, p.text_muted));
                    dirty |= ui
                        .add(
                            egui::TextEdit::singleline(&mut app.bot_config.bot_name_prefix)
                                .hint_text("Stream")
                                .desired_width(110.0),
                        )
                        .changed();
                    // Locked accent-colored `Ox` suffix badge directly attached
                    egui::Frame::new()
                        .fill(p.accent)
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(bold("Ox", 12.5, p.accent_text));
                        });
                    ui.add_space(8.0);
                    ui.label(
                        bold(
                            format!("Active Bot Name: {}", app.bot_config.resolved_bot_name()),
                            12.0,
                            p.accent_hover,
                        ),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    dirty |= ui.checkbox(&mut app.bot_config.points_enabled, "Channel Points (!points !duel !redeem !leaderboard)").changed();
                    dirty |= ui.add(egui::DragValue::new(&mut app.bot_config.points_per_message).range(1..=200).prefix("+").suffix(" pts/msg")).changed();
                    dirty |= ui.add(egui::DragValue::new(&mut app.bot_config.redeem_sound_cost).range(0..=10_000).prefix("Redeem ").suffix(" pts")).changed();
                    dirty |= ui.add(egui::DragValue::new(&mut app.bot_config.pet_command_cost).range(0..=1000).prefix("Pet ").suffix(" pts")).changed();
                });
            });

        ui.add_space(6.0);
        ui.label(
            RichText::new("Variables: {user}  {uptime}  {game}  {count}")
                .size(11.0)
                .color(p.text_dim),
        );
        ui.add_space(6.0);

        for (i, cmd) in app.bot_config.commands.iter_mut().enumerate() {
            egui::Frame::new()
                .fill(BG_BASE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        dirty |= ui.checkbox(&mut cmd.enabled, "").changed();
                        dirty |= ui.add(egui::TextEdit::singleline(&mut cmd.trigger).desired_width(76.0)).changed();
                        dirty |= ui
                            .add(egui::TextEdit::singleline(&mut cmd.response).desired_width(210.0))
                            .changed();
                        dirty |= ui
                            .add(egui::DragValue::new(&mut cmd.cooldown_secs).range(0..=300).suffix("s"))
                            .changed();
                        egui::ComboBox::from_id_salt(("bot_perm", i))
                            .selected_text(cmd.permission.label())
                            .width(78.0)
                            .show_ui(ui, |ui| {
                                for p in CommandPermission::all() {
                                    if ui.selectable_value(&mut cmd.permission, p, p.label()).changed() {
                                        dirty = true;
                                    }
                                }
                            });
                        if icons::icon_button_tinted(ui, Icon::CloseX, 22.0, TEXT_MUTED, LIVE_RED, "Delete command").clicked() {
                            remove_cmd = Some(i);
                        }
                    });
                });
            ui.add_space(4.0);
        }

        ui.horizontal(|ui| {
            if pill_button(ui, "+ Add Command", false).clicked() {
                app.bot_config.commands.push(BotCommand::default());
                dirty = true;
            }
            if pill_button(ui, "+ Add Timer", false).clicked() {
                app.bot_config.timers.push(BotTimer::default());
                dirty = true;
            }
        });

        if !app.bot_config.timers.is_empty() {
            ui.add_space(8.0);
            ui.label(bold("TIMED ANNOUNCEMENTS", 10.5, TEXT_DIM));
            ui.add_space(4.0);
            for (i, t) in app.bot_config.timers.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(BG_BASE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            dirty |= ui.checkbox(&mut t.enabled, "").changed();
                            dirty |= ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(80.0)).changed();
                            dirty |= ui
                                .add(egui::TextEdit::singleline(&mut t.message).desired_width(210.0))
                                .changed();
                            dirty |= ui
                                .add(egui::DragValue::new(&mut t.interval_mins).range(1..=120).suffix("m"))
                                .changed();
                            dirty |= ui
                                .add(egui::DragValue::new(&mut t.min_chat_lines).range(0..=100).prefix("min "))
                                .changed();
                            if icons::icon_button_tinted(ui, Icon::CloseX, 22.0, TEXT_MUTED, LIVE_RED, "Delete timer").clicked() {
                                remove_timer = Some(i);
                            }
                        });
                    });
                ui.add_space(4.0);
            }
        }
    });

    if let Some(i) = remove_cmd {
        app.bot_config.commands.remove(i);
        dirty = true;
    }
    if let Some(i) = remove_timer {
        app.bot_config.timers.remove(i);
        dirty = true;
    }
    if dirty {
        app.save_bot_config();
    }
}
