//! Low-overhead background screen/window capture for live 16:9 stage preview.
//!
//! Captures at ~22 FPS downscaled directly in GDI to 960x540 and publishes into a
//! single-slot `Arc<Mutex<Option<PreviewFrame>>>` so frames never queue up in RAM.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PREVIEW_WIDTH: u32 = 960;
pub const PREVIEW_HEIGHT: u32 = 540;
/// Hard ceiling for any texture uploaded to `egui` (never upload raw 4K/8K frames to UI).
pub const MAX_PREVIEW_TEX_W: u32 = 1280;
pub const MAX_PREVIEW_TEX_H: u32 = 720;
pub const FRAME_QUEUE_CAP: usize = 3;
const DEFAULT_PREVIEW_FPS: u32 = 30;
const IDLE_SLEEP: Duration = Duration::from_millis(120);

/// Single downscaled RGBA preview frame ready for upload to an `egui::TextureHandle`.
#[derive(Debug, Clone)]
pub struct PreviewFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

/// Strictly bounded, anti-OOM frame queue paired with a fixed-size reusable buffer pool.
///
/// On backpressure (consumer slower than producer), the oldest queued frame is immediately
/// evicted and its backing `Vec<u8>` is recycled into the pool so RAM stays flat even
/// under 4K/8K bursts or disk/UI stalls.
pub struct BoundedFrameQueue {
    cap: usize,
    queue: Mutex<VecDeque<PreviewFrame>>,
    pool: Mutex<Vec<Vec<u8>>>,
    dropped: AtomicU64,
}

