//! Rebuilt, strictly constrained 2-column Settings modal (`820x560` clamped to screen).
//! Left 185px sidebar with 6 vertical tabs + cobalt indicator bar; Right strictly vertical cards.

use crate::app::{SettingsTab, StreamOxApp};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Margin, Order, Rect, RichText, Sense, Stroke,
};
use streamox_core::{
    AiProvider, AppThemePreset, BorderContrast, CaptureBackend, ChatDockPosition,
    CustomThemeConfig, EncoderKind, GhostHudAccent,
    GhostHudCorner, GhostHudLayout, HeartRateSource, IngestServer, LayoutPreset, PanicShieldAction,
    PerformanceSleepTarget, Resolution, SceneTransitionKind, SidebarPosition, StreamDestination,
    StudioLayoutKind, ToolbarPosition, UiDensity, WorkspaceLayoutConfig, WorkspaceMode,
    DEFAULT_KICK_STREAM_URL, DEFAULT_YOUTUBE_RTMP_URL,
};
use streamox_overlay::OverlayTheme;

const SIDEBAR_W: f32 = 185.0;
const LABEL_W: f32 = 150.0;

/// Renders a strictly vertical, full-width section card inside the right content pane.
fn v_card(ui: &mut egui::Ui, width: f32, title: &str, body: impl FnOnce(&mut egui::Ui, f32)) {
    let p = palette();
    let inner_w = (width - 28.0).max(200.0);
    egui::Frame::new()
        .fill(p.bg_base)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.vertical(|ui| {
                section_label(ui, title);
                ui.add_space(8.0);
                body(ui, inner_w);
            });
        });
    ui.add_space(10.0);
}

/// Renders a clean 2-column setting row: fixed 150px left label (right-aligned in OBS Yami mode)
/// + full-width right control + optional helper text underneath.
fn setting_row(
    ui: &mut egui::Ui,
    card_inner_w: f32,
    label: &str,
    helper: Option<&str>,
    control: impl FnOnce(&mut egui::Ui, f32),
) {
    let p = palette();
    let is_yami = p.preset == AppThemePreset::Old;
    let ctrl_w = (card_inner_w - LABEL_W - 14.0).max(160.0);
    let lbl_layout = if is_yami {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(vec2(LABEL_W, 24.0), lbl_layout, |ui| {
            ui.label(RichText::new(label).size(12.5).color(p.text_muted));
        });
        ui.allocate_ui_with_layout(
            vec2(ctrl_w, 24.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_max_width(ctrl_w);
                control(ui, ctrl_w);
                if let Some(h) = helper {
                    ui.add_space(2.0);
                    ui.label(RichText::new(h).size(11.0).color(p.text_dim));
                }
            },
        );
    });
    ui.add_space(8.0);
}

fn settings_tab_obs_meta(t: SettingsTab, lang: streamox_core::AppLanguage) -> (Icon, &'static str) {
    match t {
        SettingsTab::Workspace => (Icon::SettingsGear, tr(lang, "tab_general")),
        SettingsTab::Appearance => (Icon::ThemePalette, tr(lang, "tab_appearance")),
        SettingsTab::Account => (Icon::IrlSignal, tr(lang, "tab_stream")),
        SettingsTab::Performance => (Icon::Dashboard, tr(lang, "tab_output")),
        SettingsTab::Audio => (Icon::Speaker, tr(lang, "tab_audio")),
        SettingsTab::Video => (Icon::Monitor, tr(lang, "tab_video")),
        SettingsTab::Overlays => (Icon::Studio, tr(lang, "tab_hotkeys")),
        SettingsTab::GhostHud => (Icon::GhostHud, tr(lang, "tab_accessibility")),
        SettingsTab::IrlMode => (Icon::MobileRemote, tr(lang, "irl_mode")),
        SettingsTab::Integrations => (Icon::Bell, tr(lang, "tab_integrations")),
        SettingsTab::Moderators => (Icon::Bot, tr(lang, "tab_advanced")),
        SettingsTab::AiMcp => (Icon::AiSparkle, "AI & MCP"),
    }
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if app.draft.is_none() {
        return;
    }

    let mut save = false;
    let mut apply_only = false;
    let mut cancel = false;
    let mut refresh_audio = false;
    let mut run_opt = false;
    let mut apply_opt = false;
    let mut reset_scene = false;
    let mut open_folder = false;
    let mut export_pack = false;
    let mut import_pack = false;
    let mut alert_studio_dirty = false;
    let mut restart_eventsub = false;
    let mut restart_webhook = false;
    let mut test_donate = false;
    let mut test_discord = false;
    let mut test_streamer_mode = false;
    let mut reset_hud_pos = false;
    let mut snap_hud: Option<GhostHudCorner> = None;
    let mut reload_emotes = false;
    let mut open_ext_folder = false;
    let mut theme_preview_dirty = false;
    let mut theme_exported_sox = false;
    let mut bot_dirty = false;
    let mut test_tts = false;
    let mut skip_tts = false;
    let mut import_obs = false;
    let mut trigger_sleep = false;
    let mut check_updates = false;
    let mut open_update_modal = false;
    let mut open_diagnostics = false;
    let mut run_mic_test = false;
    let mut copy_mcp_cfg = false;
    let mut undo_ai_change = false;
    let mut open_ai_director = false;
    let emote_count = app.emotes.catalog.len();
    let tts_voices = app.tts_voices.lock().unwrap().clone();
    let portable_mode = app.portable_mode;
    let update_state = app.updater.snapshot();
    let scene_list: Vec<(String, String)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let p = palette();

    let mut show_key = app.show_key;
    let mut show_kick_key = app.show_kick_key;
    let mut show_yt_key = app.show_yt_key;
    let mut show_yt_api = app.show_yt_api;
    let mut show_token = app.show_token;
    let mut show_ai_key = app.show_ai_key;
    let mut tab = app.settings_tab;
    let devices = app.audio_devices.lock().unwrap().clone();
    let out_devices = app.output_audio_devices.lock().unwrap().clone();
    let audio_diag = app.audio_engine.meters_snapshot().diagnostic;
    let mcp_running = app.remote_server.is_some() && app.config.mcp_enabled;
    let mcp_port = app.config.remote_port;
    let ai_action_log = app.ai_action_log.clone();
    let can_undo_ai = !app.ai_undo_stack.is_empty();
    let opt_running = app.optimize_running;
    let opt_report = app.optimize_report.lock().unwrap().clone();

    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(580.0, 820.0);
    let modal_h = (screen.height() - 64.0).clamp(440.0, 560.0);

    // 1. Dimmed backdrop behind the centered Settings modal
    egui::Area::new(egui::Id::new("settings_dim_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_black_alpha(175));
            if resp.clicked() {
                cancel = true;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }

    // 2. Centered, fixed-size Settings modal window (strictly bounded, zero horizontal overflow)
    let win_frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border_hover))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::ZERO)
        .shadow(egui::Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(200),
        });

    egui::Window::new("streamox_settings_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(modal_w, modal_h))
        .frame(win_frame)
        .show(ctx, |ui| {
            let lang = app.draft.as_ref().map(|d| d.language).unwrap_or(app.config.language);
            let is_yami = p.preset == AppThemePreset::Old;

            // ---- HEADER BAR (46px) ----
            egui::TopBottomPanel::top("set_modal_header")
                .exact_height(if is_yami { 38.0 } else { 46.0 })
                .frame(egui::Frame::new().fill(if is_yami { bar_bg(&p) } else { p.bg_elevated }).inner_margin(Margin::symmetric(16, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(bold(tr(lang, "settings"), if is_yami { 14.0 } else { 15.5 }, p.text_primary));
                        ui.add_space(6.0);
                        let sub_lbl = if is_yami {
                            settings_tab_obs_meta(tab, lang).1
                        } else {
                            tab.label()
                        };
                        ui.label(RichText::new(sub_lbl).size(12.0).color(p.text_dim));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, p.text_muted, p.text_primary, tr(lang, "close")).clicked() {
                                cancel = true;
                            }
                        });
                    });
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 16.0)..=(r.right() + 16.0), r.bottom() - 0.5, Stroke::new(p.border_w, p.border));
                });

            // ---- PINNED FOOTER BAR (50px) ----
            egui::TopBottomPanel::bottom("set_modal_footer")
                .exact_height(if is_yami { 44.0 } else { 50.0 })
                .frame(egui::Frame::new().fill(if is_yami { bar_bg(&p) } else { p.bg_elevated }).inner_margin(Margin::symmetric(16, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 16.0)..=(r.right() + 16.0), r.top() + 0.5, Stroke::new(p.border_w, p.border));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if !is_yami {
                            ui.label(RichText::new("Persisted locally to config.toml (git-ignored)").size(11.0).color(p.text_dim));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if is_yami {
                                // Exact OBS 32 bottom-right button order: [OK] [Cancel] [Apply]
                                if ui
                                    .add(
                                        egui::Button::new(bold(tr(lang, "apply"), 12.0, p.text_primary))
                                            .fill(p.bg_surface)
                                            .stroke(Stroke::new(1.0_f32, p.border_hover))
                                            .corner_radius(p.ctrl_radius)
                                            .min_size(vec2(78.0, 26.0)),
                                    )
                                    .clicked()
                                {
                                    apply_only = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(bold(tr(lang, "settings_cancel"), 12.0, p.text_primary))
                                            .fill(p.bg_surface)
                                            .stroke(Stroke::new(1.0_f32, p.border_hover))
                                            .corner_radius(p.ctrl_radius)
                                            .min_size(vec2(78.0, 26.0)),
                                    )
                                    .clicked()
                                {
                                    cancel = true;
                                }
                                if cta_button(ui, tr(lang, "ok"), ACCENT, ACCENT_TEXT, vec2(78.0, 26.0)).clicked() {
                                    save = true;
                                }
                            } else {
                                if cta_button(ui, tr(lang, "settings_save"), ACCENT, ACCENT_TEXT, vec2(116.0, 30.0)).clicked() {
                                    save = true;
                                }
                                if ghost_button(ui, tr(lang, "settings_cancel"), false).clicked() {
                                    cancel = true;
                                }
                            }
                        });
                    });
                });

            // ---- LEFT NAVIGATION SIDEBAR (185px fixed width) ----
            let yami_tab_order = [
                SettingsTab::Workspace,
                SettingsTab::Appearance,
                SettingsTab::Account,
                SettingsTab::Performance,
                SettingsTab::Audio,
                SettingsTab::Video,
                SettingsTab::Overlays,
                SettingsTab::GhostHud,
                SettingsTab::Moderators,
                SettingsTab::IrlMode,
                SettingsTab::Integrations,
                SettingsTab::AiMcp,
            ];
            let tabs_list = if is_yami { yami_tab_order } else { SettingsTab::all() };

            egui::SidePanel::left("set_modal_sidebar")
                .exact_width(SIDEBAR_W)
                .resizable(false)
                .frame(egui::Frame::new().fill(p.bg_base).inner_margin(Margin::symmetric(8, 10)))
                .show_separator_line(true)
                .show_inside(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for t in tabs_list {
                        let active = tab == t;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                        let fill = if active {
                            if is_yami { p.accent } else { p.bg_surface }
                        } else if resp.hovered() {
                            p.bg_row_hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        let painter = ui.painter();
                        painter.rect_filled(rect, p.ctrl_radius, fill);
                        if active && !is_yami {
                            let bar = Rect::from_min_size(
                                pos2(rect.left(), rect.top() + 6.0),
                                vec2(3.0, rect.height() - 12.0),
                            );
                            painter.rect_filled(bar, p.ctrl_radius, p.accent);
                        }
                        if is_yami {
                            let (icon, lbl) = settings_tab_obs_meta(t, lang);
                            let fg = if active { Color32::WHITE } else if resp.hovered() { p.text_primary } else { p.text_muted };
                            icons::paint_icon(
                                painter,
                                Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(14.0, 14.0)),
                                icon,
                                fg,
                            );
                            painter.text(
                                pos2(rect.left() + 28.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                lbl,
                                bold_font(12.0),
                                fg,
                            );
                        } else {
                            painter.text(
                                pos2(rect.left() + 12.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                t.label(),
                                bold_font(12.5),
                                if active || resp.hovered() { p.text_primary } else { p.text_muted },
                            );
                        }
                        if resp.clicked() {
                            tab = t;
                        }
                    }
                });

            // ---- RIGHT STRICTLY VERTICAL SCROLLABLE CONTENT PANE ----
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::same(16)))
                .show_inside(ui, |ui| {
                    let content_w = (ui.available_width() - 6.0).max(320.0);
                    egui::ScrollArea::vertical()
                        .id_salt(("settings_vscroll", tab as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(content_w);
                            ui.vertical(|ui| {
                                let d = app.draft.as_mut().unwrap();
                                match tab {
                                    SettingsTab::Account => {
                                        tab_account(
                                            ui,
                                            content_w,
                                            d,
                                            &mut app.bot_config,
                                            &mut bot_dirty,
                                            &mut show_token,
                                            &mut show_key,
                                            &mut show_kick_key,
                                            &mut show_yt_key,
                                            &mut show_yt_api,
                                        );
                                    }
                                    SettingsTab::Video => {
                                        tab_video(ui, content_w, d, opt_running, opt_report.as_ref(), &mut run_opt, &mut apply_opt);
                                    }
                                    SettingsTab::Audio => {
                                        tab_audio(
                                            ui,
                                            content_w,
                                            d,
                                            &devices,
                                            &out_devices,
                                            &audio_diag,
                                            &tts_voices,
                                            &mut refresh_audio,
                                            &mut run_mic_test,
                                            &mut test_tts,
                                            &mut skip_tts,
                                        );
                                    }
                                    SettingsTab::Overlays => {
                                        tab_overlays_and_alerts(
                                            ui,
                                            content_w,
                                            d,
                                            &mut app.scenes,
                                            &mut app.alert_studio,
                                            &mut app.editor.dirty,
                                            &mut alert_studio_dirty,
                                            &mut restart_eventsub,
                                            &mut restart_webhook,
                                            &mut test_donate,
                                            &mut reset_scene,
                                            &mut open_folder,
                                            &mut export_pack,
                                            &mut import_pack,
                                            &mut import_obs,
                                            emote_count,
                                            &mut reload_emotes,
                                        );
                                    }
                                    SettingsTab::Appearance => {
                                        theme_preview_dirty = tab_appearance_and_layout(
                                            ui,
                                            content_w,
                                            d,
                                            &mut theme_exported_sox,
                                        );
                                    }
                                    SettingsTab::Performance => {
                                        tab_performance(ui, content_w, d, &mut trigger_sleep);
                                    }
                                    SettingsTab::GhostHud => {
                                        tab_ghost_hud(ui, content_w, d, &mut reset_hud_pos, &mut snap_hud);
                                    }
                                    SettingsTab::IrlMode => {
                                        tab_irl_mode(ui, content_w, d, &scene_list);
                                    }
                                    SettingsTab::Integrations => {
                                        tab_integrations(
                                            ui,
                                            content_w,
                                            d,
                                            &mut app.show_se_jwt,
                                            &mut app.show_sl_token,
                                            app.donation_integrations.streamelements_connected(),
                                            app.donation_integrations.streamlabs_connected(),
                                            app.donation_integrations.custom_webhook_listening(),
                                            app.discord_rpc.is_connected(),
                                            &mut test_donate,
                                            &mut test_discord,
                                            &mut test_streamer_mode,
                                        );
                                    }
                                    SettingsTab::Moderators => {
                                        crate::ui::producer_panel::show_settings_tab(app, ui, content_w);
                                    }
                                    SettingsTab::AiMcp => {
                                        tab_ai_mcp(
                                            ui,
                                            content_w,
                                            d,
                                            &mut show_ai_key,
                                            mcp_running,
                                            mcp_port,
                                            &ai_action_log,
                                            can_undo_ai,
                                            &mut copy_mcp_cfg,
                                            &mut undo_ai_change,
                                            &mut open_ai_director,
                                        );
                                    }
                                    SettingsTab::Workspace => {
                                        let mut lang_live_changed = false;
                                        tab_workspace(
                                            ui,
                                            content_w,
                                            d,
                                            &mut app.lang_search_query,
                                            &mut lang_live_changed,
                                            &mut open_ext_folder,
                                            portable_mode,
                                            &update_state,
                                            &mut check_updates,
                                            &mut open_update_modal,
                                            &mut open_diagnostics,
                                        );
                                        if lang_live_changed {
                                            let changed = app.config.language != d.language;
                                            app.config.language = d.language;
                                            app.save_config_quiet();
                                            if changed {
                                                app.notify_language_switched();
                                            }
                                        }
                                    }
                                }
                            });
                        });
                });
        });

    app.settings_tab = tab;
    app.show_key = show_key;
    app.show_kick_key = show_kick_key;
    app.show_yt_key = show_yt_key;
    app.show_yt_api = show_yt_api;
    app.show_token = show_token;
    app.show_ai_key = show_ai_key;

    if refresh_audio {
        app.refresh_audio_devices();
    }
    if run_mic_test {
        app.audio_engine.start_mic_test();
    }
    if copy_mcp_cfg {
        let exe_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("streamox-mcp.exe")))
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| r"C:\Projects\streamox\target\release\streamox-mcp.exe".to_string());
        let json_cfg = streamox_mcp::build_claude_codex_mcp_config_json(&exe_path, app.config.remote_port);
        ctx.copy_text(json_cfg);
        app.bus.system("Copied Claude / Codex MCP config JSON to clipboard");
        app.bus.hud_notice("MCP Config Copied!");
    }
    if undo_ai_change {
        app.undo_last_ai_change(ctx);
    }
    if open_ai_director {
        app.draft = None;
        app.ai_director.open = true;
        app.ai_director.focus_input = true;
    }
    if run_opt {
        app.run_auto_optimize_wizard();
    }
    if apply_opt {
        if let Some(rep) = opt_report {
            app.apply_optimize_report(&rep);
        }
    }
    if reset_scene {
        app.reset_scene_layout();
    }
    if open_folder {
        app.open_config_folder();
    }
    if open_ext_folder {
        app.open_chrome_extension_folder();
    }
    if reload_emotes {
        app.reload_emotes();
    }
    if theme_preview_dirty {
        if let Some(d) = app.draft.as_ref() {
            set_active_theme(ctx, d.theme_preset, &d.custom_theme);
            if matches!(
                d.theme_preset,
                AppThemePreset::Kick | AppThemePreset::Twitch | AppThemePreset::YouTube
            ) {
                app.notify_platform_theme();
            }
        }
    }
    if theme_exported_sox {
        app.notify_custom_theme_saved();
    }
    if export_pack {
        app.export_soxpack_dialog();
    }
    if import_pack {
        app.prompt_import_soxpack_dialog();
    }
    if alert_studio_dirty {
        app.save_alert_studio();
    }
    if bot_dirty {
        app.save_bot_config();
    }
    if test_tts {
        app.speak_tts("StreamOx native text to speech test!".to_string());
    }
    if skip_tts {
        app.tts.skip_current();
    }
    if import_obs {
        app.import_obs_scenes_dialog();
    }
    if trigger_sleep {
        app.toggle_perf_sleep();
    }
    if check_updates {
        app.check_for_updates_interactive(true);
    }
    if open_update_modal {
        app.updater.modal_open = true;
    }
    if open_diagnostics {
        app.draft = None;
        app.open_diagnostics();
    }
    if restart_eventsub {
        app.restart_eventsub();
    }
    if restart_webhook {
        app.restart_donation_webhook();
    }
    if test_donate {
        app.trigger_test_alert(streamox_core::AlertKind::Donate);
    }
    if test_discord {
        if let Some(d) = app.draft.as_ref() {
            app.config.discord_rpc = d.discord_rpc.clone();
        }
        app.test_discord_presence();
    }
    if test_streamer_mode {
        let combo = app
            .draft
            .as_ref()
            .map(|d| d.discord_rpc.streamer_mode_hotkey.clone())
            .unwrap_or_else(|| app.config.discord_rpc.streamer_mode_hotkey.clone());
        app.test_discord_streamer_mode(&combo);
    }
    if reset_hud_pos {
        if let Some(d) = app.draft.as_mut() {
            d.ghost_hud_corner = GhostHudCorner::TopLeft;
            d.ghost_hud_x = 24.0;
            d.ghost_hud_y = 24.0;
            d.ghost_hud_width = 340.0;
            d.ghost_hud_height = 280.0;
        }
    }
    if let Some(corner) = snap_hud {
        if let Some(d) = app.draft.as_mut() {
            d.ghost_hud_corner = corner;
            let [x, y] = crate::ui::ghost_hud::preset_xy(corner, [d.ghost_hud_width, d.ghost_hud_height]);
            d.ghost_hud_x = x;
            d.ghost_hud_y = y;
        }
    }

    if save || apply_only {
        let d = if save {
            app.draft.take().unwrap()
        } else {
            app.draft.clone().unwrap()
        };
        let twitch_changed = d.twitch_channel != app.config.twitch_channel
            || d.twitch_username != app.config.twitch_username
            || d.twitch_oauth_token != app.config.twitch_oauth_token;
        let kick_changed = d.kick_channel != app.config.kick_channel
            || d.kick_chatroom_id != app.config.kick_chatroom_id;
        let youtube_changed = d.youtube_channel_or_video != app.config.youtube_channel_or_video
            || d.youtube_api_key != app.config.youtube_api_key;
        let emotes_changed = d.emotes_7tv_enabled != app.config.emotes_7tv_enabled
            || d.emotes_bttv_enabled != app.config.emotes_bttv_enabled
            || d.emotes_ffz_enabled != app.config.emotes_ffz_enabled;
        let remote_changed = d.remote_enabled != app.config.remote_enabled
            || d.remote_port != app.config.remote_port
            || d.mcp_enabled != app.config.mcp_enabled
            || d.mcp_require_pin != app.config.mcp_require_pin;
        let hud_lock_changed = d.ghost_hud_locked != app.config.ghost_hud_locked;
        let lang_changed = d.language != app.config.language;
        let is_platform_theme = matches!(
            d.theme_preset,
            AppThemePreset::Kick | AppThemePreset::Twitch | AppThemePreset::YouTube
        );
        let is_custom_theme = d.theme_preset == AppThemePreset::Custom;
        app.config = d;
        app.sync_chat_dock_flags_from_layout();
        app.audio_engine.sync_from_config(&app.config);
        set_active_theme(ctx, app.config.theme_preset, &app.config.custom_theme);
        app.save_config();
        if lang_changed {
            app.notify_language_switched();
        }
        if is_platform_theme {
            app.notify_platform_theme();
        }
        if is_custom_theme {
            app.notify_custom_theme_saved();
        }
        app.sync_preview_target();
        app.preview.set_enabled(app.config.preview_enabled);
        app.sync_donation_integrations();
        app.sync_discord_presence(true);
        if hud_lock_changed {
            app.ghost_hud_applied_lock = None;
        }
        if remote_changed {
            app.restart_remote_or_mcp_server();
        }
        if app.editor.dirty {
            app.save_scenes();
        }
        if twitch_changed {
            app.restart_twitch();
        }
        if kick_changed {
            app.restart_kick();
        }
        if youtube_changed {
            app.restart_youtube();
        }
        if twitch_changed || kick_changed || emotes_changed {
            app.reload_emotes();
        }
    } else if cancel {
        app.draft = None;
        set_active_theme(ctx, app.config.theme_preset, &app.config.custom_theme);
    }
}

