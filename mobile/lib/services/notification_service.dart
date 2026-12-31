// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:timezone/data/latest.dart' as tzdata;
import 'package:timezone/timezone.dart' as tz;

import '../models/streamox_models.dart';

class NotificationService {
  NotificationService._();
  static final instance = NotificationService._();

  final FlutterLocalNotificationsPlugin _plugin = FlutterLocalNotificationsPlugin();
  bool _initialized = false;

  Future<void> init() async {
    if (_initialized) return;
    tzdata.initializeTimeZones();
    const androidInit = AndroidInitializationSettings('@mipmap/ic_launcher');
    const iosInit = DarwinInitializationSettings(
      requestAlertPermission: true,
      requestBadgePermission: true,
      requestSoundPermission: true,
    );
    const settings = InitializationSettings(android: androidInit, iOS: iosInit);
    try {
      await _plugin.initialize(settings);
      _initialized = true;
    } catch (_) {
      // Safe fallback in unit tests or headless environments
    }
  }

  /// Schedules a smart "No Day Off" local push reminder when today's streak is not yet completed.
  Future<void> scheduleStreakReminder({
    required StreakInfo streak,
    required int hour,
    required int minute,
  }) async {
    if (!_initialized) return;
    const notifId = 1500;
    await _plugin.cancel(notifId);

    if (streak.completedToday) {
      return; // Streak already safe today!
    }

    final now = tz.TZDateTime.now(tz.local);
    var scheduled = tz.TZDateTime(tz.local, now.year, now.month, now.day, hour, minute);
    if (scheduled.isBefore(now)) {
      scheduled = scheduled.add(const Duration(days: 1));
    }

    final days = streak.currentStreakDays;
    final body = days > 0
        ? 'Protect your $days-day StreamOx streak! Stream ${streak.dailyGoalMinutes} min before midnight.'
        : 'Start your No Day Off streak today — ${streak.dailyGoalMinutes} min live on StreamOx!';

    const details = NotificationDetails(
      android: AndroidNotificationDetails(
        'streamox_streak',
        'No Day Off Streak Reminders',
        channelDescription: 'Daily reminder to protect your StreamOx streaming streak.',
        importance: Importance.high,
        priority: Priority.high,
      ),
      iOS: DarwinNotificationDetails(),
    );

    try {
      await _plugin.zonedSchedule(
        notifId,
        'StreamOx No Day Off Streak',
        body,
        scheduled,
        details,
        androidScheduleMode: AndroidScheduleMode.inexactAllowWhileIdle,
        uiLocalNotificationDateInterpretation:
            UILocalNotificationDateInterpretation.absoluteTime,
        matchDateTimeComponents: DateTimeComponents.time,
      );
    } catch (_) {}
  }
}
