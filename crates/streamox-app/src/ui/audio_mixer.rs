//! Pro Broadcast Audio Mixer: Edge-to-edge matte graphite console with real WASAPI
//! segmented green -> amber -> red dB meters (-60 to 0 dB), crisp faders, compact
//! Mute + VOD + Gear DSP popovers on one tight row, plus optional Vertical Stereo dB console.

use crate::app::StreamOxApp;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Order, Rect,
    RichText, Sense, Stroke, StrokeKind, TextWrapMode,
};
use streamox_core::AudioMonitorMode;
use streamox_engine::{discover_audio_app_channels, supports_process_loopback, vod_excluded_count};

pub(crate) fn gain_pct_to_db(pct: f32) -> f32 {
    if pct <= 0.5 {
        -60.0
    } else {
        (20.0 * (pct / 100.0).log10()).clamp(-60.0, 6.0)
    }
}

/// Returns the localized display label for the 2 built-in OS global channels (`Mic/Aux`, `Desktop Audio`),
/// preserving custom user labels on per-app channels verbatim.
fn channel_display_label(ch: &streamox_core::AudioChannelConfig, lang: streamox_core::AppLanguage) -> &str {
    if ch.id == "mic" && (ch.label == "Mic/Aux" || ch.label == "Microphone") {
        tr(lang, "mic_aux")
    } else if ch.id == "desktop" && (ch.label == "Desktop Audio" || ch.label == "Game Audio") {
        tr(lang, "desktop_audio")
    } else {
        &ch.label
    }
}

/// Paints a broadcast-grade horizontal segmented dB meter (-60 to 0 dB) with green -> amber -> red
/// LED segments, peak-hold tick, and subtle scale ticks.
pub(crate) fn paint_horizontal_broadcast_meter(
    painter: &egui::Painter,
    rect: Rect,
    level: f32,
    peak: f32,
    muted: bool,
    p: &ThemePalette,
) {
    let meter_h = 8.0;
    let bar_rect = Rect::from_min_size(pos2(rect.left(), rect.top() + 2.0), vec2(rect.width(), meter_h));
    painter.rect_filled(bar_rect, CornerRadius::same(2), p.bg_base);

    let segs = 28usize;
    let gap = 1.5;
    let seg_w = ((bar_rect.width() - 2.0 - gap * (segs as f32 - 1.0)) / segs as f32).max(1.5);
    let lit = if muted { 0 } else { (level.clamp(0.0, 1.0) * segs as f32).round() as usize };

    for i in 0..segs {
        let norm = (i + 1) as f32 / segs as f32;
        let active_col = if norm > 0.86 {
            LIVE_RED
        } else if norm > 0.66 {
            AMBER
        } else {
            EMERALD
        };
        let col = if i < lit {
            active_col
        } else {
            Color32::from_rgb(0x1C, 0x1C, 0x24)
        };
        let x = bar_rect.left() + 1.0 + i as f32 * (seg_w + gap);
        let sr = Rect::from_min_size(pos2(x, bar_rect.top() + 1.0), vec2(seg_w, meter_h - 2.0));
        painter.rect_filled(sr, CornerRadius::ZERO, col);
    }

    // Crisp peak-hold tick
    if !muted && peak > 0.02 {
        let px = bar_rect.left() + 1.0 + peak.clamp(0.0, 1.0) * (bar_rect.width() - 2.0);
        let pcol = if peak > 0.86 {
            LIVE_RED
        } else if peak > 0.66 {
            AMBER
        } else {
            TEXT_PRIMARY
        };
        painter.vline(px, (bar_rect.top() + 0.5)..=(bar_rect.bottom() - 0.5), Stroke::new(1.5_f32, pcol));
    }

    // Subtle dB scale markings below bar (-60, -40, -24, -12, 0)
    let tick_y = bar_rect.bottom() + 2.0;
    for (frac, lbl) in [(0.0, "-60"), (0.33, "-40"), (0.60, "-24"), (0.80, "-12"), (1.0, "0")] {
        let tx = bar_rect.left() + frac * bar_rect.width();
        let align = if frac <= 0.01 {
            Align2::LEFT_TOP
        } else if frac >= 0.99 {
            Align2::RIGHT_TOP
        } else {
            Align2::CENTER_TOP
        };
        painter.text(pos2(tx, tick_y), align, lbl, FontId::monospace(8.0), p.text_dim);
    }
}

