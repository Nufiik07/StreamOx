// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Pro 5-Sub-Tab Native Chat Bot Dashboard (Nightbot / StreamElements / Fossabot replacement)
//! + Built-in Live Giveaway Manager.

use crate::app::{BotUiTab, StreamOxApp};
use crate::theme::*;
use egui::{vec2, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke};
use streamox_bot::{
    AutoModAction, CustomCommand, LoyaltyStore, RankTier, RoleLevel, SmartTimer, TemplateContext,
};
use streamox_core::tr;

pub fn show_giveaway_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut announce_winner: Option<String> = None;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold("LIVE GIVEAWAY", 11.5, p.text_muted));
            let (dot, txt) = if app.giveaway.open {
                (EMERALD, format!("OPEN ({})", app.giveaway.entrants.len()))
            } else {
                (p.text_dim, format!("CLOSED ({})", app.giveaway.entrants.len()))
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                status_chip(ui, dot, &txt, p.text_primary);
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Keyword").size(12.0).color(p.text_muted));
            ui.add(egui::TextEdit::singleline(&mut app.giveaway.keyword).desired_width(82.0));
            ui.label(RichText::new("Prize").size(12.0).color(p.text_muted));
            ui.add(egui::TextEdit::singleline(&mut app.giveaway.prize).desired_width(136.0));
            ui.label(RichText::new("Sub Luck").size(12.0).color(p.text_muted));
            ui.add(
                egui::DragValue::new(&mut app.giveaway.sub_luck_multiplier)
                    .range(1..=10)
                    .suffix("x"),
            );
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if app.giveaway.open {
                if cta_button(ui, "Close Entries", AMBER, Color32::BLACK, vec2(104.0, 26.0)).clicked() {
                    app.giveaway.close_entries();
                }
            } else if cta_button(ui, "Open Entries", p.accent, p.accent_text, vec2(104.0, 26.0)).clicked() {
                app.giveaway.open_entries();
                app.bus.system(format!(
                    "Giveaway OPEN! Type {} in chat to win {}",
                    app.giveaway.keyword, app.giveaway.prize
                ));
            }
            let draw_lbl = if app.giveaway.winner.is_some() {
                "Reroll Winner"
            } else {
                "Draw Winner"
            };
            if pill_button(ui, draw_lbl, !app.giveaway.entrants.is_empty()).clicked() {
                if let Some(w) = app.giveaway.draw_winner() {
                    announce_winner = Some(w);
                }
            }
        });
        let (spin, win) = app.giveaway.poll_spin();
        if let Some(s) = spin {
            ui.add_space(4.0);
            ui.label(bold(format!("Spinning... {s}"), 13.0, AMBER));
        } else if let Some(w) = win {
            ui.add_space(4.0);
            ui.label(bold(format!("Winner: {w} ({})", app.giveaway.prize), 13.5, EMERALD));
        }
    });
    if let Some(w) = announce_winner {
        app.bus.system(format!("Giveaway drawing winner -> {w}!"));
        app.bus.hud_notice(format!("Giveaway Winner: {w}!"));
    }
}

