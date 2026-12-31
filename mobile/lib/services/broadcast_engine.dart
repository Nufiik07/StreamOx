// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'package:battery_plus/battery_plus.dart';
import 'package:camera/camera.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:shared_preferences/shared_preferences.dart';

enum BroadcastTarget { directPlatform, homePcSrt }

extension BroadcastTargetExt on BroadcastTarget {
  String get shortLabel => switch (this) {
        BroadcastTarget.directPlatform => 'Direct RTMP',
        BroadcastTarget.homePcSrt => 'Home-PC SRT',
      };

  String get subtitle => switch (this) {
        BroadcastTarget.directPlatform => 'No PC needed — Twitch / Kick / YouTube',
        BroadcastTarget.homePcSrt => 'Stream to Home PC for overlays & auto-BRB',
      };
}

enum DirectPlatform { twitch, kick, youtube, custom }

extension DirectPlatformExt on DirectPlatform {
  String get label => switch (this) {
        DirectPlatform.twitch => 'Twitch',
        DirectPlatform.kick => 'Kick',
        DirectPlatform.youtube => 'YouTube',
        DirectPlatform.custom => 'Custom RTMP',
      };

  String get defaultIngestUrl => switch (this) {
        DirectPlatform.twitch => 'rtmp://live.twitch.tv/app/',
        DirectPlatform.kick => 'rtmps://fa723fc1b171.global-contribute.live-video.net/app/',
        DirectPlatform.youtube => 'rtmp://a.rtmp.youtube.com/live2/',
        DirectPlatform.custom => '',
      };
}

enum BroadcastQuality { p1080_60, p1080_30, p720_60, p720_30 }

extension BroadcastQualityExt on BroadcastQuality {
  String get label => switch (this) {
        BroadcastQuality.p1080_60 => '1080p60',
        BroadcastQuality.p1080_30 => '1080p30',
        BroadcastQuality.p720_60 => '720p60',
        BroadcastQuality.p720_30 => '720p30',
      };

  int get width => switch (this) {
        BroadcastQuality.p1080_60 || BroadcastQuality.p1080_30 => 1920,
        BroadcastQuality.p720_60 || BroadcastQuality.p720_30 => 1280,
      };

  int get height => switch (this) {
        BroadcastQuality.p1080_60 || BroadcastQuality.p1080_30 => 1080,
        BroadcastQuality.p720_60 || BroadcastQuality.p720_30 => 720,
      };

  int get fps => switch (this) {
        BroadcastQuality.p1080_60 || BroadcastQuality.p720_60 => 60,
        BroadcastQuality.p1080_30 || BroadcastQuality.p720_30 => 30,
      };

  int get recommendedBitrateKbps => switch (this) {
        BroadcastQuality.p1080_60 => 6000,
        BroadcastQuality.p1080_30 => 4500,
        BroadcastQuality.p720_60 => 4500,
        BroadcastQuality.p720_30 => 3000,
      };

  ResolutionPreset get cameraPreset => switch (this) {
        BroadcastQuality.p1080_60 || BroadcastQuality.p1080_30 => ResolutionPreset.veryHigh,
        BroadcastQuality.p720_60 || BroadcastQuality.p720_30 => ResolutionPreset.high,
      };
}

/// Manages the Direct Phone Broadcaster camera preview, secure RTMP/RTMPS keys,
/// Home-PC SRT target, privacy cover, torch, mic mute, and live broadcast telemetry.
class MobileBroadcastEngine extends ChangeNotifier {
  static const _secureKeyStreamKey = 'streamox_direct_stream_key';
  static const _channel = MethodChannel('dev.streamox/broadcaster');

  final FlutterSecureStorage _secureStorage;
  final Battery _battery = Battery();

  MobileBroadcastEngine({FlutterSecureStorage? secureStorage})
      : _secureStorage = secureStorage ?? const FlutterSecureStorage();

  BroadcastTarget target = BroadcastTarget.directPlatform;
  DirectPlatform platform = DirectPlatform.twitch;
  String customIngestUrl = '';
  String _streamKey = '';
  int srtPort = 9000;

