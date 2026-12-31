//! Auto-Optimize PC Wizard: GPU detection, monitor Hz detection, and concurrent Twitch ingest ping.

use std::time::{Duration, Instant};
use streamox_core::{EncoderKind, IngestServer, Resolution};

#[derive(Debug, Clone)]
pub struct IngestPing {
    pub server: IngestServer,
    pub latency_ms: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct OptimizeReport {
    pub gpu_name: String,
    pub recommended_encoder: EncoderKind,
    pub monitor_width: u32,
    pub monitor_height: u32,
    pub monitor_hz: u32,
    pub recommended_resolution: Resolution,
    pub recommended_fps: u32,
    pub recommended_bitrate_kbps: u32,
    pub recommended_ingest: IngestServer,
    pub pings: Vec<IngestPing>,
}

/// Fast synchronous hardware encoder auto-detection (`NVENC` -> `AMF` -> `QSV` -> `x264` fallback)
/// using the active OS GPU adapter string so gaming FPS stays untouched out of the box.
pub fn detect_best_hardware_encoder() -> EncoderKind {
    encoder_from_gpu_name(&detect_gpu_name())
}

/// Maps a GPU adapter string to the best hardware H.264 encoder.
pub fn encoder_from_gpu_name(gpu: &str) -> EncoderKind {
    let lower = gpu.to_lowercase();
    if lower.contains("nvidia") || lower.contains("geforce") || lower.contains("rtx") || lower.contains("gtx") {
        EncoderKind::Nvenc
    } else if lower.contains("amd") || lower.contains("radeon") {
        EncoderKind::Amf
    } else if lower.contains("intel") || lower.contains("arc") || lower.contains("iris") || lower.contains("uhd") {
        EncoderKind::Qsv
    } else {
        EncoderKind::X264
    }
}

/// Runs hardware detection and concurrent TCP latency tests against Twitch ingest servers.
pub async fn run_auto_optimize() -> OptimizeReport {
    let gpu_name = detect_gpu_name();
    let recommended_encoder = encoder_from_gpu_name(&gpu_name);
    let (monitor_width, monitor_height, monitor_hz) = detect_primary_display();

    let recommended_resolution = if monitor_width >= 1920 && monitor_height >= 1080 {
        Resolution::P1080
    } else if monitor_width >= 1600 {
        Resolution::P936
    } else {
        Resolution::P720
    };
    let recommended_fps = if monitor_hz >= 60 { 60 } else { 30 };
    let recommended_bitrate_kbps = recommended_resolution.recommended_bitrate_kbps(recommended_fps, false);

    let targets = [
        IngestServer::Frankfurt,
        IngestServer::Prague,
        IngestServer::Vienna,
        IngestServer::Amsterdam,
        IngestServer::Warsaw,
    ];
    let mut handles = Vec::new();
    for srv in targets {
        handles.push(tokio::spawn(async move {
            let latency_ms = ping_ingest(srv).await;
            IngestPing { server: srv, latency_ms }
        }));
    }
    let mut pings = Vec::new();
    for h in handles {
        if let Ok(p) = h.await {
            pings.push(p);
        }
    }
    pings.sort_by_key(|p| p.latency_ms.unwrap_or(u32::MAX));

    let recommended_ingest = pings
        .iter()
        .find(|p| p.latency_ms.is_some())
        .map(|p| p.server)
        .unwrap_or(IngestServer::Auto);

    OptimizeReport {
        gpu_name,
        recommended_encoder,
        monitor_width,
        monitor_height,
        monitor_hz,
        recommended_resolution,
        recommended_fps,
        recommended_bitrate_kbps,
        recommended_ingest,
        pings,
    }
}

async fn ping_ingest(server: IngestServer) -> Option<u32> {
    let host = server.rtmp_host()?;
    let addr = format!("{host}:1935");
    let start = Instant::now();
    match tokio::time::timeout(Duration::from_millis(1500), tokio::net::TcpStream::connect(&addr)).await {
        Ok(Ok(_stream)) => Some(start.elapsed().as_millis().min(9999) as u32),
        _ => None,
    }
}

fn detect_gpu_name() -> String {
    #[cfg(target_os = "windows")]
    {
        win_hw::detect_gpu_name()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "Generic GPU".to_string()
    }
}

fn detect_primary_display() -> (u32, u32, u32) {
    #[cfg(target_os = "windows")]
    {
        win_hw::detect_primary_display()
    }
    #[cfg(not(target_os = "windows"))]
    {
        (1920, 1080, 60)
    }
}

#[cfg(target_os = "windows")]
mod win_hw {
    use std::mem::size_of;
    use std::ptr::null;
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
        ENUM_CURRENT_SETTINGS,
    };

    pub fn detect_gpu_name() -> String {
        unsafe {
            let mut best = String::new();
            for idx in 0..8u32 {
                let mut dd: DISPLAY_DEVICEW = std::mem::zeroed();
                dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
                if EnumDisplayDevicesW(null(), idx, &mut dd, 0) == 0 {
                    break;
                }
                let end = dd.DeviceString.iter().position(|&c| c == 0).unwrap_or(dd.DeviceString.len());
                let name = String::from_utf16_lossy(&dd.DeviceString[..end]).trim().to_string();
                if name.is_empty() {
                    continue;
                }
                // Prefer discrete NVIDIA/AMD adapters over virtual/Microsoft Basic Display
                let lower = name.to_lowercase();
                if lower.contains("nvidia") || lower.contains("radeon") || lower.contains("amd") {
                    return name;
                }
                if best.is_empty() {
                    best = name;
                }
            }
            if best.is_empty() {
                "Unknown Display Adapter".into()
            } else {
                best
            }
        }
    }

    pub fn detect_primary_display() -> (u32, u32, u32) {
        unsafe {
            let mut dm: DEVMODEW = std::mem::zeroed();
            dm.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 {
                let w = dm.dmPelsWidth.max(1280);
                let h = dm.dmPelsHeight.max(720);
                let hz = dm.dmDisplayFrequency.max(60);
                return (w, h, hz);
            }
            (1920, 1080, 60)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_vendor_mapping() {
        assert_eq!(encoder_from_gpu_name("NVIDIA GeForce RTX 4070"), EncoderKind::Nvenc);
        assert_eq!(encoder_from_gpu_name("AMD Radeon RX 7800 XT"), EncoderKind::Amf);
        assert_eq!(encoder_from_gpu_name("Intel(R) Arc(TM) A770"), EncoderKind::Qsv);
        assert_eq!(encoder_from_gpu_name("Microsoft Basic Display"), EncoderKind::X264);
    }
}