pub fn show_bot_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let bot_name = app.bot_config.resolved_bot_name();

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());

        // Header bar
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("PRO CHAT BOT · {bot_name}"), 12.0, p.text_primary));
            if app.automod.hate_raid_shield {
                status_chip(ui, LIVE_RED, "SHIELD ACTIVE", LIVE_RED);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut en = app.bot_config.enabled;
                if ui.checkbox(&mut en, "Bot ON").changed() {
                    app.bot_config.enabled = en;
                    app.save_bot_config();
                }
            });
        });

        ui.add_space(6.0);

        // 5 clean flat sub-tabs
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let tabs = [
                (BotUiTab::Overview, tr(lang, "bot_overview")),
                (BotUiTab::Commands, tr(lang, "bot_commands")),
                (BotUiTab::Timers, tr(lang, "bot_timers")),
                (BotUiTab::AutoMod, tr(lang, "bot_automod")),
                (BotUiTab::LoyaltyFun, tr(lang, "bot_loyalty")),
            ];
            for (tab, label) in tabs {
                let active = app.bot_ui_tab == tab;
                if tool_button(ui, label, active).clicked() {
                    app.bot_ui_tab = tab;
                }
            }
        });

        ui.add_space(6.0);
        let sep_y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), sep_y, Stroke::new(1.0_f32, p.border));
        ui.add_space(8.0);

        match app.bot_ui_tab {
            BotUiTab::Overview => show_overview_tab(app, ui),
            BotUiTab::Commands => show_commands_tab(app, ui),
            BotUiTab::Timers => show_timers_tab(app, ui),
            BotUiTab::AutoMod => show_automod_tab(app, ui),
            BotUiTab::LoyaltyFun => show_loyalty_fun_tab(app, ui),
        }
    });
}

fn show_overview_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let mut dirty_bot = false;

    // Brand-signature `<Name>Ox` Identity editor
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Bot Identity:", 11.5, p.text_muted));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.bot_config.bot_name_prefix)
                            .desired_width(116.0)
                            .hint_text("Stream"),
                    )
                    .changed()
                {
                    dirty_bot = true;
                }
                egui::Frame::new()
                    .fill(p.accent_tint)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(bold("Ox", 11.5, p.accent_hover));
                    });
                ui.label(
                    RichText::new(format!("-> {}", app.bot_config.resolved_bot_name()))
                        .size(11.5)
                        .color(p.text_primary),
                );
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Zero AI/LLM overhead · Sub-millisecond native Rust execution · Runs in real time even when visual chat is paused.")
                    .size(11.0)
                    .color(p.text_dim),
            );
        });

    ui.add_space(8.0);

    // Anti-Hate-Raid 1-click lockdown strip
    egui::Frame::new()
        .fill(if app.automod.hate_raid_shield {
            LIVE_RED.gamma_multiply(0.18)
        } else {
            p.bg_base
        })
        .stroke(Stroke::new(
            1.0_f32,
            if app.automod.hate_raid_shield { LIVE_RED } else { p.border },
        ))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(bold(tr(lang, "hate_raid_shield"), 12.0, p.text_primary));
                    ui.label(
                        RichText::new("Enables strict burst filter + /slow 15 + /followers 10m in 1 click.")
                            .size(11.0)
                            .color(p.text_muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let lbl = if app.automod.hate_raid_shield {
                        "Disable Shield"
                    } else {
                        "Activate Shield"
                    };
                    let col = if app.automod.hate_raid_shield { LIVE_RED } else { AMBER };
                    let fg = if app.automod.hate_raid_shield { Color32::WHITE } else { Color32::BLACK };
                    if cta_button(ui, lbl, col, fg, vec2(118.0, 26.0)).clicked() {
                        app.toggle_hate_raid_shield();
                    }
                });
            });
        });

    ui.add_space(8.0);

    // Live Summary Metrics
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        status_chip(
            ui,
            p.accent,
            &format!("{} Commands", app.commands_store.commands.len()),
            p.text_primary,
        );
        status_chip(
            ui,
            p.accent,
            &format!("{} Timers", app.timers_store.timers.len()),
            p.text_primary,
        );
        status_chip(
            ui,
            AMBER,
            &format!("{} Ban Words", app.automod_config.banned_words.len()),
            p.text_primary,
        );
        status_chip(
            ui,
            EMERALD,
            &format!("{} Quotes", app.quote_store.quotes.len()),
            p.text_primary,
        );
        status_chip(
            ui,
            p.text_muted,
            &format!("{} Viewers", app.loyalty_store.viewers.len()),
            p.text_primary,
        );
        status_chip(
            ui,
            LIVE_RED,
            &format!("{} Mod Actions", app.automod.mod_log.len()),
            p.text_primary,
        );
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new("Built-in utilities always ready: !so @user · !title <...> · !game <...> · !permit @user · !uptime · !lurk · !commands · !quote · !watchtime · !rank · !points · !top")
            .size(10.5)
            .color(p.text_dim),
    );

    if dirty_bot {
        app.save_bot_config();
    }
}

