// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'dart:ui' show FontFeature;
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

enum PlatformAccent { modernBlue, kickGreen, twitchPurple, youtubeRed }

extension PlatformAccentExt on PlatformAccent {
  String get label => switch (this) {
        PlatformAccent.modernBlue => 'StreamOx Cobalt',
        PlatformAccent.kickGreen => 'KickOx Green',
        PlatformAccent.twitchPurple => 'TwitchOx Purple',
        PlatformAccent.youtubeRed => 'YouTubeOx Red',
      };

  String get brandPrefix => switch (this) {
        PlatformAccent.modernBlue => 'Stream',
        PlatformAccent.kickGreen => 'Kick',
        PlatformAccent.twitchPurple => 'Twitch',
        PlatformAccent.youtubeRed => 'YouTube',
      };

  Color get color => switch (this) {
        PlatformAccent.modernBlue => const Color(0xFF3B82F6),
        PlatformAccent.kickGreen => const Color(0xFF53FC18),
        PlatformAccent.twitchPurple => const Color(0xFF9146FF),
        PlatformAccent.youtubeRed => const Color(0xFFFF0033),
      };

  Color get onAccent => switch (this) {
        PlatformAccent.kickGreen => const Color(0xFF061204),
        _ => Colors.white,
      };
}

/// Flagship Neutral Obsidian & Matte Graphite palette (Linear / Zed / Apple Pro Apps discipline).
class StreamOxColors {
  static const bgBase = Color(0xFF09090B);
  static const bgCard = Color(0xFF121216);
  static const bgSurface = Color(0xFF18181D);
  static const bgSurfaceHover = Color(0xFF202027);
  static const border = Color(0xFF23232A);
  static const borderStrong = Color(0xFF2E2E38);
  static const textPrimary = Color(0xFFF4F4F6);
  static const textMuted = Color(0xFF8E8E9A);
  static const textDim = Color(0xFF5A5A66);
  static const liveRed = Color(0xFFEF4444);
  static const emerald = Color(0xFF10B981);
  static const amber = Color(0xFFF59E0B);
}

class StreamOxType {
  static const Duration animFast = Duration(milliseconds: 180);

  static TextStyle mono({
    double size = 12,
    FontWeight weight = FontWeight.w600,
    Color color = StreamOxColors.textPrimary,
    double letterSpacing = 0.0,
  }) {
    return TextStyle(
      fontFamily: 'monospace',
      fontSize: size,
      fontWeight: weight,
      color: color,
      letterSpacing: letterSpacing,
      fontFeatures: const [FontFeature.tabularFigures()],
    );
  }

  static TextStyle sectionLabel() => const TextStyle(
        fontSize: 10.5,
        fontWeight: FontWeight.w700,
        color: StreamOxColors.textMuted,
        letterSpacing: 0.9,
      );
}

/// Native iOS bouncing physics on Apple devices, smooth clamping elsewhere.
ScrollPhysics studioScrollPhysics(BuildContext context) {
  final platform = Theme.of(context).platform;
  if (platform == TargetPlatform.iOS || platform == TargetPlatform.macOS) {
    return const BouncingScrollPhysics(parent: AlwaysScrollableScrollPhysics());
  }
  return const AlwaysScrollableScrollPhysics();
}

String fmtDurationHms(int totalSecs) {
  final s = totalSecs < 0 ? 0 : totalSecs;
  final h = s ~/ 3600;
  final m = (s % 3600) ~/ 60;
  final sec = s % 60;
  return '${h.toString().padLeft(2, '0')}:${m.toString().padLeft(2, '0')}:${sec.toString().padLeft(2, '0')}';
}