// ============================================================================
// Tab 1: Account & Platforms (Twitch + Kick + Multistream)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_account(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    bot_cfg: &mut streamox_bot::BotConfig,
    bot_dirty: &mut bool,
    show_token: &mut bool,
    show_key: &mut bool,
    show_kick_key: &mut bool,
    show_yt_key: &mut bool,
    show_yt_api: &mut bool,
) {
    v_card(ui, w, "STREAMOX BOT IDENTITY (MANDATORY Ox SUFFIX)", |ui, iw| {
        let p = palette();
        setting_row(
            ui,
            iw,
            "Custom Bot Name",
            Some("Your native bot always carries the signature StreamOx 'Ox' suffix (e.g. NovaOx, PepeOx)."),
            |ui, _| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut bot_cfg.bot_name_prefix)
                                .hint_text("Stream / Nova / Pepe...")
                                .desired_width(140.0),
                        )
                        .changed()
                    {
                        *bot_dirty = true;
                    }
                    egui::Frame::new()
                        .fill(p.accent_tint)
                        .stroke(Stroke::new(1.0_f32, p.accent))
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(bold("Ox", 13.0, p.accent_hover));
                        });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("Active: {}", bot_cfg.resolved_bot_name()))
                            .size(12.0)
                            .color(EMERALD),
                    );
                });
            },
        );
    });

    v_card(ui, w, "STREAMING DESTINATION", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Active destination",
            Some("Single-platform RTMP/RTMPS or zero-overhead FFmpeg tee 2/3-way Multistream."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    for dest in StreamDestination::all() {
                        if tool_button(ui, dest.label(), d.stream_destination == dest).clicked() {
                            d.stream_destination = dest;
                        }
                    }
                });
            },
        );
        if d.stream_destination == StreamDestination::Multistream {
            setting_row(
                ui,
                iw,
                "Multistream targets",
                Some("Streams simultaneously to any combination via FFmpeg tee muxer (zero extra encoding cost)."),
                |ui, _| {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut d.multistream_twitch, "Twitch");
                        ui.checkbox(&mut d.multistream_kick, "Kick");
                        ui.checkbox(&mut d.multistream_youtube, "YouTube Live");
                    });
                },
            );
        }
        setting_row(
            ui,
            iw,
            "Auto-sync scene category",
            Some("Automatically updates your live stream category (and optional title/tags) when switching scenes."),
            |ui, _| {
                toggle_switch(ui, &mut d.auto_sync_scene_category);
            },
        );
    });

    v_card(ui, w, "TWITCH ACCOUNT", |ui, iw| {
        setting_row(ui, iw, "Channel name", None, |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.twitch_channel).hint_text("your_channel").desired_width(cw));
        });
        setting_row(ui, iw, "Chat username", Some("Optional — leave empty for read-only anonymous chat."), |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.twitch_username).hint_text("bot_or_your_username").desired_width(cw));
        });
        setting_row(
            ui,
            iw,
            "OAuth token",
            Some("Scopes: chat:read, chat:edit, channel:manage:broadcast (twitchtokengenerator.com)."),
            |ui, cw| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.twitch_oauth_token)
                            .password(!*show_token)
                            .hint_text("oauth:xxxxxxxx")
                            .desired_width((cw - 62.0).max(120.0)),
                    );
                    if tool_button(ui, if *show_token { "Hide" } else { "Show" }, *show_token).clicked() {
                        *show_token = !*show_token;
                    }
                });
            },
        );
        setting_row(ui, iw, "Client ID (Helix)", Some("Optional — enables live Title/Category sync, EventSub & Chat Mod."), |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.twitch_client_id).hint_text("Twitch app Client ID").desired_width(cw));
        });
        setting_row(ui, iw, "Twitch stream key", None, |ui, cw| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.stream_key)
                        .password(!*show_key)
                        .hint_text("live_xxxxxxxx")
                        .desired_width((cw - 62.0).max(120.0)),
                );
                if tool_button(ui, if *show_key { "Hide" } else { "Show" }, *show_key).clicked() {
                    *show_key = !*show_key;
                }
            });
        });
    });

    v_card(ui, w, "KICK ACCOUNT", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Kick channel slug",
            Some("e.g. your_kick_name — connects live chat over Pusher WebSockets."),
            |ui, cw| {
                ui.add(egui::TextEdit::singleline(&mut d.kick_channel).hint_text("your_kick_name").desired_width(cw));
            },
        );
        setting_row(
            ui,
            iw,
            "Chatroom ID (opt)",
            Some("Optional manual override if Cloudflare blocks automatic kick.com API lookup."),
            |ui, cw| {
                ui.add(egui::TextEdit::singleline(&mut d.kick_chatroom_id).hint_text("e.g. 12345678").desired_width(cw));
            },
        );
        setting_row(ui, iw, "Kick stream URL", None, |ui, cw| {
            ui.add(
                egui::TextEdit::singleline(&mut d.kick_stream_url)
                    .hint_text(DEFAULT_KICK_STREAM_URL)
                    .desired_width(cw),
            );
        });
        setting_row(ui, iw, "Kick stream key", None, |ui, cw| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.kick_stream_key)
                        .password(!*show_kick_key)
                        .hint_text("sk_us-west-2_xxxxxxxx")
                        .desired_width((cw - 62.0).max(120.0)),
                );
                if tool_button(ui, if *show_kick_key { "Hide" } else { "Show" }, *show_kick_key).clicked() {
                    *show_kick_key = !*show_kick_key;
                }
            });
        });
    });

    v_card(ui, w, "YOUTUBE LIVE", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Video / Channel ID",
            Some("Live broadcast URL, 11-char Video ID, or UC... Channel ID for Live Chat & Super Chats."),
            |ui, cw| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.youtube_channel_or_video)
                        .hint_text("https://youtube.com/watch?v=... or Video ID")
                        .desired_width(cw),
                );
            },
        );
        setting_row(ui, iw, "YouTube RTMP URL", None, |ui, cw| {
            ui.add(
                egui::TextEdit::singleline(&mut d.youtube_rtmp_url)
                    .hint_text(DEFAULT_YOUTUBE_RTMP_URL)
                    .desired_width(cw),
            );
        });
        setting_row(ui, iw, "YouTube stream key", None, |ui, cw| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.youtube_stream_key)
                        .password(!*show_yt_key)
                        .hint_text("xxxx-xxxx-xxxx-xxxx-xxxx")
                        .desired_width((cw - 62.0).max(120.0)),
                );
                if tool_button(ui, if *show_yt_key { "Hide" } else { "Show" }, *show_yt_key).clicked() {
                    *show_yt_key = !*show_yt_key;
                }
            });
        });
        setting_row(
            ui,
            iw,
            "Data API v3 key (opt)",
            Some("Optional — enables official YouTube Live Chat polling & automatic Super Chat donation alerts."),
            |ui, cw| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.youtube_api_key)
                            .password(!*show_yt_api)
                            .hint_text("AIzaSy...")
                            .desired_width((cw - 62.0).max(120.0)),
                    );
                    if tool_button(ui, if *show_yt_api { "Hide" } else { "Show" }, *show_yt_api).clicked() {
                        *show_yt_api = !*show_yt_api;
                    }
                });
            },
        );
    });

    v_card(ui, w, "INGEST & TESTING", |ui, iw| {
        setting_row(ui, iw, "Ingest server", None, |ui, cw| {
            egui::ComboBox::from_id_salt("set_ingest")
                .selected_text(d.ingest_server.label())
                .width(cw.min(280.0))
                .show_ui(ui, |ui| {
                    for srv in IngestServer::all() {
                        ui.selectable_value(&mut d.ingest_server, srv, srv.label());
                    }
                });
        });
        if d.ingest_server == IngestServer::Custom {
            setting_row(ui, iw, "Custom RTMP URL", None, |ui, cw| {
                ui.add(egui::TextEdit::singleline(&mut d.custom_rtmp_url).hint_text("rtmp://live.twitch.tv/app").desired_width(cw));
            });
        }
        setting_row(
            ui,
            iw,
            "Bandwidth test mode",
            Some("Appends ?bandwidthtest=true so you can verify bitrate & frames privately."),
            |ui, _| {
                toggle_switch(ui, &mut d.bandwidth_test);
            },
        );
    });
}

