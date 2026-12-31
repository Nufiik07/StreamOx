//! €0/Month Moderator Remote Producer UI & Pending Offline ModPatch Banner.

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Color32, Layout, Margin, RichText, Stroke};
use streamox_producer::{generate_mod_token, is_cloudflared_installed};

/// Non-intrusive top notification banner shown when an offline `ModPatch` is ready for review.
pub fn show_pending_patch_banner(app: &mut StreamOxApp, ctx: &egui::Context) {
    let Some(patch) = app.pending_mod_patch.clone() else {
        return;
    };
    let p = palette();
    let mut apply = false;
    let mut dismiss = false;

    egui::TopBottomPanel::top("pending_mod_patch_banner")
        .exact_height(38.0)
        .frame(
            egui::Frame::new()
                .fill(p.accent_tint)
                .stroke(Stroke::new(1.0_f32, p.accent))
                .inner_margin(Margin::symmetric(14, 0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(bold(
                    format!(
                        "Pending updates from Mod @{} — {}",
                        patch.author_mod, patch.summary
                    ),
                    12.5,
                    p.text_primary,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Dismiss", false).clicked() {
                        dismiss = true;
                    }
                    if cta_button(ui, "Review & Apply", ACCENT, ACCENT_TEXT, vec2(126.0, 26.0)).clicked() {
                        apply = true;
                    }
                });
            });
        });

    if apply {
        app.apply_pending_mod_patch();
    } else if dismiss {
        app.pending_mod_patch = None;
    }
}

