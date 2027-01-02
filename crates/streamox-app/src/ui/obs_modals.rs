//! Authentic OBS Studio 32 (Yami Dark) Modal Dialogs & Classic Dock Visibility State:
//! 1. `Vlastnosti pre '<Source>'` (Source Properties Modal with live preview, 2-col form, Defaults / OK / Cancel)
//! 2. `Virtuálna kamera` (Virtual Camera Config Modal with Output Type & Output Selection dropdowns)

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Margin, Order, Rect, RichText,
    Sense, Stroke, StrokeKind,
};
use streamox_core::{AlertKind, GameCaptureMode, WindowMatchPriority};
use streamox_overlay::{
    parse_hex_color, render_clean_surface_with_state, AlertEntranceAnim, AlertVisualStyle,
    CountdownMode, OverlayScene, OverlayWidget, WidgetKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VirtualCamOutputType {
    #[default]
    ProgramOutput,
    Preview,
    Scene,
    Source,
}

impl VirtualCamOutputType {
    pub fn all() -> [Self; 4] {
        [Self::ProgramOutput, Self::Preview, Self::Scene, Self::Source]
    }

    pub fn localized_label(self, lang: streamox_core::AppLanguage) -> &'static str {
        match self {
            Self::ProgramOutput => tr(lang, "program_output_default"),
            Self::Preview => tr(lang, "preview"),
            Self::Scene => tr(lang, "scene_single"),
            Self::Source => tr(lang, "source_single"),
        }
    }
}

/// Dock visibility toggles and modal states for OBS 32 Classic (Yami) Mode.
#[derive(Debug, Clone)]
pub struct ObsClassicState {
    pub show_scenes: bool,
    pub show_sources: bool,
    pub show_mixer: bool,
    pub show_transitions: bool,
    pub show_controls: bool,
    // Source Properties Modal
    pub properties_widget_id: Option<String>,
    pub properties_backup: Option<OverlayWidget>,
    // Virtual Camera Modal
    pub vcam_modal_open: bool,
    pub vcam_output_type: VirtualCamOutputType,
    pub vcam_output_selection: String,
    pub vcam_draft_type: VirtualCamOutputType,
    pub vcam_draft_selection: String,
}

impl Default for ObsClassicState {
    fn default() -> Self {
        Self {
            show_scenes: true,
            show_sources: true,
            show_mixer: true,
            show_transitions: true,
            show_controls: true,
            properties_widget_id: None,
            properties_backup: None,
            vcam_modal_open: false,
            vcam_output_type: VirtualCamOutputType::ProgramOutput,
            vcam_output_selection: String::new(),
            vcam_draft_type: VirtualCamOutputType::ProgramOutput,
            vcam_draft_selection: String::new(),
        }
    }
}

impl ObsClassicState {
    pub fn open_properties(&mut self, widget: &OverlayWidget) {
        self.properties_widget_id = Some(widget.id.clone());
        self.properties_backup = Some(widget.clone());
    }

    pub fn open_vcam_modal(&mut self) {
        self.vcam_draft_type = self.vcam_output_type;
        self.vcam_draft_selection = self.vcam_output_selection.clone();
        self.vcam_modal_open = true;
    }
}

fn obs_btn(ui: &mut egui::Ui, label: &str, primary: bool, min_w: f32) -> egui::Response {
    let p = palette();
    let (fill, border, fg) = if primary {
        (p.accent, p.accent_hover, p.accent_text)
    } else {
        (p.bg_surface, p.border_hover, p.text_primary)
    };
    ui.add(
        egui::Button::new(bold(label, 12.0, fg))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(min_w, 26.0)),
    )
}

fn prop_row(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui, f32)) {
    let p = palette();
    let label_w = 136.0;
    let ctrl_w = (ui.available_width() - label_w - 12.0).max(160.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.allocate_ui_with_layout(vec2(label_w, 24.0), Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(label).size(12.0).color(p.text_muted));
        });
        ui.allocate_ui_with_layout(vec2(ctrl_w, 24.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_max_width(ctrl_w);
            control(ui, ctrl_w);
        });
    });
    ui.add_space(6.0);
}

