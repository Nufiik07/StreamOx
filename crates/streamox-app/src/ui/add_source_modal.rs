//! Pro 2-Column "Add Source" Modal (`780×520`) with Visual 3-Column "Add Existing" Reuse Grid.

use crate::app::{SidebarTab, StreamOxApp};
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use crate::i18n::tr;
use streamox_overlay::{
    CountdownMode, CounterMode, OverlayPetSpecies, OverlayPetStyle, OverlayWidget, PetAccessory,
    PrivacyMaskMode, PrivacyPreset, WebcamShape, WidgetKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddSourceCategory {
    #[default]
    RecentlyExisting,
    // Capture
    DisplayCapture,
    WindowCapture,
    GameCapture,
    Webcam,
    PhoneCamera,
    IrlCamera,
    GuestCamera,
    // Audio
    AppAudio,
    AudioInput,
    AudioOutput,
    // Media & Layout
    NestedScene,
    Image,
    ImageSlideshow,
    VideoMedia,
    ColorShape,
    Text,
    BrowserSource,
    YouTubePlayer,
    // StreamOx Native
    LiveChat,
    AlertBox,
    StreamPet,
    GoalBar,
    CounterStreak,
    CountdownSubathon,
    LivePoll,
    PrivacyMask,
    IrlMap,
    HeartRate,
    InstantReplay,
    AudioVisualizer,
    ChatMiniGame,
}

impl AddSourceCategory {
    pub fn label(self) -> &'static str {
        self.localized_label(streamox_core::AppLanguage::En)
    }

    pub fn localized_label(self, lang: streamox_core::AppLanguage) -> &'static str {
        let key = match self {
            Self::RecentlyExisting => "recently_existing",
            Self::DisplayCapture => "src_display",
            Self::WindowCapture => "src_window",
            Self::GameCapture => "src_game",
            Self::Webcam => "src_webcam",
            Self::PhoneCamera => "src_phone_cam",
            Self::IrlCamera => "src_irl_cam",
            Self::GuestCamera => "src_guest_cam",
            Self::AppAudio => "src_app_audio",
            Self::AudioInput => "src_audio_in",
            Self::AudioOutput => "src_audio_out",
            Self::NestedScene => "src_nested_scene",
            Self::Image => "src_image",
            Self::ImageSlideshow => "src_slideshow",
            Self::VideoMedia => "src_video",
            Self::ColorShape => "src_color",
            Self::Text => "src_text",
            Self::BrowserSource => "src_browser",
            Self::YouTubePlayer => "src_youtube",
            Self::LiveChat => "src_live_chat",
            Self::AlertBox => "src_alert_box",
            Self::StreamPet => "src_stream_pet",
            Self::GoalBar => "src_goal_bar",
            Self::CounterStreak => "src_counter",
            Self::CountdownSubathon => "src_countdown",
            Self::LivePoll => "src_live_poll",
            Self::PrivacyMask => "src_privacy_mask",
            Self::IrlMap => "src_irl_map",
            Self::HeartRate => "src_heart_rate",
            Self::InstantReplay => "instant_replay",
            Self::AudioVisualizer => "src_audio_viz",
            Self::ChatMiniGame => "src_minigame",
        };
        tr(lang, key)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::RecentlyExisting => "Reuse already-configured sources from any scene in 1 click.",
            Self::DisplayCapture => "Capture any connected monitor as a draggable, croppable scene layer.",
            Self::WindowCapture => "Capture a specific running desktop application window.",
            Self::GameCapture => "Low-overhead fullscreen/game layer with auto-detect foreground mode.",
            Self::Webcam => "Universal webcam (Logitech, Elgato, Razer, virtual) with Circle/Hexagon masks & Chroma Key.",
            Self::PhoneCamera => "Use your iPhone or Android camera over Wi-Fi via StreamOx Mobile app (QR scan, port 9847).",
            Self::IrlCamera => "Home-PC SRT / phone IRL camera feed with signal badge.",
            Self::GuestCamera => "Zero-install browser guest camera stream via /guest invite link.",
            Self::AppAudio => "Per-app WASAPI audio capture (Spotify, Discord, Game) with VOD Shield.",
            Self::AudioInput => "Microphone / audio interface capture routed to the Audio Mixer.",
            Self::AudioOutput => "Desktop / speaker audio capture with optional VOD exclusion.",
            Self::NestedScene => "Embed another reusable scene as a single layer (cycle-protected).",
            Self::Image => "Local PNG, JPG, or animated GIF with aspect-ratio lock.",
            Self::ImageSlideshow => "Cycle through multiple local images with smooth crossfades.",
            Self::VideoMedia => "Local MP4, WebM, MOV or GIF with loop, trim, speed & Chroma Key.",
            Self::ColorShape => "Solid or gradient rectangle / bar for building custom layouts.",
            Self::Text => "Crisp typography label with optional dark glass backdrop.",
            Self::BrowserSource => "Lightweight web URL widget slot (zero Chromium overhead when idle).",
            Self::YouTubePlayer => "VOD-safe YouTube player card with equalizer bars & !sr queue.",
            Self::LiveChat => "Native Twitch / Kick / YouTube chat overlay with 7TV/BTTV/FFZ emotes.",
            Self::AlertBox => "Animated Follow / Sub / Raid / Donate alerts with custom media & sound.",
            Self::StreamPet => "Pets 2.0: 16×16 pixel sprites & cel-shaded vector pets with cosmetics.",
            Self::GoalBar => "Broadcast progress bar for Follower, Sub, or Donation goals.",
            Self::CounterStreak => "Days Without Off streak, Death Counter, or Win/Loss tracker.",
            Self::CountdownSubathon => "Countdown, Stopwatch, or auto-extending Subathon timer.",
            Self::LivePoll => "Cross-platform Twitch + Kick + YouTube live chat voting (!1 !2).",
            Self::PrivacyMask => "Blur, Pixelate, or Solid Black minimap/lobby protection mask.",
            Self::IrlMap => "Live IRL map with built-in Home Privacy Zone anti-dox safety.",
            Self::HeartRate => "Live BPM monitor via Web Bluetooth, Pulsoid/webhook, or simulator.",
            Self::InstantReplay => "On-stream animated 0.5x/0.75x/1.0x Instant Replay overlay (F9).",
            Self::AudioVisualizer => "Audio-reactive equalizer bars driven by live WASAPI Mic or Desktop audio.",
            Self::ChatMiniGame => "Cross-platform Chat Race, Live Trivia & Co-op Boss Fight stage.",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::RecentlyExisting => Icon::Duplicate,
            Self::DisplayCapture | Self::GameCapture => Icon::Monitor,
            Self::WindowCapture => Icon::Studio,
            Self::Webcam | Self::GuestCamera => Icon::EyeOpen,
            Self::PhoneCamera => Icon::MobileRemote,
            Self::IrlCamera => Icon::IrlSignal,
            Self::AppAudio | Self::AudioInput | Self::AudioOutput => Icon::Dashboard,
            Self::NestedScene => Icon::GhostHud,
            Self::Image | Self::ImageSlideshow | Self::VideoMedia => Icon::Play,
            Self::ColorShape => Icon::ThemePalette,
            Self::Text => Icon::Pen,
            Self::BrowserSource | Self::YouTubePlayer => Icon::Popout,
            Self::LiveChat => Icon::ChatBubble,
            Self::AlertBox => Icon::PanicShield,
            Self::StreamPet => Icon::Marketplace,
            Self::GoalBar | Self::CounterStreak | Self::LivePoll => Icon::Dashboard,
            Self::CountdownSubathon => Icon::Clock,
            Self::PrivacyMask => Icon::LockClosed,
            Self::IrlMap => Icon::MobileRemote,
            Self::HeartRate => Icon::IrlSignal,
            Self::InstantReplay => Icon::Play,
            Self::AudioVisualizer => Icon::Dashboard,
            Self::ChatMiniGame => Icon::Marketplace,
        }
    }

    fn sections() -> &'static [(&'static str, &'static [AddSourceCategory])] {
        &[
            (
                "CAPTURE",
                &[
                    Self::DisplayCapture,
                    Self::WindowCapture,
                    Self::GameCapture,
                    Self::Webcam,
                    Self::PhoneCamera,
                    Self::IrlCamera,
                    Self::GuestCamera,
                ],
            ),
            (
                "AUDIO",
                &[Self::AppAudio, Self::AudioInput, Self::AudioOutput],
            ),
            (
                "MEDIA & LAYOUT",
                &[
                    Self::NestedScene,
                    Self::Image,
                    Self::ImageSlideshow,
                    Self::VideoMedia,
                    Self::ColorShape,
                    Self::Text,
                    Self::BrowserSource,
                    Self::YouTubePlayer,
                ],
            ),
            (
                "STREAMOX NATIVE",
                &[
                    Self::LiveChat,
                    Self::AlertBox,
                    Self::StreamPet,
                    Self::GoalBar,
                    Self::CounterStreak,
                    Self::CountdownSubathon,
                    Self::LivePoll,
                    Self::PrivacyMask,
                    Self::IrlMap,
                    Self::HeartRate,
                    Self::InstantReplay,
                    Self::AudioVisualizer,
                    Self::ChatMiniGame,
                ],
            ),
        ]
    }

    fn matches_badge(self, badge: &str) -> bool {
        matches!(
            (self, badge),
            (Self::DisplayCapture, "DISPLAY")
                | (Self::WindowCapture, "WINDOW")
                | (Self::GameCapture, "GAME CAPTURE")
                | (Self::Webcam, "WEBCAM")
                | (Self::PhoneCamera, "PHONE CAM")
                | (Self::IrlCamera, "IRL CAMERA")
                | (Self::GuestCamera, "GUEST CAM")
                | (Self::AppAudio, "APP AUDIO")
                | (Self::AudioInput, "AUDIO INPUT")
                | (Self::AudioOutput, "AUDIO OUTPUT")
                | (Self::NestedScene, "NESTED SCENE")
                | (Self::Image, "IMAGE")
                | (Self::ImageSlideshow, "SLIDESHOW")
                | (Self::VideoMedia, "VIDEO / MEDIA")
                | (Self::ColorShape, "SHAPE / BAR")
                | (Self::Text, "TEXT")
                | (Self::BrowserSource, "WEB SOURCE")
                | (Self::YouTubePlayer, "YOUTUBE PLAYER")
                | (Self::LiveChat, "CHAT BOX")
                | (Self::AlertBox, "ALERT BOX")
                | (Self::StreamPet, "STREAM PET")
                | (Self::GoalBar, "GOAL BAR")
                | (Self::CounterStreak, "COUNTER")
                | (Self::CountdownSubathon, "TIMER")
                | (Self::LivePoll, "LIVE POLL")
                | (Self::PrivacyMask, "PRIVACY MASK")
                | (Self::IrlMap, "IRL MAP")
                | (Self::HeartRate, "HEART RATE")
                | (Self::InstantReplay, "INSTANT REPLAY")
                | (Self::AudioVisualizer, "AUDIO EQ")
                | (Self::ChatMiniGame, "CHAT MINI-GAME")
        )
    }
}