// ============================================================================
// Tab 2: Video & Stream
// ============================================================================

fn tab_video(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    opt_running: bool,
    opt_report: Option<&streamox_engine::OptimizeReport>,
    run_opt: &mut bool,
    apply_opt: &mut bool,
) {
    v_card(ui, w, "AUTO-OPTIMIZE PC WIZARD", |ui, _iw| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(bold("Hardware & Ingest Auto-Detect", 12.5, TEXT_PRIMARY));
                ui.label(RichText::new("Detects GPU encoder, display Hz, and pings Twitch servers.").size(11.5).color(TEXT_DIM));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if opt_running {
                    ui.label(bold("Probing...", 12.0, AMBER));
                } else if cta_button(ui, "Run Wizard", ACCENT, ACCENT_TEXT, vec2(102.0, 28.0)).clicked() {
                    *run_opt = true;
                }
            });
        });
        if let Some(rep) = opt_report {
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, ACCENT))
                .corner_radius(CTRL_RADIUS)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold(
                        format!(
                            "{} -> {}  ·  {}x{} @ {}Hz",
                            rep.gpu_name,
                            rep.recommended_encoder.short_label(),
                            rep.monitor_width,
                            rep.monitor_height,
                            rep.monitor_hz
                        ),
                        12.0,
                        TEXT_PRIMARY,
                    ));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for p in &rep.pings {
                            let ms = p.latency_ms.map(|m| format!("{m} ms")).unwrap_or_else(|| "timeout".into());
                            let best = p.server == rep.recommended_ingest;
                            let name = p.server.label().split(':').next_back().unwrap_or("Auto").trim();
                            status_chip(ui, if best { EMERALD } else { TEXT_DIM }, &format!("{name}: {ms}"), if best { EMERALD } else { TEXT_MUTED });
                        }
                    });
                    ui.add_space(6.0);
                    if cta_button(ui, "Apply Optimal Settings", ACCENT, ACCENT_TEXT, vec2(156.0, 26.0)).clicked() {
                        *apply_opt = true;
                    }
                });
        }
    });

    v_card(ui, w, "ENCODING & OUTPUT (8K UHD DOWN TO 360P SD)", |ui, iw| {
        let res_hint = if d.resolution == Resolution::P4320 {
            Some("8K UHD: Auto-selects HEVC/AV1 for Local Recording & YouTube. Twitch/Kick cap streaming at 1080p/1440p.")
        } else if d.resolution == Resolution::P2160 {
            Some("4K UHD: Supported on YouTube Live & Local Recording. Twitch/Kick cap streaming at 1080p/1440p.")
        } else {
            None
        };
        setting_row(ui, iw, "Output Resolution", res_hint, |ui, cw| {
            egui::ComboBox::from_id_salt("set_res_8k")
                .selected_text(d.resolution.label())
                .width(cw.min(260.0))
                .show_ui(ui, |ui| {
                    for r in Resolution::all() {
                        if ui.selectable_value(&mut d.resolution, r, r.label()).changed() {
                            d.bitrate_kbps = r.recommended_bitrate_kbps(d.fps, false);
                            if r == Resolution::P4320 && d.video_codec == streamox_core::VideoCodec::H264 {
                                d.video_codec = streamox_core::VideoCodec::Hevc;
                            }
                        }
                    }
                });
        });
        setting_row(
            ui,
            iw,
            "Frame rate (FPS)",
            Some("Local recording supports up to 120 FPS; streaming defaults to 60 FPS."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    for fps in [24u32, 30, 48, 60, 120] {
                        if tool_button(ui, &format!("{fps} FPS"), d.fps == fps).clicked() {
                            d.fps = fps;
                            d.bitrate_kbps = d.resolution.recommended_bitrate_kbps(fps, false);
                        }
                    }
                });
            },
        );
        setting_row(ui, iw, "Hardware encoder", Some(d.encoder.description()), |ui, cw| {
            egui::ComboBox::from_id_salt("set_enc")
                .selected_text(d.encoder.label())
                .width(cw.min(260.0))
                .show_ui(ui, |ui| {
                    for e in EncoderKind::all() {
                        ui.selectable_value(&mut d.encoder, e, e.label());
                    }
                });
        });
        setting_row(
            ui,
            iw,
            "Video Codec",
            Some("H.264 for Twitch/Kick; HEVC (H.265) or AV1 for 4K/8K Local Recording & YouTube."),
            |ui, cw| {
                egui::ComboBox::from_id_salt("set_vcodec")
                    .selected_text(d.video_codec.label())
                    .width(cw.min(260.0))
                    .show_ui(ui, |ui| {
                        for vc in streamox_core::VideoCodec::all() {
                            ui.selectable_value(&mut d.video_codec, vc, vc.label());
                        }
                    });
            },
        );
        let suggested_stream = d.resolution.recommended_bitrate_kbps(d.fps, false);
        let suggested_rec = d.resolution.recommended_bitrate_kbps(d.fps, true);
        let br_hint = if d.bitrate_kbps > 6000 && d.streams_to_twitch() {
            Some("Twitch caps non-partners near 6000 kbps; YouTube & Local Recording support 20,000–65,000+ kbps.")
        } else {
            None
        };
        setting_row(ui, iw, "Bitrate (kbps)", br_hint, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Slider::new(&mut d.bitrate_kbps, 800..=80_000).logarithmic(true));
                if tool_button(ui, &format!("Auto ({suggested_stream})"), d.bitrate_kbps == suggested_stream).clicked() {
                    d.bitrate_kbps = suggested_stream;
                }
                if suggested_rec != suggested_stream
                    && tool_button(ui, &format!("Rec ({suggested_rec})"), d.bitrate_kbps == suggested_rec).clicked()
                {
                    d.bitrate_kbps = suggested_rec;
                }
            });
        });
        setting_row(
            ui,
            iw,
            "Dynamic bitrate",
            Some("Automatically lowers bitrate target when network frame drops spike."),
            |ui, _| {
                toggle_switch(ui, &mut d.dynamic_bitrate_enabled);
            },
        );
        setting_row(
            ui,
            iw,
            "Auto-reconnect",
            Some("Automatically retries RTMP/RTMPS with exponential backoff (2s -> 5s -> 10s) if connection drops."),
            |ui, _| {
                toggle_switch(ui, &mut d.auto_reconnect_enabled);
            },
        );
        setting_row(
            ui,
            iw,
            "Composite overlays",
            Some("Composites active StreamOx overlay layers cleanly into the outbound FFmpeg broadcast."),
            |ui, _| {
                toggle_switch(ui, &mut d.composite_overlays_into_stream);
            },
        );
    });

    v_card(ui, w, "LOCAL RECORDING & VERTICAL 9:16 CLIPS", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Auto-remux to .mp4",
            Some("Records crash-safe .mkv into recordings/ and automatically remuxes to .mp4 on Stop."),
            |ui, _| {
                toggle_switch(ui, &mut d.record_auto_remux_mp4);
            },
        );
        setting_row(
            ui,
            iw,
            "Vertical 9:16 clips",
            Some("Also generates a TikTok / YouTube Shorts 9:16 vertical clip (clips/vertical/) on every Save Clip / Hype Clip."),
            |ui, _| {
                toggle_switch(ui, &mut d.vertical_clip_enabled);
            },
        );
    });

    v_card(ui, w, "VIRTUAL CAMERA OUTPUT", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Device name",
            Some("Output StreamOx scene into Discord, Zoom, or Teams (requires DirectShow VirtualCam sink on Windows)."),
            |ui, cw| {
                ui.add(egui::TextEdit::singleline(&mut d.virtual_cam_device_name).desired_width(cw));
            },
        );
    });

    v_card(ui, w, "SCREEN CAPTURE", |ui, iw| {
        setting_row(ui, iw, "Capture method", None, |ui, cw| {
            egui::ComboBox::from_id_salt("set_cap")
                .selected_text(d.capture_backend.label())
                .width(cw.min(240.0))
                .show_ui(ui, |ui| {
                    for c in [CaptureBackend::GdiGrab, CaptureBackend::DdaGrab] {
                        ui.selectable_value(&mut d.capture_backend, c, c.label());
                    }
                });
        });
        let mons = streamox_engine::list_monitors();
        let cur_mon_lbl = mons
            .iter()
            .find(|m| m.index == d.capture_monitor)
            .map(|m| m.display_label())
            .unwrap_or_else(|| format!("Monitor {}", d.capture_monitor + 1));
        setting_row(
            ui,
            iw,
            "Target monitor",
            Some("Captures ONLY the selected physical monitor (never combined multi-monitor desktop)."),
            |ui, cw| {
                egui::ComboBox::from_id_salt("set_cap_mon")
                    .selected_text(cur_mon_lbl)
                    .width(cw.min(280.0))
                    .show_ui(ui, |ui| {
                        for m in &mons {
                            ui.selectable_value(&mut d.capture_monitor, m.index, m.display_label());
                        }
                    });
            },
        );
        if d.capture_backend == CaptureBackend::GdiGrab {
            setting_row(
                ui,
                iw,
                "Target window",
                Some("Optional window title filter; leave empty to capture the selected monitor."),
                |ui, cw| {
                    ui.add(egui::TextEdit::singleline(&mut d.capture_window).hint_text("Window title substring").desired_width(cw));
                },
            );
        }
    });
}