pub(crate) fn paint_vertical_stereo_vu(
    painter: &egui::Painter,
    rect: Rect,
    left_lvl: f32,
    right_lvl: f32,
    peak_lvl: f32,
    p: &ThemePalette,
) {
    let scale_w = 24.0;
    let meter_area = Rect::from_min_max(pos2(rect.left() + scale_w, rect.top()), rect.max);
    let col_gap = 3.0;
    let col_w = ((meter_area.width() - col_gap) * 0.5).max(6.0);

    for (frac, lbl) in [(0.0, "0"), (0.22, "-12"), (0.46, "-24"), (0.72, "-40"), (0.98, "-60")] {
        let y = rect.top() + frac * rect.height();
        painter.text(
            pos2(rect.left() + scale_w - 4.0, y),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::monospace(8.5),
            p.text_dim,
        );
        painter.hline((rect.left() + scale_w - 2.0)..=rect.right(), y, Stroke::new(0.6_f32, p.border));
    }

    for (ci, lvl) in [left_lvl, right_lvl].iter().enumerate() {
        let x0 = meter_area.left() + ci as f32 * (col_w + col_gap);
        let col_r = Rect::from_min_size(pos2(x0, meter_area.top()), vec2(col_w, meter_area.height()));
        painter.rect_filled(col_r, CornerRadius::same(2), p.bg_base);

        let segs = 20usize;
        let seg_h = col_r.height() / segs as f32;
        let lit = (*lvl * segs as f32).round() as usize;
        for s_i in 0..lit.min(segs) {
            let norm = (s_i + 1) as f32 / segs as f32;
            let col = if norm > 0.85 {
                LIVE_RED
            } else if norm > 0.65 {
                AMBER
            } else {
                EMERALD
            };
            let sy = col_r.bottom() - (s_i + 1) as f32 * seg_h;
            let sr = Rect::from_min_size(
                pos2(col_r.left() + 1.0, sy + 0.6),
                vec2((col_w - 2.0).max(2.0), (seg_h - 1.4).max(1.5)),
            );
            painter.rect_filled(sr, CornerRadius::ZERO, col);
        }

        if peak_lvl > 0.02 {
            let py = col_r.bottom() - peak_lvl.clamp(0.0, 1.0) * col_r.height();
            let pcol = if peak_lvl > 0.85 {
                LIVE_RED
            } else if peak_lvl > 0.65 {
                AMBER
            } else {
                TEXT_PRIMARY
            };
            painter.hline((col_r.left() + 1.0)..=(col_r.right() - 1.0), py, Stroke::new(1.5_f32, pcol));
        }
        painter.rect_stroke(col_r, CornerRadius::same(2), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
    }
}

/// Exact OBS Studio 32 dual-bar Stereo (L + R) segmented vertical VU meter
/// with tiny readable dB scale ticks (`0, -6, -12, -18, -24, -30, -36, -42, -48, -54, -60`).
pub(crate) fn paint_obs32_stereo_vu(
    painter: &egui::Painter,
    rect: Rect,
    left_lvl: f32,
    right_lvl: f32,
    peak_lvl: f32,
    muted: bool,
) {
    let bars_w = 11.0;
    let bar_gap = 1.5;
    let bar_w = (bars_w - bar_gap) * 0.5;
    let track_bg = Color32::from_rgb(0x14, 0x16, 0x1C);
    let seg_off_green = Color32::from_rgb(0x1B, 0x33, 0x26);
    let seg_off_amber = Color32::from_rgb(0x38, 0x30, 0x18);
    let seg_off_red = Color32::from_rgb(0x3B, 0x1C, 0x22);
    let green_on = Color32::from_rgb(0x22, 0xC5, 0x5E);
    let yellow_on = Color32::from_rgb(0xEA, 0xB3, 0x08);
    let red_on = LIVE_RED;

    // Dual L + R segmented stereo bars on left side of `rect`
    for (ci, lvl) in [left_lvl, right_lvl].iter().enumerate() {
        let x0 = rect.left() + ci as f32 * (bar_w + bar_gap);
        let col_r = Rect::from_min_size(pos2(x0, rect.top()), vec2(bar_w, rect.height()));
        painter.rect_filled(col_r, CornerRadius::same(1), track_bg);

        let segs = 22usize;
        let seg_h = col_r.height() / segs as f32;
        let lit = if muted {
            0
        } else {
            (lvl.clamp(0.0, 1.0) * segs as f32).round() as usize
        };

        for s_i in 0..segs {
            let norm = (s_i + 1) as f32 / segs as f32;
            let col = if s_i < lit {
                if norm > 0.85 {
                    red_on
                } else if norm > 0.65 {
                    yellow_on
                } else {
                    green_on
                }
            } else if norm > 0.85 {
                seg_off_red
            } else if norm > 0.65 {
                seg_off_amber
            } else {
                seg_off_green
            };
            let sy = col_r.bottom() - (s_i + 1) as f32 * seg_h;
            let sr = Rect::from_min_size(
                pos2(col_r.left() + 0.5, sy + 0.5),
                vec2((bar_w - 1.0).max(2.0), (seg_h - 1.2).max(1.2)),
            );
            painter.rect_filled(sr, CornerRadius::ZERO, col);
        }

        if !muted && peak_lvl > 0.02 {
            let py = col_r.bottom() - peak_lvl.clamp(0.0, 1.0) * col_r.height();
            let pcol = if peak_lvl > 0.85 {
                red_on
            } else if peak_lvl > 0.65 {
                yellow_on
            } else {
                Color32::WHITE
            };
            painter.hline(col_r.left()..=col_r.right(), py, Stroke::new(1.2_f32, pcol));
        }
    }

    // Crisp 6 dB scale ticks (0, -6, -12, -18, -24, -30, -36, -42, -48, -54, -60) right next to L+R bars
    let tick_x0 = rect.left() + bars_w + 2.0;
    let tick_x1 = tick_x0 + 2.5;
    let lbl_x = tick_x1 + 2.0;
    let tick_col = Color32::from_rgb(0x6C, 0x72, 0x82);
    let ticks: [(f32, &str); 11] = [
        (0.0, "0"),
        (0.1, "-6"),
        (0.2, "-12"),
        (0.3, "-18"),
        (0.4, "-24"),
        (0.5, "-30"),
        (0.6, "-36"),
        (0.7, "-42"),
        (0.8, "-48"),
        (0.9, "-54"),
        (1.0, "-60"),
    ];
    let min_step_px = rect.height() / 10.0;
    for (idx, (frac, lbl)) in ticks.iter().enumerate() {
        let y = rect.top() + 3.0 + frac * (rect.height() - 6.0).max(1.0);
        painter.hline(tick_x0..=tick_x1, y, Stroke::new(0.8_f32, tick_col));
        // If height is tight (< 85px), keep every tick line and render all labels when >= 84px or even ticks if ultra-compact
        if min_step_px >= 7.8 || idx % 2 == 0 {
            painter.text(
                pos2(lbl_x, y),
                Align2::LEFT_CENTER,
                *lbl,
                FontId::monospace(7.2),
                tick_col,
            );
        }
    }
}

/// Exact OBS Studio 32 Vertical Stereo Audio Mixer dock body (`~64px` compact columns + `0 skrytých` / `Možnosti ▾` footer).
pub(crate) fn show_obs32_vertical_mixer(
    app: &mut StreamOxApp,
    ui: &mut egui::Ui,
    bw: f32,
    bh: f32,
) {
    let p = palette();
    let lang = app.config.language;
    let mut dirty = false;
    let mut dsp_dirty = false;
    let mut scan_apps = false;
    let mut open_advanced = false;
    let feedback_guarded = app.audio_engine.meters_snapshot().diagnostic.desktop_feedback_guarded;
    let footer_h = 22.0;
    let body_h = (bh - footer_h).max(100.0);

    ui.allocate_ui_with_layout(vec2(bw, body_h), Layout::top_down(Align::Min), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("obs32_vert_mixer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                        let is_mic = ch.id == "mic";
                        if is_mic {
                            ch.muted = app.config.mic_muted;
                        }
                        let rm = app.audio_engine.strip_meter(&ch.id, ch.muted, ch.gain_pct);
                        let db = gain_pct_to_db(ch.gain_pct);

                        let col_w = 76.0;
                        let col_rect = ui.allocate_space(vec2(col_w, body_h)).1;
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(col_rect.shrink2(vec2(5.0, 4.0)))
                                .layout(Layout::top_down(Align::Min)),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let inner_w = (col_w - 10.0).max(56.0);

                                // 1. Full-width #2A52BE `Globálne` pill tag
                                let (tag_r, _) = ui.allocate_exact_size(vec2(inner_w, 14.0), Sense::hover());
                                ui.painter().rect_filled(tag_r, CornerRadius::same(2), YAMI_COBALT);
                                ui.painter().text(
                                    tag_r.center(),
                                    Align2::CENTER_CENTER,
                                    tr(lang, "global_tag"),
                                    bold_font(8.8),
                                    Color32::WHITE,
                                );

                                // 2. Channel name cleanly truncated with ellipsis BEFORE the ▾ caret + 0.0 dB readout below
                                let ch_disp = channel_display_label(ch, lang).to_string();
                                let name_pid = ui.make_persistent_id(("obs32_ch_name_pop", idx));
                                let (nr, nresp) = ui.allocate_exact_size(vec2(inner_w, 15.0), Sense::click());
                                if nresp.hovered() {
                                    ui.painter().rect_filled(nr, CornerRadius::same(2), YAMI_HOVER);
                                }
                                let caret_r = Rect::from_center_size(pos2(nr.right() - 4.5, nr.center().y), vec2(7.0, 7.0));
                                icons::paint_icon(ui.painter(), caret_r, Icon::ChevronDown, p.text_muted);

                                let lbl_max_w = (inner_w - 14.0).max(16.0);
                                let lbl_font = FontId::proportional(10.5);
                                let mut display_lbl = ch_disp.clone();
                                if ui.painter().layout_no_wrap(display_lbl.clone(), lbl_font.clone(), p.text_primary).size().x > lbl_max_w {
                                    let mut chars: Vec<char> = ch_disp.chars().collect();
                                    while !chars.is_empty() {
                                        chars.pop();
                                        let mut cand: String = chars.iter().collect();
                                        while cand.ends_with(' ') {
                                            cand.pop();
                                        }
                                        cand.push('…');
                                        if ui.painter().layout_no_wrap(cand.clone(), lbl_font.clone(), p.text_primary).size().x <= lbl_max_w {
                                            display_lbl = cand;
                                            break;
                                        }
                                    }
                                }
                                let lbl_clip = Rect::from_min_max(nr.min, pos2(nr.right() - 12.0, nr.bottom()));
                                ui.painter().with_clip_rect(lbl_clip).text(
                                    pos2(nr.left() + 1.0, nr.center().y),
                                    Align2::LEFT_CENTER,
                                    &display_lbl,
                                    lbl_font,
                                    p.text_primary,
                                );
                                let nresp = nresp.on_hover_text(&ch_disp);
                                if nresp.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(name_pid));
                                }
                                egui::popup_above_or_below_widget(
                                    ui,
                                    name_pid,
                                    &nresp,
                                    egui::AboveOrBelow::Above,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        ui.set_min_width(170.0);
                                        ui.label(bold(&ch_disp, 11.5, p.text_primary));
                                        ui.separator();
                                        if ui.button("Reset Gain (0.0 dB)").clicked() {
                                            ch.gain_pct = 100.0;
                                            dirty = true;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                        if ui.checkbox(&mut ch.vod_track, "Twitch VOD Track").changed() {
                                            dirty = true;
                                        }
                                    },
                                );

                                ui.label(
                                    RichText::new(if ch.muted {
                                        "-inf dB".to_string()
                                    } else {
                                        format!("{db:.1} dB")
                                    })
                                    .monospace()
                                    .size(9.0)
                                    .color(if ch.muted { LIVE_RED } else { p.text_muted }),
                                );

                                // 3. Qt-style Vertical Fader right next to Stereo L+R segmented VU meter + 0..-60 ticks
                                let meter_h = (body_h - 78.0).clamp(64.0, 108.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if vertical_obs_fader(ui, &mut ch.gain_pct, 0.0, 150.0, meter_h).changed() {
                                        dirty = true;
                                    }
                                    let (mrect, _) = ui.allocate_exact_size(vec2(44.0, meter_h), Sense::hover());
                                    paint_obs32_stereo_vu(
                                        ui.painter(),
                                        mrect,
                                        rm.rms_l_norm,
                                        rm.rms_r_norm,
                                        rm.peak_norm,
                                        ch.muted,
                                    );
                                });

                                // 4. Bottom icon row: Mute + 1-click Headphones Monitor toggle + compact Gear/options
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let ch_icon = match (is_mic, ch.muted) {
                                        (true, true) => Icon::MicMuted,
                                        (true, false) => Icon::Mic,
                                        (false, true) => Icon::SpeakerMuted,
                                        (false, false) => Icon::Speaker,
                                    };
                                    if icons::icon_button_tinted(
                                        ui,
                                        ch_icon,
                                        18.0,
                                        if ch.muted { LIVE_RED } else { p.text_muted },
                                        if ch.muted { LIVE_RED } else { p.text_primary },
                                        if ch.muted { "Unmute" } else { "Mute" },
                                    )
                                    .clicked()
                                    {
                                        ch.muted = !ch.muted;
                                        if is_mic {
                                            app.config.mic_muted = ch.muted;
                                        }
                                        dirty = true;
                                    }

                                    let mon_on = ch.monitor_mode.sends_to_monitor();
                                    let is_desk_guard = ch.id == "desktop" && mon_on && feedback_guarded;
                                    let mon_col = if is_desk_guard {
                                        AMBER
                                    } else if mon_on {
                                        p.accent
                                    } else {
                                        p.text_muted
                                    };
                                    let mon_tip = if is_desk_guard {
                                        format!(
                                            "{} — {}",
                                            tr(lang, ch.monitor_mode.i18n_key()),
                                            tr(lang, "monitor_feedback_guard")
                                        )
                                    } else {
                                        tr(lang, ch.monitor_mode.i18n_key()).to_string()
                                    };
                                    if icons::icon_button_tinted(
                                        ui,
                                        Icon::Headphones,
                                        18.0,
                                        mon_col,
                                        if mon_on { mon_col } else { p.text_primary },
                                        &mon_tip,
                                    )
                                    .clicked()
                                    {
                                        ch.monitor_mode = ch.monitor_mode.toggle_quick();
                                        if is_mic {
                                            app.config.mic_monitor_enabled = ch.monitor_mode.sends_to_monitor();
                                        }
                                        dirty = true;
                                    }

                                    let gpid = ui.make_persistent_id(("obs32_mix_gear", idx));
                                    let gresp = icons::icon_button(ui, Icon::SettingsGear, 18.0, false, "Audio properties & DSP");
                                    if gresp.clicked() {
                                        ui.memory_mut(|m| m.toggle_popup(gpid));
                                    }
                                    egui::popup_above_or_below_widget(
                                        ui,
                                        gpid,
                                        &gresp,
                                        egui::AboveOrBelow::Above,
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                        |ui| {
                                            ui.set_min_width(210.0);
                                            if is_mic {
                                                dsp_dirty |= ui.checkbox(&mut app.config.mic_ai_noise_cancel, "RNNoise AI Noise Cancel").changed();
                                                dsp_dirty |= ui.checkbox(&mut app.config.mic_auto_ducking, "Auto-Ducking").changed();
                                                dsp_dirty |= ui.checkbox(&mut app.config.mic_limiter_enabled, "Limiter (-1 dB)").changed();
                                            }
                                            ui.label(RichText::new(tr(lang, "audio_monitoring")).size(10.5).color(p.text_muted));
                                            for mode in AudioMonitorMode::ALL {
                                                if ui.selectable_value(&mut ch.monitor_mode, mode, tr(lang, mode.i18n_key())).clicked() {
                                                    if is_mic {
                                                        app.config.mic_monitor_enabled = ch.monitor_mode.sends_to_monitor();
                                                    }
                                                    dsp_dirty = true;
                                                }
                                            }
                                            ui.separator();
                                            dsp_dirty |= ui.checkbox(&mut ch.vod_track, "Twitch VOD Track").changed();
                                            if ui.button(tr(lang, "advanced_audio_properties")).clicked() {
                                                open_advanced = true;
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                            if ui.button("Reset Gain (0.0 dB)").clicked() {
                                                ch.gain_pct = 100.0;
                                                dsp_dirty = true;
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                        },
                                    );
                                });
                            },
                        );

                        // Subtle 1px vertical separator between mixer columns
                        ui.painter().vline(
                            col_rect.right() - 0.5,
                            (col_rect.top() + 4.0)..=(col_rect.bottom() - 4.0),
                            Stroke::new(1.0_f32, YAMI_BORDER),
                        );
                    }
                });
            });
    });

    // Bottom mixer footer strip: left-aligned `0 skrytých` | right-aligned settings + `Možnosti ▾`
    let ftr_r = ui.allocate_space(vec2(bw, footer_h)).1;
    ui.painter().rect_filled(ftr_r, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, YAMI_HEADER);
    ui.painter().hline(ftr_r.left()..=ftr_r.right(), ftr_r.top() + 0.5, Stroke::new(1.0_f32, YAMI_BORDER));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(ftr_r.shrink2(vec2(6.0, 1.0)))
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let hidden_cnt = app.config.audio_channels.iter().filter(|c| c.muted).count();
            ui.label(
                RichText::new(format!("{hidden_cnt} {}", tr(lang, "hidden_count")))
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let opt_pid = ui.make_persistent_id("obs32_mixer_opts_pop");
                let opt_resp = icons::dropdown_button(ui, tr(lang, "options"), 18.0, false, false);
                if opt_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(opt_pid));
                }
                egui::popup_above_or_below_widget(
                    ui,
                    opt_pid,
                    &opt_resp,
                    egui::AboveOrBelow::Above,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(210.0);
                        if ui.button(tr(lang, "advanced_audio_properties")).clicked() {
                            open_advanced = true;
                            ui.memory_mut(|m| m.close_popup());
                        }
                        if ui.button("Scan Running Audio Apps").clicked() {
                            scan_apps = true;
                            ui.memory_mut(|m| m.close_popup());
                        }
                        if ui.checkbox(&mut app.config.vod_track_enabled, "Twitch VOD Track 2").changed() {
                            dirty = true;
                        }
                        ui.separator();
                        if ui.button(tr(lang, "settings")).clicked() {
                            app.open_settings_tab(crate::app::SettingsTab::Audio);
                            ui.memory_mut(|m| m.close_popup());
                        }
                    },
                );
                if icons::icon_button(ui, Icon::SettingsGear, 18.0, false, tr(lang, "advanced_audio_properties")).clicked() {
                    open_advanced = true;
                }
            });
        },
    );

    if open_advanced {
        app.advanced_audio_open = true;
    }

    if scan_apps {
        let found = discover_audio_app_channels(&app.config.audio_channels);
        let n = found.len();
        app.config.audio_channels.extend(found);
        if n > 0 {
            dirty = true;
            app.bus.system(format!("Audio Mixer discovered {n} running audio app(s)"));
        }
    }
    if dirty || dsp_dirty {
        app.audio_engine.sync_from_config(&app.config);
        app.save_config_quiet();
    }
}

