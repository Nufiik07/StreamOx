// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

enum AppLang { en, sk, cz }

extension AppLangExt on AppLang {
  String get code => name.toUpperCase();
  String get label => switch (this) {
        AppLang.en => 'English',
        AppLang.sk => 'Slovenčina',
        AppLang.cz => 'Čeština',
      };
}

String trMob(AppLang lang, String key) {
  const dict = <String, List<String>>{
    'home': ['Home', 'Domov', 'Domů'],
    'deck': ['Deck', 'Pult', 'Pult'],
    'irl': ['IRL', 'IRL', 'IRL'],
    'chat': ['Chat', 'Chat', 'Chat'],
    'settings': ['Settings', 'Nastavenia', 'Nastavení'],
    'hold_go_live': [
      'HOLD 2s TO GO LIVE',
      'PODRŽ 2s PRE SPUSTENIE',
      'PODRŽ 2s PRO SPUŠTĚNÍ',
    ],
    'hold_end_live': [
      'HOLD 2s TO END STREAM',
      'PODRŽ 2s PRE UKONČENIE',
      'PODRŽ 2s PRO UKONČENÍ',
    ],
    'panic_shield': ['PANIC SHIELD', 'PANIC ŠTÍT', 'PANIC ŠTÍT'],
    'no_day_off': ['No Day Off Streak', 'Séria No Day Off', 'Série No Day Off'],
  };
  final idx = switch (lang) { AppLang.en => 0, AppLang.sk => 1, AppLang.cz => 2 };
  return dict[key]?[idx] ?? key;
}

class PcConnectionProfile {
  final String host;
  final int port;
  final String pin;
  final bool useHttps;

  const PcConnectionProfile({
    required this.host,
    required this.port,
    required this.pin,
    this.useHttps = false,
  });

  String get httpBase => '${useHttps ? "https" : "http"}://$host:$port';
  String get wsUrl =>
      '${useHttps ? "wss" : "ws"}://$host:$port/ws?token=${Uri.encodeComponent(pin)}';

  bool get isValid => host.trim().isNotEmpty && pin.trim().isNotEmpty && port > 0;

  /// Parses a StreamOx Desktop QR URL like `http://192.168.1.42:8787/?token=AB12CD`
  /// or `https://xyz.trycloudflare.com/?token=AB12CD`.
  static PcConnectionProfile? parseQrUrl(String raw) {
    final uri = Uri.tryParse(raw.trim());
    if (uri == null || uri.host.isEmpty) return null;
    final token = uri.queryParameters['token'] ?? '';
    if (token.isEmpty) return null;
    final https = uri.scheme == 'https' || uri.scheme == 'wss';
    final port = uri.hasPort ? uri.port : (https ? 443 : 8787);
    return PcConnectionProfile(
      host: uri.host,
      port: port,
      pin: token.trim(),
      useHttps: https,
    );
  }
}

class StreakInfo {
  final int currentStreakDays;
  final int longestStreakDays;
  final int dailyGoalMinutes;
  final double minutesStreamedToday;
  final bool completedToday;
  final int secondsUntilMidnight;
  final String reminderTime;
  final int freezeTokens;
  final double progressPct;

  const StreakInfo({
    this.currentStreakDays = 0,
    this.longestStreakDays = 0,
    this.dailyGoalMinutes = 30,
    this.minutesStreamedToday = 0,
    this.completedToday = false,
    this.secondsUntilMidnight = 0,
    this.reminderTime = '19:00',
    this.freezeTokens = 1,
    this.progressPct = 0,
  });

  factory StreakInfo.fromJson(Map<String, dynamic> j) => StreakInfo(
        currentStreakDays: (j['current_streak_days'] as num?)?.toInt() ?? 0,
        longestStreakDays: (j['longest_streak_days'] as num?)?.toInt() ?? 0,
        dailyGoalMinutes: (j['daily_goal_minutes'] as num?)?.toInt() ?? 30,
        minutesStreamedToday:
            (j['minutes_streamed_today'] as num?)?.toDouble() ?? 0,
        completedToday: (j['completed_today'] as bool?) ?? false,
        secondsUntilMidnight:
            (j['seconds_until_midnight'] as num?)?.toInt() ?? 0,
        reminderTime: (j['reminder_time'] as String?) ?? '19:00',
        freezeTokens: (j['streak_freeze_tokens'] as num?)?.toInt() ?? 0,
        progressPct: (j['progress_pct'] as num?)?.toDouble() ?? 0,
      );
}

