// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Native Model Context Protocol (MCP) JSON-RPC 2.0 server library for StreamOx.
//!
//! Shared between:
//! - The built-in HTTP `/mcp` endpoint inside `streamox-remote` (`http://127.0.0.1:8787/mcp`)
//! - The standalone stdio binary `streamox-mcp.exe` (for Claude Code, Claude Desktop, Codex, Cursor)
//! - The in-app AI Director (`Ctrl+K`) inside `streamox-app`
//!
//! SECURITY INVARIANT: Credentials (`stream_key`, `kick_stream_key`, `youtube_stream_key`,
//! `twitch_oauth_token`, API keys, PINs) are NEVER exposed in any MCP tool or resource response,
//! and `start_stream` is intentionally excluded so an AI agent cannot take the streamer live
//! without explicit user confirmation.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use streamox_core::AppConfig;
use tokio::sync::oneshot;

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
pub const MCP_SERVER_NAME: &str = "streamox-mcp";
pub const MCP_SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Standard JSON-RPC 2.0 request envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    #[serde(default = "default_jsonrpc")]
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

fn default_jsonrpc() -> String {
    "2.0".into()
}

/// Standard JSON-RPC 2.0 error object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Standard JSON-RPC 2.0 response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// Request bridged from the `/mcp` HTTP endpoint into `StreamOxApp` on the main UI thread.
pub struct McpToolBridgeRequest {
    pub tool_name: String,
    pub arguments: Value,
    pub reply_tx: oneshot::Sender<Result<Value, String>>,
}

