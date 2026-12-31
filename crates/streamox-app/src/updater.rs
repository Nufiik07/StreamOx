// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Built-in native GitHub Auto-Updater (`Nufiik07/streamox`).
//!
//! Queries GitHub Releases API asynchronously without blocking the UI thread,
//! compares semantic + prerelease versions (`v1.5.0-beta.2` > `1.5.0-beta.1`),
//! downloads the Windows `.zip` / `.exe` release asset into `%TEMP%\StreamOxUpdate\`,
//! verifies non-empty download, extracts if zipped, and launches a 1-second
//! self-replace script (`update_apply.cmd`) after clean app shutdown.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{Align, Align2, Color32, CornerRadius, Layout, Margin, Order, RichText, Sense, Stroke, vec2};
use streamox_core::{is_newer_version, EventBus};

use crate::app::StreamOxApp;
use crate::theme::{
    bold, cta_button, ghost_button, palette, tool_button, ACCENT, ACCENT_TEXT, AMBER, EMERALD,
    LIVE_RED,
};

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub name: String,
    pub notes: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        tag: String,
        status: String,
    },
    ReadyToRestart {
        tag: String,
    },
    Error(String),
}

pub struct UpdaterState {
    pub state: Arc<Mutex<UpdateState>>,
    pub banner_dismissed: bool,
    pub modal_open: bool,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::Idle)),
            banner_dismissed: false,
            modal_open: false,
        }
    }
}

impl UpdaterState {
    pub fn snapshot(&self) -> UpdateState {
        self.state.lock().unwrap().clone()
    }

    pub fn is_downloading(&self) -> bool {
        matches!(self.snapshot(), UpdateState::Downloading { .. })
    }
}

/// Selects the best Windows release asset from GitHub's `assets` JSON array.
pub fn pick_windows_asset(assets: &[serde_json::Value]) -> Option<(String, String)> {
    let mut best: Option<(i32, String, String)> = None;
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.is_empty() || url.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        // Skip mobile APK, checksums, and standalone MCP helper archives
        if lower.ends_with(".apk")
            || lower.ends_with(".sha256")
            || lower.ends_with(".txt")
            || lower.contains("android")
            || lower.contains("ios")
            || lower.contains("macos")
            || lower.contains("linux")
            || lower.contains("streamox-mcp")
        {
            continue;
        }
        let score = if lower.ends_with(".zip") && (lower.contains("win") || lower.contains("x64") || lower.contains("streamox")) {
            100
        } else if lower == "streamox.exe" {
            95
        } else if lower.ends_with(".exe") && lower.contains("streamox") {
            90
        } else if lower.ends_with(".zip") {
            80
        } else if lower.ends_with(".exe") {
            70
        } else {
            0
        };
        if score > 0 {
            let replace = best.as_ref().map_or(true, |(bs, _, _)| score > *bs);
            if replace {
                best = Some((score, name.to_string(), url.to_string()));
            }
        }
    }
    best.map(|(_, n, u)| (n, u))
}

/// Generates a clean Windows self-replace script that waits 1-2s for `streamox.exe`
/// to exit, atomically copies the new binary over the old one (retrying while locked),
/// launches the updated binary, and deletes itself.
pub fn build_update_cmd_script(new_exe: &Path, target_exe: &Path) -> String {
    let src = new_exe.to_string_lossy();
    let dst = target_exe.to_string_lossy();
    format!(
        "@echo off\r\n\
         setlocal\r\n\
         timeout /t 1 /nobreak >nul\r\n\
         set /a tries=0\r\n\
         :retry\r\n\
         copy /Y \"{src}\" \"{dst}\" >nul 2>&1\r\n\
         if errorlevel 1 (\r\n\
             set /a tries+=1\r\n\
             if %tries% GEQ 20 exit /b 1\r\n\
             timeout /t 1 /nobreak >nul\r\n\
             goto retry\r\n\
         )\r\n\
         start \"\" \"{dst}\"\r\n\
         del /f /q \"{src}\" >nul 2>&1\r\n\
         (goto) 2>nul & del \"%~f0\"\r\n"
    )
}