fn show_commands_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty = false;
    let mut remove_idx: Option<usize> = None;
    let mut test_idx: Option<usize> = None;

    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.bot_cmd_search)
                .desired_width(150.0)
                .hint_text("Search !commands..."),
        );
        if tool_button(ui, "+ New Command", false).clicked() {
            app.commands_store.commands.push(CustomCommand::default());
            dirty = true;
        }
        if tool_button(ui, "Load Starter Pack", false)
            .on_hover_text("Adds editable !discord, !pc, !uptime, !lurk, !so, !deaths")
            .clicked()
        {
            let added = app.commands_store.load_starter_pack();
            if added > 0 {
                dirty = true;
                app.bus.system(format!("Loaded {added} starter bot commands"));
            }
        }
    });

    ui.add_space(4.0);
    ui.label(
        RichText::new("Variables: $(user) $(touser) $(game) $(title) $(uptime) $(count) $(random 1 100) $(points) $(watchtime) $(rank) $(streak) $(pet) $(query)")
            .size(10.5)
            .color(p.text_dim),
    );

    if !app.bot_test_output.is_empty() {
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(p.bg_base)
            .stroke(Stroke::new(1.0_f32, p.accent))
            .corner_radius(p.ctrl_radius)
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(bold("Test Output:", 11.0, p.accent_hover));
                    ui.label(RichText::new(&app.bot_test_output).size(11.5).color(p.text_primary));
                });
            });
    }

    ui.add_space(6.0);
    let q = app.bot_cmd_search.trim().to_lowercase();
    if app.commands_store.commands.is_empty() {
        ui.label(
            RichText::new("No custom commands yet — click '+ New Command' or 'Load Starter Pack'.")
                .size(11.5)
                .color(p.text_muted),
        );
    }

    egui::ScrollArea::vertical()
        .id_salt("bot_cmds_scroll")
        .max_height(260.0)
        .show(ui, |ui| {
            for (idx, cmd) in app.commands_store.commands.iter_mut().enumerate() {
                if !q.is_empty()
                    && !cmd.trigger.to_lowercase().contains(&q)
                    && !cmd.response.to_lowercase().contains(&q)
                {
                    continue;
                }
                egui::Frame::new()
                    .fill(p.bg_base)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            dirty |= ui.checkbox(&mut cmd.enabled, "").changed();
                            dirty |= ui
                                .add(egui::TextEdit::singleline(&mut cmd.trigger).desired_width(82.0))
                                .changed();
                            let mut aliases_s = cmd.aliases_csv();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut aliases_s)
                                        .desired_width(86.0)
                                        .hint_text("aliases"),
                                )
                                .changed()
                            {
                                cmd.set_aliases_csv(&aliases_s);
                                dirty = true;
                            }
                            egui::ComboBox::from_id_salt(("bot_cmd_role", idx))
                                .width(84.0)
                                .selected_text(cmd.role.label())
                                .show_ui(ui, |ui| {
                                    for r in RoleLevel::all() {
                                        if ui.selectable_value(&mut cmd.role, r, r.label()).changed() {
                                            dirty = true;
                                        }
                                    }
                                });
                            dirty |= ui
                                .add(egui::DragValue::new(&mut cmd.global_cooldown_secs).range(0..=600).prefix("G:").suffix("s"))
                                .changed();
                            dirty |= ui
                                .add(egui::DragValue::new(&mut cmd.user_cooldown_secs).range(0..=600).prefix("U:").suffix("s"))
                                .changed();
                            dirty |= ui
                                .add(egui::DragValue::new(&mut cmd.points_cost).range(0..=100_000).suffix("pts"))
                                .changed();
                            ui.label(RichText::new(format!("#{}", cmd.count)).size(10.5).color(p.text_dim));
                            if tool_button(ui, "Test", false).clicked() {
                                test_idx = Some(idx);
                            }
                            if ghost_button(ui, "Del", false).clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                        ui.add_space(3.0);
                        dirty |= ui
                            .add(
                                egui::TextEdit::singleline(&mut cmd.response)
                                    .desired_width(ui.available_width()),
                            )
                            .changed();
                    });
                ui.add_space(4.0);
            }
        });

    if let Some(i) = test_idx {
        if let Some(cmd) = app.commands_store.commands.get(i).cloned() {
            let uptime = app.formatted_uptime_human();
            let pet_s = format!("{} (Lv.{})", app.pet_state.name, app.pet_state.level);
            let ctx = TemplateContext {
                user: "TestViewer",
                touser: "FriendUser",
                game: &app.config.stream_category,
                title: &app.config.stream_title,
                uptime: &uptime,
                count: cmd.count,
                points: 420,
                watchtime: "3h 15m",
                rank: "Regular",
                streak: app.streak.current_streak_days,
                pet: &pet_s,
                query: "@FriendUser",
            };
            app.bot_test_output = app.command_engine.test_command(&cmd, "@FriendUser", &ctx);
        }
    }
    if let Some(i) = remove_idx {
        app.commands_store.commands.remove(i);
        dirty = true;
    }
    if dirty {
        app.save_commands();
    }
}

