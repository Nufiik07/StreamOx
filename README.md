# StreamOx v1.2

**Zero-Chromium, ultra-lightweight, all-in-one streaming & IRL studio in Rust — replacing OBS Studio, StreamElements, Stream Deck, NOALBS, Pulsoid relays, and paid cloud IRL/producer platforms.**

No Electron. No CEF browser sources eating gigabytes of RAM. Native GPU-accelerated `egui` studio UI with **Performance Sleep Mode (`F12`)**, **Photoshop-lite Animated Overlay Studio**, **Global 1-Click PANIC Shield**, **1-Click OBS Studio Scene Importer**, **Home-PC IRL Engine + Anti-Dox Map + BLE Heart Rate (BPM)**, and **€0/Month Moderator Remote Producer + Offline Sync**.

---

## StreamOx v1.2 vs. OBS + StreamElements + LiveU/IRLToolkit

| Capability | StreamOx v1.2 | OBS + StreamElements + LiveU / IRLToolkit |
|---|---|---|
| **Gaming Overhead** | **Performance Sleep Mode (`F12`)** suspends UI/preview (~2 Hz eco), Zero Chromium | Heavy CEF browser sources + Electron companion apps |
| **Multistream (Twitch + Kick + YouTube)** | Built-in FFmpeg `tee` muxer (zero extra encode) + unified chat & `!1`–`!5` polls | Requires paid Restream or third-party plugins |
| **Overlay Designer & Media** | Photoshop-lite styles, no-code Entrance/Idle animations, **Video Layer** (trim/loop/chroma), **VOD-Safe YouTube Player**, 16 themes | Requires Photoshop/AE + manual browser source CSS |
| **Migration From OBS** | **1-Click OBS Studio Scene Importer** (`%APPDATA%\obs-studio\basic\scenes`) | Manual rebuild from scratch |
| **Global Emergency Safety** | **1-Click PANIC Shield (`Ctrl+Shift+Backspace`)** — mutes all, black cover, hides IRL map, stops TTS/sounds, 1-click resume | Manual multi-step scrambling |
| **Pro Mic Audio DSP** | Built-in 1-click **Rust RNNoise AI Noise Cancel**, Auto-Ducking, `-1 dB` Limiter & Soundboard | Requires VST plugins, Voicemeeter, or paid apps |
| **1-Monitor Ghost HUD** | Native Win32 `WDA_EXCLUDEFROMCAPTURE` + `F9` click-through lock, freely movable | Not built-in |
| **Home-PC IRL Rig + Anti-Dox Map + BPM** | **€0/month** SRT Listener + `/irl-cam` + NOALBS hysteresis + **Home Privacy Zone Map** + free **Web Bluetooth BLE Heart Rate** | €30–€300+/month LiveU / IRLToolkit + Pulsoid Pro + NOALBS |
| **Remote Moderator Producer** | **€0/month `/mod` Web Console** + Cloudflare Quick Tunnel + `!sox` chat fallback + Offline `.soxpatch` / GitHub Gist sync (zero secrets exposed!) | Paid cloud producer subscriptions |
| **Guest Cam & Portable Mode** | 1-click `/guest` browser camera link, USB `portable.txt` mode & GitHub Auto-Updater | Third-party VDO.Ninja setup |

---

## Workspace Architecture (13 Crates)

| Crate | Responsibility |
|---|---|
| `crates/streamox-core` | Async `EventBus`, `AppConfig`, searchable Category groups, Haversine Anti-Dox Home Zone, Heart Rate config, Global Panic snapshot, Sleep Mode, Portable path resolver, Semver updater |
| `crates/streamox-twitch` | Twitch IRCv3 WebSocket client + Helix Channel/Moderation & live `/helix/search/categories` |
| `crates/streamox-kick` | Kick Pusher WebSocket live chat client + badge/color parsing |
| `crates/streamox-youtube` | YouTube Live Chat polling + Super Chat donation detection |
| `crates/streamox-emotes` | Native 7TV, BetterTTV, and FrankerFaceZ global/channel emote loader & tokenizer |
| `crates/streamox-overlay` | `SceneCollection`, 16 animated themes, Photoshop-lite `LayerStyle` & `LayerAnimation`, 22 widget types (incl. Video, YouTube, IRL Map, Heart Rate, Guest Cam, Shape, Browser), Live Draw, `.soxpack`, **OBS Scene Importer** |
| `crates/streamox-engine` | `FfmpegBackend` (Auto-Reconnect, Outbound Compositor & 3-way `tee`), GDI Preview, Webcam Chroma Key, Video Layer decoder, RNNoise DSP, Recorder, Replay + 9:16 Clipper, TTS, Auto-Optimize |
| `crates/streamox-irl` | Home-PC SRT Listener, `DisconnectProtector` hysteresis engine, Tailscale/LAN IP detection, privacy location formatter |
| `crates/streamox-producer` | Role-based Moderator RBAC (`producer.toml`), Cloudflare Quick Tunnel (`cloudflared`), `!sox` chat fallback, `ProducerSyncPlugin` trait (`.soxpatch` + Free GitHub Gist sync) |
| `crates/streamox-remote` | Local `axum` + WebSocket server, PIN auth, Mobile Remote PWA (BLE HR + Live GPS), `/irl-cam`, `/guest` Guest Cam, `/mod` Moderator Producer Console & Chrome Bridge |
| `crates/streamox-bot` | `<Name>Ox` Chat Bot, Timers, Live Giveaways, Cross-Platform `LivePoll`, and `PointsStore` (`points.json`) |
| `crates/streamox-alerts` | Twitch EventSub WebSocket client, Donation Webhooks (Ko-fi / TipeeeStream / StreamElements), Alert Studio |
| `crates/streamox-app` | `streamox` native GPU desktop studio (`eframe`/`egui`), Performance Sleep Mode, Global Panic Shield, Ghost HUD, Dashboard, 10-tab Settings |

---

## Quick Start (Windows)

Prerequisites: Rust stable (MSVC) and `ffmpeg` in `PATH` (`winget install Gyan.FFmpeg`). Optional: `winget install Cloudflare.cloudflared` for 1-click free HTTPS `/mod` & `/guest` links.

```powershell
cargo test --workspace
cargo build --release
.\target\release\streamox.exe
```

### Portable Mode (USB-Ready)
Create an empty `portable.txt` file right next to `streamox.exe` — all configs, scenes, clips, and packs stay strictly inside that folder.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