ThemeData buildStreamOxTheme(PlatformAccent accent) {
  return ThemeData(
    useMaterial3: true,
    brightness: Brightness.dark,
    scaffoldBackgroundColor: StreamOxColors.bgBase,
    splashFactory: NoSplash.splashFactory,
    highlightColor: Colors.white.withValues(alpha: 0.04),
    cupertinoOverrideTheme: CupertinoThemeData(
      brightness: Brightness.dark,
      primaryColor: accent.color,
      scaffoldBackgroundColor: StreamOxColors.bgBase,
    ),
    colorScheme: ColorScheme.dark(
      primary: accent.color,
      onPrimary: accent.onAccent,
      surface: StreamOxColors.bgCard,
      onSurface: StreamOxColors.textPrimary,
      error: StreamOxColors.liveRed,
    ),
    appBarTheme: const AppBarTheme(
      backgroundColor: StreamOxColors.bgBase,
      elevation: 0,
      scrolledUnderElevation: 0,
      surfaceTintColor: Colors.transparent,
      centerTitle: false,
      titleTextStyle: TextStyle(
        color: StreamOxColors.textPrimary,
        fontWeight: FontWeight.w700,
        fontSize: 16,
        letterSpacing: -0.2,
      ),
    ),
    cardTheme: CardThemeData(
      color: StreamOxColors.bgCard,
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: StreamOxColors.border, width: 0.8),
      ),
    ),
    dividerTheme: const DividerThemeData(
      color: StreamOxColors.border,
      thickness: 0.8,
      space: 1,
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: StreamOxColors.bgSurface,
      isDense: true,
      contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 11),
      labelStyle: const TextStyle(color: StreamOxColors.textMuted, fontSize: 12.5),
      hintStyle: const TextStyle(color: StreamOxColors.textDim, fontSize: 13),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(9),
        borderSide: const BorderSide(color: StreamOxColors.border, width: 0.8),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(9),
        borderSide: const BorderSide(color: StreamOxColors.border, width: 0.8),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(9),
        borderSide: BorderSide(color: accent.color, width: 1.2),
      ),
    ),
    sliderTheme: SliderThemeData(
      trackHeight: 3,
      thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
      overlayShape: const RoundSliderOverlayShape(overlayRadius: 16),
      inactiveTrackColor: StreamOxColors.border,
      activeTrackColor: accent.color,
      thumbColor: StreamOxColors.textPrimary,
    ),
    switchTheme: SwitchThemeData(
      thumbColor: WidgetStateProperty.resolveWith((states) {
        if (states.contains(WidgetState.selected)) return accent.onAccent;
        return StreamOxColors.textMuted;
      }),
      trackColor: WidgetStateProperty.resolveWith((states) {
        if (states.contains(WidgetState.selected)) return accent.color;
        return StreamOxColors.bgSurface;
      }),
      trackOutlineColor: WidgetStateProperty.all(StreamOxColors.border),
      trackOutlineWidth: WidgetStateProperty.all(0.8),
    ),
  );
}

/// Matte graphite border-defined studio module (zero Material elevation shadows).
class StudioModule extends StatelessWidget {
  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color? borderColor;
  final Color? backgroundColor;

  const StudioModule({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(14),
    this.borderColor,
    this.backgroundColor,
  });

  @override
  Widget build(BuildContext context) {
    return AnimatedContainer(
      duration: StreamOxType.animFast,
      curve: Curves.easeOutCubic,
      padding: padding,
      decoration: BoxDecoration(
        color: backgroundColor ?? StreamOxColors.bgCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(
          color: borderColor ?? StreamOxColors.border,
          width: 0.8,
        ),
      ),
      child: child,
    );
  }
}

/// Crisp compact interactive tile / pill button with 180ms transition & light haptic.
class StudioActionTile extends StatelessWidget {
  final String label;
  final IconData? icon;
  final bool active;
  final Color? activeColor;
  final Color? activeTextColor;
  final bool danger;
  final VoidCallback? onTap;

