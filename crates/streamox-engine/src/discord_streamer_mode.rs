// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Lightweight pure-Rust Win32 Discord Streamer Mode controller (0 idle RAM, 0 background threads).
//!
//! - Verifies `Discord.exe` (or `DiscordPTB.exe` / `DiscordCanary.exe`) is actively running via
//!   Win32 `CreateToolhelp32Snapshot` BEFORE firing any keystrokes via `SendInput`.
//! - Tracks `streamer_mode_toggled_by_app` so Streamer Mode toggles ON once on Start Streaming,
//!   and cleanly toggles back OFF on Stop Streaming or graceful app exit (`Drop`).

/// Default shortcut matching a dedicated Discord Streamer Mode keybind (zero game conflicts).
pub const DEFAULT_DISCORD_STREAMER_MODE_HOTKEY: &str = "Ctrl+Alt+Shift+F12";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamerModeResult {
    /// Sent key combo successfully.
    Toggled,
    /// Feature disabled or already in desired state — no keystrokes sent.
    Skipped,
    /// Discord desktop process is not running — keystrokes safely suppressed.
    DiscordNotRunning,
    /// Configured hotkey string contained no valid keys.
    InvalidHotkey,
    /// OS `SendInput` call failed or not on Windows.
    SendFailed,
}

/// Checks whether `Discord.exe`, `DiscordPTB.exe`, or `DiscordCanary.exe` is currently running.
/// Zero allocations beyond the Win32 stack struct; zero background threads.
pub fn is_discord_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_proc::is_any_discord_process_running()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Parses a human-readable hotkey combo (e.g. `"Ctrl+Alt+Shift+F12"`) into Windows Virtual-Key codes.
pub fn parse_hotkey_vk_combo(combo: &str) -> Vec<u16> {
    let mut keys = Vec::new();
    for raw in combo.split('+') {
        let tok = raw.trim().to_uppercase();
        let vk = match tok.as_str() {
            "CTRL" | "CONTROL" => Some(0x11),
            "ALT" | "MENU" => Some(0x12),
            "SHIFT" => Some(0x10),
            "F1" => Some(0x70),
            "F2" => Some(0x71),
            "F3" => Some(0x72),
            "F4" => Some(0x73),
            "F5" => Some(0x74),
            "F6" => Some(0x75),
            "F7" => Some(0x76),
            "F8" => Some(0x77),
            "F9" => Some(0x78),
            "F10" => Some(0x79),
            "F11" => Some(0x7A),
            "F12" => Some(0x7B),
            "F13" => Some(0x7C),
            "F14" => Some(0x7D),
            "F15" => Some(0x7E),
            "F16" => Some(0x7F),
            "F17" => Some(0x80),
            "F18" => Some(0x81),
            "F19" => Some(0x82),
            "F20" => Some(0x83),
            "F21" => Some(0x84),
            "F22" => Some(0x85),
            "F23" => Some(0x86),
            "F24" => Some(0x87),
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    Some(b as u16)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(code) = vk {
            if !keys.contains(&code) {
                keys.push(code);
            }
        }
    }
    keys
}

/// Sends a single synthesized key combination via Win32 `SendInput`.
pub fn send_hotkey_combo_raw(combo: &str) -> bool {
    let vks = parse_hotkey_vk_combo(combo);
    if vks.is_empty() {
        return false;
    }

    #[cfg(target_os = "windows")]
    {
        win_input::send_vk_chord(&vks)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = vks;
        false
    }
}

/// Stateful controller that guarantees Discord Streamer Mode is toggled ON once at stream start
/// (only if Discord is actually running) and automatically restored OFF on stop or app exit (`Drop`).
pub struct DiscordStreamerModeController {
    streamer_mode_toggled_by_app: bool,
    last_hotkey: String,
    check_running: fn() -> bool,
    fire_keys: fn(&str) -> bool,
}

impl Default for DiscordStreamerModeController {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordStreamerModeController {
    pub fn new() -> Self {
        Self {
            streamer_mode_toggled_by_app: false,
            last_hotkey: DEFAULT_DISCORD_STREAMER_MODE_HOTKEY.to_string(),
            check_running: is_discord_running,
            fire_keys: send_hotkey_combo_raw,
        }
    }

    #[cfg(test)]
    fn with_hooks(check_running: fn() -> bool, fire_keys: fn(&str) -> bool) -> Self {
        Self {
            streamer_mode_toggled_by_app: false,
            last_hotkey: DEFAULT_DISCORD_STREAMER_MODE_HOTKEY.to_string(),
            check_running,
            fire_keys,
        }
    }

    pub fn is_toggled_by_app(&self) -> bool {
        self.streamer_mode_toggled_by_app
    }

    /// Triggers Discord Streamer Mode ON when going live (if enabled and Discord is running).
    pub fn on_stream_start(&mut self, enabled: bool, combo: &str) -> StreamerModeResult {
        if !enabled || self.streamer_mode_toggled_by_app {
            return StreamerModeResult::Skipped;
        }
        if parse_hotkey_vk_combo(combo).is_empty() {
            return StreamerModeResult::InvalidHotkey;
        }
        if !(self.check_running)() {
            return StreamerModeResult::DiscordNotRunning;
        }
        if (self.fire_keys)(combo) {
            self.streamer_mode_toggled_by_app = true;
            self.last_hotkey = combo.to_string();
            StreamerModeResult::Toggled
        } else {
            StreamerModeResult::SendFailed
        }
    }

    /// Restores Discord Streamer Mode OFF when stream stops (only if previously toggled by StreamOx).
    pub fn on_stream_stop(&mut self, combo: &str) -> StreamerModeResult {
        if !self.streamer_mode_toggled_by_app {
            return StreamerModeResult::Skipped;
        }
        self.streamer_mode_toggled_by_app = false;
        let effective = if combo.trim().is_empty() {
            self.last_hotkey.as_str()
        } else {
            combo
        };
        if !(self.check_running)() {
            return StreamerModeResult::DiscordNotRunning;
        }
        if (self.fire_keys)(effective) {
            StreamerModeResult::Toggled
        } else {
            StreamerModeResult::SendFailed
        }
    }

    /// Manual `Test Toggle` button in Settings — verifies `Discord.exe` is running first.
    pub fn test_toggle(&self, combo: &str) -> StreamerModeResult {
        if parse_hotkey_vk_combo(combo).is_empty() {
            return StreamerModeResult::InvalidHotkey;
        }
        if !(self.check_running)() {
            return StreamerModeResult::DiscordNotRunning;
        }
        if (self.fire_keys)(combo) {
            StreamerModeResult::Toggled
        } else {
            StreamerModeResult::SendFailed
        }
    }
}

impl Drop for DiscordStreamerModeController {
    fn drop(&mut self) {
        if self.streamer_mode_toggled_by_app {
            let hk = self.last_hotkey.clone();
            let _ = self.on_stream_stop(&hk);
        }
    }
}

#[cfg(target_os = "windows")]
mod win_proc {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    pub fn is_any_discord_process_running() -> bool {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap == 0 {
                return false;
            }
            let mut entry = ProcessEntry32W {
                dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
                cnt_usage: 0,
                th32_process_id: 0,
                th32_default_heap_id: 0,
                th32_module_id: 0,
                cnt_threads: 0,
                th32_parent_process_id: 0,
                pc_pri_class_base: 0,
                dw_flags: 0,
                sz_exe_file: [0u16; 260],
            };
            let mut found = false;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry
                        .sz_exe_file
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.sz_exe_file.len());
                    let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                    if name.eq_ignore_ascii_case("Discord.exe")
                        || name.eq_ignore_ascii_case("DiscordPTB.exe")
                        || name.eq_ignore_ascii_case("DiscordCanary.exe")
                    {
                        found = true;
                        break;
                    }
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
            found
        }
    }
}

