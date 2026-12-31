// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

import '../models/streamox_models.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'connect_screen.dart';

class SettingsTab extends StatefulWidget {
  final StreamOxClient client;
  const SettingsTab({super.key, required this.client});

  @override
  State<SettingsTab> createState() => _SettingsTabState();
}

class _SettingsTabState extends State<SettingsTab> {
  late final TextEditingController _macCtrl;

  @override
  void initState() {
    super.initState();
    _macCtrl = TextEditingController(text: widget.client.wolMac);
  }

  @override
  void dispose() {
    _macCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final p = c.profile;

    return ListView(
      padding: const EdgeInsets.all(14),
      children: [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Row(
                  children: [
                    Text('HOME PC CONNECTION', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                    Spacer(),
                    BetaBadge(),
                  ],
                ),
                const SizedBox(height: 8),
                Text(
                  p != null ? '${p.httpBase}  (${c.connected ? "Connected" : "Reconnecting..."})' : 'Not paired',
                  style: const TextStyle(fontFamily: 'monospace', fontSize: 12.5),
                ),
                const SizedBox(height: 10),
                Row(
                  children: [
                    FilledButton(
                      style: FilledButton.styleFrom(backgroundColor: c.accent.color, foregroundColor: c.accent.onAccent),
                      onPressed: () => Navigator.push(
                        context,
                        MaterialPageRoute(builder: (_) => ConnectScreen(client: c)),
                      ),
                      child: const Text('Re-Pair / Scan QR'),
                    ),
                    const SizedBox(width: 8),
                    if (p != null)
                      OutlinedButton(
                        onPressed: () => c.disconnectAndClear(),
                        child: const Text('Forget PC'),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // WAKE-ON-LAN
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('WAKE-ON-LAN (WAKE SLEEPING HOME PC)', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 10),
                TextField(
                  controller: _macCtrl,
                  decoration: const InputDecoration(
                    labelText: 'Home PC MAC Address',
                    hintText: 'AA:BB:CC:DD:EE:FF',
                  ),
                  onChanged: c.setWolMac,
                ),
                const SizedBox(height: 10),
                OutlinedButton.icon(
                  onPressed: () async {
                    await c.setWolMac(_macCtrl.text);
                    final msg = await c.sendWakeOnLan();
                    if (context.mounted) {
                      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
                    }
                  },
                  icon: const Icon(Icons.power_settings_new),
                  label: const Text('Send Wake-on-LAN Magic Packet'),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // NO DAY OFF REMINDER SCHEDULE
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('NO DAY OFF PUSH REMINDER', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 8),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(
                    'Daily reminder at ${c.reminderHour.toString().padLeft(2, "0")}:${c.reminderMinute.toString().padLeft(2, "0")}',
                  ),
                  subtitle: const Text('Fires only if today\'s stream goal is not completed yet.', style: TextStyle(fontSize: 12, color: StreamOxColors.textMuted)),
                  trailing: OutlinedButton(
                    onPressed: () async {
                      final picked = await showTimePicker(
                        context: context,
                        initialTime: TimeOfDay(hour: c.reminderHour, minute: c.reminderMinute),
                      );
                      if (picked != null) {
                        await c.setReminderSchedule(picked.hour, picked.minute);
                      }
                    },
                    child: const Text('Change'),
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // ACCENT & LANGUAGE
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('PLATFORM ACCENT & LANGUAGE', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: PlatformAccent.values.map((a) {
                    return ChoiceChip(
                      label: Text(a.label),
                      selected: c.accent == a,
                      selectedColor: a.color,
                      labelStyle: TextStyle(color: c.accent == a ? a.onAccent : StreamOxColors.textPrimary),
                      onSelected: (_) => c.setAccent(a),
                    );
                  }).toList(),
                ),
                const SizedBox(height: 12),
                Wrap(
                  spacing: 8,
                  children: AppLang.values.map((l) {
                    return ChoiceChip(
                      label: Text('${l.code} · ${l.label}'),
                      selected: c.lang == l,
                      onSelected: (_) => c.setLang(l),
                    );
                  }).toList(),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // ABOUT & BETA FEEDBACK
        const Card(
          child: Padding(
            padding: EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('STREAMOX MOBILE v1.5.0-beta.1', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
                SizedBox(height: 4),
                Text(
                  '© 2026 StreamOx Studio (Nufiiik) · GNU AGPL-3.0-only\nReport beta feedback & issues at https://github.com/Nufiik07/streamox/issues',
                  style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