class SceneItem {
  final String id;
  final String name;
  final String? hotkey;
  const SceneItem({required this.id, required this.name, this.hotkey});

  factory SceneItem.fromJson(Map<String, dynamic> j) => SceneItem(
        id: (j['id'] as String?) ?? '',
        name: (j['name'] as String?) ?? '',
        hotkey: j['hotkey'] as String?,
      );
}

class SoundClipItem {
  final String id;
  final String name;
  const SoundClipItem({required this.id, required this.name});

  factory SoundClipItem.fromJson(Map<String, dynamic> j) => SoundClipItem(
        id: (j['id'] as String?) ?? '',
        name: (j['name'] as String?) ?? '',
      );
}

class MacroItem {
  final String id;
  final String name;
  const MacroItem({required this.id, required this.name});

  factory MacroItem.fromJson(Map<String, dynamic> j) => MacroItem(
        id: (j['id'] as String?) ?? '',
        name: (j['name'] as String?) ?? '',
      );
}

class AudioStripItem {
  final String id;
  final String label;
  final double gainPct;
  final bool muted;
  final bool vodTrack;
  const AudioStripItem({
    required this.id,
    required this.label,
    required this.gainPct,
    required this.muted,
    required this.vodTrack,
  });

  factory AudioStripItem.fromJson(Map<String, dynamic> j) => AudioStripItem(
        id: (j['id'] as String?) ?? '',
        label: (j['label'] as String?) ?? '',
        gainPct: (j['gain_pct'] as num?)?.toDouble() ?? 100,
        muted: (j['muted'] as bool?) ?? false,
        vodTrack: (j['vod_track'] as bool?) ?? true,
      );
}

class ChatEntry {
  final String id;
  final String userId;
  final String user;
  final String? color;
  final String platform;
  final String text;
  final String timestampHm;
  final bool deleted;

  const ChatEntry({
    required this.id,
    required this.userId,
    required this.user,
    this.color,
    required this.platform,
    required this.text,
    required this.timestampHm,
    this.deleted = false,
  });

  factory ChatEntry.fromJson(Map<String, dynamic> j) => ChatEntry(
        id: (j['id'] as String?) ?? '',
        userId: (j['user_id'] as String?) ?? '',
        user: (j['user'] as String?) ?? '',
        color: j['color'] as String?,
        platform: (j['platform'] as String?) ?? 'twitch',
        text: (j['text'] as String?) ?? '',
        timestampHm: (j['timestamp_hm'] as String?) ?? '',
        deleted: (j['deleted'] as bool?) ?? false,
      );
}

class RemoteSnapshot {
  final String stateLabel;
  final bool isLive;
  final bool isRecording;
  final int uptimeSecs;
  final double fps;
  final double bitrateKbps;
  final int droppedFrames;
  final bool micMuted;
  final bool brbActive;
  final bool panicActive;
  final bool mapHidden;
  final bool sleepModeActive;
  final bool ffmpegOk;
  final bool micSignalOk;
  final List<String> configuredPlatforms;
  final String activeSceneId;
  final String activeCategory;
  final String streamTitle;
  final int heartRateBpm;
  final bool irlConnected;
  final double irlBitrateKbps;
  final int irlSignalQuality;
  final bool irlFallbackActive;
  final bool irlAutoSwitch;
  final String activeMiniGame;
  final bool replayActive;
  final StreakInfo streak;
  final List<SceneItem> scenes;
  final List<SoundClipItem> soundClips;
  final List<MacroItem> macros;
  final List<AudioStripItem> audioStrips;
  final List<ChatEntry> recentChat;

