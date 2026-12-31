// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_blue_plus/flutter_blue_plus.dart';
import 'package:geolocator/geolocator.dart';

import '../services/broadcast_engine.dart';
import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';
import 'phone_studio_screen.dart';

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
  final MobileBroadcastEngine broadcast;

  const IrlTab({
    super.key,
    required this.client,
    required this.broadcast,
  });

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
    HapticFeedback.lightImpact();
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
    HapticFeedback.lightImpact();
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

  void _openCameraStudio() {
    HapticFeedback.lightImpact();
    Navigator.push(
      context,
      CupertinoPageRoute(
        fullscreenDialog: true,
        builder: (_) => PhoneStudioScreen(
          client: widget.client,
          broadcast: widget.broadcast,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.client;
    final b = widget.broadcast;
    final snap = c.snapshot;
    final acc = c.accent;
    final host = c.profile?.host ?? 'YOUR_HOME_PC_IP';
    final srtUrl = 'srt://$host:${b.srtPort}?mode=caller&latency=600000';
    final camUrl = c.profile != null
        ? '${c.profile!.httpBase}/irl-cam?token=${c.profile!.pin}'
        : 'Connect to Home PC first';

    return ListView(
      physics: studioScrollPhysics(context),
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 96),
      children: [
        // 1. DIRECT PHONE BROADCASTER STUDIO LAUNCHER
        StudioModule(
          borderColor: b.isLive ? StreamOxColors.liveRed.withValues(alpha: 0.6) : acc.color.withValues(alpha: 0.45),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Text('STREAM FROM PHONE', style: StreamOxType.sectionLabel()),
                  const Spacer(),
                  Text(
                    '${b.quality.label} · ${b.bitrateKbps}k',
                    style: StreamOxType.mono(size: 11, color: acc.color),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Row(
                children: BroadcastTarget.values.map((t) {
                  final sel = b.target == t;
                  return Expanded(
                    child: Padding(
                      padding: EdgeInsets.only(right: t == BroadcastTarget.directPlatform ? 8 : 0),
                      child: StudioActionTile(
                        label: t == BroadcastTarget.directPlatform
                            ? '${b.platform.label} RTMP'
                            : 'Home-PC SRT',
                        active: sel,
                        activeColor: acc.color,
                        activeTextColor: acc.onAccent,
                        onTap: () => b.setTarget(t),
                      ),
                    ),
                  );
                }).toList(),
              ),
              const SizedBox(height: 8),
              Text(
                b.target.subtitle,
                style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 12),
              ),
              const SizedBox(height: 12),
              GestureDetector(
                onTap: _openCameraStudio,
                child: Container(
                  height: 46,
                  decoration: BoxDecoration(
                    color: b.isLive ? StreamOxColors.liveRed : acc.color,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Icon(
                        CupertinoIcons.video_camera_solid,
                        size: 18,
                        color: b.isLive ? Colors.white : acc.onAccent,
                      ),
                      const SizedBox(width: 8),
                      Text(
                        b.isLive ? 'RETURN TO LIVE CAMERA HUD' : 'OPEN MOBILE CAMERA STUDIO',
                        style: TextStyle(
                          fontWeight: FontWeight.w800,
                          fontSize: 13,
                          letterSpacing: 0.4,
                          color: b.isLive ? Colors.white : acc.onAccent,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 2. HOME PC IRL TELEMETRY
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('HOME PC IRL TELEMETRY', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 12),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  _Metric(label: 'Signal', value: '${snap.irlSignalQuality}%'),
                  _Metric(label: 'IRL Rate', value: '${snap.irlBitrateKbps.round()}k'),
                  _Metric(label: 'Heart Rate', value: snap.heartRateBpm > 0 ? '${snap.heartRateBpm}' : '--'),
                  _Metric(
                    label: 'Status',
                    value: snap.irlFallbackActive ? 'BRB' : 'LIVE',
                    color: snap.irlFallbackActive ? StreamOxColors.amber : StreamOxColors.emerald,
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 3. LIVE GPS ANTI-DOX MAP & BLE HEART RATE
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text('IRL SENSORS · ANTI-DOX MAP & BLE BPM', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 10),
              Row(
                children: [
                  const Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text('Share Live GPS to Map', style: TextStyle(fontSize: 13.5, fontWeight: FontWeight.w600)),
                        SizedBox(height: 2),
                        Text('Auto-hides inside Home Privacy Zone', style: TextStyle(fontSize: 11.5, color: StreamOxColors.textMuted)),
                      ],
                    ),
                  ),
                  Switch.adaptive(value: _gpsSharing, onChanged: (_) => _toggleGps()),
                ],
              ),
              const SizedBox(height: 10),
              StudioActionTile(
                label: snap.mapHidden ? 'MAP HIDDEN — TAP TO SHOW' : 'HIDE IRL MAP NOW (ANTI-DOX)',
                icon: CupertinoIcons.location_slash,
                danger: snap.mapHidden,
                active: !snap.mapHidden,
                activeColor: StreamOxColors.bgSurface,
                activeTextColor: StreamOxColors.amber,
                onTap: () => c.sendCmd({'cmd': 'toggle_hide_map'}),
              ),
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Divider(),
              ),
              StudioActionTile(
                label: _hrDevice != null
                    ? 'Disconnect Heart Rate BLE'
                    : (_bleScanning ? 'Scanning BLE 0x180D...' : 'Connect Heart Rate Sensor (BLE)'),
                icon: CupertinoIcons.heart_fill,
                active: _hrDevice != null,
                activeColor: StreamOxColors.emerald,
                activeTextColor: Colors.white,
                onTap: _bleScanning ? null : _scanAndConnectBleHr,
              ),
              const SizedBox(height: 6),
              Text(_bleStatus, style: const TextStyle(color: StreamOxColors.textMuted, fontSize: 11.5)),
            ],
          ),
        ),
        const SizedBox(height: 12),

        // 4. EXTERNAL CAMERA SRT & PHONE CAM LINKS
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('EXTERNAL SRT (MOBLIN / LARIX) & BROWSER CAM', style: StreamOxType.sectionLabel()),
              const SizedBox(height: 8),
              SelectableText(srtUrl, style: StreamOxType.mono(size: 11.5)),
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  StudioActionTile(
                    label: 'Copy SRT URL',
                    icon: CupertinoIcons.doc_on_doc,
                    onTap: () {
                      Clipboard.setData(ClipboardData(text: srtUrl));
                      ScaffoldMessenger.of(context).showSnackBar(
                        const SnackBar(content: Text('Copied SRT URL')),
                      );
                    },
                  ),
                  StudioActionTile(
                    label: 'Copy /irl-cam Route',
                    icon: CupertinoIcons.link,
                    onTap: () {
                      Clipboard.setData(ClipboardData(text: camUrl));
                      ScaffoldMessenger.of(context).showSnackBar(
                        const SnackBar(content: Text('Copied /irl-cam route')),
                      );
                    },
                  ),
                ],
              ),
            ],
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
        Text(
          value,
          style: StreamOxType.mono(
            size: 16,
            weight: FontWeight.w800,
            color: color ?? StreamOxColors.textPrimary,
          ),
        ),
        const SizedBox(height: 3),
        Text(label, style: const TextStyle(fontSize: 11, color: StreamOxColors.textMuted)),
      ],
    );
  }
}