// ============================================================================
// Tab 3: Audio & Mixer
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_audio(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    devices: &[String],
    out_devices: &[String],
    diag: &streamox_engine::AudioDiagnostic,
    tts_voices: &[String],
    refresh_audio: &mut bool,
    run_mic_test: &mut bool,
    test_tts: &mut bool,
    skip_tts: &mut bool,
) {
    v_card(ui, w, "WINDOWS WASAPI AUDIO ENGINE (MIC & DESKTOP LOOPBACK)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Microphone (Input)",
            Some(&format!("Active WASAPI capture: {}", diag.active_mic_name)),
            |ui, cw| {
                ui.horizontal(|ui| {
                    let cur = d
                        .audio_device
                        .clone()
                        .unwrap_or_else(|| "System Default (Auto)".into());
                    egui::ComboBox::from_id_salt("set_aud")
                        .selected_text(cur)
                        .width((cw - 80.0).max(160.0))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.audio_device, None, "System Default (Auto)");
                            for dev in devices {
                                ui.selectable_value(&mut d.audio_device, Some(dev.clone()), dev);
                            }
                        });
                    if tool_button(ui, "Refresh", false).clicked() {
                        *refresh_audio = true;
                    }
                });
            },
        );
        setting_row(
            ui,
            iw,
            "Desktop / Game Audio",
            Some(&format!(
                "WASAPI Loopback (captures games, Discord, music): {}",
                diag.active_desktop_name
            )),
            |ui, cw| {
                let cur = d
                    .desktop_audio_device
                    .clone()
                    .unwrap_or_else(|| "System Default Output (Loopback)".into());
                egui::ComboBox::from_id_salt("set_aud_out")
                    .selected_text(cur)
                    .width(cw.min(320.0))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut d.desktop_audio_device,
                            None,
                            "System Default Output (Loopback)",
                        );
                        for dev in out_devices {
                            ui.selectable_value(
                                &mut d.desktop_audio_device,
                                Some(dev.clone()),
                                dev,
                            );
                        }
                    });
            },
        );
        let lang = d.language;
        setting_row(
            ui,
            iw,
            tr(lang, "monitoring_device"),
            Some(&format!(
                "Low-latency WASAPI headphones/playback output ({})",
                if diag.monitor_stream_active {
                    format!("Active: {}", diag.active_monitor_name)
                } else {
                    "Idle — opens lazily when a channel is monitored".into()
                }
            )),
            |ui, cw| {
                let def_lbl = tr(lang, "monitoring_device_default");
                let cur = d
                    .monitoring_device_id
                    .clone()
                    .unwrap_or_else(|| def_lbl.to_string());
                egui::ComboBox::from_id_salt("set_aud_mon_dev")
                    .selected_text(cur)
                    .width(cw.min(320.0))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.monitoring_device_id, None, def_lbl);
                        for dev in out_devices {
                            ui.selectable_value(
                                &mut d.monitoring_device_id,
                                Some(dev.clone()),
                                dev,
                            );
                        }
                    });
            },
        );
        setting_row(
            ui,
            iw,
            "Audio Diagnostic",
            Some("Speak into your mic during the 3-second check to confirm real WASAPI signal before going live."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    if tool_button(
                        ui,
                        if diag.testing { "Listening..." } else { "Test Audio (3s Mic Check)" },
                        diag.testing,
                    )
                    .clicked()
                    {
                        *run_mic_test = true;
                    }
                    let col = if diag.testing {
                        palette().accent
                    } else if diag.signal_ok {
                        EMERALD
                    } else {
                        AMBER
                    };
                    ui.label(bold(&diag.status_text, 11.5, col));
                    ui.label(
                        RichText::new(format!("(Live: {:.1} dB)", diag.current_db))
                            .monospace()
                            .size(10.5)
                            .color(palette().text_muted),
                    );
                });
            },
        );
        setting_row(
            ui,
            iw,
            "Monitor Mic (Loopback)",
            Some("Plays your real-time RNNoise/Limiter-processed mic directly to headphones."),
            |ui, _| {
                toggle_switch(ui, &mut d.mic_monitor_enabled);
            },
        );
        setting_row(ui, iw, "Audio bitrate", None, |ui, _| {
            ui.horizontal(|ui| {
                for kbps in [128u32, 160, 192, 320] {
                    if tool_button(ui, &format!("{kbps}k"), d.audio_bitrate_kbps == kbps).clicked() {
                        d.audio_bitrate_kbps = kbps;
                    }
                }
            });
        });
        setting_row(ui, iw, "Mute microphone", Some("Silences microphone in live mix & recordings."), |ui, _| {
            toggle_switch(ui, &mut d.mic_muted);
        });
        setting_row(
            ui,
            iw,
            "Twitch VOD Track 2",
            Some("Writes dual audio tracks in MKV recordings and separates NO-VOD strips cleanly."),
            |ui, _| {
                toggle_switch(ui, &mut d.vod_track_enabled);
            },
        );
    });

    v_card(ui, w, "PRO MIC AUDIO DSP (RUST RNNOISE)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "AI Noise Cancel",
            Some("Pure-Rust RNNoise neural noise suppressor — eliminates keyboard clicks & fan hum."),
            |ui, _| {
                toggle_switch(ui, &mut d.mic_ai_noise_cancel);
            },
        );
        setting_row(
            ui,
            iw,
            "Auto-Ducking",
            Some("Smoothly lowers game & music audio while you speak, then restores automatically."),
            |ui, _| {
                toggle_switch(ui, &mut d.mic_auto_ducking);
            },
        );
        if d.mic_auto_ducking {
            setting_row(ui, iw, "Duck depth (dB)", None, |ui, _| {
                ui.add(egui::Slider::new(&mut d.mic_duck_depth_db, -14.0..=-4.0).suffix(" dB"));
            });
            setting_row(ui, iw, "Release speed", None, |ui, _| {
                ui.add(egui::Slider::new(&mut d.mic_duck_release_ms, 80..=800).suffix(" ms"));
            });
        }
        setting_row(
            ui,
            iw,
            "Mic Limiter (-1 dB)",
            Some("Prevents clipping & distortion when shouting."),
            |ui, _| {
                toggle_switch(ui, &mut d.mic_limiter_enabled);
            },
        );
    });

    v_card(ui, w, "NATIVE TEXT-TO-SPEECH (WINDOWS SAPI)", |ui, iw| {
        setting_row(ui, iw, "Enable TTS", Some("Non-blocking local Windows TTS for donations & !tts redemptions."), |ui, _| {
            toggle_switch(ui, &mut d.tts_enabled);
        });
        setting_row(ui, iw, "Triggers", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut d.tts_read_donations, "Read Donation alerts");
                ui.checkbox(&mut d.tts_chat_command_enabled, "Allow !tts <msg> in chat");
            });
        });
        setting_row(ui, iw, "Voice", None, |ui, cw| {
            let cur = if d.tts_voice.is_empty() { "(System Default)".to_string() } else { d.tts_voice.clone() };
            egui::ComboBox::from_id_salt("set_tts_voice")
                .selected_text(cur)
                .width(cw.min(280.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(d.tts_voice.is_empty(), "(System Default)").clicked() {
                        d.tts_voice.clear();
                    }
                    for v in tts_voices {
                        if ui.selectable_label(&d.tts_voice == v, v).clicked() {
                            d.tts_voice = v.clone();
                        }
                    }
                });
        });
        setting_row(ui, iw, "Speed & Volume", None, |ui, _| {
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut d.tts_speed, -5..=5).prefix("Rate "));
                ui.add(egui::Slider::new(&mut d.tts_volume, 0..=100).suffix("%"));
            });
        });
        setting_row(ui, iw, "Profanity filter", Some("Filters common profanity words automatically before speaking."), |ui, _| {
            toggle_switch(ui, &mut d.tts_profanity_filter);
        });
        setting_row(ui, iw, "Quick test", None, |ui, _| {
            ui.horizontal(|ui| {
                if tool_button(ui, "Test TTS", false).clicked() {
                    *test_tts = true;
                }
                if tool_button(ui, "Skip Current TTS", false).clicked() {
                    *skip_tts = true;
                }
            });
        });
    });
}

