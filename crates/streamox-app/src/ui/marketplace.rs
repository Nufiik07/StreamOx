//! 100% Free Overlay Marketplace (Web-Ready `marketplace.json` Registry).
//! Desktop app stays focused strictly on free community overlays & packs.

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind,
};
use streamox_core::{MarketplacePack, PackCategory, WorkspaceMode};

/// Paints a live animated procedural 16:9 mini preview of a marketplace pack's overlay style & colors.
fn paint_pack_preview(
    painter: &egui::Painter,
    rect: Rect,
    pack: &MarketplacePack,
    time: f64,
    animate: bool,
) {
    let bg = parse_hex(&pack.preview_colors[0], BG_BASE);
    let card = parse_hex(&pack.preview_colors[1], BG_ELEVATED);
    let acc = parse_hex(&pack.preview_colors[2], ACCENT);
    let sec = parse_hex(&pack.preview_colors[3], ACCENT_HOVER);
    let is_pixel = pack.overlay_theme == "pixel_8bit";
    let is_stealth = pack.overlay_theme == "stealth_no_box";
    let cr = if is_pixel { CornerRadius::ZERO } else { CornerRadius::same(4) };
    let t = if animate { time as f32 } else { 0.0 };

    painter.rect_filled(rect, cr, bg);

    if is_pixel {
        let mut y = rect.top() + 4.0;
        while y < rect.bottom() {
            painter.hline(
                rect.left()..=rect.right(),
                y,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
            );
            y += 4.0;
        }
    }

    let w = rect.width();
    let h = rect.height();

    // Mini top-center Alert Banner (+ animated sweep)
    let alert_r = Rect::from_min_size(
        pos2(rect.left() + w * 0.28, rect.top() + h * 0.08),
        vec2(w * 0.44, h * 0.16),
    );
    if !is_stealth {
        painter.rect_filled(alert_r, cr, card);
        painter.rect_stroke(alert_r, cr, Stroke::new(1.0_f32, acc), StrokeKind::Inside);
        if animate {
            let phase = (t * 0.45).fract();
            let bw = alert_r.width() * 0.32;
            let bx = alert_r.left() + phase * (alert_r.width() - bw).max(1.0);
            painter.hline(bx..=(bx + bw), alert_r.top() + 1.0, Stroke::new(1.6_f32, sec));
        }
    }
    painter.rect_filled(
        Rect::from_min_size(alert_r.left_top() + vec2(3.0, 3.0), vec2(3.0, alert_r.height() - 6.0)),
        CornerRadius::ZERO,
        acc,
    );
    painter.rect_filled(
        Rect::from_min_size(
            alert_r.left_top() + vec2(11.0, alert_r.height() * 0.32),
            vec2(alert_r.width() * 0.52, 4.0),
        ),
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(240, 245, 255, 200),
    );

    // Mini top-right Live Badge (pulsing dot)
    let badge_r = Rect::from_min_size(
        pos2(rect.right() - w * 0.22, rect.top() + h * 0.08),
        vec2(w * 0.18, h * 0.11),
    );
    if !is_stealth {
        painter.rect_filled(badge_r, cr, card);
        painter.rect_stroke(badge_r, cr, Stroke::new(1.0_f32, acc.gamma_multiply(0.7)), StrokeKind::Inside);
    }
    let pulse = if animate { 0.55 + 0.45 * (t * 3.6).sin().abs() } else { 1.0 };
    painter.circle_filled(pos2(badge_r.left() + 6.0, badge_r.center().y), 2.5, LIVE_RED.gamma_multiply(pulse));

    // Mini bottom-left ChatBox
    let chat_r = Rect::from_min_size(
        pos2(rect.left() + w * 0.04, rect.top() + h * 0.42),
        vec2(w * 0.30, h * 0.50),
    );
    if !is_stealth {
        painter.rect_filled(chat_r, cr, card);
        painter.rect_stroke(
            chat_r,
            cr,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(chat_r.left_top() + vec2(1.0, 4.0), vec2(2.5, chat_r.height() - 8.0)),
            CornerRadius::ZERO,
            acc,
        );
    }
    for row in 0..4 {
        let ly = chat_r.top() + 8.0 + row as f32 * ((chat_r.height() - 14.0) / 4.0);
        let lw = chat_r.width() * (0.48 + ((row * 17) % 35) as f32 / 100.0);
        painter.rect_filled(
            Rect::from_min_size(pos2(chat_r.left() + 8.0, ly), vec2(12.0, 3.5)),
            CornerRadius::same(1),
            if row % 2 == 0 { acc } else { sec },
        );
        painter.rect_filled(
            Rect::from_min_size(pos2(chat_r.left() + 23.0, ly), vec2((lw - 22.0).max(10.0), 3.5)),
            CornerRadius::same(1),
            Color32::from_rgba_unmultiplied(220, 230, 245, 165),
        );
    }

    // Mini bottom-right Goal Bar or bouncing Pixel Pet preview
    if pack.id == "pack-pixel-pet" {
        let hop = if animate { (t * 6.0).sin().abs() * 5.0 } else { 0.0 };
        let px = rect.right() - w * 0.19 + if animate { (t * 1.4).sin() * 12.0 } else { 0.0 };
        let py = rect.bottom() - h * 0.22 - hop;
        painter.rect_filled(Rect::from_center_size(pos2(px, py), vec2(16.0, 14.0)), CornerRadius::ZERO, acc);
        painter.rect_filled(Rect::from_center_size(pos2(px - 6.0, py - 9.0), vec2(4.0, 4.0)), CornerRadius::ZERO, sec);
        painter.rect_filled(Rect::from_center_size(pos2(px + 6.0, py - 9.0), vec2(4.0, 4.0)), CornerRadius::ZERO, sec);
        painter.rect_filled(Rect::from_center_size(pos2(px - 3.0, py - 2.0), vec2(2.5, 2.5)), CornerRadius::ZERO, Color32::WHITE);
        painter.rect_filled(Rect::from_center_size(pos2(px + 3.0, py - 2.0), vec2(2.5, 2.5)), CornerRadius::ZERO, Color32::WHITE);
    } else {
        let goal_r = Rect::from_min_size(
            pos2(rect.right() - w * 0.34, rect.bottom() - h * 0.21),
            vec2(w * 0.30, h * 0.14),
        );
        if !is_stealth {
            painter.rect_filled(goal_r, cr, card);
            painter.rect_stroke(
                goal_r,
                cr,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
                StrokeKind::Inside,
            );
        }
        let bar_r = Rect::from_min_size(
            pos2(goal_r.left() + 5.0, goal_r.bottom() - 7.0),
            vec2((goal_r.width() - 10.0).max(8.0), 4.0),
        );
        painter.rect_filled(bar_r, cr, Color32::from_rgba_unmultiplied(255, 255, 255, 24));
        let fill_w = bar_r.width() * 0.64;
        painter.rect_filled(Rect::from_min_size(bar_r.min, vec2(fill_w, 4.0)), cr, acc);
        if animate {
            let sh = (t * 0.6).fract() * fill_w;
            painter.rect_filled(
                Rect::from_min_size(pos2(bar_r.left() + sh * 0.75, bar_r.top()), vec2((fill_w * 0.25).max(4.0), 4.0)),
                cr,
                Color32::from_rgba_unmultiplied(255, 255, 255, 110),
            );
        }
    }

    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, acc.gamma_multiply(0.55)), StrokeKind::Inside);
}