/// Renders OBS 32 `Vlastnosti pre '<Source>'` modal (top live preview + 2-column aligned form + Defaults / OK / Cancel).
pub fn show_properties_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    let Some(wid) = app.obs_classic.properties_widget_id.clone() else {
        return;
    };
    let Some(cur_widget) = app
        .scenes
        .active_scene()
        .and_then(|s| s.find_widget(&wid))
        .cloned()
    else {
        app.obs_classic.properties_widget_id = None;
        return;
    };

    let p = palette();
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 60.0).clamp(520.0, 660.0);
    let modal_h = (screen.height() - 60.0).clamp(440.0, 580.0);

    let mut do_ok = false;
    let mut do_cancel = false;
    let mut do_defaults = false;
    let mut do_refresh_cams = false;
    let phone_connected = app.phone_cam.is_connected();
    let mut do_refresh_windows = false;
    let mut pick_file_path: Option<String> = None;
    let mut fire_test_alert_kind: Option<AlertKind> = None;

    egui::Area::new(egui::Id::new("obs_props_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(150));
            if resp.clicked() {
                do_cancel = true;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        do_cancel = true;
    }

    let stage_state = app.stage_visual_state();
    let single_preview_scene = {
        let mut s = OverlayScene::empty("prop_preview", "Preview");
        let mut w_clone = cur_widget.clone();
        w_clone.visible = true;
        s.widgets.push(w_clone);
        s
    };
    let visible_wins = app.visible_windows.clone();
    let video_devs = app.video_devices.lock().unwrap().clone();
    let audio_devs = app.audio_devices.lock().unwrap().clone();
    let scenes_meta: Vec<(String, String)> = app
        .scenes
        .scenes
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();

    let win_frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border_hover))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::ZERO);

    egui::Window::new("obs_source_properties_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(modal_w, modal_h))
        .frame(win_frame)
        .show(ctx, |ui| {
            // Header bar
            egui::TopBottomPanel::top("obs_props_hdr")
                .exact_height(36.0)
                .frame(egui::Frame::new().fill(bar_bg(&p)).inner_margin(Margin::symmetric(14, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let title = format!("{} '{}'", tr(lang, "properties_for"), cur_widget.name);
                        ui.label(bold(title, 13.0, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 22.0, p.text_muted, p.text_primary, tr(lang, "close")).clicked() {
                                do_cancel = true;
                            }
                        });
                    });
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 14.0)..=(r.right() + 14.0), r.bottom() - 0.5, Stroke::new(1.0_f32, p.border));
                });

            // Footer bar: Defaults (left) + OK / Cancel (right)
            egui::TopBottomPanel::bottom("obs_props_ftr")
                .exact_height(44.0)
                .frame(egui::Frame::new().fill(bar_bg(&p)).inner_margin(Margin::symmetric(14, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 14.0)..=(r.right() + 14.0), r.top() + 0.5, Stroke::new(1.0_f32, p.border));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if obs_btn(ui, tr(lang, "defaults"), false, 118.0).clicked() {
                            do_defaults = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if obs_btn(ui, tr(lang, "settings_cancel"), false, 80.0).clicked() {
                                do_cancel = true;
                            }
                            if obs_btn(ui, tr(lang, "ok"), true, 80.0).clicked() {
                                do_ok = true;
                            }
                        });
                    });
                });

            // Body: Live Preview Frame (top) + Clean 2-column form (bottom)
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::same(14)))
                .show_inside(ui, |ui| {
                    // 1. Live Preview Frame (16:9 inset)
                    let prev_h = 176.0;
                    let (pr, _) = ui.allocate_exact_size(vec2(ui.available_width(), prev_h), Sense::hover());
                    ui.painter().rect_filled(pr, CornerRadius::same(2), p.bg_base);
                    let fit_w = pr.width().min(pr.height() * 16.0 / 9.0);
                    let fit_r = Rect::from_center_size(pr.center(), vec2(fit_w, fit_w * 9.0 / 16.0));
                    if let Some(tex) = stage_state.preview_texture {
                        if matches!(
                            cur_widget.kind,
                            WidgetKind::DisplayCapture { .. }
                                | WidgetKind::WindowCapture { .. }
                                | WidgetKind::GameCapture { .. }
                        ) {
                            ui.painter().image(tex, fit_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                    } else if let Some(tex) = stage_state.webcam_texture {
                        if matches!(cur_widget.kind, WidgetKind::WebcamWidget { .. }) {
                            ui.painter().image(tex, fit_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                    } else if let Some(tex) = stage_state.phone_cam_texture {
                        if matches!(cur_widget.kind, WidgetKind::PhoneCameraWidget { .. }) {
                            ui.painter().image(tex, fit_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                    }
                    render_clean_surface_with_state(
                        ui.ctx(),
                        ui.painter(),
                        fit_r,
                        &single_preview_scene,
                        None,
                        &app.overlay_chat,
                        &stage_state,
                        &mut app.media_cache,
                    );
                    ui.painter().rect_stroke(pr, CornerRadius::same(2), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);

                    ui.add_space(12.0);

                    // 2. Scrollable 2-Column Aligned Form
                    egui::ScrollArea::vertical()
                        .id_salt("obs_props_form_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&wid)) {
                                prop_row(ui, tr(lang, "source_name"), |ui, cw| {
                                    ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(cw));
                                });
                                prop_row(ui, tr(lang, "width"), |ui, _| {
                                    ui.add(egui::DragValue::new(&mut w.width).range(40.0..=1920.0).suffix(" px"));
                                });
                                prop_row(ui, tr(lang, "height"), |ui, _| {
                                    ui.add(egui::DragValue::new(&mut w.height).range(24.0..=1080.0).suffix(" px"));
                                });

                                match &mut w.kind {
                                    WidgetKind::DisplayCapture { monitor_index, capture_cursor } => {
                                        let mons = &app.monitors;
                                        let cur_lbl = mons
                                            .iter()
                                            .find(|m| m.index == *monitor_index)
                                            .map(|m| m.display_label())
                                            .unwrap_or_else(|| format!("Monitor {}", *monitor_index + 1));
                                        prop_row(ui, "Monitor", |ui, cw| {
                                            ui.horizontal(|ui| {
                                                egui::ComboBox::from_id_salt("obs_prop_mon")
                                                    .selected_text(cur_lbl)
                                                    .width((cw - 32.0).clamp(160.0, 290.0))
                                                    .show_ui(ui, |ui| {
                                                        for m in mons {
                                                            ui.selectable_value(
                                                                monitor_index,
                                                                m.index,
                                                                m.display_label(),
                                                            );
                                                        }
                                                    });
                                                if icons::icon_button(ui, Icon::Refresh, 24.0, false, "Refresh monitors").clicked() {
                                                    do_refresh_windows = true;
                                                }
                                            });
                                        });
                                        prop_row(ui, "Cursor", |ui, _| {
                                            ui.checkbox(capture_cursor, "Capture Cursor");
                                        });
                                    }
                                    WidgetKind::WindowCapture {
                                        title,
                                        window_class,
                                        exe_name,
                                        match_priority,
                                        capture_cursor,
                                    } => {
                                        prop_row(ui, tr(lang, "prop_window"), |ui, cw| {
                                            let cur = if !exe_name.is_empty() && !title.is_empty() {
                                                format!("[{exe_name}]: {title}")
                                            } else if !exe_name.is_empty() {
                                                format!("[{exe_name}]")
                                            } else {
                                                "Select window...".into()
                                            };
                                            egui::ComboBox::from_id_salt("obs_prop_win")
                                                .selected_text(cur)
                                                .width((cw - 34.0).max(120.0))
                                                .show_ui(ui, |ui| {
                                                    for win in &visible_wins {
                                                        let lbl = win.display_label();
                                                        let sel = *exe_name == win.exe_name && *title == win.title;
                                                        if ui.selectable_label(sel, lbl).clicked() {
                                                            *title = win.title.clone();
                                                            *exe_name = win.exe_name.clone();
                                                            *window_class = win.window_class.clone();
                                                        }
                                                    }
                                                });
                                            if obs_btn(ui, "↻", false, 28.0).on_hover_text("Refresh running windows").clicked() {
                                                do_refresh_windows = true;
                                            }
                                        });
                                        prop_row(ui, tr(lang, "prop_window_match_priority"), |ui, cw| {
                                            egui::ComboBox::from_id_salt("obs_prop_win_prio")
                                                .selected_text(tr(lang, match_priority.i18n_key()))
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for mp in WindowMatchPriority::all() {
                                                        ui.selectable_value(match_priority, mp, tr(lang, mp.i18n_key()));
                                                    }
                                                });
                                        });
                                        prop_row(ui, "Cursor", |ui, _| {
                                            ui.checkbox(capture_cursor, tr(lang, "capture_cursor"));
                                        });
                                    }
                                    WidgetKind::GameCapture {
                                        mode,
                                        window_title,
                                        window_class,
                                        exe_name,
                                        match_priority,
                                        auto_detect_foreground,
                                        capture_cursor,
                                        capture_audio,
                                        limit_framerate,
                                        allow_transparency,
                                        anti_cheat_hook,
                                    } => {
                                        prop_row(ui, tr(lang, "prop_mode"), |ui, cw| {
                                            egui::ComboBox::from_id_salt("obs_prop_game_mode")
                                                .selected_text(tr(lang, mode.i18n_key()))
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for gm in GameCaptureMode::all() {
                                                        if ui.selectable_value(mode, gm, tr(lang, gm.i18n_key())).clicked() {
                                                            *auto_detect_foreground = gm == GameCaptureMode::AnyFullscreen;
                                                        }
                                                    }
                                                });
                                        });
                                        if *mode == GameCaptureMode::SpecificWindow {
                                            prop_row(ui, tr(lang, "prop_window"), |ui, cw| {
                                                let cur = if !exe_name.is_empty() && !window_title.is_empty() {
                                                    format!("[{exe_name}]: {window_title}")
                                                } else if !exe_name.is_empty() {
                                                    format!("[{exe_name}]")
                                                } else {
                                                    "Select window...".into()
                                                };
                                                egui::ComboBox::from_id_salt("obs_prop_game_win")
                                                    .selected_text(cur)
                                                    .width((cw - 34.0).max(120.0))
                                                    .show_ui(ui, |ui| {
                                                        for win in &visible_wins {
                                                            let lbl = win.display_label();
                                                            let sel = *exe_name == win.exe_name && *window_title == win.title;
                                                            if ui.selectable_label(sel, lbl).clicked() {
                                                                *window_title = win.title.clone();
                                                                *exe_name = win.exe_name.clone();
                                                                *window_class = win.window_class.clone();
                                                            }
                                                        }
                                                    });
                                                if obs_btn(ui, "↻", false, 28.0).on_hover_text("Refresh running windows").clicked() {
                                                    do_refresh_windows = true;
                                                }
                                            });
                                            prop_row(ui, tr(lang, "prop_window_match_priority"), |ui, cw| {
                                                egui::ComboBox::from_id_salt("obs_prop_game_prio")
                                                    .selected_text(tr(lang, match_priority.i18n_key()))
                                                    .width(cw)
                                                    .show_ui(ui, |ui| {
                                                        for mp in WindowMatchPriority::all() {
                                                            ui.selectable_value(match_priority, mp, tr(lang, mp.i18n_key()));
                                                        }
                                                    });
                                            });
                                        }
                                        prop_row(ui, "", |ui, _| {
                                            ui.checkbox(capture_audio, tr(lang, "capture_audio_beta"));
                                        });
                                        prop_row(ui, "", |ui, _| {
                                            ui.checkbox(capture_cursor, tr(lang, "capture_cursor"));
                                        });
                                        prop_row(ui, "", |ui, _| {
                                            ui.checkbox(limit_framerate, tr(lang, "limit_capture_fps"));
                                        });
                                        prop_row(ui, "", |ui, _| {
                                            ui.checkbox(allow_transparency, tr(lang, "allow_transparency"));
                                        });
                                        prop_row(ui, "", |ui, _| {
                                            ui.checkbox(anti_cheat_hook, tr(lang, "anti_cheat_hook"));
                                        });
                                    }
                                    WidgetKind::AppAudioSource {
                                        app_name,
                                        window_title,
                                        window_class,
                                        exe_name,
                                        match_priority,
                                        gain_pct,
                                        muted,
                                        vod_track,
                                    } => {
                                        prop_row(ui, tr(lang, "prop_window"), |ui, cw| {
                                            let cur = if !exe_name.is_empty() && !window_title.is_empty() {
                                                format!("[{exe_name}]: {window_title}")
                                            } else if !exe_name.is_empty() {
                                                format!("[{exe_name}]")
                                            } else {
                                                "Select window...".into()
                                            };
                                            egui::ComboBox::from_id_salt("obs_prop_app_audio_win")
                                                .selected_text(cur)
                                                .width((cw - 34.0).max(120.0))
                                                .show_ui(ui, |ui| {
                                                    for win in &visible_wins {
                                                        let lbl = win.display_label();
                                                        let sel = *exe_name == win.exe_name && *window_title == win.title;
                                                        if ui.selectable_label(sel, lbl).clicked() {
                                                            *window_title = win.title.clone();
                                                            *exe_name = win.exe_name.clone();
                                                            *window_class = win.window_class.clone();
                                                            *app_name = win.exe_name.trim_end_matches(".exe").to_string();
                                                        }
                                                    }
                                                });
                                            if obs_btn(ui, "↻", false, 28.0).on_hover_text("Refresh running windows").clicked() {
                                                do_refresh_windows = true;
                                            }
                                        });
                                        prop_row(ui, tr(lang, "prop_window_match_priority"), |ui, cw| {
                                            egui::ComboBox::from_id_salt("obs_prop_app_audio_prio")
                                                .selected_text(tr(lang, match_priority.i18n_key()))
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for mp in WindowMatchPriority::all() {
                                                        ui.selectable_value(match_priority, mp, tr(lang, mp.i18n_key()));
                                                    }
                                                });
                                        });
                                        prop_row(ui, "Gain", |ui, _| {
                                            slim_fader(ui, gain_pct, 0.0, 150.0, 160.0);
                                            ui.checkbox(muted, "Mute");
                                            ui.checkbox(vod_track, "VOD Track");
                                        });
                                    }
                                    WidgetKind::BrowserSourceWidget { url, css_note, width_px, height_px, muted } => {
                                        prop_row(ui, "URL", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(url).desired_width(cw));
                                        });
                                        prop_row(ui, tr(lang, "width"), |ui, _| {
                                            ui.add(egui::DragValue::new(width_px).range(100..=3840).suffix(" px"));
                                        });
                                        prop_row(ui, tr(lang, "height"), |ui, _| {
                                            ui.add(egui::DragValue::new(height_px).range(100..=2160).suffix(" px"));
                                        });
                                        prop_row(ui, tr(lang, "custom_css"), |ui, cw| {
                                            ui.add(egui::TextEdit::multiline(css_note).desired_rows(3).desired_width(cw));
                                        });
                                        prop_row(ui, "Audio", |ui, _| {
                                            ui.checkbox(muted, "Mute");
                                        });
                                    }
                                    WidgetKind::ImageWidget { path, lock_aspect, .. } => {
                                        prop_row(ui, tr(lang, "local_file"), |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(path).desired_width((cw - 82.0).max(120.0)));
                                            if obs_btn(ui, "...", false, 36.0).clicked() {
                                                if let Some(f) = rfd::FileDialog::new()
                                                    .add_filter("Image", &["png", "jpg", "jpeg", "gif", "webp"])
                                                    .pick_file()
                                                {
                                                    pick_file_path = Some(f.to_string_lossy().to_string());
                                                }
                                            }
                                        });
                                        prop_row(ui, "Aspect", |ui, _| {
                                            ui.checkbox(lock_aspect, "Lock Aspect Ratio");
                                        });
                                    }
                                    WidgetKind::VideoWidget { path, loop_video, speed, volume, vod_exclude, .. } => {
                                        prop_row(ui, tr(lang, "local_file"), |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(path).desired_width((cw - 82.0).max(120.0)));
                                            if obs_btn(ui, "...", false, 36.0).clicked() {
                                                if let Some(f) = rfd::FileDialog::new()
                                                    .add_filter("Media", &["mp4", "webm", "mov", "mkv", "gif"])
                                                    .pick_file()
                                                {
                                                    pick_file_path = Some(f.to_string_lossy().to_string());
                                                }
                                            }
                                        });
                                        prop_row(ui, "Playback", |ui, _| {
                                            ui.checkbox(loop_video, "Loop");
                                            ui.checkbox(vod_exclude, "VOD Safe");
                                            ui.add(egui::DragValue::new(speed).range(0.25..=2.0).speed(0.05).suffix("x"));
                                        });
                                        prop_row(ui, "Volume", |ui, _| {
                                            slim_fader(ui, volume, 0.0, 1.0, 160.0);
                                        });
                                    }
                                    WidgetKind::TextLabel { text, font_size, color, pill_backdrop, .. } => {
                                        prop_row(ui, tr(lang, "src_text"), |ui, cw| {
                                            ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(cw));
                                        });
                                        prop_row(ui, "Font / Color", |ui, _| {
                                            ui.add(egui::DragValue::new(font_size).range(10.0..=96.0).suffix(" px"));
                                            ui.add(egui::TextEdit::singleline(color).desired_width(84.0));
                                            ui.checkbox(pill_backdrop, "Backdrop");
                                        });
                                    }
                                    WidgetKind::ShapeWidget { fill_color, gradient_end_color, use_gradient, corner_radius, .. } => {
                                        prop_row(ui, tr(lang, "src_color"), |ui, _| {
                                            ui.add(egui::TextEdit::singleline(fill_color).desired_width(92.0));
                                            ui.checkbox(use_gradient, "Gradient");
                                            if *use_gradient {
                                                ui.add(egui::TextEdit::singleline(gradient_end_color).desired_width(92.0));
                                            }
                                        });
                                        prop_row(ui, "Radius", |ui, _| {
                                            ui.add(egui::DragValue::new(corner_radius).range(0.0..=64.0).suffix(" px"));
                                        });
                                    }
                                    WidgetKind::WebcamWidget {
                                        device_name,
                                        resolution_preset,
                                        shape,
                                        corner_radius,
                                        flip_h,
                                        flip_v,
                                        chroma_key_enabled,
                                        deactivate_when_hidden,
                                        ..
                                    } => {
                                        prop_row(ui, "Device", |ui, cw| {
                                            egui::ComboBox::from_id_salt("obs_prop_cam")
                                                .selected_text(if device_name.is_empty() { "Default Camera".into() } else { device_name.clone() })
                                                .width((cw - 32.0).max(120.0))
                                                .show_ui(ui, |ui| {
                                                    for d in &video_devs {
                                                        ui.selectable_value(device_name, d.clone(), d);
                                                    }
                                                });
                                            if icons::icon_button(ui, Icon::Refresh, 24.0, false, "Refresh webcams").clicked() {
                                                do_refresh_cams = true;
                                            }
                                        });
                                        prop_row(ui, tr(lang, "webcam_res_fps"), |ui, cw| {
                                            let cur_preset = streamox_engine::WebcamResolutionPreset::from_code(resolution_preset);
                                            egui::ComboBox::from_id_salt("obs_prop_cam_res")
                                                .selected_text(cur_preset.label())
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for pr in streamox_engine::WebcamResolutionPreset::ALL {
                                                        if ui.selectable_label(cur_preset == pr, pr.label()).clicked() {
                                                            *resolution_preset = pr.as_code().to_string();
                                                        }
                                                    }
                                                });
                                        });
                                        prop_row(ui, "Orientation", |ui, _| {
                                            ui.checkbox(flip_h, tr(lang, "webcam_flip_h"));
                                            ui.checkbox(flip_v, tr(lang, "webcam_flip_v"));
                                            ui.checkbox(chroma_key_enabled, "Chroma Key");
                                        });
                                        prop_row(ui, "Frame / Crop", |ui, _| {
                                            for sh in streamox_overlay::WebcamShape::all() {
                                                if tool_button(ui, sh.label(), *shape == sh).clicked() {
                                                    *shape = sh;
                                                }
                                            }
                                        });
                                        prop_row(ui, tr(lang, "webcam_corner_radius"), |ui, _| {
                                            ui.add(egui::Slider::new(corner_radius, 0.0..=64.0).suffix(" px"));
                                        });
                                        prop_row(ui, "Power", |ui, _| {
                                            ui.checkbox(deactivate_when_hidden, tr(lang, "webcam_deactivate_hidden"));
                                        });
                                    }
                                    WidgetKind::PhoneCameraWidget {
                                        port,
                                        rotation_deg,
                                        flip_h,
                                        corner_radius,
                                        deactivate_when_hidden,
                                    } => {
                                        let lan_ip = streamox_engine::detect_lan_ip();
                                        let payload = streamox_engine::format_phone_cam_qr_payload(&lan_ip, *port);
                                        let connected = phone_connected;
                                        prop_row(ui, "Status", |ui, _| {
                                            let (col, txt) = if connected {
                                                (EMERALD, "Connected — Live Phone Feed")
                                            } else {
                                                (AMBER, "Waiting for StreamOx Mobile...")
                                            };
                                            status_chip(ui, col, txt, p.text_primary);
                                        });
                                        prop_row(ui, "LAN IP / Port", |ui, _| {
                                            ui.label(
                                                RichText::new(format!("{lan_ip}:"))
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(p.accent_hover),
                                            );
                                            ui.add(egui::DragValue::new(port).range(1024..=65535));
                                        });
                                        prop_row(ui, "QR Pair", |ui, _| {
                                            ui.vertical(|ui| {
                                                crate::ui::remote_modal::paint_qr(ui, &payload, 132.0);
                                                ui.label(
                                                    RichText::new(tr(lang, "phone_cam_scan_hint"))
                                                        .size(10.5)
                                                        .color(p.text_muted),
                                                );
                                            });
                                        });
                                        prop_row(ui, tr(lang, "phone_cam_rotation"), |ui, _| {
                                            for deg in [0u16, 90, 180, 270] {
                                                if tool_button(ui, &format!("{deg}°"), *rotation_deg == deg).clicked() {
                                                    *rotation_deg = deg;
                                                }
                                            }
                                        });
                                        prop_row(ui, "Options", |ui, _| {
                                            ui.checkbox(flip_h, tr(lang, "webcam_flip_h"));
                                            ui.checkbox(deactivate_when_hidden, tr(lang, "webcam_deactivate_hidden"));
                                        });
                                        prop_row(ui, tr(lang, "webcam_corner_radius"), |ui, _| {
                                            ui.add(egui::Slider::new(corner_radius, 0.0..=64.0).suffix(" px"));
                                        });
                                    }
                                    WidgetKind::AudioInputSource { device_name, gain_pct, muted } => {
                                        prop_row(ui, "Device", |ui, cw| {
                                            egui::ComboBox::from_id_salt("obs_prop_ain")
                                                .selected_text(if device_name.is_empty() { "Default".into() } else { device_name.clone() })
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for d in &audio_devs {
                                                        ui.selectable_value(device_name, d.clone(), d);
                                                    }
                                                });
                                        });
                                        prop_row(ui, "Gain", |ui, _| {
                                            slim_fader(ui, gain_pct, 0.0, 150.0, 160.0);
                                            ui.checkbox(muted, "Mute");
                                        });
                                    }
                                    WidgetKind::NestedScene { target_scene_id } => {
                                        prop_row(ui, tr(lang, "scene_single"), |ui, cw| {
                                            let cur = scenes_meta
                                                .iter()
                                                .find(|(id, _)| id == target_scene_id)
                                                .map(|(_, n)| n.clone())
                                                .unwrap_or_else(|| "Select scene...".into());
                                            egui::ComboBox::from_id_salt("obs_prop_nest")
                                                .selected_text(cur)
                                                .width(cw)
                                                .show_ui(ui, |ui| {
                                                    for (sid, sname) in &scenes_meta {
                                                        ui.selectable_value(target_scene_id, sid.clone(), sname);
                                                    }
                                                });
                                        });
                                    }
                                    WidgetKind::AlertBox {
                                        custom_image_path,
                                        custom_sound_path,
                                        visual_style,
                                        accent_color,
                                        text_color,
                                        font_size,
                                        duration_secs,
                                        entrance,
                                        message_template,
                                    } => {
                                        prop_row(ui, "Test Alerts", |ui, _| {
                                            ui.horizontal_wrapped(|ui| {
                                                if obs_btn(ui, tr(lang, "test_donate"), true, 82.0).clicked() {
                                                    fire_test_alert_kind = Some(AlertKind::Donate);
                                                }
                                                if obs_btn(ui, tr(lang, "test_sub"), false, 70.0).clicked() {
                                                    fire_test_alert_kind = Some(AlertKind::Sub);
                                                }
                                                if obs_btn(ui, tr(lang, "test_follow"), false, 78.0).clicked() {
                                                    fire_test_alert_kind = Some(AlertKind::Follow);
                                                }
                                                if obs_btn(ui, tr(lang, "test_raid"), false, 70.0).clicked() {
                                                    fire_test_alert_kind = Some(AlertKind::Raid);
                                                }
                                            });
                                        });
                                        prop_row(ui, "Visual Style", |ui, _| {
                                            ui.horizontal_wrapped(|ui| {
                                                for st in AlertVisualStyle::all() {
                                                    if tool_button(ui, st.label(), *visual_style == st).clicked() {
                                                        *visual_style = st;
                                                    }
                                                }
                                            });
                                        });
                                        prop_row(ui, "Entrance", |ui, _| {
                                            ui.horizontal(|ui| {
                                                for en in AlertEntranceAnim::all() {
                                                    if tool_button(ui, en.label(), *entrance == en).clicked() {
                                                        *entrance = en;
                                                    }
                                                }
                                            });
                                        });
                                        prop_row(ui, "Accent / Text", |ui, _| {
                                            let mut ac = if accent_color.trim().is_empty() {
                                                palette().accent
                                            } else {
                                                parse_hex_color(accent_color)
                                            };
                                            if ui.color_edit_button_srgba(&mut ac).changed() {
                                                *accent_color = format!("#{:02X}{:02X}{:02X}", ac.r(), ac.g(), ac.b());
                                            }
                                            ui.add(egui::TextEdit::singleline(accent_color).hint_text("Theme").desired_width(76.0));
                                            let mut tc = parse_hex_color(text_color);
                                            if ui.color_edit_button_srgba(&mut tc).changed() {
                                                *text_color = format!("#{:02X}{:02X}{:02X}", tc.r(), tc.g(), tc.b());
                                            }
                                            ui.add(egui::TextEdit::singleline(text_color).desired_width(76.0));
                                        });
                                        prop_row(ui, "Font / Duration", |ui, _| {
                                            ui.add(egui::DragValue::new(font_size).range(14.0..=42.0).suffix(" px"));
                                            ui.add(egui::DragValue::new(duration_secs).range(3.0..=12.0).speed(0.5).suffix(" s"));
                                        });
                                        prop_row(ui, "Template", |ui, cw| {
                                            ui.add(
                                                egui::TextEdit::singleline(message_template)
                                                    .hint_text("{user} donated €{amount}! (blank = default)")
                                                    .desired_width(cw),
                                            );
                                        });
                                        prop_row(ui, "Sound (.wav/.mp3)", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(custom_sound_path).desired_width((cw - 48.0).max(120.0)));
                                            if obs_btn(ui, "...", false, 36.0).clicked() {
                                                if let Some(f) = rfd::FileDialog::new()
                                                    .add_filter("Audio", &["wav", "mp3", "ogg"])
                                                    .pick_file()
                                                {
                                                    *custom_sound_path = f.to_string_lossy().to_string();
                                                }
                                            }
                                        });
                                        prop_row(ui, "Image / GIF", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(custom_image_path).desired_width((cw - 48.0).max(120.0)));
                                            if obs_btn(ui, "...", false, 36.0).clicked() {
                                                if let Some(f) = rfd::FileDialog::new()
                                                    .add_filter("Image", &["png", "jpg", "jpeg", "gif", "webp"])
                                                    .pick_file()
                                                {
                                                    *custom_image_path = f.to_string_lossy().to_string();
                                                }
                                            }
                                        });
                                    }
                                    WidgetKind::GoalBar {
                                        label,
                                        current,
                                        target,
                                        accent_color,
                                        corner_radius,
                                        font_size,
                                    } => {
                                        prop_row(ui, "Title", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(label).desired_width(cw));
                                        });
                                        prop_row(ui, "Progress", |ui, _| {
                                            ui.add(egui::DragValue::new(current).range(0..=1_000_000).prefix("Current "));
                                            ui.add(egui::DragValue::new(target).range(1..=1_000_000).prefix("Target "));
                                            if obs_btn(ui, "+1", false, 36.0).clicked() {
                                                *current = current.saturating_add(1);
                                            }
                                        });
                                        prop_row(ui, "Accent Color", |ui, _| {
                                            let mut c = parse_hex_color(accent_color);
                                            if ui.color_edit_button_srgba(&mut c).changed() {
                                                *accent_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                                            }
                                            ui.add(egui::TextEdit::singleline(accent_color).desired_width(86.0));
                                        });
                                        prop_row(ui, "Radius / Font", |ui, _| {
                                            ui.add(egui::DragValue::new(corner_radius).range(0.0..=24.0).suffix(" px"));
                                            ui.add(egui::DragValue::new(font_size).range(12.0..=40.0).suffix(" px"));
                                        });
                                    }
                                    WidgetKind::ChatBox {
                                        max_messages,
                                        font_size,
                                        accent_bar,
                                        message_pill_backdrop,
                                        fade_after_secs,
                                        show_platform_badges,
                                    } => {
                                        prop_row(ui, "Font / Lines", |ui, _| {
                                            ui.add(egui::DragValue::new(font_size).range(12.0..=48.0).suffix(" px"));
                                            ui.add(egui::DragValue::new(max_messages).range(2..=30).suffix(" msgs"));
                                        });
                                        prop_row(ui, "Styling", |ui, _| {
                                            ui.checkbox(accent_bar, "Accent Bar");
                                            ui.checkbox(message_pill_backdrop, "Dark Pill Per Message");
                                            ui.checkbox(show_platform_badges, "Platform Badges");
                                        });
                                        prop_row(ui, "Auto-Fade", |ui, _| {
                                            ui.horizontal(|ui| {
                                                for (secs, lbl) in [(0u32, "Never"), (15, "15s"), (30, "30s")] {
                                                    if tool_button(ui, lbl, *fade_after_secs == secs).clicked() {
                                                        *fade_after_secs = secs;
                                                    }
                                                }
                                            });
                                        });
                                    }
                                    WidgetKind::CountdownWidget {
                                        mode,
                                        label,
                                        remaining_secs,
                                        initial_secs,
                                        running,
                                        end_message,
                                        accent_color,
                                        ..
                                    } => {
                                        prop_row(ui, "Controls", |ui, _| {
                                            if obs_btn(ui, if *running { "Pause" } else { "Start" }, true, 76.0).clicked() {
                                                *running = !*running;
                                            }
                                            if obs_btn(ui, "Reset", false, 68.0).clicked() {
                                                *remaining_secs = *initial_secs;
                                            }
                                            for m in CountdownMode::all() {
                                                if tool_button(ui, m.short_label(), *mode == m).clicked() {
                                                    *mode = m;
                                                }
                                            }
                                        });
                                        prop_row(ui, "Label", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(label).desired_width(cw));
                                        });
                                        prop_row(ui, "Duration", |ui, _| {
                                            let mut mins = (*initial_secs / 60.0).floor() as u32;
                                            let mut secs = (*initial_secs % 60.0).round() as u32;
                                            let mut ch = false;
                                            ch |= ui.add(egui::DragValue::new(&mut mins).range(0..=360).suffix(" min")).changed();
                                            ch |= ui.add(egui::DragValue::new(&mut secs).range(0..=59).suffix(" sec")).changed();
                                            if ch {
                                                let tot = (mins * 60 + secs).max(5) as f64;
                                                *initial_secs = tot;
                                                *remaining_secs = tot;
                                            }
                                        });
                                        prop_row(ui, "End Message", |ui, cw| {
                                            ui.add(egui::TextEdit::singleline(end_message).desired_width(cw));
                                        });
                                        prop_row(ui, "Accent Color", |ui, _| {
                                            let mut c = parse_hex_color(accent_color);
                                            if ui.color_edit_button_srgba(&mut c).changed() {
                                                *accent_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                                            }
                                            ui.add(egui::TextEdit::singleline(accent_color).desired_width(86.0));
                                        });
                                    }
                                    _ => {
                                        prop_row(ui, "Opacity", |ui, _| {
                                            slim_fader(ui, &mut w.opacity, 0.05, 1.0, 180.0);
                                        });
                                    }
                                }
                            }
                        });
                });
        });

    if do_refresh_windows {
        app.refresh_visible_windows();
    }
    if do_refresh_cams {
        app.refresh_video_devices();
    }

    if let Some(kind) = fire_test_alert_kind {
        app.trigger_test_alert(kind);
    }

    if let Some(new_path) = pick_file_path {
        if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&wid)) {
            match &mut w.kind {
                WidgetKind::ImageWidget { path, .. } | WidgetKind::VideoWidget { path, .. } => {
                    *path = new_path;
                }
                _ => {}
            }
        }
    }

    if do_defaults {
        if let Some(s) = app.scenes.active_scene_mut() {
            s.reset_widget_transform(&wid);
            if let Some(w) = s.find_widget_mut(&wid) {
                w.opacity = 1.0;
                match &mut w.kind {
                    WidgetKind::GameCapture {
                        mode,
                        match_priority,
                        auto_detect_foreground,
                        capture_cursor,
                        capture_audio,
                        limit_framerate,
                        allow_transparency,
                        anti_cheat_hook,
                        ..
                    } => {
                        *mode = GameCaptureMode::AnyFullscreen;
                        *match_priority = WindowMatchPriority::SameExecutable;
                        *auto_detect_foreground = true;
                        *capture_cursor = true;
                        *capture_audio = false;
                        *limit_framerate = false;
                        *allow_transparency = false;
                        *anti_cheat_hook = true;
                    }
                    WidgetKind::AppAudioSource {
                        match_priority,
                        gain_pct,
                        muted,
                        vod_track,
                        ..
                    } => {
                        *match_priority = WindowMatchPriority::SameExecutable;
                        *gain_pct = 100.0;
                        *muted = false;
                        *vod_track = true;
                    }
                    WidgetKind::WindowCapture {
                        match_priority,
                        capture_cursor,
                        ..
                    } => {
                        *match_priority = WindowMatchPriority::SameExecutable;
                        *capture_cursor = true;
                    }
                    _ => {}
                }
            }
        }
        app.sync_scene_audio_channels();
        app.sync_preview_target();
    } else if do_cancel {
        if let Some(backup) = app.obs_classic.properties_backup.take() {
            if let Some(w) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&wid)) {
                *w = backup;
            }
        }
        app.obs_classic.properties_widget_id = None;
    } else if do_ok {
        let has_per_app_audio = app
            .scenes
            .active_scene()
            .and_then(|s| s.find_widget(&wid))
            .map(|w| {
                matches!(
                    w.kind,
                    WidgetKind::AppAudioSource { .. }
                        | WidgetKind::GameCapture {
                            capture_audio: true,
                            ..
                        }
                )
            })
            .unwrap_or(false);
        app.obs_classic.properties_backup = None;
        app.obs_classic.properties_widget_id = None;
        app.editor.dirty = true;
        app.sync_scene_audio_channels();
        app.sync_active_scene_capture_to_config();
        if has_per_app_audio {
            app.notify_per_app_audio();
        }
        app.save_scenes_quiet();
    }
}

