import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/resources/resource_api.dart';
import 'package:gla_app/resources/resource_card.dart';
import 'package:gla_app/src/rust/api/resources.dart';

class FakeResourceApi implements ResourceApi {
  ResourceStatusDto current = ResourceStatusDto(
    state: 'not_installed',
    completed: BigInt.zero,
    total: BigInt.zero,
    message: '尚未安装',
  );
  bool downloadStarted = false;
  bool cancelled = false;
  List<String>? offlinePaths;

  @override
  Future<ResourceStatusDto> status() async => current;

  @override
  Future<void> startDownload() async {
    downloadStarted = true;
    current = ResourceStatusDto(
      state: 'working',
      stage: 'download_dictionary_1',
      completed: BigInt.from(25),
      total: BigInt.from(100),
      message: '正在下载词典',
    );
  }

  @override
  Future<void> startOfflineInstall({
    required String analyzerArchivePath,
    required String simplifiedDictionaryPath,
    required String traditionalDictionaryPath,
  }) async {
    offlinePaths = [
      analyzerArchivePath,
      simplifiedDictionaryPath,
      traditionalDictionaryPath,
    ];
  }

  @override
  Future<bool> cancel() async {
    cancelled = true;
    return true;
  }
}

Widget app(FakeResourceApi api) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: Scaffold(
    body: ResourceCard(
      api: api,
      pollInterval: const Duration(milliseconds: 10),
    ),
  ),
);

void main() {
  testWidgets('starts a user-initiated download and can cancel progress', (
    tester,
  ) async {
    final api = FakeResourceApi();
    await tester.pumpWidget(app(api));
    await tester.pump();

    expect(find.text('安装语言资源'), findsOneWidget);
    await tester.tap(find.text('自动下载并安装'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 20));

    expect(api.downloadStarted, isTrue);
    expect(find.byType(LinearProgressIndicator), findsOneWidget);
    expect(find.text('25.0%'), findsOneWidget);
    await tester.tap(find.text('取消安装'));
    await tester.pump();
    expect(api.cancelled, isTrue);
  });

  testWidgets('offline import collects exactly the three approved files', (
    tester,
  ) async {
    final api = FakeResourceApi();
    await tester.pumpWidget(app(api));
    await tester.pump();
    await tester.tap(find.text('离线导入'));
    await tester.pumpAndSettle();

    final fields = find.byType(TextField);
    expect(fields, findsNWidgets(3));
    await tester.enterText(fields.at(0), '/tmp/analyzer.tar.xz');
    await tester.enterText(fields.at(1), '/tmp/simplified.jsonl');
    await tester.enterText(fields.at(2), '/tmp/traditional.jsonl');
    await tester.tap(find.text('校验并安装'));
    await tester.pumpAndSettle();

    expect(api.offlinePaths, [
      '/tmp/analyzer.tar.xz',
      '/tmp/simplified.jsonl',
      '/tmp/traditional.jsonl',
    ]);
  });

  testWidgets('ready state exposes dictionary source and license', (
    tester,
  ) async {
    final api = FakeResourceApi()
      ..current = ResourceStatusDto(
        state: 'ready',
        completed: BigInt.one,
        total: BigInt.one,
        message: '资源已就绪',
      );
    await tester.pumpWidget(app(api));
    await tester.pump();

    expect(
      find.descendant(
        of: find.byKey(const Key('resource-status-selection-area')),
        matching: find.text('资源已就绪'),
      ),
      findsOneWidget,
    );
    final attributionSelection = find.byKey(
      const Key('resource-attribution-selection-area'),
    );
    expect(attributionSelection, findsOneWidget);
    expect(find.textContaining('Chinese Wiktionary'), findsOneWidget);
    expect(find.textContaining('CC BY-SA 4.0'), findsOneWidget);
    expect(find.textContaining('已修改'), findsOneWidget);
    expect(
      find.descendant(
        of: attributionSelection,
        matching: find.textContaining('Chinese Wiktionary'),
      ),
      findsOneWidget,
    );
  });
}
