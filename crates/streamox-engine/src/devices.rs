use std::process::Stdio;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn ffmpeg_command(args: &[&str]) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Returns the first line of `ffmpeg -version`, or `None` if ffmpeg is not runnable.
pub async fn check_ffmpeg_available() -> Option<String> {
    let out = ffmpeg_command(&["-version"]).output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).lines().next().map(|s| s.to_string())
}

/// Parses `ffmpeg -list_devices true -f dshow -i dummy` stderr for audio devices.
/// Handles both new (`... "Name" (audio)`) and legacy (section header) formats.
pub fn parse_dshow_audio_devices(stderr: &str) -> Vec<String> {
    let mut devices: Vec<String> = Vec::new();
    let mut legacy_audio_section = false;
    for line in stderr.lines() {
        let l = line.trim();
        if l.contains("DirectShow audio devices") {
            legacy_audio_section = true;
            continue;
        }
        if l.contains("DirectShow video devices") {
            legacy_audio_section = false;
            continue;
        }
        if l.contains("Alternative name") {
            continue;
        }
        let Some(start) = l.find('"') else { continue };
        let Some(end) = l.rfind('"') else { continue };
        if end <= start {
            continue;
        }
        let name = &l[start + 1..end];
        let is_audio = l[end..].contains("(audio)") || (legacy_audio_section && !l[end..].contains("(video)"));
        if is_audio && !name.is_empty() && !devices.iter().any(|d| d == name) {
            devices.push(name.to_string());
        }
    }
    devices
}

pub async fn list_dshow_audio_devices() -> anyhow::Result<Vec<String>> {
    let out = ffmpeg_command(&["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
        .output()
        .await
        .map_err(|e| anyhow::anyhow!("failed to run ffmpeg: {e} (is ffmpeg in PATH?)"))?;
    Ok(parse_dshow_audio_devices(&String::from_utf8_lossy(&out.stderr)))
}

/// Parses `ffmpeg -list_devices true -f dshow -i dummy` stderr for Windows video/webcam devices.
pub fn parse_dshow_video_devices(stderr: &str) -> Vec<String> {
    let mut devices: Vec<String> = Vec::new();
    let mut legacy_video_section = false;
    for line in stderr.lines() {
        let l = line.trim();
        if l.contains("DirectShow video devices") {
            legacy_video_section = true;
            continue;
        }
        if l.contains("DirectShow audio devices") {
            legacy_video_section = false;
            continue;
        }
        if l.contains("Alternative name") {
            continue;
        }
        let Some(start) = l.find('"') else { continue };
        let Some(end) = l.rfind('"') else { continue };
        if end <= start {
            continue;
        }
        let name = &l[start + 1..end];
        let is_video = l[end..].contains("(video)") || (legacy_video_section && !l[end..].contains("(audio)"));
        if is_video && !name.is_empty() && !devices.iter().any(|d| d == name) {
            devices.push(name.to_string());
        }
    }
    devices
}

pub async fn list_dshow_video_devices() -> anyhow::Result<Vec<String>> {
    let out = ffmpeg_command(&["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
        .output()
        .await
        .map_err(|e| anyhow::anyhow!("failed to run ffmpeg: {e} (is ffmpeg in PATH?)"))?;
    Ok(parse_dshow_video_devices(&String::from_utf8_lossy(&out.stderr)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_format() {
        let s = r#"[in#0 @ 0000] "Iriun Webcam" (video)
[in#0 @ 0000]   Alternative name "@device_pnp_x"
[in#0 @ 0000] "Mic In (Elgato Wave:3)" (audio)
[in#0 @ 0000]   Alternative name "@device_cm_{33D9}\wave_{9E7B}"
[in#0 @ 0000] "Microphone (Iriun Webcam)" (audio)
Error opening input file dummy."#;
        assert_eq!(
            parse_dshow_audio_devices(s),
            vec!["Mic In (Elgato Wave:3)", "Microphone (Iriun Webcam)"]
        );
    }

    #[test]
    fn legacy_format() {
        let s = r#"[dshow @ 0000] DirectShow video devices (some may be both video and audio devices)
[dshow @ 0000]  "Camera"
[dshow @ 0000]     Alternative name "@device_pnp"
[dshow @ 0000] DirectShow audio devices
[dshow @ 0000]  "Microphone (Realtek)"
[dshow @ 0000]     Alternative name "@device_cm"
"#;
        assert_eq!(parse_dshow_audio_devices(s), vec!["Microphone (Realtek)"]);
    }
}
