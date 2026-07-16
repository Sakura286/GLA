// Linux integration test that exercises the REAL generated Dart -> Rust
// reader bridge without opening the Portal authorization dialog. A mock or
// fake does NOT satisfy this test — it must run the real native library.
//
// Run with: flutter test integration_test -d linux
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/main.dart';
import 'package:gla_app/src/rust/frb_generated.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async => await RustLib.init());

  testWidgets('renders the real Rust reader_status result', (tester) async {
    await tester.pumpWidget(const GlaApp());
    await tester.pumpAndSettle();

    // Exact idle message produced by crates/gla-ffi/src/api/reader.rs.
    expect(find.text('准备开始学习会话'), findsOneWidget);
    expect(find.text('选择游戏窗口'), findsOneWidget);
  });
}