pub fn show(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let time = ui.ctx().input(|i| i.time);
    let animate = app.config.overlay_animations_enabled;

    egui::ScrollArea::vertical()
        .id_salt("marketplace_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            // Header bar — 100% Free Overlays Only
            card_frame().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(bold("FREE OVERLAYS & PACKS", 15.0, p.text_primary));
                        ui.label(
                            RichText::new(format!(
                                "{}  |  100% Free built-in & community overlay packs — zero paywalls",
                                app.marketplace.registry_name
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        status_chip(
                            ui,
                            EMERALD,
                            &format!("{} Free Packs", app.marketplace.packs.len()),
                            p.text_primary,
                        );
                    });
                });
            });

            // Search + Category Filter Strip + 1-Click Pack Color Sync
            let lang = app.config.language;
            card_frame().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.marketplace_search)
                            .hint_text("Search free overlays (Broadcast Pro, Kick, Pixel, Pet, Valorant...)")
                            .desired_width(240.0),
                    );
                    for cat in PackCategory::all_filters() {
                        if tool_button(ui, cat.label(), app.marketplace_category == cat).clicked() {
                            app.marketplace_category = cat;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.label(bold(tr(lang, "pack_accent_color"), 11.5, p.text_muted));
                    let mut c = parse_hex(&app.marketplace_pack_accent, p.accent);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                        app.marketplace_sync_accent = true;
                    }
                    ui.add(egui::TextEdit::singleline(&mut app.marketplace_pack_accent).desired_width(78.0));
                    if tool_button(ui, tr(lang, "sync_ui_accent"), false).clicked() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", p.accent.r(), p.accent.g(), p.accent.b());
                        app.marketplace_sync_accent = true;
                    }
                    ui.checkbox(&mut app.marketplace_sync_accent, "Apply on install");
                    if !app.scenes.is_empty() && tool_button(ui, "Recolor Current Scenes", false).clicked() {
                        let acc = app.marketplace_pack_accent.clone();
                        app.scenes.apply_accent_color(&acc);
                        app.program_scene = app.scenes.active_scene().cloned();
                        app.save_scenes_quiet();
                        app.bus.hud_notice(format!("Synced all scenes -> {acc}"));
                    }
                });
            });

            let q = app.marketplace_search.trim().to_lowercase();
            let filtered: Vec<MarketplacePack> = app
                .marketplace
                .packs
                .iter()
                .filter(|pack| {
                    let cat_ok = app.marketplace_category == PackCategory::All
                        || pack.category == app.marketplace_category;
                    let text_ok = q.is_empty()
                        || pack.name.to_lowercase().contains(&q)
                        || pack.description.to_lowercase().contains(&q)
                        || pack.author.to_lowercase().contains(&q)
                        || pack.tags.iter().any(|t| t.to_lowercase().contains(&q));
                    cat_ok && text_ok
                })
                .cloned()
                .collect();

            if filtered.is_empty() {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(18.0);
                        ui.label(bold("No matching free packs", 13.5, p.text_muted));
                        ui.label(
                            RichText::new("Clear the search filter to see all built-in free packs.")
                                .size(12.0)
                                .color(p.text_dim),
                        );
                        ui.add_space(18.0);
                    });
                });
                return;
            }

            let gap = 12.0;
            let avail = ui.available_width();
            let cols = if avail >= 920.0 {
                3
            } else if avail >= 560.0 {
                2
            } else {
                1
            };
            let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(240.0);
            let mut install_clicked: Option<MarketplacePack> = None;

            for row in filtered.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for pack in row {
                        let inner_w = (card_w - 28.0).max(180.0);
                        card_frame().show(ui, |ui| {
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.vertical(|ui| {
                                let prev_h = (inner_w * 9.0 / 16.0).clamp(108.0, 165.0);
                                let (prev_r, _) =
                                    ui.allocate_exact_size(vec2(inner_w, prev_h), Sense::hover());
                                paint_pack_preview(ui.painter(), prev_r, pack, time, animate);
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    ui.label(bold(&pack.name, 14.0, p.text_primary));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        egui::Frame::new()
                                            .fill(EMERALD.gamma_multiply(0.18))
                                            .stroke(Stroke::new(1.0_f32, EMERALD.gamma_multiply(0.7)))
                                            .corner_radius(p.ctrl_radius)
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(bold("FREE", 10.0, EMERALD));
                                            });
                                    });
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "by {}  |  {} scene(s)",
                                        pack.author, pack.scene_count
                                    ))
                                    .size(11.0)
                                    .color(p.accent_hover),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&pack.description)
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&pack.widget_summary)
                                        .size(10.5)
                                        .color(p.text_dim),
                                );
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        for tag in pack.tags.iter().take(3) {
                                            egui::Frame::new()
                                                .fill(p.bg_surface)
                                                .stroke(Stroke::new(1.0_f32, p.border))
                                                .corner_radius(p.ctrl_radius)
                                                .inner_margin(Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(tag)
                                                            .size(10.0)
                                                            .color(p.text_muted),
                                                    );
                                                });
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if cta_button(
                                            ui,
                                            "Install Pack",
                                            ACCENT,
                                            ACCENT_TEXT,
                                            vec2(98.0, 28.0),
                                        )
                                        .clicked()
                                        {
                                            install_clicked = Some(pack.clone());
                                        }
                                    });
                                });
                            });
                        });
                    }
                });
            }

            if let Some(pack) = install_clicked {
                app.marketplace_install_pending = Some(pack);
            }

            ui.add_space(16.0);
        });
}

