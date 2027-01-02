// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'package:camera/camera.dart';
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:mobile_scanner/mobile_scanner.dart';

import '../services/streamox_client.dart';
import '../theme/streamox_theme.dart';

/// StreamOx Mobile Phone Camera Companion: streams live JPEG frames over Wi-Fi
/// directly into StreamOx Desktop's native `PhoneCameraWidget` (default port 9847).
class CameraTab extends StatefulWidget {
  final StreamOxClient client;

  const CameraTab({super.key, required this.client});

  @override
  State<CameraTab> createState() => _CameraTabState();
}

class _CameraTabState extends State<CameraTab> {
  final _hostCtrl = TextEditingController();
  final _portCtrl = TextEditingController(text: '9847');

  List<CameraDescription> _cameras = const [];
  CameraController? _controller;
  int _camIdx = 0;
  bool _is1080p = false;
  bool _torchOn = false;
  bool _streaming = false;
  bool _scanningQr = false;
  bool _sendingFrame = false;
  int _qualityPct = 78;
  int _framesSent = 0;
  String? _statusMsg;
  Timer? _frameTimer;

  @override
  void initState() {
    super.initState();
    final prof = widget.client.profile;
    if (prof != null && prof.host.isNotEmpty) {
      _hostCtrl.text = prof.host;
    }
    _initCameras();
  }

  Future<void> _initCameras() async {
    try {
      final list = await availableCameras();
      if (!mounted) return;
      setState(() => _cameras = list);
      if (list.isNotEmpty) {
        await _openCamera(0);
      }
    } catch (e) {
      if (mounted) {
        setState(() => _statusMsg = 'Camera unavailable: $e');
      }
    }
  }

  Future<void> _openCamera(int index) async {
    if (_cameras.isEmpty) return;
    final old = _controller;
    _controller = null;
    await old?.dispose();

    final cam = _cameras[index % _cameras.length];
    final preset = _is1080p ? ResolutionPreset.veryHigh : ResolutionPreset.high;
    final ctrl = CameraController(
      cam,
      preset,
      enableAudio: false,
      imageFormatGroup: ImageFormatGroup.jpeg,
    );
    try {
      await ctrl.initialize();
      if (!mounted) {
        await ctrl.dispose();
        return;
      }
      setState(() {
        _camIdx = index % _cameras.length;
        _controller = ctrl;
        _torchOn = false;
        _statusMsg = null;
      });
    } catch (e) {
      await ctrl.dispose();
      if (mounted) {
        setState(() => _statusMsg = 'Failed to open camera: $e');
      }
    }
  }

  Future<void> _flipCamera() async {
    if (_cameras.length < 2) return;
    HapticFeedback.lightImpact();
    await _openCamera(_camIdx + 1);
  }

  Future<void> _toggleTorch() async {
    final ctrl = _controller;
    if (ctrl == null || !ctrl.value.isInitialized) return;
    HapticFeedback.lightImpact();
    try {
      final next = !_torchOn;
      await ctrl.setFlashMode(next ? FlashMode.torch : FlashMode.off);
      if (mounted) setState(() => _torchOn = next);
    } catch (_) {
      // Front lenses typically do not support torch mode
    }
  }

  Future<void> _toggleResolution() async {
    HapticFeedback.lightImpact();
    setState(() => _is1080p = !_is1080p);
    await _openCamera(_camIdx);
  }

  void _applyQrPayload(String raw) {
    final trimmed = raw.trim();
    final cleaned = trimmed
        .replaceFirst(RegExp(r'^streamox-cam://', caseSensitive: false), '')
        .replaceFirst(RegExp(r'^https?://', caseSensitive: false), '');
    final hostPort = cleaned.split('/').first;
    final parts = hostPort.split(':');
    if (parts.isNotEmpty && parts[0].isNotEmpty) {
      _hostCtrl.text = parts[0];
      if (parts.length >= 2 && int.tryParse(parts[1]) != null) {
        _portCtrl.text = parts[1];
      }
      setState(() {
        _scanningQr = false;
        _statusMsg = 'Paired with ${_hostCtrl.text}:${_portCtrl.text}';
      });
    }
  }