/// Renders OBS 32 `Virtuálna kamera` configuration modal (`Output Type` + `Output Selection` + `OK` / `Cancel`).
pub fn show_vcam_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.obs_classic.vcam_modal_open {
        return;
    }
    let p = palette();
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let mut do_ok = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::new("obs_vcam_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(150));
            if resp.clicked() {
                do_cancel = true;
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        do_cancel = true;
    }

    let scene_names: Vec<String> = app.scenes.scenes.iter().map(|s| s.name.clone()).collect();
    let source_names: Vec<String> = app
        .scenes
        .active_scene()
        .map(|s| s.widgets.iter().map(|w| w.name.clone()).collect())
        .unwrap_or_default();

    let win_frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border_hover))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::ZERO);

    egui::Window::new("obs_virtual_camera_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(420.0, 194.0))
        .frame(win_frame)
        .show(ctx, |ui| {
            egui::TopBottomPanel::top("obs_vcam_hdr")
                .exact_height(34.0)
                .frame(egui::Frame::new().fill(bar_bg(&p)).inner_margin(Margin::symmetric(14, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(bold(tr(lang, "virtual_camera"), 13.0, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 20.0, p.text_muted, p.text_primary, tr(lang, "close")).clicked() {
                                do_cancel = true;
                            }
                        });
                    });
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 14.0)..=(r.right() + 14.0), r.bottom() - 0.5, Stroke::new(1.0_f32, p.border));
                });

            egui::TopBottomPanel::bottom("obs_vcam_ftr")
                .exact_height(42.0)
                .frame(egui::Frame::new().fill(bar_bg(&p)).inner_margin(Margin::symmetric(14, 0)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    let r = ui.max_rect();
                    ui.painter().hline((r.left() - 14.0)..=(r.right() + 14.0), r.top() + 0.5, Stroke::new(1.0_f32, p.border));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if obs_btn(ui, tr(lang, "settings_cancel"), false, 78.0).clicked() {
                            do_cancel = true;
                        }
                        if obs_btn(ui, tr(lang, "ok"), true, 78.0).clicked() {
                            do_ok = true;
                        }
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg_elevated).inner_margin(Margin::same(16)))
                .show_inside(ui, |ui| {
                    prop_row(ui, tr(lang, "output_type"), |ui, cw| {
                        egui::ComboBox::from_id_salt("vcam_out_type")
                            .selected_text(app.obs_classic.vcam_draft_type.localized_label(lang))
                            .width(cw)
                            .show_ui(ui, |ui| {
                                for ot in VirtualCamOutputType::all() {
                                    ui.selectable_value(&mut app.obs_classic.vcam_draft_type, ot, ot.localized_label(lang));
                                }
                            });
                    });

                    let needs_sel = matches!(
                        app.obs_classic.vcam_draft_type,
                        VirtualCamOutputType::Scene | VirtualCamOutputType::Source
                    );
                    let options: &[String] = match app.obs_classic.vcam_draft_type {
                        VirtualCamOutputType::Scene => &scene_names,
                        VirtualCamOutputType::Source => &source_names,
                        _ => &[],
                    };
                    prop_row(ui, tr(lang, "output_selection"), |ui, cw| {
                        ui.add_enabled_ui(needs_sel, |ui| {
                            let cur = if !needs_sel {
                                app.obs_classic.vcam_draft_type.localized_label(lang).to_string()
                            } else if app.obs_classic.vcam_draft_selection.is_empty() {
                                options.first().cloned().unwrap_or_else(|| "—".into())
                            } else {
                                app.obs_classic.vcam_draft_selection.clone()
                            };
                            egui::ComboBox::from_id_salt("vcam_out_sel")
                                .selected_text(cur)
                                .width(cw)
                                .show_ui(ui, |ui| {
                                    for name in options {
                                        ui.selectable_value(&mut app.obs_classic.vcam_draft_selection, name.clone(), name);
                                    }
                                });
                        });
                    });
                });
        });

    if do_ok {
        app.obs_classic.vcam_output_type = app.obs_classic.vcam_draft_type;
        app.obs_classic.vcam_output_selection = app.obs_classic.vcam_draft_selection.clone();
        app.obs_classic.vcam_modal_open = false;
        app.bus.log(format!(
            "Virtual Camera output set to {}",
            app.obs_classic.vcam_output_type.localized_label(lang)
        ));
    } else if do_cancel {
        app.obs_classic.vcam_modal_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obs_dock_visibility_toggles_mutate_cleanly() {
        let mut st = ObsClassicState::default();
        assert!(st.show_scenes);
        assert!(st.show_sources);
        assert!(st.show_mixer);
        assert!(st.show_transitions);
        assert!(st.show_controls);

        st.show_scenes = false;
        st.show_mixer = false;
        st.show_controls = false;
        assert!(!st.show_scenes);
        assert!(st.show_sources);
        assert!(!st.show_mixer);
        assert!(st.show_transitions);
        assert!(!st.show_controls);

        st.open_vcam_modal();
        assert!(st.vcam_modal_open);
        assert_eq!(st.vcam_draft_type, VirtualCamOutputType::ProgramOutput);
    }
}
