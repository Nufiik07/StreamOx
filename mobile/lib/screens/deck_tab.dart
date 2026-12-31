// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

class DeckTab extends StatelessWidget {
  final StreamOxClient client;
  const DeckTab({super.key, required this.client});

  @override
  Widget build(BuildContext context) {
    final snap = client.snapshot;
    final acc = client.accent;

    return ListView(
      padding: const EdgeInsets.all(14),
      children: [
        // 1. SCENES GRID
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('SCENES', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 8),
                if (snap.scenes.isEmpty)
                  const Text('No scenes yet — create one on StreamOx Desktop.', style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12))
                else
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: snap.scenes.map((s) {
                      final active = s.id == snap.activeSceneId;
                      return ChoiceChip(
                        label: Text(s.name),
                        selected: active,
                        selectedColor: acc.color,
                        labelStyle: TextStyle(
                          color: active ? acc.onAccent : StreamOxColors.textPrimary,
                          fontWeight: FontWeight.w600,
                        ),
                        onSelected: (_) => client.sendCmd({'cmd': 'switch_scene', 'scene_id': s.id}),
                      );
                    }).toList(),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 2. INSTANT REPLAY, CLIP, RECORD & TIMER
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('INSTANT REPLAY, CLIPS & TIMER', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    FilledButton.icon(
                      style: FilledButton.styleFrom(backgroundColor: acc.color, foregroundColor: acc.onAccent),
                      onPressed: () => client.sendCmd({'cmd': 'trigger_instant_replay', 'speed': 0.5}),
                      icon: const Icon(Icons.replay, size: 17),
                      label: const Text('Instant Replay 0.5x'),
                    ),
                    OutlinedButton.icon(
                      onPressed: () => client.sendCmd({'cmd': 'save_clip'}),
                      icon: const Icon(Icons.movie_creation_outlined, size: 17),
                      label: const Text('Save 9:16 Clip'),
                    ),
                    OutlinedButton.icon(
                      onPressed: () => client.sendCmd({'cmd': 'toggle_record'}),
                      icon: Icon(
                        Icons.fiber_manual_record,
                        size: 16,
                        color: snap.isRecording ? StreamOxColors.liveRed : StreamOxColors.textMuted,
                      ),
                      label: Text(snap.isRecording ? 'Stop Rec' : 'Record'),
                    ),
                    OutlinedButton(
                      onPressed: () => client.sendCmd({'cmd': 'timer_add_secs', 'secs': 60}),
                      child: const Text('Timer +1m'),
                    ),
                    OutlinedButton(
                      onPressed: () => client.sendCmd({'cmd': 'timer_add_secs', 'secs': 300}),
                      child: const Text('Timer +5m'),
                    ),
                    OutlinedButton(
                      onPressed: () => client.sendCmd({'cmd': 'pet_action', 'action': 'feed'}),
                      child: const Text('Feed Pet'),
                    ),
                    OutlinedButton(
                      onPressed: () => client.sendCmd({'cmd': 'pet_action', 'action': 'pet'}),
                      child: const Text('Pet'),
                    ),
                    OutlinedButton(
                      onPressed: () => client.sendCmd({'cmd': 'pet_action', 'action': 'play'}),
                      child: const Text('Play Pet'),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 3. LIVE AUDIO MIXER STRIPS
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('AUDIO MIXER (WASAPI)', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 8),
                for (final st in snap.audioStrips)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(child: Text(st.label, style: const TextStyle(fontWeight: FontWeight.w600))),
                            TextButton(
                              onPressed: () => client.sendCmd({'cmd': 'toggle_strip_vod', 'strip_id': st.id}),
                              child: Text(
                                st.vodTrack ? 'VOD ON' : 'NO VOD',
                                style: TextStyle(
                                  color: st.vodTrack ? StreamOxColors.textMuted : StreamOxColors.emerald,
                                  fontSize: 11,
                                ),
                              ),
                            ),
                            IconButton(
                              icon: Icon(
                                st.muted ? Icons.volume_off : Icons.volume_up,
                                color: st.muted ? StreamOxColors.liveRed : StreamOxColors.textPrimary,
                              ),
                              onPressed: () => client.sendCmd({'cmd': 'toggle_strip_mute', 'strip_id': st.id}),
                            ),
                          ],
                        ),
                        Slider(
                          value: st.gainPct.clamp(0.0, 150.0),
                          min: 0,
                          max: 150,
                          activeColor: acc.color,
                          onChanged: (v) => client.sendCmd({
                            'cmd': 'set_strip_gain',
                            'strip_id': st.id,
                            'gain_pct': v,
                          }),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 4. SOUNDBOARD & MACROS
        if (snap.soundClips.isNotEmpty) ...[
          Card(
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('SOUNDBOARD / BLERPS', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: snap.soundClips
                        .map((c) => OutlinedButton(
                              onPressed: () => client.sendCmd({'cmd': 'trigger_sound', 'id_or_name': c.id}),
                              child: Text(c.name),
                            ))
                        .toList(),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
        ],
        if (snap.macros.isNotEmpty)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('MULTI-ACTION MACROS', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: snap.macros
                        .map((m) => OutlinedButton(
                              onPressed: () => client.sendCmd({'cmd': 'run_macro', 'macro_id': m.id}),
                              child: Text(m.name),
                            ))
                        .toList(),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