/// Full MCP `tools/list` schema catalog (strictly excludes `start_stream`).
pub fn mcp_tools_list() -> Vec<Value> {
    vec![
        json!({
            "name": "streamox_get_state",
            "description": "Inspect current StreamOx scenes, active scene, all sources/layers with x/y/width/height/visibility/filters, real detected Windows WASAPI audio input/output devices, live mixer strip states & dB meters, video/encoder/platform config, and live stream telemetry. All credentials and keys are strictly redacted.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        }),
        json!({
            "name": "streamox_create_scene",
            "description": "Create a new scene in StreamOx, optionally binding a stream category, title override, and initial sources, and optionally switching to it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Scene display name (e.g. 'CS2 Competitive', 'Just Chatting')." },
                    "category": { "type": "string", "description": "Optional stream category bound to this scene (e.g. 'Counter-Strike 2', 'Just Chatting')." },
                    "title_override": { "type": "string", "description": "Optional stream title override when switching to this scene." },
                    "switch_to": { "type": "boolean", "description": "Switch to the new scene immediately (default true)." },
                    "sources": {
                        "type": "array",
                        "description": "Optional initial source descriptors to add to the scene.",
                        "items": { "type": "object" }
                    }
                },
                "required": ["name"]
            }
        }),
        json!({
            "name": "streamox_switch_scene",
            "description": "Switch the active scene (or Preview scene in Studio Mode) by scene id or name.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string", "description": "Scene name or ID." }
                },
                "required": ["scene"]
            }
        }),
        json!({
            "name": "streamox_delete_scene",
            "description": "Delete a scene by id or name.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string", "description": "Scene name or ID." }
                },
                "required": ["scene"]
            }
        }),
        json!({
            "name": "streamox_set_category",
            "description": "Set the live stream category, optional stream title, and optional tags.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "category": { "type": "string", "description": "Category name (e.g. 'Counter-Strike 2', 'IRL', 'Just Chatting')." },
                    "title": { "type": "string", "description": "Optional stream title." },
                    "tags": { "type": "string", "description": "Optional comma-separated tags." }
                },
                "required": ["category"]
            }
        }),
        json!({
            "name": "streamox_add_source",
            "description": "Add a source or native StreamOx overlay widget to the active (or specified) scene with normalized 0..1 coordinates (x, y, width, height) and custom styling.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string", "description": "Target scene name or ID (defaults to active scene)." },
                    "kind": {
                        "type": "string",
                        "description": "Source type: display_capture, window_capture, game_capture, webcam, chat_box, alert_box, text_label, goal_bar, status_badge, pet, counter, countdown, poll, privacy_mask, irl_map, heart_rate, youtube, browser, color_source, image, video, audio_input, audio_output, app_audio."
                    },
                    "name": { "type": "string", "description": "Custom layer name." },
                    "x": { "type": "number", "description": "Normalized left X (0.0..1.0)." },
                    "y": { "type": "number", "description": "Normalized top Y (0.0..1.0)." },
                    "width": { "type": "number", "description": "Normalized width (0.05..1.0)." },
                    "height": { "type": "number", "description": "Normalized height (0.05..1.0)." },
                    "opacity": { "type": "number", "description": "Opacity 0.0..1.0." },
                    "text": { "type": "string", "description": "Optional text/title/label." },
                    "theme": { "type": "string", "description": "Optional overlay theme (obsidian_glass, esports_sharp, cyber_cobalt, kick_neon, twitch_vapor, pixel_8bit, minimal_clean, youtube_crimson, synthwave_84, sakura_soft, terminal_hacker, gold_luxury, arctic_ice)." },
                    "shape": { "type": "string", "description": "Optional webcam shape (rectangle, rounded, circle, hexagon)." },
                    "color": { "type": "string", "description": "Optional hex color (e.g. '#3B82F6')." },
                    "url": { "type": "string", "description": "Optional URL for browser or YouTube source." },
                    "species": { "type": "string", "description": "Optional Stream Pet species (cat, dog, fox, frog, duck, dragon)." },
                    "monitor_index": { "type": "integer", "description": "Optional display index for display_capture (0 = Display 1)." }
                },
                "required": ["kind"]
            }
        }),
        json!({
            "name": "streamox_update_source",
            "description": "Update an existing source's position, size, opacity, visibility, lock state, name, or text.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string", "description": "Scene name or ID (defaults to active scene)." },
                    "source": { "type": "string", "description": "Source ID or name." },
                    "name": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "opacity": { "type": "number" },
                    "visible": { "type": "boolean" },
                    "locked": { "type": "boolean" },
                    "text": { "type": "string" }
                },
                "required": ["source"]
            }
        }),
        json!({
            "name": "streamox_remove_source",
            "description": "Remove a source from the active or specified scene by ID or name.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string" },
                    "source": { "type": "string" }
                },
                "required": ["source"]
            }
        }),
        json!({
            "name": "streamox_add_filter",
            "description": "Attach a visual or audio filter to a source (crop_pad, chroma_key, color_correction, corner_border, blur_privacy, shadow_glow, audio_rnnoise, audio_gain, audio_limiter).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string" },
                    "source": { "type": "string" },
                    "filter": { "type": "string", "description": "Filter type name." }
                },
                "required": ["source", "filter"]
            }
        }),
        json!({
            "name": "streamox_build_layout_preset",
            "description": "Assemble a complete multi-layer broadcast scene in ONE call (e.g. 'fps_gaming', 'just_chatting', 'irl_outdoor', 'starting_soon', 'brb', 'coding_dev'). Automatically places display/game capture, webcam, chat, alerts, badges, and theme styling cleanly.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": {
                        "type": "string",
                        "description": "Preset kind: fps_gaming, just_chatting, irl_outdoor, starting_soon, brb, coding_dev."
                    },
                    "scene_name": { "type": "string", "description": "Optional custom scene name." },
                    "category": { "type": "string", "description": "Optional category (e.g. 'Counter-Strike 2')." },
                    "overlay_theme": { "type": "string", "description": "Optional overlay theme name." },
                    "include_pet": { "type": "boolean", "description": "Include an interactive Stream Pet." },
                    "include_heart_rate": { "type": "boolean", "description": "Include a Heart Rate BPM widget." }
                },
                "required": ["preset"]
            }
        }),
        json!({
            "name": "streamox_configure_audio",
            "description": "Configure Windows WASAPI microphone/desktop devices, strip gain (0-150%), mute, AI Noise Cancel (RNNoise), Auto-Ducking, Peak Limiter, Mic Monitor, and VOD Track exclusion.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mic_device": { "type": "string", "description": "WASAPI microphone name (or 'default')." },
                    "desktop_device": { "type": "string", "description": "WASAPI output loopback device name (or 'default')." },
                    "strip_id": { "type": "string", "description": "Mixer strip ID ('mic', 'game', 'discord', 'spotify') to adjust." },
                    "gain_pct": { "type": "number", "description": "Strip gain 0..150%." },
                    "muted": { "type": "boolean" },
                    "vod_track": { "type": "boolean", "description": "Include strip in Twitch VOD Track 2 (false = DMCA safe excluded)." },
                    "ai_noise_cancel": { "type": "boolean" },
                    "auto_ducking": { "type": "boolean" },
                    "duck_depth_db": { "type": "number", "description": "-14.0 to -4.0 dB." },
                    "limiter_enabled": { "type": "boolean" },
                    "mic_monitor": { "type": "boolean" },
                    "vod_track_enabled": { "type": "boolean" },
                    "run_mic_test": { "type": "boolean", "description": "Trigger a 3-second real mic signal check." }
                }
            }
        }),
        json!({
            "name": "streamox_configure_stream",
            "description": "Configure video resolution, FPS, bitrate, hardware encoder, platform destination, app theme, or trigger Auto-Optimize PC.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "resolution": { "type": "string", "description": "1080p, 900p, or 720p." },
                    "fps": { "type": "integer", "description": "30 or 60." },
                    "bitrate_kbps": { "type": "integer", "description": "2500..8000." },
                    "encoder": { "type": "string", "description": "nvenc, amf, qsv, or x264." },
                    "destination": { "type": "string", "description": "twitch, kick, youtube, or multistream." },
                    "theme": { "type": "string", "description": "modern, pixel, old, kick, twitch, youtube, or custom." },
                    "studio_mode": { "type": "boolean" },
                    "auto_optimize": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "streamox_trigger_action",
            "description": "Trigger a safe live studio action: test_alert, clear_drawings, save_clip, toggle_brb, toggle_privacy, start_recording, stop_recording, feed_pet, pet_pet, play_pet, start_poll, toggle_panic, toggle_sleep, transition_studio.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string" },
                    "question": { "type": "string", "description": "Optional poll question (for start_poll)." },
                    "options": { "type": "array", "items": { "type": "string" }, "description": "Optional poll options (for start_poll)." }
                },
                "required": ["action"]
            }
        }),
    ]
}

