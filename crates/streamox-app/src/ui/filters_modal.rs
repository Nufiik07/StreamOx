//! OBS-Grade Split-Pane Per-Source Filters Modal (`680×440`).
//! Left pane: Active filter stack (toggle, reorder, delete, + Add Filter).
//! Right pane: Live filter parameters (Crop/Pad, Chroma Key, Color Correction, Corner/Border, Blur/Pixelate, Shadow/Glow, Audio DSP).

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Align2, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke};
use streamox_overlay::{parse_hex_color, SourceFilter, SourceFilterKind};

#[derive(Default)]
pub struct FiltersModalState {
    pub open: bool,
    pub widget_id: Option<String>,
    pub selected_filter_idx: usize,
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.filters_modal.open {
        return;
    }
    let Some(wid) = app.filters_modal.widget_id.clone() else {
        app.filters_modal.open = false;
        return;
    };
    let Some(w_name) = app
        .scenes
        .active_scene()
        .and_then(|s| s.find_widget(&wid))
        .map(|w| w.name.clone())
    else {
        app.filters_modal.open = false;
        return;
    };

    let p = palette();
    let screen = ctx.screen_rect();
    let mw = 680.0_f32.min(screen.width() - 32.0);
    let mh = 440.0_f32.min(screen.height() - 32.0);
    let mut close_now = false;
    let mut dirty = false;

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::ZERO);

    let modal = egui::Modal::new(egui::Id::new("source_filters_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(mw, mh));
            ui.set_max_size(vec2(mw, mh));

            // Header
            egui::Frame::new()
                .fill(p.bg_elevated)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(mw - 32.0);
                    ui.horizontal(|ui| {
                        ui.label(bold(format!("Filters — {w_name}"), 14.0, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, p.text_muted, LIVE_RED, "Close").clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            let hdr_y = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), hdr_y, Stroke::new(1.0_f32, p.border));

            let body_h = (mh - 44.0).max(220.0);
            let left_w = 224.0;
            let right_w = (mw - left_w - 1.0).max(240.0);

            if let Some(widget) = app.scenes.active_scene_mut().and_then(|s| s.find_widget_mut(&wid)) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    // Left: Active Filter Stack
                    ui.allocate_ui_with_layout(vec2(left_w, body_h), Layout::top_down(Align::Min), |ui| {
                        egui::Frame::new()
                            .fill(rail_bg(&p))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_min_size(vec2(left_w - 20.0, body_h - 20.0));
                                ui.horizontal(|ui| {
                                    section_label(ui, "ACTIVE FILTERS");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.menu_button(RichText::new("+ Add").font(bold_font(11.5)).color(p.accent_hover), |ui| {
                                            for preset in SourceFilterKind::default_presets() {
                                                if ui.button(preset.label()).clicked() {
                                                    let idx = widget.filters.len() + 1;
                                                    widget.filters.push(SourceFilter {
                                                        id: format!("flt-{idx}"),
                                                        name: preset.label().to_string(),
                                                        enabled: true,
                                                        kind: preset,
                                                    });
                                                    app.filters_modal.selected_filter_idx = widget.filters.len().saturating_sub(1);
                                                    dirty = true;
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                    });
                                });
                                ui.add_space(6.0);

                                let mut remove_i: Option<usize> = None;
                                let mut swap_pair: Option<(usize, usize)> = None;

                                egui::ScrollArea::vertical()
                                    .id_salt("filters_left_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        if widget.filters.is_empty() {
                                            ui.add_space(12.0);
                                            ui.label(RichText::new("No filters applied.").size(12.0).color(p.text_dim));
                                        }
                                        let len = widget.filters.len();
                                        for (i, flt) in widget.filters.iter_mut().enumerate() {
                                            let sel = app.filters_modal.selected_filter_idx == i;
                                            let row_w = ui.available_width();
                                            let (r, _) = ui.allocate_exact_size(vec2(row_w, 26.0), Sense::hover());
                                            if sel {
                                                ui.painter().rect_filled(r, p.ctrl_radius, active_neutral_bg(&p));
                                                ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 5.0), vec2(2.0, r.height() - 10.0)), CornerRadius::ZERO, p.accent);
                                            }
                                            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                    ui.add_space(4.0);
                                                    dirty |= ui.checkbox(&mut flt.enabled, "").changed();
                                                    let lbl = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&flt.name)
                                                                .size(11.5)
                                                                .color(if !flt.enabled { p.text_dim } else if sel { p.text_primary } else { p.text_muted }),
                                                        )
                                                        .truncate()
                                                        .sense(Sense::click()),
                                                    );
                                                    if lbl.clicked() {
                                                        app.filters_modal.selected_filter_idx = i;
                                                    }
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if icons::icon_button_tinted(ui, Icon::Trash, 18.0, p.text_dim, LIVE_RED, "Remove filter").clicked() {
                                                            remove_i = Some(i);
                                                        }
                                                        if i + 1 < len && icons::icon_button(ui, Icon::ArrowDown, 18.0, false, "Move down").clicked() {
                                                            swap_pair = Some((i, i + 1));
                                                        }
                                                        if i > 0 && icons::icon_button(ui, Icon::ArrowUp, 18.0, false, "Move up").clicked() {
                                                            swap_pair = Some((i, i - 1));
                                                        }
                                                    });
                                                });
                                            });
                                        }
                                    });

                                if let Some((a, b)) = swap_pair {
                                    widget.filters.swap(a, b);
                                    app.filters_modal.selected_filter_idx = b;
                                    dirty = true;
                                }
                                if let Some(ri) = remove_i {
                                    widget.filters.remove(ri);
                                    if app.filters_modal.selected_filter_idx >= widget.filters.len() {
                                        app.filters_modal.selected_filter_idx = widget.filters.len().saturating_sub(1);
                                    }
                                    dirty = true;
                                }
                            });
                    });

                    let dx = ui.cursor().left();
                    ui.painter().vline(dx, hdr_y..=(hdr_y + body_h), Stroke::new(1.0_f32, p.border));

                    // Right: Selected Filter Parameters
                    ui.allocate_ui_with_layout(vec2(right_w, body_h), Layout::top_down(Align::Min), |ui| {
                        egui::Frame::new()
                            .fill(p.bg_elevated)
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_min_size(vec2(right_w - 32.0, body_h - 32.0));
                                if let Some(flt) = widget.filters.get_mut(app.filters_modal.selected_filter_idx) {
                                    ui.horizontal(|ui| {
                                        ui.label(bold(flt.kind.label(), 14.0, p.text_primary));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            dirty |= toggle_switch(ui, &mut flt.enabled).changed();
                                        });
                                    });
                                    ui.add_space(10.0);
                                    ui.spacing_mut().item_spacing.y = 8.0;

                                    match &mut flt.kind {
                                        SourceFilterKind::CropPad { top, bottom, left, right } => {
                                            dirty |= ui.add(egui::Slider::new(top, 0.0..=0.45).text("Crop Top")).changed();
                                            dirty |= ui.add(egui::Slider::new(bottom, 0.0..=0.45).text("Crop Bottom")).changed();
                                            dirty |= ui.add(egui::Slider::new(left, 0.0..=0.45).text("Crop Left")).changed();
                                            dirty |= ui.add(egui::Slider::new(right, 0.0..=0.45).text("Crop Right")).changed();
                                            ui.label(RichText::new("Tip: You can also hold Alt + Drag any source edge on the 16:9 Stage!").size(11.0).color(p.text_dim));
                                        }
                                        SourceFilterKind::ChromaKey { color, similarity, smoothness } => {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("Key Color").size(12.0).color(p.text_muted));
                                                let mut c = parse_hex_color(color);
                                                if ui.color_edit_button_srgba(&mut c).changed() {
                                                    *color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                                                    dirty = true;
                                                }
                                            });
                                            dirty |= ui.add(egui::Slider::new(similarity, 0.05..=0.80).text("Similarity")).changed();
                                            dirty |= ui.add(egui::Slider::new(smoothness, 0.01..=0.40).text("Smoothness")).changed();
                                        }
                                        SourceFilterKind::ColorCorrection { brightness, contrast, saturation, gamma, opacity } => {
                                            dirty |= ui.add(egui::Slider::new(brightness, -0.5..=0.5).text("Brightness")).changed();
                                            dirty |= ui.add(egui::Slider::new(contrast, 0.5..=1.8).text("Contrast")).changed();
                                            dirty |= ui.add(egui::Slider::new(saturation, 0.0..=2.0).text("Saturation")).changed();
                                            dirty |= ui.add(egui::Slider::new(gamma, 0.5..=2.0).text("Gamma")).changed();
                                            dirty |= ui.add(egui::Slider::new(opacity, 0.05..=1.0).text("Opacity")).changed();
                                        }
                                        SourceFilterKind::CornerBorder { corner_radius, border_width, border_color } => {
                                            dirty |= ui.add(egui::Slider::new(corner_radius, 0.0..=48.0).text("Corner Radius")).changed();
                                            dirty |= ui.add(egui::Slider::new(border_width, 0.0..=12.0).text("Border Width")).changed();
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("Border Color").size(12.0).color(p.text_muted));
                                                let mut c = parse_hex_color(border_color);
                                                if ui.color_edit_button_srgba(&mut c).changed() {
                                                    *border_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                                                    dirty = true;
                                                }
                                            });
                                        }
                                        SourceFilterKind::BlurPixelate { pixelate, strength } => {
                                            dirty |= ui.checkbox(pixelate, "Pixelate mosaic mode (instead of smooth blur)").changed();
                                            dirty |= ui.add(egui::Slider::new(strength, 0.1..=1.0).text("Strength")).changed();
                                        }
                                        SourceFilterKind::ShadowGlow { shadow_blur, outer_glow, glow_color } => {
                                            dirty |= ui.add(egui::Slider::new(shadow_blur, 0.0..=32.0).text("Drop Shadow Blur")).changed();
                                            dirty |= ui.add(egui::Slider::new(outer_glow, 0.0..=32.0).text("Outer Glow")).changed();
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("Glow Color").size(12.0).color(p.text_muted));
                                                let mut c = parse_hex_color(glow_color);
                                                if ui.color_edit_button_srgba(&mut c).changed() {
                                                    *glow_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                                                    dirty = true;
                                                }
                                            });
                                        }
                                        SourceFilterKind::AudioNoiseSuppress { rnnoise_enabled } => {
                                            dirty |= ui.checkbox(rnnoise_enabled, "Enable RNNoise AI Noise Suppression (nnnoiseless)").changed();
                                        }
                                        SourceFilterKind::AudioGain { gain_db } => {
                                            dirty |= ui.add(egui::Slider::new(gain_db, -30.0..=20.0).suffix(" dB").text("Gain")).changed();
                                        }
                                        SourceFilterKind::AudioLimiter { threshold_db } => {
                                            dirty |= ui.add(egui::Slider::new(threshold_db, -20.0..=0.0).suffix(" dB").text("Peak Threshold")).changed();
                                        }
                                    }
                                } else {
                                    ui.add_space(40.0);
                                    ui.vertical_centered(|ui| {
                                        let r = ui.available_rect_before_wrap();
                                        let _ = Align2::CENTER_CENTER;
                                        let _ = r;
                                        ui.label(RichText::new("Click '+ Add' on the left to attach a filter to this source.").size(12.5).color(p.text_muted));
                                    });
                                }
                            });
                    });
                });
            }
        });

    if dirty {
        app.editor.dirty = true;
        app.save_scenes_quiet();
    }
    if close_now || modal.should_close() {
        app.filters_modal.open = false;
    }
}