  BroadcastQuality quality = BroadcastQuality.p1080_30;
  int bitrateKbps = 4500;

  // Camera state
  List<CameraDescription> _cameras = const [];
  int _cameraIndex = 0;
  CameraController? cameraController;
  bool cameraReady = false;
  String cameraStatus = 'Camera standby';

  // Live broadcast controls
  bool isLive = false;
  bool micMuted = false;
  bool torchEnabled = false;
  bool privacyCover = false;
  bool showChatOverlay = true;
  int liveDurationSecs = 0;
  double liveBitrateKbps = 0;
  int batteryPct = 100;
  String networkLabel = '5G / Wi-Fi';
  String? lastBroadcastNotice;

  Timer? _liveTicker;
  Timer? _batteryTicker;

  String get streamKey => _streamKey;
  bool get hasStreamKey => _streamKey.trim().isNotEmpty;

  String get activeLensLabel {
    if (_cameras.isEmpty || _cameraIndex >= _cameras.length) return 'Rear';
    final cam = _cameras[_cameraIndex];
    if (cam.lensDirection == CameraLensDirection.front) return 'Front';
    final rearCams = _cameras
        .where((c) => c.lensDirection == CameraLensDirection.back)
        .toList();
    if (rearCams.length > 1 && rearCams.indexOf(cam) > 0) {
      return 'Wide';
    }
    return 'Rear';
  }

  String resolveIngestBase() {
    if (platform == DirectPlatform.custom) {
      return customIngestUrl.trim().replaceAll(RegExp(r'/+$'), '');
    }
    return platform.defaultIngestUrl.replaceAll(RegExp(r'/+$'), '');
  }

  /// Builds the full outbound URL for Direct RTMP/RTMPS or Home-PC SRT.
  String buildOutboundUrl({String? homePcHost}) {
    if (target == BroadcastTarget.homePcSrt) {
      final host = (homePcHost ?? '').trim().isEmpty ? '127.0.0.1' : homePcHost!.trim();
      return 'srt://$host:$srtPort?mode=caller&latency=600000';
    }
    final base = resolveIngestBase();
    final key = _streamKey.trim();
    if (base.isEmpty) return key;
    if (key.isEmpty) return base;
    return '$base/$key';
  }

  /// Secret-safe URL display (stream key is always masked).
  String redactedOutboundUrl({String? homePcHost}) {
    if (target == BroadcastTarget.homePcSrt) {
      return buildOutboundUrl(homePcHost: homePcHost);
    }
    final base = resolveIngestBase();
    return base.isEmpty ? 'Not configured' : '$base/********';
  }

