//! Windows window/game enumerator and active foreground process watcher.
//! Isolated cleanly behind `#[cfg(target_os = "windows")]` for cross-platform readiness.

/// A visible running Windows application or game window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub title: String,
    pub exe_name: String,
    pub pid: u32,
}

/// Enumerates visible top-level windows with their title and `.exe` process name.
pub fn list_visible_windows() -> Vec<WindowInfo> {
    #[cfg(target_os = "windows")]
    {
        win_impl::list_visible_windows()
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
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible,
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

    pub fn list_visible_windows() -> Vec<WindowInfo> {
        let mut results: Vec<WindowInfo> = Vec::new();
        unsafe extern "system" fn enum_cb(hwnd: HWND, data: LPARAM) -> BOOL {
            let list = &mut *(data as *mut Vec<WindowInfo>);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if got <= 0 {
                return 1;
            }
            let title = String::from_utf16_lossy(&buf[..got as usize]).trim().to_string();
            if title.is_empty() || title == "Program Manager" {
                return 1;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let exe_name = exe_for_pid(pid).unwrap_or_else(|| "unknown.exe".into());
            list.push(WindowInfo { title, exe_name, pid });
            1
        }
        unsafe {
            EnumWindows(Some(enum_cb), (&mut results as *mut Vec<WindowInfo>) as LPARAM);
        }
        results.sort_by(|a, b| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()));
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchlist_matching_is_case_insensitive() {
        let list = vec!["chrome.exe".into(), "Discord.exe".into()];
        assert!(matches_process_list("CHROME.EXE", &list));
        assert!(matches_process_list("discord.exe", &list));
        assert!(!matches_process_list("cs2.exe", &list));
    }
}
