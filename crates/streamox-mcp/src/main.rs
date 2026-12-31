// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Standalone lightweight MCP stdio bridge binary (`streamox-mcp.exe`).
//!
//! Speaks standard Model Context Protocol JSON-RPC 2.0 over `stdin`/`stdout` for
//! Claude Desktop, Claude Code, OpenAI Codex, Cursor, and Antigravity, forwarding
//! live studio calls to the running StreamOx app at `http://127.0.0.1:8787/mcp`.

use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use streamox_mcp::{
    handle_mcp_request, mcp_resources_list, mcp_tools_list, JsonRpcRequest, JsonRpcResponse,
    MCP_PROTOCOL_VERSION, MCP_SERVER_NAME, MCP_SERVER_VERSION,
};

fn main() {
    let mcp_url = std::env::var("STREAMOX_MCP_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8787/mcp".to_string());
    let mcp_token = std::env::var("STREAMOX_MCP_TOKEN").unwrap_or_default();

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("streamox-mcp runtime error: {e}");
            std::process::exit(1);
        }
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let err = JsonRpcResponse::err(Value::Null, -32700, format!("Parse error: {e}"));
                let _ = writeln!(out, "{}", serde_json::to_string(&err).unwrap_or_default());
                let _ = out.flush();
                continue;
            }
        };

        // Fast-path local MCP handshake & schema discovery (works even if StreamOx GUI isn't open yet)
        let resp: Option<JsonRpcResponse> = match req.method.as_str() {
            "initialize" => Some(JsonRpcResponse::ok(
                req.id.clone().unwrap_or(Value::Null),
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
            "ping" => Some(JsonRpcResponse::ok(
                req.id.clone().unwrap_or(Value::Null),
                json!({}),
            )),
            "tools/list" => Some(JsonRpcResponse::ok(
                req.id.clone().unwrap_or(Value::Null),
                json!({ "tools": mcp_tools_list() }),
            )),
            "resources/list" => Some(JsonRpcResponse::ok(
                req.id.clone().unwrap_or(Value::Null),
                json!({ "resources": mcp_resources_list() }),
            )),
            _ => {
                // Forward live tools/call & resources/read over localhost HTTP to StreamOx
                let forwarded = rt.block_on(forward_to_streamox(&client, &mcp_url, &mcp_token, &req));
                match forwarded {
                    Ok(r) => Some(r),
                    Err(err_msg) => handle_mcp_request(&req, |_, _| Err(err_msg)),
                }
            }
        };

        if let Some(r) = resp {
            if let Ok(s) = serde_json::to_string(&r) {
                let _ = writeln!(out, "{s}");
                let _ = out.flush();
            }
        }
    }
}

async fn forward_to_streamox(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    req: &JsonRpcRequest,
) -> Result<JsonRpcResponse, String> {
    let mut builder = client.post(url).json(req);
    if !token.trim().is_empty() {
        builder = builder.header("Authorization", format!("Bearer {}", token.trim()));
    }
    let resp = builder.send().await.map_err(|e| {
        format!(
            "Could not reach running StreamOx MCP endpoint at {url} ({e}). Make sure StreamOx is open and MCP Server is enabled in Settings -> AI & MCP."
        )
    })?;
    if !resp.status().is_success() {
        let st = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("StreamOx MCP HTTP {st}: {body}"));
    }
    resp.json::<JsonRpcResponse>()
        .await
        .map_err(|e| format!("Invalid JSON-RPC response from StreamOx: {e}"))
}