impl BoundedFrameQueue {
    pub fn new(cap: usize) -> Self {
        let cap = cap.clamp(1, 8);
        Self {
            cap,
            queue: Mutex::new(VecDeque::with_capacity(cap)),
            pool: Mutex::new(Vec::with_capacity(cap)),
            dropped: AtomicU64::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn pool_len(&self) -> usize {
        self.pool.lock().unwrap().len()
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Acquires a recycled RGBA buffer from the pool (or allocates a fresh one if pool is empty).
    pub fn acquire_buffer(&self, min_bytes: usize) -> Vec<u8> {
        if let Some(mut buf) = self.pool.lock().unwrap().pop() {
            if buf.len() != min_bytes {
                buf.resize(min_bytes, 0);
            }
            return buf;
        }
        vec![0u8; min_bytes]
    }

    /// Returns a consumed RGBA buffer back into the bounded recycle pool.
    pub fn recycle_buffer(&self, mut buf: Vec<u8>) {
        if buf.capacity() == 0 {
            return;
        }
        let mut pool = self.pool.lock().unwrap();
        if pool.len() < self.cap {
            buf.clear();
            pool.push(buf);
        }
    }

    /// Pushes a frame; if the queue is at capacity, drops the oldest frame and recycles its buffer.
    pub fn push_drop_oldest(&self, frame: PreviewFrame) {
        let evicted = {
            let mut q = self.queue.lock().unwrap();
            let ev = if q.len() >= self.cap {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                q.pop_front()
            } else {
                None
            };
            q.push_back(frame);
            ev
        };
        if let Some(old) = evicted {
            self.recycle_buffer(old.rgba);
        }
    }

    /// Drains to the newest frame, recycling any intermediate stale frames automatically.
    pub fn pop_latest(&self) -> Option<PreviewFrame> {
        let mut q = self.queue.lock().unwrap();
        if q.is_empty() {
            return None;
        }
        while q.len() > 1 {
            if let Some(stale) = q.pop_front() {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                drop(q);
                self.recycle_buffer(stale.rgba);
                q = self.queue.lock().unwrap();
            }
        }
        q.pop_front()
    }

    /// Frees all queued frames and pooled allocations immediately (used on idle / stop / minimize).
    pub fn clear_and_shrink(&self) {
        {
            let mut q = self.queue.lock().unwrap();
            q.clear();
            q.shrink_to_fit();
        }
        {
            let mut pool = self.pool.lock().unwrap();
            pool.clear();
            pool.shrink_to_fit();
        }
    }
}

/// Fast aspect-preserving box/nearest downscaler ensuring no frame larger than
/// `max_w × max_h` (e.g. 4K/8K) is ever uploaded raw to an `egui::TextureHandle`.
pub fn downscale_rgba_if_needed(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    max_w: u32,
    max_h: u32,
    dst_scratch: &mut Vec<u8>,
) -> (u32, u32, bool) {
    if src_w == 0 || src_h == 0 || src_w <= max_w && src_h <= max_h {
        return (src_w, src_h, false);
    }
    let scale = (max_w as f32 / src_w as f32).min(max_h as f32 / src_h as f32);
    let dst_w = ((src_w as f32 * scale).round() as u32).clamp(2, max_w) & !1;
    let dst_h = ((src_h as f32 * scale).round() as u32).clamp(2, max_h) & !1;
    let needed = (dst_w as usize) * (dst_h as usize) * 4;
    if dst_scratch.len() != needed {
        dst_scratch.resize(needed, 0);
    }
    let sw = src_w as usize;
    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let x_ratio = (src_w as f32) / (dst_w as f32);
    let y_ratio = (src_h as f32) / (dst_h as f32);
    for y in 0..dh {
        let sy = ((y as f32 * y_ratio) as usize).min(src_h as usize - 1);
        let src_row = sy * sw;
        let dst_row = y * dw;
        for x in 0..dw {
            let sx = ((x as f32 * x_ratio) as usize).min(sw - 1);
            let si = (src_row + sx) * 4;
            let di = (dst_row + x) * 4;
            if si + 4 <= src_rgba.len() {
                dst_scratch[di..di + 4].copy_from_slice(&src_rgba[si..si + 4]);
            }
        }
    }
    (dst_w, dst_h, true)
}

/// Which monitor or window the live preview should capture, plus OBS-parity Game Capture options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewTarget {
    pub monitor_index: u32,
    pub window_title: String,
    pub capture_cursor: bool,
    pub limit_framerate: bool,
    pub allow_transparency: bool,
    pub anti_cheat_hook: bool,
}

impl Default for PreviewTarget {
    fn default() -> Self {
        Self {
            monitor_index: 0,
            window_title: String::new(),
            capture_cursor: true,
            limit_framerate: false,
            allow_transparency: false,
            anti_cheat_hook: true,
        }
    }
}

/// Background preview grabber handle backed by a strictly bounded [`BoundedFrameQueue`]
/// (max 3 reusable RGBA buffers) and configurable UI FPS cap (`15 / 30 / 60`).
/// Stops and joins cleanly on drop.
pub struct PreviewCapture {
    queue: Arc<BoundedFrameQueue>,
    enabled: Arc<AtomicBool>,
    target_fps: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    target: Arc<Mutex<PreviewTarget>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl PreviewCapture {
    pub fn spawn(initial_enabled: bool, initial_target: PreviewTarget) -> Self {
        let queue = Arc::new(BoundedFrameQueue::new(FRAME_QUEUE_CAP));
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let target_fps = Arc::new(AtomicU32::new(DEFAULT_PREVIEW_FPS));
        let stop = Arc::new(AtomicBool::new(false));
        let target = Arc::new(Mutex::new(initial_target));

        let q = queue.clone();
        let e = enabled.clone();
        let fps = target_fps.clone();
        let s = stop.clone();
        let t = target.clone();

        let join = std::thread::Builder::new()
            .name("streamox-preview".into())
            .spawn(move || capture_loop(q, e, fps, s, t))
            .ok();

        Self { queue, enabled, target_fps, stop, target, join }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if !on {
            self.queue.clear_and_shrink();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Sets the decoupled UI preview capture FPS (`15`, `30`, or `60`).
    pub fn set_fps(&self, fps: u32) {
        self.target_fps.store(fps.clamp(15, 60), Ordering::Relaxed);
    }

    pub fn fps(&self) -> u32 {
        self.target_fps.load(Ordering::Relaxed)
    }

    pub fn set_target(&self, new_target: PreviewTarget) {
        let mut guard = self.target.lock().unwrap();
        if *guard != new_target {
            *guard = new_target;
        }
    }

    /// Takes the newest captured frame (dropping and recycling any older queued frames).
    pub fn take_latest(&self) -> Option<PreviewFrame> {
        self.queue.pop_latest()
    }

    /// Returns a consumed RGBA frame buffer back into the bounded recycle pool for zero-alloc reuse.
    pub fn recycle_buffer(&self, buf: Vec<u8>) {
        if self.enabled.load(Ordering::Relaxed) {
            self.queue.recycle_buffer(buf);
        }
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
    queue: Arc<BoundedFrameQueue>,
    enabled: Arc<AtomicBool>,
    target_fps: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    target: Arc<Mutex<PreviewTarget>>,
) {
    // Lazy GDI allocation: keep ZERO offscreen bitmaps or RGBA buffers allocated when idle / No active scene
    let mut grabber: Option<win_gdi::GdiGrabber> = None;
    let mut seq: u64 = 0;
    let frame_bytes = (PREVIEW_WIDTH as usize) * (PREVIEW_HEIGHT as usize) * 4;

    while !stop.load(Ordering::Relaxed) {
        if !enabled.load(Ordering::Relaxed) {
            if grabber.is_some() {
                grabber = None;
                queue.clear_and_shrink();
            }
            std::thread::sleep(IDLE_SLEEP);
            continue;
        }

        let started = Instant::now();
        let g = grabber.get_or_insert_with(|| {
            win_gdi::GdiGrabber::new(PREVIEW_WIDTH as i32, PREVIEW_HEIGHT as i32)
        });
        let tgt = target.lock().unwrap().clone();
        // Zero-allocation buffer reuse from bounded recycle pool
        let mut buf = queue.acquire_buffer(frame_bytes);
        if g.grab_into(&tgt, &mut buf) {
            seq = seq.wrapping_add(1);
            queue.push_drop_oldest(PreviewFrame {
                width: PREVIEW_WIDTH,
                height: PREVIEW_HEIGHT,
                rgba: buf,
                seq,
            });
        } else {
            queue.recycle_buffer(buf);
        }

        let base_fps = target_fps.load(Ordering::Relaxed).clamp(15, 60);
        let fps = if tgt.limit_framerate { base_fps.min(30) } else { base_fps };
        let interval = Duration::from_millis((1000 / fps) as u64);
        let elapsed = started.elapsed();
        if elapsed < interval {
            std::thread::sleep(interval - elapsed);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn capture_loop(
    _queue: Arc<BoundedFrameQueue>,
    _enabled: Arc<AtomicBool>,
    _target_fps: Arc<AtomicU32>,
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

        /// Grabs a frame directly into a pre-allocated `buf` (ZERO per-frame heap allocations).
        pub fn grab_into(&mut self, target: &PreviewTarget, buf: &mut Vec<u8>) -> bool {
            if self.mem_dc.is_null() || self.bmp.is_null() {
                return false;
            }
            let captured = if !target.window_title.trim().is_empty() {
                self.grab_window(target.window_title.trim())
            } else {
                false
            };

            if !captured {
                self.grab_monitor(target.monitor_index);
            }

            let needed = (self.out_w * self.out_h * 4) as usize;
            if buf.len() != needed {
                buf.resize(needed, 0);
            }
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
                return false;
            }
            bgra_to_rgba_in_place(buf);
            true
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

    #[test]
    fn bounded_frame_queue_backpressure_never_exceeds_fixed_cap() {
        let q = BoundedFrameQueue::new(3);
        let frame_bytes = 64 * 36 * 4;
        for seq in 1..=250u64 {
            let mut buf = q.acquire_buffer(frame_bytes);
            buf[0] = (seq & 0xFF) as u8;
            q.push_drop_oldest(PreviewFrame {
                width: 64,
                height: 36,
                rgba: buf,
                seq,
            });
            assert!(
                q.len() <= q.capacity(),
                "queue len {} exceeded fixed cap {}",
                q.len(),
                q.capacity()
            );
            assert!(
                q.pool_len() <= q.capacity(),
                "recycle pool {} exceeded fixed cap {}",
                q.pool_len(),
                q.capacity()
            );
        }
        assert_eq!(q.len(), 3);
        assert_eq!(q.dropped_count(), 247);
        let latest = q.pop_latest().expect("latest frame present");
        assert_eq!(latest.seq, 250);
        q.recycle_buffer(latest.rgba);
        assert!(q.pool_len() <= q.capacity());

        // Post-stop cleanup frees all allocations immediately
        q.clear_and_shrink();
        assert_eq!(q.len(), 0);
        assert_eq!(q.pool_len(), 0);
    }

    #[test]
    fn downscale_caps_4k_frames_to_preview_limit() {
        let src = vec![200u8; 3840 * 2160 * 4];
        let mut scratch = Vec::new();
        let (w, h, scaled) = downscale_rgba_if_needed(3840, 2160, &src, MAX_PREVIEW_TEX_W, MAX_PREVIEW_TEX_H, &mut scratch);
        assert!(scaled);
        assert_eq!((w, h), (1280, 720));
        assert_eq!(scratch.len(), 1280 * 720 * 4);
    }
}
