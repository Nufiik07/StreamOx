// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:ui' show ImageFilter;
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../models/streamox_models.dart';
import '../services/broadcast_engine.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'camera_tab.dart';
import 'chat_tab.dart';
import 'connect_screen.dart';
import 'deck_tab.dart';
import 'home_tab.dart';
import 'irl_tab.dart';
import 'settings_tab.dart';

class ShellScreen extends StatefulWidget {
  final StreamOxClient client;
  final MobileBroadcastEngine broadcast;

  const ShellScreen({
    super.key,
    required this.client,
    required this.broadcast,
  });

  @override
  State<ShellScreen> createState() => _ShellScreenState();
}

class _ShellScreenState extends State<ShellScreen> {
  int _index = 0;

  void _selectTab(int i) {
    if (_index == i) return;
    HapticFeedback.lightImpact();
    setState(() => _index = i);
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final acc = c.accent;

    final tabs = [
      HomeTab(client: c, broadcast: widget.broadcast),
      DeckTab(client: c),
      CameraTab(client: c),
      IrlTab(client: c, broadcast: widget.broadcast),
      ChatTab(client: c),
      SettingsTab(client: c),
    ];

    final navItems = [
      (CupertinoIcons.house, CupertinoIcons.house_fill, trMob(c.lang, 'home')),
      (CupertinoIcons.square_grid_2x2, CupertinoIcons.square_grid_2x2_fill, trMob(c.lang, 'deck')),
      (CupertinoIcons.camera, CupertinoIcons.camera_fill, 'Camera'),
      (CupertinoIcons.video_camera, CupertinoIcons.video_camera_solid, trMob(c.lang, 'irl')),
      (CupertinoIcons.chat_bubble_2, CupertinoIcons.chat_bubble_2_fill, trMob(c.lang, 'chat')),
      (CupertinoIcons.slider_horizontal_3, CupertinoIcons.slider_horizontal_3, trMob(c.lang, 'settings')),
    ];

    return Scaffold(
      extendBody: true,
      backgroundColor: StreamOxColors.bgBase,
      appBar: AppBar(
        backgroundColor: StreamOxColors.bgBase,
        surfaceTintColor: Colors.transparent,
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(0.8),
          child: Container(height: 0.8, color: StreamOxColors.border),
        ),
        title: Row(
          children: [
            Text(
              acc.brandPrefix,
              style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 16.5, letterSpacing: -0.3),
            ),
            Text(
              'Ox',
              style: TextStyle(
                color: acc.color,
                fontWeight: FontWeight.w800,
                fontSize: 16.5,
                letterSpacing: -0.3,
              ),
            ),
            const SizedBox(width: 7),
            const BetaBadge(),
          ],
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 14),
            child: Center(
              child: LiveStatusPill(
                live: snap.isLive || widget.broadcast.isLive,
                connected: c.connected || widget.broadcast.isLive,
                uptimeSecs: widget.broadcast.isLive
                    ? widget.broadcast.liveDurationSecs
                    : snap.uptimeSecs,
                bitrateKbps: widget.broadcast.isLive
                    ? widget.broadcast.liveBitrateKbps
                    : snap.bitrateKbps,
                fallbackLabel: c.connected ? snap.stateLabel : 'PAIR PC',
                onTap: () => Navigator.push(
                  context,
                  CupertinoPageRoute(builder: (_) => ConnectScreen(client: c)),
                ),
              ),
            ),
          ),
        ],
      ),
      body: IndexedStack(index: _index, children: tabs),
      bottomNavigationBar: ClipRect(
        child: BackdropFilter(
          filter: ImageFilter.blur(sigmaX: 22, sigmaY: 22),
          child: Container(
            decoration: BoxDecoration(
              color: StreamOxColors.bgCard.withValues(alpha: 0.84),
              border: const Border(
                top: BorderSide(color: StreamOxColors.border, width: 0.8),
              ),
            ),
            child: SafeArea(
              top: false,
              child: SizedBox(
                height: 58,
                child: Row(
                  children: List.generate(navItems.length, (i) {
                    final item = navItems[i];
                    final selected = _index == i;
                    final col = selected ? acc.color : StreamOxColors.textMuted;
                    return Expanded(
                      child: GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onTap: () => _selectTab(i),
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            AnimatedContainer(
                              duration: StreamOxType.animFast,
                              width: selected ? 20 : 0,
                              height: 2,
                              margin: const EdgeInsets.only(bottom: 5),
                              decoration: BoxDecoration(
                                color: acc.color,
                                borderRadius: BorderRadius.circular(2),
                              ),
                            ),
                            Icon(
                              selected ? item.$2 : item.$1,
                              size: 20,
                              color: col,
                            ),
                            const SizedBox(height: 3),
                            Text(
                              item.$3,
                              style: TextStyle(
                                fontSize: 10,
                                fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                                color: col,
                                letterSpacing: 0.1,
                              ),
                            ),
                          ],
                        ),
                      ),
                    );
                  }),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
