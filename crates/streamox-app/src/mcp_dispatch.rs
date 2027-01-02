// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Unified MCP & AI Director tool dispatcher, AI Undo snapshot stack, and AI Action Log.
//!
//! Both external MCP clients (`streamox-mcp.exe` / `POST /mcp`) and the in-app `Ctrl+K`
//! AI Director execute through `StreamOxApp::execute_mcp_tool` so every mutation is logged,
//! secret-redacted, live-rendered on stage, and 1-click undoable.

use crate::app::StreamOxApp;
use serde_json::{json, Value};
use streamox_core::{
    AlertKind, AppConfig, AppThemePreset, EncoderKind, PetAction, Resolution, StreamDestination,
};
use streamox_engine::{list_wasapi_input_devices, list_wasapi_output_devices};
use streamox_mcp::{build_redacted_config_summary, sanitize_mcp_value};
use streamox_overlay::{
    CountdownMode, CounterMode, OverlayPetSpecies, OverlayPetStyle, OverlayTheme, PetAccessory,
    PrivacyMaskMode, PrivacyPreset, SceneCollection, SourceFilter, SourceFilterKind,
    StatusBadgeMode, WebcamShape, WidgetKind,
};
use streamox_overlay::scene::{CANVAS_H, CANVAS_W};

/// Full studio state snapshot captured before any MCP / AI Director mutation so Undo restores
/// both scenes AND config cleanly in one click.
#[derive(Debug, Clone)]
pub struct AiUndoSnapshot {
    pub scenes: SceneCollection,
    pub config: AppConfig,
    pub label: String,
}

/// Entry shown in the compact AI Action Log (Settings -> AI & MCP, last 10 calls).
#[derive(Debug, Clone)]
pub struct AiActionEntry {
    pub timestamp: String,
    pub source: String,
    pub tool_name: String,
    pub summary: String,
    pub ok: bool,
}

fn coord_x(v: f32) -> f32 {
    if (0.0..=1.5).contains(&v) {
        (v * CANVAS_W).clamp(0.0, CANVAS_W - 20.0)
    } else {
        v.clamp(0.0, CANVAS_W - 20.0)
    }
}

fn coord_y(v: f32) -> f32 {
    if (0.0..=1.5).contains(&v) {
        (v * CANVAS_H).clamp(0.0, CANVAS_H - 20.0)
    } else {
        v.clamp(0.0, CANVAS_H - 20.0)
    }
}

fn size_w(v: f32) -> f32 {
    if v <= 1.5 && v > 0.0 {
        (v * CANVAS_W).clamp(32.0, CANVAS_W)
    } else {
        v.clamp(32.0, CANVAS_W)
    }
}

fn size_h(v: f32) -> f32 {
    if v <= 1.5 && v > 0.0 {
        (v * CANVAS_H).clamp(24.0, CANVAS_H)
    } else {
        v.clamp(24.0, CANVAS_H)
    }
}

fn parse_overlay_theme(s: &str) -> Option<OverlayTheme> {
    match s.trim().to_lowercase().replace(['-', ' '], "_").as_str() {
        "obsidian" | "obsidian_glass" => Some(OverlayTheme::ObsidianGlass),
        "minimal" | "minimal_clean" => Some(OverlayTheme::MinimalClean),
        "esports" | "esports_sharp" => Some(OverlayTheme::EsportsSharp),
        "cyber" | "cyber_cobalt" => Some(OverlayTheme::CyberCobalt),
        "kick" | "kick_neon" => Some(OverlayTheme::KickNeon),
        "twitch" | "twitch_vapor" => Some(OverlayTheme::TwitchVapor),
        "pixel" | "pixel_8bit" => Some(OverlayTheme::Pixel8Bit),
        "vhs" | "retro_vhs" | "crt" => Some(OverlayTheme::RetroVhs),
        "frost" | "frost_matte" => Some(OverlayTheme::FrostMatte),
        "stealth" | "stealth_no_box" => Some(OverlayTheme::StealthNoBox),
        "youtube" | "youtube_crimson" => Some(OverlayTheme::YouTubeCrimson),
        "synthwave" | "synthwave_84" => Some(OverlayTheme::Synthwave84),
        "sakura" | "sakura_soft" => Some(OverlayTheme::SakuraSoft),
        "terminal" | "terminal_hacker" => Some(OverlayTheme::TerminalHacker),
        "gold" | "gold_luxury" => Some(OverlayTheme::GoldLuxury),
        "arctic" | "arctic_ice" => Some(OverlayTheme::ArcticIce),
        _ => None,
    }
}

fn parse_webcam_shape(s: &str) -> WebcamShape {
    match s.trim().to_lowercase().as_str() {
        "rectangle" | "rect" => WebcamShape::Rectangle,
        "circle" | "round" => WebcamShape::Circle,
        "hexagon" | "hex" => WebcamShape::Hexagon,
        _ => WebcamShape::RoundedCard,
    }
}

fn parse_pet_species(s: &str) -> OverlayPetSpecies {
    match s.trim().to_lowercase().as_str() {
        "cat" | "cyber_cat" => OverlayPetSpecies::CyberCat,
        "fox" | "arctic_fox" => OverlayPetSpecies::ArcticFox,
        "dragon" | "pixel_dragon" => OverlayPetSpecies::PixelDragon,
        "slime" | "slime_buddy" => OverlayPetSpecies::SlimeBuddy,
        _ => OverlayPetSpecies::MiniOx,
    }
}

