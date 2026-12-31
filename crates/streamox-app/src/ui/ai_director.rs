// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! In-App "AI Director" Command Bar (`Ctrl+K`) powered by the exact same MCP tool schemas.
//! Supports Anthropic (Claude API), OpenAI (GPT/Codex), Local Ollama, and Custom OpenAI-Compatible endpoints.

use crate::app::{SettingsTab, StreamOxApp};
use crate::theme::*;
use egui::{
    vec2, Align, Color32, Key, Layout, Margin, Order, RichText, Sense, Stroke, TextEdit,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use streamox_core::AiProvider;
use streamox_mcp::mcp_tools_list;

#[derive(Debug, Clone)]
pub struct PendingAiResponse {
    pub assistant_text: String,
    pub tool_calls: Vec<(String, Value)>,
    pub error: Option<String>,
}

pub struct AiDirectorState {
    pub open: bool,
    pub input: String,
    pub focus_input: bool,
    pub running: bool,
    pub last_reply: String,
    pub last_steps: Vec<(String, bool)>,
    pub last_error: Option<String>,
    pub pending: Arc<Mutex<Option<PendingAiResponse>>>,
}

impl Default for AiDirectorState {
    fn default() -> Self {
        Self {
            open: false,
            input: String::new(),
            focus_input: false,
            running: false,
            last_reply: String::new(),
            last_steps: Vec::new(),
            last_error: None,
            pending: Arc::new(Mutex::new(None)),
        }
    }
}

const SYSTEM_PROMPT: &str = "You are StreamOx AI Director inside the StreamOx native Rust streaming studio. \
You can build scenes, add/move/style overlay sources, attach filters, configure Windows WASAPI audio & Pro Mic DSP, \
adjust stream settings, and trigger safe live actions using the provided tools. \
Always prefer calling the provided tools directly instead of only explaining how to do it. \
You understand English, Slovak, and Czech. Never attempt to start a live stream automatically.";

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    // Poll async AI response on every frame (even if palette was temporarily closed)
    let pending_resp = app.ai_director.pending.lock().unwrap().take();
    if let Some(resp) = pending_resp {
        app.ai_director.running = false;
        app.ai_director.last_steps.clear();
        if let Some(err) = resp.error {
            app.ai_director.last_error = Some(err.clone());
            app.bus.log(format!("AI Director error: {err}"));
        } else {
            app.ai_director.last_error = None;
            app.ai_director.last_reply = resp.assistant_text;
            for (tool_name, tool_args) in resp.tool_calls {
                match app.execute_mcp_tool(Some(ctx), "AI Director", &tool_name, &tool_args) {
                    Ok(v) => {
                        let msg = v
                            .get("summary")
                            .and_then(|s| s.as_str())
                            .unwrap_or("Done")
                            .to_string();
                        app.ai_director.last_steps.push((format!("{tool_name}: {msg}"), true));
                    }
                    Err(e) => {
                        app.ai_director.last_steps.push((format!("{tool_name}: {e}"), false));
                    }
                }
            }
            if !app.ai_director.last_steps.is_empty() {
                app.bus.hud_notice(format!(
                    "AI Director applied {} action(s)",
                    app.ai_director.last_steps.len()
                ));
            }
        }
    }

    // Global Ctrl+K shortcut toggles the AI Director Command Bar
    let ctrl_k = ctx.input(|i| i.modifiers.command && i.key_pressed(Key::K));
    if ctrl_k {
        app.ai_director.open = !app.ai_director.open;
        if app.ai_director.open {
            app.ai_director.focus_input = true;
        }
    }

    if !app.ai_director.open {
        return;
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.ai_director.open = false;
        return;
    }

    let p = palette();
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(440.0, 660.0);

    // Subtle dimmed backdrop
    egui::Area::new(egui::Id::new("ai_director_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_black_alpha(150));
            if resp.clicked() {
                app.ai_director.open = false;
            }
        });

    let mut submit_prompt: Option<String> = None;
    let mut trigger_undo = false;
    let mut open_ai_settings = false;

    egui::Area::new(egui::Id::new("ai_director_palette"))
        .order(Order::Foreground)
        .fixed_pos(egui::pos2(
            screen.center().x - modal_w * 0.5,
            screen.top() + 86.0,
        ))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(modal_w - 32.0);

                    // Header row
                    ui.horizontal(|ui| {
                        ui.label(bold("AI Director", 14.0, p.text_primary));
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                app.config.ai_provider.label(),
                                app.config.ai_model
                            ))
                            .size(11.0)
                            .color(p.text_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_button(ui, "Esc", false).clicked() {
                                app.ai_director.open = false;
                            }
                            if ghost_button(ui, "AI & MCP Settings", false).clicked() {
                                open_ai_settings = true;
                            }
                        });
                    });

                    ui.add_space(10.0);

                    // Natural language input bar
                    let mut enter_pressed = false;
                    ui.horizontal(|ui| {
                        let edit = TextEdit::singleline(&mut app.ai_director.input)
                            .desired_width(ui.available_width() - 96.0)
                            .hint_text("Describe what to build or configure (EN / SK / CZ)... e.g. 'Build FPS gaming scene with webcam & chat'");
                        let resp = ui.add(edit);
                        if app.ai_director.focus_input {
                            resp.request_focus();
                            app.ai_director.focus_input = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            enter_pressed = true;
                        }
                        let can_run = !app.ai_director.running && !app.ai_director.input.trim().is_empty();
                        if ui
                            .add_enabled(
                                can_run,
                                egui::Button::new(
                                    RichText::new(if app.ai_director.running { "Running..." } else { "Run" })
                                        .font(bold_font(12.0))
                                        .color(p.accent_text),
                                )
                                .fill(p.accent)
                                .corner_radius(p.ctrl_radius)
                                .min_size(vec2(84.0, 28.0)),
                            )
                            .clicked()
                            || (enter_pressed && can_run)
                        {
                            submit_prompt = Some(app.ai_director.input.trim().to_string());
                        }
                    });

                    ui.add_space(8.0);

                    // Quick 1-click prompt suggestions
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        for (lbl, prompt) in [
                            ("Build FPS Scene", "Build a complete FPS Gaming scene for Counter-Strike 2 with Display Capture, rounded Webcam, Live Chat, Alert Box, and Live Timer."),
                            ("Pro Mic DSP", "Enable RNNoise AI noise cancellation, -1 dB limiter, auto-ducking at -8 dB, and Twitch VOD track protection."),
                            ("Just Chatting", "Create a Just Chatting scene with large webcam, tall right-side chat box, alert box, and a pixel cat Stream Pet."),
                            ("1080p60 NVENC", "Configure stream for 1080p 60fps at 6000 kbps with NVENC encoder."),
                        ] {
                            if ghost_button(ui, lbl, false).clicked() && !app.ai_director.running {
                                app.ai_director.input = prompt.to_string();
                                submit_prompt = Some(prompt.to_string());
                            }
                        }
                    });

                    // Missing key hint for cloud providers
                    let needs_key = matches!(
                        app.config.ai_provider,
                        AiProvider::Anthropic | AiProvider::OpenAi
                    ) && app.config.ai_api_key.trim().is_empty();
                    if needs_key {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "API key not set — add your key in Settings -> AI & MCP, or switch to Local Ollama (free, no API key needed).",
                            )
                            .size(11.5)
                            .color(AMBER),
                        );
                    }

                    // Error / Live execution feedback
                    if let Some(err) = &app.ai_director.last_error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(err).size(11.5).color(LIVE_RED));
                    }

                    if !app.ai_director.last_reply.trim().is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(app.ai_director.last_reply.trim())
                                .size(12.0)
                                .color(p.text_primary),
                        );
                    }

                    if !app.ai_director.last_steps.is_empty() {
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(p.bg_base)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(p.ctrl_radius)
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for (step, ok) in &app.ai_director.last_steps {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {step}",
                                            if *ok { "[OK]" } else { "[ERR]" }
                                        ))
                                        .monospace()
                                        .size(11.0)
                                        .color(if *ok { EMERALD } else { LIVE_RED }),
                                    );
                                }
                            });
                    }

                    // Footer with Undo button
                    if !app.ai_undo_stack.is_empty() {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let last_lbl = app
                                .ai_undo_stack
                                .last()
                                .map(|s| s.label.as_str())
                                .unwrap_or("last change");
                            ui.label(
                                RichText::new(format!("Undo ready: {last_lbl}"))
                                    .size(11.0)
                                    .color(p.text_dim),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, "Undo Last AI Change", false).clicked() {
                                    trigger_undo = true;
                                }
                            });
                        });
                    }
                });
        });

    if open_ai_settings {
        app.ai_director.open = false;
        app.open_settings_tab(SettingsTab::AiMcp);
    }
    if trigger_undo {
        app.undo_last_ai_change(ctx);
    }
    if let Some(prompt) = submit_prompt {
        launch_ai_director_request(app, prompt);
    }
}

