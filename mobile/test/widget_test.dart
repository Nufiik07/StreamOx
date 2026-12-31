// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter_test/flutter_test.dart';
import 'package:streamox_mobile/main.dart';
import 'package:streamox_mobile/models/streamox_models.dart';
import 'package:streamox_mobile/screens/irl_tab.dart';
import 'package:streamox_mobile/services/streamox_client.dart';

void main() {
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

  testWidgets('StreamOxMobileApp renders Connect screen with BETA badge', (tester) async {
    final client = StreamOxClient();
    await tester.pumpWidget(StreamOxMobileApp(client: client));
    expect(find.text('BETA'), findsOneWidget);
    expect(find.text('Scan Desktop QR Code'), findsOneWidget);
  });
}
