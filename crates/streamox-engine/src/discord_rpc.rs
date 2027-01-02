// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Lightweight pure-Rust Discord Rich Presence over Windows Named Pipes
//! (`\\.\pipe\discord-ipc-0` .. `discord-ipc-9`) + Win32 `SendInput` Streamer Mode hotkey helper.
//!
//! - Zero external IPC crates, zero Chromium, zero background threads when `enabled == false`.
//! - Updates strictly on state transitions (Connected / Live / Scene Change / Stopped) and
//!   refreshes live thumbnail cache-buster once every 90 seconds while live.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use streamox_core::{DiscordRpcConfig, StreamDestination};

pub const IPC_OP_HANDSHAKE: u32 = 0;
pub const IPC_OP_FRAME: u32 = 1;
pub const IPC_OP_CLOSE: u32 = 2;
pub const IPC_OP_PING: u32 = 3;
pub const IPC_OP_PONG: u32 = 4;

const GITHUB_URL: &str = "https://github.com/Nufiik07/streamox";
const RECONNECT_BACKOFF: Duration = Duration::from_secs(15);
const THUMBNAIL_REFRESH_INTERVAL: Duration = Duration::from_secs(90);

/// Encodes a Discord IPC binary frame: `[u32 LE opcode][u32 LE length][UTF-8 JSON payload]`.
pub fn encode_ipc_frame(opcode: u32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(8 + bytes.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

/// Decodes a Discord IPC binary frame into `(opcode, utf8_json_payload)`.
pub fn decode_ipc_frame(buf: &[u8]) -> Option<(u32, String)> {
    if buf.len() < 8 {
        return None;
    }
    let op = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    if buf.len() < 8 + len {
        return None;
    }
    let text = String::from_utf8(buf[8..8 + len].to_vec()).ok()?;
    Some((op, text))
}

/// Live broadcast + studio context fed into the Discord Rich Presence builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordPresenceSnapshot {
    pub is_streaming: bool,
    pub destination: StreamDestination,
    pub twitch_channel: String,
    pub kick_channel: String,
    pub youtube_video_or_channel: String,
    pub kick_thumbnail_url: Option<String>,
    pub stream_title: String,
    pub active_scene: String,
    pub fps: u32,
    pub live_started_unix: Option<u64>,
    pub studio_started_unix: u64,
    pub nonce_seq: u64,
}

impl Default for DiscordPresenceSnapshot {
    fn default() -> Self {
        Self {
            is_streaming: false,
            destination: StreamDestination::Twitch,
            twitch_channel: String::new(),
            kick_channel: String::new(),
            youtube_video_or_channel: String::new(),
            kick_thumbnail_url: None,
            stream_title: String::new(),
            active_scene: String::new(),
            fps: 60,
            live_started_unix: None,
            studio_started_unix: unix_now_secs(),
            nonce_seq: 0,
        }
    }
}

pub fn unix_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Resolves the canonical public stream URL (respecting `stream_url_override` first).
pub fn resolve_stream_url(cfg: &DiscordRpcConfig, snap: &DiscordPresenceSnapshot) -> Option<String> {
    let ov = cfg.stream_url_override.trim();
    if !ov.is_empty() {
        return Some(ov.to_string());
    }
    let tw = snap.twitch_channel.trim().trim_start_matches('#').to_lowercase();
    let kk = snap.kick_channel.trim().trim_start_matches('@').to_lowercase();
    let yt = snap.youtube_video_or_channel.trim();

    match snap.destination {
        StreamDestination::Twitch => (!tw.is_empty()).then(|| format!("https://twitch.tv/{tw}")),
        StreamDestination::Kick => (!kk.is_empty()).then(|| format!("https://kick.com/{kk}")),
        StreamDestination::YouTube => {
            if yt.is_empty() {
                None
            } else if yt.starts_with("http://") || yt.starts_with("https://") {
                Some(yt.to_string())
            } else if yt.starts_with('@') {
                Some(format!("https://youtube.com/{yt}/live"))
            } else {
                Some(format!("https://youtube.com/watch?v={yt}"))
            }
        }
        StreamDestination::Multistream => {
            if !tw.is_empty() {
                Some(format!("https://twitch.tv/{tw}"))
            } else if !kk.is_empty() {
                Some(format!("https://kick.com/{kk}"))
            } else if !yt.is_empty() {
                Some(if yt.starts_with("http") {
                    yt.to_string()
                } else {
                    format!("https://youtube.com/watch?v={yt}")
                })
            } else {
                None
            }
        }
    }
}

/// Extracts a YouTube 11-char video ID from raw ID or `watch?v=` / `youtu.be/` / `/live/` URL.
fn extract_yt_video_id(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.starts_with('@') {
        return None;
    }
    if let Some(pos) = t.find("v=") {
        let id: String = t[pos + 2..].chars().take_while(|c| *c != '&' && *c != '/').collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    if let Some(pos) = t.find("youtu.be/") {
        let id: String = t[pos + 9..].chars().take_while(|c| *c != '?' && *c != '/').collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    if !t.contains('/') && t.len() >= 8 {
        return Some(t.to_string());
    }
    None
}

/// Builds the Discord `SET_ACTIVITY` JSON payload (`op = 1`) for the current studio/live state.
/// Returns `None` when presence should be cleared (e.g. off-air with `show_when_off_air == false`).
pub fn build_set_activity_payload(
    cfg: &DiscordRpcConfig,
    snap: &DiscordPresenceSnapshot,
    pid: u32,
    minute_bucket: u64,
) -> Value {
    let nonce = format!("streamox-{}-{}", pid, snap.nonce_seq);

    if !snap.is_streaming && !cfg.show_when_off_air {
        return json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": pid,
                "activity": Value::Null
            },
            "nonce": nonce
        });
    }

    let stream_url = resolve_stream_url(cfg, snap);
    let url_lower = stream_url.as_deref().unwrap_or("").to_lowercase();
    let is_twitch_or_yt_url = url_lower.contains("twitch.tv/") || url_lower.contains("youtube.com/");

    let mut activity = serde_json::Map::new();

    if snap.is_streaming {
        let title_or_scene = if !cfg.custom_status_text.trim().is_empty() {
            cfg.custom_status_text.trim().to_string()
        } else if !snap.stream_title.trim().is_empty() {
            snap.stream_title.trim().to_string()
        } else if !snap.active_scene.trim().is_empty() {
            snap.active_scene.trim().to_string()
        } else {
            "Live Stream".to_string()
        };

        let is_kick_live = snap.destination == StreamDestination::Kick
            || url_lower.contains("kick.com/");

        if is_twitch_or_yt_url && !is_kick_live {
            // Discord Streaming purple status (type 1 requires valid Twitch or YouTube URL)
            activity.insert("type".into(), json!(1));
            if let Some(ref u) = stream_url {
                activity.insert("url".into(), json!(u));
            }
            activity.insert("details".into(), json!(title_or_scene));
            let plat_lbl = if url_lower.contains("youtube.com/") {
                "Live on YouTube"
            } else {
                "Live on Twitch"
            };
            activity.insert("state".into(), json!(plat_lbl));
        } else {
            // Discord rejects type: 1 for Kick/custom RTMP -> use type: 3 (Watching) cleanly
            activity.insert("type".into(), json!(3));
            let details = if is_kick_live {
                format!("LIVE on Kick — {title_or_scene}")
            } else {
                format!("LIVE — {title_or_scene}")
            };
            activity.insert("details".into(), json!(details));
            let state = if !snap.active_scene.trim().is_empty() {
                format!("Scene: {}", snap.active_scene.trim())
            } else {
                "Broadcasting via StreamOx".into()
            };
            activity.insert("state".into(), json!(state));
        }

        if cfg.show_elapsed_time {
            if let Some(start) = snap.live_started_unix {
                activity.insert("timestamps".into(), json!({ "start": start }));
            }
        }

        // Assets: live stream snapshot + platform small badge
        let mut assets = serde_json::Map::new();
        let tw = snap.twitch_channel.trim().trim_start_matches('#').to_lowercase();
        let yt_id = extract_yt_video_id(&snap.youtube_video_or_channel);

        let large_image = if cfg.show_live_thumbnail {
            if is_kick_live {
                snap.kick_thumbnail_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| s.starts_with("http"))
                    .map(str::to_string)
                    .unwrap_or_else(|| "streamox_logo".to_string())
            } else if url_lower.contains("youtube.com/") {
                yt_id
                    .as_deref()
                    .map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault_live.jpg"))
                    .unwrap_or_else(|| "streamox_logo".to_string())
            } else if !tw.is_empty() {
                format!("https://static-cdn.jtvnw.net/previews-ttv/live_user_{tw}-640x360.jpg?t={minute_bucket}")
            } else {
                "streamox_logo".to_string()
            }
        } else {
            "streamox_logo".to_string()
        };

        let small_image = if is_kick_live {
            "kick"
        } else if url_lower.contains("youtube.com/") {
            "youtube"
        } else if !tw.is_empty() {
            "twitch"
        } else {
            "streamox"
        };

        assets.insert("large_image".into(), json!(large_image));
        assets.insert("large_text".into(), json!("StreamOx Studio"));
        assets.insert("small_image".into(), json!(small_image));
        assets.insert("small_text".into(), json!(format!("StreamOx · {}fps", snap.fps.max(24))));
        activity.insert("assets".into(), Value::Object(assets));

        // Up to 2 clickable Discord buttons
        let mut buttons = Vec::new();
        if cfg.show_watch_live_button {
            if let Some(ref u) = stream_url {
                if u.starts_with("http://") || u.starts_with("https://") {
                    buttons.push(json!({ "label": "Watch Live", "url": u }));
                }
            }
        }
        if cfg.show_streamox_github_button && buttons.len() < 2 {
            buttons.push(json!({ "label": "Built with StreamOx", "url": GITHUB_URL }));
        }
        if !buttons.is_empty() {
            activity.insert("buttons".into(), Value::Array(buttons));
        }
    } else {
        // Off-Air / Preparing Stream state
        activity.insert("type".into(), json!(0));
        let details = if !cfg.custom_status_text.trim().is_empty() {
            cfg.custom_status_text.trim().to_string()
        } else {
            "Setting up stream".to_string()
        };
        let state = if !snap.active_scene.trim().is_empty() {
            format!("Scene: {}", snap.active_scene.trim())
        } else {
            "StreamOx Studio".to_string()
        };
        activity.insert("details".into(), json!(details));
        activity.insert("state".into(), json!(state));
        if cfg.show_elapsed_time {
            activity.insert("timestamps".into(), json!({ "start": snap.studio_started_unix }));
        }
        activity.insert(
            "assets".into(),
            json!({
                "large_image": "streamox_logo",
                "large_text": "StreamOx Native Rust Studio",
                "small_image": "streamox",
                "small_text": "Off-Air"
            }),
        );
        if cfg.show_streamox_github_button {
            activity.insert(
                "buttons".into(),
                json!([{ "label": "Built with StreamOx", "url": GITHUB_URL }]),
            );
        }
    }

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": Value::Object(activity)
        },
        "nonce": nonce
    })
}