fn show_timers_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty = false;
    let mut remove_idx: Option<usize> = None;

    ui.horizontal_wrapped(|ui| {
        if tool_button(ui, "+ Add Timer", false).clicked() {
            app.timers_store.timers.push(SmartTimer::default());
            dirty = true;
        }
        if tool_button(ui, "Starter Timers", false).clicked() {
            if app.timers_store.add_starter_timers() > 0 {
                dirty = true;
            }
        }
        ui.label(
            RichText::new("Rotates cleanly — skips when chat is quiet or offline.")
                .size(11.0)
                .color(p.text_dim),
        );
    });
    ui.add_space(6.0);

    if app.timers_store.timers.is_empty() {
        ui.label(
            RichText::new("No timers configured yet. Click '+ Add Timer' to create a scheduled announcement.")
                .size(11.5)
                .color(p.text_muted),
        );
    }

    for (idx, t) in app.timers_store.timers.iter_mut().enumerate() {
        egui::Frame::new()
            .fill(p.bg_base)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(p.ctrl_radius)
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    dirty |= ui.checkbox(&mut t.enabled, "").changed();
                    dirty |= ui
                        .add(egui::TextEdit::singleline(&mut t.name).desired_width(110.0))
                        .changed();
                    dirty |= ui
                        .add(egui::DragValue::new(&mut t.interval_mins).range(1..=180).suffix("m"))
                        .changed();
                    dirty |= ui
                        .add(egui::DragValue::new(&mut t.min_chat_lines).range(0..=200).suffix(" lines"))
                        .changed();
                    dirty |= ui.checkbox(&mut t.online_only, "Online only").changed();
                    if ghost_button(ui, "Del", false).clicked() {
                        remove_idx = Some(idx);
                    }
                });
                ui.add_space(3.0);
                dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut t.message)
                            .desired_width(ui.available_width()),
                    )
                    .changed();
            });
        ui.add_space(4.0);
    }

    if let Some(i) = remove_idx {
        app.timers_store.timers.remove(i);
        dirty = true;
    }
    if dirty {
        app.save_timers();
    }
}

