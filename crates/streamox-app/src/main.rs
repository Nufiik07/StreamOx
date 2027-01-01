// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod chat_pacing;
mod emotes;
mod i18n;
mod icons;
mod logo;
mod map_tiles;
mod mcp_dispatch;
mod sys_stats;
mod theme;
mod ui;
mod updater;
mod win_hud;

use std::sync::Arc;
use streamox_core::{AppConfig, EventBus};
use streamox_engine::{FfmpegBackend, RealAudioEngine};
use streamox_overlay::SceneCollection;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?,
    );

    let capture_dir: Option<std::path::PathBuf> = {
        let mut args = std::env::args().skip(1);
        let mut found = None;
        while let Some(a) = args.next() {
            if a == "--capture-screenshots" {
                found = Some(
                    args.next()
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(|| std::path::PathBuf::from("docs/screenshots")),
                );
            }
        }
        found
    };

    let (data_dir, portable_mode) = streamox_core::resolve_runtime_data_dir();
    let _ = std::env::set_current_dir(&data_dir);
    let config_path = data_dir.join("config.toml");
    let is_fresh_config = !config_path.exists()
        && !streamox_core::appdata_data_dir().join("config.toml").exists();
    let mut config = if capture_dir.is_some() {
        AppConfig::default()
    } else {
        AppConfig::load_or_default(&config_path)
    };
    if is_fresh_config && capture_dir.is_none() {
        config.encoder = streamox_engine::detect_best_hardware_encoder();
    }
    config.workspace_mode = config.startup_mode;
    let scenes = if capture_dir.is_some() {
        SceneCollection::default()
    } else {
        SceneCollection::load_or_default(&config.scene_path)
    };
    let bus = EventBus::default();
    if portable_mode {
        bus.log(format!("Portable Mode active (portable.txt detected) -> {}", data_dir.display()));
    } else {
        bus.log(format!("Config path: {}", config_path.display()));
    }
    let audio_engine = RealAudioEngine::start(&config);
    let backend = FfmpegBackend::with_audio_engine(bus.clone(), audio_engine.clone());
    let ffmpeg_version = rt.block_on(streamox_engine::check_ffmpeg_available());
    let icon = Arc::new(logo::build_window_icon());

    let init_title = config.brand_identity().window_title;
    let init_size = if capture_dir.is_some() {
        [1280.0, 720.0]
    } else {
        [1400.0, 860.0]
    };
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(init_title)
            .with_icon(icon)
            .with_inner_size(init_size)
            .with_min_inner_size([360.0, 480.0]),
        ..Default::default()
    };

    let mut app = app::StreamOxApp::new(rt, bus, backend, audio_engine, config, config_path, scenes, ffmpeg_version);
    if let Some(dir) = capture_dir {
        app.enable_screenshot_capture_mode(dir);
    }
    eframe::run_native(
        "StreamOx",
        native,
        Box::new(move |cc| Ok(Box::new(app.init(&cc.egui_ctx)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))
}
