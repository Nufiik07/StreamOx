# StreamOx MCP Guide (`streamox-mcp`)

StreamOx ships with a **native Rust Model Context Protocol (MCP) server** (`streamox-mcp.exe`) that lets **Claude Desktop**, **Claude Code**, **OpenAI Codex**, and **Cursor** inspect and control your live studio in real time — with sub-millisecond local JSON-RPC 2.0 overhead and zero browser bloat.

---

## Security & Safety Guarantees

StreamOx MCP is designed to be safe during live broadcasts:
- **Zero Secret Leakage:** All MCP responses pass through recursive key sanitization (`sanitize_mcp_value`). Stream keys (`stream_key`, `kick_stream_key`, `youtube_stream_key`), OAuth tokens, API keys, Pulsoid tokens, and PINs are **never** exposed.
- **No Unprompted Go-Live:** `start_stream` is intentionally excluded from the MCP toolset so an AI assistant can never take your channel live without your explicit manual click.
- **Localhost Only by Default:** Listens on `http://127.0.0.1:8787/mcp` with optional Bearer token / PIN protection in **Settings -> AI & MCP**.

---

## Quick Setup for Claude Desktop

### 1. Enable MCP inside StreamOx
1. Launch `streamox.exe`.
2. Open **Settings -> AI & MCP** and ensure **Enable Local MCP Server** is toggled **ON** (default endpoint: `http://127.0.0.1:8787/mcp`).
3. Ensure `streamox-mcp.exe` is built or extracted from the release archive (next to `streamox.exe` or in `target\release\streamox-mcp.exe`).

### 2. Add StreamOx to `claude_desktop_config.json`

Open `%APPDATA%\Claude\claude_desktop_config.json` and add the `streamox` entry under `mcpServers`:

```json
{
  "mcpServers": {
    "streamox": {
      "command": "C:\\path\\to\\streamox-mcp.exe",
      "args": [],
      "env": {
        "STREAMOX_MCP_URL": "http://127.0.0.1:8787/mcp"
      }
    }
  }
}
```

> **Optional Auth Token:** If you enabled PIN / Bearer token protection in **Settings -> AI & MCP**, add `"STREAMOX_MCP_TOKEN": "your-local-token"` inside `"env"`.

Restart Claude Desktop. You will see `streamox-mcp` appear in the MCP tools menu with all 12 studio tools ready.

### Claude Code CLI (1-Line Setup)

```powershell
claude mcp add streamox -e STREAMOX_MCP_URL=http://127.0.0.1:8787/mcp -- C:\path\to\streamox-mcp.exe
```

---

## 8 Copy-Paste Prompt Examples

Once connected to Claude Desktop or Claude Code while StreamOx is open, try any of these prompts directly:

### 1. Switch Scenes Instantly
> *"Switch my active StreamOx scene to `Starting Soon`."*
- Calls `streamox_switch_scene` with `{"scene": "Starting Soon"}`.

### 2. Build a Complete Just Chatting Layout in One Shot
> *"Create a clean `Just Chatting` scene with webcam, chat overlay, alerts, and an interactive stream pet using the `obsidian_glass` theme, and switch to it."*
- Calls `streamox_build_layout_preset` with `preset: "just_chatting"`, `overlay_theme: "obsidian_glass"`, `include_pet: true`.

### 3. Trigger a Test Alert to Preview Your Overlay
> *"Fire a test alert on my active scene so I can check the alert animation and positioning."*
- Calls `streamox_trigger_action` with `{"action": "test_alert"}`.

### 4. Tune Audio Mixer Levels, AI Noise Cancel & VOD Track
> *"Set my microphone gain to 115%, enable RNNoise AI Noise Cancel and Auto-Ducking at -8 dB, and make sure my Spotify strip is excluded from the Twitch VOD track."*
- Calls `streamox_configure_audio` to update WASAPI DSP flags, strip gain, and `vod_track: false`.

