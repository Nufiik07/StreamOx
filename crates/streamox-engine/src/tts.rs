//! Non-blocking Windows native TTS engine (PowerShell SAPI `System.Speech.Synthesis`)
//! with voice selector, speed/volume sliders, built-in profanity filter, and instant Skip/Mute.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::Arc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PROFANITY_LIST: &[&str] = &[
    "fuck", "shit", "bitch", "asshole", "cunt", "faggot", "nigger", "retard", "slut", "whore",
];

#[derive(Debug, Clone)]
pub struct TtsRequest {
    pub text: String,
    pub voice: String,
    pub speed: i32,
    pub volume: u32,
    pub filter_profanity: bool,
}

/// Replaces profanity words case-insensitively with clean asterisks.
pub fn filter_profanity_words(input: &str) -> String {
    input
        .split_whitespace()
        .map(|word| {
            let clean: String = word.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            let lower = clean.to_lowercase();
            if PROFANITY_LIST.iter().any(|bad| lower == *bad || lower.contains(bad)) {
                "***".to_string()
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone)]
pub struct TtsEngine {
    tx: SyncSender<TtsRequest>,
    speaking: Arc<AtomicBool>,
    active_pid: Arc<AtomicU32>,
}

impl Default for TtsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TtsEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel::<TtsRequest>(16);
        let speaking = Arc::new(AtomicBool::new(false));
        let active_pid = Arc::new(AtomicU32::new(0));
        let sp = speaking.clone();
        let pid_ref = active_pid.clone();

        std::thread::Builder::new()
            .name("streamox-tts-worker".into())
            .spawn(move || {
                while let Ok(req) = rx.recv() {
                    let clean_txt = if req.filter_profanity {
                        filter_profanity_words(&req.text)
                    } else {
                        req.text.clone()
                    };
                    if clean_txt.trim().is_empty() {
                        continue;
                    }
                    sp.store(true, Ordering::SeqCst);
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        let safe_txt = clean_txt.replace('\'', "''").replace('\n', " ");
                        let safe_voice = req.voice.trim().replace('\'', "''");
                        let rate = req.speed.clamp(-10, 10);
                        let vol = req.volume.clamp(0, 100);
                        let voice_line = if safe_voice.is_empty() {
                            String::new()
                        } else {
                            format!("try {{ $s.SelectVoice('{safe_voice}') }} catch {{}}; ")
                        };
                        let script = format!(
                            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; {voice_line}$s.Rate = {rate}; $s.Volume = {vol}; $s.Speak('{safe_txt}')"
                        );
                        if let Ok(mut child) = std::process::Command::new("powershell")
                            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
                            .creation_flags(CREATE_NO_WINDOW)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                        {
                            pid_ref.store(child.id(), Ordering::SeqCst);
                            let _ = child.wait();
                            pid_ref.store(0, Ordering::SeqCst);
                        }
                    }
                    sp.store(false, Ordering::SeqCst);
                }
            })
            .ok();

        Self { tx, speaking, active_pid }
    }

    pub fn speak(&self, req: TtsRequest) {
        let _ = self.tx.try_send(req);
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking.load(Ordering::SeqCst)
    }

    /// Immediately terminates any active Windows SAPI speech process.
    pub fn skip_current(&self) {
        let pid = self.active_pid.swap(0, Ordering::SeqCst);
        if pid != 0 {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        self.speaking.store(false, Ordering::SeqCst);
    }
}

/// Enumerates installed Windows SAPI TTS voice names.
pub async fn list_windows_tts_voices() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output().await {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profanity_filter_masks_bad_words_cleanly() {
        let clean = filter_profanity_words("Hello world this is shit and awesome");
        assert_eq!(clean, "Hello world this is *** and awesome");
    }
}
