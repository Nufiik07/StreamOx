use crate::app::StreamOxApp;
use crate::theme::*;
use egui::{Align, Layout, Margin, RichText, Stroke};

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    let p = palette();
    egui::TopBottomPanel::bottom("log_bar")
        .exact_height(26.0)
        .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::symmetric(12, 0)))
        .show(ctx, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                match &app.ffmpeg_version {
                    Some(_) => status_chip(ui, EMERALD, "FFmpeg OK", p.text_muted),
                    None => status_chip(ui, LIVE_RED, "FFmpeg missing", LIVE_RED),
                }
                status_chip(ui, p.accent_hover, app.config.encoder.short_label(), p.text_muted);
                let (w, h) = app.config.resolution.dimensions();
                status_chip(ui, p.text_dim, &format!("{w}x{h} | {}fps", app.config.fps), p.text_muted);
                if app.config.mic_muted {
                    status_chip(ui, LIVE_RED, "Mic muted", LIVE_RED);
                }
                if let Some((title, _, source, true)) = &app.now_playing {
                    let short: String = title.chars().take(26).collect();
                    status_chip(ui, p.accent_hover, &format!("{source}: {short}"), p.text_primary);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = format!("Logs ({})", app.logs.len());
                    if ghost_button(ui, &label, app.logs_open).clicked() {
                        app.logs_open = !app.logs_open;
                    }
                    if let Some(last) = app.logs.back() {
                        let color = if last.contains("ERROR") {
                            LIVE_RED
                        } else if last.contains("WARNING") {
                            AMBER
                        } else {
                            TEXT_DIM
                        };
                        ui.add(
                            egui::Label::new(RichText::new(last).monospace().size(11.0).color(color))
                                .truncate(),
                        );
                    }
                });
            });
            let r = ui.max_rect();
            ui.painter().hline(
                (r.left() - 12.0)..=(r.right() + 12.0),
                r.top() - 0.5,
                Stroke::new(p.border_w, p.border),
            );
        });

    if app.logs_open {
        egui::TopBottomPanel::bottom("log_drawer")
            .exact_height(150.0)
            .frame(egui::Frame::new().fill(p.bg_base).inner_margin(Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    section_label(ui, "ENGINE LOGS");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Clear", false).clicked() {
                            app.logs.clear();
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for l in &app.logs {
                            let color = if l.contains("ERROR") {
                                LIVE_RED
                            } else if l.contains("WARNING") {
                                AMBER
                            } else {
                                TEXT_MUTED
                            };
                            ui.label(RichText::new(l).monospace().size(11.5).color(color));
                        }
                    });
            });
    }
}
