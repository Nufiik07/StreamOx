//! Windows-specific Win32 helpers for the 1-Monitor Ghost HUD:
//! - `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (`0x00000011`) so capture/OBS/streams never see it.
//! - `WS_EX_LAYERED | WS_EX_TRANSPARENT` for click-through lock mode into fullscreen/borderless games.
//! - Primary monitor dimensions query for quick corner snapping.

#[cfg(target_os = "windows")]
pub fn primary_screen_size() -> (f32, f32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280) as f32;
        let h = GetSystemMetrics(SM_CYSCREEN).max(720) as f32;
        (w, h)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn primary_screen_size() -> (f32, f32) {
    (1920.0, 1080.0)
}

#[cfg(target_os = "windows")]
pub fn apply_ghost_hud_flags(window_title: &str, click_through: bool) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowLongPtrW, SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos,
        GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let hwnd = FindWindowW(null(), wide.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let mut new_ex = ex | (WS_EX_LAYERED as isize) | (WS_EX_TOOLWINDOW as isize);
        if click_through {
            new_ex |= WS_EX_TRANSPARENT as isize;
        } else {
            new_ex &= !(WS_EX_TRANSPARENT as isize);
        }
        if new_ex != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        true
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_ghost_hud_flags(_window_title: &str, _click_through: bool) -> bool {
    true
}