### 5. Check Live Stream Health & Diagnostics
> *"Inspect my current StreamOx state and tell me my active scene, encoder, bitrate, FPS, detected WASAPI microphones, and whether any stream issues are showing."*
- Calls `streamox_get_state` (and/or reads `streamox://state` and `streamox://audio`).

### 6. Create a Competitive FPS Scene With Minimap Privacy Mask
> *"Build a new scene named `Valorant Ranked` for the `VALORANT` category with primary display capture, a rounded webcam in the bottom-right, and a privacy mask over the top-left minimap."*
- Calls `streamox_create_scene` + `streamox_add_source` (`display_capture`, `webcam`, `privacy_mask`).

### 7. Update Live Title, Category & Tags Mid-Stream
> *"Change my stream category to `Counter-Strike 2`, set the title to `Road to 20k Premier — Zero Delay`, and set tags to `CS2, FPS, English`."*
- Calls `streamox_set_category`.

### 8. Optimize Encoder & Switch Visual Theme
> *"Switch the StreamOx app theme to `kick`, enable Studio Mode, and configure 1080p at 60 FPS with 6000 kbps on NVENC."*
- Calls `streamox_configure_stream`.

---

## Available MCP Tools & Resources

### Tools (`tools/list`)
| Tool | Purpose |
| :--- | :--- |
| `streamox_get_state` | Full redacted snapshot of scenes, layers, real WASAPI devices, live dBFS meters, video settings, and broadcast telemetry |
| `streamox_create_scene` | Create a new scene with optional category binding, title override, and initial sources |
| `streamox_switch_scene` | Switch active scene (or Preview scene when Studio Mode is enabled) |
| `streamox_delete_scene` | Delete a scene by ID or name |
| `streamox_set_category` | Update live category, stream title, and comma-separated tags |
| `streamox_add_source` | Add any capture source or native overlay widget with normalized `0..1` coordinates |
| `streamox_update_source` | Move, resize, rename, lock, toggle visibility, or change opacity/text of an existing source |
| `streamox_remove_source` | Remove a source from a scene by ID or name |
| `streamox_add_filter` | Attach a visual or audio filter (`chroma_key`, `color_correction`, `blur_privacy`, `audio_rnnoise`, `audio_limiter`, etc.) |
| `streamox_build_layout_preset` | Build a complete multi-layer scene (`fps_gaming`, `just_chatting`, `irl_outdoor`, `starting_soon`, `brb`, `coding_dev`) in one call |
| `streamox_configure_audio` | Configure WASAPI mic/desktop devices, strip gain/mute, RNNoise, auto-ducking, limiter, monitor, and VOD exclusion |
| `streamox_configure_stream` | Configure resolution, FPS, bitrate, encoder, destination, app theme, Studio Mode, or Auto-Optimize PC |
| `streamox_trigger_action` | Trigger safe live actions (`test_alert`, `save_clip`, `toggle_brb`, `toggle_privacy`, `start_recording`, `stop_recording`, `start_poll`, `feed_pet`, `toggle_panic`, `toggle_sleep`, `transition_studio`, `clear_drawings`) |

### Read-Only Resources (`resources/list`)
- `streamox://state` — Full redacted studio state JSON
- `streamox://scenes` — Active scene collection and layer hierarchy
- `streamox://audio` — Real detected Windows WASAPI devices, DSP flags, and live dBFS meters

---

## Troubleshooting

- **"Could not reach running StreamOx MCP endpoint"**: Make sure `streamox.exe` is open and **Settings -> AI & MCP -> Enable Local MCP Server** is checked. Confirm the port matches `STREAMOX_MCP_URL` (default `8787`).
- **Handshake works without StreamOx open**: `initialize`, `ping`, `tools/list`, and `resources/list` are served directly by `streamox-mcp.exe` even before StreamOx starts; live `tools/call` requests require `streamox.exe` to be running.
- **Custom port**: If you changed the remote/MCP server port in StreamOx Settings, update `STREAMOX_MCP_URL` in `claude_desktop_config.json` accordingly.
