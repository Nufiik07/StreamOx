//! 1-Click OBS Studio Scene Collection JSON Importer.
//! Scans `%APPDATA%\obs-studio\basic\scenes\*.json` or any user-selected OBS `.json` file,
//! converting scenes and sources (Display, Window, Game, Webcam, Image, Media/Video, Text, Color, Browser)
//! into clean StreamOx `OverlayScene` / `OverlayWidget` entries normalized to 1920x1080.

use crate::scene::{
    LayerAnimation, LayerStyle, OverlayScene, OverlayWidget, SceneCollection, SceneSourceBinding,
    WebcamShape, WidgetKind, CANVAS_H, CANVAS_W,
};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ObsImportResult {
    pub collection_name: String,
    pub scenes: Vec<OverlayScene>,
    pub imported_sources: usize,
}

/// Scans the standard Windows `%APPDATA%\obs-studio\basic\scenes\*.json` folder for OBS scene collections.
pub fn scan_obs_scene_files() -> Vec<PathBuf> {
    let Ok(appdata) = std::env::var("APPDATA") else {
        return Vec::new();
    };
    let dir = PathBuf::from(appdata).join("obs-studio").join("basic").join("scenes");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let p = ent.path();
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// Imports an OBS Studio scene collection JSON file from disk.
pub fn import_obs_scene_file(path: &Path) -> anyhow::Result<ObsImportResult> {
    let raw = std::fs::read_to_string(path)?;
    import_obs_scene_json(&raw)
}

/// Parses OBS Studio scene collection JSON into StreamOx scenes + widgets.
pub fn import_obs_scene_json(raw_json: &str) -> anyhow::Result<ObsImportResult> {
    let root: Value = serde_json::from_str(raw_json)?;
    let collection_name = root
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("OBS Import")
        .to_string();

    let sources_arr = root
        .get("sources")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow::anyhow!("Not a valid OBS scene collection (missing 'sources' array)"))?;

    // Index all non-scene sources by name
    let mut source_map: HashMap<String, &Value> = HashMap::new();
    let mut scene_nodes: Vec<&Value> = Vec::new();
    for src in sources_arr {
        let id = src.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let name = src.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if id == "scene" {
            scene_nodes.push(src);
        } else if !name.is_empty() {
            source_map.insert(name.to_string(), src);
        }
    }

    let mut out_scenes = Vec::new();
    let mut total_sources = 0usize;

    for (s_idx, sc_val) in scene_nodes.iter().enumerate() {
        let sc_name = sc_val
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("OBS Scene")
            .to_string();
        let mut scene = OverlayScene::empty(format!("obs-scene-{}", s_idx + 1), sc_name);
        if s_idx < 6 {
            scene.hotkey = Some(format!("F{}", s_idx + 1));
        }

        let items = sc_val
            .pointer("/settings/items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        for (i_idx, item) in items.iter().enumerate() {
            let item_name = item.get("name").and_then(|v| v.as_str()).unwrap_or("Source");
            let visible = item.get("visible").and_then(|v| v.as_bool()).unwrap_or(true);
            let locked = item.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
            let x = item.pointer("/pos/x").and_then(|v| v.as_f64()).unwrap_or(60.0) as f32;
            let y = item.pointer("/pos/y").and_then(|v| v.as_f64()).unwrap_or(60.0) as f32;
            let rot = item.get("rot").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let bw = item.pointer("/bounds/x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let bh = item.pointer("/bounds/y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let sx = item.pointer("/scale/x").and_then(|v| v.as_f64()).unwrap_or(1.0).abs() as f32;
            let sy = item.pointer("/scale/y").and_then(|v| v.as_f64()).unwrap_or(1.0).abs() as f32;

            let Some(src) = source_map.get(item_name) else {
                continue;
            };
            let kind_id = src.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let settings = src.get("settings");

            // Capture sources map to StreamOx's SceneSourceBinding cleanly!
            match kind_id {
                "monitor_capture" | "display_capture" => {
                    let mon = settings
                        .and_then(|s| s.get("monitor"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u32;
                    scene.source_binding = SceneSourceBinding::Display { monitor_index: mon };
                    total_sources += 1;
                    continue;
                }
                "window_capture" | "game_capture" => {
                    let raw_win = settings
                        .and_then(|s| s.get("window"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let parts: Vec<&str> = raw_win.split(':').collect();
                    let title = parts.first().copied().unwrap_or(item_name).trim().to_string();
                    let exe = parts.last().copied().unwrap_or("").trim().to_string();
                    scene.source_binding = SceneSourceBinding::Window {
                        title: if title.is_empty() { item_name.to_string() } else { title },
                        exe_name: if exe.is_empty() { "game.exe".into() } else { exe },
                    };
                    total_sources += 1;
                    continue;
                }
                _ => {}
            }

            let (w_def, h_def, widget_kind) = match kind_id {
                "dshow_input" => {
                    let dev = settings
                        .and_then(|s| s.get("video_device_id"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.split(':').next().unwrap_or(s).to_string())
                        .unwrap_or_default();
                    (
                        420.0,
                        240.0,
                        WidgetKind::WebcamWidget {
                            device_name: dev,
                            shape: WebcamShape::RoundedCard,
                            flip_h: true,
                            zoom: 1.0,
                            brightness: 0.0,
                            contrast: 1.0,
                            chroma_key_enabled: false,
                            chroma_color: "#00FF00".into(),
                            chroma_similarity: 0.34,
                            chroma_smoothness: 0.12,
                            lut: crate::scene::WebcamLut::Natural,
                            lut_intensity: 0.75,
                            edge_blur_enabled: false,
                            edge_blur_radius: 0.55,
                            audio_reactive_border: false,
                            flip_v: false,
                            resolution_preset: "auto".into(),
                            corner_radius: 16.0,
                            deactivate_when_hidden: true,
                        },
                    )
                }
                "image_source" => {
                    let file = settings
                        .and_then(|s| s.get("file"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    (
                        360.0,
                        240.0,
                        WidgetKind::ImageWidget {
                            path: file,
                            lock_aspect: true,
                            aspect_ratio: 16.0 / 9.0,
                        },
                    )
                }
                "ffmpeg_source" => {
                    let file = settings
                        .and_then(|s| s.get("local_file"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let looping = settings
                        .and_then(|s| s.get("looping"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    (
                        480.0,
                        270.0,
                        WidgetKind::VideoWidget {
                            path: file,
                            loop_video: looping,
                            speed: 1.0,
                            trim_start_secs: 0.0,
                            trim_end_secs: 0.0,
                            volume: 0.85,
                            vod_exclude: true,
                            chroma_key_enabled: false,
                            chroma_color: "#00FF00".into(),
                            chroma_similarity: 0.34,
                            chroma_smoothness: 0.12,
                        },
                    )
                }
                "text_gdiplus" | "text_gdiplus_v2" | "text_gdiplus_v3" | "text_ft2_source" | "text_ft2_source_v2" => {
                    let txt = settings
                        .and_then(|s| s.get("text"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(item_name)
                        .to_string();
                    let fsz = settings
                        .and_then(|s| s.pointer("/font/size"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(36.0) as f32;
                    (
                        420.0,
                        72.0,
                        WidgetKind::TextLabel {
                            text: txt,
                            font_size: fsz.clamp(14.0, 96.0),
                            color: "#F3F6FC".into(),
                            pill_backdrop: false,
                            bg_opacity: 0.0,
                        },
                    )
                }
                "color_source" | "color_source_v3" => {
                    let abgr = settings
                        .and_then(|s| s.get("color"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0xFF2563EB) as u32;
                    let r = (abgr & 0xFF) as u8;
                    let g = ((abgr >> 8) & 0xFF) as u8;
                    let b = ((abgr >> 16) & 0xFF) as u8;
                    let hex = format!("#{r:02X}{g:02X}{b:02X}");
                    let cw = settings.and_then(|s| s.get("width")).and_then(|v| v.as_f64()).unwrap_or(320.0) as f32;
                    let ch = settings.and_then(|s| s.get("height")).and_then(|v| v.as_f64()).unwrap_or(180.0) as f32;
                    (
                        cw.clamp(40.0, CANVAS_W),
                        ch.clamp(16.0, CANVAS_H),
                        WidgetKind::ShapeWidget {
                            fill_color: hex,
                            gradient_end_color: "#0B0E14".into(),
                            use_gradient: false,
                            corner_radius: 8.0,
                            border_color: "#1E2536".into(),
                            border_width: 0.0,
                        },
                    )
                }
                "browser_source" => {
                    let url = settings
                        .and_then(|s| s.get("url"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let cw = settings.and_then(|s| s.get("width")).and_then(|v| v.as_u64()).unwrap_or(600) as u32;
                    let ch = settings.and_then(|s| s.get("height")).and_then(|v| v.as_u64()).unwrap_or(360) as u32;
                    (
                        (cw as f32).clamp(120.0, CANVAS_W),
                        (ch as f32).clamp(80.0, CANVAS_H),
                        WidgetKind::BrowserSourceWidget {
                            url,
                            css_note: String::new(),
                            width_px: cw,
                            height_px: ch,
                            muted: false,
                        },
                    )
                }
                _ => continue,
            };

            let final_w = if bw > 10.0 { bw } else { (w_def * sx).clamp(60.0, CANVAS_W) };
            let final_h = if bh > 10.0 { bh } else { (h_def * sy).clamp(30.0, CANVAS_H) };
            let style = LayerStyle {
                rotation_deg: rot.clamp(-180.0, 180.0),
                ..Default::default()
            };

            scene.widgets.push(OverlayWidget {
                id: format!("obs-w-{}-{}", s_idx + 1, i_idx + 1),
                name: item_name.to_string(),
                x: x.clamp(0.0, (CANVAS_W - 40.0).max(0.0)),
                y: y.clamp(0.0, (CANVAS_H - 40.0).max(0.0)),
                width: final_w,
                height: final_h,
                opacity: 1.0,
                visible,
                locked,
                style,
                anim: LayerAnimation::default(),
                filters: Vec::new(),
                kind: widget_kind,
            });
            total_sources += 1;
        }

        out_scenes.push(scene);
    }

    Ok(ObsImportResult {
        collection_name,
        scenes: out_scenes,
        imported_sources: total_sources,
    })
}

/// Merges imported OBS scenes into an existing `SceneCollection` cleanly.
pub fn merge_obs_import_into(collection: &mut SceneCollection, res: ObsImportResult) -> usize {
    let count = res.scenes.len();
    for mut sc in res.scenes {
        let mut n = collection.scenes.len() + 1;
        while collection.scenes.iter().any(|e| e.id == sc.id) {
            sc.id = format!("obs-scene-{n}");
            n += 1;
        }
        collection.scenes.push(sc);
    }
    if collection.active_scene_id.is_empty() {
        if let Some(first) = collection.scenes.first() {
            collection.active_scene_id = first.id.clone();
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_obs_scene_collection_json_accurately() {
        let sample_obs = r#"{
            "name": "My Gaming Setup",
            "sources": [
                {
                    "id": "monitor_capture",
                    "name": "Main Monitor",
                    "settings": { "monitor": 1 }
                },
                {
                    "id": "dshow_input",
                    "name": "Logitech Cam",
                    "settings": { "video_device_id": "Logitech C920:usb_01" }
                },
                {
                    "id": "text_gdiplus_v3",
                    "name": "Stream Title",
                    "settings": { "text": "RANKED GRIND", "font": { "size": 44 } }
                },
                {
                    "id": "ffmpeg_source",
                    "name": "Intro Video",
                    "settings": { "local_file": "C:\\videos\\intro.mp4", "looping": true }
                },
                {
                    "id": "browser_source",
                    "name": "Legacy Alert",
                    "settings": { "url": "https://example.com/alert", "width": 500, "height": 200 }
                },
                {
                    "id": "color_source_v3",
                    "name": "Accent Bar",
                    "settings": { "color": 4294901760, "width": 400, "height": 20 }
                },
                {
                    "id": "scene",
                    "name": "Gameplay",
                    "settings": {
                        "items": [
                            { "name": "Main Monitor", "visible": true, "pos": { "x": 0, "y": 0 } },
                            { "name": "Logitech Cam", "visible": true, "pos": { "x": 1440, "y": 780 }, "bounds": { "x": 420, "y": 240 } },
                            { "name": "Stream Title", "visible": true, "pos": { "x": 50, "y": 40 } },
                            { "name": "Intro Video", "visible": false, "pos": { "x": 100, "y": 100 } },
                            { "name": "Legacy Alert", "visible": true, "pos": { "x": 700, "y": 30 } },
                            { "name": "Accent Bar", "visible": true, "pos": { "x": 0, "y": 1060 } }
                        ]
                    }
                }
            ]
        }"#;

        let res = import_obs_scene_json(sample_obs).unwrap();
        assert_eq!(res.collection_name, "My Gaming Setup");
        assert_eq!(res.scenes.len(), 1);
        assert_eq!(res.imported_sources, 6);
        let sc = &res.scenes[0];
        assert_eq!(sc.name, "Gameplay");
        assert_eq!(sc.source_binding, SceneSourceBinding::Display { monitor_index: 1 });
        assert_eq!(sc.widgets.len(), 5);
        assert!(matches!(&sc.widgets[0].kind, WidgetKind::WebcamWidget { device_name, .. } if device_name == "Logitech C920"));
        assert!(matches!(&sc.widgets[1].kind, WidgetKind::TextLabel { text, .. } if text == "RANKED GRIND"));
        assert!(matches!(&sc.widgets[2].kind, WidgetKind::VideoWidget { loop_video: true, .. }));
        assert!(!sc.widgets[2].visible);
        assert!(matches!(&sc.widgets[3].kind, WidgetKind::BrowserSourceWidget { url, .. } if url == "https://example.com/alert"));
        assert!(matches!(&sc.widgets[4].kind, WidgetKind::ShapeWidget { .. }));
    }
}
