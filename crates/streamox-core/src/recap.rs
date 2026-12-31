//! End-of-Stream Recap summary & YouTube Chapters timestamp formatter.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineChapter {
    pub offset_secs: u64,
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct StreamRecapSummary {
    pub duration_secs: u64,
    pub avg_bitrate_kbps: f32,
    pub peak_bitrate_kbps: f32,
    pub total_chat_messages: usize,
    pub top_chatters: Vec<(String, usize)>,
    pub alerts_count: usize,
    pub clips_count: usize,
    pub chapters: Vec<TimelineChapter>,
}

pub fn format_hms(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

/// Formats Stream Markers and Category/Game switches into clean YouTube Chapters (`00:00:00 - ...`).
/// Ensures a `00:00:00` intro chapter exists and deduplicates consecutive identical titles.
pub fn format_youtube_chapters(chapters: &[TimelineChapter]) -> String {
    let mut sorted = chapters.to_vec();
    sorted.sort_by_key(|c| c.offset_secs);

    let mut cleaned: Vec<TimelineChapter> = Vec::new();
    for ch in sorted {
        let title = ch.title.trim();
        if title.is_empty() {
            continue;
        }
        if let Some(last) = cleaned.last() {
            if last.offset_secs == ch.offset_secs && last.title.eq_ignore_ascii_case(title) {
                continue;
            }
        }
        cleaned.push(TimelineChapter {
            offset_secs: ch.offset_secs,
            title: title.to_string(),
        });
    }

    if cleaned.first().map_or(true, |c| c.offset_secs > 0) {
        cleaned.insert(
            0,
            TimelineChapter {
                offset_secs: 0,
                title: "Stream Start".into(),
            },
        );
    }

    cleaned
        .iter()
        .map(|c| format!("{} - {}", format_hms(c.offset_secs), c.title))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_youtube_chapters_with_intro_and_sorting() {
        let raw = vec![
            TimelineChapter {
                offset_secs: 3725,
                title: "Just Chatting".into(),
            },
            TimelineChapter {
                offset_secs: 185,
                title: "Counter-Strike 2".into(),
            },
            TimelineChapter {
                offset_secs: 185,
                title: "Counter-Strike 2".into(),
            },
        ];
        let out = format_youtube_chapters(&raw);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "00:00:00 - Stream Start");
        assert_eq!(lines[1], "00:03:05 - Counter-Strike 2");
        assert_eq!(lines[2], "01:02:05 - Just Chatting");
    }
}
