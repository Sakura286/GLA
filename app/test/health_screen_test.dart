// Widget tests for the Phase 0 health screen presentation states.
//
// These use fakes for the bridge call to exercise loading / result / error
// UI. They deliberately do NOT prove the real native bridge — that is the job
// of integration_test/health_bridge_test.dart, which calls the real Rust
// library.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/health_screen.dart';
import 'package:gla_app/src/rust/api/health.dart';

HealthReport _healthyReport() => const HealthReport(
  healthy: true,
  message: 'gla-ffi bridge is healthy',
  ffiCrateVersion: '0.1.0',
);

void main() {
  testWidgets('shows a loading indicator while the bridge call is pending', (
    tester,
  ) async {
    final pending = Completer<HealthReport>();
    await tester.pumpWidget(
      MaterialApp(home: HealthScreen(runHealthCheck: () => pending.future)),
    );
    await tester.pump();

    expect(find.byType(CircularProgressIndicator), findsOneWidget);

    // Complete to avoid a pending-timer failure at tear-down.
    pending.complete(_healthyReport());
    await tester.pumpAndSettle();
  });

  testWidgets('renders the health report on success', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: HealthScreen(runHealthCheck: () async => _healthyReport()),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('gla-ffi bridge is healthy'), findsOneWidget);
    expect(find.textContaining('0.1.0'), findsOneWidget);
  });

  testWidgets('shows an error and retries when the bridge call fails', (
    tester,
  ) async {
    var calls = 0;
    Future<HealthReport> failing() async {
      calls++;
      // Defer like a real async bridge failure (a call over the FRB port
      // never completes synchronously).
      await Future<void>.delayed(Duration.zero);
      throw Exception('boom');
    }

    await tester.pumpWidget(
      MaterialApp(home: HealthScreen(runHealthCheck: failing)),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('Bridge error'), findsOneWidget);
    expect(find.widgetWithText(ElevatedButton, 'Retry'), findsOneWidget);

    await tester.tap(find.widgetWithText(ElevatedButton, 'Retry'));
    await tester.pumpAndSettle();
    expect(calls, 2);
  });
}
