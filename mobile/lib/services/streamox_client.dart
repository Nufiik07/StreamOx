// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:shared_preferences/shared_preferences.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

import '../models/streamox_models.dart';
import '../theme/streamox_theme.dart';
import 'notification_service.dart';

/// Builds a standard 102-byte Wake-on-LAN Magic Packet (`6x 0xFF` + `16x MAC`).
Uint8List buildWolMagicPacket(String macAddress) {
  final clean = macAddress.replaceAll(RegExp(r'[^0-9A-Fa-f]'), '');
  if (clean.length != 12) {
    throw const FormatException('MAC address must contain 12 hex characters (e.g. AA:BB:CC:DD:EE:FF)');
  }
  final mac = List<int>.generate(
    6,
    (i) => int.parse(clean.substring(i * 2, i * 2 + 2), radix: 16),
  );
  final packet = Uint8List(102);
  for (var i = 0; i < 6; i++) {
    packet[i] = 0xFF;
  }
  for (var rep = 0; rep < 16; rep++) {
    for (var b = 0; b < 6; b++) {
      packet[6 + rep * 6 + b] = mac[b];
    }
  }
  return packet;
}

class StreamOxClient extends ChangeNotifier {
  PcConnectionProfile? profile;
  RemoteSnapshot snapshot = const RemoteSnapshot();
  bool connected = false;
  bool connecting = false;
  String? lastNotice;
  String? lastError;

  PlatformAccent accent = PlatformAccent.modernBlue;
  AppLang lang = AppLang.en;
  String wolMac = '';
  int reminderHour = 19;
  int reminderMinute = 0;
  bool outdoorBigFont = false;

  WebSocketChannel? _channel;
  StreamSubscription? _sub;
  Timer? _reconnectTimer;
  bool _disposed = false;

  Future<void> loadSavedPreferences() async {
    final prefs = await SharedPreferences.getInstance();
    final host = prefs.getString('pc_host') ?? '';
    final port = prefs.getInt('pc_port') ?? 8787;
    final pin = prefs.getString('pc_pin') ?? '';
    final https = prefs.getBool('pc_https') ?? false;
    final accentIdx = prefs.getInt('accent_idx') ?? 0;
    final savedLangCode = prefs.getString('lang_code');
    wolMac = prefs.getString('wol_mac') ?? '';
    reminderHour = prefs.getInt('reminder_hour') ?? 19;
    reminderMinute = prefs.getInt('reminder_minute') ?? 0;
    outdoorBigFont = prefs.getBool('outdoor_big_font') ?? false;

    if (accentIdx >= 0 && accentIdx < PlatformAccent.values.length) {
      accent = PlatformAccent.values[accentIdx];
    }
    if (savedLangCode != null && savedLangCode.isNotEmpty) {
      lang = parseLocaleTag(savedLangCode) ?? detectSystemLanguage();
    } else {
      lang = detectSystemLanguage();
    }
    if (host.isNotEmpty && pin.isNotEmpty) {
      profile = PcConnectionProfile(host: host, port: port, pin: pin, useHttps: https);
      connect();
    }
    notifyListeners();
  }

  Future<void> saveProfileAndConnect(PcConnectionProfile p) async {
    profile = p;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('pc_host', p.host);
    await prefs.setInt('pc_port', p.port);
    await prefs.setString('pc_pin', p.pin);
    await prefs.setBool('pc_https', p.useHttps);
    connect();
    notifyListeners();
  }

  Future<void> disconnectAndClear() async {
    disconnect();
    profile = null;
    final prefs = await SharedPreferences.getInstance();
    await prefs.remove('pc_host');
    await prefs.remove('pc_pin');
    notifyListeners();
  }

  Future<void> setAccent(PlatformAccent a) async {
    accent = a;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setInt('accent_idx', a.index);
    notifyListeners();
  }

  Future<void> setLang(AppLang l) async {
    lang = l;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('lang_code', l.isoCode);
    notifyListeners();
  }

  Future<void> setWolMac(String mac) async {
    wolMac = mac.trim();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('wol_mac', wolMac);
    notifyListeners();
  }

  Future<void> setReminderSchedule(int hour, int minute) async {
    reminderHour = hour.clamp(0, 23);
    reminderMinute = minute.clamp(0, 59);
    final prefs = await SharedPreferences.getInstance();
    await prefs.setInt('reminder_hour', reminderHour);
    await prefs.setInt('reminder_minute', reminderMinute);
    await NotificationService.instance.scheduleStreakReminder(
      streak: snapshot.streak,
      hour: reminderHour,
      minute: reminderMinute,
    );
    notifyListeners();
  }

  void toggleOutdoorFont() {
    outdoorBigFont = !outdoorBigFont;
    notifyListeners();
  }

