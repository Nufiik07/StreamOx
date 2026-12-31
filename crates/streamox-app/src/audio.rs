//! Non-blocking alert & soundboard audio playback (.wav / .mp3 / .ogg) via rodio
//! with global "Stop All Sounds" panic cancellation.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use streamox_core::EventBus;

/// Generation counter incremented whenever the user hits "Stop All Sounds".
static STOP_GEN: AtomicU64 = AtomicU64::new(0);

/// Immediately stops every currently playing soundboard / alert clip.
pub fn stop_all_sounds() {
    STOP_GEN.fetch_add(1, Ordering::SeqCst);
}

/// Plays a local `.wav`, `.mp3`, or `.ogg` sound file on a background thread without blocking the UI.
pub fn play_alert_sound(path: &str, volume: f32, bus: EventBus) {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return;
    }
    let owned = trimmed.to_string();
    let vol = volume.clamp(0.0, 1.5);
    let my_gen = STOP_GEN.load(Ordering::SeqCst);
    std::thread::Builder::new()
        .name("streamox-alert-audio".into())
        .spawn(move || {
            if let Err(e) = play_blocking(Path::new(&owned), vol, my_gen) {
                bus.log(format!("Alert audio error ({owned}): {e}"));
            }
        })
        .ok();
}

fn play_blocking(path: &Path, volume: f32, my_gen: u64) -> anyhow::Result<()> {
    let file = File::open(path)?;
    let source = rodio::Decoder::new(BufReader::new(file))?;
    let (_stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    sink.set_volume(volume);
    sink.append(source);
    while !sink.empty() {
        if STOP_GEN.load(Ordering::SeqCst) != my_gen {
            sink.stop();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Ok(())
}