/// Modal confirming "Add to Scenes" vs "Replace Scenes" when installing a Free Marketplace Pack.
pub fn show_modals(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();

    if let Some(pack) = app.marketplace_install_pending.clone() {
        let mut choice: Option<bool> = None; // false = merge, true = replace
        let mut cancel = false;

        let frame = egui::Frame::new()
            .fill(p.bg_elevated)
            .stroke(Stroke::new(p.border_w, p.border_hover))
            .corner_radius(p.card_radius)
            .inner_margin(Margin::same(18));

        let modal = egui::Modal::new(egui::Id::new("marketplace_install_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(bold(format!("Install {}", pack.name), 16.0, p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::icon_button_tinted(
                            ui,
                            Icon::CloseX,
                            22.0,
                            p.text_muted,
                            p.text_primary,
                            "Cancel",
                        )
                        .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new(&pack.widget_summary).size(12.0).color(p.text_muted));
                ui.add_space(8.0);
                let lang = app.config.language;
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut app.marketplace_sync_accent, tr(lang, "pack_accent_color"));
                    let mut c = parse_hex(&app.marketplace_pack_accent, p.accent);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                        app.marketplace_sync_accent = true;
                    }
                    if tool_button(ui, tr(lang, "sync_ui_accent"), false).clicked() {
                        app.marketplace_pack_accent = format!("#{:02X}{:02X}{:02X}", p.accent.r(), p.accent.g(), p.accent.b());
                        app.marketplace_sync_accent = true;
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if cta_button(ui, "Add to Scenes", ACCENT, ACCENT_TEXT, vec2(124.0, 30.0))
                        .clicked()
                    {
                        choice = Some(false);
                    }
                    if tool_button(ui, "Replace Scenes", false).clicked() {
                        choice = Some(true);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if modal.should_close() || cancel {
            app.marketplace_install_pending = None;
        } else if let Some(replace) = choice {
            let accent_ov = if app.marketplace_sync_accent {
                Some(app.marketplace_pack_accent.as_str())
            } else {
                None
            };
            if let Some(n) = app.scenes.install_marketplace_pack_with_accent(&pack.id, replace, accent_ov) {
                app.program_scene = app.scenes.active_scene().cloned();
                app.editor.selected_widget_id = None;
                app.editor.edit_mode = true;
                app.scene_transition_at = Some(std::time::Instant::now());
                app.save_scenes();
                app.set_workspace_mode(WorkspaceMode::Studio);
                let msg = format!("Installed '{}' ({n} scenes, 100% free)", pack.name);
                app.bus.log(msg.clone());
                app.bus.system(msg);
                app.bus.hud_notice(format!("Installed {}", pack.name));
            }
            app.marketplace_install_pending = None;
        }
    }
}
