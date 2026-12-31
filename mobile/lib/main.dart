// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';

import 'screens/connect_screen.dart';
import 'screens/shell_screen.dart';
import 'services/notification_service.dart';
import 'services/streamox_client.dart';
import 'theme/streamox_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await NotificationService.instance.init();
  final client = StreamOxClient();
  await client.loadSavedPreferences();
  runApp(StreamOxMobileApp(client: client));
}

class StreamOxMobileApp extends StatelessWidget {
  final StreamOxClient client;
  const StreamOxMobileApp({super.key, required this.client});

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: client,
      builder: (context, _) {
        return MaterialApp(
          title: 'StreamOx Mobile (Beta)',
          debugShowCheckedModeBanner: false,
          theme: buildStreamOxTheme(client.accent),
          home: client.profile == null
              ? ConnectScreen(client: client)
              : ShellScreen(client: client),
        );
      },
    );
  }
}