pub fn show_card(app: &mut StreamOxApp, ui: &mut egui::Ui) {
    let p = palette();
    let lang = app.config.language;
    let excluded = vod_excluded_count(&app.config.audio_channels);
    let meters_snap = app.audio_engine.meters_snapshot();
    let diag = meters_snap.diagnostic;
    let mut dirty = false;
    let mut scan_apps = false;
    let mut run_mic_test = false;
    let mut open_advanced = false;
    let mut remove_idx: Option<usize> = None;
    let feedback_guarded = diag.desktop_feedback_guarded;

    // Flat docked matte graphite panel (zero box-in-box borders)
    egui::Frame::new()
        .fill(p.bg_elevated)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Compact 1-row mixer header
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(bold(tr(lang, "audio_mixer").to_uppercase(), 10.5, p.text_muted));

                if supports_process_loopback() {
                    let live_dot = if diag.mic_stream_active || diag.desktop_stream_active {
                        EMERALD
                    } else {
                        p.text_dim
                    };
                    let (dr, _) = ui.allocate_exact_size(vec2(5.5, 5.5), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 2.5, live_dot);
                    ui.label(RichText::new("WASAPI").monospace().size(10.0).color(p.text_dim));
                }
                if app.config.vod_track_enabled {
                    ui.label(RichText::new(format!("VOD Shield ({excluded})")).monospace().size(10.0).color(p.text_muted));
                }
                let diag_col = if diag.testing {
                    p.accent_hover
                } else if diag.signal_ok {
                    p.text_muted
                } else {
                    AMBER
                };
                ui.add(egui::Label::new(RichText::new(&diag.status_text).size(10.0).color(diag_col)).truncate());

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if ghost_toggle(
                        ui,
                        if app.config.mixer_vertical_meters { "Vertical" } else { "Horizontal" },
                        app.config.mixer_vertical_meters,
                    )
                    .on_hover_text("Toggle Compact Broadcast Strips vs. Vertical Stereo dB Console")
                    .clicked()
                    {
                        app.config.mixer_vertical_meters = !app.config.mixer_vertical_meters;
                        dirty = true;
                    }
                    if ghost_button(ui, "Scan Apps", false)
                        .on_hover_text("Discover running audio apps (Spotify, Discord, games)")
                        .clicked()
                    {
                        scan_apps = true;
                    }
                    if ghost_button(ui, tr(lang, "audio_monitoring"), false)
                        .on_hover_text(tr(lang, "advanced_audio_properties"))
                        .clicked()
                    {
                        open_advanced = true;
                    }
                    if ghost_toggle(ui, "VOD Track", app.config.vod_track_enabled)
                        .on_hover_text("Twitch VOD Track 2 separation (excludes unchecked apps from VODs)")
                        .clicked()
                    {
                        app.config.vod_track_enabled = !app.config.vod_track_enabled;
                        dirty = true;
                    }
                    if ghost_button(
                        ui,
                        if diag.testing { "Testing..." } else { "Test Mic" },
                        diag.testing,
                    )
                    .on_hover_text("Run a 3-second real WASAPI microphone signal check")
                    .clicked()
                    {
                        run_mic_test = true;
                    }
                });
            });

            // Crisp 1px hairline under header
            ui.add_space(4.0);
            let hy = ui.cursor().top();
            let xr = ui.max_rect().x_range();
            ui.painter().hline((xr.min - 10.0)..=(xr.max + 10.0), hy, Stroke::new(1.0_f32, hairline_border(&p)));
            ui.add_space(5.0);

            if app.config.mixer_vertical_meters {
                // Vertical Stereo Broadcast Console
                egui::ScrollArea::horizontal()
                    .id_salt("mixer_vert_scroll")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                                let is_mic = ch.id == "mic";
                                if is_mic {
                                    ch.muted = app.config.mic_muted;
                                }
                                let rm = app.audio_engine.strip_meter(&ch.id, ch.muted, ch.gain_pct);
                                let db = gain_pct_to_db(ch.gain_pct);

                                let ch_disp = channel_display_label(ch, lang).to_string();
                                let is_removable = ch.id != "mic" && ch.id != "desktop";
                                ui.allocate_ui(vec2(106.0, 152.0), |ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(bold(&ch_disp, 11.5, p.text_primary))
                                                    .wrap_mode(TextWrapMode::Truncate),
                                            );
                                            if is_removable {
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if icons::icon_button_tinted(
                                                        ui,
                                                        Icon::CloseX,
                                                        16.0,
                                                        p.text_dim,
                                                        LIVE_RED,
                                                        "Remove strip",
                                                    )
                                                    .clicked()
                                                    {
                                                        remove_idx = Some(idx);
                                                    }
                                                });
                                            }
                                        });
                                        ui.label(
                                            RichText::new(if ch.muted {
                                                "-inf dB".to_string()
                                            } else {
                                                format!("{db:+.1} dB")
                                            })
                                            .monospace()
                                            .size(10.0)
                                            .color(if ch.muted { LIVE_RED } else { p.text_muted }),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            let (mrect, _) = ui.allocate_exact_size(vec2(54.0, 86.0), Sense::hover());
                                            paint_vertical_stereo_vu(
                                                ui.painter(),
                                                mrect,
                                                rm.rms_l_norm,
                                                rm.rms_r_norm,
                                                rm.peak_norm,
                                                &p,
                                            );
                                            ui.add_space(4.0);
                                            let slider = egui::Slider::new(&mut ch.gain_pct, 0.0..=150.0)
                                                .vertical()
                                                .show_value(false);
                                            if ui.add_sized(vec2(20.0, 86.0), slider).changed() {
                                                dirty = true;
                                            }
                                        });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let mute_icon = match (is_mic, ch.muted) {
                                                (true, true) => Icon::MicMuted,
                                                (true, false) => Icon::Mic,
                                                (false, true) => Icon::SpeakerMuted,
                                                (false, false) => Icon::Speaker,
                                            };
                                            if icons::icon_button_tinted(
                                                ui,
                                                mute_icon,
                                                22.0,
                                                if ch.muted { LIVE_RED } else { p.text_muted },
                                                if ch.muted { LIVE_RED } else { p.text_primary },
                                                "Mute / Unmute",
                                            )
                                            .clicked()
                                            {
                                                ch.muted = !ch.muted;
                                                if is_mic {
                                                    app.config.mic_muted = ch.muted;
                                                }
                                                dirty = true;
                                            }
                                            let mon_on = ch.monitor_mode.sends_to_monitor();
                                            let is_desk_guard = ch.id == "desktop" && mon_on && feedback_guarded;
                                            let mon_col = if is_desk_guard {
                                                AMBER
                                            } else if mon_on {
                                                p.accent
                                            } else {
                                                p.text_muted
                                            };
                                            let mon_tip = if is_desk_guard {
                                                format!(
                                                    "{} — {}",
                                                    tr(lang, ch.monitor_mode.i18n_key()),
                                                    tr(lang, "monitor_feedback_guard")
                                                )
                                            } else {
                                                tr(lang, ch.monitor_mode.i18n_key()).to_string()
                                            };
                                            if icons::icon_button_tinted(
                                                ui,
                                                Icon::Headphones,
                                                22.0,
                                                mon_col,
                                                if mon_on { mon_col } else { p.text_primary },
                                                &mon_tip,
                                            )
                                            .clicked()
                                            {
                                                ch.monitor_mode = ch.monitor_mode.toggle_quick();
                                                if is_mic {
                                                    app.config.mic_monitor_enabled = ch.monitor_mode.sends_to_monitor();
                                                }
                                                dirty = true;
                                            }
                                            if ghost_toggle(ui, "VOD", ch.vod_track)
                                                .on_hover_text("Include in Twitch VOD Track 2")
                                                .clicked()
                                            {
                                                ch.vod_track = !ch.vod_track;
                                                dirty = true;
                                            }
                                        });
                                    });
                                });

                                // Crisp 1px vertical separator between strips
                                let sep_x = ui.cursor().left() - 4.0;
                                let sr = ui.max_rect();
                                ui.painter().vline(sep_x, sr.top()..=sr.bottom(), Stroke::new(1.0_f32, hairline_border(&p)));
                            }
                        });
                    });
            } else {
                // Default Pro Broadcast Horizontal Strips — clean flat rows, segmented dB meter, tight Mute + VOD + Gear
                let mut open_mic_dsp_dirty = false;
                for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                    let is_mic = ch.id == "mic";
                    if is_mic {
                        ch.muted = app.config.mic_muted;
                    }
                    let rm = app.audio_engine.strip_meter(&ch.id, ch.muted, ch.gain_pct);
                    let level = rm.rms_l_norm.max(rm.rms_r_norm);
                    let peak = rm.peak_norm;
                    let db = gain_pct_to_db(ch.gain_pct);

                    let row_h = 28.0;
                    let row_rect = ui.allocate_space(vec2(ui.available_width(), row_h)).1;
                    if ui.rect_contains_pointer(row_rect) {
                        ui.painter().rect_filled(row_rect, p.ctrl_radius, p.bg_row_hover);
                    }

                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(row_rect.shrink2(vec2(6.0, 2.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            // Channel icon + label
                            let ch_icon = match (is_mic, ch.muted) {
                                (true, true) => Icon::MicMuted,
                                (true, false) => Icon::Mic,
                                (false, true) => Icon::SpeakerMuted,
                                (false, false) => Icon::Speaker,
                            };
                            let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            icons::paint_icon(
                                ui.painter(),
                                ir,
                                ch_icon,
                                if ch.muted { LIVE_RED } else { p.text_muted },
                            );

                            let ch_disp = channel_display_label(ch, lang).to_string();
                            let is_removable = ch.id != "mic" && ch.id != "desktop";
                            ui.allocate_ui(vec2(108.0, 20.0), |ui| {
                                ui.add(
                                    egui::Label::new(bold(
                                        &ch_disp,
                                        12.0,
                                        if ch.muted { p.text_dim } else { p.text_primary },
                                    ))
                                    .wrap_mode(TextWrapMode::Truncate),
                                );
                            });

                            // Segmented green -> amber -> red broadcast dB meter (-60 to 0 dB)
                            let meter_w = (ui.available_width() - 344.0).clamp(96.0, 240.0);
                            let (mrect, _) = ui.allocate_exact_size(vec2(meter_w, 22.0), Sense::hover());
                            paint_horizontal_broadcast_meter(ui.painter(), mrect, level, peak, ch.muted, &p);

                            // Crisp slim broadcast fader (no oversized circle handles)
                            if slim_fader(ui, &mut ch.gain_pct, 0.0, 150.0, 96.0).changed() {
                                dirty = true;
                            }

                            // Tabular dB readout
                            ui.allocate_ui(vec2(52.0, 18.0), |ui| {
                                ui.label(
                                    RichText::new(if ch.muted {
                                        "-inf dB".to_string()
                                    } else {
                                        format!("{db:+.1} dB")
                                    })
                                    .monospace()
                                    .size(10.5)
                                    .color(if ch.muted { LIVE_RED } else { p.text_muted }),
                                );
                            });

                            // Right-aligned compact Mute + VOD + Gear on one tight row
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;

                                // Gear DSP / strip options popover
                                let gear_pid = ui.make_persistent_id(("mixer_gear_pop", idx));
                                let gear_resp = icons::icon_button(
                                    ui,
                                    Icon::SettingsGear,
                                    22.0,
                                    is_mic && (app.config.mic_ai_noise_cancel || app.config.mic_auto_ducking || app.config.mic_limiter_enabled),
                                    if is_mic {
                                        "Mic DSP (RNNoise AI, Auto-Ducking, Limiter -1 dB, Monitor)"
                                    } else {
                                        "Strip options"
                                    },
                                );
                                if gear_resp.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(gear_pid));
                                }
                                egui::popup_above_or_below_widget(
                                    ui,
                                    gear_pid,
                                    &gear_resp,
                                    egui::AboveOrBelow::Above,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        ui.set_min_width(210.0);
                                        if is_mic {
                                            section_label(ui, "PRO MIC DSP");
                                            ui.add_space(4.0);
                                            open_mic_dsp_dirty |= ui
                                                .checkbox(&mut app.config.mic_ai_noise_cancel, "RNNoise AI Noise Cancel")
                                                .changed();
                                            open_mic_dsp_dirty |= ui
                                                .checkbox(&mut app.config.mic_auto_ducking, "Auto-Duck Desktop Audio")
                                                .changed();
                                            if app.config.mic_auto_ducking {
                                                open_mic_dsp_dirty |= ui
                                                    .add(
                                                        egui::Slider::new(&mut app.config.mic_duck_depth_db, -14.0..=-4.0)
                                                            .text("Duck")
                                                            .suffix(" dB"),
                                                    )
                                                    .changed();
                                            }
                                            open_mic_dsp_dirty |= ui
                                                .checkbox(&mut app.config.mic_limiter_enabled, "Peak Limiter (-1 dB)")
                                                .changed();
                                        } else {
                                            section_label(ui, &ch_disp.to_uppercase());
                                            ui.add_space(4.0);
                                            if ui.button("Reset Gain (0.0 dB)").clicked() {
                                                ch.gain_pct = 100.0;
                                                open_mic_dsp_dirty = true;
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                            if is_removable && ui.button("Remove Audio Strip").clicked() {
                                                remove_idx = Some(idx);
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                        }
                                        ui.separator();
                                        ui.label(RichText::new(tr(lang, "audio_monitoring")).size(10.5).color(p.text_muted));
                                        for mode in AudioMonitorMode::ALL {
                                            if ui.selectable_value(&mut ch.monitor_mode, mode, tr(lang, mode.i18n_key())).clicked() {
                                                if is_mic {
                                                    app.config.mic_monitor_enabled = ch.monitor_mode.sends_to_monitor();
                                                }
                                                open_mic_dsp_dirty = true;
                                            }
                                        }
                                        ui.separator();
                                        if ui.button(tr(lang, "advanced_audio_properties")).clicked() {
                                            open_advanced = true;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    },
                                );

                                // 1-Click Headphones Audio Monitor toggle (Off <-> Monitor & Output)
                                let mon_on = ch.monitor_mode.sends_to_monitor();
                                let is_desk_guard = ch.id == "desktop" && mon_on && feedback_guarded;
                                let mon_col = if is_desk_guard {
                                    AMBER
                                } else if mon_on {
                                    p.accent
                                } else {
                                    p.text_muted
                                };
                                let mon_tip = if is_desk_guard {
                                    format!(
                                        "{} — {}",
                                        tr(lang, ch.monitor_mode.i18n_key()),
                                        tr(lang, "monitor_feedback_guard")
                                    )
                                } else {
                                    tr(lang, ch.monitor_mode.i18n_key()).to_string()
                                };
                                if icons::icon_button_tinted(
                                    ui,
                                    Icon::Headphones,
                                    22.0,
                                    mon_col,
                                    if mon_on { mon_col } else { p.text_primary },
                                    &mon_tip,
                                )
                                .clicked()
                                {
                                    ch.monitor_mode = ch.monitor_mode.toggle_quick();
                                    if is_mic {
                                        app.config.mic_monitor_enabled = ch.monitor_mode.sends_to_monitor();
                                    }
                                    dirty = true;
                                }

                                // Compact VOD toggle pill
                                let vod_resp = ghost_toggle(
                                    ui,
                                    if ch.vod_track { "VOD" } else { "NO-VOD" },
                                    !ch.vod_track,
                                )
                                .on_hover_text(if ch.vod_track {
                                    "Included in Twitch VOD (click to protect / exclude from VOD)"
                                } else {
                                    "Excluded from Twitch VOD Track 2 (DMCA safe)"
                                });
                                if vod_resp.clicked() {
                                    ch.vod_track = !ch.vod_track;
                                    dirty = true;
                                }

                                // Compact Mute icon button
                                if icons::icon_button_tinted(
                                    ui,
                                    ch_icon,
                                    22.0,
                                    if ch.muted { LIVE_RED } else { p.text_muted },
                                    if ch.muted { LIVE_RED } else { p.text_primary },
                                    if ch.muted { "Unmute channel" } else { "Mute channel" },
                                )
                                .clicked()
                                {
                                    ch.muted = !ch.muted;
                                    if is_mic {
                                        app.config.mic_muted = ch.muted;
                                    }
                                    dirty = true;
                                }
                            });
                        },
                    );
                }
                if open_mic_dsp_dirty {
                    dirty = true;
                }
            }
        });

    if let Some(idx) = remove_idx {
        app.config.audio_channels.remove(idx);
        dirty = true;
    }
    if scan_apps {
        let found = discover_audio_app_channels(&app.config.audio_channels);
        let n = found.len();
        app.config.audio_channels.extend(found);
        if n > 0 {
            dirty = true;
            app.bus.system(format!("Audio Mixer discovered {n} running audio app(s)"));
        } else {
            app.bus.log("Audio Mixer: no new known audio apps detected");
        }
    }
    if run_mic_test {
        app.audio_engine.start_mic_test();
    }
    if open_advanced {
        app.advanced_audio_open = true;
    }
    if dirty {
        app.audio_engine.sync_from_config(&app.config);
        app.save_config_quiet();
    }
}