/// MCP resources exposed for read-only inspection.
pub fn mcp_resources_list() -> Vec<Value> {
    vec![
        json!({
            "uri": "streamox://state",
            "name": "StreamOx Full Studio State (Redacted)",
            "description": "Live scenes, sources, WASAPI audio devices & meters, video settings, and broadcast status (secrets stripped).",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "streamox://scenes",
            "name": "StreamOx Scene Collection",
            "description": "All scenes and layers currently configured in StreamOx.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "streamox://audio",
            "name": "StreamOx WASAPI Audio Engine & Mixer",
            "description": "Real detected Windows WASAPI devices, DSP flags, and live dBFS meter readings.",
            "mimeType": "application/json"
        }),
    ]
}

/// Strictly builds a redacted config summary — NEVER includes stream keys, OAuth tokens, API keys, or PINs.
pub fn build_redacted_config_summary(cfg: &AppConfig) -> Value {
    json!({
        "destination": cfg.active_destination_label(),
        "twitch_channel": cfg.twitch_channel,
        "kick_channel": cfg.kick_channel,
        "youtube_channel": cfg.youtube_channel_or_video,
        "stream_title": cfg.stream_title,
        "stream_category": cfg.stream_category,
        "stream_tags": cfg.stream_tags,
        "resolution": cfg.resolution.label(),
        "fps": cfg.fps,
        "bitrate_kbps": cfg.bitrate_kbps,
        "encoder": cfg.encoder.short_label(),
        "capture_backend": cfg.capture_backend.label(),
        "capture_monitor": cfg.capture_monitor,
        "capture_window": cfg.capture_window,
        "bandwidth_test": cfg.bandwidth_test,
        "theme_preset": cfg.theme_preset.label(),
        "workspace_mode": cfg.workspace_mode.label(),
        "studio_mode_enabled": cfg.studio_mode_enabled,
        "perf_sleep_enabled": cfg.perf_sleep_enabled,
        "composite_overlays_into_stream": cfg.composite_overlays_into_stream,
        "audio": {
            "mic_device": cfg.audio_device.as_deref().unwrap_or("System Default"),
            "desktop_device": cfg.desktop_audio_device.as_deref().unwrap_or("System Default"),
            "audio_bitrate_kbps": cfg.audio_bitrate_kbps,
            "mic_muted": cfg.mic_muted,
            "mic_monitor_enabled": cfg.mic_monitor_enabled,
            "ai_noise_cancel": cfg.mic_ai_noise_cancel,
            "auto_ducking": cfg.mic_auto_ducking,
            "duck_depth_db": cfg.mic_duck_depth_db,
            "limiter_enabled": cfg.mic_limiter_enabled,
            "vod_track_enabled": cfg.vod_track_enabled,
            "channels": cfg.audio_channels,
        },
        "credentials_configured": {
            "twitch_stream_key": !cfg.stream_key.trim().is_empty(),
            "twitch_oauth": cfg.has_twitch_auth(),
            "kick_stream_key": !cfg.kick_stream_key.trim().is_empty(),
            "youtube_stream_key": !cfg.youtube_stream_key.trim().is_empty(),
        }
    })
}

