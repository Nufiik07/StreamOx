//! End-of-Stream Recap Modal + 1-Click Copy YouTube Chapters.

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Layout, Margin, RichText, Stroke};
use streamox_core::{format_hms, format_youtube_chapters};

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    let Some(recap) = app.recap_modal.clone() else {
        return;
    };

    let p = palette();
    let mut close = false;
    let chapters_text = format_youtube_chapters(&recap.chapters);

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border_hover))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(18));

    let modal = egui::Modal::new(egui::Id::new("streamox_recap_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(500.0);
            ui.horizontal(|ui| {
                ui.label(bold("END-OF-STREAM RECAP", 16.0, p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, p.text_muted, p.text_primary, "Close").clicked() {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new("Great stream! Here is your session summary & YouTube chapters.")
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(10.0);

            // Key Metrics Grid
            egui::Grid::new("recap_stats_grid").num_columns(3).spacing([10.0, 8.0]).show(ui, |ui| {
                for (lbl, val) in [
                    ("DURATION", format_hms(recap.duration_secs)),
                    ("AVG / PEAK BITRATE", format!("{:.0} / {:.0} kbps", recap.avg_bitrate_kbps, recap.peak_bitrate_kbps)),
                    ("CHAT MESSAGES", recap.total_chat_messages.to_string()),
                ] {
                    card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_min_width(136.0);
                        ui.label(bold(lbl, 10.0, p.text_dim));
                        ui.label(bold(val, 15.0, p.accent_hover));
                    });
                }
                ui.end_row();
                for (lbl, val) in [
                    ("ALERTS", recap.alerts_count.to_string()),
                    ("CLIPS SAVED", recap.clips_count.to_string()),
                    ("CHAPTERS", recap.chapters.len().max(1).to_string()),
                ] {
                    card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_min_width(136.0);
                        ui.label(bold(lbl, 10.0, p.text_dim));
                        ui.label(bold(val, 15.0, p.text_primary));
                    });
                }
                ui.end_row();
            });

            if !recap.top_chatters.is_empty() {
                ui.add_space(10.0);
                section_label(ui, "TOP 3 ACTIVE CHATTERS");
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, (user, cnt)) in recap.top_chatters.iter().take(3).enumerate() {
                        status_chip(ui, p.accent_hover, &format!("#{} {} ({})", idx + 1, user, cnt), p.text_primary);
                    }
                });
            }

            ui.add_space(10.0);
            section_label(ui, "YOUTUBE CHAPTERS");
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.bg_base)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(&chapters_text).monospace().size(11.5).color(p.text_primary));
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if cta_button(ui, "Copy YouTube Chapters", ACCENT, ACCENT_TEXT, vec2(176.0, 30.0)).clicked() {
                    ctx.copy_text(chapters_text.clone());
                    app.bus.hud_notice("Copied YouTube Chapters!");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Done", false).clicked() {
                        close = true;
                    }
                });
            });
        });

    if modal.should_close() || close {
        app.recap_modal = None;
    }
}
