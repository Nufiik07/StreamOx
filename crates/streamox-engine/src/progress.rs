use streamox_core::StreamStats;

fn value_of<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(pos) = line[from..].find(key) {
        let idx = from + pos;
        let boundary = idx == 0 || line.as_bytes()[idx - 1] == b' ';
        if boundary {
            let rest = line[idx + key.len()..].trim_start();
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            return Some(&rest[..end]);
        }
        from = idx + key.len();
    }
    None
}

fn parse_time(t: &str) -> Option<u64> {
    let mut it = t.split(':');
    let h: u64 = it.next()?.parse().ok()?;
    let m: u64 = it.next()?.parse().ok()?;
    let s: f64 = it.next()?.parse().ok()?;
    Some(h * 3600 + m * 60 + s as u64)
}

/// Parses an FFmpeg progress line. Returns true if it was a progress line.
pub fn parse_ffmpeg_progress(line: &str, stats: &mut StreamStats) -> bool {
    let Some(frame) = value_of(line, "frame=") else { return false };
    let Some(fps) = value_of(line, "fps=") else { return false };
    if let Ok(f) = frame.parse() {
        stats.total_frames = f;
    }
    if let Ok(f) = fps.parse() {
        stats.fps = f;
    }
    if let Some(b) = value_of(line, "bitrate=") {
        if let Ok(v) = b.trim_end_matches("kbits/s").parse::<f32>() {
            stats.bitrate_kbps = v;
        }
    }
    if let Some(d) = value_of(line, "drop=") {
        if let Ok(v) = d.parse() {
            stats.dropped_frames = v;
        }
    }
    if let Some(sp) = value_of(line, "speed=") {
        if let Ok(v) = sp.trim_end_matches('x').parse() {
            stats.speed = v;
        }
    }
    if let Some(t) = value_of(line, "time=") {
        if let Some(secs) = parse_time(t) {
            stats.uptime_secs = secs;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_line() {
        let mut s = StreamStats::default();
        let l = "frame=  300 fps= 60 q=29.0 size=    2048kB time=00:01:05.00 bitrate=6012.3kbits/s dup=0 drop=4 speed=1.00x";
        assert!(parse_ffmpeg_progress(l, &mut s));
        assert_eq!(s.total_frames, 300);
        assert_eq!(s.fps, 60.0);
        assert_eq!(s.dropped_frames, 4);
        assert_eq!(s.uptime_secs, 65);
        assert!((s.bitrate_kbps - 6012.3).abs() < 0.01);
        assert!((s.speed - 1.0).abs() < 0.001);
    }

    #[test]
    fn na_bitrate_and_non_progress() {
        let mut s = StreamStats::default();
        assert!(parse_ffmpeg_progress("frame=    1 fps=0.0 q=0.0 size=N/A time=00:00:00.00 bitrate=N/A speed=N/A", &mut s));
        assert_eq!(s.bitrate_kbps, 0.0);
        assert!(!parse_ffmpeg_progress("Stream mapping:", &mut s));
    }
}
