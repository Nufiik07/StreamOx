//! Kick / Twitch-style searchable Live & Scene Category Picker popover.
//! Features instant live search, curated tabs (`IRL & Lifestyle`, `Top Games`, `Creative & Tech`, `Recent`),
//! live Twitch Helix `/helix/search/categories` lookup when authenticated, and free-text custom entry.

use crate::app::StreamOxApp;
use crate::icons;
use crate::theme::*;
use egui::{vec2, RichText};
use streamox_core::{filter_categories, CategoryGroupTab};

/// Renders a prominent 1-click `Category ▾` button that opens the searchable Category Picker popover.
/// Returns `Some(chosen_category)` when the user picks or enters a category.
pub fn show_category_picker_button(
    app: &mut StreamOxApp,
    ui: &mut egui::Ui,
    id_salt: &str,
    current_label: &str,
    allow_keep_current: bool,
    height: f32,
) -> Option<Option<String>> {
    let pid = ui.make_persistent_id(id_salt);
    let shown = if current_label.trim().is_empty() {
        "Category".to_string()
    } else {
        format!(
            "Cat: {}",
            current_label.chars().take(18).collect::<String>()
        )
    };
    let resp = icons::dropdown_button(ui, &shown, height, !current_label.trim().is_empty(), false)
        .on_hover_text("Search & switch Stream Category (Kick / Twitch style)");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }

    let mut picked: Option<Option<String>> = None;
    let p = palette();
    egui::popup_below_widget(
        ui,
        pid,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(316.0);
            ui.set_max_width(340.0);
            section_label(ui, "SEARCH STREAM CATEGORY");
            ui.add_space(4.0);

            // Search input + optional Twitch Helix live lookup button
            ui.horizontal(|ui| {
                let sw = if app.config.has_helix_credentials() { 206.0 } else { 296.0 };
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut app.cat_search_query)
                        .hint_text("Search games, IRL, or type custom...")
                        .desired_width(sw),
                );
                if edit.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !app.cat_search_query.trim().is_empty()
                {
                    picked = Some(Some(app.cat_search_query.trim().to_string()));
                    ui.memory_mut(|m| m.close_popup());
                }
                if app.config.has_helix_credentials() {
                    if tool_button(ui, "Twitch", app.cat_helix_loading)
                        .on_hover_text("Search live Twitch Helix categories")
                        .clicked()
                    {
                        app.trigger_helix_category_search();
                    }
                }
            });

            ui.add_space(5.0);
            // Curated quick tabs
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for tab in CategoryGroupTab::all() {
                    if tool_button(ui, tab.label(), app.cat_picker_tab == tab).clicked() {
                        app.cat_picker_tab = tab;
                    }
                }
            });

            ui.add_space(6.0);
            let mut results = filter_categories(
                app.cat_picker_tab,
                &app.cat_search_query,
                &app.config.recent_categories,
            );
            // Append live Helix search results if available
            let helix_res = app.cat_helix_results.lock().unwrap().clone();
            for hr in helix_res {
                if !results.iter().any(|r| r.eq_ignore_ascii_case(&hr)) {
                    results.push(hr);
                }
            }

            egui::ScrollArea::vertical()
                .id_salt((id_salt, "scroll"))
                .max_height(196.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    if allow_keep_current {
                        if ui
                            .selectable_label(current_label.is_empty(), "(Keep current category)")
                            .clicked()
                        {
                            picked = Some(None);
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                    let q_trim = app.cat_search_query.trim().to_string();
                    if !q_trim.is_empty() && !results.iter().any(|r| r.eq_ignore_ascii_case(&q_trim)) {
                        if cta_button(
                            ui,
                            &format!("Use custom: \"{q_trim}\""),
                            ACCENT,
                            ACCENT_TEXT,
                            vec2(ui.available_width(), 26.0),
                        )
                        .clicked()
                        {
                            picked = Some(Some(q_trim));
                            ui.memory_mut(|m| m.close_popup());
                        }
                        ui.add_space(2.0);
                    }
                    if results.is_empty() {
                        ui.label(
                            RichText::new("No curated matches — press Enter to use custom category.")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                    } else {
                        for cat in results {
                            let active = current_label.eq_ignore_ascii_case(&cat);
                            if ui.selectable_label(active, &cat).clicked() {
                                picked = Some(Some(cat));
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                    }
                });
        },
    );
    picked
}