/// Spawns a non-blocking GitHub latest-release check on the Tokio runtime.
pub fn spawn_check(
    rt: &Arc<tokio::runtime::Runtime>,
    repo: String,
    state: Arc<Mutex<UpdateState>>,
    bus: EventBus,
    interactive: bool,
) {
    {
        let mut st = state.lock().unwrap();
        if matches!(*st, UpdateState::Checking | UpdateState::Downloading { .. }) {
            return;
        }
        *st = UpdateState::Checking;
    }

    let clean_repo = repo.trim().to_string();
    if clean_repo.is_empty() {
        *state.lock().unwrap() = UpdateState::Error("Update repository is not configured.".into());
        return;
    }

    rt.spawn(async move {
        let url = format!("https://api.github.com/repos/{clean_repo}/releases/latest");
        let client = match reqwest::Client::builder()
            .user_agent(concat!("StreamOx/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(10))
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                *state.lock().unwrap() = UpdateState::Error(format!("HTTP client error: {e}"));
                return;
            }
        };

        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.json::<serde_json::Value>().await {
                Ok(val) => {
                    let tag = val
                        .get("tag_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let name = val
                        .get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(&tag)
                        .to_string();
                    let notes = val
                        .get("body")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Bug fixes and stability improvements.")
                        .trim()
                        .to_string();
                    let html_url = val
                        .get("html_url")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("https://github.com/{clean_repo}/releases"));
                    let (asset_name, download_url) = val
                        .get("assets")
                        .and_then(|v| v.as_array())
                        .and_then(|arr| pick_windows_asset(arr))
                        .map(|(n, u)| (Some(n), Some(u)))
                        .unwrap_or((None, None));

                    if !tag.is_empty() && is_newer_version(env!("CARGO_PKG_VERSION"), &tag) {
                        let info = ReleaseInfo {
                            tag: tag.clone(),
                            name,
                            notes,
                            html_url,
                            asset_name,
                            download_url,
                        };
                        *state.lock().unwrap() = UpdateState::Available(info);
                        bus.system(format!("StreamOx update available: {tag}!"));
                        bus.hud_notice(format!("Update available: {tag}"));
                    } else {
                        *state.lock().unwrap() = UpdateState::UpToDate;
                        let msg = format!("StreamOx v{} is up to date.", env!("CARGO_PKG_VERSION"));
                        bus.log(&msg);
                        if interactive {
                            bus.hud_notice(msg);
                        }
                    }
                }
                Err(e) => {
                    let msg = format!("Failed to parse GitHub release JSON: {e}");
                    *state.lock().unwrap() = UpdateState::Error(msg.clone());
                    bus.log(msg);
                }
            },
            Ok(resp) => {
                let code = resp.status();
                let msg = if code.as_u16() == 404 {
                    "No published GitHub release found yet.".to_string()
                } else {
                    format!("GitHub API returned HTTP {code}")
                };
                *state.lock().unwrap() = UpdateState::Error(msg.clone());
                bus.log(format!("Update check: {msg}"));
            }
            Err(e) => {
                let msg = format!("Update check failed: {e}");
                *state.lock().unwrap() = UpdateState::Error(msg.clone());
                bus.log(msg);
            }
        }
    });
}

/// Downloads the release asset into `%TEMP%\StreamOxUpdate\`, extracts `streamox.exe`
/// if `.zip`, writes `update_apply.cmd`, launches it detached, and signals restart.
pub fn spawn_download_and_install(
    rt: &Arc<tokio::runtime::Runtime>,
    release: ReleaseInfo,
    state: Arc<Mutex<UpdateState>>,
    bus: EventBus,
) {
    let Some(download_url) = release.download_url.clone() else {
        *state.lock().unwrap() = UpdateState::Error(
            "No Windows .zip or .exe asset attached to this release — open GitHub Releases to download manually.".into(),
        );
        return;
    };
    let asset_name = release
        .asset_name
        .clone()
        .unwrap_or_else(|| "streamox-update.zip".into());
    let tag = release.tag.clone();

    *state.lock().unwrap() = UpdateState::Downloading {
        tag: tag.clone(),
        status: format!("Downloading {asset_name}..."),
    };

    rt.spawn(async move {
        let res: Result<(), String> = async {
            let client = reqwest::Client::builder()
                .user_agent(concat!("StreamOx/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(180))
                .build()
                .map_err(|e| format!("HTTP client error: {e}"))?;

            let resp = client
                .get(&download_url)
                .send()
                .await
                .map_err(|e| format!("Download failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Download returned HTTP {}", resp.status()));
            }
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("Failed reading update payload: {e}"))?;
            if bytes.len() < 16 * 1024 {
                return Err(format!(
                    "Downloaded update file is unexpectedly small ({} bytes) — aborted.",
                    bytes.len()
                ));
            }

            let update_dir = std::env::temp_dir().join("StreamOxUpdate");
            std::fs::create_dir_all(&update_dir)
                .map_err(|e| format!("Cannot create temp update folder: {e}"))?;

            *state.lock().unwrap() = UpdateState::Downloading {
                tag: tag.clone(),
                status: format!("Verifying {:.1} MB & preparing installer...", bytes.len() as f64 / 1_048_576.0),
            };

            let new_exe = update_dir.join("streamox_new.exe");
            let lower_asset = asset_name.to_ascii_lowercase();
            if lower_asset.ends_with(".zip") {
                let zip_path = update_dir.join(&asset_name);
                std::fs::write(&zip_path, &bytes)
                    .map_err(|e| format!("Cannot write downloaded archive: {e}"))?;
                extract_streamox_exe_from_zip(&zip_path, &new_exe)?;
                let _ = std::fs::remove_file(&zip_path);
            } else {
                std::fs::write(&new_exe, &bytes)
                    .map_err(|e| format!("Cannot write downloaded executable: {e}"))?;
            }

            let meta = std::fs::metadata(&new_exe)
                .map_err(|e| format!("Extracted binary missing: {e}"))?;
            if meta.len() < 16 * 1024 {
                return Err("Extracted executable appears corrupted (too small).".into());
            }

            let current_exe = std::env::current_exe()
                .map_err(|e| format!("Cannot determine current executable path: {e}"))?;
            let script_path = update_dir.join("update_apply.cmd");
            let script = build_update_cmd_script(&new_exe, &current_exe);
            std::fs::write(&script_path, script)
                .map_err(|e| format!("Cannot write update helper script: {e}"))?;

            launch_updater_script(&script_path)?;
            Ok(())
        }
        .await;

        match res {
            Ok(()) => {
                bus.system(format!("Update {tag} staged — restarting StreamOx..."));
                *state.lock().unwrap() = UpdateState::ReadyToRestart { tag };
            }
            Err(e) => {
                bus.log(format!("ERROR: Auto-update failed: {e}"));
                *state.lock().unwrap() = UpdateState::Error(e);
            }
        }
    });
}