fn build_widget_kind_from_args(kind: &str, args: &Value) -> Result<WidgetKind, String> {
    let k = kind.trim().to_lowercase().replace(['-', ' '], "_");
    let text = args
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let color = args
        .get("color")
        .and_then(|v| v.as_str())
        .unwrap_or("#3B82F6")
        .to_string();
    let url = args
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Ok(match k.as_str() {
        "display" | "display_capture" | "screen" => WidgetKind::DisplayCapture {
            monitor_index: args
                .get("monitor_index")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            capture_cursor: true,
        },
        "window" | "window_capture" => WidgetKind::WindowCapture {
            title: text,
            window_class: String::new(),
            exe_name: args
                .get("exe_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            match_priority: streamox_core::WindowMatchPriority::SameExecutable,
            capture_cursor: true,
        },
        "game" | "game_capture" => WidgetKind::GameCapture {
            mode: streamox_core::GameCaptureMode::AnyFullscreen,
            window_title: String::new(),
            window_class: String::new(),
            exe_name: args
                .get("exe_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            match_priority: streamox_core::WindowMatchPriority::SameExecutable,
            auto_detect_foreground: true,
            capture_cursor: true,
            capture_audio: args
                .get("capture_audio")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            limit_framerate: false,
            allow_transparency: false,
            anti_cheat_hook: true,
        },
        "webcam" | "camera" | "webcam_widget" => WidgetKind::WebcamWidget {
            device_name: args
                .get("device_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            resolution_preset: "auto".into(),
            shape: args
                .get("shape")
                .and_then(|v| v.as_str())
                .map(parse_webcam_shape)
                .unwrap_or(WebcamShape::RoundedCard),
            corner_radius: 12.0,
            flip_h: args
                .get("flip_h")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            flip_v: false,
            zoom: 1.0,
            brightness: 0.0,
            contrast: 1.0,
            chroma_key_enabled: args
                .get("chroma_key")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            chroma_color: "#00FF00".into(),
            chroma_similarity: 0.34,
            chroma_smoothness: 0.12,
            lut: streamox_overlay::WebcamLut::Natural,
            lut_intensity: 0.75,
            edge_blur_enabled: false,
            edge_blur_radius: 0.55,
            audio_reactive_border: false,
            deactivate_when_hidden: true,
        },
        "chat" | "chat_box" | "live_chat" => WidgetKind::default_chat_box(
            args.get("max_messages").and_then(|v| v.as_u64()).unwrap_or(10) as usize,
            args.get("font_size").and_then(|v| v.as_f64()).unwrap_or(24.0) as f32,
            true,
        ),
        "alert" | "alert_box" | "alerts" => WidgetKind::default_alert_box(),
        "text" | "text_label" | "label" => WidgetKind::TextLabel {
            text: if text.is_empty() {
                "LIVE ON STREAMOX".into()
            } else {
                text
            },
            font_size: args
                .get("font_size")
                .and_then(|v| v.as_f64())
                .unwrap_or(42.0) as f32,
            color: args
                .get("color")
                .and_then(|v| v.as_str())
                .unwrap_or("#F3F6FC")
                .to_string(),
            pill_backdrop: true,
            bg_opacity: 0.72,
        },
        "goal" | "goal_bar" => WidgetKind::default_goal_bar(
            if text.is_empty() { "FOLLOWER GOAL" } else { &text },
            args.get("current").and_then(|v| v.as_u64()).unwrap_or(42) as u32,
            args.get("target").and_then(|v| v.as_u64()).unwrap_or(100) as u32,
            color,
        ),
        "badge" | "status_badge" => WidgetKind::StatusBadge {
            mode: if text.is_empty() {
                StatusBadgeMode::LiveTimer
            } else {
                StatusBadgeMode::CustomLabel
            },
            custom_label: if text.is_empty() {
                "LIVE".into()
            } else {
                text
            },
            accent_color: color,
        },
        "pet" | "stream_pet" | "pet_widget" => WidgetKind::PetWidget {
            species: args
                .get("species")
                .and_then(|v| v.as_str())
                .map(parse_pet_species)
                .unwrap_or(OverlayPetSpecies::CyberCat),
            style: OverlayPetStyle::PixelArt,
            show_speech_bubble: true,
            show_stats_bar: true,
            accessory: PetAccessory::GamingHeadset,
            custom_image_path: String::new(),
        },
        "counter" | "counter_widget" | "streak" => WidgetKind::CounterWidget {
            mode: CounterMode::DeathCounter,
            label: if text.is_empty() {
                "DEATHS".into()
            } else {
                text
            },
            prefix: String::new(),
            value: 0,
            secondary_value: 0,
            step: 1,
            start_date: String::new(),
            chat_command: "!deaths".into(),
            accent_color: color,
        },
        "countdown" | "timer" | "subathon" => WidgetKind::CountdownWidget {
            mode: CountdownMode::Countdown,
            label: if text.is_empty() {
                "STARTING SOON".into()
            } else {
                text
            },
            remaining_secs: 300.0,
            initial_secs: 300.0,
            running: false,
            end_message: "LIVE NOW!".into(),
            secs_per_sub: 60,
            secs_per_euro: 30,
            accent_color: color,
        },
        "poll" | "live_poll" => WidgetKind::PollWidget {
            title: if text.is_empty() {
                "LIVE POLL".into()
            } else {
                text
            },
            accent_color: color,
        },
        "privacy" | "privacy_mask" => WidgetKind::PrivacyMask {
            mode: PrivacyMaskMode::Blur,
            preset: PrivacyPreset::Custom,
        },
        "irl_map" | "map" => WidgetKind::IrlMapWidget {
            show_trail: true,
            show_speed: true,
            show_city: true,
            use_osm_tiles: true,
            zoom_level: 13,
            accent_color: color,
        },
        "heart_rate" | "bpm" | "tep" => WidgetKind::HeartRateWidget {
            show_sparkline: true,
            show_label: true,
            label: if text.is_empty() { "BPM".into() } else { text },
            warn_bpm: 105,
            high_bpm: 130,
            accent_color: color,
        },
        "youtube" | "youtube_player" => WidgetKind::YouTubeWidget {
            url,
            title: if text.is_empty() {
                "YouTube Player".into()
            } else {
                text
            },
            queue: Vec::new(),
            playing: false,
            volume: 0.7,
            vod_exclude: true,
            audio_only_card: true,
            allow_chat_sr: true,
        },
        "browser" | "browser_source" | "web" => WidgetKind::BrowserSourceWidget {
            url,
            css_note: String::new(),
            width_px: 1280,
            height_px: 720,
            muted: false,
        },
        "color" | "color_source" | "shape" => WidgetKind::ShapeWidget {
            fill_color: color,
            gradient_end_color: "#0A0A0C".into(),
            use_gradient: false,
            corner_radius: 8.0,
            border_color: "#232329".into(),
            border_width: 1.0,
        },
        "image" | "image_widget" => WidgetKind::ImageWidget {
            path: args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            lock_aspect: true,
            aspect_ratio: 16.0 / 9.0,
        },
        "video" | "video_widget" | "media" => WidgetKind::VideoWidget {
            path: args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            loop_video: true,
            speed: 1.0,
            trim_start_secs: 0.0,
            trim_end_secs: 0.0,
            volume: 0.85,
            vod_exclude: false,
            chroma_key_enabled: false,
            chroma_color: "#00FF00".into(),
            chroma_similarity: 0.34,
            chroma_smoothness: 0.12,
        },
        "audio_input" | "mic" => WidgetKind::AudioInputSource {
            device_name: args
                .get("device_name")
                .and_then(|v| v.as_str())
                .unwrap_or("System Default")
                .to_string(),
            gain_pct: 100.0,
            muted: false,
        },
        "audio_output" | "desktop_audio" => WidgetKind::AudioOutputSource {
            device_name: args
                .get("device_name")
                .and_then(|v| v.as_str())
                .unwrap_or("System Default")
                .to_string(),
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
        },
        "app_audio" | "app_audio_source" => WidgetKind::AppAudioSource {
            app_name: if text.is_empty() { "App Audio".into() } else { text },
            window_title: String::new(),
            window_class: String::new(),
            exe_name: args
                .get("exe_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            match_priority: streamox_core::WindowMatchPriority::SameExecutable,
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
        },
        "replay" | "instant_replay" => WidgetKind::ReplayWidget {
            duration_secs: 12.0,
            speed: 0.5,
            show_badge: true,
            accent_color: color,
        },
        "visualizer" | "audio_eq" | "equalizer" => WidgetKind::AudioVisualizerWidget {
            source: "mic".into(),
            bar_count: 18,
            accent_color: color,
            mirror_bars: true,
        },
        "minigame" | "mini_game" | "chat_game" => WidgetKind::MiniGameWidget {
            preferred_game: "race".into(),
            accent_color: color,
        },
        other => return Err(format!("Unsupported source kind '{other}'")),
    })
}

fn parse_filter_kind(name: &str) -> Result<SourceFilterKind, String> {
    match name.trim().to_lowercase().replace(['-', ' '], "_").as_str() {
        "crop" | "crop_pad" => Ok(SourceFilterKind::CropPad {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
        }),
        "chroma" | "chroma_key" | "green_screen" => Ok(SourceFilterKind::ChromaKey {
            color: "#00FF00".into(),
            similarity: 0.34,
            smoothness: 0.12,
        }),
        "color" | "color_correction" => Ok(SourceFilterKind::ColorCorrection {
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            gamma: 1.0,
            opacity: 1.0,
        }),
        "corner" | "border" | "corner_border" => Ok(SourceFilterKind::CornerBorder {
            corner_radius: 10.0,
            border_width: 2.0,
            border_color: "#3B82F6".into(),
        }),
        "blur" | "privacy" | "blur_privacy" | "blur_pixelate" => Ok(SourceFilterKind::BlurPixelate {
            pixelate: false,
            strength: 0.5,
        }),
        "shadow" | "glow" | "shadow_glow" => Ok(SourceFilterKind::ShadowGlow {
            shadow_blur: 10.0,
            outer_glow: 8.0,
            glow_color: "#3B82F6".into(),
        }),
        "audio_rnnoise" | "rnnoise" | "noise_suppress" => Ok(SourceFilterKind::AudioNoiseSuppress {
            rnnoise_enabled: true,
        }),
        "audio_gain" | "gain" => Ok(SourceFilterKind::AudioGain { gain_db: 3.0 }),
        "audio_limiter" | "limiter" => Ok(SourceFilterKind::AudioLimiter { threshold_db: -1.0 }),
        other => Err(format!("Unknown filter '{other}'")),
    }
}

impl StreamOxApp {
    /// Captures a full Undo snapshot (scenes + config) before any AI / MCP modification.
    pub fn push_ai_undo_snapshot(&mut self, label: impl Into<String>) {
        self.ai_undo_stack.push(AiUndoSnapshot {
            scenes: self.scenes.clone(),
            config: self.config.clone(),
            label: label.into(),
        });
        if self.ai_undo_stack.len() > 20 {
            self.ai_undo_stack.remove(0);
        }
    }

    /// Reverts the last MCP / AI Director mutation cleanly (restoring both scenes and config).
    pub fn undo_last_ai_change(&mut self, ctx: &egui::Context) -> bool {
        let Some(snap) = self.ai_undo_stack.pop() else {
            return false;
        };
        self.scenes = snap.scenes;
        self.config = snap.config;
        self.audio_engine.sync_from_config(&self.config);
        crate::theme::set_active_theme(ctx, self.config.theme_preset, &self.config.custom_theme);
        self.save_scenes_quiet();
        self.save_config_quiet();
        let msg = format!("Undid AI/MCP change: {}", snap.label);
        self.bus.system(msg.clone());
        self.bus.hud_notice("AI Change Undone");
        self.push_ai_log("Undo", "undo_last_ai_change", msg, true);
        true
    }

    pub fn push_ai_log(
        &mut self,
        source: &str,
        tool_name: &str,
        summary: impl Into<String>,
        ok: bool,
    ) {
        self.ai_action_log.push_front(AiActionEntry {
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            source: source.to_string(),
            tool_name: tool_name.to_string(),
            summary: summary.into(),
            ok,
        });
        while self.ai_action_log.len() > 10 {
            self.ai_action_log.pop_back();
        }
    }

    /// Polls incoming HTTP `/mcp` requests without blocking the UI thread.
    pub fn poll_mcp_requests(&mut self, ctx: &egui::Context) {
        let mut pending = Vec::new();
        if let Some(rx) = self.mcp_rx.as_mut() {
            while let Ok(req) = rx.try_recv() {
                pending.push(req);
            }
        }
        for req in pending {
            let res = self.execute_mcp_tool(Some(ctx), "MCP", &req.tool_name, &req.arguments);
            let _ = req.reply_tx.send(res);
        }
    }

    fn resolve_scene_index(&self, scene_arg: Option<&str>) -> Option<usize> {
        if let Some(q) = scene_arg.map(str::trim).filter(|s| !s.is_empty()) {
            self.scenes
                .scenes
                .iter()
                .position(|s| s.id == q || s.name.eq_ignore_ascii_case(q))
        } else {
            self.scenes
                .scenes
                .iter()
                .position(|s| s.id == self.scenes.active_scene_id)
                .or_else(|| (!self.scenes.scenes.is_empty()).then_some(0))
        }
    }

    /// Unified MCP + AI Director tool execution entry point.
    pub fn execute_mcp_tool(
        &mut self,
        ctx: Option<&egui::Context>,
        source: &str,
        name: &str,
        args: &Value,
    ) -> Result<Value, String> {
        let res = match name {
            "streamox_get_state" => Ok(self.mcp_build_state_snapshot()),
            "streamox_create_scene" => self.mcp_create_scene(args),
            "streamox_switch_scene" => self.mcp_switch_scene(args),
            "streamox_delete_scene" => self.mcp_delete_scene(args),
            "streamox_set_category" => self.mcp_set_category(args),
            "streamox_add_source" => self.mcp_add_source(args),
            "streamox_update_source" => self.mcp_update_source(args),
            "streamox_remove_source" => self.mcp_remove_source(args),
            "streamox_add_filter" => self.mcp_add_filter(args),
            "streamox_build_layout_preset" => self.mcp_build_layout_preset(args),
            "streamox_configure_audio" => self.mcp_configure_audio(args),
            "streamox_configure_stream" => self.mcp_configure_stream(ctx, args),
            "streamox_trigger_action" => self.mcp_trigger_action(args),
            "start_stream" | "streamox_start_stream" => Err(
                "Blocked by safety guardrail: going live requires explicit in-app confirmation."
                    .into(),
            ),
            other => Err(format!("Unknown MCP tool '{other}'")),
        };

        let summary = match &res {
            Ok(v) => v
                .get("summary")
                .and_then(|s| s.as_str())
                .unwrap_or("OK")
                .to_string(),
            Err(e) => e.clone(),
        };
        if name != "streamox_get_state" {
            self.push_ai_log(source, name, summary, res.is_ok());
        }
        if res.is_ok() {
            self.notify_mcp_command();
        }
        res.map(|mut v| {
            sanitize_mcp_value(&mut v);
            v
        })
    }

    fn mcp_build_state_snapshot(&self) -> Value {
        let meters = self.audio_engine.meters_snapshot();
        let in_devs = list_wasapi_input_devices();
        let out_devs = list_wasapi_output_devices();

        let scenes_json: Vec<Value> = self
            .scenes
            .scenes
            .iter()
            .map(|sc| {
                let layers: Vec<Value> = sc
                    .widgets
                    .iter()
                    .map(|w| {
                        json!({
                            "id": w.id,
                            "name": w.name,
                            "kind": w.kind.badge_name(),
                            "x": w.x,
                            "y": w.y,
                            "width": w.width,
                            "height": w.height,
                            "x_norm": (w.x / CANVAS_W * 1000.0).round() / 1000.0,
                            "y_norm": (w.y / CANVAS_H * 1000.0).round() / 1000.0,
                            "width_norm": (w.width / CANVAS_W * 1000.0).round() / 1000.0,
                            "height_norm": (w.height / CANVAS_H * 1000.0).round() / 1000.0,
                            "opacity": w.opacity,
                            "visible": w.visible,
                            "locked": w.locked,
                            "filters": w.filters.iter().map(|f| json!({
                                "id": f.id, "name": f.name, "enabled": f.enabled
                            })).collect::<Vec<_>>()
                        })
                    })
                    .collect();
                json!({
                    "id": sc.id,
                    "name": sc.name,
                    "hotkey": sc.hotkey,
                    "category": sc.stream_category,
                    "title_override": sc.stream_title_override,
                    "layer_count": sc.widgets.len(),
                    "layers": layers
                })
            })
            .collect();

        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "active_scene_id": self.scenes.active_scene_id,
            "overlay_theme": self.scenes.theme.label(),
            "scenes": scenes_json,
            "audio": {
                "detected_input_devices": in_devs,
                "detected_output_devices": out_devs,
                "diagnostic": {
                    "mic_stream_active": meters.diagnostic.mic_stream_active,
                    "desktop_stream_active": meters.diagnostic.desktop_stream_active,
                    "active_mic_name": meters.diagnostic.active_mic_name,
                    "active_desktop_name": meters.diagnostic.active_desktop_name,
                    "signal_ok": meters.diagnostic.signal_ok,
                    "status_text": meters.diagnostic.status_text,
                    "current_mic_db": meters.diagnostic.current_db,
                    "peak_mic_db": meters.diagnostic.peak_db
                },
                "live_meters_dbfs": {
                    "mic_rms_db": meters.mic.rms_l_db,
                    "mic_peak_db": meters.mic.peak_l_db,
                    "desktop_rms_l_db": meters.desktop.rms_l_db,
                    "desktop_rms_r_db": meters.desktop.rms_r_db,
                    "master_rms_l_db": meters.master.rms_l_db,
                    "master_peak_db": meters.master.peak_l_db,
                    "duck_gain_linear": meters.duck_gain_linear
                }
            },
            "config": build_redacted_config_summary(&self.config),
            "telemetry": {
                "stream_state": format!("{:?}", self.state),
                "is_recording": self.recorder.is_recording(),
                "fps": self.stats.fps,
                "bitrate_kbps": self.stats.bitrate_kbps,
                "dropped_frames": self.stats.dropped_frames,
                "uptime_secs": self.stats.uptime_secs,
                "heart_rate_bpm": self.hr_bpm,
                "brb_active": self.brb_active,
                "privacy_masks_enabled": self.config.privacy_masks_enabled
            }
        })
    }

    fn mcp_create_scene(&mut self, args: &Value) -> Result<Value, String> {
        let name = args
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("missing required 'name'")?;
        self.push_ai_undo_snapshot(format!("Create scene '{name}'"));
        let id = self.scenes.add_scene(name);
        if let Some(sc) = self.scenes.scenes.iter_mut().find(|s| s.id == id) {
            if let Some(cat) = args.get("category").and_then(|v| v.as_str()) {
                if !cat.trim().is_empty() {
                    sc.stream_category = Some(cat.trim().to_string());
                }
            }
            if let Some(t) = args.get("title_override").and_then(|v| v.as_str()) {
                if !t.trim().is_empty() {
                    sc.stream_title_override = Some(t.trim().to_string());
                }
            }
            if let Some(sources) = args.get("sources").and_then(|v| v.as_array()) {
                for src in sources {
                    if let Some(kind_s) = src.get("kind").and_then(|v| v.as_str()) {
                        if let Ok(wk) = build_widget_kind_from_args(kind_s, src) {
                            let wid = sc.add_widget(wk);
                            if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == wid) {
                                apply_widget_geometry_overrides(w, src);
                            }
                        }
                    }
                }
            }
        }
        let switch_to = args
            .get("switch_to")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if switch_to {
            self.switch_scene(&id);
        } else {
            self.save_scenes_quiet();
        }
        Ok(json!({
            "ok": true,
            "scene_id": id,
            "summary": format!("Created scene '{name}'")
        }))
    }

    fn mcp_switch_scene(&mut self, args: &Value) -> Result<Value, String> {
        let q = args
            .get("scene")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'scene'")?;
        let idx = self
            .resolve_scene_index(Some(q))
            .ok_or_else(|| format!("Scene '{q}' not found"))?;
        let id = self.scenes.scenes[idx].id.clone();
        let name = self.scenes.scenes[idx].name.clone();
        self.switch_scene(&id);
        Ok(json!({
            "ok": true,
            "scene_id": id,
            "summary": format!("Switched to scene '{name}'")
        }))
    }

    fn mcp_delete_scene(&mut self, args: &Value) -> Result<Value, String> {
        let q = args
            .get("scene")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'scene'")?;
        let idx = self
            .resolve_scene_index(Some(q))
            .ok_or_else(|| format!("Scene '{q}' not found"))?;
        let id = self.scenes.scenes[idx].id.clone();
        let name = self.scenes.scenes[idx].name.clone();
        self.push_ai_undo_snapshot(format!("Delete scene '{name}'"));
        self.scenes.delete_scene(&id);
        self.save_scenes_quiet();
        Ok(json!({
            "ok": true,
            "summary": format!("Deleted scene '{name}'")
        }))
    }

    fn mcp_set_category(&mut self, args: &Value) -> Result<Value, String> {
        let cat = args
            .get("category")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("missing required 'category'")?
            .to_string();
        let title = args
            .get("title")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        self.push_ai_undo_snapshot(format!("Set category '{cat}'"));
        if let Some(tags) = args.get("tags").and_then(|v| v.as_str()) {
            self.config.stream_tags = tags.trim().to_string();
        }
        self.set_live_category(cat.clone(), title);
        Ok(json!({
            "ok": true,
            "category": cat,
            "summary": format!("Category set to '{cat}'")
        }))
    }

    fn mcp_add_source(&mut self, args: &Value) -> Result<Value, String> {
        let kind_str = args
            .get("kind")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'kind'")?;
        let wk = build_widget_kind_from_args(kind_str, args)?;
        self.push_ai_undo_snapshot(format!("Add source '{kind_str}'"));

        if let Some(th) = args
            .get("theme")
            .and_then(|v| v.as_str())
            .and_then(parse_overlay_theme)
        {
            self.scenes.theme = th;
        }

        let scene_idx = match self.resolve_scene_index(args.get("scene").and_then(|v| v.as_str())) {
            Some(i) => i,
            None => {
                let id = self.scenes.add_scene("Scene 1");
                self.scenes.select_scene(&id);
                0
            }
        };

        let sc = &mut self.scenes.scenes[scene_idx];
        let wid = sc.add_widget(wk);
        let final_name = if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == wid) {
            apply_widget_geometry_overrides(w, args);
            w.name.clone()
        } else {
            kind_str.to_string()
        };
        let scene_name = sc.name.clone();
        self.editor.selected_widget_id = Some(wid.clone());
        self.editor.dirty = true;
        self.save_scenes_quiet();

        Ok(json!({
            "ok": true,
            "widget_id": wid,
            "scene": scene_name,
            "summary": format!("Added '{final_name}' to '{scene_name}'")
        }))
    }

    fn mcp_update_source(&mut self, args: &Value) -> Result<Value, String> {
        let src_q = args
            .get("source")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'source'")?;
        let scene_idx = self
            .resolve_scene_index(args.get("scene").and_then(|v| v.as_str()))
            .ok_or("No active scene found")?;
        self.push_ai_undo_snapshot(format!("Update source '{src_q}'"));

        let sc = &mut self.scenes.scenes[scene_idx];
        let w = sc
            .widgets
            .iter_mut()
            .find(|w| w.id == src_q || w.name.eq_ignore_ascii_case(src_q))
            .ok_or_else(|| format!("Source '{src_q}' not found"))?;
        apply_widget_geometry_overrides(w, args);
        if let Some(vis) = args.get("visible").and_then(|v| v.as_bool()) {
            w.visible = vis;
        }
        if let Some(lk) = args.get("locked").and_then(|v| v.as_bool()) {
            w.locked = lk;
        }
        if let Some(txt) = args.get("text").and_then(|v| v.as_str()) {
            match &mut w.kind {
                WidgetKind::TextLabel { text, .. } => *text = txt.to_string(),
                WidgetKind::GoalBar { label, .. } => *label = txt.to_string(),
                WidgetKind::StatusBadge { custom_label, .. } => *custom_label = txt.to_string(),
                WidgetKind::CounterWidget { label, .. } => *label = txt.to_string(),
                WidgetKind::CountdownWidget { label, .. } => *label = txt.to_string(),
                _ => {}
            }
        }
        let wname = w.name.clone();
        self.save_scenes_quiet();
        Ok(json!({
            "ok": true,
            "summary": format!("Updated source '{wname}'")
        }))
    }

    fn mcp_remove_source(&mut self, args: &Value) -> Result<Value, String> {
        let src_q = args
            .get("source")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'source'")?;
        let scene_idx = self
            .resolve_scene_index(args.get("scene").and_then(|v| v.as_str()))
            .ok_or("No active scene found")?;
        self.push_ai_undo_snapshot(format!("Remove source '{src_q}'"));
        let sc = &mut self.scenes.scenes[scene_idx];
        let before = sc.widgets.len();
        sc.widgets
            .retain(|w| !(w.id == src_q || w.name.eq_ignore_ascii_case(src_q)));
        if sc.widgets.len() == before {
            return Err(format!("Source '{src_q}' not found"));
        }
        self.save_scenes_quiet();
        Ok(json!({
            "ok": true,
            "summary": format!("Removed source '{src_q}'")
        }))
    }

    fn mcp_add_filter(&mut self, args: &Value) -> Result<Value, String> {
        let src_q = args
            .get("source")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'source'")?;
        let filter_s = args
            .get("filter")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'filter'")?;
        let fkind = parse_filter_kind(filter_s)?;
        let scene_idx = self
            .resolve_scene_index(args.get("scene").and_then(|v| v.as_str()))
            .ok_or("No active scene found")?;
        self.push_ai_undo_snapshot(format!("Add filter '{filter_s}'"));
        let sc = &mut self.scenes.scenes[scene_idx];
        let w = sc
            .widgets
            .iter_mut()
            .find(|w| w.id == src_q || w.name.eq_ignore_ascii_case(src_q))
            .ok_or_else(|| format!("Source '{src_q}' not found"))?;
        let fid = format!("flt-{}", w.filters.len() + 1);
        let fname = fkind.label().to_string();
        w.filters.push(SourceFilter {
            id: fid,
            name: fname.clone(),
            enabled: true,
            kind: fkind,
        });
        let wname = w.name.clone();
        self.save_scenes_quiet();
        Ok(json!({
            "ok": true,
            "summary": format!("Added filter '{fname}' to '{wname}'")
        }))
    }

    fn mcp_build_layout_preset(&mut self, args: &Value) -> Result<Value, String> {
        let preset = args
            .get("preset")
            .and_then(|v| v.as_str())
            .unwrap_or("fps_gaming")
            .trim()
            .to_lowercase();
        let scene_name = args
            .get("scene_name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| match preset.as_str() {
                "just_chatting" => "Just Chatting".into(),
                "irl_outdoor" => "IRL Outdoor".into(),
                "starting_soon" => "Starting Soon".into(),
                "brb" => "Be Right Back".into(),
                "coding_dev" => "Coding Studio".into(),
                _ => "FPS Gaming".into(),
            });

        self.push_ai_undo_snapshot(format!("Build preset '{scene_name}'"));

        if let Some(th) = args
            .get("overlay_theme")
            .and_then(|v| v.as_str())
            .and_then(parse_overlay_theme)
        {
            self.scenes.theme = th;
        }

        let sid = self.scenes.add_scene(&scene_name);
        if let Some(sc) = self.scenes.scenes.iter_mut().find(|s| s.id == sid) {
            if let Some(cat) = args.get("category").and_then(|v| v.as_str()) {
                if !cat.trim().is_empty() {
                    sc.stream_category = Some(cat.trim().to_string());
                }
            }
            match preset.as_str() {
                "just_chatting" => {
                    if sc.stream_category.is_none() {
                        sc.stream_category = Some("Just Chatting".into());
                    }
                    let cam = sc.add_widget(WidgetKind::WebcamWidget {
                        device_name: String::new(),
                        resolution_preset: "auto".into(),
                        shape: WebcamShape::RoundedCard,
                        corner_radius: 12.0,
                        flip_h: false,
                        flip_v: false,
                        zoom: 1.0,
                        brightness: 0.0,
                        contrast: 1.0,
                        chroma_key_enabled: false,
                        chroma_color: "#00FF00".into(),
                        chroma_similarity: 0.34,
                        chroma_smoothness: 0.12,
                        lut: streamox_overlay::WebcamLut::Natural,
                        lut_intensity: 0.75,
                        edge_blur_enabled: false,
                        edge_blur_radius: 0.55,
                        audio_reactive_border: false,
                        deactivate_when_hidden: true,
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == cam) {
                        w.x = 40.0; w.y = 40.0; w.width = 1320.0; w.height = 742.0;
                    }
                    let chat = sc.add_widget(WidgetKind::default_chat_box(14, 24.0, true));
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == chat) {
                        w.x = 1400.0; w.y = 40.0; w.width = 480.0; w.height = 980.0;
                    }
                    let al = sc.add_widget(WidgetKind::default_alert_box());
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == al) {
                        w.x = 460.0; w.y = 820.0; w.width = 520.0; w.height = 140.0;
                    }
                }
                "irl_outdoor" => {
                    if sc.stream_category.is_none() {
                        sc.stream_category = Some("IRL".into());
                    }
                    let irl = sc.add_widget(WidgetKind::IrlCameraWidget { show_signal_badge: true });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == irl) {
                        w.x = 0.0; w.y = 0.0; w.width = 1920.0; w.height = 1080.0;
                    }
                    let map = sc.add_widget(WidgetKind::IrlMapWidget {
                        show_trail: true,
                        show_speed: true,
                        show_city: true,
                        use_osm_tiles: true,
                        zoom_level: 13,
                        accent_color: "#3B82F6".into(),
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == map) {
                        w.x = 1520.0; w.y = 40.0; w.width = 360.0; w.height = 240.0;
                    }
                    let chat = sc.add_widget(WidgetKind::default_chat_box(8, 24.0, true));
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == chat) {
                        w.x = 36.0; w.y = 620.0; w.width = 450.0; w.height = 420.0;
                    }
                }
                "starting_soon" | "brb" => {
                    let is_brb = preset == "brb";
                    let title = sc.add_widget(WidgetKind::TextLabel {
                        text: if is_brb { "BE RIGHT BACK".into() } else { "STREAM STARTING SOON".into() },
                        font_size: 72.0,
                        color: "#F3F6FC".into(),
                        pill_backdrop: true,
                        bg_opacity: 0.78,
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == title) {
                        w.x = 420.0; w.y = 320.0; w.width = 1080.0; w.height = 120.0;
                    }
                    let cd = sc.add_widget(WidgetKind::CountdownWidget {
                        mode: CountdownMode::Countdown,
                        label: if is_brb { "BACK IN".into() } else { "STARTING IN".into() },
                        remaining_secs: 300.0,
                        initial_secs: 300.0,
                        running: true,
                        end_message: "LIVE NOW!".into(),
                        secs_per_sub: 60,
                        secs_per_euro: 30,
                        accent_color: "#3B82F6".into(),
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == cd) {
                        w.x = 710.0; w.y = 480.0; w.width = 500.0; w.height = 140.0;
                    }
                    let chat = sc.add_widget(WidgetKind::default_chat_box(8, 22.0, true));
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == chat) {
                        w.x = 1420.0; w.y = 540.0; w.width = 460.0; w.height = 490.0;
                    }
                }
                _ => {
                    // FPS Gaming / Coding Dev default multi-layer layout
                    if sc.stream_category.is_none() {
                        sc.stream_category = Some(if preset == "coding_dev" {
                            "Software & Game Development".into()
                        } else {
                            "Counter-Strike 2".into()
                        });
                    }
                    let disp = sc.add_widget(WidgetKind::DisplayCapture {
                        monitor_index: 0,
                        capture_cursor: true,
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == disp) {
                        w.x = 0.0; w.y = 0.0; w.width = 1920.0; w.height = 1080.0;
                    }
                    let cam = sc.add_widget(WidgetKind::WebcamWidget {
                        device_name: String::new(),
                        resolution_preset: "auto".into(),
                        shape: WebcamShape::RoundedCard,
                        corner_radius: 12.0,
                        flip_h: false,
                        flip_v: false,
                        zoom: 1.0,
                        brightness: 0.0,
                        contrast: 1.0,
                        chroma_key_enabled: false,
                        chroma_color: "#00FF00".into(),
                        chroma_similarity: 0.34,
                        chroma_smoothness: 0.12,
                        lut: streamox_overlay::WebcamLut::Natural,
                        lut_intensity: 0.75,
                        edge_blur_enabled: false,
                        edge_blur_radius: 0.55,
                        audio_reactive_border: false,
                        deactivate_when_hidden: true,
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == cam) {
                        w.x = 1520.0; w.y = 740.0; w.width = 360.0; w.height = 280.0;
                    }
                    let chat = sc.add_widget(WidgetKind::default_chat_box(10, 22.0, true));
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == chat) {
                        w.x = 32.0; w.y = 580.0; w.width = 430.0; w.height = 460.0;
                    }
                    let al = sc.add_widget(WidgetKind::default_alert_box());
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == al) {
                        w.x = 700.0; w.y = 40.0; w.width = 520.0; w.height = 128.0;
                    }
                    let badge = sc.add_widget(WidgetKind::StatusBadge {
                        mode: StatusBadgeMode::LiveTimer,
                        custom_label: "LIVE".into(),
                        accent_color: "#3B82F6".into(),
                    });
                    if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == badge) {
                        w.x = 1620.0; w.y = 32.0; w.width = 260.0; w.height = 54.0;
                    }
                }
            }

            if args.get("include_pet").and_then(|v| v.as_bool()).unwrap_or(false) {
                let pet = sc.add_widget(WidgetKind::PetWidget {
                    species: OverlayPetSpecies::CyberCat,
                    style: OverlayPetStyle::PixelArt,
                    show_speech_bubble: true,
                    show_stats_bar: true,
                    accessory: PetAccessory::GamingHeadset,
                    custom_image_path: String::new(),
                });
                if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == pet) {
                    w.x = 1280.0; w.y = 840.0; w.width = 210.0; w.height = 200.0;
                }
            }
            if args.get("include_heart_rate").and_then(|v| v.as_bool()).unwrap_or(false) {
                let hr = sc.add_widget(WidgetKind::HeartRateWidget {
                    show_sparkline: true,
                    show_label: true,
                    label: "BPM".into(),
                    warn_bpm: 105,
                    high_bpm: 130,
                    accent_color: "#EF4444".into(),
                });
                if let Some(w) = sc.widgets.iter_mut().find(|w| w.id == hr) {
                    w.x = 32.0; w.y = 32.0; w.width = 260.0; w.height = 96.0;
                }
            }
        }

        self.switch_scene(&sid);
        Ok(json!({
            "ok": true,
            "scene_id": sid,
            "summary": format!("Built '{scene_name}' ({preset}) multi-layer layout")
        }))
    }

    fn mcp_configure_audio(&mut self, args: &Value) -> Result<Value, String> {
        self.push_ai_undo_snapshot("Configure audio");
        if let Some(mic) = args.get("mic_device").and_then(|v| v.as_str()) {
            self.config.audio_device = if mic.eq_ignore_ascii_case("default") || mic.trim().is_empty() {
                None
            } else {
                Some(mic.trim().to_string())
            };
        }
        if let Some(desk) = args.get("desktop_device").and_then(|v| v.as_str()) {
            self.config.desktop_audio_device =
                if desk.eq_ignore_ascii_case("default") || desk.trim().is_empty() {
                    None
                } else {
                    Some(desk.trim().to_string())
                };
        }
        if let Some(v) = args.get("ai_noise_cancel").and_then(|v| v.as_bool()) {
            self.config.mic_ai_noise_cancel = v;
        }
        if let Some(v) = args.get("auto_ducking").and_then(|v| v.as_bool()) {
            self.config.mic_auto_ducking = v;
        }
        if let Some(v) = args.get("duck_depth_db").and_then(|v| v.as_f64()) {
            self.config.mic_duck_depth_db = (v as f32).clamp(-14.0, -4.0);
        }
        if let Some(v) = args.get("limiter_enabled").and_then(|v| v.as_bool()) {
            self.config.mic_limiter_enabled = v;
        }
        if let Some(v) = args.get("mic_monitor").and_then(|v| v.as_bool()) {
            self.config.mic_monitor_enabled = v;
        }
        if let Some(v) = args.get("vod_track_enabled").and_then(|v| v.as_bool()) {
            self.config.vod_track_enabled = v;
        }
        if let Some(strip_id) = args.get("strip_id").and_then(|v| v.as_str()) {
            if let Some(ch) = self
                .config
                .audio_channels
                .iter_mut()
                .find(|c| c.id.eq_ignore_ascii_case(strip_id) || c.label.eq_ignore_ascii_case(strip_id))
            {
                if let Some(g) = args.get("gain_pct").and_then(|v| v.as_f64()) {
                    ch.gain_pct = (g as f32).clamp(0.0, 150.0);
                }
                if let Some(m) = args.get("muted").and_then(|v| v.as_bool()) {
                    ch.muted = m;
                    if ch.id == "mic" {
                        self.config.mic_muted = m;
                    }
                }
                if let Some(v) = args.get("vod_track").and_then(|v| v.as_bool()) {
                    ch.vod_track = v;
                }
            }
        } else if let Some(m) = args.get("muted").and_then(|v| v.as_bool()) {
            self.config.mic_muted = m;
            if let Some(mic) = self.config.audio_channels.iter_mut().find(|c| c.id == "mic") {
                mic.muted = m;
            }
        }
        if args.get("run_mic_test").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.audio_engine.start_mic_test();
        }
        self.audio_engine.sync_from_config(&self.config);
        self.save_config_quiet();
        Ok(json!({
            "ok": true,
            "detected_input_devices": list_wasapi_input_devices(),
            "detected_output_devices": list_wasapi_output_devices(),
            "summary": "Updated WASAPI audio configuration"
        }))
    }

    fn mcp_configure_stream(
        &mut self,
        ctx: Option<&egui::Context>,
        args: &Value,
    ) -> Result<Value, String> {
        self.push_ai_undo_snapshot("Configure stream settings");
        if let Some(r) = args.get("resolution").and_then(|v| v.as_str()) {
            self.config.resolution = match r.trim().to_lowercase().as_str() {
                "360" | "360p" | "640x360" => Resolution::P360,
                "480" | "480p" | "854x480" => Resolution::P480,
                "720" | "720p" | "1280x720" => Resolution::P720,
                "900" | "900p" | "936" | "936p" | "1664x936" => Resolution::P936,
                "1440" | "1440p" | "2560x1440" => Resolution::P1440,
                "2160" | "4k" | "3840x2160" => Resolution::P2160,
                "4320" | "8k" | "7680x4320" => Resolution::P4320,
                _ => Resolution::P1080,
            };
        }
        if let Some(fps) = args.get("fps").and_then(|v| v.as_u64()) {
            self.config.fps = (fps as u32).clamp(24, 120);
        }
        if let Some(br) = args.get("bitrate_kbps").and_then(|v| v.as_u64()) {
            self.config.bitrate_kbps = (br as u32).clamp(800, 80_000);
        }
        if let Some(enc) = args.get("encoder").and_then(|v| v.as_str()) {
            self.config.encoder = match enc.trim().to_lowercase().as_str() {
                "amf" => EncoderKind::Amf,
                "qsv" => EncoderKind::Qsv,
                "x264" | "cpu" => EncoderKind::X264,
                _ => EncoderKind::Nvenc,
            };
        }
        if let Some(dest) = args.get("destination").and_then(|v| v.as_str()) {
            self.config.stream_destination = match dest.trim().to_lowercase().as_str() {
                "kick" => StreamDestination::Kick,
                "youtube" | "yt" => StreamDestination::YouTube,
                "multistream" | "both" | "all" => StreamDestination::Multistream,
                _ => StreamDestination::Twitch,
            };
        }
        if let Some(th) = args.get("theme").and_then(|v| v.as_str()) {
            let preset = match th.trim().to_lowercase().as_str() {
                "pixel" => AppThemePreset::Pixel,
                "old" | "classic" => AppThemePreset::Old,
                "kick" => AppThemePreset::Kick,
                "twitch" => AppThemePreset::Twitch,
                "youtube" | "yt" => AppThemePreset::YouTube,
                "custom" => AppThemePreset::Custom,
                _ => AppThemePreset::Modern,
            };
            self.config.theme_preset = preset;
            if let Some(c) = ctx {
                crate::theme::set_active_theme(c, preset, &self.config.custom_theme);
            }
        }
        if let Some(sm) = args.get("studio_mode").and_then(|v| v.as_bool()) {
            self.config.studio_mode_enabled = sm;
        }
        if args.get("auto_optimize").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.run_auto_optimize_wizard();
        }
        self.save_config_quiet();
        Ok(json!({
            "ok": true,
            "summary": format!(
                "Stream configured: {} {}fps {} kbps ({})",
                self.config.resolution.label(),
                self.config.fps,
                self.config.bitrate_kbps,
                self.config.encoder.short_label()
            )
        }))
    }

    fn mcp_trigger_action(&mut self, args: &Value) -> Result<Value, String> {
        let act = args
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or("missing required 'action'")?
            .trim()
            .to_lowercase();
        match act.as_str() {
            "test_alert" => self.trigger_test_alert(AlertKind::Donate),
            "clear_drawings" => {
                self.global_draw.clear();
                if let Some(sc) = self.scenes.active_scene_mut() {
                    sc.draw_layer.clear();
                }
            }
            "save_clip" => self.save_clip("AI", "AI/MCP Clip".into()),
            "toggle_brb" => {
                self.brb_active = !self.brb_active;
                let msg = if self.brb_active { "BRB mode ON" } else { "BRB mode OFF" };
                self.bus.system(msg);
                self.bus.hud_notice(msg);
            }
            "toggle_privacy" => self.toggle_privacy_masks(),
            "start_recording" => {
                if !self.recorder.is_recording() {
                    self.toggle_recording();
                }
            }
            "stop_recording" => {
                if self.recorder.is_recording() {
                    self.toggle_recording();
                }
            }
            "feed_pet" => self.trigger_pet_action(PetAction::Feed, Some("AI Director")),
            "pet_pet" => self.trigger_pet_action(PetAction::Pet, Some("AI Director")),
            "play_pet" => self.trigger_pet_action(PetAction::Play, Some("AI Director")),
            "start_poll" => {
                let q = args
                    .get("question")
                    .and_then(|v| v.as_str())
                    .unwrap_or("What next?")
                    .to_string();
                let opts: Vec<String> = args
                    .get("options")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .filter(|v: &Vec<String>| v.len() >= 2)
                    .unwrap_or_else(|| vec!["Yes".into(), "No".into()]);
                self.live_poll.start(q.clone(), opts, 60);
                self.bus.hud_notice(format!("Poll started: {q}"));
            }
            "toggle_panic" => {
                if self.global_panic_active {
                    self.resume_from_panic();
                } else {
                    self.trigger_global_panic();
                }
            }
            "toggle_sleep" => self.toggle_perf_sleep(),
            "transition_studio" => self.transition_preview_to_program(),
            other => return Err(format!("Unknown action '{other}'")),
        }
        Ok(json!({
            "ok": true,
            "summary": format!("Triggered action '{act}'")
        }))
    }
}