/// Recursively strips any key that could leak a secret/credential before returning over MCP.
pub fn sanitize_mcp_value(val: &mut Value) {
    match val {
        Value::Object(map) => {
            let forbidden_keys: Vec<String> = map
                .keys()
                .filter(|k| {
                    let lk = k.to_lowercase();
                    lk.contains("stream_key")
                        || lk.contains("oauth")
                        || lk.contains("api_key")
                        || lk.contains("secret")
                        || lk.contains("password")
                        || lk.contains("pulsoid_token")
                        || lk == "token"
                        || lk == "pin"
                })
                .cloned()
                .collect();
            for k in forbidden_keys {
                // Allow boolean flags under credentials_configured
                if let Some(v) = map.get(&k) {
                    if v.is_boolean() {
                        continue;
                    }
                }
                map.remove(&k);
            }
            for v in map.values_mut() {
                sanitize_mcp_value(v);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                sanitize_mcp_value(item);
            }
        }
        _ => {}
    }
}

/// Generates ready-to-paste `mcpServers` JSON for Claude Desktop / Claude Code / Codex / Cursor.
pub fn build_claude_codex_mcp_config_json(exe_path: &str, port: u16) -> String {
    serde_json::to_string_pretty(&json!({
        "mcpServers": {
            "streamox": {
                "command": exe_path,
                "args": [],
                "env": {
                    "STREAMOX_MCP_URL": format!("http://127.0.0.1:{port}/mcp")
                }
            }
        }
    }))
    .unwrap_or_default()
}

