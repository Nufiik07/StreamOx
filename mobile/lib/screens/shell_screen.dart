// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

import '../models/streamox_models.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'chat_tab.dart';
import 'connect_screen.dart';
import 'deck_tab.dart';
import 'home_tab.dart';
import 'irl_tab.dart';
import 'settings_tab.dart';

class ShellScreen extends StatefulWidget {
  final StreamOxClient client;
  const ShellScreen({super.key, required this.client});

  @override
  State<ShellScreen> createState() => _ShellScreenState();
}

class _ShellScreenState extends State<ShellScreen> {
  int _index = 0;

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final acc = c.accent;

    final tabs = [
      HomeTab(client: c),
      DeckTab(client: c),
      IrlTab(client: c),
      ChatTab(client: c),
      SettingsTab(client: c),
    ];

    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            Text(acc.brandPrefix),
            Text('Ox', style: TextStyle(color: acc.color)),
            const SizedBox(width: 7),
            const BetaBadge(),
          ],
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 12),
            child: InkWell(
              borderRadius: BorderRadius.circular(20),
              onTap: () => Navigator.push(
                context,
                MaterialPageRoute(builder: (_) => ConnectScreen(client: c)),
              ),
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                decoration: BoxDecoration(
                  color: StreamOxColors.bgSurface,
                  border: Border.all(color: StreamOxColors.border),
                  borderRadius: BorderRadius.circular(20),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 7,
                      height: 7,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: !c.connected
                            ? StreamOxColors.amber
                            : (snap.isLive ? StreamOxColors.liveRed : StreamOxColors.emerald),
                      ),
                    ),
                    const SizedBox(width: 6),
                    Text(
                      !c.connected ? 'CONNECT' : snap.stateLabel,
                      style: const TextStyle(fontSize: 11, fontWeight: FontWeight.w700),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
      body: IndexedStack(index: _index, children: tabs),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _index,
        onDestinationSelected: (i) => setState(() => _index = i),
        destinations: [
          NavigationDestination(icon: const Icon(Icons.home_outlined), label: trMob(c.lang, 'home')),
          NavigationDestination(icon: const Icon(Icons.grid_view_outlined), label: trMob(c.lang, 'deck')),
          NavigationDestination(icon: const Icon(Icons.cell_tower_outlined), label: trMob(c.lang, 'irl')),
          NavigationDestination(icon: const Icon(Icons.chat_bubble_outline), label: trMob(c.lang, 'chat')),
          NavigationDestination(icon: const Icon(Icons.settings_outlined), label: trMob(c.lang, 'settings')),
        ],
      ),
    );
  }
}
