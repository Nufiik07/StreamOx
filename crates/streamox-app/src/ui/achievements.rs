// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Non-intrusive Achievement Unlock Toast & Achievements Browser Modal.
//!
//! Pure `egui::Painter` vector trophy artwork — zero textures, zero background threads,
//! zero idle repaint overhead when no toast is sliding.

use std::collections::VecDeque;
use std::time::Instant;

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Margin, Order, Painter, Rect,
    RichText, Sense, Stroke, StrokeKind,
};
use streamox_core::{AchievementCategory, AchievementId, AchievementsState};

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::{
    bold, cta_button, ghost_button, hairline_border, palette, tool_button, AMBER, EMERALD,
    LIVE_RED,
};

const TOAST_DURATION_SECS: f32 = 4.5;
const TOAST_SLIDE_IN_SECS: f32 = 0.28;
const TOAST_SLIDE_OUT_START: f32 = 4.15;

/// Runtime UI state for the Achievements modal and toast notification queue.
#[derive(Default)]
pub struct AchievementsUiState {
    pub open: bool,
    pub filter: Option<AchievementCategory>,
    pub confirm_reset: bool,
    pub toast_queue: VecDeque<AchievementId>,
    pub active_toast: Option<(AchievementId, Instant)>,
}

impl AchievementsUiState {
    pub fn enqueue_toast(&mut self, id: AchievementId) {
        if self.active_toast.map(|(cur, _)| cur == id).unwrap_or(false) {
            return;
        }
        if !self.toast_queue.contains(&id) {
            self.toast_queue.push_back(id);
        }
    }
}

/// Draws a crisp circular/rounded vector trophy badge using `egui::Painter`.
fn paint_trophy_badge(painter: &Painter, rect: Rect, unlocked: bool, accent: Color32, muted: Color32) {
    let badge_col = if unlocked { accent } else { muted };
    let bg = if unlocked {
        accent.gamma_multiply(0.16)
    } else {
        Color32::from_rgba_unmultiplied(128, 134, 150, 22)
    };
    let border = if unlocked {
        accent.gamma_multiply(0.65)
    } else {
        Color32::from_rgba_unmultiplied(128, 134, 150, 48)
    };
    let cr = CornerRadius::same((rect.width() * 0.25).round() as u8);
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    icons::paint_icon(painter, rect.shrink(6.0), Icon::Trophy, badge_col);
}

/// Renders the compact slide-in Achievement Unlocked toast in the bottom-right corner.
/// Returns `true` if a toast is actively animating and needs smooth frame pacing.
pub fn show_toast(app: &mut StreamOxApp, ctx: &egui::Context) -> bool {
    if !app.config.show_achievement_notifications {
        app.achievements_ui.toast_queue.clear();
        app.achievements_ui.active_toast = None;
        return false;
    }

    if app.achievements_ui.active_toast.is_none() {
        if let Some(next_id) = app.achievements_ui.toast_queue.pop_front() {
            app.achievements_ui.active_toast = Some((next_id, Instant::now()));
        }
    }

    let Some((id, started_at)) = app.achievements_ui.active_toast else {
        return false;
    };

    let age = started_at.elapsed().as_secs_f32();
    if age >= TOAST_DURATION_SECS {
        app.achievements_ui.active_toast = None;
        return !app.achievements_ui.toast_queue.is_empty();
    }

    // Smooth cubic ease-out on enter, cubic ease-in on exit
    let slide_progress = if age < TOAST_SLIDE_IN_SECS {
        let t = (age / TOAST_SLIDE_IN_SECS).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    } else if age > TOAST_SLIDE_OUT_START {
        let t = ((age - TOAST_SLIDE_OUT_START) / (TOAST_DURATION_SECS - TOAST_SLIDE_OUT_START))
            .clamp(0.0, 1.0);
        1.0 - t.powi(3)
    } else {
        1.0
    };

    let p = palette();
    let lang = app.config.language;
    let accent = if id == AchievementId::AllUnlocked {
        AMBER
    } else {
        p.accent
    };
    let offset_x = -16.0 + (1.0 - slide_progress) * 340.0;
    let mut open_modal = false;
    let mut dismiss = false;

    egui::Area::new(egui::Id::new("streamox_achievement_toast"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, vec2(offset_x, -34.0))
        .show(ctx, |ui| {
            let resp = egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.85)))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(308.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (badge_rect, _) =
                            ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                        paint_trophy_badge(ui.painter(), badge_rect, true, accent, p.text_dim);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.label(bold(
                                    tr(lang, "ach_unlocked_toast"),
                                    10.0,
                                    accent,
                                ));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icons::icon_button(ui, Icon::CloseX, 18.0, false, tr(lang, "close")).clicked() {
                                        dismiss = true;
                                    }
                                });
                            });
                            ui.label(bold(tr(lang, id.title_i18n_key()), 13.0, p.text_primary));
                            ui.label(
                                RichText::new(tr(lang, id.desc_i18n_key()))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        });
                    });
                })
                .response;

            if resp.interact(Sense::click()).clicked() && !dismiss {
                open_modal = true;
            }
        });

    if dismiss {
        app.achievements_ui.active_toast = None;
    }
    if open_modal {
        app.achievements_ui.open = true;
    }

    // Request smooth animation only while sliding in/out; otherwise light repaint to clear on expiry
    age < TOAST_SLIDE_IN_SECS || age > TOAST_SLIDE_OUT_START
}

