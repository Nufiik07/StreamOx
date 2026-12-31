//! Freely movable, resizable, modular 1-Monitor Ghost HUD (Win32 capture-excluded & click-through).

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke,
    TextFormat,
};
use streamox_core::{ChatPlatform, GhostHudAccent, GhostHudCorner, GhostHudLayout, StreamState};
use streamox_emotes::{tokenize_message, EmoteSpan};
use streamox_overlay::{ensure_readable_on_dark, fallback_user_color, parse_hex_color};

pub const GHOST_HUD_TITLE: &str = "StreamOx Ghost HUD";

pub fn preset_xy(corner: GhostHudCorner, win_size: [f32; 2]) -> [f32; 2] {
    let margin = 24.0;
    let (sw, sh) = crate::win_hud::primary_screen_size();
    match corner {
        GhostHudCorner::TopLeft | GhostHudCorner::Custom => [margin, margin],
        GhostHudCorner::TopRight => [(sw - win_size[0] - margin).max(margin), margin],
        GhostHudCorner::BottomLeft => [margin, (sh - win_size[1] - 64.0).max(margin)],
        GhostHudCorner::BottomRight => [
            (sw - win_size[0] - margin).max(margin),
            (sh - win_size[1] - 64.0).max(margin),
        ],
    }
}

fn hud_accent_color(accent: GhostHudAccent) -> Color32 {
    match accent {
        GhostHudAccent::Cobalt => ACCENT_HOVER,
        GhostHudAccent::Stealth => BORDER_HOVER,
        GhostHudAccent::Emerald => EMERALD,
        GhostHudAccent::Crimson => LIVE_RED,
    }
}

