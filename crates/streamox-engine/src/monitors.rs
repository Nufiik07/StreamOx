// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Physical monitor enumeration (`EnumDisplayMonitors` + `MONITORINFOEXW` +
//! `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)`) and strict single-monitor
//! FFmpeg `gdigrab` bounds builder.
//!
//! Properly handles mixed multi-monitor geometries (landscape + portrait),
//! negative virtual-desktop coordinates (`left < 0` or `top < 0`), and Windows
//! DPI scaling (125% / 150% / per-monitor DPI) so selecting a single screen
//! NEVER captures the combined multi-monitor virtual desktop or black void.

/// Physical pixel rectangle and identity of a single connected display monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    /// 0-based index in StreamOx's stable list (Primary monitor is always index `0`).
    pub index: u32,
    /// Physical X origin on the virtual desktop (may be negative, e.g. `-1080`).
    pub left: i32,
    /// Physical Y origin on the virtual desktop (may be negative, e.g. `-300`).
    pub top: i32,
    /// Physical pixel width (e.g. `1920` or `1080`).
    pub width: u32,
    /// Physical pixel height (e.g. `1080` or `1920`).
    pub height: u32,
    /// `true` for the Windows Primary display (`MONITORINFOF_PRIMARY`).
    pub is_primary: bool,
    /// Win32 GDI device name (e.g. `\\.\DISPLAY1`).
    pub device_name: String,
}

impl MonitorInfo {
    /// Clean human-readable label for UI dropdowns:
    /// e.g. `Monitor 1 — 1920×1080 (Primary)` or `Monitor 2 — 1080×1920`.
    pub fn display_label(&self) -> String {
        if self.is_primary {
            format!(
                "Monitor {} — {}×{} (Primary)",
                self.index + 1,
                self.width,
                self.height
            )
        } else {
            format!("Monitor {} — {}×{}", self.index + 1, self.width, self.height)
        }
    }

    /// Even-aligned capture dimensions `(width, height)` required by H.264/HEVC `yuv420p` and `gdigrab`.
    pub fn even_dimensions(&self) -> (u32, u32) {
        ((self.width & !1).max(2), (self.height & !1).max(2))
    }
}

/// Primary-only fallback when OS monitor enumeration returns empty (e.g. headless CI).
/// Strictly uses `SM_CXSCREEN` / `SM_CYSCREEN` (primary display ONLY — NEVER `SM_CXVIRTUALSCREEN`).
pub fn fallback_primary_monitor() -> MonitorInfo {
    #[cfg(target_os = "windows")]
    let (w, h) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w > 0 && h > 0 {
            (w as u32, h as u32)
        } else {
            (1920, 1080)
        }
    };
    #[cfg(not(target_os = "windows"))]
    let (w, h) = (1920u32, 1080u32);

    MonitorInfo {
        index: 0,
        left: 0,
        top: 0,
        width: w,
        height: h,
        is_primary: true,
        device_name: r"\\.\DISPLAY1".to_string(),
    }
}

/// Resolves the exact single monitor to capture from `monitors` for `requested_index`.
///
/// Selection order:
/// 1. Monitor matching `requested_index` (by `m.index == requested_index`, or slice slot).
/// 2. Primary monitor (`is_primary == true`) — NEVER combined virtual desktop.
/// 3. First monitor in `monitors`.
/// 4. Primary-only fallback (`fallback_primary_monitor()`).
pub fn resolve_monitor(monitors: &[MonitorInfo], requested_index: u32) -> MonitorInfo {
    if let Some(m) = monitors
        .iter()
        .find(|m| m.index == requested_index)
        .or_else(|| monitors.get(requested_index as usize))
    {
        return m.clone();
    }
    if let Some(primary) = monitors.iter().find(|m| m.is_primary) {
        return primary.clone();
    }
    if let Some(first) = monitors.first() {
        return first.clone();
    }
    fallback_primary_monitor()
}

/// Resolves the active physical monitor from the live OS display list.
pub fn resolve_active_monitor(requested_index: u32) -> MonitorInfo {
    let monitors = list_monitors();
    resolve_monitor(&monitors, requested_index)
}

/// Builds strict single-monitor FFmpeg `gdigrab` input arguments with exact
/// `-offset_x`, `-offset_y`, and `-video_size` placed BEFORE `-i desktop`.
///
/// Negative coordinates (e.g., `-1080`, `-300` for a left/raised secondary display)
/// are emitted cleanly as individual arguments so FFmpeg never misparses them and
/// never falls back to the combined multi-monitor virtual desktop.
pub fn gdigrab_desktop_args(fps: u32, monitor: &MonitorInfo) -> Vec<String> {
    let (w, h) = monitor.even_dimensions();
    vec![
        "-f".into(),
        "gdigrab".into(),
        "-framerate".into(),
        fps.clamp(1, 240).to_string(),
        "-draw_mouse".into(),
        "1".into(),
        "-offset_x".into(),
        monitor.left.to_string(),
        "-offset_y".into(),
        monitor.top.to_string(),
        "-video_size".into(),
        format!("{w}x{h}"),
        "-i".into(),
        "desktop".into(),
    ]
}