fn launch_ai_director_request(app: &mut StreamOxApp, prompt: String) {
    let provider = app.config.ai_provider;
    let api_key = app.config.ai_api_key.trim().to_string();
    let model = if app.config.ai_model.trim().is_empty() {
        provider.default_model().to_string()
    } else {
        app.config.ai_model.trim().to_string()
    };
    let base_url = if app.config.ai_base_url.trim().is_empty() {
        provider.default_base_url().to_string()
    } else {
        app.config.ai_base_url.trim().trim_end_matches('/').to_string()
    };

    if matches!(provider, AiProvider::Anthropic | AiProvider::OpenAi) && api_key.is_empty() {
        app.ai_director.last_error = Some(format!(
            "Missing API key for {}. Add it in Settings -> AI & MCP or switch to Local Ollama.",
            provider.label()
        ));
        return;
    }

    let state_json = app
        .execute_mcp_tool(None, "AI Director", "streamox_get_state", &json!({}))
        .unwrap_or_else(|_| json!({}));
    let tools = mcp_tools_list();

    app.ai_director.running = true;
    app.ai_director.last_error = None;
    app.ai_director.last_steps.clear();
    app.ai_director.last_reply = "Thinking...".into();

    let slot = app.ai_director.pending.clone();
    app.rt.spawn(async move {
        let resp = call_provider(provider, &base_url, &api_key, &model, &prompt, &state_json, &tools).await;
        *slot.lock().unwrap() = Some(resp);
    });
}

