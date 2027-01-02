// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Lightweight LAN/USB Phone Camera MJPEG & JPEG Receiver (`StreamOx Mobile -> Desktop Source`).
//!
//! Lazily binds TCP/HTTP port `9847` ONLY when a `PhoneCameraWidget` source is active;
//! shuts down cleanly and frees buffers immediately when deactivated (0% idle CPU/RAM).
//! Supports:
//! - Single-frame HTTP `POST /frame` (raw JPEG body)
//! - Continuous MJPEG stream (`multipart/x-mixed-replace` or raw SOI..EOI TCP stream)
//! - Rotation (`0° / 90° / 180° / 270°`) and horizontal mirror

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

pub const DEFAULT_PHONE_CAM_PORT: u16 = 9847;
const MAX_RX_BUFFER: usize = 2 * 1024 * 1024; // 2 MB anti-OOM ceiling

/// Decoded RGBA phone camera frame ready for upload to an `egui::TextureHandle`.
#[derive(Debug, Clone)]
pub struct PhoneCameraFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub seq: u64,
}

/// Detects the PC's primary local LAN IPv4 address without sending any network packets.
pub fn detect_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

/// Formats the canonical QR code payload scanned by StreamOx Mobile's Camera tab.
pub fn format_phone_cam_qr_payload(ip: &str, port: u16) -> String {
    let clean_ip = ip.trim();
    let host = if clean_ip.is_empty() {
        "127.0.0.1"
    } else {
        clean_ip
    };
    format!("streamox-cam://{host}:{port}")
}

/// Extracts the next complete JPEG frame (`0xFF 0xD8` .. `0xFF 0xD9`) from an incoming
/// raw TCP or `multipart/x-mixed-replace` MJPEG byte buffer, draining consumed bytes cleanly.
pub fn extract_next_jpeg_frame(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    let soi = buf.windows(2).position(|w| w == [0xFF, 0xD8])?;
    if soi > 0 {
        buf.drain(..soi);
    }
    let eoi_rel = buf[2..].windows(2).position(|w| w == [0xFF, 0xD9])?;
    let end = 2 + eoi_rel + 2;
    let frame = buf[..end].to_vec();
    buf.drain(..end);
    Some(frame)
}

/// Zero-allocation transform of an RGBA buffer by rotation (`0 | 90 | 180 | 270` degrees clockwise)
/// and optional horizontal mirror, writing directly into caller-owned reusable `out_scratch`.
pub fn transform_phone_rgba_into(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    rotation_deg: u16,
    flip_h: bool,
    out_scratch: &mut Vec<u8>,
) -> (u32, u32) {
    let rot = (rotation_deg / 90) % 4;
    let sw = src_w as usize;
    let sh = src_h as usize;
    if sw == 0 || sh == 0 || src_rgba.len() < sw * sh * 4 || (rot == 0 && !flip_h) {
        out_scratch.clear();
        out_scratch.extend_from_slice(src_rgba);
        return (src_w, src_h);
    }
    let (dw, dh) = if rot == 1 || rot == 3 {
        (sh, sw)
    } else {
        (sw, sh)
    };
    let needed = dw * dh * 4;
    if out_scratch.len() != needed {
        out_scratch.resize(needed, 0);
    }
    for sy in 0..sh {
        for sx in 0..sw {
            let (rx, ry) = match rot {
                0 => (sx, sy),
                1 => (sh - 1 - sy, sx),
                2 => (sw - 1 - sx, sh - 1 - sy),
                _ => (sy, sw - 1 - sx),
            };
            let dx = if flip_h { dw - 1 - rx } else { rx };
            let dy = ry;
            let si = (sy * sw + sx) * 4;
            let di = (dy * dw + dx) * 4;
            out_scratch[di..di + 4].copy_from_slice(&src_rgba[si..si + 4]);
        }
    }
    (dw as u32, dh as u32)
}

/// Transforms an RGBA buffer by rotation (`0 | 90 | 180 | 270` degrees clockwise) and optional horizontal mirror.
pub fn transform_phone_rgba(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    rotation_deg: u16,
    flip_h: bool,
) -> (u32, u32, Vec<u8>) {
    let mut out = Vec::new();
    let (w, h) = transform_phone_rgba_into(src_w, src_h, src_rgba, rotation_deg, flip_h, &mut out);
    (w, h, out)
}