/// OBS-parity "Advanced Audio Properties" modal (`Rozšírené vlastnosti zvuku`) with
/// per-channel Volume, Mute, 3-mode `Audio Monitoring` dropdown (`Monitor Off`,
/// `Monitor Only (mute output)`, `Monitor and Output`), VOD Track, and Monitoring Device shortcut.
pub fn show_advanced_audio_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.advanced_audio_open {
        return;
    }

    let p = palette();
    let lang = app.config.language;
    let divider = hairline_border(&p);
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(560.0, 780.0);
    let modal_h = (screen.height() - 80.0).clamp(320.0, 520.0);

    egui::Area::new(egui::Id::new("adv_audio_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            );
            if resp.clicked() {
                app.advanced_audio_open = false;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.advanced_audio_open = false;
        return;
    }

    let diag = app.audio_engine.meters_snapshot().diagnostic;
    let mut dirty = false;
    let mut close_now = false;
    let mut open_audio_settings = false;

    egui::Window::new("streamox_advanced_audio_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(modal_w, modal_h))
        .frame(
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            // Header bar
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 11))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        icons::paint_icon(ui.painter(), ir, Icon::Headphones, p.accent);
                        ui.add_space(4.0);
                        ui.label(bold(tr(lang, "advanced_audio_properties"), 14.5, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button(ui, Icon::CloseX, 22.0, false, tr(lang, "close")).clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            let hr = ui.max_rect();
            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));

            let body_h = (modal_h - 92.0).max(160.0);
            ui.allocate_ui_with_layout(
                vec2(modal_w, body_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            // Monitoring Device quick strip
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}:", tr(lang, "monitoring_device")))
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                                let dev_name = app
                                    .config
                                    .monitoring_device_id
                                    .as_deref()
                                    .unwrap_or_else(|| tr(lang, "monitoring_device_default"));
                                ui.label(bold(dev_name, 11.5, p.text_primary));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ghost_button(ui, tr(lang, "settings"), false).clicked() {
                                        open_audio_settings = true;
                                    }
                                });
                            });

                            if diag.desktop_feedback_guarded {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(AMBER.gamma_multiply(0.12))
                                    .stroke(Stroke::new(1.0_f32, AMBER.gamma_multiply(0.55)))
                                    .corner_radius(p.ctrl_radius)
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(tr(lang, "monitor_feedback_guard"))
                                                .size(11.0)
                                                .color(AMBER),
                                        );
                                    });
                            }

                            ui.add_space(10.0);

                            // Column header row
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.allocate_ui(vec2(148.0, 18.0), |ui| {
                                    ui.label(bold(tr(lang, "source_name"), 11.0, p.text_muted));
                                });
                                ui.allocate_ui(vec2(96.0, 18.0), |ui| {
                                    ui.label(bold("Volume", 11.0, p.text_muted));
                                });
                                ui.allocate_ui(vec2(48.0, 18.0), |ui| {
                                    ui.label(bold("Mute", 11.0, p.text_muted));
                                });
                                ui.allocate_ui(vec2(236.0, 18.0), |ui| {
                                    ui.label(bold(tr(lang, "audio_monitoring"), 11.0, p.text_muted));
                                });
                                ui.label(bold("VOD", 11.0, p.text_muted));
                            });
                            ui.add_space(4.0);
                            let ty = ui.cursor().top();
                            ui.painter().hline(ui.max_rect().x_range(), ty, Stroke::new(1.0_f32, divider));
                            ui.add_space(6.0);

                            egui::ScrollArea::vertical()
                                .id_salt("adv_audio_rows_scroll")
                                .max_height((ui.available_height() - 4.0).max(80.0))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    for (idx, ch) in app.config.audio_channels.iter_mut().enumerate() {
                                        let is_mic = ch.id == "mic";
                                        if is_mic {
                                            ch.muted = app.config.mic_muted;
                                        }
                                        let ch_disp = channel_display_label(ch, lang).to_string();
                                        let db = gain_pct_to_db(ch.gain_pct);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            ui.allocate_ui(vec2(148.0, 24.0), |ui| {
                                                ui.add(
                                                    egui::Label::new(bold(&ch_disp, 12.0, p.text_primary))
                                                        .wrap_mode(TextWrapMode::Truncate),
                                                );
                                            });
                                            ui.allocate_ui(vec2(96.0, 24.0), |ui| {
                                                if ui
                                                    .add(
                                                        egui::DragValue::new(&mut ch.gain_pct)
                                                            .range(0.0..=150.0)
                                                            .speed(1.0)
                                                            .suffix("%"),
                                                    )
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                ui.label(
                                                    RichText::new(format!("{db:.1}dB"))
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(p.text_dim),
                                                );
                                            });
                                            ui.allocate_ui(vec2(48.0, 24.0), |ui| {
                                                if ui.checkbox(&mut ch.muted, "").changed() {
                                                    if is_mic {
                                                        app.config.mic_muted = ch.muted;
                                                    }
                                                    dirty = true;
                                                }
                                            });
                                            ui.allocate_ui(vec2(236.0, 24.0), |ui| {
                                                egui::ComboBox::from_id_salt(("adv_mon_mode", idx))
                                                    .selected_text(tr(lang, ch.monitor_mode.i18n_key()))
                                                    .width(228.0)
                                                    .show_ui(ui, |ui| {
                                                        for mode in AudioMonitorMode::ALL {
                                                            if ui
                                                                .selectable_value(
                                                                    &mut ch.monitor_mode,
                                                                    mode,
                                                                    tr(lang, mode.i18n_key()),
                                                                )
                                                                .clicked()
                                                            {
                                                                if is_mic {
                                                                    app.config.mic_monitor_enabled =
                                                                        ch.monitor_mode.sends_to_monitor();
                                                                }
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            });
                                            if ui.checkbox(&mut ch.vod_track, "").changed() {
                                                dirty = true;
                                            }
                                        });
                                    }
                                });
                        });
                },
            );

            ui.painter().hline(hr.x_range(), ui.cursor().top(), Stroke::new(1.0_f32, divider));
            egui::Frame::new()
                .fill(p.bg_surface)
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cta_button(ui, tr(lang, "close"), p.accent, p.accent_text, vec2(76.0, 26.0)).clicked() {
                            close_now = true;
                        }
                    });
                });
        });

    if dirty {
        app.audio_engine.sync_from_config(&app.config);
        app.save_config_quiet();
    }
    if open_audio_settings {
        app.advanced_audio_open = false;
        app.open_settings_tab(crate::app::SettingsTab::Audio);
    }
    if close_now {
        app.advanced_audio_open = false;
    }
}
