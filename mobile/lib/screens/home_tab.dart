// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'package:flutter/material.dart';

import '../models/streamox_models.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

class HomeTab extends StatefulWidget {
  final StreamOxClient client;
  const HomeTab({super.key, required this.client});

  @override
  State<HomeTab> createState() => _HomeTabState();
}

class _HomeTabState extends State<HomeTab> {
  final _titleCtrl = TextEditingController();
  final _catCtrl = TextEditingController();
  double _holdProgress = 0.0;
  Timer? _holdTimer;

  @override
  void dispose() {
    _holdTimer?.cancel();
    _titleCtrl.dispose();
    _catCtrl.dispose();
    super.dispose();
  }

  void _startHold() {
    _holdTimer?.cancel();
    setState(() => _holdProgress = 0.02);
    const stepMs = 40;
    const totalMs = 2000;
    _holdTimer = Timer.periodic(const Duration(milliseconds: stepMs), (t) async {
      final next = _holdProgress + (stepMs / totalMs);
      if (next >= 1.0) {
        t.cancel();
        setState(() => _holdProgress = 0.0);
        final snap = widget.client.snapshot;
        if (snap.isLive) {
          await widget.client.safeRemoteStopLive();
        } else {
          await widget.client.safeRemoteGoLive(
            scene: snap.activeSceneId.isEmpty ? null : snap.activeSceneId,
            category: _catCtrl.text.trim().isEmpty ? null : _catCtrl.text.trim(),
            title: _titleCtrl.text.trim().isEmpty ? null : _titleCtrl.text.trim(),
          );
        }
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(snap.isLive ? 'Stop Live sent to PC' : 'Safe Go Live dispatched!'),
              duration: const Duration(seconds: 2),
            ),
          );
        }
      } else {
        setState(() => _holdProgress = next);
      }
    });
  }

  void _cancelHold() {
    _holdTimer?.cancel();
    if (_holdProgress > 0) setState(() => _holdProgress = 0.0);
  }

  String _fmtCountdown(int secs) {
    final h = secs ~/ 3600;
    final m = (secs % 3600) ~/ 60;
    return '${h}h ${m}m left today';
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final streak = snap.streak;
    final acc = c.accent;

    return ListView(
      padding: const EdgeInsets.all(14),
      children: [
        // 1. NO DAY OFF STREAK CARD
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Icon(
                      Icons.local_fire_department,
                      color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                    ),
                    const SizedBox(width: 6),
                    Text(
                      trMob(c.lang, 'no_day_off'),
                      style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 14),
                    ),
                    const Spacer(),
                    Text(
                      '${streak.currentStreakDays}d',
                      style: TextStyle(
                        fontWeight: FontWeight.w900,
                        fontSize: 20,
                        color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                ClipRRect(
                  borderRadius: BorderRadius.circular(4),
                  child: LinearProgressIndicator(
                    value: streak.progressPct.clamp(0.0, 1.0),
                    minHeight: 7,
                    backgroundColor: StreamOxColors.bgBase,
                    color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.amber,
                  ),
                ),
                const SizedBox(height: 8),
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text(
                      '${streak.minutesStreamedToday.toStringAsFixed(0)} / ${streak.dailyGoalMinutes} min today',
                      style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 12),
                    ),
                    Text(
                      streak.completedToday
                          ? 'Completed today!'
                          : _fmtCountdown(streak.secondsUntilMidnight),
                      style: TextStyle(
                        color: streak.completedToday ? StreamOxColors.emerald : StreamOxColors.textMuted,
                        fontSize: 12,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 2. PRE-FLIGHT CHECK STRIP
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text(
                  'PRE-FLIGHT CHECK',
                  style: TextStyle(
                    fontSize: 11,
                    fontWeight: FontWeight.w700,
                    color: StreamOxColors.textMuted,
                  ),
                ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    _CheckChip(label: c.connected ? 'PC Online' : 'PC Offline', ok: c.connected),
                    _CheckChip(label: snap.ffmpegOk ? 'FFmpeg OK' : 'FFmpeg?', ok: snap.ffmpegOk),
                    _CheckChip(label: snap.micSignalOk ? 'Mic OK' : 'Check Mic', ok: snap.micSignalOk),
                    _CheckChip(
                      label: snap.configuredPlatforms.isEmpty
                          ? 'No Platform Key'
                          : snap.configuredPlatforms.join(' + '),
                      ok: snap.configuredPlatforms.isNotEmpty,
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                TextField(
                  controller: _titleCtrl,
                  decoration: InputDecoration(
                    labelText: 'Stream Title (optional override)',
                    hintText: snap.streamTitle.isEmpty ? 'Chill stream on StreamOx' : snap.streamTitle,
                  ),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _catCtrl,
                  decoration: InputDecoration(
                    labelText: 'Category',
                    hintText: snap.activeCategory.isEmpty ? 'Just Chatting / CS2 / IRL' : snap.activeCategory,
                  ),
                ),
                const SizedBox(height: 14),

                // 3. TACTILE 2-SECOND HOLD-TO-GO-LIVE SAFETY BUTTON
                GestureDetector(
                  onTapDown: (_) => _startHold(),
                  onTapUp: (_) => _cancelHold(),
                  onTapCancel: _cancelHold,
                  child: Container(
                    height: 54,
                    decoration: BoxDecoration(
                      color: snap.isLive ? StreamOxColors.liveRed : acc.color,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    clipBehavior: Clip.antiAlias,
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        if (_holdProgress > 0)
                          FractionallySizedBox(
                            alignment: Alignment.centerLeft,
                            widthFactor: _holdProgress.clamp(0.0, 1.0),
                            child: Container(color: Colors.white.withValues(alpha: 0.28)),
                          ),
                        Center(
                          child: Text(
                            _holdProgress > 0
                                ? 'KEEP HOLDING... ${(2.0 * (1.0 - _holdProgress)).toStringAsFixed(1)}s'
                                : (snap.isLive
                                    ? trMob(c.lang, 'hold_end_live')
                                    : trMob(c.lang, 'hold_go_live')),
                            style: TextStyle(
                              fontWeight: FontWeight.w800,
                              fontSize: 14,
                              color: snap.isLive ? Colors.white : acc.onAccent,
                              letterSpacing: 0.6,
                            ),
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
        const SizedBox(height: 12),

        // 4. PERFORMANCE SLEEP & GLOBAL PANIC SHIELD
        Row(
          children: [
            Expanded(
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  padding: const EdgeInsets.symmetric(vertical: 14),
                  side: BorderSide(
                    color: snap.sleepModeActive ? StreamOxColors.emerald : StreamOxColors.border,
                  ),
                ),
                onPressed: () => c.sendCmd({'cmd': 'toggle_sleep_mode'}),
                icon: Icon(
                  snap.sleepModeActive ? Icons.wb_sunny_outlined : Icons.bedtime_outlined,
                  size: 18,
                ),
                label: Text(snap.sleepModeActive ? 'Wake PC Studio' : 'PC Perf Sleep'),
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: FilledButton.icon(
                style: FilledButton.styleFrom(
                  backgroundColor: StreamOxColors.liveRed,
                  foregroundColor: Colors.white,
                  padding: const EdgeInsets.symmetric(vertical: 14),
                ),
                onPressed: () => c.sendCmd({
                  'cmd': snap.panicActive ? 'resume_panic' : 'trigger_panic',
                }),
                icon: const Icon(Icons.shield_outlined, size: 18),
                label: Text(snap.panicActive ? 'ALL CLEAR' : trMob(c.lang, 'panic_shield')),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class _CheckChip extends StatelessWidget {
  final String label;
  final bool ok;
  const _CheckChip({required this.label, required this.ok});

  @override
  Widget build(BuildContext context) {
    final col = ok ? StreamOxColors.emerald : StreamOxColors.amber;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: col.withValues(alpha: 0.12),
        border: Border.all(color: col.withValues(alpha: 0.45)),
        borderRadius: BorderRadius.circular(6),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(ok ? Icons.check_circle : Icons.warning_amber_rounded, size: 13, color: col),
          const SizedBox(width: 4),
          Text(label, style: TextStyle(fontSize: 11.5, color: col, fontWeight: FontWeight.w600)),
        ],
      ),
    );
  }
}
