//! Low-overhead background screen/window capture for live 16:9 stage preview.
//!
//! Captures at ~22 FPS downscaled directly in GDI to 960x540 and publishes into a
//! single-slot `Arc<Mutex<Option<PreviewFrame>>>` so frames never queue up in RAM.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PREVIEW_WIDTH: u32 = 960;
pub const PREVIEW_HEIGHT: u32 = 540;
const FRAME_INTERVAL: Duration = Duration::from_millis(45); // ~22 FPS
const IDLE_SLEEP: Duration = Duration::from_millis(120);

/// Single downscaled RGBA preview frame ready for upload to an `egui::TextureHandle`.
#[derive(Debug, Clone)]
pub struct PreviewFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

/// Which monitor or window the live preview should capture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PreviewTarget {
    pub monitor_index: u32,
    pub window_title: String,
}

/// Background preview grabber handle. Stops and joins cleanly on drop.
pub struct PreviewCapture {
    latest: Arc<Mutex<Option<PreviewFrame>>>,
    enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    target: Arc<Mutex<PreviewTarget>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl PreviewCapture {
    pub fn spawn(initial_enabled: bool, initial_target: PreviewTarget) -> Self {
        let latest: Arc<Mutex<Option<PreviewFrame>>> = Arc::new(Mutex::new(None));
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let stop = Arc::new(AtomicBool::new(false));
        let target = Arc::new(Mutex::new(initial_target));

        let l = latest.clone();
        let e = enabled.clone();
        let s = stop.clone();
        let t = target.clone();

        let join = std::thread::Builder::new()
            .name("streamox-preview".into())
            .spawn(move || capture_loop(l, e, s, t))
            .ok();

        Self { latest, enabled, stop, target, join }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if !on {
            *self.latest.lock().unwrap() = None;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_target(&self, new_target: PreviewTarget) {
        let mut guard = self.target.lock().unwrap();
        if *guard != new_target {
            *guard = new_target;
        }
    }

    /// Takes the newest captured frame if one arrived since the previous call.
    pub fn take_latest(&self) -> Option<PreviewFrame> {
        self.latest.lock().unwrap().take()
    }
}

impl Drop for PreviewCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

/// Converts a BGRA buffer from GDI `GetDIBits` into opaque RGBA in-place.
pub fn bgra_to_rgba_in_place(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
}

/// Computes `(dst_x, dst_y, dst_w, dst_h)` to aspect-fit `(src_w, src_h)` inside `(out_w, out_h)`.
pub fn compute_aspect_fit_rect(src_w: i32, src_h: i32, out_w: i32, out_h: i32) -> (i32, i32, i32, i32) {
    if src_w <= 0 || src_h <= 0 || out_w <= 0 || out_h <= 0 {
        return (0, 0, out_w.max(1), out_h.max(1));
    }
    let scale = (out_w as f32 / src_w as f32).min(out_h as f32 / src_h as f32);
    let w = ((src_w as f32 * scale).round() as i32).clamp(1, out_w);
    let h = ((src_h as f32 * scale).round() as i32).clamp(1, out_h);
    let x = (out_w - w) / 2;
    let y = (out_h - h) / 2;
    (x, y, w, h)
}

#[cfg(target_os = "windows")]
fn capture_loop(
    latest: Arc<Mutex<Option<PreviewFrame>>>,
    enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    target: Arc<Mutex<PreviewTarget>>,
) {
    let mut grabber = win_gdi::GdiGrabber::new(PREVIEW_WIDTH as i32, PREVIEW_HEIGHT as i32);
    let mut seq: u64 = 0;

    while !stop.load(Ordering::Relaxed) {
        if !enabled.load(Ordering::Relaxed) {
            std::thread::sleep(IDLE_SLEEP);
            continue;
        }

        let started = Instant::now();
        let tgt = target.lock().unwrap().clone();
        if let Some(rgba) = grabber.grab(&tgt) {
            seq = seq.wrapping_add(1);
            *latest.lock().unwrap() = Some(PreviewFrame {
                width: PREVIEW_WIDTH,
                height: PREVIEW_HEIGHT,
                rgba,
                seq,
            });
        }

        let elapsed = started.elapsed();
        if elapsed < FRAME_INTERVAL {
            std::thread::sleep(FRAME_INTERVAL - elapsed);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn capture_loop(
    _latest: Arc<Mutex<Option<PreviewFrame>>>,
    _enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    _target: Arc<Mutex<PreviewTarget>>,
) {
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(IDLE_SLEEP);
    }
}

#[cfg(target_os = "windows")]
mod win_gdi {
    use super::{bgra_to_rgba_in_place, compute_aspect_fit_rect, PreviewTarget};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors,
        GetDC, GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, COLORONCOLOR, DIB_RGB_COLORS, HBITMAP, HDC,
        HMONITOR, MONITORINFO, SRCCOPY,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        IsIconic, IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
    };

    const PW_RENDERFULLCONTENT: u32 = 2;

    pub struct GdiGrabber {
        out_w: i32,
        out_h: i32,
        mem_dc: HDC,
        bmp: HBITMAP,
        old_obj: *mut c_void,
        bmi: BITMAPINFO,
    }

    impl GdiGrabber {
        pub fn new(out_w: i32, out_h: i32) -> Self {
            unsafe {
                let screen_dc = GetDC(null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);
                let bmp = CreateCompatibleBitmap(screen_dc, out_w, out_h);
                let old_obj = SelectObject(mem_dc, bmp as *mut c_void);
                SetStretchBltMode(mem_dc, COLORONCOLOR as i32);
                ReleaseDC(null_mut(), screen_dc);

                let mut bmi: BITMAPINFO = std::mem::zeroed();
                bmi.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: out_w,
                    biHeight: -out_h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                };

                Self { out_w, out_h, mem_dc, bmp, old_obj, bmi }
            }
        }

        pub fn grab(&mut self, target: &PreviewTarget) -> Option<Vec<u8>> {
            if self.mem_dc.is_null() || self.bmp.is_null() {
                return None;
            }
            let captured = if !target.window_title.trim().is_empty() {
                self.grab_window(target.window_title.trim())
            } else {
                false
            };

            if !captured {
                self.grab_monitor(target.monitor_index);
            }

            let mut buf = vec![0u8; (self.out_w * self.out_h * 4) as usize];
            let lines = unsafe {
                GetDIBits(
                    self.mem_dc,
                    self.bmp,
                    0,
                    self.out_h as u32,
                    buf.as_mut_ptr() as *mut c_void,
                    &mut self.bmi,
                    DIB_RGB_COLORS,
                )
            };
            if lines == 0 {
                return None;
            }
            bgra_to_rgba_in_place(&mut buf);
            Some(buf)
        }

        fn grab_monitor(&mut self, monitor_index: u32) {
            let rect = monitor_rect(monitor_index);
            let src_w = (rect.right - rect.left).max(1);
            let src_h = (rect.bottom - rect.top).max(1);
            let (dx, dy, dw, dh) = compute_aspect_fit_rect(src_w, src_h, self.out_w, self.out_h);
            unsafe {
                let screen_dc = GetDC(null_mut());
                if !screen_dc.is_null() {
                    // Clear letterbox borders if non-16:9 monitor
                    if dx > 0 || dy > 0 {
                        windows_sys::Win32::Graphics::Gdi::PatBlt(
                            self.mem_dc,
                            0,
                            0,
                            self.out_w,
                            self.out_h,
                            windows_sys::Win32::Graphics::Gdi::BLACKNESS,
                        );
                    }
                    StretchBlt(
                        self.mem_dc,
                        dx,
                        dy,
                        dw,
                        dh,
                        screen_dc,
                        rect.left,
                        rect.top,
                        src_w,
                        src_h,
                        SRCCOPY,
                    );
                    ReleaseDC(null_mut(), screen_dc);
                }
            }
        }

        fn grab_window(&mut self, query: &str) -> bool {
            let Some(hwnd) = find_window_by_title(query) else {
                return false;
            };
            unsafe {
                if IsIconic(hwnd) != 0 {
                    return false;
                }
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut r) == 0 {
                    return false;
                }
                let src_w = (r.right - r.left).max(1);
                let src_h = (r.bottom - r.top).max(1);
                let screen_dc = GetDC(null_mut());
                if screen_dc.is_null() {
                    return false;
                }
                let win_dc = CreateCompatibleDC(screen_dc);
                let win_bmp = CreateCompatibleBitmap(screen_dc, src_w, src_h);
                if win_dc.is_null() || win_bmp.is_null() {
                    if !win_bmp.is_null() {
                        DeleteObject(win_bmp as *mut c_void);
                    }
                    if !win_dc.is_null() {
                        DeleteDC(win_dc);
                    }
                    ReleaseDC(null_mut(), screen_dc);
                    return false;
                }
                let old = SelectObject(win_dc, win_bmp as *mut c_void);
                let ok = PrintWindow(hwnd, win_dc, PW_RENDERFULLCONTENT) != 0;
                if ok {
                    windows_sys::Win32::Graphics::Gdi::PatBlt(
                        self.mem_dc,
                        0,
                        0,
                        self.out_w,
                        self.out_h,
                        windows_sys::Win32::Graphics::Gdi::BLACKNESS,
                    );
                    let (dx, dy, dw, dh) = compute_aspect_fit_rect(src_w, src_h, self.out_w, self.out_h);
                    StretchBlt(self.mem_dc, dx, dy, dw, dh, win_dc, 0, 0, src_w, src_h, SRCCOPY);
                }
                SelectObject(win_dc, old);
                DeleteObject(win_bmp as *mut c_void);
                DeleteDC(win_dc);
                ReleaseDC(null_mut(), screen_dc);
                ok
            }
        }
    }

    impl Drop for GdiGrabber {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() {
                    if !self.old_obj.is_null() {
                        SelectObject(self.mem_dc, self.old_obj);
                    }
                    DeleteDC(self.mem_dc);
                }
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp as *mut c_void);
                }
            }
        }
    }

    fn monitor_rect(index: u32) -> RECT {
        let mut rects: Vec<RECT> = Vec::new();
        unsafe extern "system" fn enum_cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _lprc: *mut RECT,
            data: LPARAM,
        ) -> BOOL {
            let list = &mut *(data as *mut Vec<RECT>);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut info) != 0 {
                list.push(info.rcMonitor);
            }
            1
        }
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                std::ptr::null(),
                Some(enum_cb),
                (&mut rects as *mut Vec<RECT>) as LPARAM,
            );
        }
        if let Some(&r) = rects.get(index as usize).or_else(|| rects.first()) {
            return r;
        }
        unsafe {
            RECT {
                left: 0,
                top: 0,
                right: GetSystemMetrics(SM_CXSCREEN).max(1),
                bottom: GetSystemMetrics(SM_CYSCREEN).max(1),
            }
        }
    }

    struct FindCtx {
        needle: String,
        found: HWND,
    }

    fn find_window_by_title(query: &str) -> Option<HWND> {
        let mut ctx = FindCtx { needle: query.to_lowercase(), found: null_mut() };
        unsafe extern "system" fn enum_win(hwnd: HWND, data: LPARAM) -> BOOL {
            let ctx = &mut *(data as *mut FindCtx);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if got > 0 {
                let title = String::from_utf16_lossy(&buf[..got as usize]).to_lowercase();
                if title.contains(&ctx.needle) {
                    ctx.found = hwnd;
                    return 0;
                }
            }
            1
        }
        unsafe {
            EnumWindows(Some(enum_win), (&mut ctx as *mut FindCtx) as LPARAM);
        }
        if ctx.found.is_null() { None } else { Some(ctx.found) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_conversion_sets_opaque_rgba() {
        let mut px = [10u8, 20, 30, 0, 255, 0, 128, 42];
        bgra_to_rgba_in_place(&mut px);
        assert_eq!(px, [30, 20, 10, 255, 128, 0, 255, 255]);
    }

    #[test]
    fn aspect_fit_16_9_and_ultrawide() {
        assert_eq!(compute_aspect_fit_rect(1920, 1080, 960, 540), (0, 0, 960, 540));
        // 4:3 inside 960x540 -> height 540, width 720, x offset 120
        assert_eq!(compute_aspect_fit_rect(800, 600, 960, 540), (120, 0, 720, 540));
    }
}