async fn call_provider(
    provider: AiProvider,
    base_url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
    state_json: &Value,
    mcp_tools: &[Value],
) -> PendingAiResponse {
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("HTTP client error: {e}")),
            }
        }
    };

    let state_str = serde_json::to_string(state_json).unwrap_or_default();
    let user_msg = format!(
        "Current StreamOx State (redacted JSON):\n{state_str}\n\nUser request:\n{prompt}"
    );

    match provider {
        AiProvider::Anthropic => {
            let anthropic_tools: Vec<Value> = mcp_tools
                .iter()
                .map(|t| {
                    json!({
                        "name": t["name"],
                        "description": t["description"],
                        "input_schema": t["inputSchema"]
                    })
                })
                .collect();
            let body = json!({
                "model": model,
                "max_tokens": 1024,
                "system": SYSTEM_PROMPT,
                "tools": anthropic_tools,
                "messages": [{ "role": "user", "content": user_msg }]
            });
            let url = format!("{base_url}/v1/messages");
            let res = client
                .post(&url)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await;
            parse_anthropic_response(res).await
        }
        AiProvider::OpenAi | AiProvider::Custom => {
            let oai_tools: Vec<Value> = mcp_tools
                .iter()
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": t["name"],
                            "description": t["description"],
                            "parameters": t["inputSchema"]
                        }
                    })
                })
                .collect();
            let body = json!({
                "model": model,
                "tools": oai_tools,
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": user_msg }
                ]
            });
            let url = if base_url.ends_with("/v1") {
                format!("{base_url}/chat/completions")
            } else {
                format!("{base_url}/v1/chat/completions")
            };
            let mut req = client.post(&url).json(&body);
            if !api_key.is_empty() {
                req = req.header("Authorization", format!("Bearer {api_key}"));
            }
            parse_openai_response(req.send().await).await
        }
        AiProvider::Ollama => {
            let ollama_tools: Vec<Value> = mcp_tools
                .iter()
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": t["name"],
                            "description": t["description"],
                            "parameters": t["inputSchema"]
                        }
                    })
                })
                .collect();
            let body = json!({
                "model": model,
                "stream": false,
                "tools": ollama_tools,
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": user_msg }
                ]
            });
            let url = format!("{base_url}/api/chat");
            parse_ollama_response(client.post(&url).json(&body).send().await).await
        }
    }
}