  void connect() {
    final p = profile;
    if (p == null || !p.isValid) return;
    _reconnectTimer?.cancel();
    _sub?.cancel();
    _channel?.sink.close();
    connecting = true;
    lastError = null;
    notifyListeners();

    try {
      final ch = WebSocketChannel.connect(Uri.parse(p.wsUrl));
      _channel = ch;
      _sub = ch.stream.listen(
        (raw) {
          if (!connected) {
            connected = true;
            connecting = false;
            lastError = null;
          }
          _handleMessage(raw.toString());
        },
        onError: (err) {
          connected = false;
          connecting = false;
          lastError = 'Connection error: $err';
          notifyListeners();
          _scheduleReconnect();
        },
        onDone: () {
          connected = false;
          connecting = false;
          notifyListeners();
          _scheduleReconnect();
        },
      );
    } catch (e) {
      connected = false;
      connecting = false;
      lastError = 'Could not connect: $e';
      notifyListeners();
      _scheduleReconnect();
    }
  }

  void disconnect() {
    _reconnectTimer?.cancel();
    _sub?.cancel();
    _channel?.sink.close();
    _channel = null;
    connected = false;
    connecting = false;
    notifyListeners();
  }

  void _scheduleReconnect() {
    if (_disposed || profile == null) return;
    _reconnectTimer?.cancel();
    _reconnectTimer = Timer(const Duration(seconds: 3), () {
      if (!_disposed && profile != null && !connected) {
        connect();
      }
    });
  }

  void _handleMessage(String raw) {
    try {
      final decoded = jsonDecode(raw) as Map<String, dynamic>;
      final type = decoded['type'] as String?;
      if (type == 'snapshot' && decoded['data'] is Map<String, dynamic>) {
        final next = RemoteSnapshot.fromJson(decoded['data'] as Map<String, dynamic>);
        final streakChanged =
            next.streak.completedToday != snapshot.streak.completedToday ||
                next.streak.currentStreakDays != snapshot.streak.currentStreakDays;
        snapshot = next;
        if (streakChanged) {
          NotificationService.instance.scheduleStreakReminder(
            streak: snapshot.streak,
            hour: reminderHour,
            minute: reminderMinute,
          );
        }
        notifyListeners();
      } else if (type == 'notice') {
        lastNotice = decoded['text'] as String?;
        notifyListeners();
      }
    } catch (_) {}
  }

  void sendCmd(Map<String, dynamic> cmd) {
    if (_channel == null || !connected) return;
    _channel!.sink.add(jsonEncode(cmd));
  }

  Future<Map<String, dynamic>?> fetchPreflight() async {
    final p = profile;
    if (p == null) return null;
    final res = await http
        .get(
          Uri.parse('${p.httpBase}/api/remote/preflight'),
          headers: {'X-StreamOx-Token': p.pin},
        )
        .timeout(const Duration(seconds: 5));
    if (res.statusCode == 200) {
      return jsonDecode(res.body) as Map<String, dynamic>;
    }
    return null;
  }

  Future<bool> safeRemoteGoLive({String? scene, String? category, String? title}) async {
    final p = profile;
    if (p == null) return false;
    final res = await http
        .post(
          Uri.parse('${p.httpBase}/api/remote/go-live'),
          headers: {
            'Content-Type': 'application/json',
            'X-StreamOx-Token': p.pin,
          },
          body: jsonEncode({
            'scene': scene,
            'category': category,
            'title': title,
            'confirm_hold': true,
          }),
        )
        .timeout(const Duration(seconds: 6));
    return res.statusCode == 200;
  }

  Future<bool> safeRemoteStopLive() async {
    final p = profile;
    if (p == null) return false;
    final res = await http
        .post(
          Uri.parse('${p.httpBase}/api/remote/stop-live'),
          headers: {'X-StreamOx-Token': p.pin},
        )
        .timeout(const Duration(seconds: 6));
    return res.statusCode == 200;
  }

  /// Sends a Wake-on-LAN UDP Magic Packet on local LAN (`255.255.255.255:9`).
  Future<String> sendWakeOnLan() async {
    if (wolMac.trim().isEmpty) {
      return 'Enter your Home PC MAC address first.';
    }
    try {
      final packet = buildWolMagicPacket(wolMac);
      final socket = await RawDatagramSocket.bind(InternetAddress.anyIPv4, 0);
      socket.broadcastEnabled = true;
      socket.send(packet, InternetAddress('255.255.255.255'), 9);
      socket.close();
      return 'Wake-on-LAN magic packet sent to $wolMac!';
    } catch (e) {
      return 'Wake-on-LAN failed: $e';
    }
  }

  @override
  void dispose() {
    _disposed = true;
    disconnect();
    super.dispose();
  }
}