/// Handles a single MCP JSON-RPC 2.0 request using a supplied tool execution callback.
/// Returns `None` for JSON-RPC notifications (such as `notifications/initialized`).
pub fn handle_mcp_request<F>(req: &JsonRpcRequest, execute_tool: F) -> Option<JsonRpcResponse>
where
    F: FnOnce(&str, &Value) -> Result<Value, String>,
{
    let is_notification = req.id.is_none() || req.method.starts_with("notifications/");
    let id = req.id.clone().unwrap_or(Value::Null);

    match req.method.as_str() {
        "initialize" => Some(JsonRpcResponse::ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": MCP_SERVER_NAME,
                    "version": MCP_SERVER_VERSION
                }
            }),
        )),
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => Some(JsonRpcResponse::ok(id, json!({}))),
        "tools/list" => Some(JsonRpcResponse::ok(id, json!({ "tools": mcp_tools_list() }))),
        "resources/list" => Some(JsonRpcResponse::ok(
            id,
            json!({ "resources": mcp_resources_list() }),
        )),
        "resources/read" => {
            let uri = req
                .params
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or("streamox://state");
            match execute_tool("streamox_get_state", &json!({})) {
                Ok(mut val) => {
                    sanitize_mcp_value(&mut val);
                    let scoped = match uri {
                        "streamox://scenes" => val.get("scenes").cloned().unwrap_or(val),
                        "streamox://audio" => val.get("audio").cloned().unwrap_or(val),
                        _ => val,
                    };
                    let text = serde_json::to_string_pretty(&scoped).unwrap_or_default();
                    Some(JsonRpcResponse::ok(
                        id,
                        json!({
                            "contents": [{
                                "uri": uri,
                                "mimeType": "application/json",
                                "text": text
                            }]
                        }),
                    ))
                }
                Err(e) => Some(JsonRpcResponse::err(id, -32000, e)),
            }
        }
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.is_empty() {
                return Some(JsonRpcResponse::err(id, -32602, "missing tool name"));
            }
            if name == "start_stream" || name == "streamox_start_stream" {
                return Some(JsonRpcResponse::ok(
                    id,
                    json!({
                        "isError": true,
                        "content": [{
                            "type": "text",
                            "text": "Blocked by StreamOx safety guardrail: going live requires explicit in-app user confirmation."
                        }]
                    }),
                ));
            }
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match execute_tool(name, &args) {
                Ok(mut val) => {
                    sanitize_mcp_value(&mut val);
                    let text = serde_json::to_string_pretty(&val).unwrap_or_default();
                    Some(JsonRpcResponse::ok(
                        id,
                        json!({
                            "isError": false,
                            "content": [{
                                "type": "text",
                                "text": text
                            }],
                            "structuredContent": val
                        }),
                    ))
                }
                Err(e) => Some(JsonRpcResponse::ok(
                    id,
                    json!({
                        "isError": true,
                        "content": [{
                            "type": "text",
                            "text": e
                        }]
                    }),
                )),
            }
        }
        other => {
            if is_notification {
                None
            } else {
                Some(JsonRpcResponse::err(
                    id,
                    -32601,
                    format!("Method not found: {other}"),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_protocol() {
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(1)),
            method: "initialize".into(),
            params: json!({}),
        };
        let init_res = handle_mcp_request(&init_req, |_, _| Ok(json!({}))).unwrap();
        assert!(init_res.error.is_none());
        let res = init_res.result.unwrap();
        assert_eq!(res["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(res["serverInfo"]["name"], MCP_SERVER_NAME);

        let list_req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(2)),
            method: "tools/list".into(),
            params: json!({}),
        };
        let list_res = handle_mcp_request(&list_req, |_, _| Ok(json!({}))).unwrap();
        let tools = list_res.result.unwrap()["tools"].as_array().unwrap().clone();
        assert!(tools.len() >= 9);
        // Guardrail: start_stream must NEVER be exposed!
        assert!(!tools
            .iter()
            .any(|t| t["name"].as_str().unwrap_or("").contains("start_stream")));
        assert!(tools.iter().any(|t| t["name"] == "streamox_get_state"));
        assert!(tools.iter().any(|t| t["name"] == "streamox_create_scene"));
        assert!(tools.iter().any(|t| t["name"] == "streamox_add_source"));
        assert!(tools.iter().any(|t| t["name"] == "streamox_configure_audio"));
    }

    #[test]
    fn mcp_secret_redaction_guardrail_never_leaks_keys_or_tokens() {
        let cfg = AppConfig {
            twitch_channel: "nufiiik".into(),
            stream_key: "live_99999_SUPER_SECRET_TWITCH_KEY".into(),
            twitch_oauth_token: "oauth:SUPER_SECRET_OAUTH_TOKEN".into(),
            kick_stream_key: "sk_kick_SUPER_SECRET_KICK_KEY".into(),
            youtube_stream_key: "yt_SUPER_SECRET_YOUTUBE_KEY".into(),
            youtube_api_key: "AIzaSySUPER_SECRET_YT_API".into(),
            ai_api_key: "sk-ant-SUPER_SECRET_ANTHROPIC_KEY".into(),
            ..Default::default()
        };

        let summary = build_redacted_config_summary(&cfg);
        let serialized = serde_json::to_string(&summary).unwrap();
        assert!(serialized.contains("nufiiik"));
        assert!(!serialized.contains("SUPER_SECRET_TWITCH_KEY"));
        assert!(!serialized.contains("SUPER_SECRET_OAUTH_TOKEN"));
        assert!(!serialized.contains("SUPER_SECRET_KICK_KEY"));
        assert!(!serialized.contains("SUPER_SECRET_YOUTUBE_KEY"));
        assert!(!serialized.contains("SUPER_SECRET_YT_API"));
        assert!(!serialized.contains("SUPER_SECRET_ANTHROPIC_KEY"));

        // Even if a buggy caller tried to return a raw secret field, sanitize_mcp_value strips it!
        let call_req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(3)),
            method: "tools/call".into(),
            params: json!({
                "name": "streamox_get_state",
                "arguments": {}
            }),
        };
        let call_res = handle_mcp_request(&call_req, |_, _| {
            Ok(json!({
                "ok": true,
                "stream_key": "live_MUST_BE_STRIPPED",
                "nested": {
                    "oauth_token": "oauth:MUST_BE_STRIPPED",
                    "ai_api_key": "sk-MUST_BE_STRIPPED",
                    "safe_field": "visible"
                }
            }))
        })
        .unwrap();
        let txt = serde_json::to_string(&call_res).unwrap();
        assert!(txt.contains("visible"));
        assert!(!txt.contains("MUST_BE_STRIPPED"));
    }

    #[test]
    fn mcp_blocks_start_stream_and_generates_claude_config() {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(4)),
            method: "tools/call".into(),
            params: json!({ "name": "start_stream", "arguments": {} }),
        };
        let res = handle_mcp_request(&req, |_, _| Ok(json!({}))).unwrap();
        assert_eq!(res.result.unwrap()["isError"], true);

        let snippet = build_claude_codex_mcp_config_json(
            r"C:\Projects\streamox\target\release\streamox-mcp.exe",
            8787,
        );
        assert!(snippet.contains("mcpServers"));
        assert!(snippet.contains("streamox-mcp.exe"));
        assert!(snippet.contains("http://127.0.0.1:8787/mcp"));
    }
}