/// Renders the Achievements Modal (`Help -> Achievements` or Trophy button).
pub fn show_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.achievements_ui.open {
        return;
    }

    let p = palette();
    let lang = app.config.language;
    let divider = hairline_border(&p);
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(480.0, 760.0);
    let modal_h = (screen.height() - 64.0).clamp(400.0, 590.0);

    // Subtle dimmed backdrop
    egui::Area::new(egui::Id::new("achievements_modal_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            );
            if resp.clicked() {
                app.achievements_ui.open = false;
                app.achievements_ui.confirm_reset = false;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.achievements_ui.open = false;
        app.achievements_ui.confirm_reset = false;
        return;
    }

    let mut close_now = false;
    let mut do_reset = false;

    egui::Window::new("streamox_achievements_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(modal_w, modal_h))
        .frame(
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            // 1. Clean Header Bar
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 11))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        icons::paint_icon(ui.painter(), ir, Icon::Trophy, p.accent);
                        ui.add_space(4.0);
                        ui.label(bold(tr(lang, "achievements_title"), 15.0, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button(ui, Icon::CloseX, 24.0, false, tr(lang, "close")).clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            let hr = ui.max_rect();
            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));

            // 2. Overall Progress + Category Filters + Scrollable Achievement Cards
            let body_h = (modal_h - 94.0).max(200.0);
            ui.allocate_ui_with_layout(
                vec2(modal_w, body_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            let unlocked = app.achievements.unlocked_count();
                            let total = AchievementsState::TOTAL_COUNT;
                            let pct = app.achievements.completion_percent();
                            let ratio = app.achievements.completion_ratio();

                            // Progress summary row
                            ui.horizontal(|ui| {
                                let summary = tr(lang, "ach_progress_summary")
                                    .replace("{unlocked}", &unlocked.to_string())
                                    .replace("{total}", &total.to_string())
                                    .replace("{pct}", &pct.to_string());
                                ui.label(bold(&summary, 13.0, p.text_primary));

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let c = &app.achievements.counters;
                                    ui.label(
                                        RichText::new(format!(
                                            "{}: {}  ·  {}: {}  ·  {}: {}m",
                                            tr(lang, "ach_stat_streams"),
                                            c.total_streams_started,
                                            tr(lang, "ach_stat_recordings"),
                                            c.total_recordings_saved,
                                            tr(lang, "ach_stat_active_mins"),
                                            c.total_minutes_active,
                                        ))
                                        .size(11.0)
                                        .color(p.text_muted),
                                    );
                                });
                            });
                            ui.add_space(6.0);

                            // Overall progress bar
                            let bar_w = ui.available_width();
                            let (bar_r, _) =
                                ui.allocate_exact_size(vec2(bar_w, 7.0), Sense::hover());
                            ui.painter().rect_filled(bar_r, CornerRadius::same(4), p.bg_surface);
                            if ratio > 0.0 {
                                let fill_col = if unlocked >= total { AMBER } else { p.accent };
                                let fill_r = Rect::from_min_size(
                                    bar_r.min,
                                    vec2((bar_r.width() * ratio).max(6.0), bar_r.height()),
                                );
                                ui.painter().rect_filled(fill_r, CornerRadius::same(4), fill_col);
                            }

                            ui.add_space(10.0);

                            // Category filter pills
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                if tool_button(
                                    ui,
                                    tr(lang, "ach_filter_all"),
                                    app.achievements_ui.filter.is_none(),
                                )
                                .clicked()
                                {
                                    app.achievements_ui.filter = None;
                                }
                                for cat in AchievementCategory::ALL {
                                    let sel = app.achievements_ui.filter == Some(cat);
                                    if tool_button(ui, tr(lang, cat.i18n_key()), sel).clicked() {
                                        app.achievements_ui.filter = Some(cat);
                                    }
                                }
                            });

                            ui.add_space(10.0);

                            // Filtered achievements 2-column grid
                            let items: Vec<AchievementId> = AchievementId::ALL
                                .iter()
                                .copied()
                                .filter(|id| {
                                    app.achievements_ui
                                        .filter
                                        .map(|f| id.category() == f)
                                        .unwrap_or(true)
                                })
                                .collect();

                            let scroll_h = (ui.available_height() - 2.0).max(120.0);
                            egui::ScrollArea::vertical()
                                .id_salt("achievements_cards_scroll")
                                .max_height(scroll_h)
                                .show(ui, |ui| {
                                    let avail_w = ui.available_width();
                                    let cols = if avail_w >= 540.0 { 2 } else { 1 };
                                    let gap = 10.0;
                                    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
                                        .max(220.0);

                                    for row in items.chunks(cols) {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            for &id in row {
                                                render_achievement_card(
                                                    ui,
                                                    card_w,
                                                    id,
                                                    &app.achievements,
                                                    lang,
                                                );
                                            }
                                        });
                                        ui.add_space(8.0);
                                    }
                                });
                        });
                },
            );

            // 3. Pinned Footer Bar
            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if app.achievements_ui.confirm_reset {
                            ui.label(
                                RichText::new(tr(lang, "ach_reset_confirm"))
                                    .size(11.5)
                                    .color(LIVE_RED),
                            );
                            if cta_button(
                                ui,
                                tr(lang, "ach_reset_yes"),
                                LIVE_RED,
                                Color32::WHITE,
                                vec2(0.0, 26.0),
                            )
                            .clicked()
                            {
                                do_reset = true;
                            }
                            if ghost_button(ui, tr(lang, "settings_cancel"), false).clicked() {
                                app.achievements_ui.confirm_reset = false;
                            }
                        } else if ghost_button(ui, tr(lang, "ach_reset_progress"), false).clicked() {
                            app.achievements_ui.confirm_reset = true;
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if cta_button(
                                ui,
                                tr(lang, "close"),
                                p.accent,
                                p.accent_text,
                                vec2(74.0, 26.0),
                            )
                            .clicked()
                            {
                                close_now = true;
                            }
                        });
                    });
                });
        });

    if do_reset {
        app.reset_achievements();
        app.achievements_ui.confirm_reset = false;
    }
    if close_now {
        app.achievements_ui.open = false;
        app.achievements_ui.confirm_reset = false;
    }
}