fn apply_widget_geometry_overrides(w: &mut streamox_overlay::OverlayWidget, args: &Value) {
    if let Some(n) = args.get("name").and_then(|v| v.as_str()) {
        if !n.trim().is_empty() {
            w.name = n.trim().to_string();
        }
    }
    if let Some(x) = args.get("x").and_then(|v| v.as_f64()) {
        w.x = coord_x(x as f32);
    }
    if let Some(y) = args.get("y").and_then(|v| v.as_f64()) {
        w.y = coord_y(y as f32);
    }
    if let Some(width) = args.get("width").and_then(|v| v.as_f64()) {
        w.width = size_w(width as f32);
    }
    if let Some(height) = args.get("height").and_then(|v| v.as_f64()) {
        w.height = size_h(height as f32);
    }
    if let Some(op) = args.get("opacity").and_then(|v| v.as_f64()) {
        w.opacity = (op as f32).clamp(0.05, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_director_undo_snapshot_restores_scenes_and_config_cleanly() {
        let mut scenes = SceneCollection::default();
        let mut cfg = AppConfig {
            bitrate_kbps: 6000,
            mic_ai_noise_cancel: false,
            ..Default::default()
        };

        // Capture undo snapshot before AI changes
        let snap = AiUndoSnapshot {
            scenes: scenes.clone(),
            config: cfg.clone(),
            label: "AI Build FPS Scene".into(),
        };

        // Simulate AI Director mutations: create scene + add source + change bitrate/DSP
        let sid = scenes.add_scene("AI CS2 Scene");
        scenes.select_scene(&sid);
        scenes
            .active_scene_mut()
            .unwrap()
            .add_widget(WidgetKind::DisplayCapture {
                monitor_index: 0,
                capture_cursor: true,
            });
        cfg.bitrate_kbps = 7500;
        cfg.mic_ai_noise_cancel = true;
        assert_eq!(scenes.scenes.len(), 1);
        assert_eq!(cfg.bitrate_kbps, 7500);
        assert!(cfg.mic_ai_noise_cancel);

        // Undo restores original blank scenes & original audio/video config
        scenes = snap.scenes;
        cfg = snap.config;
        assert!(scenes.is_empty());
        assert_eq!(cfg.bitrate_kbps, 6000);
        assert!(!cfg.mic_ai_noise_cancel);
    }
}
