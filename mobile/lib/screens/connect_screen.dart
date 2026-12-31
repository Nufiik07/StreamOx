// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../models/streamox_models.dart';
import '../services/broadcast_engine.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'phone_studio_screen.dart';

class ConnectScreen extends StatefulWidget {
  final StreamOxClient client;
  final MobileBroadcastEngine? broadcast;

  const ConnectScreen({
    super.key,
    required this.client,
    this.broadcast,
  });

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
    HapticFeedback.lightImpact();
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
    final engine = widget.broadcast ?? MobileBroadcastEngine();

    return Scaffold(
      backgroundColor: StreamOxColors.bgBase,
      appBar: AppBar(
        backgroundColor: StreamOxColors.bgBase,
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(0.8),
          child: Container(height: 0.8, color: StreamOxColors.border),
        ),
        title: Row(
          children: [
            Text(acc.brandPrefix, style: const TextStyle(fontWeight: FontWeight.w700)),
            Text('Ox', style: TextStyle(color: acc.color, fontWeight: FontWeight.w800)),
            const SizedBox(width: 8),
            const BetaBadge(),
          ],
        ),
      ),
      body: ListView(
        physics: studioScrollPhysics(context),
        padding: const EdgeInsets.all(16),
        children: [
          // 1. DIRECT PHONE STREAMER (NO PC NEEDED)
          StudioModule(
            borderColor: acc.color.withValues(alpha: 0.45),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text('DIRECT PHONE BROADCASTER', style: StreamOxType.sectionLabel()),
                const SizedBox(height: 6),
                const Text(
                  'Go live straight from your phone camera to Twitch, Kick, or YouTube — no PC required.',
                  style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12.5),
                ),
                const SizedBox(height: 12),
                GestureDetector(
                  onTap: () {
                    HapticFeedback.lightImpact();
                    Navigator.push(
                      context,
                      CupertinoPageRoute(
                        fullscreenDialog: true,
                        builder: (_) => PhoneStudioScreen(
                          client: widget.client,
                          broadcast: engine,
                        ),
                      ),
                    );
                  },
                  child: Container(
                    height: 46,
                    decoration: BoxDecoration(
                      color: acc.color,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        Icon(CupertinoIcons.video_camera_solid, size: 18, color: acc.onAccent),
                        const SizedBox(width: 8),
                        Text(
                          'Stream Directly From Phone',
                          style: TextStyle(
                            color: acc.onAccent,
                            fontWeight: FontWeight.w700,
                            fontSize: 13.5,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 14),

          // 2. QR PAIR WITH STREAMOX DESKTOP
          StudioModule(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text('PAIR WITH STREAMOX DESKTOP', style: StreamOxType.sectionLabel()),
                const SizedBox(height: 6),
                const Text(
                  'Open Mobile Remote on your Home PC (LAN, Tailscale 4G/5G, or Cloudflare Tunnel) and scan the QR code.',
                  style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12.5),
                ),
                const SizedBox(height: 12),
                if (_scanning)
                  SizedBox(
                    height: 230,
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(10),
                      child: MobileScanner(
                        onDetect: (capture) {
                          for (final barcode in capture.barcodes) {
                            final raw = barcode.rawValue;
                            if (raw == null) continue;
                            final parsed = PcConnectionProfile.parseQrUrl(raw);
                            if (parsed != null) {
                              HapticFeedback.heavyImpact();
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
                  StudioActionTile(
                    label: 'Scan Desktop QR Code',
                    icon: CupertinoIcons.qrcode_viewfinder,
                    onTap: () => setState(() => _scanning = true),
                  ),
                if (_scanning) ...[
                  const SizedBox(height: 8),
                  StudioActionTile(
                    label: 'Cancel Scanner',
                    onTap: () => setState(() => _scanning = false),
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(height: 14),

          // 3. MANUAL PAIRING
          StudioModule(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text('MANUAL CONNECTION', style: StreamOxType.sectionLabel()),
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
                const SizedBox(height: 8),
                Row(
                  children: [
                    const Expanded(
                      child: Text('Use HTTPS / WSS (Cloudflare Tunnel)', style: TextStyle(fontSize: 12.5)),
                    ),
                    Switch.adaptive(
                      value: _useHttps,
                      onChanged: (v) => setState(() => _useHttps = v),
                    ),
                  ],
                ),
                if (_err != null) ...[
                  const SizedBox(height: 6),
                  Text(_err!, style: const TextStyle(color: StreamOxColors.liveRed, fontSize: 12)),
                ],
                const SizedBox(height: 10),
                StudioActionTile(
                  label: 'Connect to Home PC',
                  icon: CupertinoIcons.desktopcomputer,
                  onTap: _connectManual,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
