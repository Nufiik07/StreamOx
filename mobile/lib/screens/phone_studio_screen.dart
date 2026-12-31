// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:ui' show ImageFilter;
import 'package:camera/camera.dart';
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../services/broadcast_engine.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

/// Full-screen edge-to-edge Mobile Live Camera Studio (Portrait 9:16 & Landscape 16:9).
class PhoneStudioScreen extends StatefulWidget {
  final StreamOxClient client;
  final MobileBroadcastEngine broadcast;

  const PhoneStudioScreen({
    super.key,
    required this.client,
    required this.broadcast,
  });

  @override
  State<PhoneStudioScreen> createState() => _PhoneStudioScreenState();
}

class _PhoneStudioScreenState extends State<PhoneStudioScreen> {
  @override
  void initState() {
    super.initState();
    SystemChrome.setPreferredOrientations([
      DeviceOrientation.portraitUp,
      DeviceOrientation.landscapeLeft,
      DeviceOrientation.landscapeRight,
    ]);
    widget.broadcast.initCamera();
  }

  @override
  void dispose() {
    widget.broadcast.releaseCamera();
    super.dispose();
  }

  Future<void> _openStreamSetupSheet() async {
    HapticFeedback.lightImpact();
    final b = widget.broadcast;
    var selTarget = b.target;
    var selPlatform = b.platform;
    var selQuality = b.quality;
    var selBitrate = b.bitrateKbps.toDouble();
    final keyCtrl = TextEditingController(text: b.streamKey);
    final urlCtrl = TextEditingController(text: b.customIngestUrl);
    final srtCtrl = TextEditingController(text: b.srtPort.toString());
    var hideKey = true;

    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: StreamOxColors.bgCard,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(18)),
        side: BorderSide(color: StreamOxColors.border, width: 0.8),
      ),
      builder: (ctx) {
        final acc = widget.client.accent;
        return StatefulBuilder(
          builder: (ctx, setSheetState) {
            return Padding(
              padding: EdgeInsets.fromLTRB(
                16,
                14,
                16,
                MediaQuery.of(ctx).viewInsets.bottom + 20,
              ),
              child: SingleChildScrollView(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Center(
                      child: Container(
                        width: 36,
                        height: 4,
                        decoration: BoxDecoration(
                          color: StreamOxColors.borderStrong,
                          borderRadius: BorderRadius.circular(2),
                        ),
                      ),
                    ),
                    const SizedBox(height: 14),
                    Text('BROADCAST QUALITY & TARGET', style: StreamOxType.sectionLabel()),
                    const SizedBox(height: 10),

                    // Quality presets
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: BroadcastQuality.values.map((q) {
                        final active = selQuality == q;
                        return StudioActionTile(
                          label: q.label,
                          active: active,
                          activeColor: acc.color,
                          activeTextColor: acc.onAccent,
                          onTap: () => setSheetState(() {
                            selQuality = q;
                            selBitrate = q.recommendedBitrateKbps.toDouble();
                          }),
                        );
                      }).toList(),
                    ),
                    const SizedBox(height: 14),

                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        const Text('Video Bitrate', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                        Text(
                          '${selBitrate.round()} kbps',
                          style: StreamOxType.mono(size: 12.5, color: acc.color),
                        ),
                      ],
                    ),
                    Slider(
                      value: selBitrate.clamp(2500, 6000),
                      min: 2500,
                      max: 6000,
                      divisions: 7,
                      onChanged: (v) => setSheetState(() => selBitrate = v),
                    ),
                    const Divider(height: 22),

                    // Target Toggle
                    Text('STREAM DESTINATION', style: StreamOxType.sectionLabel()),
                    const SizedBox(height: 8),
                    Row(
                      children: BroadcastTarget.values.map((t) {
                        final active = selTarget == t;
                        return Expanded(
                          child: Padding(
                            padding: EdgeInsets.only(right: t == BroadcastTarget.directPlatform ? 8 : 0),
                            child: StudioActionTile(
                              label: t.shortLabel,
                              active: active,
                              activeColor: acc.color,
                              activeTextColor: acc.onAccent,
                              onTap: () => setSheetState(() => selTarget = t),
                            ),
                          ),
                        );
                      }).toList(),
                    ),
                    const SizedBox(height: 12),

                    if (selTarget == BroadcastTarget.directPlatform) ...[
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: DirectPlatform.values.map((p) {
                          return StudioActionTile(
                            label: p.label,
                            active: selPlatform == p,
                            activeColor: acc.color,
                            activeTextColor: acc.onAccent,
                            onTap: () => setSheetState(() => selPlatform = p),
                          );
                        }).toList(),
                      ),
                      const SizedBox(height: 10),
                      if (selPlatform == DirectPlatform.custom) ...[
                        TextField(
                          controller: urlCtrl,
                          decoration: const InputDecoration(
                            labelText: 'Custom RTMP / RTMPS Ingest URL',
                            hintText: 'rtmp://ingest.example.com/live/',
                          ),
                        ),
                        const SizedBox(height: 10),
                      ],
                      TextField(
                        controller: keyCtrl,
                        obscureText: hideKey,
                        decoration: InputDecoration(
                          labelText: '${selPlatform.label} Stream Key (Encrypted)',
                          hintText: 'Stored securely in Keychain / Keystore',
                          suffixIcon: IconButton(
                            icon: Icon(
                              hideKey ? CupertinoIcons.eye : CupertinoIcons.eye_slash,
                              size: 18,
                              color: StreamOxColors.textMuted,
                            ),
                            onPressed: () => setSheetState(() => hideKey = !hideKey),
                          ),
                        ),
                      ),
                    ] else ...[
                      TextField(
                        controller: srtCtrl,
                        keyboardType: TextInputType.number,
                        decoration: InputDecoration(
                          labelText: 'Home-PC SRT Port',
                          hintText: '9000',
                          helperText:
                              'Target: srt://${widget.client.profile?.host ?? "HOME_PC_IP"}:${srtCtrl.text}',
                        ),
                      ),
                    ],
                    const SizedBox(height: 16),
                    FilledButton(
                      style: FilledButton.styleFrom(
                        backgroundColor: acc.color,
                        foregroundColor: acc.onAccent,
                        padding: const EdgeInsets.symmetric(vertical: 14),
                        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
                      ),
                      onPressed: () async {
                        await b.saveBroadcastSettings(
                          newTarget: selTarget,
                          newPlatform: selPlatform,
                          newCustomIngestUrl: urlCtrl.text,
                          newStreamKey: keyCtrl.text,
                          newQuality: selQuality,
                          newBitrateKbps: selBitrate.round(),
                          newSrtPort: int.tryParse(srtCtrl.text.trim()) ?? 9000,
                        );
                        if (ctx.mounted) Navigator.pop(ctx);
                      },
                      child: const Text('Save Studio Settings', style: TextStyle(fontWeight: FontWeight.w700)),
                    ),
                  ],
                ),
              ),
            );
          },
        );
      },
    );

    keyCtrl.dispose();
    urlCtrl.dispose();
    srtCtrl.dispose();
  }

  Future<void> _handleGoLiveOrStop() async {
    final b = widget.broadcast;
    if (b.isLive) {
      await b.stopBroadcast();
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Mobile broadcast stopped.')),
        );
      }
      return;
    }
    final err = await b.startBroadcast(homePcHost: widget.client.profile?.host);
    if (err != null && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(err)));
      await _openStreamSetupSheet();
    }
  }

  void _handlePanicTap() {
    HapticFeedback.heavyImpact();
    final b = widget.broadcast;
    if (b.privacyCover) {
      b.clearPanicShield();
    } else {
      b.triggerPanicShield();
      if (widget.client.connected) {
        widget.client.sendCmd({'cmd': 'trigger_panic'});
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: Listenable.merge([widget.client, widget.broadcast]),
      builder: (context, _) {
        final b = widget.broadcast;
        final c = widget.client;
        final acc = c.accent;
        final isLandscape = MediaQuery.of(context).orientation == Orientation.landscape;

        return Scaffold(
          backgroundColor: Colors.black,
          body: Stack(
            fit: StackFit.expand,
            children: [
              // 1. Edge-to-Edge Full-Screen Camera Preview (9:16 Portrait & 16:9 Landscape)
              _buildCameraCanvas(b),

              // 2. Privacy Cover (Instant frosted blur + dark shield keeping broadcast alive)
              if (b.privacyCover)
                Positioned.fill(
                  child: ClipRect(
                    child: BackdropFilter(
                      filter: ImageFilter.blur(sigmaX: 28, sigmaY: 28),
                      child: Container(
                        color: StreamOxColors.bgBase.withValues(alpha: 0.88),
                        child: Center(
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              const Icon(
                                CupertinoIcons.eye_slash_fill,
                                size: 42,
                                color: StreamOxColors.liveRed,
                              ),
                              const SizedBox(height: 12),
                              const Text(
                                'PRIVACY COVER ACTIVE',
                                style: TextStyle(
                                  fontWeight: FontWeight.w800,
                                  fontSize: 15,
                                  letterSpacing: 1.0,
                                  color: StreamOxColors.textPrimary,
                                ),
                              ),
                              const SizedBox(height: 4),
                              Text(
                                b.isLive
                                    ? 'Stream stays live · Video hidden'
                                    : 'Camera preview shielded',
                                style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 12.5),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),

              // 3. Top & Bottom Subtle Vignettes for crisp HUD legibility
              Positioned(
                top: 0,
                left: 0,
                right: 0,
                height: 120,
                child: IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [
                          Colors.black.withValues(alpha: 0.72),
                          Colors.transparent,
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              Positioned(
                bottom: 0,
                left: 0,
                right: 0,
                height: 180,
                child: IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.bottomCenter,
                        end: Alignment.topCenter,
                        colors: [
                          Colors.black.withValues(alpha: 0.82),
                          Colors.transparent,
                        ],
                      ),
                    ),
                  ),
                ),
              ),

              // 4. Safe-Area Top Telemetry Pill & 1-Tap Target Toggle
              SafeArea(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          _HudGlassPill(
                            onTap: () {
                              HapticFeedback.lightImpact();
                              Navigator.pop(context);
                            },
                            child: const Icon(CupertinoIcons.xmark, size: 16, color: StreamOxColors.textPrimary),
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Center(
                              child: _HudGlassPill(
                                borderColor: b.isLive
                                    ? StreamOxColors.liveRed.withValues(alpha: 0.65)
                                    : StreamOxColors.borderStrong,
                                child: SingleChildScrollView(
                                  scrollDirection: Axis.horizontal,
                                  child: Row(
                                    mainAxisSize: MainAxisSize.min,
                                    children: [
                                      Container(
                                        width: 7,
                                        height: 7,
                                        decoration: BoxDecoration(
                                          shape: BoxShape.circle,
                                          color: b.isLive ? StreamOxColors.liveRed : StreamOxColors.textMuted,
                                        ),
                                      ),
                                      const SizedBox(width: 6),
                                      Text(
                                        b.isLive
                                            ? 'LIVE ${fmtDurationHms(b.liveDurationSecs)}'
                                            : 'STANDBY',
                                        style: StreamOxType.mono(size: 11.5, weight: FontWeight.w700),
                                      ),
                                      const SizedBox(width: 8),
                                      Text(
                                        '${(b.isLive ? b.liveBitrateKbps : b.bitrateKbps).round()}k',
                                        style: StreamOxType.mono(size: 11, color: acc.color),
                                      ),
                                      const SizedBox(width: 8),
                                      const Icon(CupertinoIcons.battery_75_percent, size: 14, color: StreamOxColors.textMuted),
                                      const SizedBox(width: 3),
                                      Text(
                                        '${b.batteryPct}%',
                                        style: StreamOxType.mono(size: 11, color: StreamOxColors.textMuted),
                                      ),
                                      const SizedBox(width: 8),
                                      const Icon(CupertinoIcons.wifi, size: 13, color: StreamOxColors.emerald),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                          _HudGlassPill(
                            onTap: _openStreamSetupSheet,
                            child: Text(
                              b.quality.label,
                              style: StreamOxType.mono(size: 11, color: acc.color),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 8),

                      // 1-Tap Broadcast Target Switcher (`Direct RTMP` | `Home-PC SRT`)
                      Center(
                        child: _HudGlassPill(
                          padding: const EdgeInsets.all(3),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: BroadcastTarget.values.map((t) {
                              final selected = b.target == t;
                              return GestureDetector(
                                onTap: b.isLive
                                    ? null
                                    : () {
                                        HapticFeedback.lightImpact();
                                        b.setTarget(t);
                                      },
                                child: AnimatedContainer(
                                  duration: StreamOxType.animFast,
                                  padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                                  decoration: BoxDecoration(
                                    color: selected ? acc.color : Colors.transparent,
                                    borderRadius: BorderRadius.circular(999),
                                  ),
                                  child: Text(
                                    t == BroadcastTarget.directPlatform
                                        ? '${b.platform.label} RTMP'
                                        : 'Home-PC SRT',
                                    style: TextStyle(
                                      fontSize: 11,
                                      fontWeight: FontWeight.w700,
                                      color: selected ? acc.onAccent : StreamOxColors.textMuted,
                                    ),
                                  ),
                                ),
                              );
                            }).toList(),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),

              // 5. Right-Thumb Quick Control Rail
              Positioned(
                right: 12,
                top: isLandscape ? 72 : null,
                bottom: isLandscape ? 92 : 112,
                child: SafeArea(
                  left: false,
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      _RailHudButton(
                        icon: CupertinoIcons.camera_rotate,
                        label: b.activeLensLabel,
                        onTap: () {
                          HapticFeedback.lightImpact();
                          b.cycleCameraLens();
                        },
                      ),
                      const SizedBox(height: 10),
                      _RailHudButton(
                        icon: b.torchEnabled ? CupertinoIcons.bolt_fill : CupertinoIcons.bolt,
                        label: 'Torch',
                        active: b.torchEnabled,
                        activeColor: StreamOxColors.amber,
                        onTap: () {
                          HapticFeedback.lightImpact();
                          b.toggleTorch();
                        },
                      ),
                      const SizedBox(height: 10),
                      _RailHudButton(
                        icon: b.micMuted ? CupertinoIcons.mic_slash_fill : CupertinoIcons.mic_fill,
                        label: b.micMuted ? 'Muted' : 'Mic',
                        active: b.micMuted,
                        activeColor: StreamOxColors.liveRed,
                        onTap: () {
                          HapticFeedback.lightImpact();
                          b.toggleMicMute();
                        },
                      ),
                      const SizedBox(height: 10),
                      _RailHudButton(
                        icon: b.privacyCover ? CupertinoIcons.eye_slash_fill : CupertinoIcons.eye,
                        label: 'Cover',
                        active: b.privacyCover,
                        activeColor: StreamOxColors.liveRed,
                        onTap: () {
                          HapticFeedback.lightImpact();
                          b.togglePrivacyCover();
                        },
                      ),
                      const SizedBox(height: 10),
                      _RailHudButton(
                        icon: CupertinoIcons.slider_horizontal_3,
                        label: 'Quality',
                        onTap: _openStreamSetupSheet,
                      ),
                      const SizedBox(height: 10),
                      _RailHudButton(
                        icon: CupertinoIcons.chat_bubble_text,
                        label: 'Chat',
                        active: b.showChatOverlay,
                        activeColor: acc.color,
                        onTap: () {
                          HapticFeedback.lightImpact();
                          b.toggleChatOverlay();
                        },
                      ),
                    ],
                  ),
                ),
              ),

              // 6. Floating Translucent Live Chat Overlay (Bottom-Left)
              if (b.showChatOverlay)
                Positioned(
                  left: 12,
                  bottom: 100,
                  width: isLandscape
                      ? MediaQuery.of(context).size.width * 0.42
                      : MediaQuery.of(context).size.width * 0.72,
                  height: isLandscape ? 160 : 210,
                  child: SafeArea(
                    top: false,
                    right: false,
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(12),
                      child: BackdropFilter(
                        filter: ImageFilter.blur(sigmaX: 10, sigmaY: 10),
                        child: Container(
                          padding: const EdgeInsets.all(8),
                          decoration: BoxDecoration(
                            color: Colors.black.withValues(alpha: 0.42),
                            borderRadius: BorderRadius.circular(12),
                            border: Border.all(
                              color: Colors.white.withValues(alpha: 0.1),
                              width: 0.8,
                            ),
                          ),
                          child: c.snapshot.recentChat.isEmpty
                              ? const Align(
                                  alignment: Alignment.bottomLeft,
                                  child: Text(
                                    'Live chat overlay · Waiting for messages...',
                                    style: TextStyle(color: StreamOxColors.textMuted, fontSize: 11.5),
                                  ),
                                )
                              : ListView.builder(
                                  reverse: true,
                                  physics: studioScrollPhysics(context),
                                  itemCount: c.snapshot.recentChat.length,
                                  itemBuilder: (ctx, idx) {
                                    final m = c.snapshot.recentChat[
                                        c.snapshot.recentChat.length - 1 - idx];
                                    final isKick = m.platform.toLowerCase().contains('kick');
                                    final isYt = m.platform.toLowerCase().contains('you');
                                    final pCol = isKick
                                        ? const Color(0xFF53FC18)
                                        : (isYt ? const Color(0xFFFF0033) : const Color(0xFF9146FF));
                                    return Padding(
                                      padding: const EdgeInsets.only(bottom: 4),
                                      child: RichText(
                                        text: TextSpan(
                                          style: const TextStyle(fontSize: 12.5, height: 1.3),
                                          children: [
                                            TextSpan(
                                              text: '${m.user} ',
                                              style: TextStyle(fontWeight: FontWeight.w700, color: pCol),
                                            ),
                                            TextSpan(
                                              text: m.text,
                                              style: const TextStyle(color: StreamOxColors.textPrimary),
                                            ),
                                          ],
                                        ),
                                      ),
                                    );
                                  },
                                ),
                        ),
                      ),
                    ),
                  ),
                ),

              // 7. Bottom Tactile Broadcast Controls (Hold-to-Go-Live + Instant PANIC)
              Positioned(
                left: 14,
                right: 14,
                bottom: 12,
                child: SafeArea(
                  top: false,
                  child: Row(
                    children: [
                      Expanded(
                        child: StudioHoldButton(
                          label: b.isLive ? 'HOLD TO END STREAM' : 'HOLD TO GO LIVE',
                          color: b.isLive ? StreamOxColors.liveRed : acc.color,
                          textColor: b.isLive ? Colors.white : acc.onAccent,
                          height: 48,
                          holdMs: 1400,
                          onConfirmed: _handleGoLiveOrStop,
                        ),
                      ),
                      const SizedBox(width: 10),
                      GestureDetector(
                        onTap: _handlePanicTap,
                        child: AnimatedContainer(
                          duration: StreamOxType.animFast,
                          height: 48,
                          padding: const EdgeInsets.symmetric(horizontal: 16),
                          decoration: BoxDecoration(
                            color: b.privacyCover
                                ? StreamOxColors.emerald
                                : StreamOxColors.liveRed,
                            borderRadius: BorderRadius.circular(11),
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(
                                b.privacyCover
                                    ? CupertinoIcons.checkmark_shield_fill
                                    : CupertinoIcons.shield_lefthalf_fill,
                                size: 17,
                                color: Colors.white,
                              ),
                              const SizedBox(width: 6),
                              Text(
                                b.privacyCover ? 'RESUME' : 'PANIC',
                                style: const TextStyle(
                                  color: Colors.white,
                                  fontWeight: FontWeight.w800,
                                  fontSize: 12.5,
                                  letterSpacing: 0.4,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  Widget _buildCameraCanvas(MobileBroadcastEngine b) {
    final ctrl = b.cameraController;
    if (b.cameraReady && ctrl != null && ctrl.value.isInitialized) {
      final previewSize = ctrl.value.previewSize;
      if (previewSize != null) {
        return SizedBox.expand(
          child: FittedBox(
            fit: BoxFit.cover,
            child: SizedBox(
              width: previewSize.height,
              height: previewSize.width,
              child: CameraPreview(ctrl),
            ),
          ),
        );
      }
      return CameraPreview(ctrl);
    }
    return Container(
      color: StreamOxColors.bgBase,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Icon(CupertinoIcons.video_camera, size: 42, color: StreamOxColors.textDim),
            const SizedBox(height: 10),
            Text(
              b.cameraStatus,
              style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 13),
            ),
            const SizedBox(height: 4),
            Text(
              b.redactedOutboundUrl(homePcHost: widget.client.profile?.host),
              style: StreamOxType.mono(size: 11, color: StreamOxColors.textDim),
            ),
          ],
        ),
      ),
    );
  }
}

class _HudGlassPill extends StatelessWidget {
  final Widget child;
  final VoidCallback? onTap;
  final Color? borderColor;
  final EdgeInsetsGeometry padding;

  const _HudGlassPill({
    required this.child,
    this.onTap,
    this.borderColor,
    this.padding = const EdgeInsets.symmetric(horizontal: 11, vertical: 7),
  });

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: onTap,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(999),
        child: BackdropFilter(
          filter: ImageFilter.blur(sigmaX: 16, sigmaY: 16),
          child: Container(
            padding: padding,
            decoration: BoxDecoration(
              color: StreamOxColors.bgCard.withValues(alpha: 0.72),
              borderRadius: BorderRadius.circular(999),
              border: Border.all(
                color: borderColor ?? StreamOxColors.borderStrong,
                width: 0.8,
              ),
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}

class _RailHudButton extends StatelessWidget {
  final IconData icon;
  final String label;
  final bool active;
  final Color? activeColor;
  final VoidCallback onTap;

  const _RailHudButton({
    required this.icon,
    required this.label,
    required this.onTap,
    this.active = false,
    this.activeColor,
  });

  @override
  Widget build(BuildContext context) {
    final tint = active ? (activeColor ?? StreamOxColors.textPrimary) : StreamOxColors.textPrimary;
    return GestureDetector(
      onTap: onTap,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          ClipOval(
            child: BackdropFilter(
              filter: ImageFilter.blur(sigmaX: 14, sigmaY: 14),
              child: AnimatedContainer(
                duration: StreamOxType.animFast,
                width: 44,
                height: 44,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: active
                      ? tint.withValues(alpha: 0.24)
                      : StreamOxColors.bgCard.withValues(alpha: 0.72),
                  border: Border.all(
                    color: active ? tint : StreamOxColors.borderStrong,
                    width: 0.8,
                  ),
                ),
                child: Icon(icon, size: 19, color: tint),
              ),
            ),
          ),
          const SizedBox(height: 3),
          Text(
            label,
            style: const TextStyle(
              fontSize: 9.5,
              fontWeight: FontWeight.w600,
              color: StreamOxColors.textPrimary,
              shadows: [Shadow(color: Colors.black, blurRadius: 4)],
            ),
          ),
        ],
      ),
    );
  }
}