fn decode_jpeg_to_rgba(jpeg: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).ok()?;
    // Cap decoded preview to 1280x720 max to keep GPU upload & RAM ultra-low
    let resized = if img.width() > 1280 || img.height() > 720 {
        img.resize(1280, 720, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

/// Lazy LAN/USB MJPEG Phone Camera receiver server handle.
#[derive(Clone)]
pub struct PhoneCameraReceiver {
    running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    port: Arc<AtomicU16>,
    stop_notify: Arc<Notify>,
    latest: Arc<Mutex<Option<PhoneCameraFrame>>>,
    seq: Arc<AtomicU64>,
}

impl Default for PhoneCameraReceiver {
    fn default() -> Self {
        Self::new()
    }
}

impl PhoneCameraReceiver {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            connected: Arc::new(AtomicBool::new(false)),
            port: Arc::new(AtomicU16::new(DEFAULT_PHONE_CAM_PORT)),
            stop_notify: Arc::new(Notify::new()),
            latest: Arc::new(Mutex::new(None)),
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn active_port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    pub fn take_latest_frame(&self) -> Option<PhoneCameraFrame> {
        self.latest.lock().unwrap().take()
    }

    /// Lazily starts listening on `0.0.0.0:<port>` if not already running on that port.
    pub fn ensure_started(&self, listen_port: u16) {
        let p = if listen_port == 0 {
            DEFAULT_PHONE_CAM_PORT
        } else {
            listen_port
        };
        if self.running.load(Ordering::SeqCst) && self.port.load(Ordering::Relaxed) == p {
            return;
        }
        self.stop();
        self.port.store(p, Ordering::Relaxed);
        self.running.store(true, Ordering::SeqCst);

        let running = self.running.clone();
        let connected = self.connected.clone();
        let stop_notify = self.stop_notify.clone();
        let latest = self.latest.clone();
        let seq = self.seq.clone();

        tokio::spawn(async move {
            let Ok(listener) = TcpListener::bind(("0.0.0.0", p)).await else {
                running.store(false, Ordering::SeqCst);
                return;
            };
            while running.load(Ordering::SeqCst) {
                tokio::select! {
                    _ = stop_notify.notified() => break,
                    res = listener.accept() => {
                        let Ok((stream, _addr)) = res else { continue };
                        let r = running.clone();
                        let c = connected.clone();
                        let l = latest.clone();
                        let s = seq.clone();
                        tokio::spawn(async move {
                            handle_phone_connection(stream, r, c, l, s).await;
                        });
                    }
                }
            }
            running.store(false, Ordering::SeqCst);
            connected.store(false, Ordering::Relaxed);
        });
    }

    /// Immediately stops the listener and releases any buffered frame memory.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.connected.store(false, Ordering::Relaxed);
        self.stop_notify.notify_waiters();
        *self.latest.lock().unwrap() = None;
    }
}

impl Drop for PhoneCameraReceiver {
    fn drop(&mut self) {
        if Arc::strong_count(&self.running) == 1 {
            self.stop();
        }
    }
}

async fn handle_phone_connection(
    mut stream: TcpStream,
    running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<PhoneCameraFrame>>>,
    seq: Arc<AtomicU64>,
) {
    connected.store(true, Ordering::Relaxed);
    let mut rx_buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    let mut tmp = [0u8; 16 * 1024];

    while running.load(Ordering::SeqCst) {
        let Ok(n) = stream.read(&mut tmp).await else {
            break;
        };
        if n == 0 {
            break;
        }
        rx_buf.extend_from_slice(&tmp[..n]);
        if rx_buf.len() > MAX_RX_BUFFER {
            let drain_n = rx_buf.len() - MAX_RX_BUFFER / 2;
            rx_buf.drain(..drain_n);
        }

        let is_http_post = rx_buf.starts_with(b"POST ");
        while let Some(jpeg) = extract_next_jpeg_frame(&mut rx_buf) {
            if let Some((w, h, rgba)) = decode_jpeg_to_rgba(&jpeg) {
                let id = seq.fetch_add(1, Ordering::SeqCst) + 1;
                *latest.lock().unwrap() = Some(PhoneCameraFrame {
                    width: w,
                    height: h,
                    rgba,
                    seq: id,
                });
            }
            if is_http_post {
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK")
                    .await;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_cam_mjpeg_frame_parser_and_qr_payload() {
        // Simulated multipart MJPEG stream containing 2 JPEG frames split by boundary headers
        let mut buf = Vec::new();
        buf.extend_from_slice(b"--frame\r\nContent-Type: image/jpeg\r\n\r\n");
        buf.extend_from_slice(&[0xFF, 0xD8, 0x01, 0x02, 0x03, 0xFF, 0xD9]);
        buf.extend_from_slice(b"\r\n--frame\r\nContent-Type: image/jpeg\r\n\r\n");
        buf.extend_from_slice(&[0xFF, 0xD8, 0xAA, 0xBB, 0xFF, 0xD9]);
        buf.extend_from_slice(b"\r\n--frame\r\n");

        let f1 = extract_next_jpeg_frame(&mut buf).expect("first JPEG");
        assert_eq!(f1, vec![0xFF, 0xD8, 0x01, 0x02, 0x03, 0xFF, 0xD9]);

        let f2 = extract_next_jpeg_frame(&mut buf).expect("second JPEG");
        assert_eq!(f2, vec![0xFF, 0xD8, 0xAA, 0xBB, 0xFF, 0xD9]);

        assert!(extract_next_jpeg_frame(&mut buf).is_none());

        // QR payload formatting
        assert_eq!(
            format_phone_cam_qr_payload("192.168.1.42", DEFAULT_PHONE_CAM_PORT),
            "streamox-cam://192.168.1.42:9847"
        );
        assert_eq!(
            format_phone_cam_qr_payload("  ", 9847),
            "streamox-cam://127.0.0.1:9847"
        );

        // 90-degree clockwise rotation of 2x1 -> 1x2
        let px = vec![
            10, 20, 30, 255, // (0,0)
            40, 50, 60, 255, // (1,0)
        ];
        let (rw, rh, rot) = transform_phone_rgba(2, 1, &px, 90, false);
        assert_eq!((rw, rh), (1, 2));
        assert_eq!(&rot[0..4], &[10, 20, 30, 255]);
        assert_eq!(&rot[4..8], &[40, 50, 60, 255]);
    }
}