#[cfg(target_os = "windows")]
mod win_input {
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion {
        ki: KeybdInput,
        _pad: [u8; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        r#type: u32,
        u: InputUnion,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    }

    pub fn send_vk_chord(vks: &[u16]) -> bool {
        let mut inputs = Vec::with_capacity(vks.len() * 2);
        for &vk in vks {
            inputs.push(Input {
                r#type: INPUT_KEYBOARD,
                u: InputUnion {
                    ki: KeybdInput {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: 0,
                        time: 0,
                        dw_extra_info: 0,
                    },
                },
            });
        }
        for &vk in vks.iter().rev() {
            inputs.push(Input {
                r#type: INPUT_KEYBOARD,
                u: InputUnion {
                    ki: KeybdInput {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: KEYEVENTF_KEYUP,
                        time: 0,
                        dw_extra_info: 0,
                    },
                },
            });
        }
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<Input>() as i32,
            )
        };
        sent as usize == inputs.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static MOCK_FIRE_COUNT: AtomicUsize = AtomicUsize::new(0);

    fn always_running() -> bool {
        true
    }
    fn never_running() -> bool {
        false
    }
    fn count_fire(_combo: &str) -> bool {
        MOCK_FIRE_COUNT.fetch_add(1, Ordering::SeqCst);
        true
    }

    #[test]
    fn parses_default_ctrl_alt_shift_f12_shortcut() {
        let vks = parse_hotkey_vk_combo(DEFAULT_DISCORD_STREAMER_MODE_HOTKEY);
        assert_eq!(vks, vec![0x11, 0x12, 0x10, 0x7B]);
        assert!(parse_hotkey_vk_combo("   ").is_empty());
    }

    #[test]
    fn suppresses_keys_when_discord_not_running_and_restores_on_drop() {
        MOCK_FIRE_COUNT.store(0, Ordering::SeqCst);

        // When Discord is closed, keys MUST NOT be sent
        let mut closed = DiscordStreamerModeController::with_hooks(never_running, count_fire);
        assert_eq!(
            closed.on_stream_start(true, DEFAULT_DISCORD_STREAMER_MODE_HOTKEY),
            StreamerModeResult::DiscordNotRunning
        );
        assert!(!closed.is_toggled_by_app());
        assert_eq!(
            closed.test_toggle(DEFAULT_DISCORD_STREAMER_MODE_HOTKEY),
            StreamerModeResult::DiscordNotRunning
        );
        assert_eq!(MOCK_FIRE_COUNT.load(Ordering::SeqCst), 0);

        // When Discord is running: Start fires once, duplicate Start skips, Drop restores OFF!
        {
            let mut live = DiscordStreamerModeController::with_hooks(always_running, count_fire);
            assert_eq!(
                live.on_stream_start(true, DEFAULT_DISCORD_STREAMER_MODE_HOTKEY),
                StreamerModeResult::Toggled
            );
            assert!(live.is_toggled_by_app());
            assert_eq!(
                live.on_stream_start(true, DEFAULT_DISCORD_STREAMER_MODE_HOTKEY),
                StreamerModeResult::Skipped
            );
            assert_eq!(MOCK_FIRE_COUNT.load(Ordering::SeqCst), 1);
        }
        // Drop fired the restore toggle automatically!
        assert_eq!(MOCK_FIRE_COUNT.load(Ordering::SeqCst), 2);
    }
}