async fn parse_anthropic_response(
    res: Result<reqwest::Response, reqwest::Error>,
) -> PendingAiResponse {
    let resp = match res {
        Ok(r) => r,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("Anthropic request failed: {e}")),
            }
        }
    };
    let status = resp.status();
    let v: Value = match resp.json().await {
        Ok(j) => j,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("Invalid Anthropic JSON ({status}): {e}")),
            }
        }
    };
    if !status.is_success() {
        let msg = v["error"]["message"]
            .as_str()
            .unwrap_or("Anthropic API returned an error");
        return PendingAiResponse {
            assistant_text: String::new(),
            tool_calls: Vec::new(),
            error: Some(format!("Anthropic HTTP {status}: {msg}")),
        };
    }
    let mut text_parts = Vec::new();
    let mut calls = Vec::new();
    if let Some(arr) = v["content"].as_array() {
        for block in arr {
            match block["type"].as_str() {
                Some("text") => {
                    if let Some(t) = block["text"].as_str() {
                        text_parts.push(t.to_string());
                    }
                }
                Some("tool_use") => {
                    if let Some(name) = block["name"].as_str() {
                        calls.push((name.to_string(), block["input"].clone()));
                    }
                }
                _ => {}
            }
        }
    }
    PendingAiResponse {
        assistant_text: text_parts.join("\n"),
        tool_calls: calls,
        error: None,
    }
}

async fn parse_openai_response(res: Result<reqwest::Response, reqwest::Error>) -> PendingAiResponse {
    let resp = match res {
        Ok(r) => r,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("OpenAI request failed: {e}")),
            }
        }
    };
    let status = resp.status();
    let v: Value = match resp.json().await {
        Ok(j) => j,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("Invalid OpenAI JSON ({status}): {e}")),
            }
        }
    };
    if !status.is_success() {
        let msg = v["error"]["message"]
            .as_str()
            .unwrap_or("OpenAI API returned an error");
        return PendingAiResponse {
            assistant_text: String::new(),
            tool_calls: Vec::new(),
            error: Some(format!("OpenAI HTTP {status}: {msg}")),
        };
    }
    let msg = &v["choices"][0]["message"];
    let text = msg["content"].as_str().unwrap_or("").to_string();
    let mut calls = Vec::new();
    if let Some(arr) = msg["tool_calls"].as_array() {
        for tc in arr {
            if let Some(name) = tc["function"]["name"].as_str() {
                let raw_args = tc["function"]["arguments"].as_str().unwrap_or("{}");
                let parsed: Value = serde_json::from_str(raw_args).unwrap_or_else(|_| json!({}));
                calls.push((name.to_string(), parsed));
            }
        }
    }
    PendingAiResponse {
        assistant_text: text,
        tool_calls: calls,
        error: None,
    }
}

async fn parse_ollama_response(res: Result<reqwest::Response, reqwest::Error>) -> PendingAiResponse {
    let resp = match res {
        Ok(r) => r,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!(
                    "Could not reach Local Ollama ({e}). Is `ollama serve` running?"
                )),
            }
        }
    };
    let status = resp.status();
    let v: Value = match resp.json().await {
        Ok(j) => j,
        Err(e) => {
            return PendingAiResponse {
                assistant_text: String::new(),
                tool_calls: Vec::new(),
                error: Some(format!("Invalid Ollama JSON ({status}): {e}")),
            }
        }
    };
    if !status.is_success() {
        let msg = v["error"].as_str().unwrap_or("Ollama returned an error");
        return PendingAiResponse {
            assistant_text: String::new(),
            tool_calls: Vec::new(),
            error: Some(format!("Ollama HTTP {status}: {msg}")),
        };
    }
    let msg = &v["message"];
    let text = msg["content"].as_str().unwrap_or("").to_string();
    let mut calls = Vec::new();
    if let Some(arr) = msg["tool_calls"].as_array() {
        for tc in arr {
            if let Some(name) = tc["function"]["name"].as_str() {
                let args = tc["function"]["arguments"].clone();
                calls.push((name.to_string(), args));
            }
        }
    }
    PendingAiResponse {
        assistant_text: text,
        tool_calls: calls,
        error: None,
    }
}
