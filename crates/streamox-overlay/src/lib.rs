// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Overlay scene collection, themes, widgets, media cache, `.soxpack`, and egui rendering/editing.

pub mod media;
pub mod obs_importer;
pub mod pets_sprites;
pub mod renderer;
pub mod scene;
pub mod soxpack;

pub use media::OverlayMediaCache;
pub use obs_importer::{
    import_obs_scene_file, import_obs_scene_json, merge_obs_import_into, scan_obs_scene_files,
    ObsImportResult,
};
pub use pets_sprites::{sprite_16x16, PetAnimFrame};
pub use renderer::{
    parse_donation_amount_eur, render_clean_surface_with_state, render_draw_layer,
    render_overlay_canvas, DrawEditorState, OverlayChatMessage, OverlayEditorState,
    StageAlertPreview, StageGiveawayPreview, StageHeartRateState, StageIrlMapState,
    StageIrlPreview, StageMiniGamePreview, StagePetPreview, StagePollOption, StagePollPreview,
    StageRaceRacer, StageReplayPreview, StageTransitionStyle, StageVisualState,
};
pub use scene::{
    days_since_date_str, ease_out_cubic, ensure_readable_on_dark, evaluate_layer_animation,
    fallback_user_color, format_alert_template, format_timer_secs, parse_hex_color, win_rate_pct,
    AlertEntranceAnim, AlertVisualStyle, AnimFrameTransform, CountdownMode, CounterMode, DrawLayer,
    DrawStroke, DrawStrokeKind, DrawTool, EntranceAnim, IdleAnim, LayerAnimation, LayerBlendMode,
    LayerStyle, OverlayPetSpecies, OverlayPetStyle, OverlayScene, OverlayTheme, OverlayWidget,
    PetAccessory, PrivacyMaskMode, PrivacyPreset, SceneCollection, SceneSourceBinding,
    SourceFilter, SourceFilterKind, StatusBadgeMode, WebcamLut, WebcamShape, WidgetKind,
    DEFAULT_DRAW_FADE_SECS,
};
pub use soxpack::{export_soxpack, import_soxpack, ExportSummary, ImportMode, ImportSummary};
