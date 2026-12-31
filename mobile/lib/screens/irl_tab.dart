// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_blue_plus/flutter_blue_plus.dart';
import 'package:geolocator/geolocator.dart';

import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

/// Standard Bluetooth GATT Heart Rate Service (`0x180D`) & Measurement (`0x2A37`).
final Guid _hrServiceUuid = Guid('0000180d-0000-1000-8000-00805f9b34fb');
final Guid _hrCharUuid = Guid('00002a37-0000-1000-8000-00805f9b34fb');

int? parseBleHeartRate(List<int> bytes) {
  if (bytes.isEmpty) return null;
  final flags = bytes[0];
  int bpm;
  if ((flags & 0x01) != 0) {
    if (bytes.length < 3) return null;
    bpm = bytes[1] | (bytes[2] << 8);
  } else {
    if (bytes.length < 2) return null;
    bpm = bytes[1];
  }
  return (bpm >= 30 && bpm <= 240) ? bpm : null;
}

class IrlTab extends StatefulWidget {
  final StreamOxClient client;
  const IrlTab({super.key, required this.client});

  @override
  State<IrlTab> createState() => _IrlTabState();
}

class _IrlTabState extends State<IrlTab> {
  StreamSubscription<Position>? _gpsSub;
  StreamSubscription<List<int>>? _hrSub;
  BluetoothDevice? _hrDevice;
  bool _gpsSharing = false;
  bool _bleScanning = false;
  String _bleStatus = 'Not connected';

  @override
  void dispose() {
    _gpsSub?.cancel();
    _hrSub?.cancel();
    _hrDevice?.disconnect();
    super.dispose();
  }