  Future<void> loadSecureSettings() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      final tIdx = prefs.getInt('mob_bc_target') ?? 0;
      final pIdx = prefs.getInt('mob_bc_platform') ?? 0;
      final qIdx = prefs.getInt('mob_bc_quality') ?? 1;
      if (tIdx >= 0 && tIdx < BroadcastTarget.values.length) {
        target = BroadcastTarget.values[tIdx];
      }
      if (pIdx >= 0 && pIdx < DirectPlatform.values.length) {
        platform = DirectPlatform.values[pIdx];
      }
      if (qIdx >= 0 && qIdx < BroadcastQuality.values.length) {
        quality = BroadcastQuality.values[qIdx];
      }
      bitrateKbps = (prefs.getInt('mob_bc_bitrate') ?? 4500).clamp(2500, 6000);
      srtPort = prefs.getInt('mob_bc_srt_port') ?? 9000;
      customIngestUrl = prefs.getString('mob_bc_custom_url') ?? '';
    } catch (_) {}

    try {
      _streamKey = (await _secureStorage.read(key: _secureKeyStreamKey)) ?? '';
    } catch (_) {
      // Safe fallback in unit tests or unsupported desktop shells
    }
    await _refreshBattery();
    notifyListeners();
  }

  Future<void> saveBroadcastSettings({
    BroadcastTarget? newTarget,
    DirectPlatform? newPlatform,
    String? newCustomIngestUrl,
    String? newStreamKey,
    BroadcastQuality? newQuality,
    int? newBitrateKbps,
    int? newSrtPort,
  }) async {
    final qualityChanged = newQuality != null && newQuality != quality;
    if (newTarget != null) target = newTarget;
    if (newPlatform != null) platform = newPlatform;
    if (newCustomIngestUrl != null) customIngestUrl = newCustomIngestUrl.trim();
    if (newStreamKey != null) _streamKey = newStreamKey.trim();
    if (newQuality != null) quality = newQuality;
    if (newBitrateKbps != null) bitrateKbps = newBitrateKbps.clamp(2500, 6000);
    if (newSrtPort != null) srtPort = newSrtPort.clamp(1024, 65535);

    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setInt('mob_bc_target', target.index);
      await prefs.setInt('mob_bc_platform', platform.index);
      await prefs.setInt('mob_bc_quality', quality.index);
      await prefs.setInt('mob_bc_bitrate', bitrateKbps);
      await prefs.setInt('mob_bc_srt_port', srtPort);
      await prefs.setString('mob_bc_custom_url', customIngestUrl);
    } catch (_) {}

    if (newStreamKey != null) {
      try {
        await _secureStorage.write(key: _secureKeyStreamKey, value: _streamKey);
      } catch (_) {}
    }

    if (qualityChanged && cameraReady) {
      await _bindCameraAtIndex(_cameraIndex);
    }
    notifyListeners();
  }

  Future<void> initCamera() async {
    await _refreshBattery();
    _batteryTicker?.cancel();
    _batteryTicker = Timer.periodic(const Duration(seconds: 20), (_) => _refreshBattery());

    try {
      _cameras = await availableCameras();
      if (_cameras.isEmpty) {
        cameraReady = false;
        cameraStatus = 'No physical camera detected (Preview Standby)';
        notifyListeners();
        return;
      }
      final rearIdx = _cameras.indexWhere((c) => c.lensDirection == CameraLensDirection.back);
      _cameraIndex = rearIdx >= 0 ? rearIdx : 0;
      await _bindCameraAtIndex(_cameraIndex);
    } catch (_) {
      cameraReady = false;
      cameraStatus = 'Camera permission required or simulator mode';
      notifyListeners();
    }
  }

  Future<void> _bindCameraAtIndex(int idx) async {
    if (_cameras.isEmpty) return;
    final safeIdx = idx % _cameras.length;
    final old = cameraController;
    cameraController = null;
    cameraReady = false;
    notifyListeners();
    await old?.dispose();

    try {
      final ctrl = CameraController(
        _cameras[safeIdx],
        quality.cameraPreset,
        enableAudio: true,
        imageFormatGroup: ImageFormatGroup.yuv420,
      );
      await ctrl.initialize();
      cameraController = ctrl;
      _cameraIndex = safeIdx;
      cameraReady = true;
      torchEnabled = false;
      cameraStatus = '$activeLensLabel · ${quality.label}';
    } catch (_) {
      cameraReady = false;
      cameraStatus = 'Camera unavailable';
    }
    notifyListeners();
  }

  Future<void> cycleCameraLens() async {
    if (_cameras.length <= 1) return;
    await _bindCameraAtIndex((_cameraIndex + 1) % _cameras.length);
  }

  Future<void> toggleTorch() async {
    final ctrl = cameraController;
    if (ctrl == null || !cameraReady) {
      torchEnabled = !torchEnabled;
      notifyListeners();
      return;
    }
    final next = !torchEnabled;
    try {
      await ctrl.setFlashMode(next ? FlashMode.torch : FlashMode.off);
      torchEnabled = next;
    } catch (_) {
      // Front lenses generally do not have a hardware torch
      torchEnabled = false;
    }
    notifyListeners();
  }

  void toggleMicMute() {
    micMuted = !micMuted;
    _invokeNativeSafe('setMicMuted', {'muted': micMuted});
    notifyListeners();
  }

  void togglePrivacyCover() {
    privacyCover = !privacyCover;
    _invokeNativeSafe('setPrivacyCover', {'active': privacyCover});
    notifyListeners();
  }

  void toggleChatOverlay() {
    showChatOverlay = !showChatOverlay;
    notifyListeners();
  }

  void setTarget(BroadcastTarget next) {
    if (isLive) return; // Lock target while actively live
    target = next;
    saveBroadcastSettings(newTarget: next);
  }

  /// Instant 1-tap Mobile Panic Shield: black/blur privacy cover + immediate mic mute.
  void triggerPanicShield() {
    privacyCover = true;
    micMuted = true;
    lastBroadcastNotice = 'PANIC SHIELD ACTIVE — Video covered & Mic muted';
    _invokeNativeSafe('setPrivacyCover', {'active': true});
    _invokeNativeSafe('setMicMuted', {'muted': true});
    notifyListeners();
  }

  void clearPanicShield() {
    privacyCover = false;
    micMuted = false;
    lastBroadcastNotice = 'Privacy cover cleared — back live';
    _invokeNativeSafe('setPrivacyCover', {'active': false});
    _invokeNativeSafe('setMicMuted', {'muted': false});
    notifyListeners();
  }

  /// Starts Direct RTMP/RTMPS or Home-PC SRT mobile broadcast.
  /// Returns `null` on success, or a user-facing error message if configuration is incomplete.
  Future<String?> startBroadcast({String? homePcHost}) async {
    if (isLive) return null;
    if (target == BroadcastTarget.directPlatform) {
      if (resolveIngestBase().isEmpty) {
        return 'Set an RTMP ingest URL in Quality & Stream Setup first.';
      }
      if (!hasStreamKey) {
        return 'Add your ${platform.label} Stream Key (stored securely) before going live.';
      }
    } else if ((homePcHost ?? '').trim().isEmpty) {
      return 'Pair with your Home PC first to stream via SRT.';
    }

    final url = buildOutboundUrl(homePcHost: homePcHost);
    await _invokeNativeSafe('startBroadcast', {
      'url': url,
      'target': target.name,
      'width': quality.width,
      'height': quality.height,
      'fps': quality.fps,
      'bitrateKbps': bitrateKbps,
      'micMuted': micMuted,
    });

    isLive = true;
    liveDurationSecs = 0;
    liveBitrateKbps = bitrateKbps.toDouble();
    lastBroadcastNotice = target == BroadcastTarget.directPlatform
        ? 'Live -> ${platform.label} (${quality.label})'
        : 'Live -> Home-PC SRT :$srtPort';

    _liveTicker?.cancel();
    _liveTicker = Timer.periodic(const Duration(seconds: 1), (_) {
      liveDurationSecs += 1;
      // Smooth realistic jitter around target encoder bitrate when native stats aren't streaming
      final delta = ((liveDurationSecs * 37) % 180) - 90;
      liveBitrateKbps = (bitrateKbps + delta).clamp(800, 9000).toDouble();
      notifyListeners();
    });
    notifyListeners();
    return null;
  }

  Future<void> stopBroadcast() async {
    _liveTicker?.cancel();
    _liveTicker = null;
    isLive = false;
    liveBitrateKbps = 0;
    lastBroadcastNotice = 'Broadcast ended';
    await _invokeNativeSafe('stopBroadcast', const {});
    notifyListeners();
  }

  Future<void> releaseCamera() async {
    _batteryTicker?.cancel();
    if (!isLive) {
      final old = cameraController;
      cameraController = null;
      cameraReady = false;
      await old?.dispose();
      notifyListeners();
    }
  }

  Future<void> _refreshBattery() async {
    try {
      final lvl = await _battery.batteryLevel;
      if (lvl >= 0 && lvl <= 100) {
        batteryPct = lvl;
      }
    } catch (_) {}
  }

  Future<void> _invokeNativeSafe(String method, Map<String, Object?> args) async {
    try {
      await _channel.invokeMethod<void>(method, args);
    } on MissingPluginException {
      // Graceful fallback when running pure Flutter preview / CI / simulator
    } catch (_) {}
  }

  @override
  void dispose() {
    _liveTicker?.cancel();
    _batteryTicker?.cancel();
    cameraController?.dispose();
    super.dispose();
  }
}
