// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

class ChatTab extends StatefulWidget {
  final StreamOxClient client;
  const ChatTab({super.key, required this.client});

  @override
  State<ChatTab> createState() => _ChatTabState();
}

class _ChatTabState extends State<ChatTab> {
  final _msgCtrl = TextEditingController();
  String _platformFilter = 'all';

  @override
  void dispose() {
    _msgCtrl.dispose();
    super.dispose();
  }

  void _send() {
    final t = _msgCtrl.text.trim();
    if (t.isEmpty) return;
    HapticFeedback.lightImpact();
    widget.client.sendCmd({'cmd': 'send_chat', 'text': t});
    _msgCtrl.clear();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final acc = c.accent;
    final filtered = snap.recentChat.where((m) {
      if (_platformFilter == 'all') return true;
      return m.platform.toLowerCase().contains(_platformFilter);
    }).toList();

    return Column(
      children: [
        // Top filter & mini-game quick strip
        Container(
          color: StreamOxColors.bgCard,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            physics: studioScrollPhysics(context),
            child: Row(
              children: [
                for (final pair in [('all', 'All'), ('twitch', 'T'), ('kick', 'K'), ('you', 'YT')])
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: StudioActionTile(
                      label: pair.$2,
                      active: _platformFilter == pair.$1,
                      activeColor: acc.color,
                      activeTextColor: acc.onAccent,
                      onTap: () => setState(() => _platformFilter = pair.$1),
                    ),
                  ),
                const SizedBox(width: 4),
                StudioActionTile(
                  label: c.outdoorBigFont ? 'Big Font ON' : 'Big Font',
                  active: c.outdoorBigFont,
                  onTap: c.toggleOutdoorFont,
                ),
                const SizedBox(width: 6),
                StudioActionTile(
                  label: 'Skip TTS',
                  onTap: () => c.sendCmd({'cmd': 'skip_tts'}),
                ),
                const SizedBox(width: 6),
                StudioActionTile(
                  label: 'Race',
                  onTap: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'race'}),
                ),
                const SizedBox(width: 6),
                StudioActionTile(
                  label: 'Trivia',
                  onTap: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'trivia'}),
                ),
                const SizedBox(width: 6),
                StudioActionTile(
                  label: 'Boss',
                  onTap: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'boss'}),
                ),
              ],
            ),
          ),
        ),
        const Divider(),

        // Unified Chat Stream
        Expanded(
          child: filtered.isEmpty
              ? const Center(
                  child: Text(
                    'Waiting for Twitch · Kick · YouTube chat...',
                    style: TextStyle(color: StreamOxColors.textMuted, fontSize: 13),
                  ),
                )
              : ListView.builder(
                  physics: studioScrollPhysics(context),
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                  itemCount: filtered.length,
                  itemBuilder: (ctx, i) {
                    final m = filtered[i];
                    final isKick = m.platform.toLowerCase().contains('kick');
                    final isYt = m.platform.toLowerCase().contains('you');
                    final badgeColor = isKick
                        ? const Color(0xFF53FC18)
                        : (isYt ? const Color(0xFFFF0033) : const Color(0xFF9146FF));
                    final badgeTxt = isKick ? 'K' : (isYt ? 'YT' : 'T');
                    final fs = c.outdoorBigFont ? 18.0 : 14.0;

                    return Container(
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                      decoration: BoxDecoration(
                        color: i.isOdd ? StreamOxColors.bgCard.withValues(alpha: 0.55) : Colors.transparent,
                        borderRadius: BorderRadius.circular(7),
                      ),
                      child: RichText(
                        text: TextSpan(
                          style: TextStyle(
                            fontSize: fs,
                            height: 1.35,
                            color: m.deleted ? StreamOxColors.textDim : StreamOxColors.textPrimary,
                            decoration: m.deleted ? TextDecoration.lineThrough : null,
                          ),
                          children: [
                            if (m.timestampHm.isNotEmpty)
                              TextSpan(
                                text: '${m.timestampHm} ',
                                style: StreamOxType.mono(size: 10.5, color: StreamOxColors.textDim),
                              ),
                            WidgetSpan(
                              alignment: PlaceholderAlignment.middle,
                              child: Container(
                                margin: const EdgeInsets.only(right: 6),
                                padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                                decoration: BoxDecoration(
                                  color: badgeColor.withValues(alpha: 0.18),
                                  borderRadius: BorderRadius.circular(4),
                                ),
                                child: Text(
                                  badgeTxt,
                                  style: TextStyle(
                                    color: badgeColor,
                                    fontSize: 9.5,
                                    fontWeight: FontWeight.w800,
                                  ),
                                ),
                              ),
                            ),
                            TextSpan(
                              text: '${m.user}  ',
                              style: TextStyle(fontWeight: FontWeight.w700, color: acc.color),
                            ),
                            TextSpan(text: m.text),
                          ],
                        ),
                      ),
                    );
                  },
                ),
        ),

        // Reply Composer (cleared above the frosted bottom navigation bar)
        Container(
          color: StreamOxColors.bgCard,
          padding: EdgeInsets.fromLTRB(
            12,
            8,
            12,
            MediaQuery.of(context).padding.bottom + 68,
          ),
          child: Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _msgCtrl,
                  onSubmitted: (_) => _send(),
                  decoration: const InputDecoration(hintText: 'Reply to chat...'),
                ),
              ),
              const SizedBox(width: 8),
              GestureDetector(
                onTap: _send,
                child: Container(
                  height: 42,
                  padding: const EdgeInsets.symmetric(horizontal: 14),
                  decoration: BoxDecoration(
                    color: acc.color,
                    borderRadius: BorderRadius.circular(9),
                  ),
                  child: Icon(CupertinoIcons.arrow_up, size: 18, color: acc.onAccent),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
