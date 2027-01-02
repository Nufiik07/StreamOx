// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! 1-Click "Quick Scene / Quick Note" Off-Air Composer (`Ctrl+Shift+Q`).
//!
//! Lets streamers type an instant headline (e.g. "BRB 5 min — idem po vodu"),
//! attach an optional live countdown timer, choose a backdrop, and either
//! safely `Load to Preview` (Studio Mode — zero mutation to live Program!)
//! or `Transition Live Now` with a smooth fade.

use egui::{
    vec2, Align, Align2, Color32, CornerRadius, Layout, Margin, Order, RichText, Sense, Stroke,
};
use streamox_overlay::{
    CountdownMode, OverlayScene, OverlayWidget, SceneCollection, WidgetKind,
};

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::{
    bold, cta_button, ghost_button, hairline_border, palette, tool_button,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuickScenePreset {
    StartingSoon,
    #[default]
    Brb,
    Intermission,
    CustomNote,
}

impl QuickScenePreset {
    pub const ALL: [Self; 4] = [
        Self::StartingSoon,
        Self::Brb,
        Self::Intermission,
        Self::CustomNote,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::StartingSoon => "qs_preset_starting",
            Self::Brb => "qs_preset_brb",
            Self::Intermission => "qs_preset_intermission",
            Self::CustomNote => "qs_preset_custom",
        }
    }

    pub fn default_headline(self) -> &'static str {
        match self {
            Self::StartingSoon => "STARTING SOON",
            Self::Brb => "BE RIGHT BACK",
            Self::Intermission => "INTERMISSION — CHATTING",
            Self::CustomNote => "BACK IN A MOMENT",
        }
    }

    pub fn default_subtitle(self) -> &'static str {
        match self {
            Self::StartingSoon => "Grab a drink, we're going live shortly",
            Self::Brb => "BRB 5 min — quick break",
            Self::Intermission => "Waiting for lobby / next match",
            Self::CustomNote => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuickSceneBgStyle {
    #[default]
    SolidDark,
    ThemeAccent,
    KeepWebcam,
}

impl QuickSceneBgStyle {
    pub const ALL: [Self; 3] = [Self::SolidDark, Self::ThemeAccent, Self::KeepWebcam];

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::SolidDark => "qs_bg_dark",
            Self::ThemeAccent => "qs_bg_accent",
            Self::KeepWebcam => "qs_bg_webcam",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuickSceneComposerState {
    pub open: bool,
    pub preset: QuickScenePreset,
    pub headline: String,
    pub subtitle: String,
    pub include_countdown: bool,
    pub countdown_mins: u32,
    pub bg_style: QuickSceneBgStyle,
}

impl Default for QuickSceneComposerState {
    fn default() -> Self {
        Self {
            open: false,
            preset: QuickScenePreset::Brb,
            headline: QuickScenePreset::Brb.default_headline().to_string(),
            subtitle: QuickScenePreset::Brb.default_subtitle().to_string(),
            include_countdown: true,
            countdown_mins: 5,
            bg_style: QuickSceneBgStyle::SolidDark,
        }
    }
}

pub const QUICK_SCENE_ID: &str = "quick-note-scene";

/// Pure builder constructing a clean 1920x1080 broadcast `OverlayScene` from the Quick Scene composer.
pub fn build_quick_overlay_scene(
    st: &QuickSceneComposerState,
    accent_hex: &str,
    existing_webcam: Option<&OverlayWidget>,
) -> OverlayScene {
    let mut scene = OverlayScene::empty(QUICK_SCENE_ID, "Quick Scene");

    // 1. Backdrop layer
    match st.bg_style {
        QuickSceneBgStyle::SolidDark => {
            let bg_id = scene.add_widget(WidgetKind::ShapeWidget {
                fill_color: "#090B10".into(),
                gradient_end_color: "#111622".into(),
                use_gradient: true,
                corner_radius: 0.0,
                border_color: "#1E2536".into(),
                border_width: 0.0,
            });
            if let Some(w) = scene.find_widget_mut(&bg_id) {
                w.name = "Backdrop".into();
                w.x = 0.0;
                w.y = 0.0;
                w.width = 1920.0;
                w.height = 1080.0;
                w.locked = true;
            }
        }
        QuickSceneBgStyle::ThemeAccent => {
            let bg_id = scene.add_widget(WidgetKind::ShapeWidget {
                fill_color: "#0A0D14".into(),
                gradient_end_color: accent_hex.to_string(),
                use_gradient: true,
                corner_radius: 0.0,
                border_color: accent_hex.to_string(),
                border_width: 0.0,
            });
            if let Some(w) = scene.find_widget_mut(&bg_id) {
                w.name = "Accent Backdrop".into();
                w.x = 0.0;
                w.y = 0.0;
                w.width = 1920.0;
                w.height = 1080.0;
                w.opacity = 0.92;
                w.locked = true;
            }
        }
        QuickSceneBgStyle::KeepWebcam => {
            if let Some(cam) = existing_webcam {
                let mut cloned = cam.clone();
                cloned.id = "qs-webcam".into();
                cloned.x = 0.0;
                cloned.y = 0.0;
                cloned.width = 1920.0;
                cloned.height = 1080.0;
                cloned.visible = true;
                scene.widgets.push(cloned);
            }
            let dim_id = scene.add_widget(WidgetKind::ShapeWidget {
                fill_color: "#07090E".into(),
                gradient_end_color: "#07090E".into(),
                use_gradient: false,
                corner_radius: 0.0,
                border_color: "#07090E".into(),
                border_width: 0.0,
            });
            if let Some(w) = scene.find_widget_mut(&dim_id) {
                w.name = "Webcam Dim".into();
                w.x = 0.0;
                w.y = 0.0;
                w.width = 1920.0;
                w.height = 1080.0;
                w.opacity = 0.45;
            }
        }
    }

    // 2. Main headline text
    let headline_text = if st.headline.trim().is_empty() {
        st.preset.default_headline().to_string()
    } else {
        st.headline.trim().to_string()
    };
    let h_id = scene.add_widget(WidgetKind::TextLabel {
        text: headline_text,
        font_size: 74.0,
        color: "#F8FAFC".into(),
        pill_backdrop: st.bg_style == QuickSceneBgStyle::KeepWebcam,
        bg_opacity: 0.72,
    });
    if let Some(w) = scene.find_widget_mut(&h_id) {
        w.name = "Quick Headline".into();
        w.x = 180.0;
        w.y = if st.include_countdown { 290.0 } else { 420.0 };
        w.width = 1560.0;
        w.height = 110.0;
    }

    // 3. Optional subtitle
    if !st.subtitle.trim().is_empty() {
        let s_id = scene.add_widget(WidgetKind::TextLabel {
            text: st.subtitle.trim().to_string(),
            font_size: 32.0,
            color: "#CBD5E1".into(),
            pill_backdrop: false,
            bg_opacity: 0.0,
        });
        if let Some(w) = scene.find_widget_mut(&s_id) {
            w.name = "Quick Subtitle".into();
            w.x = 220.0;
            w.y = if st.include_countdown { 415.0 } else { 545.0 };
            w.width = 1480.0;
            w.height = 64.0;
        }
    }

    // 4. Optional live Countdown Timer (`05:00`)
    if st.include_countdown {
        let secs = (st.countdown_mins.clamp(1, 180) as f64) * 60.0;
        let t_id = scene.add_widget(WidgetKind::CountdownWidget {
            mode: CountdownMode::Countdown,
            label: "BACK IN".into(),
            initial_secs: secs,
            remaining_secs: secs,
            running: true,
            secs_per_sub: 0,
            secs_per_euro: 0,
            end_message: "LIVE NOW".into(),
            accent_color: accent_hex.to_string(),
        });
        if let Some(w) = scene.find_widget_mut(&t_id) {
            w.name = "Quick Countdown".into();
            w.x = 710.0;
            w.y = 530.0;
            w.width = 500.0;
            w.height = 140.0;
        }
    }

    scene
}

/// Inserts or updates `QUICK_SCENE_ID` inside `scenes` and selects it ONLY in Preview.
/// Strictly preserves `program_scene` untouched so live viewers never see off-air edits!
pub fn apply_quick_scene_to_preview(
    scenes: &mut SceneCollection,
    program_scene: &mut Option<OverlayScene>,
    studio_mode_enabled: &mut bool,
    quick_scene: OverlayScene,
) {
    // Snapshot current live scene into Program BEFORE switching Preview if not already in Studio Mode
    if program_scene.is_none() {
        *program_scene = scenes.active_scene().cloned();
    }
    *studio_mode_enabled = true;

    if let Some(existing) = scenes.scenes.iter_mut().find(|s| s.id == quick_scene.id) {
        *existing = quick_scene;
    } else {
        scenes.scenes.push(quick_scene);
    }
    scenes.select_scene(QUICK_SCENE_ID);
}

/// Renders the compact Quick Scene / Quick Note Composer modal (`Ctrl+Shift+Q`).
pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.quick_scene.open {
        return;
    }

    let p = palette();
    let lang = app.config.language;
    let divider = hairline_border(&p);
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(440.0, 560.0);

    egui::Area::new(egui::Id::new("quick_scene_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
            if resp.clicked() {
                app.quick_scene.open = false;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.quick_scene.open = false;
        return;
    }

    let mut do_preview = false;
    let mut do_live = false;
    let mut close_now = false;

    egui::Window::new("streamox_quick_scene_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(modal_w)
        .max_width(modal_w)
        .frame(
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            // Header
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        icons::paint_icon(ui.painter(), ir, Icon::StudioMode, p.accent);
                        ui.add_space(4.0);
                        ui.label(bold(tr(lang, "quick_scene_title"), 14.0, p.text_primary));
                        ui.label(
                            RichText::new("Ctrl+Shift+Q")
                                .monospace()
                                .size(10.0)
                                .color(p.text_dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button(ui, Icon::CloseX, 22.0, false, tr(lang, "close")).clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            let hr = ui.max_rect();
            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));

            // Body
            egui::Frame::new()
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;

                    ui.label(
                        RichText::new(tr(lang, "quick_scene_safe_hint"))
                            .size(11.0)
                            .color(p.text_muted),
                    );

                    // Quick preset pills
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for preset in QuickScenePreset::ALL {
                            if tool_button(
                                ui,
                                tr(lang, preset.i18n_key()),
                                app.quick_scene.preset == preset,
                            )
                            .clicked()
                            {
                                app.quick_scene.preset = preset;
                                app.quick_scene.headline = preset.default_headline().to_string();
                                app.quick_scene.subtitle = preset.default_subtitle().to_string();
                                app.quick_scene.include_countdown =
                                    matches!(preset, QuickScenePreset::StartingSoon | QuickScenePreset::Brb);
                            }
                        }
                    });

                    // Big headline input
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(bold(tr(lang, "qs_headline"), 11.5, p.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut app.quick_scene.headline)
                                .hint_text("BRB 5 min — idem po vodu")
                                .font(egui::FontId::proportional(15.0))
                                .desired_width(ui.available_width()),
                        );
                    });

                    // Subtitle input
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(bold(tr(lang, "qs_subtitle"), 11.5, p.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut app.quick_scene.subtitle)
                                .hint_text("Optional note for viewers...")
                                .desired_width(ui.available_width()),
                        );
                    });

                    // Optional Countdown Timer + Background Style
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut app.quick_scene.include_countdown,
                            tr(lang, "qs_countdown"),
                        );
                        if app.quick_scene.include_countdown {
                            ui.add(
                                egui::DragValue::new(&mut app.quick_scene.countdown_mins)
                                    .range(1..=180)
                                    .suffix(" min"),
                            );
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        ui.label(bold(tr(lang, "qs_background"), 11.5, p.text_muted));
                        for bg in QuickSceneBgStyle::ALL {
                            if tool_button(
                                ui,
                                tr(lang, bg.i18n_key()),
                                app.quick_scene.bg_style == bg,
                            )
                            .clicked()
                            {
                                app.quick_scene.bg_style = bg;
                            }
                        }
                    });
                });

            // Footer actions: `Load to Preview` + `Transition Live Now`
            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ghost_button(ui, tr(lang, "settings_cancel"), false).clicked() {
                            close_now = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if cta_button(
                                ui,
                                tr(lang, "qs_transition_live"),
                                p.accent,
                                p.accent_text,
                                vec2(0.0, 28.0),
                            )
                            .clicked()
                            {
                                do_live = true;
                            }
                            if tool_button(ui, tr(lang, "qs_load_preview"), false).clicked() {
                                do_preview = true;
                            }
                        });
                    });
                });
        });

    if do_preview || do_live {
        let accent_hex = format!(
            "#{:02X}{:02X}{:02X}",
            p.accent.r(),
            p.accent.g(),
            p.accent.b()
        );
        let active_webcam = app
            .scenes
            .active_scene()
            .and_then(|sc| {
                sc.widgets
                    .iter()
                    .find(|w| matches!(w.kind, WidgetKind::WebcamWidget { .. }))
                    .cloned()
            });
        let qs = build_quick_overlay_scene(&app.quick_scene, &accent_hex, active_webcam.as_ref());
        apply_quick_scene_to_preview(
            &mut app.scenes,
            &mut app.program_scene,
            &mut app.config.studio_mode_enabled,
            qs,
        );
        app.save_scenes_quiet();
        if do_live {
            app.transition_preview_to_program();
        } else {
            app.bus
                .hud_notice("Quick Scene loaded to Preview — live Program unchanged");
        }
        app.quick_scene.open = false;
    } else if close_now {
        app.quick_scene.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_scene_loads_into_preview_without_mutating_live_program() {
        let mut scenes = SceneCollection::default();
        let live_id = scenes.add_scene("Gameplay Live");
        if let Some(sc) = scenes.active_scene_mut() {
            sc.add_widget(WidgetKind::DisplayCapture {
                monitor_index: 0,
                capture_cursor: true,
            });
        }
        let mut program_scene = scenes.active_scene().cloned();
        let mut studio_mode = false;

        let st = QuickSceneComposerState {
            open: true,
            preset: QuickScenePreset::Brb,
            headline: "BRB 5 min — idem po vodu".into(),
            subtitle: "Čakáme na lobby".into(),
            include_countdown: true,
            countdown_mins: 5,
            bg_style: QuickSceneBgStyle::SolidDark,
        };
        let qs = build_quick_overlay_scene(&st, "#2563EB", None);
        apply_quick_scene_to_preview(&mut scenes, &mut program_scene, &mut studio_mode, qs);

        // Studio mode enabled and Preview now shows Quick Scene
        assert!(studio_mode);
        assert_eq!(scenes.active_scene().unwrap().id, QUICK_SCENE_ID);
        assert!(scenes
            .active_scene()
            .unwrap()
            .widgets
            .iter()
            .any(|w| matches!(&w.kind, WidgetKind::TextLabel { text, .. } if text == "BRB 5 min — idem po vodu")));

        // Live Program scene MUST remain 100% untouched until explicit Transition!
        let prog = program_scene.as_ref().expect("program preserved");
        assert_eq!(prog.id, live_id);
        assert_eq!(prog.name, "Gameplay Live");
        assert!(prog
            .widgets
            .iter()
            .all(|w| !matches!(w.kind, WidgetKind::TextLabel { .. })));
    }
}