  void _toggleStreaming() {
    HapticFeedback.heavyImpact();
    if (_streaming) {
      _stopStreaming();
      return;
    }
    final host = _hostCtrl.text.trim();
    final port = int.tryParse(_portCtrl.text.trim()) ?? 9847;
    if (host.isEmpty) {
      setState(() => _statusMsg = 'Enter PC LAN IP or scan the Phone Camera QR code first.');
      return;
    }
    setState(() {
      _streaming = true;
      _framesSent = 0;
      _statusMsg = 'Streaming to $host:$port...';
    });

    final uri = Uri.parse('http://$host:$port/frame');
    // ~12–15 FPS low-overhead Wi-Fi JPEG push; skips if previous HTTP POST is still in flight
    _frameTimer = Timer.periodic(const Duration(milliseconds: 75), (_) async {
      if (!_streaming || _sendingFrame) return;
      final ctrl = _controller;
      if (ctrl == null || !ctrl.value.isInitialized || ctrl.value.isTakingPicture) {
        return;
      }
      _sendingFrame = true;
      try {
        final file = await ctrl.takePicture();
        final bytes = await file.readAsBytes();
        final resp = await http
            .post(
              uri,
              headers: {
                'Content-Type': 'image/jpeg',
                'X-StreamOx-Quality': '$_qualityPct',
              },
              body: bytes,
            )
            .timeout(const Duration(seconds: 2));
        if (mounted && resp.statusCode == 200) {
          setState(() {
            _framesSent++;
            _statusMsg = 'LIVE · $host:$port · $_framesSent frames';
          });
        }
      } catch (e) {
        if (mounted) {
          setState(() => _statusMsg = 'Waiting for PC receiver ($host:$port)...');
        }
      } finally {
        _sendingFrame = false;
      }
    });
  }

  void _stopStreaming() {
    _frameTimer?.cancel();
    _frameTimer = null;
    if (mounted) {
      setState(() {
        _streaming = false;
        _statusMsg = 'Camera stream stopped';
      });
    }
  }

  @override
  void dispose() {
    _frameTimer?.cancel();
    _controller?.dispose();
    _hostCtrl.dispose();
    _portCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final acc = widget.client.accent;
    final ctrl = _controller;

    if (_scanningQr) {
      return Scaffold(
        backgroundColor: StreamOxColors.bgBase,
        body: Stack(
          children: [
            MobileScanner(
              onDetect: (capture) {
                for (final code in capture.barcodes) {
                  final raw = code.rawValue;
                  if (raw != null && raw.isNotEmpty) {
                    _applyQrPayload(raw);
                    break;
                  }
                }
              },
            ),
            SafeArea(
              child: Align(
                alignment: Alignment.topRight,
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: CupertinoButton.filled(
                    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                    onPressed: () => setState(() => _scanningQr = false),
                    child: const Text('Cancel'),
                  ),
                ),
              ),
            ),
          ],
        ),
      );
    }