pub struct AddSourceModalState {
    pub open: bool,
    pub selected: AddSourceCategory,
    pub search: String,
    pub name_buf: String,
    pub make_visible: bool,
    pub display_index: u32,
    pub nested_target_id: String,
    pub selected_window_idx: usize,
}

impl Default for AddSourceModalState {
    fn default() -> Self {
        Self {
            open: false,
            selected: AddSourceCategory::RecentlyExisting,
            search: String::new(),
            name_buf: String::new(),
            make_visible: true,
            display_index: 0,
            nested_target_id: String::new(),
            selected_window_idx: 0,
        }
    }
}

fn build_widget_kind(app: &StreamOxApp, cat: AddSourceCategory) -> WidgetKind {
    match cat {
        AddSourceCategory::DisplayCapture => WidgetKind::DisplayCapture {
            monitor_index: app.add_source_modal.display_index,
            capture_cursor: true,
        },
        AddSourceCategory::WindowCapture => {
            let (title, window_class, exe_name) = app
                .visible_windows
                .get(app.add_source_modal.selected_window_idx)
                .map(|w| (w.title.clone(), w.window_class.clone(), w.exe_name.clone()))
                .unwrap_or_default();
            WidgetKind::WindowCapture {
                title,
                window_class,
                exe_name,
                match_priority: streamox_core::WindowMatchPriority::SameExecutable,
                capture_cursor: true,
            }
        }
        AddSourceCategory::GameCapture => WidgetKind::GameCapture {
            mode: streamox_core::GameCaptureMode::AnyFullscreen,
            window_title: String::new(),
            window_class: String::new(),
            exe_name: String::new(),
            match_priority: streamox_core::WindowMatchPriority::SameExecutable,
            auto_detect_foreground: true,
            capture_cursor: true,
            capture_audio: false,
            limit_framerate: false,
            allow_transparency: false,
            anti_cheat_hook: true,
        },
        AddSourceCategory::Webcam => {
            let dev = app.video_devices.lock().unwrap().first().cloned().unwrap_or_default();
            WidgetKind::WebcamWidget {
                device_name: dev,
                resolution_preset: "auto".into(),
                shape: WebcamShape::RoundedCard,
                corner_radius: 12.0,
                flip_h: true,
                flip_v: false,
                zoom: 1.0,
                brightness: 0.0,
                contrast: 1.0,
                chroma_key_enabled: false,
                chroma_color: "#00FF00".into(),
                chroma_similarity: 0.34,
                chroma_smoothness: 0.12,
                lut: streamox_overlay::WebcamLut::Natural,
                lut_intensity: 0.75,
                edge_blur_enabled: false,
                edge_blur_radius: 0.55,
                audio_reactive_border: false,
                deactivate_when_hidden: true,
            }
        }
        AddSourceCategory::PhoneCamera => WidgetKind::PhoneCameraWidget {
            port: streamox_engine::DEFAULT_PHONE_CAM_PORT,
            rotation_deg: 0,
            flip_h: false,
            corner_radius: 10.0,
            deactivate_when_hidden: true,
        },
        AddSourceCategory::IrlCamera => WidgetKind::IrlCameraWidget { show_signal_badge: true },
        AddSourceCategory::GuestCamera => WidgetKind::GuestCamWidget {
            guest_label: "Guest".into(),
            show_badge: true,
            rounded: true,
        },
        AddSourceCategory::AppAudio => {
            let (window_title, window_class, exe_name, app_name) = app
                .visible_windows
                .get(app.add_source_modal.selected_window_idx)
                .map(|w| {
                    (
                        w.title.clone(),
                        w.window_class.clone(),
                        w.exe_name.clone(),
                        w.exe_name.trim_end_matches(".exe").to_string(),
                    )
                })
                .unwrap_or_else(|| {
                    (String::new(), String::new(), String::new(), "Application Audio".into())
                });
            WidgetKind::AppAudioSource {
                app_name,
                window_title,
                window_class,
                exe_name,
                match_priority: streamox_core::WindowMatchPriority::SameExecutable,
                gain_pct: 100.0,
                muted: false,
                vod_track: true,
            }
        }
        AddSourceCategory::AudioInput => WidgetKind::AudioInputSource {
            device_name: app.config.audio_device.clone().unwrap_or_default(),
            gain_pct: 100.0,
            muted: false,
        },
        AddSourceCategory::AudioOutput => WidgetKind::AudioOutputSource {
            device_name: "Default Desktop".into(),
            gain_pct: 100.0,
            muted: false,
            vod_track: true,
        },
        AddSourceCategory::NestedScene => WidgetKind::NestedScene {
            target_scene_id: app.add_source_modal.nested_target_id.clone(),
        },
        AddSourceCategory::Image => WidgetKind::ImageWidget {
            path: String::new(),
            lock_aspect: true,
            aspect_ratio: 16.0 / 9.0,
        },
        AddSourceCategory::ImageSlideshow => WidgetKind::ImageSlideshow {
            paths: Vec::new(),
            slide_duration_secs: 5.0,
            transition_secs: 0.6,
            shuffle: false,
        },
        AddSourceCategory::VideoMedia => WidgetKind::VideoWidget {
            path: String::new(),
            loop_video: true,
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
        AddSourceCategory::ColorShape => WidgetKind::ShapeWidget {
            fill_color: "#18181C".into(),
            gradient_end_color: "#3B82F6".into(),
            use_gradient: true,
            corner_radius: 8.0,
            border_color: "#3B82F6".into(),
            border_width: 1.5,
        },
        AddSourceCategory::Text => WidgetKind::TextLabel {
            text: "LIVE NOW".into(),
            font_size: 36.0,
            color: "#EAEAEF".into(),
            pill_backdrop: true,
            bg_opacity: 0.78,
        },
        AddSourceCategory::BrowserSource => WidgetKind::BrowserSourceWidget {
            url: String::new(),
            css_note: String::new(),
            width_px: 600,
            height_px: 360,
            muted: false,
        },
        AddSourceCategory::YouTubePlayer => WidgetKind::YouTubeWidget {
            url: String::new(),
            title: String::new(),
            queue: Vec::new(),
            playing: false,
            volume: 0.75,
            vod_exclude: true,
            audio_only_card: true,
            allow_chat_sr: false,
        },
        AddSourceCategory::LiveChat => WidgetKind::default_chat_box(12, 24.0, true),
        AddSourceCategory::AlertBox => WidgetKind::default_alert_box(),
        AddSourceCategory::StreamPet => WidgetKind::PetWidget {
            species: OverlayPetSpecies::MiniOx,
            style: OverlayPetStyle::PixelArt,
            show_speech_bubble: true,
            show_stats_bar: true,
            accessory: PetAccessory::None,
            custom_image_path: String::new(),
        },
        AddSourceCategory::GoalBar => WidgetKind::default_goal_bar("Follower Goal", 18, 50, "#3B82F6"),
        AddSourceCategory::CounterStreak => WidgetKind::CounterWidget {
            mode: CounterMode::DaysWithoutOff,
            label: "DAYS WITHOUT OFF".into(),
            prefix: String::new(),
            value: 1,
            secondary_value: 0,
            step: 1,
            start_date: String::new(),
            chat_command: "!streak".into(),
            accent_color: "#3B82F6".into(),
        },
        AddSourceCategory::CountdownSubathon => WidgetKind::CountdownWidget {
            mode: CountdownMode::Countdown,
            label: "STARTING SOON".into(),
            remaining_secs: 300.0,
            initial_secs: 300.0,
            running: false,
            end_message: "STARTING NOW!".into(),
            secs_per_sub: 60,
            secs_per_euro: 30,
            accent_color: "#3B82F6".into(),
        },
        AddSourceCategory::LivePoll => WidgetKind::PollWidget {
            title: "LIVE POLL".into(),
            accent_color: "#3B82F6".into(),
        },
        AddSourceCategory::PrivacyMask => WidgetKind::PrivacyMask {
            mode: PrivacyMaskMode::Blur,
            preset: PrivacyPreset::ValorantMinimap,
        },
        AddSourceCategory::IrlMap => WidgetKind::IrlMapWidget {
            show_trail: true,
            show_speed: true,
            show_city: true,
            use_osm_tiles: true,
            zoom_level: 13,
            accent_color: "#3B82F6".into(),
        },
        AddSourceCategory::HeartRate | AddSourceCategory::RecentlyExisting => {
            WidgetKind::HeartRateWidget {
                show_sparkline: true,
                show_label: true,
                label: "BPM".into(),
                warn_bpm: 105,
                high_bpm: 130,
                accent_color: "#FF3B6B".into(),
            }
        }
        AddSourceCategory::InstantReplay => WidgetKind::ReplayWidget {
            duration_secs: 12.0,
            speed: 0.5,
            show_badge: true,
            accent_color: "#3B82F6".into(),
        },
        AddSourceCategory::AudioVisualizer => WidgetKind::AudioVisualizerWidget {
            source: "mic".into(),
            bar_count: 18,
            accent_color: "#3B82F6".into(),
            mirror_bars: true,
        },
        AddSourceCategory::ChatMiniGame => WidgetKind::MiniGameWidget {
            preferred_game: "race".into(),
            accent_color: "#3B82F6".into(),
        },
    }
}

fn render_reuse_grid(
    ui: &mut egui::Ui,
    items: &[(String, OverlayWidget)],
    make_visible: bool,
) -> Option<OverlayWidget> {
    let p = palette();
    let mut picked: Option<OverlayWidget> = None;
    if items.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("No existing sources configured yet.").size(12.5).color(p.text_muted));
            ui.label(RichText::new("Pick any source category on the left to add your first layer.").size(11.5).color(p.text_dim));
        });
        return None;
    }

    let gap = 8.0;
    let cols = 3usize;
    let card_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let card_h = 92.0;

    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (scene_name, w) in row {
                let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                let hov = resp.hovered();
                let painter = ui.painter();
                painter.rect_filled(rect, p.card_radius, if hov { p.bg_hover } else { p.bg_surface });
                painter.rect_stroke(
                    rect,
                    p.card_radius,
                    Stroke::new(1.0_f32, if hov { p.accent } else { p.border }),
                    StrokeKind::Inside,
                );

                // Mini procedural 16:9 thumbnail box inside top of card
                let thumb = Rect::from_min_max(
                    pos2(rect.left() + 8.0, rect.top() + 8.0),
                    pos2(rect.right() - 8.0, rect.top() + 48.0),
                );
                painter.rect_filled(thumb, CornerRadius::same(3), p.bg_base);
                painter.rect_stroke(thumb, CornerRadius::same(3), Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
                painter.text(
                    thumb.center(),
                    Align2::CENTER_CENTER,
                    w.kind.badge_name(),
                    egui::FontId::monospace(9.5),
                    if hov { p.accent_hover } else { p.text_muted },
                );

                painter.text(
                    pos2(rect.left() + 8.0, rect.bottom() - 26.0),
                    Align2::LEFT_CENTER,
                    w.name.chars().take(18).collect::<String>(),
                    bold_font(12.0),
                    p.text_primary,
                );
                painter.text(
                    pos2(rect.left() + 8.0, rect.bottom() - 11.0),
                    Align2::LEFT_CENTER,
                    format!("from {scene_name}"),
                    egui::FontId::proportional(10.0),
                    p.text_dim,
                );

                if resp.clicked() {
                    let mut cloned = w.clone();
                    cloned.visible = make_visible;
                    picked = Some(cloned);
                }
            }
        });
        ui.add_space(gap);
    }
    picked
}

