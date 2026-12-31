// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter_test/flutter_test.dart';
import 'package:streamox_mobile/l10n/app_localizations.dart';
import 'package:streamox_mobile/main.dart';
import 'package:streamox_mobile/models/streamox_models.dart';
import 'package:streamox_mobile/screens/irl_tab.dart';
import 'package:streamox_mobile/services/broadcast_engine.dart';
import 'package:streamox_mobile/services/streamox_client.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('Parses StreamOx Desktop QR URL into connection profile', () {
    final p = PcConnectionProfile.parseQrUrl('http://192.168.1.42:8787/?token=AB12CD');
    expect(p, isNotNull);
    expect(p!.host, '192.168.1.42');
    expect(p.port, 8787);
    expect(p.pin, 'AB12CD');
    expect(p.useHttps, isFalse);

    final cf = PcConnectionProfile.parseQrUrl('https://demo.trycloudflare.com/?token=XY99ZZ');
    expect(cf, isNotNull);
    expect(cf!.useHttps, isTrue);
    expect(cf.port, 443);
  });

  test('Builds valid 102-byte Wake-on-LAN magic packet', () {
    final pkt = buildWolMagicPacket('AA:BB:CC:DD:EE:FF');
    expect(pkt.length, 102);
    for (var i = 0; i < 6; i++) {
      expect(pkt[i], 0xFF);
    }
    expect(pkt[6], 0xAA);
    expect(pkt[11], 0xFF);
    expect(pkt[96], 0xAA);
    expect(pkt[101], 0xFF);
  });

  test('Parses BLE 0x2A37 Heart Rate GATT payloads (8-bit and 16-bit)', () {
    expect(parseBleHeartRate([0x00, 88]), 88);
    expect(parseBleHeartRate([0x01, 142, 0x00]), 142);
    expect(parseBleHeartRate([0x00, 12]), isNull);
  });

  test('MobileBroadcastEngine redacts RTMP keys, builds SRT URLs, and handles Panic Shield', () async {
    final eng = MobileBroadcastEngine();
    await eng.saveBroadcastSettings(
      newTarget: BroadcastTarget.directPlatform,
      newPlatform: DirectPlatform.twitch,
      newStreamKey: 'live_SECRET_999',
      newQuality: BroadcastQuality.p1080_60,
      newBitrateKbps: 6000,
    );
    expect(eng.buildOutboundUrl(), 'rtmp://live.twitch.tv/app/live_SECRET_999');
    expect(eng.redactedOutboundUrl(), 'rtmp://live.twitch.tv/app/********');
    expect(eng.redactedOutboundUrl().contains('SECRET'), isFalse);

    eng.setTarget(BroadcastTarget.homePcSrt);
    expect(
      eng.buildOutboundUrl(homePcHost: '100.64.0.12'),
      'srt://100.64.0.12:9000?mode=caller&latency=600000',
    );

    eng.triggerPanicShield();
    expect(eng.privacyCover, isTrue);
    expect(eng.micMuted, isTrue);
    eng.clearPanicShield();
    expect(eng.privacyCover, isFalse);
    expect(eng.micMuted, isFalse);
    eng.dispose();
  });

  test('All 26 mobile locales have 100% key parity and placeholder integrity', () {
    expect(AppLang.values.length, 26);
    final en = streamOxMobileStrings[AppLang.en]!;
    final enKeys = en.keys.toSet();
    final phRe = RegExp(r'\{[A-Za-z0-9_]+\}');

    for (final lang in AppLang.values) {
      final map = streamOxMobileStrings[lang];
      expect(map, isNotNull, reason: 'Missing locale map for ${lang.isoCode}');
      expect(map!.keys.toSet(), equals(enKeys), reason: 'Key mismatch in ${lang.isoCode}');
      for (final k in enKeys) {
        expect(map[k]!.trim().isNotEmpty, isTrue, reason: 'Empty key $k in ${lang.isoCode}');
        final expectedPh = phRe.allMatches(en[k]!).map((m) => m.group(0)).toSet();
        final actualPh = phRe.allMatches(map[k]!).map((m) => m.group(0)).toSet();
        expect(actualPh, equals(expectedPh), reason: 'Placeholder mismatch in ${lang.isoCode}.$k');
      }
    }
    expect(parseLocaleTag('sk-SK'), AppLang.sk);
    expect(parseLocaleTag('cs_CZ'), AppLang.cs);
    expect(parseLocaleTag('uk-UA'), AppLang.uk);
    expect(parseLocaleTag('el-GR'), AppLang.el);
  });

  testWidgets('StreamOxMobileApp renders flagship Connect screen with Direct Phone Broadcaster', (tester) async {
    final client = StreamOxClient();
    final engine = MobileBroadcastEngine();
    await tester.pumpWidget(StreamOxMobileApp(client: client, broadcast: engine));
    expect(find.text('BETA'), findsOneWidget);
    expect(find.text('Stream Directly From Phone'), findsOneWidget);
    expect(find.text('Scan Desktop QR Code'), findsOneWidget);
    engine.dispose();
  });
}
