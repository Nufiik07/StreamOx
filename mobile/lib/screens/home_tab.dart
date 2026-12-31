// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../models/streamox_models.dart';
import '../services/broadcast_engine.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'phone_studio_screen.dart';

class HomeTab extends StatefulWidget {
  final StreamOxClient client;
  final MobileBroadcastEngine broadcast;

  const HomeTab({
    super.key,
    required this.client,
    required this.broadcast,
  });

  @override
  State<HomeTab> createState() => _HomeTabState();
}

class _HomeTabState extends State<HomeTab> {
  final _titleCtrl = TextEditingController();
  final _catCtrl = TextEditingController();

  @override
  void dispose() {
    _titleCtrl.dispose();
    _catCtrl.dispose();
    super.dispose();
  }

  String _fmtCountdown(int secs) {
    final h = secs ~/ 3600;
    final m = (secs % 3600) ~/ 60;
    return '${h}h ${m}m left';
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final streak = snap.streak;
    final acc = c.accent;

    return ListView(
      physics: studioScrollPhysics(context),
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 96),
      children: [
        // 1. NO DAY OFF STREAK MODULE
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Icon(
                    CupertinoIcons.flame_fill,
                    size: 16,
                    color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                  ),
                  const SizedBox(width: 6),
                  Text(trMob(c.lang, 'no_day_off').toUpperCase(), style: StreamOxType.sectionLabel()),
                  const Spacer(),
                  Text(
                    '${streak.currentStreakDays}d',
                    style: StreamOxType.mono(
                      size: 19,
                      weight: FontWeight.w800,
                      color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              ClipRRect(
                borderRadius: BorderRadius.circular(4),
                child: LinearProgressIndicator(
                  value: streak.progressPct.clamp(0.0, 1.0),
                  minHeight: 5,
                  backgroundColor: StreamOxColors.bgSurface,
                  color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                ),
              ),
              const SizedBox(height: 8),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    '${streak.minutesStreamedToday.toStringAsFixed(0)} / ${streak.dailyGoalMinutes} min today',
                    style: StreamOxType.mono(size: 11.5, color: StreamOxColors.textMuted),
                  ),
                  Text(
                    streak.completedToday
                        ? 'Locked in'
                        : _fmtCountdown(streak.secondsUntilMidnight),
                    style: StreamOxType.mono(
                      size: 11.5,
                      color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.textMuted,
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 2. HOME PC PRE-FLIGHT & SAFE REMOTE GO LIVE
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text('PRE-FLIGHT & SAFE REMOTE GO LIVE', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              Wrap(
                spacing: 6,
                runSpacing: 6,
                children: [
                  _CheckPill(label: c.connected ? 'PC Online' : 'PC Offline', ok: c.connected),
                  _CheckPill(label: snap.ffmpegOk ? 'FFmpeg OK' : 'FFmpeg?', ok: snap.ffmpegOk),
                  _CheckPill(label: snap.micSignalOk ? 'Mic OK' : 'Check Mic', ok: snap.micSignalOk),
                  _CheckPill(
                    label: snap.configuredPlatforms.isEmpty
                        ? 'No Key'
                        : snap.configuredPlatforms.join(' · '),
                    ok: snap.configuredPlatforms.isNotEmpty,
                  ),
                ],
              ),
              const SizedBox(height: 12),
              TextField(
                controller: _titleCtrl,
                decoration: InputDecoration(
                  labelText: 'Stream Title',
                  hintText: snap.streamTitle.isEmpty ? 'Live on StreamOx' : snap.streamTitle,
                ),
              ),
              const SizedBox(height: 8),
              TextField(
                controller: _catCtrl,
                decoration: InputDecoration(
                  labelText: 'Category',
                  hintText: snap.activeCategory.isEmpty ? 'Just Chatting / IRL / CS2' : snap.activeCategory,
                ),
              ),
              const SizedBox(height: 14),
              StudioHoldButton(
                label: snap.isLive
                    ? trMob(c.lang, 'hold_end_live')
                    : trMob(c.lang, 'hold_go_live'),
                color: snap.isLive ? StreamOxColors.liveRed : acc.color,
                textColor: snap.isLive ? Colors.white : acc.onAccent,
                onConfirmed: () async {
                  if (snap.isLive) {
                    await c.safeRemoteStopLive();
                  } else {
                    await c.safeRemoteGoLive(
                      scene: snap.activeSceneId.isEmpty ? null : snap.activeSceneId,
                      category: _catCtrl.text.trim().isEmpty ? null : _catCtrl.text.trim(),
                      title: _titleCtrl.text.trim().isEmpty ? null : _titleCtrl.text.trim(),
                    );
                  }
                  if (context.mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(
                        content: Text(snap.isLive ? 'Stop Live sent to PC' : 'Safe Go Live dispatched'),
                        duration: const Duration(seconds: 2),
                      ),
                    );
                  }
                },
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 3. DIRECT PHONE BROADCASTER QUICK LAUNCH + SLEEP & PANIC
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text('STUDIO CONTROLS', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              StudioActionTile(
                label: 'Stream Directly From Phone Camera (RTMP / SRT)',
                icon: CupertinoIcons.video_camera_solid,
                active: widget.broadcast.isLive,
                activeColor: StreamOxColors.liveRed,
                onTap: () => Navigator.push(
                  context,
                  CupertinoPageRoute(
                    fullscreenDialog: true,
                    builder: (_) => PhoneStudioScreen(
                      client: c,
                      broadcast: widget.broadcast,
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: StudioActionTile(
                      label: snap.sleepModeActive ? 'Wake PC' : 'PC Sleep',
                      icon: snap.sleepModeActive ? CupertinoIcons.sun_max : CupertinoIcons.moon,
                      active: snap.sleepModeActive,
                      activeColor: StreamOxColors.emerald,
                      onTap: () => c.sendCmd({'cmd': 'toggle_sleep_mode'}),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: StudioActionTile(
                      label: snap.panicActive ? 'ALL CLEAR' : trMob(c.lang, 'panic_shield'),
                      icon: CupertinoIcons.shield_lefthalf_fill,
                      danger: true,
                      onTap: () {
                        HapticFeedback.heavyImpact();
                        c.sendCmd({
                          'cmd': snap.panicActive ? 'resume_panic' : 'trigger_panic',
                        });
                      },
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _CheckPill extends StatelessWidget {
  final String label;
  final bool ok;
  const _CheckPill({required this.label, required this.ok});

  @override
  Widget build(BuildContext context) {
    final col = ok ? StreamOxColors.emerald : StreamOxColors.amber;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: col.withValues(alpha: 0.1),
        border: Border.all(color: col.withValues(alpha: 0.35), width: 0.8),
        borderRadius: BorderRadius.circular(6),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 5.5,
            height: 5.5,
            decoration: BoxDecoration(shape: BoxShape.circle, color: col),
          ),
          const SizedBox(width: 5),
          Text(label, style: TextStyle(fontSize: 11, color: col, fontWeight: FontWeight.w600)),
        ],
      ),
    );
  }
}