  const StudioActionTile({
    super.key,
    required this.label,
    this.icon,
    this.active = false,
    this.activeColor,
    this.activeTextColor,
    this.danger = false,
    this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final fill = danger
        ? StreamOxColors.liveRed
        : (active ? (activeColor ?? StreamOxColors.bgSurfaceHover) : StreamOxColors.bgSurface);
    final border = danger
        ? StreamOxColors.liveRed
        : (active ? (activeColor ?? StreamOxColors.borderStrong) : StreamOxColors.border);
    final fg = danger
        ? Colors.white
        : (active ? (activeTextColor ?? Colors.white) : StreamOxColors.textPrimary);

    return GestureDetector(
      onTap: onTap == null
          ? null
          : () {
              if (danger) {
                HapticFeedback.heavyImpact();
              } else {
                HapticFeedback.lightImpact();
              }
              onTap!();
            },
      child: AnimatedContainer(
        duration: StreamOxType.animFast,
        curve: Curves.easeOutCubic,
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(9),
          border: Border.all(color: border, width: 0.8),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (icon != null) ...[
              Icon(icon, size: 15, color: fg),
              const SizedBox(width: 6),
            ],
            Text(
              label,
              style: TextStyle(
                color: fg,
                fontSize: 12.5,
                fontWeight: active || danger ? FontWeight.w700 : FontWeight.w500,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Sleek status pill (`● LIVE 00:42:10 · 4200 kbps` or `● OFFLINE`).
class LiveStatusPill extends StatelessWidget {
  final bool live;
  final bool connected;
  final int uptimeSecs;
  final double bitrateKbps;
  final String fallbackLabel;
  final VoidCallback? onTap;

  const LiveStatusPill({
    super.key,
    required this.live,
    required this.connected,
    this.uptimeSecs = 0,
    this.bitrateKbps = 0,
    this.fallbackLabel = 'OFFLINE',
    this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final dotColor = !connected
        ? StreamOxColors.amber
        : (live ? StreamOxColors.liveRed : StreamOxColors.emerald);
    final label = !connected
        ? fallbackLabel
        : (live
            ? (bitrateKbps > 0
                ? 'LIVE ${fmtDurationHms(uptimeSecs)} · ${bitrateKbps.round()}k'
                : 'LIVE ${fmtDurationHms(uptimeSecs)}')
            : fallbackLabel);

    return GestureDetector(
      onTap: onTap == null
          ? null
          : () {
              HapticFeedback.lightImpact();
              onTap!();
            },
      child: AnimatedContainer(
        duration: StreamOxType.animFast,
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
        decoration: BoxDecoration(
          color: live
              ? StreamOxColors.liveRed.withValues(alpha: 0.14)
              : StreamOxColors.bgSurface,
          borderRadius: BorderRadius.circular(999),
          border: Border.all(
            color: live
                ? StreamOxColors.liveRed.withValues(alpha: 0.55)
                : StreamOxColors.border,
            width: 0.8,
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 6.5,
              height: 6.5,
              decoration: BoxDecoration(shape: BoxShape.circle, color: dotColor),
            ),
            const SizedBox(width: 6),
            Text(
              label,
              style: StreamOxType.mono(
                size: 11,
                weight: FontWeight.w700,
                color: live ? StreamOxColors.textPrimary : StreamOxColors.textMuted,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Tactile 2-second Hold-to-Confirm button with smooth linear fill and heavy haptic trigger.
class StudioHoldButton extends StatefulWidget {
  final String label;
  final Color color;
  final Color textColor;
  final double height;
  final int holdMs;
  final Future<void> Function() onConfirmed;

  const StudioHoldButton({
    super.key,
    required this.label,
    required this.color,
    required this.textColor,
    required this.onConfirmed,
    this.height = 50,
    this.holdMs = 1800,
  });

  @override
  State<StudioHoldButton> createState() => _StudioHoldButtonState();
}

class _StudioHoldButtonState extends State<StudioHoldButton> {
  double _progress = 0.0;
  Timer? _timer;

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  void _start() {
    _timer?.cancel();
    HapticFeedback.lightImpact();
    setState(() => _progress = 0.03);
    const stepMs = 36;
    _timer = Timer.periodic(const Duration(milliseconds: stepMs), (t) async {
      final next = _progress + (stepMs / widget.holdMs);
      if (next >= 1.0) {
        t.cancel();
        HapticFeedback.heavyImpact();
        if (mounted) setState(() => _progress = 0.0);
        await widget.onConfirmed();
      } else if (mounted) {
        setState(() => _progress = next);
      }
    });
  }

  void _cancel() {
    _timer?.cancel();
    if (_progress > 0 && mounted) {
      setState(() => _progress = 0.0);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rem = ((widget.holdMs / 1000.0) * (1.0 - _progress)).clamp(0.0, 9.9);
    return GestureDetector(
      onTapDown: (_) => _start(),
      onTapUp: (_) => _cancel(),
      onTapCancel: _cancel,
      child: AnimatedContainer(
        duration: StreamOxType.animFast,
        height: widget.height,
        decoration: BoxDecoration(
          color: widget.color,
          borderRadius: BorderRadius.circular(11),
        ),
        clipBehavior: Clip.antiAlias,
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (_progress > 0)
              FractionallySizedBox(
                alignment: Alignment.centerLeft,
                widthFactor: _progress.clamp(0.0, 1.0),
                child: Container(color: Colors.white.withValues(alpha: 0.25)),
              ),
            Center(
              child: Text(
                _progress > 0 ? 'HOLD · ${rem.toStringAsFixed(1)}s' : widget.label,
                style: TextStyle(
                  fontWeight: FontWeight.w800,
                  fontSize: 13.5,
                  color: widget.textColor,
                  letterSpacing: 0.5,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class BetaBadge extends StatelessWidget {
  const BetaBadge({super.key});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 5.5, vertical: 2),
      decoration: BoxDecoration(
        color: StreamOxColors.amber.withValues(alpha: 0.12),
        border: Border.all(
          color: StreamOxColors.amber.withValues(alpha: 0.45),
          width: 0.8,
        ),
        borderRadius: BorderRadius.circular(4),
      ),
      child: const Text(
        'BETA',
        style: TextStyle(
          color: StreamOxColors.amber,
          fontSize: 9.5,
          fontWeight: FontWeight.w800,
          letterSpacing: 0.7,
        ),
      ),
    );
  }
}