fn show_automod_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty = false;

    ui.horizontal_wrapped(|ui| {
        dirty |= ui.checkbox(&mut app.automod_config.enabled, "AutoMod Enabled").changed();
        ui.label(RichText::new("Default:").size(11.5).color(p.text_muted));
        egui::ComboBox::from_id_salt("automod_def_act")
            .width(106.0)
            .selected_text(app.automod_config.default_action.label())
            .show_ui(ui, |ui| {
                for a in AutoModAction::all() {
                    if ui.selectable_value(&mut app.automod_config.default_action, a, a.label()).changed() {
                        dirty = true;
                    }
                }
            });
        dirty |= ui.checkbox(&mut app.automod_config.strike_ladder_enabled, "Strike Ladder").changed();
        dirty |= ui.checkbox(&mut app.automod_config.strike_3_ban, "3rd = Ban").changed();
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Exempt:").size(11.0).color(p.text_muted));
        ui.label(RichText::new("Host (Always)").size(11.0).color(EMERALD));
        dirty |= ui.checkbox(&mut app.automod_config.exempt_moderators, "Mods").changed();
        dirty |= ui.checkbox(&mut app.automod_config.exempt_vips, "VIPs").changed();
        dirty |= ui.checkbox(&mut app.automod_config.exempt_subscribers, "Subs").changed();
    });

    ui.add_space(6.0);

    // Spam & Link Protection
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                dirty |= ui.checkbox(&mut app.automod_config.link_blocker_enabled, "Block Links").changed();
                dirty |= ui.checkbox(&mut app.automod_config.caps_guard_enabled, "CAPS").changed();
                if app.automod_config.caps_guard_enabled {
                    dirty |= ui.add(egui::DragValue::new(&mut app.automod_config.caps_max_percent).range(50..=100).suffix("%")).changed();
                }
                dirty |= ui.checkbox(&mut app.automod_config.symbol_flood_enabled, "Symbols").changed();
                if app.automod_config.symbol_flood_enabled {
                    dirty |= ui.add(egui::DragValue::new(&mut app.automod_config.symbol_max_percent).range(40..=100).suffix("%")).changed();
                }
                dirty |= ui.checkbox(&mut app.automod_config.copypasta_enabled, "Copy-Pasta").changed();
                dirty |= ui.checkbox(&mut app.automod_config.zalgo_enabled, "Zalgo").changed();
                dirty |= ui.checkbox(&mut app.automod_config.hate_raid_auto_detect, "Auto Hate-Raid").changed();
            });
            if app.automod_config.link_blocker_enabled {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Allowed domains:").size(11.0).color(p.text_muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.bot_new_domain)
                            .desired_width(130.0)
                            .hint_text("twitch.tv"),
                    );
                    if tool_button(ui, "+ Allow", false).clicked() && !app.bot_new_domain.trim().is_empty() {
                        app.automod_config.allowed_domains.push(app.bot_new_domain.trim().to_lowercase());
                        app.bot_new_domain.clear();
                        dirty = true;
                    }
                });
                let mut rm_dom: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, d) in app.automod_config.allowed_domains.iter().enumerate() {
                        if ghost_button(ui, &format!("{d} ×"), false).clicked() {
                            rm_dom = Some(i);
                        }
                    }
                });
                if let Some(i) = rm_dom {
                    app.automod_config.allowed_domains.remove(i);
                    dirty = true;
                }
            }
        });

    ui.add_space(6.0);

    // Banned Words & Wildcard Filter + Import/Export .txt
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.bot_new_ban_word)
                .desired_width(160.0)
                .hint_text("word or wildcard*"),
        );
        if tool_button(ui, "+ Ban Word", false).clicked()
            && app.automod_config.add_banned_word(&app.bot_new_ban_word, None)
        {
            app.bot_new_ban_word.clear();
            dirty = true;
        }
        if tool_button(ui, "Import .txt", false).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Text list", &["txt"]).pick_file() {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    let added = app.automod_config.import_blacklist_txt(&raw);
                    dirty = true;
                    app.bus.system(format!("AutoMod: imported {added} banned word(s)"));
                }
            }
        }
        if tool_button(ui, "Export .txt", false).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Text list", &["txt"])
                .set_file_name("streamox_blacklist.txt")
                .save_file()
            {
                let _ = std::fs::write(&path, app.automod_config.export_blacklist_txt());
                app.bus.system("AutoMod: exported blacklist .txt");
            }
        }
    });

    let mut rm_word: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (i, r) in app.automod_config.banned_words.iter().enumerate() {
            if ghost_button(ui, &format!("{} ×", r.pattern), false).clicked() {
                rm_word = Some(i);
            }
        }
    });
    if let Some(i) = rm_word {
        app.automod_config.banned_words.remove(i);
        dirty = true;
    }

    // Live Moderation Log with 1-click "Add Word to Blacklist"
    ui.add_space(6.0);
    ui.label(bold(format!("MODERATION LOG ({})", app.automod.mod_log.len()), 10.5, p.text_muted));
    let mut quick_ban_word: Option<String> = None;
    egui::ScrollArea::vertical()
        .id_salt("automod_log_scroll")
        .max_height(130.0)
        .show(ui, |ui| {
            if app.automod.mod_log.is_empty() {
                ui.label(RichText::new("No blocked messages yet.").size(11.0).color(p.text_dim));
            }
            for entry in app.automod.mod_log.iter().take(40) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&entry.timestamp).monospace().size(10.5).color(p.text_dim));
                    ui.label(bold(&entry.user, 11.0, LIVE_RED));
                    ui.label(RichText::new(format!("[{} #{}] {}", entry.action.label(), entry.strike, entry.reason)).size(11.0).color(AMBER));
                    ui.label(RichText::new(&entry.message).size(11.0).color(p.text_muted));
                    if let Some(first_word) = entry.message.split_whitespace().find(|w| w.len() >= 4) {
                        if ghost_button(ui, "+Blacklist", false)
                            .on_hover_text(format!("Add '{first_word}' to Banned Words"))
                            .clicked()
                        {
                            quick_ban_word = Some(first_word.to_string());
                        }
                    }
                });
            }
        });
    if let Some(w) = quick_ban_word {
        if app.automod_config.add_banned_word(&w, None) {
            dirty = true;
        }
    }

    if dirty {
        app.save_automod();
    }
}