/// Full Moderators & Remote Producer settings section (used inside Settings -> `Moderators & Producer`).
pub fn show_settings_tab(app: &mut StreamOxApp, ui: &mut egui::Ui, w: f32) {
    let p = palette();
    let inner_w = (w - 28.0).max(240.0);
    let mut dirty = false;
    let mut copied_url: Option<String> = None;
    let mut start_tunnel = false;
    let mut stop_tunnel = false;
    let mut ensure_remote = false;
    let mut import_patch = false;
    let mut export_patch = false;
    let mut check_gist = false;
    let mut push_gist = false;

    // 1. Status & Future Cloud Account Placeholder Badge
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("REMOTE MODERATOR PRODUCER (€0/MONTH)", 12.5, p.text_primary));
                egui::Frame::new()
                    .fill(AMBER.gamma_multiply(0.18))
                    .stroke(Stroke::new(1.0_f32, AMBER))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.label(bold("StreamOx Account & Cloud Sync (Coming Soon — Test Mode Active)", 10.5, AMBER));
                    });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Give trusted mods zero-install browser control (/mod) with granular permissions. Stream keys, OAuth tokens & config.toml secrets are NEVER sent or visible to moderators.")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                dirty |= ui.checkbox(&mut app.producer_config.enabled, "Enable Remote Mod Producer (/mod)").changed();
                dirty |= ui
                    .checkbox(
                        &mut app.producer_config.chat_commands_enabled,
                        "Chat Command Fallback (!sox scene / cat / title / brb / hidemap / skiptts)",
                    )
                    .changed();
            });
        });
    ui.add_space(10.0);

    // 2. €0 Online Access: Cloudflare Quick Tunnel / Tailscale / LAN Direct
    let tunnel_url = app.cloudflare_tunnel.public_url();
    let tunnel_running = app.cloudflare_tunnel.is_running();
    let tunnel_err = app.cloudflare_tunnel.last_error();
    let has_remote = app.remote_server.is_some();
    let port = app.config.remote_port;
    let direct_base = format!(
        "http://{}:{}",
        app.irl_endpoints.preferred_ip(app.config.irl.use_tailscale),
        port
    );
    let active_base = tunnel_url.clone().unwrap_or_else(|| direct_base.clone());

    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            section_label(ui, "ONLINE TUNNEL BRIDGE (ZERO PAID SERVERS)");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if !has_remote {
                    if cta_button(ui, "Start Local Server First", ACCENT, ACCENT_TEXT, vec2(170.0, 28.0)).clicked() {
                        ensure_remote = true;
                    }
                } else if tunnel_running {
                    if cta_button(ui, "Stop Cloudflare Tunnel", LIVE_RED, Color32::WHITE, vec2(166.0, 28.0)).clicked() {
                        stop_tunnel = true;
                    }
                } else if cta_button(ui, "Start Free Cloudflare Tunnel", ACCENT, ACCENT_TEXT, vec2(198.0, 28.0)).clicked() {
                    start_tunnel = true;
                }
                if let Some(u) = &tunnel_url {
                    status_chip(ui, EMERALD, u, p.text_primary);
                } else {
                    status_chip(
                        ui,
                        if has_remote { EMERALD } else { p.text_dim },
                        &format!("Direct LAN/Tailscale: {direct_base}"),
                        p.text_muted,
                    );
                }
            });
            ui.add_space(4.0);
            if let Some(err) = tunnel_err {
                ui.label(RichText::new(err).size(11.0).color(AMBER));
            } else if !is_cloudflared_installed() {
                ui.label(
                    RichText::new("Tip: For 1-click free public HTTPS links without port forwarding, install cloudflared:  winget install Cloudflare.cloudflared")
                        .size(11.0)
                        .color(p.text_dim),
                );
            }
        });
    ui.add_space(10.0);

    // 3. Role-Based Moderator Access Manager
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            section_label(ui, "TRUSTED MODERATORS & GRANULAR PERMISSIONS");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_mod_name_buf)
                        .hint_text("@ModName (e.g. ModAlex)")
                        .desired_width(210.0),
                );
                if cta_button(ui, "+ Add Moderator", ACCENT, ACCENT_TEXT, vec2(126.0, 26.0)).clicked() {
                    let n = app.new_mod_name_buf.clone();
                    app.producer_config.add_moderator(n);
                    app.new_mod_name_buf.clear();
                    dirty = true;
                }
                if let Some(srv) = &app.remote_server {
                    if tool_button(ui, "Copy Self-Test /mod Link", false)
                        .on_hover_text("Opens /mod with your host test PIN so you can test immediately")
                        .clicked()
                    {
                        copied_url = Some(srv.mod_url_for_base(&active_base, &srv.pin));
                    }
                }
            });
            ui.add_space(8.0);

            let mut remove_idx: Option<usize> = None;
            for (idx, m) in app.producer_config.moderators.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(p.ctrl_radius)
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            dirty |= ui.checkbox(&mut m.enabled, "").changed();
                            ui.label(bold(format!("@{}", m.name), 13.0, p.text_primary));
                            ui.label(
                                RichText::new(format!("token: {}...", &m.token[..m.token.len().min(6)]))
                                    .monospace()
                                    .size(11.0)
                                    .color(p.text_dim),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icons::icon_button_tinted(ui, Icon::Trash, 22.0, p.text_muted, LIVE_RED, "Remove moderator").clicked() {
                                    remove_idx = Some(idx);
                                }
                                if tool_button(ui, "Regen Token", false).clicked() {
                                    m.token = generate_mod_token(&format!("{}:{}", m.id, m.name));
                                    dirty = true;
                                }
                                if cta_button(ui, "Copy Invite Link", ACCENT, ACCENT_TEXT, vec2(118.0, 24.0)).clicked() {
                                    copied_url = Some(format!(
                                        "{}/mod?token={}",
                                        active_base.trim_end_matches('/'),
                                        m.token
                                    ));
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            dirty |= ui.checkbox(&mut m.permissions.switch_scenes_and_safety, "Scenes / BRB / Privacy").changed();
                            dirty |= ui.checkbox(&mut m.permissions.edit_stream_info, "Title & Category").changed();
                            dirty |= ui.checkbox(&mut m.permissions.irl_and_media_controls, "Hide Map / Mic / TTS / Clip").changed();
                            dirty |= ui.checkbox(&mut m.permissions.edit_overlays_and_engagement, "Overlays / Polls / Giveaways").changed();
                            dirty |= ui.checkbox(&mut m.permissions.start_stop_stream, "Start / Stop Stream").changed();
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some(i) = remove_idx {
                app.producer_config.moderators.remove(i);
                dirty = true;
            }
            if app.producer_config.moderators.is_empty() {
                ui.label(
                    RichText::new("No moderators added yet. Add a moderator above to generate a revocable /mod invite link.")
                        .size(11.5)
                        .color(p.text_dim),
                );
            }
        });
    ui.add_space(10.0);

    // 4. Offline-PC Scene & Setup Sync Plugin (`.soxpatch` & Free GitHub Gist)
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            section_label(ui, "OFFLINE-PC SYNC PLUGIN (.soxpatch & FREE GITHUB GIST)");
            ui.add_space(4.0);
            ui.label(
                RichText::new("Lets mods edit scenes, titles, categories & counters even when your PC is OFF. Updates appear in a safe Review & Apply banner on startup.")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if cta_button(ui, "Import .soxpatch Draft...", ACCENT, ACCENT_TEXT, vec2(170.0, 28.0)).clicked() {
                    import_patch = true;
                }
                if tool_button(ui, "Export Current .soxpatch...", false).clicked() {
                    export_patch = true;
                }
            });
            ui.add_space(8.0);
            dirty |= ui
                .checkbox(&mut app.producer_config.gist_sync_enabled, "Enable Free GitHub Gist Auto-Sync (checks on startup)")
                .changed();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Gist ID").size(12.0).color(p.text_muted));
                dirty |= ui
                    .add(egui::TextEdit::singleline(&mut app.producer_config.gist_id).hint_text("32-char Gist ID").desired_width(180.0))
                    .changed();
                ui.label(RichText::new("Token (opt)").size(12.0).color(p.text_muted));
                dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut app.producer_config.gist_token)
                            .password(true)
                            .hint_text("ghp_... (for private/push)")
                            .desired_width(160.0),
                    )
                    .changed();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if tool_button(ui, "Check Gist for Mod Updates Now", false).clicked() {
                    check_gist = true;
                }
                if tool_button(ui, "Push Current Setup to Gist", false).clicked() {
                    push_gist = true;
                }
            });
        });

    if let Some(u) = copied_url {
        ui.ctx().copy_text(u.clone());
        app.bus.hud_notice("Copied /mod Invite Link!");
        app.bus.system(format!("Copied Mod Producer link: {u}"));
    }
    if ensure_remote {
        app.config.remote_enabled = true;
        app.save_config_quiet();
        app.start_remote_server_if_needed();
    }
    if start_tunnel {
        app.start_cloudflare_tunnel();
    }
    if stop_tunnel {
        app.cloudflare_tunnel.stop();
    }
    if import_patch {
        app.import_mod_patch_dialog();
    }
    if export_patch {
        app.export_mod_patch_dialog();
    }
    if check_gist {
        app.check_gist_mod_patch();
    }
    if push_gist {
        app.push_gist_mod_patch();
    }
    if dirty {
        app.save_producer_config();
    }
}