/// Enumerates all connected physical display monitors with exact physical pixel
/// coordinates (`EnumDisplayMonitors` + `MONITORINFOEXW` + `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)`).
///
/// Primary monitor is always sorted to index `0`, followed by secondary monitors
/// ordered left-to-right, top-to-bottom.
#[cfg(target_os = "windows")]
pub fn list_monitors() -> Vec<MonitorInfo> {
    use std::mem::size_of;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW,
        ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW,
    };

    const MONITORINFOF_PRIMARY: u32 = 1;

    let mut raw: Vec<MonitorInfo> = Vec::new();

    unsafe extern "system" fn enum_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data as *mut Vec<MonitorInfo>);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut _) == 0 {
            return 1;
        }

        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let nul_pos = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let device_name = String::from_utf16_lossy(&info.szDevice[..nul_pos]);

        // Query physical pixel mode via EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS):
        // DEVMODEW always reports true physical pixels & virtual origin regardless of DPI scaling (125%/150%).
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        let (left, top, width, height) = if EnumDisplaySettingsW(
            info.szDevice.as_ptr(),
            ENUM_CURRENT_SETTINGS,
            &mut dm,
        ) != 0
            && dm.dmPelsWidth > 0
            && dm.dmPelsHeight > 0
        {
            let pos = dm.Anonymous1.Anonymous2.dmPosition;
            (pos.x, pos.y, dm.dmPelsWidth, dm.dmPelsHeight)
        } else {
            let r = info.monitorInfo.rcMonitor;
            (
                r.left,
                r.top,
                (r.right - r.left).max(1) as u32,
                (r.bottom - r.top).max(1) as u32,
            )
        };

        list.push(MonitorInfo {
            index: 0,
            left,
            top,
            width,
            height,
            is_primary,
            device_name,
        });
        1
    }

    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            Some(enum_cb),
            (&mut raw as *mut Vec<MonitorInfo>) as LPARAM,
        );
    }

    if raw.is_empty() {
        return vec![fallback_primary_monitor()];
    }

    // Stable sort: Primary monitor ALWAYS at index 0, then left-to-right, top-to-bottom.
    raw.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.left.cmp(&b.left))
            .then_with(|| a.top.cmp(&b.top))
            .then_with(|| a.device_name.cmp(&b.device_name))
    });
    for (i, m) in raw.iter_mut().enumerate() {
        m.index = i as u32;
    }
    raw
}

#[cfg(not(target_os = "windows"))]
pub fn list_monitors() -> Vec<MonitorInfo> {
    vec![fallback_primary_monitor()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mixed_dual_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                index: 0,
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
                device_name: r"\\.\DISPLAY1".into(),
            },
            MonitorInfo {
                index: 1,
                left: -1080,
                top: -300,
                width: 1080,
                height: 1920,
                is_primary: false,
                device_name: r"\\.\DISPLAY2".into(),
            },
        ]
    }

    #[test]
    fn mixed_dual_monitor_labels_and_selection() {
        let mons = sample_mixed_dual_monitors();
        assert_eq!(mons[0].display_label(), "Monitor 1 — 1920×1080 (Primary)");
        assert_eq!(mons[1].display_label(), "Monitor 2 — 1080×1920");

        let m1 = resolve_monitor(&mons, 0);
        assert_eq!((m1.left, m1.top, m1.width, m1.height), (0, 0, 1920, 1080));

        let m2 = resolve_monitor(&mons, 1);
        assert_eq!((m2.left, m2.top, m2.width, m2.height), (-1080, -300, 1080, 1920));

        // Out-of-range monitor index falls back strictly to Primary, never virtual desktop
        let fb = resolve_monitor(&mons, 99);
        assert!(fb.is_primary);
        assert_eq!((fb.left, fb.top, fb.width, fb.height), (0, 0, 1920, 1080));
    }

    #[test]
    fn gdigrab_args_emit_exact_bounds_and_negative_offsets() {
        let mons = sample_mixed_dual_monitors();
        let a1 = gdigrab_desktop_args(60, &mons[0]);
        assert_eq!(
            a1,
            vec![
                "-f", "gdigrab", "-framerate", "60", "-draw_mouse", "1", "-offset_x", "0",
                "-offset_y", "0", "-video_size", "1920x1080", "-i", "desktop"
            ]
        );

        let a2 = gdigrab_desktop_args(60, &mons[1]);
        assert_eq!(
            a2,
            vec![
                "-f", "gdigrab", "-framerate", "60", "-draw_mouse", "1", "-offset_x", "-1080",
                "-offset_y", "-300", "-video_size", "1080x1920", "-i", "desktop"
            ]
        );
    }
}
