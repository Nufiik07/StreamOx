<div align="center">

<img src="docs/assets/streamox-banner.svg" alt="StreamOx — Zero-Chromium Rust Streaming Studio" width="100%" />

<br /><br />

**Native Rust streaming studio replacing OBS, StreamElements, Nightbot, and paid IRL relays — zero Chromium, ~75 MB RAM.**

<br />

[![Public Beta](https://img.shields.io/badge/Status-Public%20Beta-F59E0B?style=flat-square&labelColor=111114)](https://github.com/Nufiik07/streamox/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Nufiik07/streamox/ci.yml?branch=main&label=CI&style=flat-square&labelColor=111114)](https://github.com/Nufiik07/streamox/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Nufiik07/streamox?include_prereleases&label=Release&style=flat-square&labelColor=111114&color=3B82F6)](https://github.com/Nufiik07/streamox/releases)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-3B82F6?style=flat-square&labelColor=111114)](LICENSE)
[![Pure Rust](https://img.shields.io/badge/Rust-100%25%20Native-10B981?style=flat-square&labelColor=111114)](Cargo.toml)
[![RAM](https://img.shields.io/badge/Memory-~75%20MB%20RAM-232329?style=flat-square&labelColor=111114)](#why-streamox)

<br />

[Download Beta](#quick-start) &middot; [Features](#features) &middot; [Screenshots](#screenshots) &middot; [OBS Migration](#obs-migration) &middot; [License](#license)

</div>

---

## Why StreamOx

| Metric | **StreamOx Beta** | **OBS + StreamElements + Paid IRL** |
| :--- | :--- | :--- |
| **RAM Footprint** | **~75 MB** (lower in `F12` Sleep Mode) | 1.2–1.8 GB |
| **Browser / Chromium Overhead** | **0% Native Rust** (`egui` / `eframe`) | Heavy CEF browser docks & sources |
| **Multi-Platform & Chat** | **Twitch + Kick + YT Unified + Local Slow-Read** | Plugins & separate web dashboards |
| **Audio & VOD Shield** | **Native WASAPI + 1-Click VOD Exclude** | Complex virtual cable routing |
| **Built-In Creator Tools** | **Bot, AutoMod, Pets 2.0, Ghost HUD, Panic Shield, MCP** | 4+ external tools & overlays |
| **Home-PC IRL Rig** | **€0/mo SRT + Auto-BRB + Map/BPM** | €40–80/mo cloud or €2,000+ backpack |

---

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>Native Rust Studio &amp; OBS Parity</strong><br />
      Multi-layer Display, Window, Game, Webcam, Video, Slideshow, and Nested Scene capture with Studio Mode (Preview/Program), per-source filter stacks, Instant Replay, and 1-click OBS JSON import.
    </td>
    <td width="50%" valign="top">
      <strong>6 Themes &amp; Easy Mode</strong><br />
      Purpose-built layouts for every creator: Pro Graphite, KickOx, TwitchOx, YouTubeOx, 8-Bit Pixel, Custom, and Classic Easy Mode with oversized beginner controls and <code>EN</code>/<code>SK</code>/<code>CZ</code> localization.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Built-In Pro Bot &amp; AutoMod</strong><br />
      Custom <code>&lt;Name&gt;Ox</code> bot identity with dynamic variables, anti-spam timers, wildcard/diacritics/leetspeak AutoMod, 1-click Anti-Hate-Raid shield, loyalty ranks, quotes, and chat mini-games — 0% AI bloat.
    </td>
    <td width="50%" valign="top">
      <strong>€0/mo IRL Engine &amp; Mod Producer</strong><br />
      1-phone or 2-phone home-PC SRT/camera ingest with automatic low-bitrate BRB fallback, Home-Zone anti-dox live map, BLE heart rate (BPM), and zero-secret <code>/mod</code> remote producer controls.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Performance Sleep &amp; Ghost HUD</strong><br />
      Press <code>F12</code> to suspend the stage UI while live for maximum game FPS, keep the capture-excluded 1-monitor Ghost HUD (<code>F9</code>) on top of games, and lock down audio/video instantly with the Global Panic Button.
    </td>
    <td width="50%" valign="top">
      <strong>Native MCP Server</strong><br />
      First-class Model Context Protocol server (<code>streamox-mcp.exe</code> stdio &amp; local <code>/mcp</code> HTTP) allowing Claude, Codex, or Cursor to build scenes and tune broadcasts with strict secret redaction.
    </td>
  </tr>
</table>

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/studio.png" alt="StreamOx Modern Pro Studio" width="100%" /><br />
      <sub><strong>Modern Pro Studio</strong> — Neutral graphite workspace &amp; multi-layer stage</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/kickox.png" alt="KickOx Dynamic Studio" width="100%" /><br />
      <sub><strong>KickOx Theme</strong> — Dynamic platform branding &amp; unified chat</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/classic-easy.png" alt="StreamOx Classic Easy Mode" width="100%" /><br />
      <sub><strong>Classic Easy Mode</strong> — Simplified layout for fast onboarding</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/dashboard.png" alt="StreamOx Creator Dashboard" width="100%" /><br />
      <sub><strong>Creator Dashboard</strong> — Pro Bot, telemetry, streaks, replay &amp; quick controls</sub>
    </td>
  </tr>
</table>

---

## Quick Start

1. **Download Beta** — Grab `StreamOx-Windows-x64.zip` from [GitHub Releases](https://github.com/Nufiik07/streamox/releases) and ensure `ffmpeg` is in `PATH` (`winget install Gyan.FFmpeg`).
2. **Extract & Run** — Launch `streamox.exe` directly with zero installer required. Drop an empty `portable.txt` next to the binary for self-contained USB portable mode.
3. **Create or Import** — Fresh installs open on a clean blank canvas. Click **Create First Scene** or use **Import from OBS** to bring over your existing scenes in seconds.

### OBS Migration

Open StreamOx and click **Import from OBS** on the empty stage (or via **Settings -> Overlays & Alerts**). StreamOx automatically scans `%APPDATA%\obs-studio\basic\scenes\*.json` and imports scenes, source layers, transforms, media paths, and text sources without touching your OBS installation.

---

## Technical Reference

<details>
<summary><b>Architecture &amp; Workspace Crates</b></summary>

StreamOx is structured as a modular 14-crate native Rust workspace:

| Crate | Purpose |
| :--- | :--- |
| `streamox-core` | Async `EventBus`, TOML config, streaming profiles, `i18n` (`EN`/`SK`/`CZ`), streak tracker, anti-dox Haversine math, pet & recap models |
| `streamox-overlay` | Multi-layer scenes, per-source filter stack, 16 animated themes, Pets 2.0 sprites, `.soxpack` bundles, OBS JSON importer |
| `streamox-engine` | WASAPI real-time audio mixer (`cpal` + `nnnoiseless` RNNoise + auto-ducking + VOD pipe), FFmpeg multistream, local recorder, replay buffer, 9:16 clipper, TTS |
| `streamox-app` | GPU-accelerated `egui`/`eframe` Studio UI, Studio Mode, local chat slow-read pacer, Win32 Ghost HUD, 5-tab Bot UI, system monitor |
| `streamox-bot` | Pro AutoMod & Anti-Hate-Raid shield, `$(...)` custom commands, smart timers, quotes, unified loyalty/ranks, points games, giveaways, polls, chat mini-games |
| `streamox-twitch` | Native WebSocket Twitch IRC client (`tokio-tungstenite`) and Helix API (stream info, categories, moderation) |
| `streamox-kick` | Native Pusher WebSocket Kick live chat client and badge parser |
| `streamox-youtube` | YouTube Live Chat and Super Chat listener with automatic donation alert triggers |
| `streamox-emotes` | Async 7TV, BetterTTV, and FrankerFaceZ emote catalog loader and tokenizer |
| `streamox-alerts` | Twitch EventSub WebSocket client and local donation webhook listener (Ko-fi, StreamElements, custom JSON) |
| `streamox-remote` | Embedded `axum` + WebSocket server for QR Mobile Remote, Safe Remote Go Live, `/mod` producer, `/guest` cam, `/irl-cam`, Chrome bridge, and `/mcp` |
| `streamox-irl` | Home-PC SRT ingest manager, LAN/Tailscale discovery, and Disconnect Protection hysteresis state machine |
| `streamox-producer` | Role-based moderator access control, Cloudflare Quick Tunnel wrapper, `!sox` chat fallback, and `.soxpatch` / Gist offline sync |
| `streamox-mcp` | Standalone stdio + HTTP JSON-RPC 2.0 MCP server (`streamox-mcp.exe`) with strict secret redaction |

</details>

<details>
<summary><b>Build From Source &amp; MCP Setup</b></summary>

**Prerequisites:** Windows 10/11, [Rust stable toolchain](https://rustup.rs/), and `ffmpeg` in `PATH`.

```powershell
git clone https://github.com/Nufiik07/streamox.git
cd streamox
cargo test --workspace
cargo build --release --workspace
```

Binaries are written to `target\release\streamox.exe` and `target\release\streamox-mcp.exe`.

**MCP Client Configuration (Claude Desktop / Codex / Cursor):**

```json
{
  "mcpServers": {
    "streamox": {
      "command": "C:\\path\\to\\streamox-mcp.exe",
      "env": {
        "STREAMOX_URL": "http://127.0.0.1:8787"
      }
    }
  }
}
```

</details>

<details>
<summary><b>Roadmap (v1.5 Beta &amp; Native Mobile App)</b></summary>

- [x] **v1.3–v1.4**: Multi-layer OBS-parity sources, Studio Mode, Filter Stack, real Windows WASAPI audio engine + RNNoise, Native MCP server, Chrome extension.
- [x] **v1.5 Beta**: On-stream Instant Replay (`ReplayWidget`), Webcam Cinema LUTs & blur, Cross-Platform Chat Mini-Games, No Day Off Streak, Pro Bot & AutoMod overhaul, Local Chat Slow-Read engine, Safe Remote Go Live API, and Flutter Mobile Companion (`mobile/`).
- [ ] **v1.6**: Native `wgpu` zero-copy DXGI GPU compositor and hardware-accelerated DirectShow Virtual Camera filter.
- [ ] **v1.7**: Linux (Wayland / PipeWire) and macOS (ScreenCaptureKit) backend parity.
- [ ] **v2.0**: Optional StreamOx Cloud Relay and public web Overlay & Designer portal.

</details>

---

## License

Copyright &copy; 2026 **StreamOx Studio (Nufiiik)**. All rights reserved.

StreamOx is free and open-source software licensed under **[GNU AGPL-3.0-only](LICENSE)**. Attribution and commercial licensing details are documented in [`NOTICE`](NOTICE); brand and logo usage rules are governed by [`TRADEMARK.md`](TRADEMARK.md).