fn show_loyalty_fun_tab(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty_loyalty = false;
    let mut dirty_quotes = false;

    // 1. Fun Channel-Points Games toggles
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("FUN CHAT GAMES", 10.5, p.text_muted));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.fun_games_cfg.gamble_enabled, "!gamble");
                ui.checkbox(&mut app.fun_games_cfg.slots_enabled, "!slots");
                ui.checkbox(&mut app.fun_games_cfg.duel_enabled, "!duel");
                ui.checkbox(&mut app.fun_games_cfg.eightball_enabled, "!8ball");
                ui.checkbox(&mut app.fun_games_cfg.coinflip_enabled, "!coinflip");
                ui.add(egui::DragValue::new(&mut app.fun_games_cfg.cooldown_secs).range(0..=120).prefix("CD:").suffix("s"));
                ui.add(egui::DragValue::new(&mut app.fun_games_cfg.min_bet).range(1..=10_000).prefix("Min:"));
                ui.add(egui::DragValue::new(&mut app.fun_games_cfg.max_bet).range(10..=1_000_000).prefix("Max:"));
            });
        });

    ui.add_space(6.0);

    // 2. Quotes editor (`quotes.toml`)
    ui.label(bold(format!("QUOTES ({})", app.quote_store.quotes.len()), 10.5, p.text_muted));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.bot_new_quote)
                .desired_width((ui.available_width() - 90.0).max(120.0))
                .hint_text("Add a memorable stream quote..."),
        );
        if tool_button(ui, "+ Quote", false).clicked() {
            let txt = app.bot_new_quote.trim().to_string();
            if app.quote_store.add_quote(&txt, "Broadcaster", &app.config.stream_category).is_some() {
                app.bot_new_quote.clear();
                dirty_quotes = true;
            }
        }
    });
    let mut del_q: Option<u64> = None;
    egui::ScrollArea::vertical()
        .id_salt("bot_quotes_scroll")
        .max_height(100.0)
        .show(ui, |ui| {
            for q in app.quote_store.quotes.iter().rev().take(25) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("#{}", q.id), 11.0, p.accent_hover));
                    ui.label(RichText::new(format!("\"{}\" — {} [{}]", q.text, q.game, q.date)).size(11.0).color(p.text_primary));
                    if ghost_button(ui, "×", false).clicked() {
                        del_q = Some(q.id);
                    }
                });
            }
        });
    if let Some(id) = del_q {
        if app.quote_store.delete_by_id(id) {
            dirty_quotes = true;
        }
    }

    ui.add_space(6.0);

    // 3. Loyalty Ranks + Searchable Viewer Table
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("LOYALTY RANKS", 10.5, p.text_muted));
        if tool_button(ui, "+ Rank", false).clicked() {
            app.loyalty_store.ranks.push(RankTier {
                name: "Elite".into(),
                min_watch_mins: 600,
                min_points: 2500,
            });
            dirty_loyalty = true;
        }
    });
    let mut rm_rank: Option<usize> = None;
    let can_rm_rank = app.loyalty_store.ranks.len() > 1;
    for (i, r) in app.loyalty_store.ranks.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            dirty_loyalty |= ui.add(egui::TextEdit::singleline(&mut r.name).desired_width(96.0)).changed();
            dirty_loyalty |= ui.add(egui::DragValue::new(&mut r.min_watch_mins).range(0..=100_000).suffix("m")).changed();
            dirty_loyalty |= ui.add(egui::DragValue::new(&mut r.min_points).range(0..=10_000_000).suffix("pts")).changed();
            if can_rm_rank && ghost_button(ui, "×", false).clicked() {
                rm_rank = Some(i);
            }
        });
    }
    if let Some(i) = rm_rank {
        app.loyalty_store.ranks.remove(i);
        dirty_loyalty = true;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(bold(format!("VIEWERS ({})", app.loyalty_store.viewers.len()), 10.5, p.text_muted));
        ui.add(
            egui::TextEdit::singleline(&mut app.bot_viewer_search)
                .desired_width(140.0)
                .hint_text("Search viewer..."),
        );
    });
    let vq = app.bot_viewer_search.trim().to_lowercase();
    let mut keys: Vec<String> = app
        .loyalty_store
        .viewers
        .iter()
        .filter(|(_, v)| vq.is_empty() || v.username.to_lowercase().contains(&vq))
        .map(|(k, _)| k.clone())
        .collect();
    keys.sort_by(|a, b| {
        let pa = app.loyalty_store.viewers.get(a).map(|v| v.points).unwrap_or(0);
        let pb = app.loyalty_store.viewers.get(b).map(|v| v.points).unwrap_or(0);
        pb.cmp(&pa).then_with(|| a.cmp(b))
    });
    egui::ScrollArea::vertical()
        .id_salt("bot_viewers_scroll")
        .max_height(120.0)
        .show(ui, |ui| {
            for k in keys.iter().take(40) {
                let rank = app.loyalty_store.rank_for(k);
                if let Some(v) = app.loyalty_store.viewers.get_mut(k) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(&v.username, 11.5, p.text_primary));
                        ui.label(RichText::new(format!("[{rank}]")).size(10.5).color(p.accent_hover));
                        dirty_loyalty |= ui.add(egui::DragValue::new(&mut v.points).range(0..=10_000_000).suffix(" pts")).changed();
                        dirty_loyalty |= ui.add(egui::DragValue::new(&mut v.watch_mins).range(0..=1_000_000).suffix("m")).changed();
                        ui.label(RichText::new(LoyaltyStore::format_watchtime(v.watch_mins)).size(10.5).color(p.text_dim));
                        dirty_loyalty |= ui.checkbox(&mut v.local_vip, "VIP").changed();
                    });
                }
            }
        });

    if dirty_quotes {
        app.save_quotes();
    }
    if dirty_loyalty {
        app.save_loyalty();
    }
}