// ============================================================================
// Tab 4: Overlays & Alerts (includes Alert Studio + .soxpack)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_overlays_and_alerts(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    scenes: &mut streamox_overlay::SceneCollection,
    studio: &mut streamox_alerts::AlertStudioConfig,
    scene_dirty: &mut bool,
    alert_dirty: &mut bool,
    restart_eventsub: &mut bool,
    restart_webhook: &mut bool,
    test_donate: &mut bool,
    reset_scene: &mut bool,
    open_folder: &mut bool,
    export_pack: &mut bool,
    import_pack: &mut bool,
    import_obs: &mut bool,
    emote_count: usize,
    reload_emotes: &mut bool,
) {
    v_card(ui, w, "NATIVE THIRD-PARTY EMOTES (7TV / BTTV / FFZ)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Emote providers",
            Some("Renders global & channel emotes inline in Chat Dock, Pop-Out, Ghost HUD & Overlay ChatBox."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut d.emotes_7tv_enabled, "7TV");
                    ui.checkbox(&mut d.emotes_bttv_enabled, "BetterTTV (BTTV)");
                    ui.checkbox(&mut d.emotes_ffz_enabled, "FrankerFaceZ (FFZ)");
                });
            },
        );
        setting_row(ui, iw, "Cached catalog", None, |ui, _| {
            ui.horizontal(|ui| {
                status_chip(ui, EMERALD, &format!("{emote_count} emotes loaded"), palette().text_primary);
                if tool_button(ui, "Reload Emotes", false).clicked() {
                    *reload_emotes = true;
                }
            });
        });
    });

    v_card(ui, w, "OVERLAY THEME & PACKS", |ui, iw| {
        setting_row(ui, iw, "Overlay theme (16)", Some("Applies a cohesive animated broadcast style across every widget."), |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for t in OverlayTheme::all() {
                    if tool_button(ui, t.label(), scenes.theme == t).clicked() {
                        scenes.theme = t;
                        *scene_dirty = true;
                    }
                }
            });
        });
        setting_row(ui, iw, "Overlay animations", Some("60 FPS GPU sweeps, GoalBar shimmer, spring alerts & particles. Turn OFF for ultra-low-power mode."), |ui, _| {
            toggle_switch(ui, &mut d.overlay_animations_enabled);
        });
        setting_row(ui, iw, "Sync accent color", Some("Matches overlay accents to active theme (KickOx green, TwitchOx purple, YouTubeOx red, Pixel cyan)."), |ui, _| {
            toggle_switch(ui, &mut d.overlay_sync_accent);
        });
        setting_row(ui, iw, "Scene transition", Some("Animated transition played when switching scenes on stage & Clean Overlay."), |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for tk in SceneTransitionKind::all() {
                    if tool_button(ui, tk.label(), d.scene_transition_kind == tk).clicked() {
                        d.scene_transition_kind = tk;
                    }
                }
            });
        });
        setting_row(ui, iw, "Transition duration", None, |ui, _| {
            ui.add(egui::Slider::new(&mut d.scene_transition_ms, 150..=600).suffix(" ms"));
        });
        setting_row(ui, iw, "Marketplace registry", Some("JSON registry URL for Free Overlay Marketplace."), |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.marketplace_registry_url).desired_width(cw));
        });
        setting_row(ui, iw, "On-stage alerts", None, |ui, _| {
            toggle_switch(ui, &mut d.alert_previews_on_stage);
        });
        setting_row(ui, iw, "Alert volume", None, |ui, _| {
            ui.add(egui::Slider::new(&mut d.alert_volume, 0.0..=1.0));
        });
        setting_row(ui, iw, "Scene bundles", Some("Exports scenes & local assets to .soxpack (never secrets)."), |ui, _| {
            ui.horizontal_wrapped(|ui| {
                if cta_button(ui, "Export .soxpack", ACCENT, ACCENT_TEXT, vec2(120.0, 26.0)).clicked() {
                    *export_pack = true;
                }
                if tool_button(ui, "Import .soxpack", false).clicked() {
                    *import_pack = true;
                }
                if tool_button(ui, "Import from OBS Studio...", false).clicked() {
                    *import_obs = true;
                }
                if tool_button(ui, "Clear All Scenes (Reset to Blank)", false).clicked() {
                    *reset_scene = true;
                }
                if ghost_button(ui, "Open Folder", false).clicked() {
                    *open_folder = true;
                }
            });
        });
    });

    v_card(ui, w, "STREAMOX DONATES", |ui, _iw| {
        let p = palette();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("StreamOx Donates", 13.0, p.text_primary));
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
            RichText::new("Native low-fee EU/Global donations with instant StreamOx alerts — in development. Local Donation Webhooks (Ko-fi / TipeeeStream / StreamElements) and YouTube Super Chats work right now below!")
                .size(11.5)
                .color(p.text_muted),
        );
    });

    v_card(ui, w, "REAL-TIME ALERT SOURCES (EVENTSUB & DONATIONS)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Twitch EventSub WS",
            Some("Live Follows, Subs, Gift Subs, Cheers & Raids (needs Client ID + OAuth)."),
            |ui, _| {
                if toggle_switch(ui, &mut studio.eventsub_enabled).changed() {
                    *alert_dirty = true;
                    *restart_eventsub = true;
                }
            },
        );
        let wh_url = format!(
            "http://127.0.0.1:{}/webhook/donate  |  /webhook/kofi  |  /webhook/streamelements",
            studio.webhook_port
        );
        setting_row(ui, iw, "Donation webhook", Some(&wh_url), |ui, _| {
            ui.horizontal(|ui| {
                if toggle_switch(ui, &mut studio.webhook_enabled).changed() {
                    *alert_dirty = true;
                    *restart_webhook = true;
                }
                if ui
                    .add(egui::DragValue::new(&mut studio.webhook_port).range(1024..=65535).prefix("Port "))
                    .changed()
                {
                    *alert_dirty = true;
                }
                if tool_button(ui, "Test Donation", false).clicked() {
                    *test_donate = true;
                }
            });
        });
    });

    v_card(ui, w, "ALERT STUDIO TEMPLATES", |ui, iw| {
        let rows: [(&str, &mut streamox_alerts::AlertStyleConfig); 4] = [
            ("Follow", &mut studio.follow),
            ("Subscription", &mut studio.sub),
            ("Raid", &mut studio.raid),
            ("Donation", &mut studio.donate),
        ];
        for (name, cfg) in rows {
            setting_row(ui, iw, name, None, |ui, cw| {
                ui.horizontal(|ui| {
                    *alert_dirty |= ui
                        .add(egui::TextEdit::singleline(&mut cfg.template).desired_width((cw - 156.0).max(120.0)))
                        .changed();
                    *alert_dirty |= ui
                        .add(egui::DragValue::new(&mut cfg.duration_secs).range(2.0..=15.0).suffix("s"))
                        .changed();
                    if tool_button(ui, "Img", false).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "gif"])
                            .pick_file()
                        {
                            cfg.image_path = p.to_string_lossy().to_string();
                            *alert_dirty = true;
                        }
                    }
                    if tool_button(ui, "Snd", false).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Audio", &["wav", "mp3"])
                            .pick_file()
                        {
                            cfg.sound_path = p.to_string_lossy().to_string();
                            *alert_dirty = true;
                        }
                    }
                });
            });
        }
    });

    ui.add_space(12.0);
    v_card(ui, w, tr(d.language, "custom_badges_title"), |ui, iw| {
        ui.label(
            RichText::new("Optional local 24×24 PNG icons overriding built-in vector chat badges (100% offline). Kick channel subscriber badges load automatically.")
                .size(11.0)
                .color(palette().text_muted),
        );
        ui.add_space(4.0);
        let badge_rows: [(&str, &mut String); 4] = [
            ("Broadcaster PNG", &mut d.custom_badge_icons.broadcaster_png),
            ("Moderator PNG", &mut d.custom_badge_icons.moderator_png),
            ("VIP PNG", &mut d.custom_badge_icons.vip_png),
            ("Subscriber PNG", &mut d.custom_badge_icons.subscriber_png),
        ];
        for (lbl, slot) in badge_rows {
            setting_row(ui, iw, lbl, None, |ui, cw| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(slot)
                            .hint_text("Default vector icon")
                            .desired_width((cw - 92.0).max(110.0)),
                    );
                    if tool_button(ui, "Browse", false).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("PNG Image", &["png"])
                            .pick_file()
                        {
                            *slot = path.to_string_lossy().to_string();
                        }
                    }
                    if !slot.trim().is_empty() && tool_button(ui, "×", false).clicked() {
                        slot.clear();
                    }
                });
            });
        }
    });
}

// ============================================================================
// Tab 5: Appearance & Layout (6 Themes + Custom Builder + Panel Placement)
// ============================================================================

fn color_hex_picker(ui: &mut egui::Ui, hex: &mut String, fallback: Color32) -> bool {
    let mut c = parse_hex(hex, fallback);
    let mut changed = false;
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgba(&mut c).changed() {
            *hex = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
            changed = true;
        }
        if ui.add(egui::TextEdit::singleline(hex).desired_width(88.0)).changed() {
            changed = true;
        }
    });
    changed
}

fn tab_appearance_and_layout(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    exported_sox: &mut bool,
) -> bool {
    let mut theme_changed = false;

    v_card(ui, w, "APP THEME PRESET", |ui, iw| {
        setting_row(ui, iw, "Active theme", Some(d.theme_preset.description()), |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for preset in AppThemePreset::all() {
                    if tool_button(ui, preset.label(), d.theme_preset == preset).clicked() {
                        d.theme_preset = preset;
                        theme_changed = true;
                    }
                }
            });
        });

        setting_row(
            ui,
            iw,
            "Auto platform brand",
            Some("Shows KickOx / TwitchOx / YouTubeOx brand & window title automatically for platform themes/destinations."),
            |ui, _| {
                toggle_switch(ui, &mut d.auto_platform_brand);
            },
        );
        setting_row(
            ui,
            iw,
            "Pixel stage scanlines",
            Some("Optional faint CRT scanline overlay inside the 16:9 stage when Pixel theme is active (OFF by default for clean video)."),
            |ui, _| {
                toggle_switch(ui, &mut d.pixel_stage_scanlines);
            },
        );

        let lang = d.language;
        if d.theme_preset != AppThemePreset::Custom {
            setting_row(
                ui,
                iw,
                tr(lang, "customize_ui"),
                Some("Copy the active preset into the live Custom UI Theme Editor to customize every color, radius, border, and font scale."),
                |ui, _| {
                    if cta_button(ui, tr(lang, "customize_ui"), ACCENT, ACCENT_TEXT, vec2(148.0, 26.0)).clicked() {
                        d.custom_theme = CustomThemeConfig::from_preset(d.theme_preset);
                        d.theme_preset = AppThemePreset::Custom;
                        theme_changed = true;
                    }
                },
            );
        }
    });

    if d.theme_preset == AppThemePreset::Custom {
        let lang = d.language;
        v_card(ui, w, "CUSTOM UI THEME EDITOR (LIVE PREVIEW)", |ui, iw| {
            setting_row(ui, iw, "Base studio layout", Some("Combine any theme's structural layout with your custom colors."), |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    for lk in StudioLayoutKind::all() {
                        if tool_button(ui, lk.label(), d.custom_theme.base_layout == lk).clicked() {
                            d.custom_theme.base_layout = lk;
                        }
                    }
                });
            });
            setting_row(ui, iw, "Accent Color", Some("Buttons, active selection, mixer tags & active borders."), |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.accent, ACCENT);
            });
            setting_row(ui, iw, "Canvas Well Background", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.bg_base, BG_BASE);
            });
            setting_row(ui, iw, "Dock / Panel Surface", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.bg_panel, BG_ELEVATED);
            });
            setting_row(ui, iw, "Header & Top/Status Bar", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.bg_bar, BG_BAR);
            });
            setting_row(ui, iw, "Primary Text", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.text_primary, TEXT_PRIMARY);
            });
            setting_row(ui, iw, "Muted Text", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.text_muted, TEXT_MUTED);
            });
            setting_row(ui, iw, "Border / Hairline", None, |ui, _| {
                theme_changed |= color_hex_picker(ui, &mut d.custom_theme.border_color, BORDER);
            });
            setting_row(ui, iw, "Corner Radius", Some("0 px sharp -> 10 px rounded."), |ui, _| {
                theme_changed |= ui
                    .add(egui::Slider::new(&mut d.custom_theme.corner_radius, 0..=10).suffix(" px"))
                    .changed();
            });
            setting_row(ui, iw, "UI Font Scale", Some("Scale typography cleanly across all docks & dialogs (85% - 125%)."), |ui, _| {
                let mut pct = (d.custom_theme.font_scale * 100.0).round() as u32;
                if ui.add(egui::Slider::new(&mut pct, 85..=125).suffix("%")).changed() {
                    d.custom_theme.font_scale = (pct as f32 / 100.0).clamp(0.85, 1.25);
                    theme_changed = true;
                }
            });
            setting_row(ui, iw, "Border Contrast", None, |ui, _| {
                ui.horizontal(|ui| {
                    for bc in BorderContrast::all() {
                        if tool_button(ui, bc.label(), d.custom_theme.border_contrast == bc).clicked() {
                            d.custom_theme.border_contrast = bc;
                            theme_changed = true;
                        }
                    }
                });
            });
            setting_row(ui, iw, "UI Density", None, |ui, _| {
                ui.horizontal(|ui| {
                    for den in UiDensity::all() {
                        if tool_button(ui, den.label(), d.custom_theme.density == den).clicked() {
                            d.custom_theme.density = den;
                            theme_changed = true;
                        }
                    }
                });
            });
            setting_row(
                ui,
                iw,
                "Share & Reset",
                Some("Export/import lightweight .soxtheme JSON files or reset back to preset defaults."),
                |ui, _| {
                    ui.horizontal_wrapped(|ui| {
                        if tool_button(ui, tr(lang, "export_theme"), false).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name("my_streamox_theme.soxtheme")
                                .add_filter("StreamOx Theme", &["soxtheme", "json"])
                                .save_file()
                            {
                                if let Ok(json) = d.custom_theme.to_soxtheme_json() {
                                    if std::fs::write(path, json).is_ok() {
                                        *exported_sox = true;
                                    }
                                }
                            }
                        }
                        if tool_button(ui, tr(lang, "import_theme"), false).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("StreamOx Theme", &["soxtheme", "json"])
                                .pick_file()
                            {
                                if let Ok(raw) = std::fs::read_to_string(path) {
                                    if let Ok(loaded) = CustomThemeConfig::from_soxtheme_json(&raw) {
                                        d.custom_theme = loaded;
                                        theme_changed = true;
                                    }
                                }
                            }
                        }
                        if ghost_button(ui, tr(lang, "reset_theme"), false).clicked() {
                            d.custom_theme = CustomThemeConfig::from_preset(AppThemePreset::Old);
                            theme_changed = true;
                        }
                    });
                },
            );
        });
    }

    v_card(ui, w, "WORKSPACE LAYOUT PRESETS", |ui, iw| {
        setting_row(ui, iw, "Quick presets", Some("Instantly moves Chat, Scenes/Layers Sidebar & Stage Toolbar."), |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for preset in LayoutPreset::all() {
                    if tool_button(ui, preset.label(), false).clicked() {
                        d.layout = WorkspaceLayoutConfig::from_preset(preset);
                    }
                }
                if ghost_button(ui, "Reset Layout", false).clicked() {
                    d.layout = WorkspaceLayoutConfig::default();
                }
            });
        });
        setting_row(ui, iw, "Chat dock position", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for pos in ChatDockPosition::all() {
                    if tool_button(ui, pos.label(), d.layout.chat_position == pos).clicked() {
                        d.layout.chat_position = pos;
                    }
                }
            });
        });
        setting_row(ui, iw, "Scenes sidebar", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for pos in SidebarPosition::all() {
                    if tool_button(ui, pos.label(), d.layout.sidebar_position == pos).clicked() {
                        d.layout.sidebar_position = pos;
                    }
                }
            });
        });
        setting_row(ui, iw, "Stage toolbar", None, |ui, _| {
            ui.horizontal(|ui| {
                for pos in ToolbarPosition::all() {
                    if tool_button(ui, pos.label(), d.layout.toolbar_position == pos).clicked() {
                        d.layout.toolbar_position = pos;
                    }
                }
            });
        });
    });

    theme_changed
}

// ============================================================================
// Tab 6: Ghost HUD (Freely Movable, Resizable & Modular)
// ============================================================================