/// Renders the transparent, borderless, freely movable & resizable Ghost HUD viewport.
pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.config.ghost_hud_enabled {
        app.ghost_hud_applied_lock = None;
        return;
    }

    let opacity = app.config.ghost_hud_opacity.clamp(0.0, 0.90);
    let rcfg = app.config.chat_readability.clone();
    let font_size = rcfg.font_size.clamp(11.0, 22.0);
    let max_lines = app.config.ghost_hud_max_lines.clamp(3, 15);
    let locked = app.config.ghost_hud_locked;
    let accent = hud_accent_color(app.config.ghost_hud_accent);
    let layout_mode = app.config.ghost_hud_layout;
    let fade_secs = app.config.ghost_hud_fade_secs;

    let init_w = app.config.ghost_hud_width.clamp(220.0, 900.0);
    let init_h = app.config.ghost_hud_height.clamp(90.0, 900.0);
    let init_pos = [app.config.ghost_hud_x, app.config.ghost_hud_y];

    let mut close = false;
    let mut toggle_lock = false;
    let mut measured_rect: Option<Rect> = None;

    let builder = egui::ViewportBuilder::default()
        .with_title(GHOST_HUD_TITLE)
        .with_inner_size([init_w, init_h])
        .with_min_inner_size([220.0, 90.0])
        .with_position(init_pos)
        .with_decorations(false)
        .with_resizable(!locked)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(locked);

    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("streamox_ghost_hud"),
        builder,
        |ctx, _class| {
            // Apply snap/reset programmatic position changes immediately when requested
            if let Some(new_pos) = app.ghost_hud_pending_pos.take() {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(new_pos[0], new_pos[1])));
            }
            if let Some(new_sz) = app.ghost_hud_pending_size.take() {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(new_sz[0], new_sz[1])));
            }

            // Track live window position & size while unlocked so it persists across restarts
            if !locked {
                if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                    let inner = ctx.input(|i| i.viewport().inner_rect).unwrap_or(outer);
                    measured_rect = Some(Rect::from_min_size(outer.min, inner.size()));
                }
            }

            let bg_alpha = (opacity * 245.0).round() as u8;
            let border_col = if !locked {
                accent
            } else if opacity <= 0.02 {
                Color32::TRANSPARENT
            } else {
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 105)
            };

            let frame = egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(8, 10, 15, bg_alpha))
                .stroke(Stroke::new(if !locked { 1.5_f32 } else { 1.0_f32 }, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 8));

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::TRANSPARENT))
                .show(ctx, |ui| {
                    let panel_rect = ui.max_rect();
                    frame.show(ui, |ui| {
                        ui.set_min_size(vec2((panel_rect.width() - 22.0).max(160.0), (panel_rect.height() - 18.0).max(60.0)));

                        // ---- UNLOCKED DRAG HEADER BAR (hidden completely when Locked!) ----
                        if !locked {
                            let drag_frame = egui::Frame::new()
                                .fill(ACCENT_TINT)
                                .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.7)))
                                .corner_radius(CTRL_RADIUS)
                                .inner_margin(Margin::symmetric(8, 4));
                            let resp = drag_frame.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(bold("Drag anywhere | Resize edges | F9 Lock", 10.5, TEXT_PRIMARY));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if icons::icon_button_tinted(ui, Icon::CloseX, 20.0, TEXT_MUTED, LIVE_RED, "Hide HUD").clicked() {
                                            close = true;
                                        }
                                        if tool_button(ui, "Lock", true).clicked() {
                                            toggle_lock = true;
                                        }
                                    });
                                });
                            });
                            if resp.response.interact(Sense::drag()).dragged() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                            ui.add_space(6.0);
                        }

                        // ---- TELEMETRY HEADER / STRIP ----
                        let show_any_telemetry = app.config.ghost_hud_show_status
                            || app.config.ghost_hud_show_health
                            || app.config.ghost_hud_show_viewers;

                        if show_any_telemetry {
                            let render_telemetry = |ui: &mut egui::Ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                                    if app.config.ghost_hud_show_status {
                                        let (dot_col, label) = match &app.state {
                                            StreamState::Live { test_mode: false } => (LIVE_RED, "LIVE"),
                                            StreamState::Live { test_mode: true } => (AMBER, "TEST"),
                                            _ => (TEXT_DIM, "OFFLINE"),
                                        };
                                        let (dr, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 3.5, dot_col);
                                        ui.label(bold(label, 11.5, if dot_col == TEXT_DIM { TEXT_MUTED } else { dot_col }));
                                        ui.label(
                                            RichText::new(fmt_uptime(app.stats.uptime_secs))
                                                .monospace()
                                                .size(11.0)
                                                .color(TEXT_PRIMARY),
                                        );
                                    }
                                    if app.config.ghost_hud_show_health {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}fps | {:.0}k | {:.0}ms",
                                                app.stats.fps, app.stats.bitrate_kbps, app.frame_time_ms
                                            ))
                                            .monospace()
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                        );
                                    }
                                    if app.config.ghost_hud_show_viewers {
                                        ui.label(RichText::new("0 viewers").size(11.0).color(accent));
                                    }
                                });
                            };

                            if layout_mode == GhostHudLayout::TopStripWithChat {
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(15, 19, 28, ((opacity + 0.12).min(0.95) * 235.0) as u8))
                                    .stroke(Stroke::new(1.0_f32, BORDER))
                                    .corner_radius(CTRL_RADIUS)
                                    .inner_margin(Margin::symmetric(8, 4))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        render_telemetry(ui);
                                    });
                            } else {
                                render_telemetry(ui);
                            }
                        }

                        // ---- ALERT TOAST / TRANSIENT NOTICE ----
                        if app.config.ghost_hud_show_alerts {
                            if let Some((txt, at)) = &app.hud_notice {
                                if at.elapsed().as_secs_f32() < 4.5 {
                                    ui.add_space(5.0);
                                    egui::Frame::new()
                                        .fill(accent.gamma_multiply(0.18))
                                        .stroke(Stroke::new(1.0_f32, accent))
                                        .corner_radius(CTRL_RADIUS)
                                        .inner_margin(Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(bold(txt, 11.5, TEXT_PRIMARY));
                                        });
                                }
                            }
                        }

                        // ---- NOW PLAYING (Chrome Bridge) ----
                        if let Some((title, artist, source, true)) = &app.now_playing {
                            ui.add_space(4.0);
                            let txt = if artist.is_empty() {
                                format!("{source}: {title}")
                            } else {
                                format!("{source}: {title} - {artist}")
                            };
                            ui.add(egui::Label::new(RichText::new(txt).size(10.5).color(accent)).truncate());
                        }

                        // ---- MINI LIVE CHAT FEED ----
                        if app.config.ghost_hud_show_chat {
                            if show_any_telemetry {
                                ui.add_space(5.0);
                                let y = ui.cursor().top();
                                ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0_f32, BORDER));
                                ui.add_space(5.0);
                            }

                            let visible_msgs: Vec<_> = app
                                .chat_pacer
                                .visible
                                .iter()
                                .filter(|e| {
                                    if e.item.deleted {
                                        return false;
                                    }
                                    if fade_secs > 0.5 {
                                        e.item.received_at.elapsed().as_secs_f32() < fade_secs
                                    } else {
                                        true
                                    }
                                })
                                .cloned()
                                .collect();
                            let start = visible_msgs.len().saturating_sub(max_lines);
                            let emo_flags = app.emote_flags();

                            if visible_msgs.is_empty() {
                                ui.label(
                                    RichText::new("Waiting for live chat...")
                                        .size((font_size - 1.0).max(10.0))
                                        .color(TEXT_DIM),
                                );
                            } else {
                                let w = ui.available_width();
                                let show_plat = app.config.has_kick_channel() || app.config.has_youtube_chat();
                                ui.spacing_mut().item_spacing.y = rcfg.line_density.item_gap_y();
                                for entry in &visible_msgs[start..] {
                                    let m = &entry.item;
                                    let alpha_mul = if fade_secs > 0.5 {
                                        let rem = fade_secs - m.received_at.elapsed().as_secs_f32();
                                        (rem / 2.0).clamp(0.0, 1.0)
                                    } else {
                                        1.0
                                    };
                                    let ucol = ensure_readable_on_dark(
                                        m.color
                                            .as_deref()
                                            .map(parse_hex_color)
                                            .unwrap_or_else(|| fallback_user_color(&m.user)),
                                    )
                                    .gamma_multiply(alpha_mul);
                                    let tcol = TEXT_PRIMARY.gamma_multiply(alpha_mul);
                                    let spans = tokenize_message(&m.text, &app.emotes.catalog, emo_flags);
                                    let has_emo = spans.iter().any(|s| matches!(s, EmoteSpan::Emote(_)));
                                    let repeat_suffix = if entry.repeat_count > 1 {
                                        format!("  ×{}", entry.repeat_count)
                                    } else {
                                        String::new()
                                    };

                                    if !has_emo {
                                        let mut job = egui::text::LayoutJob::default();
                                        job.wrap.max_width = w;
                                        if show_plat && !rcfg.focus_hide_badges {
                                            let (pbg, pfg) = match m.platform {
                                                ChatPlatform::Twitch => (TWITCH_PURPLE, Color32::WHITE),
                                                ChatPlatform::Kick => (KICK_GREEN, Color32::from_rgb(0x06, 0x12, 0x04)),
                                                ChatPlatform::YouTube => (YOUTUBE_RED, Color32::WHITE),
                                            };
                                            job.append(
                                                &format!(" {} ", m.platform.short_label()),
                                                0.0,
                                                TextFormat {
                                                    font_id: bold_font((font_size - 3.0).max(9.0)),
                                                    color: pfg.gamma_multiply(alpha_mul),
                                                    background: pbg.gamma_multiply(alpha_mul),
                                                    ..Default::default()
                                                },
                                            );
                                            job.append(" ", 0.0, TextFormat { font_id: egui::FontId::proportional(font_size), ..Default::default() });
                                        }
                                        job.append(
                                            &format!("{}  ", m.user),
                                            0.0,
                                            TextFormat { font_id: bold_font(font_size), color: ucol, ..Default::default() },
                                        );
                                        job.append(
                                            &m.text,
                                            0.0,
                                            TextFormat {
                                                font_id: egui::FontId::proportional(font_size),
                                                color: tcol,
                                                ..Default::default()
                                            },
                                        );
                                        if !repeat_suffix.is_empty() {
                                            job.append(
                                                &repeat_suffix,
                                                0.0,
                                                TextFormat {
                                                    font_id: bold_font((font_size - 1.5).max(10.0)),
                                                    color: accent.gamma_multiply(alpha_mul),
                                                    ..Default::default()
                                                },
                                            );
                                        }
                                        ui.label(job);
                                    } else {
                                        let mut rendered_emotes = 0usize;
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(3.0, 1.0);
                                            ui.label(bold(&m.user, font_size, ucol));
                                            for sp in &spans {
                                                match sp {
                                                    EmoteSpan::Text(t) if !t.trim().is_empty() => {
                                                        ui.label(RichText::new(t.trim()).size(font_size).color(tcol));
                                                    }
                                                    EmoteSpan::Emote(def) => {
                                                        if rcfg.focus_max_emotes > 0 && rendered_emotes >= rcfg.focus_max_emotes {
                                                            continue;
                                                        }
                                                        rendered_emotes += 1;
                                                        if let Some(tid) = app.emotes.texture_for_url(&app.rt, &def.url) {
                                                            let sz = (font_size + 5.0).clamp(16.0, 26.0);
                                                            ui.add(egui::Image::new((tid, vec2(sz, sz))));
                                                        } else {
                                                            ui.label(RichText::new(&def.code).size(font_size).color(accent));
                                                        }
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if !repeat_suffix.is_empty() {
                                                ui.label(bold(&repeat_suffix, (font_size - 1.5).max(10.0), accent.gamma_multiply(alpha_mul)));
                                            }
                                        });
                                    }
                                }
                            }
                        }
                    });

                    // Subtle bottom-right resize corner cue when unlocked
                    if !locked {
                        let grip = Rect::from_min_size(panel_rect.max - vec2(16.0, 16.0), vec2(16.0, 16.0));
                        let gresp = ui.interact(grip, ui.id().with("hud_resize_se"), Sense::drag());
                        if gresp.hovered() || gresp.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                        }
                        if gresp.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
                        }
                        // Crisp 2-line vector diagonal resize grip (zero missing Unicode square!)
                        let p = ui.painter();
                        let st = Stroke::new(1.5_f32, accent);
                        p.line_segment(
                            [pos2(grip.right() - 4.0, grip.bottom() - 10.0), pos2(grip.right() - 10.0, grip.bottom() - 4.0)],
                            st,
                        );
                        p.line_segment(
                            [pos2(grip.right() - 4.0, grip.bottom() - 6.0), pos2(grip.right() - 6.0, grip.bottom() - 4.0)],
                            st,
                        );
                    }
                });

            if ctx.input(|i| i.viewport().close_requested()) {
                close = true;
            }
        },
    );

    // Save exact moved/resized geometry cleanly into config.toml
    if let Some(r) = measured_rect {
        let moved = (r.left() - app.config.ghost_hud_x).abs() > 2.0
            || (r.top() - app.config.ghost_hud_y).abs() > 2.0;
        let resized = (r.width() - app.config.ghost_hud_width).abs() > 2.0
            || (r.height() - app.config.ghost_hud_height).abs() > 2.0;
        if moved || resized {
            app.config.ghost_hud_x = r.left();
            app.config.ghost_hud_y = r.top();
            app.config.ghost_hud_width = r.width().clamp(220.0, 900.0);
            app.config.ghost_hud_height = r.height().clamp(90.0, 900.0);
            if moved {
                app.config.ghost_hud_corner = GhostHudCorner::Custom;
            }
            app.ghost_hud_dirty = true;
        }
    }

    if app.ghost_hud_dirty && app.last_hud_save.elapsed().as_millis() >= 600 {
        app.ghost_hud_dirty = false;
        app.last_hud_save = std::time::Instant::now();
        app.save_config_quiet();
    }

    // Apply Win32 WDA_EXCLUDEFROMCAPTURE + WS_EX_LAYERED | WS_EX_TRANSPARENT flags
    if app.ghost_hud_applied_lock != Some(locked) {
        if crate::win_hud::apply_ghost_hud_flags(GHOST_HUD_TITLE, locked) {
            app.ghost_hud_applied_lock = Some(locked);
        }
    }

    if toggle_lock {
        app.config.ghost_hud_locked = !locked;
        app.ghost_hud_applied_lock = None;
        app.save_config_quiet();
    }
    if close {
        app.config.ghost_hud_enabled = false;
        app.ghost_hud_applied_lock = None;
        app.save_config_quiet();
    }
}
