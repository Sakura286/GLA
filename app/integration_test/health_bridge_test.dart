// Linux integration test that exercises the REAL generated Dart -> Rust
// bridge. It initializes the actual `gla-ffi` cdylib and asserts the value
// produced by Rust `health_check()` is rendered by the app. A mock or fake
// does NOT satisfy this test — it must run the real native library.
//
// Run with: flutter test integration_test -d linux
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/main.dart';
import 'package:gla_app/src/rust/frb_generated.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async => await RustLib.init());

  testWidgets('renders the real Rust health_check result', (tester) async {
    await tester.pumpWidget(const GlaApp());
    await tester.pumpAndSettle();

    // Exact message produced by crates/gla-ffi/src/api/health.rs.
    expect(find.text('gla-ffi bridge is healthy'), findsOneWidget);
    expect(find.textContaining('gla-ffi v'), findsOneWidget);
  });
}
