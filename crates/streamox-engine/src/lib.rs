// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! FFmpeg streaming backend, live preview & webcam capture, RNNoise DSP, local recording,
//! vertical 9:16 clipper, native TTS, window/game enumeration, per-app audio mixer & Auto-Optimize.

pub mod audio_mixer;
pub mod devices;
pub mod dsp;
pub mod ffmpeg;
pub mod optimizer;
pub mod preview;
pub mod progress;
pub mod recorder;
pub mod replay;
pub mod tts;
pub mod video_source;
pub mod webcam;
pub mod windows_enum;

pub use audio_mixer::{
    compute_strip_meter, discover_audio_app_channels, supports_process_loopback, vod_excluded_count,
};
pub use devices::{
    check_ffmpeg_available, list_dshow_audio_devices, list_dshow_video_devices,
    parse_dshow_audio_devices, parse_dshow_video_devices,
};
pub use dsp::{apply_limiter, db_to_linear, MicDspProcessor, MicDspSettings, LIMITER_CEILING};
pub use ffmpeg::{build_ffmpeg_args, build_ffmpeg_args_with_overlay, FfmpegBackend};
pub use optimizer::{encoder_from_gpu_name, run_auto_optimize, IngestPing, OptimizeReport};
pub use preview::{PreviewCapture, PreviewFrame, PreviewTarget, PREVIEW_HEIGHT, PREVIEW_WIDTH};
pub use recorder::LocalRecorder;
pub use replay::{HypeConfig, HypeDetector, ReplayBuffer};
pub use tts::{filter_profanity_words, list_windows_tts_voices, TtsEngine, TtsRequest};
pub use video_source::{
    build_video_decode_args, VideoDecodeSpec, VideoLayerFrame, VideoSourcePlayer,
};
pub use webcam::{
    process_webcam_frame, WebcamCapture, WebcamEffectParams, WebcamFrame, WEBCAM_H, WEBCAM_W,
};
pub use windows_enum::{get_foreground_exe, list_visible_windows, matches_process_list, WindowInfo};
