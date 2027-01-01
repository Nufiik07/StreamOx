// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Windows window/game enumerator, OBS-style deduplication, Window Match Priority resolver,
//! and active foreground process watcher.
//! Isolated cleanly behind `#[cfg(target_os = "windows")]` for cross-platform readiness.

use std::collections::HashSet;
use streamox_core::WindowMatchPriority;

/// A visible running Windows application or game window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub title: String,
    pub exe_name: String,
    pub window_class: String,
    pub pid: u32,
    pub is_fullscreen: bool,
}

impl WindowInfo {
    /// Formats cleanly in OBS Studio 32 notation: `[process.exe]: Window Title`.
    pub fn display_label(&self) -> String {
        if self.exe_name.trim().is_empty() {
            self.title.clone()
        } else {
            format!("[{}]: {}", self.exe_name.trim(), self.title.trim())
        }
    }
}

/// Deduplicates identical `(exe_name, title)` pairs (case-insensitive) and filters out
/// empty/system shell chrome windows so background widgets (like `SpotifyXboxGamebarWebView.exe`)
/// never spam duplicate rows in Window / Application Audio / Game Capture dropdowns.
pub fn deduplicate_windows(windows: Vec<WindowInfo>) -> Vec<WindowInfo> {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::with_capacity(windows.len());
    for mut w in windows {
        w.title = w.title.trim().to_string();
        w.exe_name = w.exe_name.trim().to_string();
        w.window_class = w.window_class.trim().to_string();
        if w.title.is_empty()
            || w.title.eq_ignore_ascii_case("Program Manager")
            || w.title.eq_ignore_ascii_case("Default IME")
            || w.title.eq_ignore_ascii_case("MSCTFIME UI")
        {
            continue;
        }
        let key = (w.exe_name.to_lowercase(), w.title.to_lowercase());
        if seen.insert(key) {
            out.push(w);
        }
    }
    out.sort_by(|a, b| {
        a.exe_name
            .to_lowercase()
            .cmp(&b.exe_name.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    out
}

/// Resolves the best matching running window using OBS Studio's 3-tier Window Match Priority:
/// 1. Exact `(exe_name, title)` match (if `exe_name` is set) or exact `title` match.
/// 2. `ExactTitle`: stops here and returns `None` if exact title did not match.
/// 3. `SameClass`: falls back to matching `window_class` (preferring same executable first).
/// 4. `SameExecutable`: falls back to any window with the same executable (reconnects automatically
///    when Spotify changes tracks or a game restarts/changes level title).
pub fn resolve_matching_window<'a>(
    windows: &'a [WindowInfo],
    title: &str,
    window_class: &str,
    exe_name: &str,
    priority: WindowMatchPriority,
) -> Option<&'a WindowInfo> {
    let t = title.trim();
    let c = window_class.trim();
    let e = exe_name.trim();

    if t.is_empty() && e.is_empty() && c.is_empty() {
        return None;
    }

    // Tier 1: Exact title match (preferring same exe when exe is known)
    if !t.is_empty() {
        if !e.is_empty() {
            if let Some(found) = windows
                .iter()
                .find(|w| w.exe_name.eq_ignore_ascii_case(e) && w.title.eq_ignore_ascii_case(t))
            {
                return Some(found);
            }
        }
        if let Some(found) = windows.iter().find(|w| w.title.eq_ignore_ascii_case(t)) {
            if e.is_empty() || found.exe_name.eq_ignore_ascii_case(e) {
                return Some(found);
            }
        }
    }

    match priority {
        WindowMatchPriority::ExactTitle => None,
        WindowMatchPriority::SameClass => {
            if c.is_empty() {
                return None;
            }
            if !e.is_empty() {
                if let Some(found) = windows.iter().find(|w| {
                    w.window_class.eq_ignore_ascii_case(c) && w.exe_name.eq_ignore_ascii_case(e)
                }) {
                    return Some(found);
                }
            }
            windows
                .iter()
                .find(|w| w.window_class.eq_ignore_ascii_case(c))
        }
        WindowMatchPriority::SameExecutable => {
            if e.is_empty() {
                return None;
            }
            if !c.is_empty() {
                if let Some(found) = windows.iter().find(|w| {
                    w.exe_name.eq_ignore_ascii_case(e) && w.window_class.eq_ignore_ascii_case(c)
                }) {
                    return Some(found);
                }
            }
            windows
                .iter()
                .find(|w| w.exe_name.eq_ignore_ascii_case(e))
        }
    }
}

/// Returns the first detected fullscreen application/game window (used by `GameCaptureMode::AnyFullscreen`).
pub fn find_fullscreen_window(windows: &[WindowInfo]) -> Option<&WindowInfo> {
    windows.iter().find(|w| {
        w.is_fullscreen
            && !w.exe_name.eq_ignore_ascii_case("explorer.exe")
            && !w.exe_name.eq_ignore_ascii_case("streamox.exe")
    })
}

/// Enumerates visible top-level windows with their title, Win32 class, `.exe` process name,
/// PID, and fullscreen flag, strictly deduplicated by `(exe, title)`.
pub fn list_visible_windows() -> Vec<WindowInfo> {
    #[cfg(target_os = "windows")]
    {
        deduplicate_windows(win_impl::list_visible_windows_raw())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// Returns the `.exe` filename of the currently focused foreground window (for Panic Shield & Auto-Game).
pub fn get_foreground_exe() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        win_impl::get_foreground_exe()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Returns full `WindowInfo` for the currently focused foreground window.
pub fn get_foreground_window_info() -> Option<WindowInfo> {
    #[cfg(target_os = "windows")]
    {
        win_impl::get_foreground_window_info()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Checks if a foreground `.exe` matches any name in a watchlist (case-insensitive).
pub fn matches_process_list(exe: &str, watchlist: &[String]) -> bool {
    let e = exe.trim();
    if e.is_empty() {
        return false;
    }
    watchlist.iter().any(|w| w.trim().eq_ignore_ascii_case(e))
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::WindowInfo;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };

    fn exe_for_pid(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = vec![0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 || len == 0 {
                return None;
            }
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            Path::new(&full)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        }
    }

    fn class_for_hwnd(hwnd: HWND) -> String {
        unsafe {
            let mut buf = [0u16; 256];
            let got = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if got > 0 {
                String::from_utf16_lossy(&buf[..got as usize]).trim().to_string()
            } else {
                String::new()
            }
        }
    }

    fn is_hwnd_fullscreen(hwnd: HWND) -> bool {
        unsafe {
            if IsIconic(hwnd) != 0 {
                return false;
            }
            let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut wr) == 0 {
                return false;
            }
            let w = wr.right - wr.left;
            let h = wr.bottom - wr.top;
            if w < 640 || h < 480 {
                return false;
            }
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if hmon.is_null() {
                return false;
            }
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) == 0 {
                return false;
            }
            let mr = mi.rcMonitor;
            let tol = 4;
            wr.left <= mr.left + tol
                && wr.top <= mr.top + tol
                && wr.right >= mr.right - tol
                && wr.bottom >= mr.bottom - tol
        }
    }

    fn info_for_hwnd(hwnd: HWND) -> Option<WindowInfo> {
        unsafe {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
                return None;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return None;
            }
            let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut wr) != 0 {
                // Skip invisible 0x0 helper / webview host windows
                if (wr.right - wr.left) <= 0 || (wr.bottom - wr.top) <= 0 {
                    if IsIconic(hwnd) == 0 {
                        return None;
                    }
                }
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if got <= 0 {
                return None;
            }
            let title = String::from_utf16_lossy(&buf[..got as usize]).trim().to_string();
            if title.is_empty() || title == "Program Manager" {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let exe_name = exe_for_pid(pid).unwrap_or_else(|| "unknown.exe".into());
            let window_class = class_for_hwnd(hwnd);
            let is_fullscreen = is_hwnd_fullscreen(hwnd);
            Some(WindowInfo {
                title,
                exe_name,
                window_class,
                pid,
                is_fullscreen,
            })
        }
    }

    pub fn get_foreground_exe() -> Option<String> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            exe_for_pid(pid)
        }
    }

    pub fn get_foreground_window_info() -> Option<WindowInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            info_for_hwnd(hwnd)
        }
    }

    pub fn list_visible_windows_raw() -> Vec<WindowInfo> {
        let mut results: Vec<WindowInfo> = Vec::new();
        unsafe extern "system" fn enum_cb(hwnd: HWND, data: LPARAM) -> BOOL {
            let list = &mut *(data as *mut Vec<WindowInfo>);
            if let Some(info) = info_for_hwnd(hwnd) {
                list.push(info);
            }
            1
        }
        unsafe {
            EnumWindows(Some(enum_cb), (&mut results as *mut Vec<WindowInfo>) as LPARAM);
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_win(exe: &str, title: &str, cls: &str, pid: u32, fs: bool) -> WindowInfo {
        WindowInfo {
            title: title.into(),
            exe_name: exe.into(),
            window_class: cls.into(),
            pid,
            is_fullscreen: fs,
        }
    }

    #[test]
    fn watchlist_matching_is_case_insensitive() {
        let list = vec!["chrome.exe".into(), "Discord.exe".into()];
        assert!(matches_process_list("CHROME.EXE", &list));
        assert!(matches_process_list("discord.exe", &list));
        assert!(!matches_process_list("cs2.exe", &list));
    }

    #[test]
    fn deduplicates_identical_exe_and_title_pairs_and_formats_obs_label() {
        let raw = vec![
            mk_win("SpotifyXboxGamebarWebView.exe", "Spotify Widget", "Chrome_WidgetWin_1", 1001, false),
            mk_win("SpotifyXboxGamebarWebView.exe", "Spotify Widget", "Chrome_WidgetWin_1", 1002, false),
            mk_win("spotifyxboxgamebarwebview.exe", "spotify widget", "Chrome_WidgetWin_1", 1003, false),
            mk_win("Spotify.exe", "Daft Punk - Harder Better Faster", "Chrome_WidgetWin_0", 2001, false),
            mk_win("cs2.exe", "Counter-Strike 2", "SDL_app", 3001, true),
            mk_win("explorer.exe", "Program Manager", "Progman", 500, false),
        ];
        let dedup = deduplicate_windows(raw);
        assert_eq!(dedup.len(), 3);
        assert_eq!(dedup[0].display_label(), "[cs2.exe]: Counter-Strike 2");
        assert_eq!(dedup[1].display_label(), "[Spotify.exe]: Daft Punk - Harder Better Faster");
        assert_eq!(dedup[2].display_label(), "[SpotifyXboxGamebarWebView.exe]: Spotify Widget");
    }

    #[test]
    fn window_match_priority_fallback_exact_same_class_and_same_executable() {
        let live = vec![
            mk_win("Spotify.exe", "New Song - Artist B", "Chrome_WidgetWin_0", 4100, false),
            mk_win("cs2.exe", "Counter-Strike 2 - Mirage", "SDL_app", 5200, true),
            mk_win("notepad.exe", "notes.txt", "Notepad", 6100, false),
        ];

        // 1. ExactTitle fails when song title changed
        assert!(resolve_matching_window(
            &live,
            "Old Song - Artist A",
            "Chrome_WidgetWin_0",
            "Spotify.exe",
            WindowMatchPriority::ExactTitle,
        )
        .is_none());

        // 2. ExactTitle succeeds when title matches
        let exact = resolve_matching_window(
            &live,
            "Counter-Strike 2 - Mirage",
            "SDL_app",
            "cs2.exe",
            WindowMatchPriority::ExactTitle,
        )
        .expect("exact match should succeed");
        assert_eq!(exact.pid, 5200);

        // 3. SameClass falls back to matching Win32 window class even if title changed
        let by_class = resolve_matching_window(
            &live,
            "Old Song - Artist A",
            "Chrome_WidgetWin_0",
            "OtherExe.exe",
            WindowMatchPriority::SameClass,
        )
        .expect("same class fallback should match");
        assert_eq!(by_class.pid, 4100);

        // 4. SameExecutable falls back to same .exe even when both title and class changed
        let by_exe = resolve_matching_window(
            &live,
            "Old Song - Artist A",
            "DifferentClass",
            "Spotify.exe",
            WindowMatchPriority::SameExecutable,
        )
        .expect("same exe fallback should reconnect automatically");
        assert_eq!(by_exe.pid, 4100);

        // 5. Fullscreen finder returns CS2
        let fs = find_fullscreen_window(&live).expect("should detect fullscreen game");
        assert_eq!(fs.exe_name, "cs2.exe");
    }
}
