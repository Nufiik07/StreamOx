// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/cupertino.dart';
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

  Future<void> _openLanguagePicker(StreamOxClient c) async {
    final searchCtrl = TextEditingController();
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: StreamOxColors.bgCard,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(18)),
        side: BorderSide(color: StreamOxColors.border, width: 0.8),
      ),
      builder: (ctx) {
        return StatefulBuilder(
          builder: (ctx, setSheetState) {
            final q = searchCtrl.text.trim().toLowerCase();
            final list = AppLang.values.where((l) {
              if (q.isEmpty) return true;
              return l.displayLabel.toLowerCase().contains(q) || l.isoCode.contains(q);
            }).toList();
            return SizedBox(
              height: MediaQuery.of(ctx).size.height * 0.65,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(16, 14, 16, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text('${trMob(c.lang, "language").toUpperCase()} (26)', style: StreamOxType.sectionLabel()),
                    const SizedBox(height: 10),
                    TextField(
                      controller: searchCtrl,
                      onChanged: (_) => setSheetState(() {}),
                      decoration: InputDecoration(
                        hintText: trMob(c.lang, 'search_language'),
                        prefixIcon: const Icon(CupertinoIcons.search, size: 17, color: StreamOxColors.textMuted),
                      ),
                    ),
                    const SizedBox(height: 10),
                    Expanded(
                      child: ListView.builder(
                        physics: studioScrollPhysics(ctx),
                        itemCount: list.length,
                        itemBuilder: (_, idx) {
                          final l = list[idx];
                          final active = c.lang == l;
                          return ListTile(
                            dense: true,
                            shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
                            tileColor: active ? c.accent.color.withValues(alpha: 0.14) : null,
                            title: Text(
                              l.displayLabel,
                              style: TextStyle(
                                fontWeight: active ? FontWeight.w700 : FontWeight.w500,
                                color: active ? c.accent.color : StreamOxColors.textPrimary,
                              ),
                            ),
                            trailing: active ? Icon(CupertinoIcons.check_mark, size: 16, color: c.accent.color) : null,
                            onTap: () {
                              c.setLang(l);
                              Navigator.pop(ctx);
                            },
                          );
                        },
                      ),
                    ),
                  ],
                ),
              ),
            );
          },
        );
      },
    );
    searchCtrl.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final p = c.profile;
    final acc = c.accent;

    return ListView(
      physics: studioScrollPhysics(context),
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 96),
      children: [
        // 1. HOME PC CONNECTION
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Text('HOME PC CONNECTION', style: StreamOxType.sectionLabel()),
                  const Spacer(),
                  const BetaBadge(),
                ],
              ),
              const SizedBox(height: 8),
              Text(
                p != null
                    ? '${p.httpBase}  ·  ${c.connected ? "Connected" : "Reconnecting..."}'
                    : 'Standalone Phone Mode (Not paired to PC)',
                style: StreamOxType.mono(size: 12),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  StudioActionTile(
                    label: 'Re-Pair / Scan QR',
                    icon: CupertinoIcons.qrcode_viewfinder,
                    active: true,
                    activeColor: acc.color,
                    activeTextColor: acc.onAccent,
                    onTap: () => Navigator.push(
                      context,
                      CupertinoPageRoute(builder: (_) => ConnectScreen(client: c)),
                    ),
                  ),
                  if (p != null)
                    StudioActionTile(
                      label: 'Forget PC',
                      onTap: () => c.disconnectAndClear(),
                    ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 2. WAKE-ON-LAN
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('WAKE-ON-LAN · HOME PC', style: StreamOxType.sectionLabel()),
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
              StudioActionTile(
                label: 'Send Wake-on-LAN Packet',
                icon: CupertinoIcons.power,
                onTap: () async {
                  await c.setWolMac(_macCtrl.text);
                  final msg = await c.sendWakeOnLan();
                  if (context.mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
                  }
                },
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 3. NO DAY OFF PUSH REMINDER
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('NO DAY OFF PUSH REMINDER', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Daily at ${c.reminderHour.toString().padLeft(2, "0")}:${c.reminderMinute.toString().padLeft(2, "0")}',
                          style: StreamOxType.mono(size: 14, weight: FontWeight.w700),
                        ),
                        const SizedBox(height: 2),
                        const Text(
                          'Only notifies if today\'s stream goal is not complete.',
                          style: TextStyle(fontSize: 11.5, color: StreamOxColors.textMuted),
                        ),
                      ],
                    ),
                  ),
                  StudioActionTile(
                    label: 'Change',
                    onTap: () async {
                      final picked = await showTimePicker(
                        context: context,
                        initialTime: TimeOfDay(hour: c.reminderHour, minute: c.reminderMinute),
                      );
                      if (picked != null) {
                        await c.setReminderSchedule(picked.hour, picked.minute);
                      }
                    },
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 4. ACCENT & LANGUAGE
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('PLATFORM ACCENT & LANGUAGE', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: PlatformAccent.values.map((a) {
                  return StudioActionTile(
                    label: a.label,
                    active: c.accent == a,
                    activeColor: a.color,
                    activeTextColor: a.onAccent,
                    onTap: () => c.setAccent(a),
                  );
                }).toList(),
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(trMob(c.lang, 'language'), style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                        const SizedBox(height: 2),
                        Text(c.lang.displayLabel, style: StreamOxType.mono(size: 12, color: acc.color)),
                      ],
                    ),
                  ),
                  StudioActionTile(
                    label: 'Choose (26)',
                    icon: CupertinoIcons.globe,
                    active: true,
                    activeColor: acc.color,
                    activeTextColor: acc.onAccent,
                    onTap: () => _openLanguagePicker(c),
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 5. OWNERSHIP & LICENSE
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('STREAMOX MOBILE v1.5.0-BETA', style: StreamOxType.mono(size: 12, weight: FontWeight.w700)),
              const SizedBox(height: 6),
              const Text(
                '© 2026 StreamOx Studio (Nufiiik) · GNU AGPL-3.0-only\nDirect Phone Broadcaster + Home-PC Remote Studio\nhttps://github.com/Nufiik07/streamox',
                style: TextStyle(color: StreamOxColors.textMuted, fontSize: 11.5, height: 1.45),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