    return ListView(
      physics: studioScrollPhysics(context),
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 104),
      children: [
        // Live Camera Viewfinder
        ClipRRect(
          borderRadius: BorderRadius.circular(14),
          child: Container(
            height: 280,
            color: const Color(0xFF0A0A0D),
            child: Stack(
              fit: StackFit.expand,
              children: [
                if (ctrl != null && ctrl.value.isInitialized)
                  FittedBox(
                    fit: BoxFit.cover,
                    child: SizedBox(
                      width: ctrl.value.previewSize?.height ?? 720,
                      height: ctrl.value.previewSize?.width ?? 1280,
                      child: CameraPreview(ctrl),
                    ),
                  )
                else
                  const Center(
                    child: Text(
                      'Initializing Phone Camera...',
                      style: TextStyle(color: StreamOxColors.textMuted, fontSize: 13),
                    ),
                  ),
                // Top overlay controls (Lens Flip, Resolution, Torch)
                Positioned(
                  top: 10,
                  left: 10,
                  right: 10,
                  child: Row(
                    children: [
                      _overlayPill(
                        label: _is1080p ? '1080p' : '720p',
                        icon: CupertinoIcons.viewfinder,
                        onTap: _toggleResolution,
                      ),
                      const SizedBox(width: 8),
                      _overlayPill(
                        label: _torchOn ? 'Torch ON' : 'Torch',
                        icon: _torchOn ? CupertinoIcons.bolt_fill : CupertinoIcons.bolt,
                        active: _torchOn,
                        onTap: _toggleTorch,
                      ),
                      const Spacer(),
                      _overlayPill(
                        label: 'Flip',
                        icon: CupertinoIcons.camera_rotate,
                        onTap: _flipCamera,
                      ),
                    ],
                  ),
                ),
                if (_streaming)
                  Positioned(
                    bottom: 10,
                    left: 10,
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                      decoration: BoxDecoration(
                        color: StreamOxColors.liveRed.withValues(alpha: 0.92),
                        borderRadius: BorderRadius.circular(999),
                      ),
                      child: const Text(
                        '● STREAMING TO PC',
                        style: TextStyle(
                          color: Colors.white,
                          fontSize: 10.5,
                          fontWeight: FontWeight.w800,
                          letterSpacing: 0.6,
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 14),

        // Connection Target Module
        StudioModule(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Text('PHONE CAMERA RECEIVER', style: StreamOxType.sectionLabel()),
                  const Spacer(),
                  GestureDetector(
                    onTap: () {
                      HapticFeedback.lightImpact();
                      setState(() => _scanningQr = true);
                    },
                    child: Row(
                      children: [
                        Icon(CupertinoIcons.qrcode_viewfinder, size: 16, color: acc.color),
                        const SizedBox(width: 4),
                        Text(
                          'Scan QR',
                          style: TextStyle(
                            color: acc.color,
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    flex: 3,
                    child: TextField(
                      controller: _hostCtrl,
                      style: const TextStyle(color: StreamOxColors.textPrimary, fontSize: 13.5),
                      decoration: const InputDecoration(
                        labelText: 'Desktop LAN IP',
                        hintText: '192.168.1.42',
                        isDense: true,
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    flex: 1,
                    child: TextField(
                      controller: _portCtrl,
                      keyboardType: TextInputType.number,
                      style: const TextStyle(color: StreamOxColors.textPrimary, fontSize: 13.5),
                      decoration: const InputDecoration(
                        labelText: 'Port',
                        isDense: true,
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  const Text(
                    'JPEG Quality',
                    style: TextStyle(color: StreamOxColors.textMuted, fontSize: 12.5),
                  ),
                  Expanded(
                    child: Slider(
                      value: _qualityPct.toDouble(),
                      min: 40,
                      max: 95,
                      divisions: 11,
                      activeColor: acc.color,
                      onChanged: (v) => setState(() => _qualityPct = v.round()),
                    ),
                  ),
                  Text(
                    '$_qualityPct%',
                    style: StreamOxType.mono(size: 12, color: StreamOxColors.textPrimary),
                  ),
                ],
              ),
              if (_statusMsg != null) ...[
                const SizedBox(height: 6),
                Text(
                  _statusMsg!,
                  style: TextStyle(
                    color: _streaming ? acc.color : StreamOxColors.textMuted,
                    fontSize: 12,
                  ),
                ),
              ],
              const SizedBox(height: 12),
              GestureDetector(
                onTap: _toggleStreaming,
                child: Container(
                  height: 46,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: _streaming ? StreamOxColors.liveRed : acc.color,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Text(
                    _streaming ? 'Stop Streaming Camera' : 'Start Streaming Camera',
                    style: TextStyle(
                      color: _streaming ? Colors.white : acc.onAccent,
                      fontSize: 14,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _overlayPill({
    required String label,
    required IconData icon,
    required VoidCallback onTap,
    bool active = false,
  }) {
    return GestureDetector(
      onTap: onTap,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        decoration: BoxDecoration(
          color: active
              ? widget.client.accent.color.withValues(alpha: 0.9)
              : Colors.black.withValues(alpha: 0.62),
          borderRadius: BorderRadius.circular(999),
          border: Border.all(color: Colors.white.withValues(alpha: 0.16), width: 0.8),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 14, color: active ? widget.client.accent.onAccent : Colors.white),
            const SizedBox(width: 5),
            Text(
              label,
              style: TextStyle(
                color: active ? widget.client.accent.onAccent : Colors.white,
                fontSize: 11.5,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
