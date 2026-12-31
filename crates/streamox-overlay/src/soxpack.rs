//! 1-Click Shareable `.soxpack` Scene & Overlay Bundle export/import (ZIP).
//!
//! Strictly bundles ONLY `manifest.json`, `scene.json` (with portable relative asset paths),
//! and referenced overlay media files — NEVER `config.toml`, stream keys, or OAuth tokens.

use crate::scene::{SceneCollection, WidgetKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoxpackManifest {
    pub format_version: u32,
    pub pack_name: String,
    pub streamox_version: String,
    pub exported_at: String,
    pub scene_count: usize,
    pub asset_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Merge,
    Replace,
}

#[derive(Debug, Clone)]
pub struct ExportSummary {
    pub scene_count: usize,
    pub asset_count: usize,
}

#[derive(Debug, Clone)]
pub struct ImportSummary {
    pub pack_name: String,
    pub imported_scenes: usize,
    pub unpacked_assets: usize,
    pub unpack_dir: PathBuf,
}

fn sanitize_name(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        "streamox_pack".into()
    } else {
        trimmed.to_string()
    }
}

/// Exports `scenes` and all referenced local image/GIF/sound assets into a `.soxpack` ZIP archive.
/// Never reads or writes `config.toml` or any secret credentials.
pub fn export_soxpack(
    scenes: &SceneCollection,
    pack_name: &str,
    out_path: &Path,
) -> anyhow::Result<ExportSummary> {
    let mut portable = scenes.clone();
    let mut bundled: HashMap<String, (String, PathBuf)> = HashMap::new(); // orig -> (zip_rel, abs)
    let mut used_names: HashMap<String, usize> = HashMap::new();

    let mut register_asset = |field: &mut String| {
        let trimmed = field.trim();
        if trimmed.is_empty() {
            return;
        }
        let src = Path::new(trimmed);
        // Never bundle any config/secret files even if someone pointed a path at one
        if let Some(fname) = src.file_name().and_then(|f| f.to_str()) {
            let lower = fname.to_lowercase();
            if lower.contains("config.toml") || lower.ends_with(".toml") || lower.ends_with(".env") {
                field.clear();
                return;
            }
        }
        if !src.is_file() {
            return;
        }
        if let Some((zip_rel, _)) = bundled.get(trimmed) {
            *field = zip_rel.clone();
            return;
        }
        let base = src
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("asset.bin")
            .to_string();
        let count = used_names.entry(base.clone()).or_insert(0);
        *count += 1;
        let unique_name = if *count == 1 { base } else { format!("{}_{}", *count, base) };
        let zip_rel = format!("assets/{unique_name}");
        bundled.insert(trimmed.to_string(), (zip_rel.clone(), src.to_path_buf()));
        *field = zip_rel;
    };

    for scene in &mut portable.scenes {
        for w in &mut scene.widgets {
            match &mut w.kind {
                WidgetKind::ImageWidget { path, .. } => register_asset(path),
                WidgetKind::AlertBox { custom_image_path, custom_sound_path, .. } => {
                    register_asset(custom_image_path);
                    register_asset(custom_sound_path);
                }
                _ => {}
            }
        }
    }

    let manifest = SoxpackManifest {
        format_version: 1,
        pack_name: sanitize_name(pack_name),
        streamox_version: env!("CARGO_PKG_VERSION").into(),
        exported_at: chrono::Utc::now().to_rfc3339(),
        scene_count: portable.scenes.len(),
        asset_count: bundled.len(),
    };

    let file = File::create(out_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    zip.start_file("manifest.json", opts)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;

    zip.start_file("scene.json", opts)?;
    zip.write_all(serde_json::to_string_pretty(&portable)?.as_bytes())?;

    for (zip_rel, src_path) in bundled.values() {
        if let Ok(bytes) = std::fs::read(src_path) {
            zip.start_file(zip_rel, opts)?;
            zip.write_all(&bytes)?;
        }
    }

    zip.finish()?;
    Ok(ExportSummary {
        scene_count: manifest.scene_count,
        asset_count: manifest.asset_count,
    })
}

/// Imports a `.soxpack` archive, unpacking assets into `packs/<pack_name>/assets/` and merging or replacing scenes.
pub fn import_soxpack(
    zip_path: &Path,
    packs_root: &Path,
    mode: ImportMode,
    current: &mut SceneCollection,
) -> anyhow::Result<ImportSummary> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;

    // Read manifest.json (fallback to zip stem)
    let fallback_name = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported_pack");
    let manifest = match archive.by_name("manifest.json") {
        Ok(mut mf) => {
            let mut s = String::new();
            mf.read_to_string(&mut s)?;
            serde_json::from_str::<SoxpackManifest>(&s).unwrap_or(SoxpackManifest {
                format_version: 1,
                pack_name: sanitize_name(fallback_name),
                streamox_version: "0.5.0".into(),
                exported_at: String::new(),
                scene_count: 0,
                asset_count: 0,
            })
        }
        Err(_) => SoxpackManifest {
            format_version: 1,
            pack_name: sanitize_name(fallback_name),
            streamox_version: "0.5.0".into(),
            exported_at: String::new(),
            scene_count: 0,
            asset_count: 0,
        },
    };

    let pack_name = sanitize_name(&manifest.pack_name);
    let unpack_dir = packs_root.join(&pack_name);
    let assets_dir = unpack_dir.join("assets");
    std::fs::create_dir_all(&assets_dir)?;

    // Read scene.json
    let mut incoming: SceneCollection = {
        let mut sf = archive
            .by_name("scene.json")
            .map_err(|_| anyhow::anyhow!("Invalid .soxpack: missing scene.json"))?;
        let mut raw = String::new();
        sf.read_to_string(&mut raw)?;
        serde_json::from_str(&raw)?
    };

    // Unpack safe asset entries under assets/
    let mut unpacked_assets = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if let Some(rel) = name.strip_prefix("assets/") {
            // Prevent path traversal
            if rel.is_empty() || rel.contains("..") || rel.contains('/') || rel.contains('\\') {
                continue;
            }
            let dest = assets_dir.join(rel);
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(&dest, &buf)?;
            unpacked_assets += 1;
        }
    }

    // Remap relative `assets/<file>` paths to unpacked local paths
    let remap = |field: &mut String| {
        if let Some(rel) = field.trim().strip_prefix("assets/") {
            if !rel.is_empty() && !rel.contains("..") {
                *field = assets_dir.join(rel).to_string_lossy().to_string();
            }
        }
    };

    for scene in &mut incoming.scenes {
        for w in &mut scene.widgets {
            match &mut w.kind {
                WidgetKind::ImageWidget { path, .. } => remap(path),
                WidgetKind::AlertBox { custom_image_path, custom_sound_path, .. } => {
                    remap(custom_image_path);
                    remap(custom_sound_path);
                }
                _ => {}
            }
        }
    }

    let imported_scenes = incoming.scenes.len();
    match mode {
        ImportMode::Replace => {
            if !incoming.scenes.is_empty() {
                *current = incoming;
            }
        }
        ImportMode::Merge => {
            for mut s in incoming.scenes {
                // Ensure unique scene ID on merge
                while current.scenes.iter().any(|e| e.id == s.id) {
                    s.id = format!("{}-{}", s.id, current.scenes.len() + 1);
                }
                s.hotkey = None;
                current.scenes.push(s);
            }
            if current.active_scene_id.is_empty() {
                if let Some(first) = current.scenes.first() {
                    current.active_scene_id = first.id.clone();
                }
            }
        }
    }

    Ok(ImportSummary {
        pack_name,
        imported_scenes,
        unpacked_assets,
        unpack_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soxpack_roundtrip_and_strict_secret_exclusion() {
        let tmp = std::env::temp_dir().join(format!("streamox_pack_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // Create a dummy PNG asset and a fake config.toml secret file
        let img_file = tmp.join("badge.png");
        std::fs::write(&img_file, b"FAKEPNGDATA").unwrap();
        let secret_file = tmp.join("config.toml");
        std::fs::write(&secret_file, "stream_key = \"live_TOPSECRET\"\ntwitch_oauth_token = \"oauth:SECRET\"").unwrap();

        let mut col = SceneCollection::default();
        col.add_scene("Gaming");
        col.add_scene("Chatting");
        col.active_scene_mut().unwrap().add_widget(WidgetKind::ImageWidget {
            path: img_file.to_string_lossy().to_string(),
            lock_aspect: true,
            aspect_ratio: 1.0,
        });
        // Even if a widget somehow points to config.toml, exporter must strip it
        col.active_scene_mut().unwrap().add_widget(WidgetKind::ImageWidget {
            path: secret_file.to_string_lossy().to_string(),
            lock_aspect: true,
            aspect_ratio: 1.0,
        });

        let pack_path = tmp.join("my_pack.soxpack");
        let summary = export_soxpack(&col, "Pro Pack", &pack_path).unwrap();
        assert_eq!(summary.scene_count, 2);
        assert_eq!(summary.asset_count, 1);

        // Verify archive contains NO config.toml and NO secret strings
        let mut z = ZipArchive::new(File::open(&pack_path).unwrap()).unwrap();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let name = f.name().to_lowercase();
            assert!(!name.contains("config.toml"), "config.toml must never be bundled");
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes).unwrap();
            let txt = String::from_utf8_lossy(&bytes);
            assert!(!txt.contains("live_TOPSECRET"));
            assert!(!txt.contains("oauth:SECRET"));
        }

        // Test import merge into a blank collection
        let mut target = SceneCollection::default();
        let imp = import_soxpack(&pack_path, &tmp.join("packs"), ImportMode::Merge, &mut target).unwrap();
        assert_eq!(imp.imported_scenes, 2);
        assert_eq!(imp.unpacked_assets, 1);
        assert_eq!(target.scenes.len(), 2);
        assert!(target.active_scene().is_some());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
