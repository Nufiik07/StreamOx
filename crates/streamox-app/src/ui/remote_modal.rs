use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke};
use qrcode::QrCode;

/// Paints a crisp scannable QR code directly with `egui::Painter` (zero external image files).
pub fn paint_qr(ui: &mut egui::Ui, data: &str, size: f32) {
    let Ok(code) = QrCode::new(data.as_bytes()) else {
        ui.label(RichText::new("Failed to encode QR").color(LIVE_RED));
        return;
    };
    let quiet = 3usize;
    let mods = code.width();
    let total = mods + quiet * 2;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), Color32::WHITE);

    let cell = size / total as f32;
    for y in 0..mods {
        for x in 0..mods {
            if code[(x, y)] == qrcode::Color::Dark {
                let min = pos2(
                    rect.left() + (x + quiet) as f32 * cell,
                    rect.top() + (y + quiet) as f32 * cell,
                );
                let r = Rect::from_min_size(min, vec2(cell.ceil(), cell.ceil()));
                p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(0x05, 0x06, 0x08));
            }
        }
    }
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.remote_modal_open {
        return;
    }

    let mut close = false;
    let mut toggle_server = false;
    let mut copy_url: Option<String> = None;

    let running = app.remote_server.is_some();
    let url = app.remote_server.as_ref().map(|s| s.url());
    let pin = app.remote_server.as_ref().map(|s| s.pin.clone());
    let clients = app.remote_server.as_ref().map(|s| s.connected_clients()).unwrap_or(0);

    let frame = egui::Frame::new()
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(18))
        .shadow(egui::Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(180),
        });

    let modal = egui::Modal::new(egui::Id::new("mobile_remote_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(bold("QR Mobile Remote", 17.5, TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, TEXT_MUTED, TEXT_PRIMARY, "Close").clicked() {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new("Scan with your phone on the same Wi-Fi to control scenes, mic, clips & chat.")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(10.0);

            // Server toggle row
            egui::Frame::new()
                .fill(BG_BASE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (dot_r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                        ui.painter().circle_filled(
                            dot_r.center(),
                            4.0,
                            if running { EMERALD } else { TEXT_DIM },
                        );
                        ui.label(bold(
                            if running { "Remote Server Active" } else { "Remote Server Stopped" },
                            13.0,
                            TEXT_PRIMARY,
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut on = running;
                            if toggle_switch(ui, &mut on).changed() {
                                toggle_server = true;
                            }
                        });
                    });
                });

            ui.add_space(12.0);

            if let (Some(u), Some(p)) = (url, pin) {
                ui.vertical_centered(|ui| {
                    paint_qr(ui, &u, 210.0);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        status_chip(
                            ui,
                            if clients > 0 { EMERALD } else { ACCENT_HOVER },
                            &format!("{clients} connected"),
                            TEXT_PRIMARY,
                        );
                        status_chip(ui, ACCENT_HOVER, &format!("PIN: {p}"), TEXT_PRIMARY);
                    });
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(BG_BASE)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CTRL_RADIUS)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.hyperlink_to(
                                    RichText::new(&u).monospace().size(11.5).color(ACCENT_HOVER),
                                    &u,
                                );
                                if pill_button(ui, "Copy", false).clicked() {
                                    copy_url = Some(u.clone());
                                }
                            });
                        });
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.label(bold("Turn on Remote Server to generate a QR code", 13.5, TEXT_MUTED));
                    ui.label(
                        RichText::new(format!(
                            "Binds locally on port {} with a fresh 6-character security PIN.",
                            app.config.remote_port
                        ))
                        .size(11.5)
                        .color(TEXT_DIM),
                    );
                    ui.add_space(18.0);
                });
            }
        });

    if modal.should_close() {
        close = true;
    }
    if let Some(u) = copy_url {
        ctx.copy_text(u);
        app.bus.log("Copied Mobile Remote URL to clipboard");
    }
    if toggle_server {
        app.toggle_remote_server();
    }
    if close {
        app.remote_modal_open = false;
    }
}
