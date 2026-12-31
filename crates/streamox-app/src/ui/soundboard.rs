//! Upgraded Soundboard ("StreamOx Blerps") panel:
//! Color-coded tactile grid pads, category tabs (Memes / Hype / Alerts / Custom),
//! master volume slider, and instant "Stop All Sounds" panic button.

use crate::app::StreamOxApp;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{vec2, Align, Color32, Layout, Margin, RichText, Stroke};
use streamox_core::{SoundCategory, SoundClip};
use streamox_overlay::parse_hex_color;

pub fn show_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let mut dirty = false;
    let mut play_idx: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    let mut pick_file_for: Option<usize> = None;
    let mut add_new = false;

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("SOUNDBOARD / STREAMOX BLERPS", 11.5, p.text_muted));
            status_chip(
                ui,
                if app.soundboard.enabled { EMERALD } else { p.text_dim },
                &format!("{} clips", app.soundboard.clips.len()),
                p.text_primary,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if cta_button(ui, "Stop All Sounds", LIVE_RED, Color32::WHITE, vec2(118.0, 26.0))
                    .on_hover_text("Immediately silence every playing soundboard & alert audio clip")
                    .clicked()
                {
                    crate::audio::stop_all_sounds();
                    app.audio_engine.clear_soundboard_queue();
                    app.bus.hud_notice("Stopped all sounds");
                }
                if cta_button(ui, "+ Add Clip", ACCENT, ACCENT_TEXT, vec2(88.0, 26.0)).clicked() {
                    add_new = true;
                }
                if toggle_switch(ui, &mut app.soundboard.enabled).changed() {
                    dirty = true;
                }
            });
        });

        ui.add_space(6.0);
        // Category Filter Tabs + Master Volume
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            if tool_button(ui, "All", app.soundboard_category_filter.is_none()).clicked() {
                app.soundboard_category_filter = None;
            }
            for cat in SoundCategory::all() {
                if tool_button(ui, cat.label(), app.soundboard_category_filter == Some(cat)).clicked() {
                    app.soundboard_category_filter = Some(cat);
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Master").size(11.5).color(p.text_muted));
            if ui
                .add(egui::Slider::new(&mut app.soundboard.master_volume, 0.0..=1.0).show_value(true))
                .changed()
            {
                dirty = true;
            }
        });

        ui.add_space(8.0);
        let visible_indices: Vec<usize> = app
            .soundboard
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                app.soundboard_category_filter
                    .map_or(true, |cat| c.category == cat)
            })
            .map(|(i, _)| i)
            .collect();

        if visible_indices.is_empty() {
            egui::Frame::new()
                .fill(p.bg_base)
                .stroke(Stroke::new(p.border_w, p.border))
                .corner_radius(p.ctrl_radius)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(bold("No sound pads in this category", 12.5, p.text_muted));
                        ui.label(
                            RichText::new("Click + Add Clip (.mp3 / .wav / .ogg) or right-click audio in Chrome -> Send to Soundboard.")
                                .size(11.5)
                                .color(p.text_dim),
                        );
                    });
                });
        } else {
            // Color-coded Tactile Pad Grid
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for &i in &visible_indices {
                    let clip = &app.soundboard.clips[i];
                    let cd_left = app.sound_cooldown_remaining(&clip.id);
                    let pad_col = parse_hex_color(if clip.color.trim().is_empty() {
                        clip.category.default_color()
                    } else {
                        clip.color.as_str()
                    });
                    let lbl = if cd_left > 0 {
                        format!("{} ({}s)", clip.name, cd_left)
                    } else if !clip.hotkey.is_empty() {
                        format!("{}\n[{}]", clip.name, clip.hotkey)
                    } else if !clip.command.is_empty() {
                        format!("{}\n{}", clip.name, clip.command)
                    } else {
                        clip.name.clone()
                    };
                    let fill = if cd_left > 0 {
                        p.bg_base
                    } else {
                        Color32::from_rgba_unmultiplied(pad_col.r(), pad_col.g(), pad_col.b(), 34)
                    };
                    let stroke = Stroke::new(
                        if cd_left > 0 { 1.0_f32 } else { 1.5_f32 },
                        if cd_left > 0 { p.border } else { pad_col },
                    );
                    let btn = egui::Button::new(
                        RichText::new(lbl)
                            .font(bold_font(12.0))
                            .color(if cd_left > 0 { p.text_dim } else { p.text_primary }),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(p.card_radius)
                    .min_size(vec2(112.0, 44.0));
                    if ui
                        .add(btn)
                        .on_hover_text(format!("{} pad · Click to play", clip.category.label()))
                        .clicked()
                    {
                        play_idx = Some(i);
                    }
                }
            });

            ui.add_space(10.0);
            ui.collapsing(bold("Edit Pads (soundboard.toml)", 11.5, p.text_muted), |ui| {
                for (i, clip) in app.soundboard.clips.iter_mut().enumerate() {
                    egui::Frame::new()
                        .fill(p.bg_base)
                        .stroke(Stroke::new(p.border_w, p.border))
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                                dirty |= ui.add(egui::TextEdit::singleline(&mut clip.name).desired_width(96.0).hint_text("Name")).changed();
                                egui::ComboBox::from_id_salt(("sb_cat", i))
                                    .selected_text(clip.category.label())
                                    .width(74.0)
                                    .show_ui(ui, |ui| {
                                        for c in SoundCategory::all() {
                                            if ui.selectable_value(&mut clip.category, c, c.label()).changed() {
                                                clip.color = c.default_color().into();
                                                dirty = true;
                                            }
                                        }
                                    });
                                let mut c32 = parse_hex_color(&clip.color);
                                if ui.color_edit_button_srgba(&mut c32).changed() {
                                    clip.color = format!("#{:02X}{:02X}{:02X}", c32.r(), c32.g(), c32.b());
                                    dirty = true;
                                }
                                if tool_button(ui, if clip.path.is_empty() { "Pick Audio" } else { "File" }, !clip.path.is_empty())
                                    .on_hover_text(&clip.path)
                                    .clicked()
                                {
                                    pick_file_for = Some(i);
                                }
                                dirty |= ui.add(egui::TextEdit::singleline(&mut clip.command).desired_width(68.0).hint_text("!cmd")).changed();
                                dirty |= ui.add(egui::TextEdit::singleline(&mut clip.hotkey).desired_width(48.0).hint_text("F11")).changed();
                                dirty |= ui.add(egui::DragValue::new(&mut clip.cooldown_secs).range(0..=300).suffix("s")).changed();
                                dirty |= ui.checkbox(&mut clip.show_toast, "Toast").changed();
                                if icons::icon_button_tinted(ui, Icon::CloseX, 20.0, p.text_muted, LIVE_RED, "Delete pad").clicked() {
                                    remove_idx = Some(i);
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });
        }
    });

    if add_new {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Audio Clips", &["mp3", "wav", "ogg"])
            .pick_file()
        {
            let name = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Blerp")
                .to_string();
            let id = app.soundboard.next_clip_id();
            let cat = app.soundboard_category_filter.unwrap_or(SoundCategory::Memes);
            app.soundboard.clips.push(SoundClip {
                id,
                name,
                path: file.to_string_lossy().to_string(),
                category: cat,
                color: cat.default_color().into(),
                volume: 0.85,
                cooldown_secs: 10,
                command: String::new(),
                hotkey: String::new(),
                show_toast: true,
            });
            dirty = true;
        }
    }
    if let Some(i) = pick_file_for {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Audio Clips", &["mp3", "wav", "ogg"])
            .pick_file()
        {
            if let Some(c) = app.soundboard.clips.get_mut(i) {
                c.path = file.to_string_lossy().to_string();
                dirty = true;
            }
        }
    }
    if let Some(i) = play_idx {
        app.play_sound_clip_idx(i, Some("Streamer".into()));
    }
    if let Some(i) = remove_idx {
        app.soundboard.clips.remove(i);
        dirty = true;
    }
    if dirty {
        app.save_soundboard();
    }
}
