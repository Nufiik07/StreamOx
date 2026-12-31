<div align="center">

<img src="docs/assets/streamox-banner.svg" alt="StreamOx — Zero-Chromium Rust Streaming Studio" width="100%" />

<br /><br />

[![Status: Public Beta](https://img.shields.io/badge/Status-Public%20Beta-F59E0B?style=flat&labelColor=111114)](https://github.com/Nufiik07/streamox/releases)
[![CI Build](https://github.com/Nufiik07/streamox/actions/workflows/ci.yml/badge.svg)](https://github.com/Nufiik07/streamox/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/Nufiik07/streamox?include_prereleases&style=flat&color=3B82F6)](https://github.com/Nufiik07/streamox/releases)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0--only-232329?style=flat&labelColor=111114&color=3B82F6)](LICENSE)
[![Rust 100% Native](https://img.shields.io/badge/Rust-100%25%20Native%20egui-111114?style=flat&color=10B981)](Cargo.toml)
[![Platforms](https://img.shields.io/badge/Platforms-Twitch%20%7C%20Kick%20%7C%20YouTube-111114?style=flat&color=232329)](#multi-platform-broadcast--unified-chat)

**An ultra-lightweight, open-source, 100% native Rust streaming studio replacing OBS + StreamElements + paid IRL relays — with zero Electron, zero CEF, and zero browser-source bloat.**

> **Public Beta (`v1.5.0-beta.1`):** StreamOx Desktop (Windows) & StreamOx Mobile (Flutter Android/iOS) are in active public beta. Feedback, bug reports, and ideas are very welcome on [GitHub Issues](https://github.com/Nufiik07/streamox/issues)!

[Download Beta Release](https://github.com/Nufiik07/streamox/releases) · [Features](#feature-highlights) · [StreamOx Mobile](mobile/README.md) · [OBS 1-Click Migration](#1-click-migration-from-obs-studio) · [Architecture](#workspace-architecture) · [Build from Source](#build-from-source)

</div>

---

## Why StreamOx?

Traditional streaming setups force creators to juggle **OBS Studio + Chromium Browser Sources + StreamElements + third-party chatbots + paid IRL cloud relays**, eating 1–3 GB of RAM and stealing frame pacing from games.

**StreamOx** compiles into a single native Rust binary with GPU-accelerated `egui`/`eframe` rendering, direct FFmpeg hardware encoding (`NVENC` / `AMF` / `QSV` / `x264`), and every creator tool built right in — while starting cleanly on a **blank canvas** so you only enable what you actually use.

| Capability | **StreamOx v1.5 Beta** | OBS Studio + StreamElements + LiveU / IRLToolkit |
|---|---|---|
| **Chromium / CEF Overhead** | **0 MB** (100% native Rust UI & overlays) | 400 MB – 2.5 GB across browser docks & overlays |
| **Idle Studio RAM Footprint** | **~35–70 MB** (drops further in `F12` Sleep Mode) | 500 MB – 1.8 GB+ |
| **1-Monitor Ghost HUD** | **Built-in** (`WDA_EXCLUDEFROMCAPTURE` + click-through `F9`) | Requires 3rd-party overlays / unsafe hooks |
| **Per-App Audio & 1-Click VOD Shield** | **Built-in** Vertical dB VU Mixer + RNNoise AI + Auto-Duck | Manual WASAPI routing + external VSTs |
| **Emergency Panic & Alt+Tab Shield** | **Built-in** (`Ctrl+Shift+Backspace` + auto-blur protected apps) | Manual hotkeys / plugins |
| **Chat Bot, Giveaways, Polls & Pets 2.0** | **Built-in** (Twitch + Kick + YouTube unified, 7TV/BTTV/FFZ) | Requires 3–5 separate web dashboards |
| **QR Mobile Remote Deck** | **Built-in** local Wi-Fi PWA + scannable QR code | Paid Stream Deck hardware / third-party servers |
| **Home-PC IRL Rig + Anti-Dox Map** | **€0/month** (SRT ingest + auto-BRB + Home Safe Zone + BLE HR) | €30–€150+/month cloud relays & hardware |
| **OBS Studio Scene Import** | **1-Click JSON Importer** (scenes, sources & transforms) | — |

---

## Feature Highlights

<details open>
<summary><strong>Core Studio & Full OBS Parity</strong></summary>

- **Multi-Layer Capture Sources**: Add multiple `Display Capture`, `Window Capture`, `Game Capture`, `Webcam` (Circle / Hexagon / Rounded masks + Chroma Key), `Nested Scenes` (cycle-protected), `Image Slideshow`, `Video / Media` (loop, trim, speed, green screen), `Color / Gradient Shapes`, `YouTube Player` (VOD-safe), and `Per-App Audio` layers in any scene.
- **Pro 2-Column Add Source Modal**: Searchable source catalog with a 3-column **"Add Existing"** visual reuse grid so you never reconfigure your camera, chat, or alerts twice.
- **Studio Mode (`Preview` | `Transition ->` | `Program Live`)**: Edit scenes silently on the left while viewers watch live Program on the right (`Fade`, `Cut`, `Slide`, `Pixel Dissolve`, `Glitch Flash`, `Stinger`).
- **OBS-Grade Canvas Precision**: `Alt + Drag` edge cropping with green dashed indicators, `Ctrl+F` Fit to Screen, Stage Zoom (`50%–250%`) + Middle-drag / `Space+Drag` pan, Snap-to-grid + center guides, and a split-pane **Per-Source Filter Stack** (`Crop/Pad`, `Chroma Key`, `Color Correction`, `Corner/Border`, `Blur/Pixelate`, `Shadow/Glow`, `RNNoise`, `Gain`, `Limiter`).
- **Performance Sleep Mode (`F12`)**: Suspends the main Studio preview & animations while live so games get maximum FPS, keeping only Chat, Ghost HUD, or headless tray active.
- **Pro Broadcast Audio Mixer**: Switchable **Vertical Stereo dB VU Meters** (`0` to `-60 dB` + peak hold) and **Horizontal Bars**, pure-Rust **RNNoise** (`nnnoiseless`), **Auto-Ducking**, **-1 dB Limiter**, and 1-click **Twitch VOD Track 2** protection.
- **Local Recording + Vertical 9:16 Auto-Clipper**: Crash-safe `.mkv` -> `.mp4` recording, circular Replay Buffer with **Chat-Spike Hype Auto-Clipper**, and automatic TikTok / YouTube Shorts 9:16 vertical clip generation.
- **Profiles, Scene Collections, Virtual Camera & Localization (`EN` / `SK` / `CZ`)**.

</details>

<details>
<summary><strong>Multi-Platform Broadcast & Unified Chat</strong></summary>

- Stream to **Twitch**, **Kick**, **YouTube Live**, or **3-Way Multistream** simultaneously via FFmpeg `tee` muxing with auto-reconnect protection.
- Unified real-time chat with platform badges (`[T]`, `[K]`, `[YT]`), native **7TV / BTTV / FFZ** emote rendering, 1-click moderation (Delete / Timeout / Ban), pop-out second-monitor chat window, and searchable Kick/Twitch **Category Picker** with per-scene auto-sync.

</details>

<details>
<summary><strong>Themes, Dynamic Branding & Pro Desktop UI</strong></summary>

- **7 Built-In Themes with Distinct Layouts**: `Modern` (neutral pro graphite modeled after Zed / DaVinci Resolve / Blender with 44px Activity Rail & 38px Top Bar), `Pixel` (authentic 8-bit bevel studio), `Old` (**Classic Easy Mode** with oversized beginner-friendly 3-block controls), `Kick` (**KickOx**), `Twitch` (**TwitchOx**), `YouTube` (**YouTubeOx**), and `Custom`.
- **Dynamic Branding**: Wordmark, emblem color, and OS window title adapt automatically to `StreamOx`, `KickOx`, `TwitchOx`, or `YouTubeOx`.

</details>

<details>
<summary><strong>Broadcast Overlays, Live Draw & Stream Pets 2.0</strong></summary>

- **16 Animated Overlay Themes** (`Obsidian Glass`, `Cyber Cobalt`, `Kick Neon`, `Twitch Vapor`, `YouTube Crimson`, `Synthwave 84`, `Sakura Soft`, `Terminal Hacker`, `Gold Luxury`, `Arctic Ice`, `Pixel 8-Bit`, `Retro VHS`, and more) + **Free In-App Marketplace** + **1-click `.soxpack` sharing** (strictly strips all secrets).
- **Stream Pets 2.0**: Genuine **16×16 multi-frame pixel-art sprites** (`Mini Ox`, `Cyber Cat`, `Arctic Fox`, `Pixel Dragon`, `Slime Buddy`) + cel-shaded vector pets with chat-glancing eyes, unlockable cosmetics (`Crown`, `Gaming Headset`, `Sunglasses`, `Wizard Hat`, `Streamer Scarf`), custom PNG/GIF sprite support, and viewer commands (`!feed`, `!pet`, `!play`).
- **Live Draw / Telestrator (`F10`)**: Draw freehand, arrows, boxes, circles, highlighters, or quick text callouts live on stream with optional 5-second sports broadcast auto-fade.
- **Native Creator Tools**: Custom `!commands` bot (`*Ox`), Live Giveaways, Cross-Platform Live Polls (`!1 !2`), Local Channel Points, Counters/Streaks, Subathon Timers, Soundboard ("StreamOx Blerps"), Native Windows TTS, and End-of-Stream Recap with YouTube Chapters export.

</details>

<details>
<summary><strong>€0/mo Home-PC IRL Engine, Anti-Dox Map, Heart Rate & Mod Producer</strong></summary>

- **Home-PC IRL Ingest**: Turn 1 or 2 ordinary phones into an SRT / browser camera IRL rig with automatic low-bitrate BRB fallback while your home PC keeps the stream online.
- **IRL Live Map (`IrlMapWidget`)**: Built-in **Home Privacy Zone** (Haversine radius `500m–5km`) automatically freezes and hides the map whenever GPS enters your safe zone.
- **Live Heart Rate (`HeartRateWidget`)**: Free **Web Bluetooth (`0x180D`/`0x2A37`)** phone bridge, Pulsoid/local webhook, or built-in simulator.
- **€0/mo Moderator Remote Producer (`/mod`)**: Role-based revocable invite links (with Cloudflare Quick Tunnel & `!sox` chat fallback + `.soxpatch` / GitHub Gist offline sync) — moderators **never** see `stream_key`, `oauth_token`, or `config.toml`.
- **Zero-Lag Chrome / Edge Extension (`extensions/streamox-chrome`)**: Unified 7TV/BTTV/FFZ web emotes + right-click *"Send Image/GIF to Overlay"* and *"Send Audio to Soundboard"*.

</details>

---

## Screenshots Gallery

> Screenshots live in [`docs/screenshots/`](docs/screenshots/README.md).

| Modern Pro Studio | KickOx Dynamic Studio |
|---|---|
| ![Modern Studio](docs/screenshots/studio.png) | ![KickOx Studio](docs/screenshots/kickox.png) |

| Classic Easy Mode | Creator Dashboard & Marketplace |
|---|---|
| ![Classic Easy Mode](docs/screenshots/classic-easy.png) | ![Creator Dashboard](docs/screenshots/dashboard.png) |

---

## Quick Start

### Option 1: Download Pre-Built Windows Release (Recommended)
1. Download **`StreamOx-Windows-x64.zip`** from the [Latest Release](https://github.com/Nufiik07/streamox/releases/latest).
2. Ensure **FFmpeg** is installed in `PATH` (`winget install Gyan.FFmpeg`).
3. Extract and launch **`streamox.exe`**. *(Optional: drop an empty `portable.txt` beside `streamox.exe` for self-contained USB Portable Mode.)*

### Option 2: Build from Source
**Prerequisites:** Windows 10/11, [Rust toolchain](https://rustup.rs/) (`stable`), and `ffmpeg` in `PATH`.

```powershell
git clone https://github.com/Nufiik07/streamox.git
cd streamox
cargo build --release
.\target\release\streamox.exe
```

Run the full test suite (94+ unit tests across 13 crates):
```powershell
cargo test --workspace
```

---

## 1-Click Migration from OBS Studio

Switching from OBS takes under 10 seconds:
1. Open **StreamOx** (fresh installs start cleanly on a blank canvas).
2. Click **`Import from OBS`** directly on the empty stage (or open *Settings → Overlays & Alerts → Import from OBS*).
3. StreamOx auto-detects `%APPDATA%\obs-studio\basic\scenes\*.json` and imports your scenes, layers, transforms, media paths, and text sources cleanly.

---

## Workspace Architecture

StreamOx is engineered as a clean, modular **13-crate Rust workspace**:

| Crate | Responsibility |
|---|---|
| `streamox-core` | Async `EventBus`, TOML config, Profiles, Haversine anti-dox math, `i18n` (`EN`/`SK`/`CZ`), Recap & Pet state |
| `streamox-overlay` | Multi-layer scenes, `SourceFilter` stack, 16 animated themes, `pets_sprites` (16×16 + vector), `.soxpack`, OBS importer |
| `streamox-engine` | FFmpeg streaming/multistream, `nnnoiseless` RNNoise DSP, Auto-Ducking, Local Recorder, Replay Buffer, 9:16 clipper, TTS, Webcam/Video capture |
| `streamox-app` | Native GPU-accelerated `egui`/`eframe` Studio UI, Activity Rail, Studio Mode, Modals, Win32 Ghost HUD & CPU/RAM monitor |
| `streamox-twitch` | Native WebSocket Twitch IRC client (`tokio-tungstenite`) + Twitch Helix API (Stream Info, Categories, Moderation) |
| `streamox-kick` | Native Pusher WebSocket Kick live chat reader & platform badge parser |
| `streamox-youtube` | YouTube Live Chat & Super Chat reader with automatic donation alert triggers |
| `streamox-emotes` | Async 7TV, BetterTTV, and FrankerFaceZ emote catalog fetcher & tokenizer |
| `streamox-remote` | Embedded `axum` + WebSocket server powering QR Mobile Remote, `/mod` Producer, `/guest` Cam, `/irl-cam` & Chrome Bridge |
| `streamox-bot` | Native `*Ox` chat commands, timed announcements, Live Giveaways, Cross-Platform Polls & Local Channel Points |
| `streamox-alerts` | Twitch EventSub WebSocket client + local Donation Webhook listener (Ko-fi / StreamElements / Custom JSON) |
| `streamox-irl` | Home-PC SRT ingest manager, LAN/Tailscale endpoint discovery & Disconnect Protection hysteresis state machine |
| `streamox-producer` | Role-based Moderator permissions, Cloudflare Quick Tunnel, `!sox` chat fallback & `.soxpatch` / GitHub Gist sync plugin |

---

## Roadmap

- **v1.3 (Current)**: Multi-layer Capture Sources, Nested Scenes, Source Filter Stack, Pro Add Source Modal, Studio Mode (Preview/Program), Vertical dB Mixer, Pets 2.0, `EN`/`SK`/`CZ` localization.
- **v1.4**: Native `wgpu` zero-copy DXGI GPU compositor & hardware-accelerated DirectShow Virtual Camera filter.
- **v1.5**: Linux (Wayland/PipeWire) & macOS (ScreenCaptureKit) native backend parity.
- **v2.0**: StreamOx Cloud Relay (optional) & official web Overlay/Designer portal.

---

## License, Copyright & Brand Ownership

- **Copyright**: Copyright © 2026 **StreamOx Studio (Nufiiik)**. All rights reserved.
- **License**: Licensed strictly under **[GNU AGPL-3.0-only](LICENSE)**. Any modified or network-hosted derivative work must disclose complete corresponding source code under AGPL-3.0-only and retain all copyright & [`NOTICE`](NOTICE) attributions.
- **Trademarks**: The names **StreamOx**, **KickOx**, **TwitchOx**, **YouTubeOx**, and all official emblems/banners are protected trademarks of **StreamOx Studio (Nufiiik)**. Forks must rebrand per [`TRADEMARK.md`](TRADEMARK.md).
- **Commercial Licensing**: Need a proprietary/white-label license without AGPL-3.0 copyleft? See [`NOTICE`](NOTICE).
