// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'screens/connect_screen.dart';
import 'screens/shell_screen.dart';
import 'services/broadcast_engine.dart';
import 'services/notification_service.dart';
import 'services/streamox_client.dart';
import 'theme/streamox_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  SystemChrome.setSystemUIOverlayStyle(
    const SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      statusBarIconBrightness: Brightness.light,
      statusBarBrightness: Brightness.dark,
      systemNavigationBarColor: Colors.transparent,
      systemNavigationBarIconBrightness: Brightness.light,
    ),
  );
  await NotificationService.instance.init();
  final client = StreamOxClient();
  await client.loadSavedPreferences();
  final broadcast = MobileBroadcastEngine();
  await broadcast.loadSecureSettings();
  runApp(StreamOxMobileApp(client: client, broadcast: broadcast));
}

class StreamOxMobileApp extends StatelessWidget {
  final StreamOxClient client;
  final MobileBroadcastEngine? broadcast;

  const StreamOxMobileApp({
    super.key,
    required this.client,
    this.broadcast,
  });

  @override
  Widget build(BuildContext context) {
    final engine = broadcast ?? MobileBroadcastEngine();
    return AnimatedBuilder(
      animation: Listenable.merge([client, engine]),
      builder: (context, _) {
        return MaterialApp(
          title: 'StreamOx Mobile (Beta)',
          debugShowCheckedModeBanner: false,
          theme: buildStreamOxTheme(client.accent),
          home: client.profile == null
              ? ConnectScreen(client: client, broadcast: engine)
              : ShellScreen(client: client, broadcast: engine),
        );
      },
    );
  }
}
