// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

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
    widget.client.sendCmd({'cmd': 'send_chat', 'text': t});
    _msgCtrl.clear();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final filtered = snap.recentChat.where((m) {
      if (_platformFilter == 'all') return true;
      return m.platform.toLowerCase().contains(_platformFilter);
    }).toList();

    return Column(
      children: [
        // Top filter + Mini-Game & TTS bar
        Container(
          color: StreamOxColors.bgCard,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                for (final pair in [('all', 'All'), ('twitch', 'T'), ('kick', 'K'), ('you', 'YT')])
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: ChoiceChip(
                      label: Text(pair.$2),
                      selected: _platformFilter == pair.$1,
                      onSelected: (_) => setState(() => _platformFilter = pair.$1),
                    ),
                  ),
                const SizedBox(width: 6),
                ActionChip(
                  label: Text(c.outdoorBigFont ? 'Big Font ON' : 'Big Font'),
                  onPressed: c.toggleOutdoorFont,
                ),
                const SizedBox(width: 6),
                ActionChip(
                  label: const Text('Skip TTS'),
                  onPressed: () => c.sendCmd({'cmd': 'skip_tts'}),
                ),
                const SizedBox(width: 6),
                ActionChip(
                  label: const Text('Chat Race'),
                  onPressed: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'race'}),
                ),
                const SizedBox(width: 6),
                ActionChip(
                  label: const Text('Trivia'),
                  onPressed: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'trivia'}),
                ),
                const SizedBox(width: 6),
                ActionChip(
                  label: const Text('Boss Fight'),
                  onPressed: () => c.sendCmd({'cmd': 'start_mini_game', 'kind': 'boss'}),
                ),
              ],
            ),
          ),
        ),
        const Divider(height: 1, color: StreamOxColors.border),

        // Chat Messages
        Expanded(
          child: filtered.isEmpty
              ? const Center(
                  child: Text(
                    'Waiting for Twitch / Kick / YouTube chat messages...',
                    style: TextStyle(color: StreamOxColors.textMuted),
                  ),
                )
              : ListView.builder(
                  padding: const EdgeInsets.all(10),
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

                    return Padding(
                      padding: const EdgeInsets.only(bottom: 8),
                      child: RichText(
                        text: TextSpan(
                          style: TextStyle(
                            fontSize: fs,
                            color: m.deleted ? StreamOxColors.textDim : StreamOxColors.textPrimary,
                            decoration: m.deleted ? TextDecoration.lineThrough : null,
                          ),
                          children: [
                            WidgetSpan(
                              alignment: PlaceholderAlignment.middle,
                              child: Container(
                                margin: const EdgeInsets.only(right: 6),
                                padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                                decoration: BoxDecoration(
                                  color: badgeColor.withValues(alpha: 0.2),
                                  borderRadius: BorderRadius.circular(4),
                                ),
                                child: Text(
                                  badgeTxt,
                                  style: TextStyle(
                                    color: badgeColor,
                                    fontSize: 10,
                                    fontWeight: FontWeight.w800,
                                  ),
                                ),
                              ),
                            ),
                            TextSpan(
                              text: '${m.user}: ',
                              style: TextStyle(fontWeight: FontWeight.w700, color: c.accent.color),
                            ),
                            TextSpan(text: m.text),
                          ],
                        ),
                      ),
                    );
                  },
                ),
        ),

        // Reply Composer
        Container(
          color: StreamOxColors.bgCard,
          padding: const EdgeInsets.fromLTRB(10, 8, 10, 10),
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
              FilledButton(
                style: FilledButton.styleFrom(
                  backgroundColor: c.accent.color,
                  foregroundColor: c.accent.onAccent,
                ),
                onPressed: _send,
                child: const Text('Send'),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
