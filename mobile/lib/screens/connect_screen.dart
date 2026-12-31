// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../models/streamox_models.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

class ConnectScreen extends StatefulWidget {
  final StreamOxClient client;
  const ConnectScreen({super.key, required this.client});

  @override
  State<ConnectScreen> createState() => _ConnectScreenState();
}

class _ConnectScreenState extends State<ConnectScreen> {
  final _hostCtrl = TextEditingController();
  final _portCtrl = TextEditingController(text: '8787');
  final _pinCtrl = TextEditingController();
  bool _useHttps = false;
  bool _scanning = false;
  String? _err;

  @override
  void initState() {
    super.initState();
    final p = widget.client.profile;
    if (p != null) {
      _hostCtrl.text = p.host;
      _portCtrl.text = p.port.toString();
      _pinCtrl.text = p.pin;
      _useHttps = p.useHttps;
    }
  }

  @override
  void dispose() {
    _hostCtrl.dispose();
    _portCtrl.dispose();
    _pinCtrl.dispose();
    super.dispose();
  }

  Future<void> _connectManual() async {
    final host = _hostCtrl.text.trim();
    final port = int.tryParse(_portCtrl.text.trim()) ?? 8787;
    final pin = _pinCtrl.text.trim();
    if (host.isEmpty || pin.isEmpty) {
      setState(() => _err = 'Enter Host/IP and 6-char Owner PIN from StreamOx Desktop.');
      return;
    }
    setState(() => _err = null);
    await widget.client.saveProfileAndConnect(
      PcConnectionProfile(host: host, port: port, pin: pin, useHttps: _useHttps),
    );
    if (mounted && Navigator.canPop(context)) {
      Navigator.pop(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final acc = widget.client.accent;
    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            Text(acc.brandPrefix),
            Text('Ox', style: TextStyle(color: acc.color)),
            const SizedBox(width: 8),
            const BetaBadge(),
          ],
        ),
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const Text(
                    'PAIR WITH STREAMOX DESKTOP',
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w700,
                      color: StreamOxColors.textMuted,
                      letterSpacing: 0.8,
                    ),
                  ),
                  const SizedBox(height: 8),
                  const Text(
                    'Open Mobile Remote on your PC (LAN, Tailscale 4G/5G, or Cloudflare Quick Tunnel) and scan the QR code.',
                    style: TextStyle(color: StreamOxColors.textMuted, fontSize: 13),
                  ),
                  const SizedBox(height: 14),
                  if (_scanning)
                    SizedBox(
                      height: 240,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(10),
                        child: MobileScanner(
                          onDetect: (capture) {
                            for (final barcode in capture.barcodes) {
                              final raw = barcode.rawValue;
                              if (raw == null) continue;
                              final parsed = PcConnectionProfile.parseQrUrl(raw);
                              if (parsed != null) {
                                setState(() => _scanning = false);
                                widget.client.saveProfileAndConnect(parsed);
                                if (mounted && Navigator.canPop(context)) {
                                  Navigator.pop(context);
                                }
                                break;
                              }
                            }
                          },
                        ),
                      ),
                    )
                  else
                    FilledButton.icon(
                      style: FilledButton.styleFrom(
                        backgroundColor: acc.color,
                        foregroundColor: acc.onAccent,
                        padding: const EdgeInsets.symmetric(vertical: 14),
                      ),
                      onPressed: () => setState(() => _scanning = true),
                      icon: const Icon(Icons.qr_code_scanner),
                      label: const Text('Scan Desktop QR Code'),
                    ),
                  if (_scanning) ...[
                    const SizedBox(height: 8),
                    OutlinedButton(
                      onPressed: () => setState(() => _scanning = false),
                      child: const Text('Cancel Scanner'),
                    ),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 14),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const Text(
                    'MANUAL CONNECTION (LAN / TAILSCALE / TUNNEL)',
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w700,
                      color: StreamOxColors.textMuted,
                      letterSpacing: 0.8,
                    ),
                  ),
                  const SizedBox(height: 12),
                  TextField(
                    controller: _hostCtrl,
                    decoration: const InputDecoration(
                      labelText: 'PC IP / Tailscale IP / Hostname',
                      hintText: '192.168.1.42 or 100.x.y.z',
                    ),
                  ),
                  const SizedBox(height: 10),
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _portCtrl,
                          keyboardType: TextInputType.number,
                          decoration: const InputDecoration(labelText: 'Port'),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: TextField(
                          controller: _pinCtrl,
                          textCapitalization: TextCapitalization.characters,
                          decoration: const InputDecoration(
                            labelText: 'Owner PIN',
                            hintText: 'AB12CD',
                          ),
                        ),
                      ),
                    ],
                  ),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Use HTTPS / WSS (Cloudflare Tunnel)', style: TextStyle(fontSize: 13)),
                    value: _useHttps,
                    onChanged: (v) => setState(() => _useHttps = v),
                  ),
                  if (_err != null) ...[
                    const SizedBox(height: 6),
                    Text(_err!, style: const TextStyle(color: StreamOxColors.liveRed, fontSize: 12)),
                  ],
                  const SizedBox(height: 10),
                  FilledButton(
                    style: FilledButton.styleFrom(
                      backgroundColor: StreamOxColors.bgSurface,
                      foregroundColor: StreamOxColors.textPrimary,
                      side: const BorderSide(color: StreamOxColors.border),
                      padding: const EdgeInsets.symmetric(vertical: 14),
                    ),
                    onPressed: _connectManual,
                    child: const Text('Connect to Home PC'),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
