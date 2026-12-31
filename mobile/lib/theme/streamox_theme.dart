// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

enum PlatformAccent { modernBlue, kickGreen, twitchPurple, youtubeRed }

extension PlatformAccentExt on PlatformAccent {
  String get label => switch (this) {
        PlatformAccent.modernBlue => 'StreamOx Blue',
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
        PlatformAccent.kickGreen => const Color(0xFF071204),
        _ => Colors.white,
      };
}

class StreamOxColors {
  static const bgBase = Color(0xFF0A0A0C);
  static const bgCard = Color(0xFF111114);
  static const bgSurface = Color(0xFF18181C);
  static const border = Color(0xFF232329);
  static const textPrimary = Color(0xFFEAEAEF);
  static const textMuted = Color(0xFF9898A3);
  static const textDim = Color(0xFF5E5E69);
  static const liveRed = Color(0xFFEF4444);
  static const emerald = Color(0xFF10B981);
  static const amber = Color(0xFFF59E0B);
}

ThemeData buildStreamOxTheme(PlatformAccent accent) {
  return ThemeData(
    brightness: Brightness.dark,
    scaffoldBackgroundColor: StreamOxColors.bgBase,
    colorScheme: ColorScheme.dark(
      primary: accent.color,
      onPrimary: accent.onAccent,
      surface: StreamOxColors.bgCard,
      onSurface: StreamOxColors.textPrimary,
      error: StreamOxColors.liveRed,
    ),
    appBarTheme: const AppBarTheme(
      backgroundColor: StreamOxColors.bgCard,
      elevation: 0,
      surfaceTintColor: Colors.transparent,
      titleTextStyle: TextStyle(
        color: StreamOxColors.textPrimary,
        fontWeight: FontWeight.w700,
        fontSize: 16,
      ),
    ),
    cardTheme: CardTheme(
      color: StreamOxColors.bgCard,
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(10),
        side: const BorderSide(color: StreamOxColors.border, width: 1),
      ),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: StreamOxColors.bgSurface,
      contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: const BorderSide(color: StreamOxColors.border),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: const BorderSide(color: StreamOxColors.border),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: BorderSide(color: accent.color, width: 1.5),
      ),
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: StreamOxColors.bgCard,
      indicatorColor: accent.color.withOpacity(0.18),
      labelTextStyle: WidgetStateProperty.all(
        const TextStyle(fontSize: 11, fontWeight: FontWeight.w600),
      ),
    ),
  );
}

class BetaBadge extends StatelessWidget {
  const BetaBadge({super.key});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      decoration: BoxDecoration(
        color: StreamOxColors.amber.withOpacity(0.15),
        border: Border.all(color: StreamOxColors.amber.withOpacity(0.55)),
        borderRadius: BorderRadius.circular(4),
      ),
      child: const Text(
        'BETA',
        style: TextStyle(
          color: StreamOxColors.amber,
          fontSize: 10,
          fontWeight: FontWeight.w800,
          letterSpacing: 0.6,
        ),
      ),
    );
  }
}