fn tab_ghost_hud(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    reset_hud_pos: &mut bool,
    snap_hud: &mut Option<GhostHudCorner>,
) {
    v_card(ui, w, "GHOST HUD WINDOW & POSITIONING", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Enable Ghost HUD",
            Some("Invisible to OBS, StreamOx capture & Twitch (Win32 WDA_EXCLUDEFROMCAPTURE)."),
            |ui, _| {
                toggle_switch(ui, &mut d.ghost_hud_enabled);
            },
        );
        setting_row(
            ui,
            iw,
            "Click-through lock",
            Some("When unlocked, drag anywhere & resize edges freely. Press F9 anytime to toggle."),
            |ui, _| {
                ui.horizontal(|ui| {
                    toggle_switch(ui, &mut d.ghost_hud_locked);
                    ui.label(
                        RichText::new(if d.ghost_hud_locked {
                            "Locked (clicks pass into game)"
                        } else {
                            "Unlocked (drag & resize enabled)"
                        })
                        .size(12.0)
                        .color(if d.ghost_hud_locked { EMERALD } else { ACCENT_HOVER }),
                    );
                });
            },
        );
        setting_row(ui, iw, "Quick snap presets", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for c in GhostHudCorner::snap_presets() {
                    if tool_button(ui, c.label(), d.ghost_hud_corner == c).clicked() {
                        *snap_hud = Some(c);
                    }
                }
                if ghost_button(ui, "Reset", false).clicked() {
                    *reset_hud_pos = true;
                }
            });
        });
        setting_row(ui, iw, "Saved geometry", Some("Updated automatically when you drag or resize the unlocked HUD."), |ui, _| {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut d.ghost_hud_x).prefix("X "));
                ui.add(egui::DragValue::new(&mut d.ghost_hud_y).prefix("Y "));
                ui.add(egui::DragValue::new(&mut d.ghost_hud_width).range(220.0..=900.0).prefix("W "));
                ui.add(egui::DragValue::new(&mut d.ghost_hud_height).range(90.0..=900.0).prefix("H "));
            });
        });
    });

    v_card(ui, w, "MODULAR HUD ELEMENTS", |ui, iw| {
        setting_row(ui, iw, "Visible modules", None, |ui, _| {
            ui.vertical(|ui| {
                ui.checkbox(&mut d.ghost_hud_show_status, "Live Status & Uptime bar");
                ui.checkbox(&mut d.ghost_hud_show_health, "Stream Health (FPS, kbps, ms)");
                ui.checkbox(&mut d.ghost_hud_show_viewers, "Viewer Count badge");
                ui.checkbox(&mut d.ghost_hud_show_chat, "Mini Live Chat feed");
                ui.checkbox(&mut d.ghost_hud_show_alerts, "Alert Toast notifications");
            });
        });
    });

    v_card(ui, w, "APPEARANCE & LAYOUT", |ui, iw| {
        setting_row(ui, iw, "Layout orientation", None, |ui, _| {
            ui.horizontal(|ui| {
                for lay in GhostHudLayout::all() {
                    if tool_button(ui, lay.label(), d.ghost_hud_layout == lay).clicked() {
                        d.ghost_hud_layout = lay;
                    }
                }
            });
        });
        setting_row(ui, iw, "Accent style", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for acc in GhostHudAccent::all() {
                    if tool_button(ui, acc.label(), d.ghost_hud_accent == acc).clicked() {
                        d.ghost_hud_accent = acc;
                    }
                }
            });
        });
        setting_row(ui, iw, "Background opacity", Some("0% = fully transparent floating text; 90% = frosted dark."), |ui, _| {
            ui.add(egui::Slider::new(&mut d.ghost_hud_opacity, 0.0..=0.90));
        });
        setting_row(ui, iw, "Text size", None, |ui, _| {
            ui.add(egui::Slider::new(&mut d.ghost_hud_font_size, 11.0..=18.0).suffix(" px"));
        });
        setting_row(ui, iw, "Max chat lines", None, |ui, _| {
            ui.add(egui::Slider::new(&mut d.ghost_hud_max_lines, 3..=15));
        });
        setting_row(ui, iw, "Chat fade-out (s)", Some("0s = keep messages visible; >0s fades old messages out."), |ui, _| {
            ui.add(egui::Slider::new(&mut d.ghost_hud_fade_secs, 0.0..=60.0).suffix(" s"));
        });
    });
}

// ============================================================================
// Tab 6: Performance & Sleep Mode (Eco Gaming Mode)
// ============================================================================

fn tab_performance(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    trigger_sleep: &mut bool,
) {
    v_card(ui, w, "UI PREVIEW & RESOURCE OPTIMIZATION", |ui, iw| {
        setting_row(
            ui,
            iw,
            tr(d.language, "ultra_low_ram_title"),
            Some(tr(d.language, "ultra_low_ram_hint")),
            |ui, _| {
                toggle_switch(ui, &mut d.ultra_low_ram_mode);
            },
        );
        setting_row(
            ui,
            iw,
            "Performance Mode",
            Some("Disables live canvas preview rendering while keeping Stream, Recording, Audio & Chat running at full speed."),
            |ui, _| {
                toggle_switch(ui, &mut d.performance_mode);
            },
        );
        setting_row(
            ui,
            iw,
            "UI Preview FPS Cap",
            Some("Decouples in-app preview texture upload rate from your 60 FPS stream/recording output."),
            |ui, _| {
                ui.horizontal(|ui| {
                    for fps in [15u32, 30, 60] {
                        if tool_button(ui, &format!("{fps} FPS"), d.preview_fps == fps).clicked() {
                            d.preview_fps = fps;
                        }
                    }
                });
            },
        );
        setting_row(
            ui,
            iw,
            "Auto-Pause When Minimized",
            Some("Automatically suspends preview texture uploads & VU-meter repaints when StreamOx is minimized (~0% UI CPU/GPU while gaming)."),
            |ui, _| {
                toggle_switch(ui, &mut d.auto_pause_minimized);
            },
        );
    });

    v_card(ui, w, "PERFORMANCE SLEEP MODE (ECO / MAX GAME FPS)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Sleep companion",
            Some("Suspends main Studio UI, 16:9 stage preview & animations while keeping the stream encoder running."),
            |ui, _| {
                ui.vertical(|ui| {
                    for tgt in PerformanceSleepTarget::all() {
                        ui.selectable_value(&mut d.perf_sleep_target, tgt, tgt.label());
                    }
                });
            },
        );
        setting_row(ui, iw, "Quick toggle (F12)", Some("Saves GPU/CPU while gaming — press F12 anytime to wake Studio."), |ui, _| {
            if cta_button(ui, "Toggle Sleep Mode Now (F12)", ACCENT, ACCENT_TEXT, vec2(210.0, 28.0)).clicked() {
                *trigger_sleep = true;
            }
        });
    });
}

// ============================================================================
// Tab 7: IRL & Sensors (SRT, Anti-Dox Home Privacy Zone & Heart Rate Monitor)
// ============================================================================

fn tab_irl_mode(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    scenes: &[(String, String)],
) {
    let scene_name_for = |id: &str| -> String {
        if id.is_empty() {
            "(Auto / BRB Overlay)".to_string()
        } else {
            scenes
                .iter()
                .find(|(sid, _)| sid == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| id.to_string())
        }
    };

    v_card(ui, w, "HOME-PC SRT INGEST LISTENER (€0/MONTH IRL RIG)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Enable IRL Mode",
            Some("Runs a local SRT listener on your Home PC for Moblin (iOS), Larix (Android) or /irl-cam browser camera."),
            |ui, _| {
                toggle_switch(ui, &mut d.irl.enabled);
            },
        );
        setting_row(ui, iw, "SRT UDP port", Some("Default 9000 — zero port-forwarding needed when using Tailscale."), |ui, _| {
            ui.add(egui::DragValue::new(&mut d.irl.srt_port).range(1024..=65535));
        });
        setting_row(ui, iw, "SRT latency (ms)", Some("Higher latency (600-1500ms) resists 4G/5G cell tower handoffs."), |ui, _| {
            ui.add(egui::Slider::new(&mut d.irl.srt_latency_ms, 200..=2000).suffix(" ms"));
        });
        setting_row(ui, iw, "SRT passphrase (opt)", Some("Optional encryption key (10+ characters if set)."), |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.irl.srt_passphrase).hint_text("Leave empty or 10+ chars").desired_width(cw));
        });
        setting_row(ui, iw, "Prefer Tailscale IP", Some("Auto-detects 100.x.y.z Tailscale IP for outdoor 4G/5G QR codes."), |ui, _| {
            toggle_switch(ui, &mut d.irl.use_tailscale);
        });
    });

    v_card(ui, w, "AUTOMATIC DISCONNECT PROTECTION (NOALBS REPLACEMENT)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Auto scene switch",
            Some("Keeps Twitch/Kick/YouTube 100% LIVE while switching to your BRB scene during signal drops."),
            |ui, _| {
                toggle_switch(ui, &mut d.irl.auto_switch_enabled);
            },
        );
        setting_row(ui, iw, "Live IRL scene", None, |ui, cw| {
            egui::ComboBox::from_id_salt("irl_live_sc")
                .selected_text(scene_name_for(&d.irl.live_scene_id))
                .width(cw.min(260.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(d.irl.live_scene_id.is_empty(), "(Current Scene)").clicked() {
                        d.irl.live_scene_id.clear();
                    }
                    for (id, name) in scenes {
                        if ui.selectable_label(&d.irl.live_scene_id == id, name).clicked() {
                            d.irl.live_scene_id = id.clone();
                        }
                    }
                });
        });
        setting_row(ui, iw, "Low-bitrate BRB scene", None, |ui, cw| {
            egui::ComboBox::from_id_salt("irl_brb_sc")
                .selected_text(scene_name_for(&d.irl.fallback_scene_id))
                .width(cw.min(260.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(d.irl.fallback_scene_id.is_empty(), "(Built-in BRB Banner)").clicked() {
                        d.irl.fallback_scene_id.clear();
                    }
                    for (id, name) in scenes {
                        if ui.selectable_label(&d.irl.fallback_scene_id == id, name).clicked() {
                            d.irl.fallback_scene_id = id.clone();
                        }
                    }
                });
        });
        setting_row(ui, iw, "Offline emergency scene", None, |ui, cw| {
            egui::ComboBox::from_id_salt("irl_off_sc")
                .selected_text(scene_name_for(&d.irl.offline_scene_id))
                .width(cw.min(260.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(d.irl.offline_scene_id.is_empty(), "(Same as Fallback)").clicked() {
                        d.irl.offline_scene_id.clear();
                    }
                    for (id, name) in scenes {
                        if ui.selectable_label(&d.irl.offline_scene_id == id, name).clicked() {
                            d.irl.offline_scene_id = id.clone();
                        }
                    }
                });
        });
        setting_row(ui, iw, "Low-bitrate threshold", None, |ui, _| {
            ui.add(egui::Slider::new(&mut d.irl.low_bitrate_kbps, 150.0..=2000.0).suffix(" kbps"));
        });
        setting_row(ui, iw, "Trigger / Return delay", Some("Prevents flickering in weak cellular reception."), |ui, _| {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut d.irl.low_bitrate_trigger_secs).range(1.0..=15.0).prefix("Drop ").suffix("s"));
                ui.add(egui::DragValue::new(&mut d.irl.offline_trigger_secs).range(10.0..=180.0).prefix("Off ").suffix("s"));
                ui.add(egui::DragValue::new(&mut d.irl.auto_return_secs).range(1.0..=10.0).prefix("Return ").suffix("s"));
            });
        });
        setting_row(ui, iw, "Location privacy fuzz", Some("Strips street numbers/coordinates — shows city/region only."), |ui, _| {
            toggle_switch(ui, &mut d.irl.location_privacy_fuzz);
        });
    });

    v_card(ui, w, "IRL LIVE MAP & HOME PRIVACY ZONE (ANTI-DOX)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Home Safe Zone",
            Some("Whenever GPS is inside this radius, the map automatically freezes & shows 'SAFE ZONE — MAP HIDDEN'."),
            |ui, _| {
                toggle_switch(ui, &mut d.irl.map_home_enabled);
            },
        );
        setting_row(ui, iw, "Home center", Some("WGS84 latitude / longitude of your private home zone."), |ui, _| {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut d.irl.map_home_lat).speed(0.001).prefix("Lat "));
                ui.add(egui::DragValue::new(&mut d.irl.map_home_lon).speed(0.001).prefix("Lon "));
            });
        });
        setting_row(ui, iw, "Safe radius (m)", Some("500 m – 5,000 m (default 1,500 m)."), |ui, _| {
            ui.add(egui::Slider::new(&mut d.irl.map_home_radius_m, 500.0..=5000.0).suffix(" m"));
        });
        setting_row(ui, iw, "Map safety options", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut d.irl.map_coarse_zoom, "Coarse zoom cap (city/neighborhood only)");
                ui.checkbox(&mut d.irl.map_tiles_enabled, "Dark OSM map tiles");
                ui.checkbox(&mut d.irl.map_hidden, "Force Hide Map");
            });
        });
    });

    v_card(ui, w, "LIVE HEART RATE MONITOR (BPM / 'TEP')", |ui, iw| {
        setting_row(ui, iw, "Sensor source", Some("Phone BLE uses free Web Bluetooth (0x180D / 0x2A37) inside Mobile Remote."), |ui, _| {
            ui.vertical(|ui| {
                for src in HeartRateSource::all() {
                    ui.selectable_value(&mut d.heart_rate.source, src, src.label());
                }
            });
        });
        setting_row(ui, iw, "Pulsoid / Webhook", Some("Local webhook: POST http://127.0.0.1:8787/bridge/heartrate {\"bpm\": 92}"), |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.heart_rate.pulsoid_token).password(true).hint_text("Optional Pulsoid / HypeRate token").desired_width(cw));
        });
        setting_row(ui, iw, "High-BPM alert", Some("Fires alert marker (and optional auto-clip) when BPM crosses threshold."), |ui, _| {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut d.heart_rate.high_bpm_alert_threshold).range(0..=210).suffix(" BPM"));
                ui.checkbox(&mut d.heart_rate.high_bpm_auto_clip, "Auto-Clip on spike");
            });
        });
        setting_row(ui, iw, "Simulator / Test", Some("Generates realistic live heartbeats immediately so you can style the widget."), |ui, _| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.heart_rate.simulator_enabled, "Simulate pulse");
                ui.add(egui::Slider::new(&mut d.heart_rate.simulator_bpm, 55..=175).suffix(" BPM"));
            });
        });
    });
}