pub fn show(app: &mut StreamOxApp, ctx: &egui::Context) {
    if !app.add_source_modal.open {
        return;
    }

    let p = palette();
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let modal_w = 780.0_f32.min(screen.width() - 32.0);
    let modal_h = 520.0_f32.min(screen.height() - 32.0);

    let mut close_now = false;
    let mut add_new_kind: Option<(WidgetKind, String, bool)> = None;
    let mut reuse_widget: Option<OverlayWidget> = None;

    let frame = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(p.border_w, p.border))
        .corner_radius(p.card_radius)
        .inner_margin(Margin::ZERO);

    let modal = egui::Modal::new(egui::Id::new("pro_add_source_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(modal_w, modal_h));
            ui.set_max_size(vec2(modal_w, modal_h));

            // Header bar (42px)
            egui::Frame::new()
                .fill(p.bg_elevated)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(modal_w - 32.0);
                    ui.horizontal(|ui| {
                        ui.label(bold(tr(lang, "add_source"), 14.5, p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button_tinted(ui, Icon::CloseX, 24.0, p.text_muted, LIVE_RED, "Close").clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            let hdr_y = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), hdr_y, Stroke::new(1.0_f32, p.border));

            // 2-Column Body
            let body_h = (modal_h - 44.0).max(260.0);
            let left_w = 236.0;
            let right_w = (modal_w - left_w - 1.0).max(280.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // Left Sidebar: Search + Categorized Source List
                ui.allocate_ui_with_layout(vec2(left_w, body_h), Layout::top_down(Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(rail_bg(&p))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_size(vec2(left_w - 20.0, body_h - 20.0));
                            ui.add(
                                egui::TextEdit::singleline(&mut app.add_source_modal.search)
                                    .hint_text(tr(lang, "search_sources"))
                                    .desired_width(left_w - 24.0),
                            );
                            ui.add_space(8.0);
                            let q = app.add_source_modal.search.trim().to_lowercase();

                            egui::ScrollArea::vertical()
                                .id_salt("add_src_left_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;

                                    // Highlighted top item: Recently Added / Existing
                                    let is_yami = p.preset == streamox_core::AppThemePreset::Old;
                                    if q.is_empty() || "recently existing reuse".contains(&q) || tr(lang, "recently_existing").to_lowercase().contains(&q) {
                                        let sel = app.add_source_modal.selected == AddSourceCategory::RecentlyExisting;
                                        let row_w = ui.available_width();
                                        let (r, resp) = ui.allocate_exact_size(vec2(row_w, 28.0), Sense::click());
                                        if sel {
                                            if is_yami {
                                                ui.painter().rect_filled(r, p.ctrl_radius, p.accent);
                                            } else {
                                                ui.painter().rect_filled(r, p.ctrl_radius, active_neutral_bg(&p));
                                                ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 5.0), vec2(2.0, r.height() - 10.0)), CornerRadius::ZERO, p.accent);
                                            }
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(r, p.ctrl_radius, p.bg_hover);
                                        }
                                        let fg_sel = if is_yami { Color32::WHITE } else { p.text_primary };
                                        let ic_sel = if is_yami { Color32::WHITE } else { p.accent_hover };
                                        icons::paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(14.0, 14.0)), Icon::Duplicate, if sel { ic_sel } else { p.text_muted });
                                        ui.painter().text(
                                            pos2(r.left() + 26.0, r.center().y),
                                            Align2::LEFT_CENTER,
                                            tr(lang, "recently_existing"),
                                            bold_font(11.5),
                                            if sel { fg_sel } else if resp.hovered() { p.text_primary } else { p.text_muted },
                                        );
                                        if resp.clicked() {
                                            app.add_source_modal.selected = AddSourceCategory::RecentlyExisting;
                                        }
                                        ui.add_space(6.0);
                                    }

                                    for (sec_name, cats) in AddSourceCategory::sections() {
                                        let sec_key = match *sec_name {
                                            "CAPTURE" => "cat_capture",
                                            "AUDIO" => "cat_audio",
                                            "MEDIA & LAYOUT" => "cat_media_layout",
                                            _ => "cat_streamox_native",
                                        };
                                        let sec_loc = tr(lang, sec_key);
                                        let matched: Vec<AddSourceCategory> = cats
                                            .iter()
                                            .copied()
                                            .filter(|c| {
                                                q.is_empty()
                                                    || c.localized_label(lang).to_lowercase().contains(&q)
                                                    || c.label().to_lowercase().contains(&q)
                                                    || sec_loc.to_lowercase().contains(&q)
                                                    || sec_name.to_lowercase().contains(&q)
                                            })
                                            .collect();
                                        if matched.is_empty() {
                                            continue;
                                        }
                                        ui.label(bold(sec_loc, 9.5, p.text_dim));
                                        for cat in matched {
                                            let sel = app.add_source_modal.selected == cat;
                                            let row_w = ui.available_width();
                                            let (r, resp) = ui.allocate_exact_size(vec2(row_w, 25.0), Sense::click());
                                            if sel {
                                                if is_yami {
                                                    ui.painter().rect_filled(r, p.ctrl_radius, p.accent);
                                                } else {
                                                    ui.painter().rect_filled(r, p.ctrl_radius, active_neutral_bg(&p));
                                                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 5.0), vec2(2.0, r.height() - 10.0)), CornerRadius::ZERO, p.accent);
                                                }
                                            } else if resp.hovered() {
                                                ui.painter().rect_filled(r, p.ctrl_radius, p.bg_hover);
                                            }
                                            let ic_col = if sel { if is_yami { Color32::WHITE } else { p.accent_hover } } else { p.text_muted };
                                            let tx_col = if sel { if is_yami { Color32::WHITE } else { p.text_primary } } else if resp.hovered() { p.text_primary } else { p.text_muted };
                                            icons::paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 13.0, r.center().y), vec2(13.0, 13.0)), cat.icon(), ic_col);
                                            let cat_lbl = cat.localized_label(lang);
                                            ui.painter().text(
                                                pos2(r.left() + 25.0, r.center().y),
                                                Align2::LEFT_CENTER,
                                                cat_lbl,
                                                egui::FontId::proportional(12.0),
                                                tx_col,
                                            );
                                            if resp.clicked() {
                                                app.add_source_modal.selected = cat;
                                                app.add_source_modal.name_buf = cat_lbl.to_string();
                                            }
                                        }
                                        ui.add_space(6.0);
                                    }
                                });
                        });
                });

                // Vertical 1px divider
                let dx = ui.cursor().left();
                ui.painter().vline(dx, hdr_y..=(hdr_y + body_h), Stroke::new(1.0_f32, p.border));

                // Right Pane
                ui.allocate_ui_with_layout(vec2(right_w, body_h), Layout::top_down(Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(p.bg_elevated)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_size(vec2(right_w - 32.0, body_h - 32.0));
                            let sel = app.add_source_modal.selected;
                            let all_reusable = app.scenes.all_reusable_sources();

                            let sel_lbl = sel.localized_label(lang);
                            ui.horizontal(|ui| {
                                ui.label(bold(sel_lbl, 15.0, p.text_primary));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.checkbox(&mut app.add_source_modal.make_visible, tr(lang, "make_source_visible"));
                                });
                            });
                            ui.label(RichText::new(sel.description()).size(12.0).color(p.text_muted));
                            ui.add_space(10.0);

                            egui::ScrollArea::vertical()
                                .id_salt("add_src_right_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if sel == AddSourceCategory::RecentlyExisting {
                                        if let Some(w) = render_reuse_grid(ui, &all_reusable, app.add_source_modal.make_visible) {
                                            reuse_widget = Some(w);
                                        }
                                        ui.add_space(12.0);
                                        ui.horizontal(|ui| {
                                            if let Some((_, first_w)) = all_reusable.first() {
                                                if cta_button(ui, tr(lang, "add_existing"), ACCENT, ACCENT_TEXT, vec2(128.0, 28.0)).clicked() {
                                                    let mut cloned = first_w.clone();
                                                    cloned.visible = app.add_source_modal.make_visible;
                                                    reuse_widget = Some(cloned);
                                                }
                                            }
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ghost_button(ui, tr(lang, "close"), false).clicked() {
                                                    close_now = true;
                                                }
                                            });
                                        });
                                    } else {
                                        // Crisp procedural preview card
                                        let prev_w = ui.available_width();
                                        let (pr, _) = ui.allocate_exact_size(vec2(prev_w, 108.0), Sense::hover());
                                        ui.painter().rect_filled(pr, p.card_radius, p.bg_base);
                                        ui.painter().rect_stroke(pr, p.card_radius, Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
                                        icons::paint_icon(
                                            ui.painter(),
                                            Rect::from_center_size(pos2(pr.center().x, pr.center().y - 12.0), vec2(26.0, 26.0)),
                                            sel.icon(),
                                            p.accent_hover,
                                        );
                                        ui.painter().text(
                                            pos2(pr.center().x, pr.center().y + 18.0),
                                            Align2::CENTER_CENTER,
                                            sel_lbl,
                                            bold_font(12.5),
                                            p.text_primary,
                                        );

                                        ui.add_space(12.0);
                                        ui.label(RichText::new(tr(lang, "source_name")).size(11.5).color(p.text_muted));
                                        if app.add_source_modal.name_buf.is_empty() {
                                            app.add_source_modal.name_buf = sel_lbl.to_string();
                                        }
                                        ui.add(
                                            egui::TextEdit::singleline(&mut app.add_source_modal.name_buf)
                                                .desired_width(ui.available_width()),
                                        );

                                        // Quick setup controls for Capture / Nested Scene
                                        let mut cycle_blocked = false;
                                        match sel {
                                            AddSourceCategory::DisplayCapture => {
                                                ui.add_space(8.0);
                                                let mons = app.monitors.clone();
                                                let cur_lbl = app.monitor_label(app.add_source_modal.display_index);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Monitor").size(12.0).color(p.text_muted));
                                                    egui::ComboBox::from_id_salt("add_src_mon")
                                                        .selected_text(cur_lbl)
                                                        .width(290.0)
                                                        .show_ui(ui, |ui| {
                                                            for m in &mons {
                                                                if ui
                                                                    .selectable_value(
                                                                        &mut app.add_source_modal.display_index,
                                                                        m.index,
                                                                        m.display_label(),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    app.add_source_modal.name_buf =
                                                                        format!("Monitor {}", m.index + 1);
                                                                }
                                                            }
                                                        });
                                                    if icons::icon_button(ui, Icon::Refresh, 24.0, false, "Refresh monitors").clicked() {
                                                        app.refresh_visible_windows();
                                                    }
                                                });
                                            }
                                            AddSourceCategory::WindowCapture | AddSourceCategory::AppAudio => {
                                                ui.add_space(8.0);
                                                ui.horizontal(|ui| {
                                                    let cur = app
                                                        .visible_windows
                                                        .get(app.add_source_modal.selected_window_idx)
                                                        .map(|w| w.display_label())
                                                        .unwrap_or_else(|| "Select running window...".into());
                                                    egui::ComboBox::from_id_salt("add_src_win")
                                                        .selected_text(cur)
                                                        .width(340.0)
                                                        .show_ui(ui, |ui| {
                                                            let wins = app.visible_windows.clone();
                                                            for (i, w) in wins.iter().enumerate() {
                                                                let lbl = w.display_label();
                                                                if ui.selectable_label(app.add_source_modal.selected_window_idx == i, lbl).clicked() {
                                                                    app.add_source_modal.selected_window_idx = i;
                                                                    app.add_source_modal.name_buf = w.exe_name.trim_end_matches(".exe").to_string();
                                                                }
                                                            }
                                                        });
                                                    if icons::icon_button(ui, Icon::Refresh, 24.0, false, "Refresh windows").clicked() {
                                                        app.refresh_visible_windows();
                                                    }
                                                });
                                            }
                                            AddSourceCategory::PhoneCamera => {
                                                ui.add_space(8.0);
                                                let lan_ip = streamox_engine::detect_lan_ip();
                                                let port = streamox_engine::DEFAULT_PHONE_CAM_PORT;
                                                let payload = streamox_engine::format_phone_cam_qr_payload(&lan_ip, port);
                                                ui.horizontal(|ui| {
                                                    crate::ui::remote_modal::paint_qr(ui, &payload, 108.0);
                                                    ui.add_space(8.0);
                                                    ui.vertical(|ui| {
                                                        ui.label(bold(tr(lang, "phone_cam_scan_hint"), 11.5, p.text_primary));
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new(format!("{lan_ip}:{port}"))
                                                                .monospace()
                                                                .size(12.0)
                                                                .color(p.accent_hover),
                                                        );
                                                        ui.add_space(3.0);
                                                        ui.label(
                                                            RichText::new("Zero idle RAM — port only opens when Phone Camera is visible on a scene.")
                                                                .size(10.5)
                                                                .color(p.text_dim),
                                                        );
                                                    });
                                                });
                                            }
                                            AddSourceCategory::NestedScene => {
                                                ui.add_space(8.0);
                                                let active_id = app.scenes.active_scene_id.clone();
                                                let scenes_meta: Vec<(String, String, bool)> = app
                                                    .scenes
                                                    .scenes
                                                    .iter()
                                                    .map(|s| (s.id.clone(), s.name.clone(), app.scenes.would_create_cycle(&active_id, &s.id)))
                                                    .collect();
                                                if app.add_source_modal.nested_target_id.is_empty() {
                                                    if let Some((sid, _, false)) = scenes_meta.iter().find(|(_, _, cyc)| !cyc) {
                                                        app.add_source_modal.nested_target_id = sid.clone();
                                                    }
                                                }
                                                let cur_name = scenes_meta
                                                    .iter()
                                                    .find(|(id, _, _)| *id == app.add_source_modal.nested_target_id)
                                                    .map(|(_, n, _)| n.clone())
                                                    .unwrap_or_else(|| "Select scene to embed...".into());
                                                egui::ComboBox::from_id_salt("add_src_nested")
                                                    .selected_text(cur_name)
                                                    .width(340.0)
                                                    .show_ui(ui, |ui| {
                                                        for (sid, sname, cyc) in &scenes_meta {
                                                            let lbl = if *cyc {
                                                                format!("{sname} (cycle blocked)")
                                                            } else {
                                                                sname.clone()
                                                            };
                                                            ui.add_enabled_ui(!*cyc, |ui| {
                                                                if ui.selectable_label(app.add_source_modal.nested_target_id == *sid, lbl).clicked() {
                                                                    app.add_source_modal.nested_target_id = sid.clone();
                                                                    app.add_source_modal.name_buf = format!("Scene: {sname}");
                                                                }
                                                            });
                                                        }
                                                    });
                                                if app.add_source_modal.nested_target_id.is_empty()
                                                    || app.scenes.would_create_cycle(&active_id, &app.add_source_modal.nested_target_id)
                                                {
                                                    cycle_blocked = true;
                                                    ui.label(RichText::new("Select another scene (circular nesting is automatically prevented).").size(11.0).color(AMBER));
                                                }
                                            }
                                            _ => {}
                                        }

                                        ui.add_space(14.0);
                                        ui.horizontal(|ui| {
                                            ui.add_enabled_ui(!cycle_blocked, |ui| {
                                                if cta_button(ui, tr(lang, "add_to_scene"), ACCENT, ACCENT_TEXT, vec2(144.0, 30.0)).clicked() {
                                                    let kind = build_widget_kind(app, sel);
                                                    add_new_kind = Some((
                                                        kind,
                                                        app.add_source_modal.name_buf.trim().to_string(),
                                                        app.add_source_modal.make_visible,
                                                    ));
                                                }
                                            });
                                            if ghost_button(ui, tr(lang, "settings_cancel"), false).clicked() {
                                                close_now = true;
                                            }
                                        });

                                        // Matching "Add Existing" reuse grid right below!
                                        let matching: Vec<(String, OverlayWidget)> = all_reusable
                                            .into_iter()
                                            .filter(|(_, w)| sel.matches_badge(w.kind.badge_name()))
                                            .collect();
                                        if !matching.is_empty() {
                                            ui.add_space(16.0);
                                            section_label(ui, "OR ADD EXISTING");
                                            ui.add_space(6.0);
                                            if let Some(w) = render_reuse_grid(ui, &matching, app.add_source_modal.make_visible) {
                                                reuse_widget = Some(w);
                                            }
                                        }
                                    }
                                });
                        });
                });
            });
        });

    if let Some((kind, custom_name, visible)) = add_new_kind {
        if app.scenes.is_empty() {
            app.scenes.add_scene("Scene 1");
        }
        app.push_scene_undo();
        if let Some(scene) = app.scenes.active_scene_mut() {
            let id = scene.add_widget(kind.clone());
            if let Some(w) = scene.find_widget_mut(&id) {
                if !custom_name.is_empty() {
                    w.name = custom_name;
                }
                w.visible = visible;
            }
            app.editor.selected_widget_id = Some(id);
            app.editor.edit_mode = true;
            app.editor.dirty = true;
            app.sidebar_tab = SidebarTab::Inspect;
        }
        // Sync audio sources & capture settings straight into Audio Mixer and live preview when added!
        match kind {
            WidgetKind::AppAudioSource { .. } => {
                app.sync_scene_audio_channels();
                app.sync_preview_target();
                app.notify_per_app_audio();
            }
            WidgetKind::GameCapture { capture_audio, .. } => {
                app.sync_scene_audio_channels();
                app.sync_preview_target();
                if capture_audio {
                    app.notify_per_app_audio();
                }
            }
            WidgetKind::DisplayCapture { monitor_index, .. } => {
                app.config.capture_monitor = monitor_index;
                if let Some(sc) = app.scenes.active_scene_mut() {
                    sc.source_binding = streamox_overlay::SceneSourceBinding::Display { monitor_index };
                }
                app.apply_active_scene_source();
            }
            _ => {}
        }
        app.save_scenes_quiet();
        app.add_source_modal.open = false;
    } else if let Some(mut cloned) = reuse_widget {
        if app.scenes.is_empty() {
            app.scenes.add_scene("Scene 1");
        }
        app.push_scene_undo();
        if let Some(scene) = app.scenes.active_scene_mut() {
            let new_id = format!("reuse-{}-{}", scene.widgets.len() + 1, cloned.id);
            cloned.id = new_id.clone();
            scene.widgets.push(cloned);
            app.editor.selected_widget_id = Some(new_id);
            app.editor.edit_mode = true;
            app.editor.dirty = true;
            app.sidebar_tab = SidebarTab::Inspect;
        }
        app.save_scenes_quiet();
        app.add_source_modal.open = false;
    } else if close_now || modal.should_close() {
        app.add_source_modal.open = false;
    }
}