  const RemoteSnapshot({
    this.stateLabel = 'OFFLINE',
    this.isLive = false,
    this.isRecording = false,
    this.uptimeSecs = 0,
    this.fps = 0,
    this.bitrateKbps = 0,
    this.droppedFrames = 0,
    this.micMuted = false,
    this.brbActive = false,
    this.panicActive = false,
    this.mapHidden = false,
    this.sleepModeActive = false,
    this.ffmpegOk = false,
    this.micSignalOk = false,
    this.configuredPlatforms = const [],
    this.activeSceneId = '',
    this.activeCategory = '',
    this.streamTitle = '',
    this.heartRateBpm = 0,
    this.irlConnected = false,
    this.irlBitrateKbps = 0,
    this.irlSignalQuality = 0,
    this.irlFallbackActive = false,
    this.irlAutoSwitch = true,
    this.activeMiniGame = 'Off',
    this.replayActive = false,
    this.streak = const StreakInfo(),
    this.scenes = const [],
    this.soundClips = const [],
    this.macros = const [],
    this.audioStrips = const [],
    this.recentChat = const [],
  });

  factory RemoteSnapshot.fromJson(Map<String, dynamic> j) => RemoteSnapshot(
        stateLabel: (j['state_label'] as String?) ?? 'OFFLINE',
        isLive: (j['is_live'] as bool?) ?? false,
        isRecording: (j['is_recording'] as bool?) ?? false,
        uptimeSecs: (j['uptime_secs'] as num?)?.toInt() ?? 0,
        fps: (j['fps'] as num?)?.toDouble() ?? 0,
        bitrateKbps: (j['bitrate_kbps'] as num?)?.toDouble() ?? 0,
        droppedFrames: (j['dropped_frames'] as num?)?.toInt() ?? 0,
        micMuted: (j['mic_muted'] as bool?) ?? false,
        brbActive: (j['brb_active'] as bool?) ?? false,
        panicActive: (j['panic_active'] as bool?) ?? false,
        mapHidden: (j['map_hidden'] as bool?) ?? false,
        sleepModeActive: (j['sleep_mode_active'] as bool?) ?? false,
        ffmpegOk: (j['ffmpeg_ok'] as bool?) ?? false,
        micSignalOk: (j['mic_signal_ok'] as bool?) ?? false,
        configuredPlatforms: ((j['configured_platforms'] as List?) ?? [])
            .map((e) => e.toString())
            .toList(),
        activeSceneId: (j['active_scene_id'] as String?) ?? '',
        activeCategory: (j['active_category'] as String?) ?? '',
        streamTitle: (j['stream_title'] as String?) ?? '',
        heartRateBpm: (j['heart_rate_bpm'] as num?)?.toInt() ?? 0,
        irlConnected: (j['irl_connected'] as bool?) ?? false,
        irlBitrateKbps: (j['irl_bitrate_kbps'] as num?)?.toDouble() ?? 0,
        irlSignalQuality: (j['irl_signal_quality'] as num?)?.toInt() ?? 0,
        irlFallbackActive: (j['irl_fallback_active'] as bool?) ?? false,
        irlAutoSwitch: (j['irl_auto_switch'] as bool?) ?? true,
        activeMiniGame: (j['active_minigame'] as String?) ?? 'Off',
        replayActive: (j['replay_active'] as bool?) ?? false,
        streak: j['streak'] is Map<String, dynamic>
            ? StreakInfo.fromJson(j['streak'] as Map<String, dynamic>)
            : const StreakInfo(),
        scenes: ((j['scenes'] as List?) ?? [])
            .whereType<Map<String, dynamic>>()
            .map(SceneItem.fromJson)
            .toList(),
        soundClips: ((j['sound_clips'] as List?) ?? [])
            .whereType<Map<String, dynamic>>()
            .map(SoundClipItem.fromJson)
            .toList(),
        macros: ((j['macros'] as List?) ?? [])
            .whereType<Map<String, dynamic>>()
            .map(MacroItem.fromJson)
            .toList(),
        audioStrips: ((j['audio_strips'] as List?) ?? [])
            .whereType<Map<String, dynamic>>()
            .map(AudioStripItem.fromJson)
            .toList(),
        recentChat: ((j['recent_chat'] as List?) ?? [])
            .whereType<Map<String, dynamic>>()
            .map(ChatEntry.fromJson)
            .toList(),
      );
}