// ============================================================================
// Tab 10: Workspace & General
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_workspace(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    lang_search: &mut String,
    lang_live_changed: &mut bool,
    open_ext_folder: &mut bool,
    portable_mode: bool,
    update_state: &crate::updater::UpdateState,
    check_updates: &mut bool,
    open_update_modal: &mut bool,
    open_diagnostics: &mut bool,
) {
    v_card(ui, w, "ABOUT, OWNERSHIP & LICENSE", |ui, iw| {
        let p = palette();
        let ver = env!("CARGO_PKG_VERSION");
        let commit = option_env!("STREAMOX_GIT_HASH").unwrap_or("dev");
        setting_row(
            ui,
            iw,
            "Copyright & IP",
            Some("All original source code, vector emblems, UI design & 16x16 pet sprites are protected under GNU AGPL-3.0-only and TRADEMARK.md."),
            |ui, _| {
                ui.vertical(|ui| {
                    ui.label(bold(
                        "© 2026 StreamOx Studio (Nufiiik) · Licensed under AGPL-3.0-only · Trademark & Brand Protected",
                        12.0,
                        p.text_primary,
                    ));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Version v{ver}  ·  Commit {commit}"))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        egui::Frame::new()
                            .fill(AMBER.gamma_multiply(0.14))
                            .stroke(Stroke::new(1.0_f32, AMBER.gamma_multiply(0.45)))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(6, 1))
                            .show(ui, |ui| {
                                ui.label(bold("PUBLIC BETA", 9.5, AMBER));
                            });
                        ui.label(RichText::new("·").color(p.text_dim));
                        ui.hyperlink_to("github.com/Nufiik07/streamox", "https://github.com/Nufiik07/streamox");
                    });
                });
            },
        );
    });

    v_card(ui, w, "LANGUAGE & LOCALIZATION (26 LANGUAGES)", |ui, iw| {
        let cur_lang = d.language;
        setting_row(
            ui,
            iw,
            crate::i18n::t(cur_lang, crate::i18n::TextKey::InterfaceLanguage),
            Some("Auto-detected from Windows on first launch. Updates the entire studio instantaneously without restarting."),
            |ui, fw| {
                ui.vertical(|ui| {
                    let picker_id = ui.make_persistent_id("settings_lang_26_picker");
                    let resp = icons::dropdown_button(ui, &d.language.display_label(), 28.0, false, false);
                    let _ = fw;
                    if resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(picker_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        picker_id,
                        &resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(270.0);
                            ui.add(
                                egui::TextEdit::singleline(lang_search)
                                    .desired_width(256.0)
                                    .hint_text(crate::i18n::t(cur_lang, crate::i18n::TextKey::SearchLanguage)),
                            );
                            ui.add_space(4.0);
                            let q = lang_search.trim().to_lowercase();
                            egui::ScrollArea::vertical()
                                .id_salt("lang_26_scroll")
                                .max_height(240.0)
                                .show(ui, |ui| {
                                    for lang in streamox_core::AppLanguage::all() {
                                        let disp = lang.display_label();
                                        if !q.is_empty()
                                            && !disp.to_lowercase().contains(&q)
                                            && !lang.iso_code().contains(&q)
                                        {
                                            continue;
                                        }
                                        if ui.selectable_label(d.language == lang, &disp).clicked() {
                                            d.language = lang;
                                            *lang_live_changed = true;
                                            lang_search.clear();
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    }
                                });
                        },
                    );
                });
            },
        );
    });

    v_card(ui, w, "PROFILES & SCENE COLLECTIONS", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Active Profile",
            Some("Profiles store platform, encoder, resolution, FPS & bitrate independently from scenes."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    let names: Vec<String> = d.profiles.iter().map(|p| p.name.clone()).collect();
                    for name in names {
                        if tool_button(ui, &name, d.active_profile == name).clicked() {
                            if let Some(prof) = d.profiles.iter().find(|p| p.name == name).cloned() {
                                d.active_profile = prof.name;
                                d.stream_destination = prof.destination;
                                d.resolution = prof.resolution;
                                d.fps = prof.fps;
                                d.bitrate_kbps = prof.bitrate_kbps;
                                d.encoder = prof.encoder;
                                d.audio_bitrate_kbps = prof.audio_bitrate_kbps;
                                d.bandwidth_test = prof.bandwidth_test;
                            }
                        }
                    }
                });
            },
        );
        setting_row(
            ui,
            iw,
            "Studio Mode default",
            Some("Splits stage into Preview (Left) and Program Live (Right) with Transition button."),
            |ui, _| {
                toggle_switch(ui, &mut d.studio_mode_enabled);
            },
        );
        setting_row(
            ui,
            iw,
            "Vertical dB Mixer",
            Some("Broadcast-style vertical stereo dB VU meters instead of compact horizontal bars."),
            |ui, _| {
                toggle_switch(ui, &mut d.mixer_vertical_meters);
            },
        );
        let cur_lang = d.language;
        setting_row(
            ui,
            iw,
            tr(cur_lang, "ach_show_notifications"),
            Some(tr(cur_lang, "ach_show_notifications_hint")),
            |ui, _| {
                toggle_switch(ui, &mut d.show_achievement_notifications);
            },
        );
    });

    v_card(ui, w, "PORTABLE MODE & GITHUB AUTO-UPDATER", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Portable Mode",
            Some("Drop an empty portable.txt file next to streamox.exe to keep all configs, scenes & clips self-contained on USB."),
            |ui, _| {
                status_chip(
                    ui,
                    if portable_mode { EMERALD } else { palette().text_dim },
                    if portable_mode { "PORTABLE ACTIVE (portable.txt)" } else { "Standard Install Mode" },
                    palette().text_primary,
                );
            },
        );
        setting_row(ui, iw, "GitHub release repo", None, |ui, cw| {
            ui.add(egui::TextEdit::singleline(&mut d.github_update_repo).desired_width(cw));
        });
        setting_row(ui, iw, "Updates", None, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut d.check_updates_on_startup, "Check on startup");
                match update_state {
                    crate::updater::UpdateState::Checking => {
                        ui.label(bold("Checking...", 12.0, AMBER));
                    }
                    crate::updater::UpdateState::Downloading { tag, status } => {
                        ui.label(bold(format!("Updating {tag}: {status}"), 11.5, AMBER));
                    }
                    crate::updater::UpdateState::Available(info) => {
                        if cta_button(ui, &format!("Install {}...", info.tag), ACCENT, ACCENT_TEXT, vec2(126.0, 24.0)).clicked() {
                            *open_update_modal = true;
                        }
                    }
                    crate::updater::UpdateState::UpToDate => {
                        if tool_button(ui, "Check for Updates", false).clicked() {
                            *check_updates = true;
                        }
                        ui.label(RichText::new(format!("Up to date (v{})", env!("CARGO_PKG_VERSION"))).size(11.5).color(EMERALD));
                    }
                    crate::updater::UpdateState::Error(e) => {
                        if tool_button(ui, "Check for Updates", false).clicked() {
                            *check_updates = true;
                        }
                        ui.label(RichText::new(e).size(11.0).color(LIVE_RED));
                    }
                    crate::updater::UpdateState::Idle | crate::updater::UpdateState::ReadyToRestart { .. } => {
                        if tool_button(ui, "Check for Updates", false).clicked() {
                            *check_updates = true;
                        }
                    }
                }
            });
        });
        setting_row(
            ui,
            iw,
            "System Self-Test",
            Some("Check FFmpeg, GPU encoders, WASAPI audio, disk space, permissions, and run a 2s recording smoke test."),
            |ui, _| {
                if tool_button(ui, "Run System & Stream Self-Test...", false).clicked() {
                    *open_diagnostics = true;
                }
            },
        );
    });

    v_card(ui, w, "CHROME / EDGE ADDON (MANIFEST V3)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Extension folder",
            Some("Unified 7TV/BTTV/FFZ web chat emotes + right-click Send to Overlay/Soundboard + Blerp & Now Playing bridge."),
            |ui, _| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(r"extensions\streamox-chrome")
                            .monospace()
                            .size(11.5)
                            .color(palette().accent_hover),
                    );
                    ui.add_space(4.0);
                    if cta_button(ui, "Open Extension Folder", ACCENT, ACCENT_TEXT, vec2(156.0, 26.0)).clicked() {
                        *open_ext_folder = true;
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Install in 3 steps: 1) Open chrome://extensions  2) Enable Developer Mode  3) Click Load Unpacked -> select extensions/streamox-chrome")
                            .size(11.0)
                            .color(palette().text_muted),
                    );
                });
            },
        );
    });

    v_card(ui, w, "STARTUP & GENERAL", |ui, iw| {
        setting_row(ui, iw, "Startup mode", None, |ui, _| {
            ui.horizontal(|ui| {
                for m in WorkspaceMode::all() {
                    if tool_button(ui, m.label(), d.startup_mode == m).clicked() {
                        d.startup_mode = m;
                    }
                }
            });
        });
        setting_row(ui, iw, "Pre-Flight Check", Some("Verifies stream key, active scene, mic & test mode before going live."), |ui, _| {
            toggle_switch(ui, &mut d.preflight_check_enabled);
        });
        setting_row(ui, iw, "Live Stage Preview", Some("Turn off for Performance Mode while gaming."), |ui, _| {
            toggle_switch(ui, &mut d.preview_enabled);
        });
        setting_row(ui, iw, "Pop-out Always on Top", None, |ui, _| {
            toggle_switch(ui, &mut d.chat_popout_always_on_top);
        });
        setting_row(ui, iw, "Show chat timestamps", None, |ui, _| {
            toggle_switch(ui, &mut d.chat_show_timestamps);
        });
        setting_row(ui, iw, "Pop-out Compact Mode", None, |ui, _| {
            toggle_switch(ui, &mut d.chat_popout_compact);
        });
    });

    v_card(ui, w, "QR MOBILE REMOTE", |ui, iw| {
        setting_row(ui, iw, "Enable Mobile Remote", None, |ui, _| {
            toggle_switch(ui, &mut d.remote_enabled);
        });
        setting_row(ui, iw, "Server port", None, |ui, _| {
            ui.add(egui::DragValue::new(&mut d.remote_port).range(1024..=65535));
        });
    });

    v_card(ui, w, "ALT+TAB PANIC SHIELD & AUTO-GAME", |ui, iw| {
        setting_row(
            ui,
            iw,
            "Enable Panic Shield",
            Some("Automatically hides your screen when Alt+Tabbing into protected apps."),
            |ui, _| {
                toggle_switch(ui, &mut d.panic_shield_enabled);
            },
        );
        setting_row(ui, iw, "Panic action", None, |ui, _| {
            ui.horizontal(|ui| {
                if tool_button(ui, "Full Privacy Blur", d.panic_shield_action == PanicShieldAction::FullBlur).clicked() {
                    d.panic_shield_action = PanicShieldAction::FullBlur;
                }
                if tool_button(ui, "Switch to BRB Scene", d.panic_shield_action == PanicShieldAction::SwitchToBrb).clicked() {
                    d.panic_shield_action = PanicShieldAction::SwitchToBrb;
                }
            });
        });
        setting_row(ui, iw, "Protected apps", Some("Comma-separated .exe names."), |ui, cw| {
            let mut joined = d.panic_shield_apps.join(", ");
            if ui.add(egui::TextEdit::singleline(&mut joined).desired_width(cw)).changed() {
                d.panic_shield_apps = joined
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
        });
        setting_row(ui, iw, "Auto-Game switch", None, |ui, _| {
            toggle_switch(ui, &mut d.auto_game_switch_enabled);
        });
    });
}

