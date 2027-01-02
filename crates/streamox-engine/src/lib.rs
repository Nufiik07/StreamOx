// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! FFmpeg streaming backend, live preview & webcam capture, RNNoise DSP, local recording,
//! vertical 9:16 clipper, native TTS, window/game enumeration, per-app audio mixer & Auto-Optimize.

pub mod audio_mixer;
pub mod devices;
pub mod discord_rpc;
pub mod discord_streamer_mode;
pub mod dsp;
pub mod ffmpeg;
pub mod monitors;
pub mod optimizer;
pub mod phone_cam;
pub mod preview;
pub mod process_loopback;
pub mod progress;
pub mod recorder;
pub mod replay;
pub mod tts;
pub mod video_source;
pub mod wasapi_audio;
pub mod webcam;
pub mod windows_enum;

pub use audio_mixer::{
    compute_strip_meter, discover_audio_app_channels, supports_process_loopback, vod_excluded_count,
};
pub use devices::{
    check_ffmpeg_available, list_dshow_audio_devices, list_dshow_video_devices,
    parse_dshow_audio_devices, parse_dshow_video_devices,
};
pub use discord_rpc::{
    build_set_activity_payload, decode_ipc_frame, encode_ipc_frame, resolve_stream_url,
    unix_now_secs, DiscordPresenceSnapshot, DiscordRpcManager, IPC_OP_CLOSE, IPC_OP_FRAME,
    IPC_OP_HANDSHAKE,
};
pub use discord_streamer_mode::{
    is_discord_running, parse_hotkey_vk_combo, send_hotkey_combo_raw,
    DiscordStreamerModeController, StreamerModeResult, DEFAULT_DISCORD_STREAMER_MODE_HOTKEY,
};
pub use dsp::{
    apply_limiter, compute_peak_dbfs, compute_rms_dbfs, db_to_linear, dbfs_to_meter,
    mix_stereo_frame, MicDspProcessor, MicDspSettings, MixedStereoFrame, AUDIO_FRAME_SAMPLES,
    AUDIO_SAMPLE_RATE, FLOOR_DBFS, LIMITER_CEILING,
};
pub use ffmpeg::{
    build_ffmpeg_args, build_ffmpeg_args_for_monitors, build_ffmpeg_args_with_overlay,
    build_ffmpeg_args_with_pipes, redact_ffmpeg_args, FfmpegBackend,
};
pub use monitors::{
    fallback_primary_monitor, gdigrab_desktop_args, list_monitors, resolve_active_monitor,
    resolve_monitor, MonitorInfo,
};
pub use optimizer::{
    detect_best_hardware_encoder, encoder_from_gpu_name, run_auto_optimize, IngestPing,
    OptimizeReport,
};
pub use phone_cam::{
    detect_lan_ip, extract_next_jpeg_frame, format_phone_cam_qr_payload, transform_phone_rgba,
    transform_phone_rgba_into, PhoneCameraFrame, PhoneCameraReceiver, DEFAULT_PHONE_CAM_PORT,
};
pub use preview::{
    downscale_rgba_if_needed, BoundedFrameQueue, PreviewCapture, PreviewFrame, PreviewTarget,
    FRAME_QUEUE_CAP, MAX_PREVIEW_TEX_H, MAX_PREVIEW_TEX_W, PREVIEW_HEIGHT, PREVIEW_WIDTH,
};
pub use recorder::{
    build_recorder_args, build_recorder_args_for_monitors, recordings_output_dir, LocalRecorder,
};
pub use replay::{HypeConfig, HypeDetector, ReplayBuffer};
pub use tts::{filter_profanity_words, list_windows_tts_voices, TtsEngine, TtsRequest};
pub use video_source::{
    build_video_decode_args, VideoDecodeSpec, VideoLayerFrame, VideoSourcePlayer,
};
pub use wasapi_audio::{
    any_monitoring_active, default_wasapi_input_name, default_wasapi_output_name,
    is_desktop_monitor_feedback_loop, list_wasapi_input_devices, list_wasapi_output_devices,
    route_channel_stereo, spawn_named_pipe_audio_feeder, synthesize_chime_stereo_48k,
    AudioDiagnostic, AudioMeterSnapshot, AudioPipeFeederHandle, ChannelMeterState,
    RealAudioEngine,
};
pub use webcam::{
    apply_lut_pixel, build_webcam_ffmpeg_args, process_webcam_frame, process_webcam_frame_into,
    WebcamCapture, WebcamEffectParams, WebcamFrame, WebcamLutPreset, WebcamResolutionPreset,
    WEBCAM_H, WEBCAM_W,
};
pub use windows_enum::{
    deduplicate_windows, find_fullscreen_window, get_foreground_exe, get_foreground_window_info,
    list_visible_windows, matches_process_list, resolve_matching_window, WindowInfo,
};
