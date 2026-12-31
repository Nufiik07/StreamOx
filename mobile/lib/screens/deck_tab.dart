// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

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
      physics: studioScrollPhysics(context),
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 96),
      children: [
        // 1. SCENES SWITCHER
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('SCENES', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              if (snap.scenes.isEmpty)
                const Text(
                  'No scenes yet — create one on StreamOx Desktop.',
                  style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12),
                )
              else
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: snap.scenes.map((s) {
                    final active = s.id == snap.activeSceneId;
                    return StudioActionTile(
                      label: s.name,
                      active: active,
                      activeColor: acc.color,
                      activeTextColor: acc.onAccent,
                      onTap: () => client.sendCmd({'cmd': 'switch_scene', 'scene_id': s.id}),
                    );
                  }).toList(),
                ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 2. INSTANT REPLAY, CLIPS, RECORD & PET
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('REPLAY · CLIPS · TIMER · PET', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  StudioActionTile(
                    label: 'Replay 0.5x',
                    icon: CupertinoIcons.gobackward_15,
                    active: true,
                    activeColor: acc.color,
                    activeTextColor: acc.onAccent,
                    onTap: () => client.sendCmd({'cmd': 'trigger_instant_replay', 'speed': 0.5}),
                  ),
                  StudioActionTile(
                    label: 'Save 9:16 Clip',
                    icon: CupertinoIcons.film,
                    onTap: () => client.sendCmd({'cmd': 'save_clip'}),
                  ),
                  StudioActionTile(
                    label: snap.isRecording ? 'Stop Rec' : 'Record',
                    icon: CupertinoIcons.smallcircle_fill_circle,
                    danger: snap.isRecording,
                    onTap: () => client.sendCmd({'cmd': 'toggle_record'}),
                  ),
                  StudioActionTile(
                    label: 'Timer +1m',
                    onTap: () => client.sendCmd({'cmd': 'timer_add_secs', 'secs': 60}),
                  ),
                  StudioActionTile(
                    label: 'Timer +5m',
                    onTap: () => client.sendCmd({'cmd': 'timer_add_secs', 'secs': 300}),
                  ),
                  StudioActionTile(
                    label: 'Feed Pet',
                    onTap: () => client.sendCmd({'cmd': 'pet_action', 'action': 'feed'}),
                  ),
                  StudioActionTile(
                    label: 'Pet',
                    onTap: () => client.sendCmd({'cmd': 'pet_action', 'action': 'pet'}),
                  ),
                  StudioActionTile(
                    label: 'Play',
                    onTap: () => client.sendCmd({'cmd': 'pet_action', 'action': 'play'}),
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 3. LIVE WASAPI AUDIO MIXER
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('AUDIO MIXER · WASAPI', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 8),
              if (snap.audioStrips.isEmpty)
                const Text(
                  'Connect to StreamOx Desktop to control live audio channels.',
                  style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12),
                )
              else
                for (final st in snap.audioStrips)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                st.label,
                                style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13),
                              ),
                            ),
                            Text(
                              '${st.gainPct.round()}%',
                              style: StreamOxType.mono(size: 11.5, color: StreamOxColors.textMuted),
                            ),
                            const SizedBox(width: 8),
                            StudioActionTile(
                              label: st.vodTrack ? 'VOD' : 'SAFE',
                              active: !st.vodTrack,
                              activeColor: StreamOxColors.emerald,
                              onTap: () => client.sendCmd({'cmd': 'toggle_strip_vod', 'strip_id': st.id}),
                            ),
                            const SizedBox(width: 6),
                            GestureDetector(
                              onTap: () {
                                HapticFeedback.lightImpact();
                                client.sendCmd({'cmd': 'toggle_strip_mute', 'strip_id': st.id});
                              },
                              child: Container(
                                width: 34,
                                height: 34,
                                decoration: BoxDecoration(
                                  color: st.muted
                                      ? StreamOxColors.liveRed.withValues(alpha: 0.16)
                                      : StreamOxColors.bgSurface,
                                  borderRadius: BorderRadius.circular(8),
                                  border: Border.all(
                                    color: st.muted ? StreamOxColors.liveRed : StreamOxColors.border,
                                    width: 0.8,
                                  ),
                                ),
                                child: Icon(
                                  st.muted ? CupertinoIcons.volume_off : CupertinoIcons.volume_up,
                                  size: 16,
                                  color: st.muted ? StreamOxColors.liveRed : StreamOxColors.textPrimary,
                                ),
                              ),
                            ),
                          ],
                        ),
                        Slider(
                          value: st.gainPct.clamp(0.0, 150.0),
                          min: 0,
                          max: 150,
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
        const SizedBox(height: 12),

        // 4. SOUNDBOARD & MACROS
        if (snap.soundClips.isNotEmpty) ...[
          StudioModule(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('SOUNDBOARD', style: StreamOxType.sectionLabel()),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: snap.soundClips
                      .map((c) => StudioActionTile(
                            label: c.name,
                            icon: CupertinoIcons.music_note_2,
                            onTap: () => client.sendCmd({'cmd': 'trigger_sound', 'id_or_name': c.id}),
                          ))
                      .toList(),
                ),
              ],
            ),
          ),
          const SizedBox(height: 12),
        ],
        if (snap.macros.isNotEmpty)
          StudioModule(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('MACROS', style: StreamOxType.sectionLabel()),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: snap.macros
                      .map((m) => StudioActionTile(
                            label: m.name,
                            icon: CupertinoIcons.bolt,
                            onTap: () => client.sendCmd({'cmd': 'run_macro', 'macro_id': m.id}),
                          ))
                      .toList(),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