// ============================================================================
// Tab 10: AI & MCP (Native MCP Server + In-App AI Director Ctrl+K + Undo Log)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_ai_mcp(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    show_ai_key: &mut bool,
    mcp_running: bool,
    mcp_port: u16,
    ai_action_log: &std::collections::VecDeque<crate::mcp_dispatch::AiActionEntry>,
    can_undo_ai: bool,
    copy_mcp_cfg: &mut bool,
    undo_ai_change: &mut bool,
    open_ai_director: &mut bool,
) {
    let p = palette();

    v_card(ui, w, "NATIVE MCP SERVER (CLAUDE / CODEX / CURSOR / ANTIGRAVITY)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "MCP status",
            Some("Local JSON-RPC 2.0 MCP endpoint + standalone `streamox-mcp.exe` stdio bridge. Credentials are strictly redacted and `start_stream` is blocked."),
            |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    let (txt, col) = if mcp_running {
                        (format!("Running on http://127.0.0.1:{mcp_port}/mcp"), EMERALD)
                    } else if d.mcp_enabled {
                        ("Will start after Save & Apply".to_string(), AMBER)
                    } else {
                        ("Stopped (disabled)".to_string(), p.text_muted)
                    };
                    ui.label(bold(&txt, 12.0, col));
                });
            },
        );
        setting_row(
            ui,
            iw,
            "Enable MCP server",
            Some("Binds strictly to 127.0.0.1 unless Mobile Remote LAN mode is also enabled."),
            |ui, _| {
                toggle_switch(ui, &mut d.mcp_enabled);
            },
        );
        setting_row(
            ui,
            iw,
            "Require Bearer PIN",
            Some("Optional extra authentication for localhost MCP clients (send `Authorization: Bearer <PIN>`)."),
            |ui, _| {
                toggle_switch(ui, &mut d.mcp_require_pin);
            },
        );
        setting_row(
            ui,
            iw,
            "Stdio binary path",
            Some("Compiled alongside streamox.exe for Claude Desktop, Claude Code, Codex, and Cursor."),
            |ui, _| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(r"C:\Projects\streamox\target\release\streamox-mcp.exe")
                            .monospace()
                            .size(11.0)
                            .color(p.accent_hover),
                    );
                    ui.add_space(6.0);
                    if cta_button(
                        ui,
                        "Copy Claude / Codex MCP Config",
                        p.accent,
                        p.accent_text,
                        vec2(228.0, 28.0),
                    )
                    .clicked()
                    {
                        *copy_mcp_cfg = true;
                    }
                });
            },
        );
    });

    v_card(ui, w, "IN-APP AI DIRECTOR (CTRL+K COMMAND BAR)", |ui, iw| {
        setting_row(
            ui,
            iw,
            "AI Provider",
            Some("Press Ctrl+K anywhere in StreamOx to build scenes, configure WASAPI audio, or style overlays in plain English/SK/CZ."),
            |ui, cw| {
                egui::ComboBox::from_id_salt("set_ai_provider")
                    .selected_text(d.ai_provider.label())
                    .width(cw.min(280.0))
                    .show_ui(ui, |ui| {
                        for prov in AiProvider::all() {
                            if ui
                                .selectable_value(&mut d.ai_provider, prov, prov.label())
                                .changed()
                            {
                                d.ai_model = prov.default_model().to_string();
                                d.ai_base_url = prov.default_base_url().to_string();
                            }
                        }
                    });
            },
        );
        setting_row(ui, iw, "Model", None, |ui, cw| {
            ui.add(
                egui::TextEdit::singleline(&mut d.ai_model)
                    .hint_text(d.ai_provider.default_model())
                    .desired_width(cw),
            );
        });
        setting_row(
            ui,
            iw,
            "Base URL",
            Some("For Local Ollama default is http://127.0.0.1:11434 (free & 100% local)."),
            |ui, cw| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.ai_base_url)
                        .hint_text(d.ai_provider.default_base_url())
                        .desired_width(cw),
                );
            },
        );
        if d.ai_provider != AiProvider::Ollama {
            setting_row(
                ui,
                iw,
                "API Key",
                Some("Stored locally in config.toml only — NEVER sent over MCP."),
                |ui, cw| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut d.ai_api_key)
                                .password(!*show_ai_key)
                                .hint_text("sk-...")
                                .desired_width((cw - 62.0).max(120.0)),
                        );
                        if tool_button(
                            ui,
                            if *show_ai_key { "Hide" } else { "Show" },
                            *show_ai_key,
                        )
                        .clicked()
                        {
                            *show_ai_key = !*show_ai_key;
                        }
                    });
                },
            );
        }
        setting_row(ui, iw, "Quick launch", None, |ui, _| {
            if tool_button(ui, "Open AI Director (Ctrl+K)", false).clicked() {
                *open_ai_director = true;
            }
        });
    });

    v_card(ui, w, "AI ACTION LOG (LAST 10 CALLS) & UNDO", |ui, _iw| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Every MCP / AI Director mutation snapshots scenes + config automatically.")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        can_undo_ai,
                        egui::Button::new(
                            RichText::new("Undo Last AI Change")
                                .font(bold_font(11.5))
                                .color(if can_undo_ai { p.text_primary } else { p.text_dim }),
                        )
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(p.ctrl_radius),
                    )
                    .clicked()
                {
                    *undo_ai_change = true;
                }
            });
        });
        ui.add_space(6.0);
        if ai_action_log.is_empty() {
            ui.label(
                RichText::new("No AI or MCP tool calls recorded yet in this session.")
                    .size(11.5)
                    .color(p.text_dim),
            );
        } else {
            for entry in ai_action_log {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&entry.timestamp)
                            .monospace()
                            .size(10.5)
                            .color(p.text_dim),
                    );
                    ui.label(
                        RichText::new(format!("[{}]", entry.source))
                            .monospace()
                            .size(10.5)
                            .color(p.accent_hover),
                    );
                    ui.label(
                        RichText::new(&entry.tool_name)
                            .monospace()
                            .size(11.0)
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(&entry.summary)
                            .size(11.0)
                            .color(if entry.ok { EMERALD } else { LIVE_RED }),
                    );
                });
            }
        }
    });
}

// ============================================================================
// Tab: Integrations (Discord Rich Presence + Opt-In Donations & Tips)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn tab_integrations(
    ui: &mut egui::Ui,
    w: f32,
    d: &mut streamox_core::AppConfig,
    show_se_jwt: &mut bool,
    show_sl_token: &mut bool,
    se_connected: bool,
    sl_connected: bool,
    webhook_listening: bool,
    discord_connected: bool,
    test_donate: &mut bool,
    test_discord: &mut bool,
    test_streamer_mode: &mut bool,
) {
    let lang = d.language;
    let p = palette();

    // ---- 1. Native Discord Rich Presence + Streamer Mode Helper ----
    v_card(ui, w, tr(lang, "discord_rpc_title"), |ui, iw| {
        setting_row(
            ui,
            iw,
            tr(lang, "discord_enable"),
            Some("Pure-Rust Windows Named Pipe IPC (0 background threads & 0 KB RAM when disabled)."),
            |ui, _| {
                ui.horizontal(|ui| {
                    toggle_switch(ui, &mut d.discord_rpc.enabled);
                    ui.add_space(8.0);
                    let (col, lbl) = if discord_connected {
                        (EMERALD, tr(lang, "discord_connected"))
                    } else {
                        (p.text_dim, tr(lang, "discord_not_detected"))
                    };
                    status_chip(ui, col, lbl, p.text_primary);
                    if tool_button(ui, tr(lang, "discord_test_btn"), false).clicked() {
                        *test_discord = true;
                    }
                });
            },
        );
        setting_row(
            ui,
            iw,
            tr(lang, "discord_client_id"),
            Some("Pre-filled with StreamOx App ID; override with your own Discord Application ID if desired."),
            |ui, cw| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.discord_rpc.client_id)
                            .desired_width((cw - 64.0).max(140.0)),
                    );
                    if ghost_button(ui, "Reset", false).clicked() {
                        d.discord_rpc.client_id =
                            streamox_core::DEFAULT_STREAMOX_DISCORD_APP_ID.to_string();
                    }
                });
            },
        );
        let auto_url = {
            let tw = d.twitch_channel.trim().trim_start_matches('#');
            let kk = d.kick_channel.trim().trim_start_matches('@');
            if !tw.is_empty() {
                format!("Auto: https://twitch.tv/{}", tw.to_lowercase())
            } else if !kk.is_empty() {
                format!("Auto: https://kick.com/{}", kk.to_lowercase())
            } else {
                "Auto-detected from Twitch / Kick / YouTube".to_string()
            }
        };
        setting_row(
            ui,
            iw,
            tr(lang, "discord_stream_url"),
            Some("Twitch/YouTube URLs show Discord purple Streaming status; Kick shows Watching + Watch Live button."),
            |ui, cw| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.discord_rpc.stream_url_override)
                        .hint_text(auto_url)
                        .desired_width(cw),
                );
            },
        );
        setting_row(
            ui,
            iw,
            tr(lang, "discord_custom_status"),
            Some("Optional game name or custom headline (blank = active stream title or scene)."),
            |ui, cw| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.discord_rpc.custom_status_text)
                        .hint_text("e.g. Counter-Strike 2 · Ranked")
                        .desired_width(cw),
                );
            },
        );
        setting_row(ui, iw, tr(lang, "discord_display_opts"), None, |ui, _| {
            ui.vertical(|ui| {
                ui.checkbox(&mut d.discord_rpc.show_live_thumbnail, tr(lang, "discord_show_thumb"));
                ui.checkbox(&mut d.discord_rpc.show_elapsed_time, tr(lang, "discord_show_elapsed"));
                ui.checkbox(&mut d.discord_rpc.show_watch_live_button, tr(lang, "discord_show_watch_btn"));
                ui.checkbox(&mut d.discord_rpc.show_streamox_github_button, tr(lang, "discord_show_github_btn"));
                ui.checkbox(&mut d.discord_rpc.show_when_off_air, tr(lang, "discord_show_off_air"));
            });
        });
        setting_row(
            ui,
            iw,
            tr(lang, "discord_streamer_mode"),
            Some("Match this combo in Discord -> Settings -> Keybinds -> Toggle Streamer Mode. Verifies Discord.exe is running before firing on Go Live / Stop."),
            |ui, cw| {
                ui.vertical(|ui| {
                    ui.checkbox(
                        &mut d.discord_rpc.auto_streamer_mode_hotkey,
                        "Toggle Discord Streamer Mode automatically on Go Live / Stop",
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut d.discord_rpc.streamer_mode_hotkey)
                                .hint_text("Ctrl+Alt+Shift+F12")
                                .desired_width((cw - 104.0).max(140.0)),
                        );
                        if tool_button(ui, "Test Toggle", false).clicked() {
                            *test_streamer_mode = true;
                        }
                    });
                });
            },
        );
    });

    ui.add_space(12.0);

    // ---- 2. Opt-In Donation & Tip Integrations (Strictly 0 KB RAM when disabled) ----
    v_card(ui, w, tr(lang, "donations_optin_title"), |ui, iw| {
        ui.label(
            RichText::new(tr(lang, "donations_optin_hint"))
                .size(11.0)
                .color(p.text_muted),
        );
        ui.add_space(6.0);

        // StreamElements
        setting_row(
            ui,
            iw,
            "StreamElements",
            Some("Paste your StreamElements JWT Token (Account -> Channels -> Show Secrets)."),
            |ui, cw| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        toggle_switch(ui, &mut d.donation_integrations.streamelements_enabled);
                        if d.donation_integrations.streamelements_enabled {
                            status_chip(
                                ui,
                                if se_connected { EMERALD } else { AMBER },
                                if se_connected { "Connected" } else { "Connecting..." },
                                p.text_primary,
                            );
                        }
                    });
                    if d.donation_integrations.streamelements_enabled {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut d.donation_integrations.streamelements_jwt)
                                    .password(!*show_se_jwt)
                                    .hint_text("StreamElements JWT Token...")
                                    .desired_width((cw - 60.0).max(120.0)),
                            );
                            if ghost_button(ui, if *show_se_jwt { "Hide" } else { "Show" }, false).clicked() {
                                *show_se_jwt = !*show_se_jwt;
                            }
                        });
                    }
                });
            },
        );

        // Streamlabs
        setting_row(
            ui,
            iw,
            "Streamlabs",
            Some("Paste your Streamlabs Socket API Token (API Settings -> API Tokens)."),
            |ui, cw| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        toggle_switch(ui, &mut d.donation_integrations.streamlabs_enabled);
                        if d.donation_integrations.streamlabs_enabled {
                            status_chip(
                                ui,
                                if sl_connected { EMERALD } else { AMBER },
                                if sl_connected { "Connected" } else { "Connecting..." },
                                p.text_primary,
                            );
                        }
                    });
                    if d.donation_integrations.streamlabs_enabled {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut d.donation_integrations.streamlabs_socket_token)
                                    .password(!*show_sl_token)
                                    .hint_text("Streamlabs Socket API Token...")
                                    .desired_width((cw - 60.0).max(120.0)),
                            );
                            if ghost_button(ui, if *show_sl_token { "Hide" } else { "Show" }, false).clicked() {
                                *show_sl_token = !*show_sl_token;
                            }
                        });
                    }
                });
            },
        );

        // Ko-fi / Tipply / Custom Webhook
        setting_row(
            ui,
            iw,
            "Ko-fi / Tipply / Webhook",
            Some("POST JSON { donor, amount, currency, message } to http://127.0.0.1:<port>/webhook/tip"),
            |ui, _| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        toggle_switch(ui, &mut d.donation_integrations.custom_webhook_enabled);
                        if d.donation_integrations.custom_webhook_enabled {
                            ui.label(RichText::new("Port").size(11.5).color(p.text_muted));
                            ui.add(
                                egui::DragValue::new(&mut d.donation_integrations.custom_webhook_port)
                                    .range(1024..=65535),
                            );
                            status_chip(
                                ui,
                                if webhook_listening { EMERALD } else { AMBER },
                                if webhook_listening { "Listening" } else { "Save to Start" },
                                p.text_primary,
                            );
                        }
                    });
                });
            },
        );

        setting_row(ui, iw, "Test Alert & Chat", None, |ui, _| {
            if tool_button(ui, tr(lang, "test_donate"), false).clicked() {
                *test_donate = true;
            }
        });
    });
}