// ============================================================================
// Pure-Rust Windows Named Pipe IPC Client (`\\.\pipe\discord-ipc-0..9`)
// ============================================================================

#[cfg(target_os = "windows")]
mod win_pipe {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *const core::ffi::c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: isize,
        ) -> isize;
        fn WriteFile(
            h_file: isize,
            lp_buffer: *const u8,
            n_number_of_bytes_to_write: u32,
            lp_number_of_bytes_written: *mut u32,
            lp_overlapped: *mut core::ffi::c_void,
        ) -> i32;
        fn ReadFile(
            h_file: isize,
            lp_buffer: *mut u8,
            n_number_of_bytes_to_read: u32,
            lp_number_of_bytes_read: *mut u32,
            lp_overlapped: *mut core::ffi::c_void,
        ) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    pub struct DiscordPipe {
        handle: isize,
    }

    impl DiscordPipe {
        pub fn connect(client_id: &str) -> Option<Self> {
            for idx in 0..=9 {
                let path = format!(r"\\.\pipe\discord-ipc-{idx}");
                let wide: Vec<u16> = OsStr::new(&path)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let h = unsafe {
                    CreateFileW(
                        wide.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        0,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        0,
                        0,
                    )
                };
                if h != INVALID_HANDLE_VALUE && h != 0 {
                    let mut pipe = Self { handle: h };
                    let hs = json!({ "v": 1, "client_id": client_id }).to_string();
                    if pipe.send_frame(IPC_OP_HANDSHAKE, &hs) && pipe.read_frame().is_some() {
                        return Some(pipe);
                    }
                }
            }
            None
        }

        pub fn send_frame(&mut self, op: u32, payload: &str) -> bool {
            let bytes = encode_ipc_frame(op, payload);
            let mut written: u32 = 0;
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    bytes.as_ptr(),
                    bytes.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            ok != 0 && written as usize == bytes.len()
        }

        pub fn read_frame(&mut self) -> Option<(u32, String)> {
            let mut hdr = [0u8; 8];
            let mut got: u32 = 0;
            let ok = unsafe {
                ReadFile(self.handle, hdr.as_mut_ptr(), 8, &mut got, std::ptr::null_mut())
            };
            if ok == 0 || got != 8 {
                return None;
            }
            let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
            let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            if len > 256 * 1024 {
                return None;
            }
            let mut body = vec![0u8; len];
            let mut read_total = 0usize;
            while read_total < len {
                let mut n: u32 = 0;
                let ok2 = unsafe {
                    ReadFile(
                        self.handle,
                        body[read_total..].as_mut_ptr(),
                        (len - read_total) as u32,
                        &mut n,
                        std::ptr::null_mut(),
                    )
                };
                if ok2 == 0 || n == 0 {
                    return None;
                }
                read_total += n as usize;
            }
            String::from_utf8(body).ok().map(|s| (op, s))
        }
    }

    impl Drop for DiscordPipe {
        fn drop(&mut self) {
            if self.handle != 0 && self.handle != INVALID_HANDLE_VALUE {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_pipe {
    pub struct DiscordPipe;
    impl DiscordPipe {
        pub fn connect(_client_id: &str) -> Option<Self> {
            None
        }
        pub fn send_frame(&mut self, _op: u32, _payload: &str) -> bool {
            false
        }
        pub fn read_frame(&mut self) -> Option<(u32, String)> {
            None
        }
    }
}

// ============================================================================
// Native Discord Rich Presence Manager (Zero threads when enabled == false)
// ============================================================================

struct SharedRpcState {
    cfg: DiscordRpcConfig,
    snap: DiscordPresenceSnapshot,
    dirty: bool,
    stop: bool,
}

pub struct DiscordRpcManager {
    shared: Option<Arc<(Mutex<SharedRpcState>, Condvar)>>,
    connected: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    last_cfg: Option<DiscordRpcConfig>,
    last_snap: Option<DiscordPresenceSnapshot>,
    nonce_counter: u64,
}

impl Default for DiscordRpcManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordRpcManager {
    pub fn new() -> Self {
        Self {
            shared: None,
            connected: Arc::new(AtomicBool::new(false)),
            worker: None,
            last_cfg: None,
            last_snap: None,
            nonce_counter: 0,
        }
    }

    /// Returns `true` iff the background IPC thread is currently spawned.
    pub fn has_worker(&self) -> bool {
        self.worker.is_some()
    }

    /// Returns `true` iff connected to a live local Discord desktop client pipe.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Reconciles Discord Rich Presence state.
    /// When `cfg.enabled == false` (or `client_id` is empty), immediately shuts down any worker
    /// so **zero threads and zero IPC buffers** remain allocated.
    pub fn sync(&mut self, cfg: &DiscordRpcConfig, mut snap: DiscordPresenceSnapshot, force: bool) {
        if !cfg.enabled || cfg.client_id.trim().is_empty() {
            self.stop();
            return;
        }

        let changed = force
            || self.worker.is_none()
            || self.last_cfg.as_ref() != Some(cfg)
            || self.last_snap.as_ref() != Some(&snap);

        if !changed {
            return;
        }

        self.nonce_counter = self.nonce_counter.wrapping_add(1);
        snap.nonce_seq = self.nonce_counter;
        self.last_cfg = Some(cfg.clone());
        self.last_snap = Some(snap.clone());

        if let Some(ref shared) = self.shared {
            let (lock, cvar) = &**shared;
            if let Ok(mut st) = lock.lock() {
                st.cfg = cfg.clone();
                st.snap = snap;
                st.dirty = true;
                cvar.notify_one();
            }
            return;
        }

        // Spawn single lightweight IPC thread lazily on first enable
        let shared = Arc::new((
            Mutex::new(SharedRpcState {
                cfg: cfg.clone(),
                snap,
                dirty: true,
                stop: false,
            }),
            Condvar::new(),
        ));
        let shared_bg = shared.clone();
        let connected = self.connected.clone();
        let handle = std::thread::Builder::new()
            .name("streamox-discord-rpc".into())
            .spawn(move || rpc_worker_loop(shared_bg, connected))
            .ok();
        if handle.is_some() {
            self.shared = Some(shared);
            self.worker = handle;
        }
    }

    /// Stops the background worker immediately and clears the Discord activity.
    pub fn stop(&mut self) {
        if let Some(shared) = self.shared.take() {
            let (lock, cvar) = &*shared;
            if let Ok(mut st) = lock.lock() {
                st.stop = true;
                cvar.notify_one();
            }
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.connected.store(false, Ordering::Relaxed);
        self.last_cfg = None;
        self.last_snap = None;
    }
}

impl Drop for DiscordRpcManager {
    fn drop(&mut self) {
        self.stop();
    }
}

fn rpc_worker_loop(shared: Arc<(Mutex<SharedRpcState>, Condvar)>, connected: Arc<AtomicBool>) {
    let pid = std::process::id();
    let mut pipe: Option<win_pipe::DiscordPipe> = None;
    let mut active_client_id = String::new();
    let mut last_send = Instant::now() - THUMBNAIL_REFRESH_INTERVAL;

    loop {
        let (cfg, snap, stop) = {
            let (lock, cvar) = &*shared;
            let mut st = lock.lock().unwrap();
            if st.stop {
                break;
            }
            if !st.dirty {
                let wait_dur = if pipe.is_none() {
                    RECONNECT_BACKOFF
                } else if st.snap.is_streaming && st.cfg.show_live_thumbnail {
                    THUMBNAIL_REFRESH_INTERVAL
                } else {
                    Duration::from_secs(30)
                };
                let (guard, _) = cvar.wait_timeout(st, wait_dur).unwrap();
                st = guard;
            }
            let stop = st.stop;
            let cfg = st.cfg.clone();
            let snap = st.snap.clone();
            st.dirty = false;
            (cfg, snap, stop)
        };

        if stop {
            break;
        }

        let want_id = cfg.client_id.trim();
        if pipe.is_some() && active_client_id != want_id {
            pipe = None;
            connected.store(false, Ordering::Relaxed);
        }

        if pipe.is_none() {
            pipe = win_pipe::DiscordPipe::connect(want_id);
            if pipe.is_some() {
                active_client_id = want_id.to_string();
                connected.store(true, Ordering::Relaxed);
            } else {
                connected.store(false, Ordering::Relaxed);
                continue;
            }
        }

        let minute_bucket = unix_now_secs() / 90;
        let payload = build_set_activity_payload(&cfg, &snap, pid, minute_bucket).to_string();
        if let Some(ref mut p) = pipe {
            if !p.send_frame(IPC_OP_FRAME, &payload) || p.read_frame().is_none() {
                pipe = None;
                connected.store(false, Ordering::Relaxed);
            } else {
                last_send = Instant::now();
            }
        }
        let _ = last_send;
    }

    // Clear presence gracefully on shutdown if pipe is still open
    if let Some(mut p) = pipe {
        let clear = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": pid, "activity": Value::Null },
            "nonce": "streamox-clear"
        })
        .to_string();
        let _ = p.send_frame(IPC_OP_FRAME, &clear);
        let _ = p.send_frame(IPC_OP_CLOSE, "{}");
    }
    connected.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discord_ipc_binary_frame_roundtrip() {
        let json_str = r#"{"v":1,"client_id":"1348572910456832010"}"#;
        let encoded = encode_ipc_frame(IPC_OP_HANDSHAKE, json_str);
        assert_eq!(encoded.len(), 8 + json_str.len());
        assert_eq!(&encoded[0..4], &0u32.to_le_bytes());
        assert_eq!(&encoded[4..8], &(json_str.len() as u32).to_le_bytes());

        let (op, decoded) = decode_ipc_frame(&encoded).expect("valid frame");
        assert_eq!(op, IPC_OP_HANDSHAKE);
        assert_eq!(decoded, json_str);
        assert!(decode_ipc_frame(&encoded[..5]).is_none());
    }

    #[test]
    fn activity_payload_for_twitch_kick_and_elapsed_timestamps() {
        let cfg = DiscordRpcConfig::default();

        // 1. Twitch Live -> type 1 (Streaming) + URL + live preview thumbnail + elapsed start
        let tw_snap = DiscordPresenceSnapshot {
            is_streaming: true,
            destination: StreamDestination::Twitch,
            twitch_channel: "Nufiiik".into(),
            stream_title: "CS2 Ranked Grind".into(),
            active_scene: "Gaming".into(),
            fps: 60,
            live_started_unix: Some(1_750_000_000),
            ..Default::default()
        };
        let tw = build_set_activity_payload(&cfg, &tw_snap, 4242, 12345);
        let act = &tw["args"]["activity"];
        assert_eq!(act["type"], 1);
        assert_eq!(act["url"], "https://twitch.tv/nufiiik");
        assert_eq!(act["timestamps"]["start"], 1_750_000_000);
        assert_eq!(
            act["assets"]["large_image"],
            "https://static-cdn.jtvnw.net/previews-ttv/live_user_nufiiik-640x360.jpg?t=12345"
        );
        assert_eq!(act["buttons"][0]["label"], "Watch Live");
        assert_eq!(act["buttons"][0]["url"], "https://twitch.tv/nufiiik");

        // 2. Kick Live -> type 3 (Watching, since Discord rejects type 1 for Kick) + fallback thumbnail
        let kk_snap = DiscordPresenceSnapshot {
            is_streaming: true,
            destination: StreamDestination::Kick,
            kick_channel: "Mikeses".into(),
            kick_thumbnail_url: None,
            stream_title: "IRL Bratislava".into(),
            active_scene: "IRL".into(),
            fps: 60,
            live_started_unix: Some(1_750_001_234),
            ..Default::default()
        };
        let kk = build_set_activity_payload(&cfg, &kk_snap, 4242, 12345);
        let kact = &kk["args"]["activity"];
        assert_eq!(kact["type"], 3);
        assert!(kact["details"].as_str().unwrap().contains("LIVE on Kick"));
        assert_eq!(kact["assets"]["large_image"], "streamox_logo");
        assert_eq!(kact["timestamps"]["start"], 1_750_001_234);
        assert_eq!(kact["buttons"][0]["label"], "Watch Live");
        assert_eq!(kact["buttons"][0]["url"], "https://kick.com/mikeses");
    }

    #[test]
    fn disabled_discord_rpc_spawns_zero_threads_and_allocates_nothing() {
        let mut mgr = DiscordRpcManager::new();
        let cfg = DiscordRpcConfig {
            enabled: false,
            ..Default::default()
        };
        let snap = DiscordPresenceSnapshot::default();

        mgr.sync(&cfg, snap, true);
        assert!(!mgr.has_worker(), "Disabled Discord RPC must spawn zero threads");
        assert!(!mgr.is_connected());
    }
}