fn render_achievement_card(
    ui: &mut egui::Ui,
    card_w: f32,
    id: AchievementId,
    state: &AchievementsState,
    lang: streamox_core::AppLanguage,
) {
    let p = palette();
    let unlocked = state.is_unlocked(id);
    let accent = if id == AchievementId::AllUnlocked {
        AMBER
    } else {
        p.accent
    };
    let fill = if unlocked { p.bg_surface } else { p.bg_base };
    let border = if unlocked {
        accent.gamma_multiply(0.55)
    } else {
        hairline_border(&p)
    };

    let resp = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(p.ctrl_radius)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width(card_w - 26.0);
            ui.set_max_width(card_w - 26.0);
            ui.set_min_height(66.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (badge_r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                paint_trophy_badge(ui.painter(), badge_r, unlocked, accent, p.text_dim);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        ui.label(bold(
                            tr(lang, id.title_i18n_key()),
                            12.5,
                            if unlocked { p.text_primary } else { p.text_muted },
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(ts) = state.unlock_timestamp(id) {
                                ui.label(
                                    RichText::new(ts)
                                        .monospace()
                                        .size(9.5)
                                        .color(EMERALD),
                                );
                            } else {
                                ui.label(
                                    RichText::new(tr(lang, "ach_locked"))
                                        .size(9.5)
                                        .color(p.text_dim),
                                );
                            }
                        });
                    });

                    ui.label(
                        RichText::new(tr(lang, id.desc_i18n_key()))
                            .size(11.0)
                            .color(if unlocked { p.text_muted } else { p.text_dim }),
                    );

                    // Counter-based achievement progress bar
                    if let Some((cur, target)) = state.progress(id) {
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            let ratio = (cur as f32 / target.max(1) as f32).clamp(0.0, 1.0);
                            let bw = (ui.available_width() - 44.0).max(60.0);
                            let (br, _) = ui.allocate_exact_size(vec2(bw, 5.0), Sense::hover());
                            ui.painter().rect_filled(br, CornerRadius::same(3), p.bg_elevated);
                            if ratio > 0.0 {
                                let fr = Rect::from_min_size(
                                    br.min,
                                    vec2((br.width() * ratio).max(4.0), br.height()),
                                );
                                ui.painter().rect_filled(
                                    fr,
                                    CornerRadius::same(3),
                                    if unlocked { EMERALD } else { accent },
                                );
                            }
                            ui.label(
                                RichText::new(format!("{cur}/{target}"))
                                    .monospace()
                                    .size(9.5)
                                    .color(p.text_muted),
                            );
                        });
                    }
                });
            });
        })
        .response;

    // Subtle 3px left accent strip on unlocked cards
    if unlocked {
        let strip = Rect::from_min_max(
            pos2(resp.rect.left() + 1.0, resp.rect.top() + 5.0),
            pos2(resp.rect.left() + 4.0, resp.rect.bottom() - 5.0),
        );
        ui.painter().rect_filled(strip, CornerRadius::same(2), accent);
    }
}