  Future<void> _toggleGps() async {
    if (_gpsSharing) {
      await _gpsSub?.cancel();
      setState(() => _gpsSharing = false);
      return;
    }
    var perm = await Geolocator.checkPermission();
    if (perm == LocationPermission.denied) {
      perm = await Geolocator.requestPermission();
    }
    if (perm == LocationPermission.denied || perm == LocationPermission.deniedForever) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Location permission is required for Live IRL Map.')),
        );
      }
      return;
    }
    _gpsSub = Geolocator.getPositionStream(
      locationSettings: const LocationSettings(
        accuracy: LocationAccuracy.high,
        distanceFilter: 8,
      ),
    ).listen((pos) {
      widget.client.sendCmd({
        'cmd': 'irl_gps_update',
        'lat': pos.latitude,
        'lon': pos.longitude,
        'speed_kmh': (pos.speed * 3.6).clamp(0.0, 240.0),
        'city': 'IRL GPS',
      });
    });
    setState(() => _gpsSharing = true);
  }

  Future<void> _scanAndConnectBleHr() async {
    if (_hrDevice != null) {
      await _hrSub?.cancel();
      await _hrDevice?.disconnect();
      setState(() {
        _hrDevice = null;
        _bleStatus = 'Disconnected';
      });
      return;
    }
    setState(() {
      _bleScanning = true;
      _bleStatus = 'Scanning BLE 0x180D Heart Rate sensors...';
    });
    try {
      await FlutterBluePlus.startScan(
        withServices: [_hrServiceUuid],
        timeout: const Duration(seconds: 6),
      );
      final results = await FlutterBluePlus.scanResults.firstWhere(
        (list) => list.isNotEmpty,
        orElse: () => [],
      );
      await FlutterBluePlus.stopScan();
      if (results.isEmpty) {
        setState(() {
          _bleScanning = false;
          _bleStatus = 'No BLE Heart Rate strap/watch found nearby.';
        });
        return;
      }
      final dev = results.first.device;
      await dev.connect(autoConnect: false);
      final services = await dev.discoverServices();
      for (final svc in services) {
        if (svc.uuid == _hrServiceUuid) {
          for (final ch in svc.characteristics) {
            if (ch.uuid == _hrCharUuid) {
              await ch.setNotifyValue(true);
              _hrSub = ch.lastValueStream.listen((bytes) {
                final bpm = parseBleHeartRate(bytes);
                if (bpm != null) {
                  widget.client.sendCmd({
                    'cmd': 'heart_rate_sample',
                    'bpm': bpm,
                    'source': dev.platformName.isEmpty ? 'BLE HR' : dev.platformName,
                  });
                }
              });
            }
          }
        }
      }
      setState(() {
        _hrDevice = dev;
        _bleScanning = false;
        _bleStatus = 'Connected: ${dev.platformName.isEmpty ? dev.remoteId : dev.platformName}';
      });
    } catch (e) {
      setState(() {
        _bleScanning = false;
        _bleStatus = 'BLE error: $e';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final snap = c.snapshot;
    final host = c.profile?.host ?? 'YOUR_HOME_PC_IP';
    final srtUrl = 'srt://$host:9998?mode=caller&latency=2000000';
    final camUrl = c.profile != null
        ? '${c.profile!.httpBase}/irl-cam?token=${c.profile!.pin}'
        : 'Connect to Home PC first';

    return ListView(
      padding: const EdgeInsets.all(14),
      children: [
        // 1. HOME PC IRL TELEMETRY
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('HOME PC IRL TELEMETRY', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 10),
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceAround,
                  children: [
                    _Metric(label: 'Signal', value: '${snap.irlSignalQuality}%'),
                    _Metric(label: 'IRL Bitrate', value: '${snap.irlBitrateKbps.round()}k'),
                    _Metric(label: 'Heart Rate', value: snap.heartRateBpm > 0 ? '${snap.heartRateBpm} BPM' : '--'),
                    _Metric(
                      label: 'Fallback',
                      value: snap.irlFallbackActive ? 'AUTO-BRB' : 'LIVE',
                      color: snap.irlFallbackActive ? StreamOxColors.amber : StreamOxColors.emerald,
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 2. LIVE GPS ANTI-DOX MAP & BLE HEART RATE
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const Text('IRL SENSORS (ANTI-DOX MAP & BLE HEART RATE)', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 10),
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: const Text('Share Live GPS to IRL Map'),
                  subtitle: const Text('Auto-hides inside your Home Privacy Zone', style: TextStyle(fontSize: 12, color: StreamOxColors.textMuted)),
                  value: _gpsSharing,
                  onChanged: (_) => _toggleGps(),
                ),
                OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    foregroundColor: snap.mapHidden ? Colors.white : StreamOxColors.amber,
                    backgroundColor: snap.mapHidden ? StreamOxColors.liveRed : null,
                  ),
                  onPressed: () => c.sendCmd({'cmd': 'toggle_hide_map'}),
                  icon: const Icon(Icons.location_off_outlined),
                  label: Text(snap.mapHidden ? 'MAP HIDDEN — TAP TO SHOW' : 'HIDE MAP NOW (ANTI-DOX)'),
                ),
                const Divider(height: 24, color: StreamOxColors.border),
                FilledButton.icon(
                  style: FilledButton.styleFrom(
                    backgroundColor: _hrDevice != null ? StreamOxColors.emerald : c.accent.color,
                    foregroundColor: _hrDevice != null ? Colors.white : c.accent.onAccent,
                  ),
                  onPressed: _bleScanning ? null : _scanAndConnectBleHr,
                  icon: const Icon(Icons.favorite_border),
                  label: Text(_hrDevice != null
                      ? 'Disconnect Heart Rate BLE'
                      : (_bleScanning ? 'Scanning BLE...' : 'Connect Heart Rate Sensor (BLE 0x180D)')),
                ),
                const SizedBox(height: 6),
                Text(_bleStatus, style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 12)),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        // 3. SRT & DUAL-PHONE CAMERA SETUP
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text('EXTERNAL CAMERA (MOBLIN / LARIX) & PHONE CAM', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StreamOxColors.textMuted)),
                const SizedBox(height: 8),
                SelectableText(srtUrl, style: const TextStyle(fontFamily: 'monospace', fontSize: 12, color: StreamOxColors.textPrimary)),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  children: [
                    OutlinedButton.icon(
                      onPressed: () {
                        Clipboard.setData(ClipboardData(text: srtUrl));
                        ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Copied SRT URL!')));
                      },
                      icon: const Icon(Icons.copy, size: 16),
                      label: const Text('Copy SRT URL'),
                    ),
                    OutlinedButton.icon(
                      onPressed: () {
                        Clipboard.setData(ClipboardData(text: camUrl));
                        ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Copied /irl-cam URL!')));
                      },
                      icon: const Icon(Icons.videocam_outlined, size: 16),
                      label: const Text('Copy Phone Cam Route'),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _Metric extends StatelessWidget {
  final String label;
  final String value;
  final Color? color;
  const _Metric({required this.label, required this.value, this.color});

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Text(value, style: TextStyle(fontWeight: FontWeight.w800, fontSize: 16, color: color ?? StreamOxColors.textPrimary)),
        const SizedBox(height: 2),
        Text(label, style: const TextStyle(fontSize: 11, color: StreamOxColors.textMuted)),
      ],
    );
  }
}