fn extract_streamox_exe_from_zip(zip_path: &Path, dst_exe: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("Open zip failed: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;

    let mut chosen_idx: Option<usize> = None;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Zip read error: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let lower = entry.name().to_ascii_lowercase();
        if lower.ends_with("streamox.exe") {
            chosen_idx = Some(i);
            break;
        }
        if lower.ends_with(".exe") && !lower.contains("mcp") && chosen_idx.is_none() {
            chosen_idx = Some(i);
        }
    }

    let idx = chosen_idx
        .ok_or_else(|| "Zip archive does not contain streamox.exe".to_string())?;
    let mut entry = archive
        .by_index(idx)
        .map_err(|e| format!("Zip entry open failed: {e}"))?;
    let mut out =
        std::fs::File::create(dst_exe).map_err(|e| format!("Cannot create {dst_exe:?}: {e}"))?;
    std::io::copy(&mut entry, &mut out)
        .map_err(|e| format!("Failed extracting streamox.exe: {e}"))?;
    Ok(())
}

fn launch_updater_script(script_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        std::process::Command::new("cmd")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn()
            .map_err(|e| format!("Failed launching update helper script: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = script_path;
        Err("Self-replace auto-updater is Windows-only.".into())
    }
}

/// Renders the non-intrusive update banner (when a newer release is found) and
/// the full update modal with release notes & 1-click "Download & Install Update".
pub fn show_banner_and_modal(app: &mut StreamOxApp, ctx: &egui::Context) {
    let snap = app.updater.snapshot();

    // If update is staged and helper script is waiting for us to exit, close cleanly now.
    if matches!(snap, UpdateState::ReadyToRestart { .. }) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }

    let p = palette();

    // 1. Non-intrusive floating pill banner when a newer release exists and modal is closed
    if let UpdateState::Available(ref info) = snap {
        if !app.updater.banner_dismissed && !app.updater.modal_open {
            egui::Area::new(egui::Id::new("streamox_update_banner"))
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -34.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(p.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, p.accent))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (dr, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                                ui.painter().circle_filled(dr.center(), 3.5, EMERALD);
                                ui.label(bold(&format!("Update {} available", info.tag), 11.5, p.text_primary));
                                if cta_button(ui, "Update", ACCENT, ACCENT_TEXT, vec2(62.0, 22.0)).clicked() {
                                    app.updater.modal_open = true;
                                }
                                if ghost_button(ui, "×", false).clicked() {
                                    app.updater.banner_dismissed = true;
                                }
                            });
                        });
                });
        }
    }

    if !app.updater.modal_open {
        return;
    }

    // 2. Centered Update Modal with Release Notes & Download/Install CTA
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 48.0).clamp(440.0, 560.0);
    let mut close = false;
    let mut start_check = false;
    let mut start_install: Option<ReleaseInfo> = None;

    egui::Area::new(egui::Id::new("streamox_update_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(165));
            if resp.clicked() && !app.updater.is_downloading() {
                close = true;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !app.updater.is_downloading() {
        close = true;
    }

    egui::Window::new("streamox_update_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(
            egui::Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0_f32, p.border_hover))
                .corner_radius(p.card_radius)
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("StreamOx Software Update", 15.0, p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !app.updater.is_downloading() && ghost_button(ui, "×", false).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Installed: v{}   ·   Repository: {}",
                    env!("CARGO_PKG_VERSION"),
                    app.config.github_update_repo
                ))
                .size(11.5)
                .color(p.text_muted),
            );
            ui.add_space(10.0);

            match &snap {
                UpdateState::Idle => {
                    ui.label(RichText::new("Click below to check GitHub Releases for a newer version.").size(12.0).color(p.text_primary));
                }
                UpdateState::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(bold("Checking GitHub Releases...", 12.5, AMBER));
                    });
                }
                UpdateState::UpToDate => {
                    ui.label(bold(&format!("You are up to date (v{}).", env!("CARGO_PKG_VERSION")), 13.0, EMERALD));
                }
                UpdateState::Available(info) => {
                    ui.horizontal(|ui| {
                        let heading = if info.name.eq_ignore_ascii_case(&info.tag) {
                            format!("New version ready: {}", info.tag)
                        } else {
                            format!("New version ready: {} ({})", info.name, info.tag)
                        };
                        ui.label(bold(&heading, 13.5, EMERALD));
                        if let Some(aname) = &info.asset_name {
                            ui.label(RichText::new(format!("({aname})")).size(11.0).color(p.text_muted));
                        }
                    });
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(p.bg_base)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(p.ctrl_radius)
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("update_notes_scroll")
                                .max_height(180.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.label(RichText::new(&info.notes).size(11.5).color(p.text_primary));
                                });
                        });
                    ui.add_space(6.0);
                    ui.hyperlink_to("View full release on GitHub", &info.html_url);
                }
                UpdateState::Downloading { tag, status } => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(bold(&format!("Updating to {tag}..."), 13.0, p.accent_hover));
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(status).size(11.5).color(p.text_muted));
                    ui.label(
                        RichText::new("StreamOx will restart automatically once the download finishes.")
                            .size(11.0)
                            .color(p.text_dim),
                    );
                }
                UpdateState::ReadyToRestart { tag } => {
                    ui.label(bold(&format!("Restarting into {tag}..."), 13.0, EMERALD));
                }
                UpdateState::Error(err) => {
                    ui.label(bold("Update check / install error", 12.5, LIVE_RED));
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(11.5).color(p.text_muted));
                }
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if !matches!(snap, UpdateState::Checking | UpdateState::Downloading { .. })
                    && tool_button(ui, "Check Again", false).clicked()
                {
                    start_check = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let UpdateState::Available(info) = &snap {
                        if info.download_url.is_some() {
                            if cta_button(ui, "Download & Install Update", ACCENT, ACCENT_TEXT, vec2(182.0, 28.0)).clicked() {
                                start_install = Some(info.clone());
                            }
                        }
                    }
                    if !app.updater.is_downloading() && ghost_button(ui, "Close", false).clicked() {
                        close = true;
                    }
                });
            });
        });

    if close {
        app.updater.modal_open = false;
    }
    if start_check {
        app.check_for_updates_interactive(true);
    }
    if let Some(info) = start_install {
        spawn_download_and_install(&app.rt, info, app.updater.state.clone(), app.bus.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pick_windows_asset_prefers_windows_zip_and_skips_apk() {
        let assets = vec![
            json!({"name": "StreamOx-Mobile.apk", "browser_download_url": "https://example.com/app.apk"}),
            json!({"name": "streamox-mcp.exe", "browser_download_url": "https://example.com/mcp.exe"}),
            json!({"name": "StreamOx-v1.5.0-windows-x64.zip", "browser_download_url": "https://example.com/win.zip"}),
            json!({"name": "checksums.sha256", "browser_download_url": "https://example.com/sum"}),
        ];
        let picked = pick_windows_asset(&assets).expect("should pick windows zip");
        assert_eq!(picked.0, "StreamOx-v1.5.0-windows-x64.zip");
        assert_eq!(picked.1, "https://example.com/win.zip");
    }

    #[test]
    fn update_cmd_script_references_source_and_target_paths() {
        let script = build_update_cmd_script(
            &std::path::PathBuf::from(r"C:\Temp\StreamOxUpdate\streamox_new.exe"),
            &std::path::PathBuf::from(r"C:\StreamOx\streamox.exe"),
        );
        assert!(script.contains("streamox_new.exe"));
        assert!(script.contains("streamox.exe"));
        assert!(script.contains("copy /Y"));
        assert!(script.contains("start \"\""));
    }
}
