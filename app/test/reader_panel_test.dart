import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/language/language_api.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/reader/reader_api.dart';
import 'package:gla_app/reader/reader_panel.dart';
import 'package:gla_app/resources/resource_api.dart';
import 'package:gla_app/src/rust/api/reader.dart';
import 'package:gla_app/src/rust/api/resources.dart';
import 'package:gla_app/src/rust/api/language.dart';

class EmptyLanguageApi implements LanguageApi {
  @override
  Future<JapaneseAnalysisDto> analyze(String utteranceId) async =>
      const JapaneseAnalysisDto(
        revisionId: 'revision',
        revisionNumber: 0,
        tokens: [],
      );

  @override
  Future<DictionaryLookupDto> lookup({
    required String tokenId,
    required String targetLanguage,
    int limit = 20,
  }) async => const DictionaryLookupDto(installed: true, results: []);

  @override
  Future<void> replaceOverride({
    required String surface,
    String? lemma,
    required String reading,
  }) async {}

  @override
  Future<bool> removeOverride({required String surface, String? lemma}) async =>
      false;
}

class ReadyResourceApi implements ResourceApi {
  @override
  Future<ResourceStatusDto> status() async => ResourceStatusDto(
    state: 'ready',
    completed: BigInt.one,
    total: BigInt.one,
    message: '资源已就绪',
  );

  @override
  Future<void> startDownload() async {}

  @override
  Future<void> startOfflineInstall({
    required String analyzerArchivePath,
    required String simplifiedDictionaryPath,
    required String traditionalDictionaryPath,
  }) async {}

  @override
  Future<bool> cancel() async => false;
}

class FakeReaderApi implements ReaderApi {
  NormalizedSelection? configuredRegion;
  final List<ReaderEventDto?> events = [];
  List<ReaderHistoryDto> history = [];
  String? savedText;
  String? validatedJson;
  int manualRecognitionCalls = 0;
  bool deliverShortcutActivation = false;

  @override
  Future<ReaderStatusDto> status() async =>
      const ReaderStatusDto(state: 'idle', message: '准备开始学习会话');

  @override
  Future<CaptureStartDto> start({
    required String gameTitle,
    String? platformIdentifier,
    String? restoreToken,
  }) async => const CaptureStartDto(
    windowSelection: true,
    restoreTokenSupported: true,
    globalShortcutSupported: false,
    manualButtonFallback: true,
    logicalWidth: 1280,
    logicalHeight: 720,
  );

  @override
  Future<FramePreviewDto?> preview() async => FramePreviewDto(
    pngBytes: Uint8List.fromList(
      base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
      ),
    ),
    width: 1,
    height: 1,
  );

  @override
  Future<void> configure({
    required NormalizedSelection region,
    required String profileName,
    required int sampleStep,
    required int meanDeltaThreshold,
    required BigInt stableForMs,
  }) async {
    configuredRegion = region;
  }

  @override
  Future<ReaderEventDto?> poll() async =>
      events.isEmpty ? null : events.removeAt(0);

  @override
  Future<BigInt> recognizeLatest() async {
    manualRecognitionCalls++;
    return BigInt.from(99);
  }

  @override
  Future<void> waitForShortcut() async {
    if (deliverShortcutActivation) {
      deliverShortcutActivation = false;
      return;
    }
    throw StateError('global shortcut unavailable in widget test');
  }

  @override
  Future<List<ReaderHistoryDto>> listHistory() async => history;

  @override
  Future<ReaderHistoryDto> saveCorrection({
    required String utteranceId,
    required String correctedText,
  }) async {
    savedText = correctedText;
    final previous = history.last;
    final updated = ReaderHistoryDto(
      utteranceId: previous.utteranceId,
      originalText: previous.originalText,
      currentText: correctedText,
      revisionNumber: previous.revisionNumber + 1,
      capturedAt: previous.capturedAt,
      generationId: previous.generationId,
      confidence: previous.confidence,
      elapsedMs: previous.elapsedMs,
      engineName: previous.engineName,
      modelVersion: previous.modelVersion,
    );
    history = [updated];
    return updated;
  }

  @override
  Future<String> exportProfile() async => '{"schema_version":1}';

  @override
  Future<GameProfileDto> validateProfile(String json) async {
    validatedJson = json;
    return GameProfileDto(
      gameTitle: 'Imported game',
      profileName: 'Imported profile',
      regionX: 0.2,
      regionY: 0.55,
      regionWidth: 0.7,
      regionHeight: 0.35,
      sampleStep: 3,
      meanDeltaThreshold: 8,
      stableForMs: BigInt.from(500),
    );
  }

  @override
  Future<void> stop() async {}
}

ReaderHistoryDto historyItem({
  required String id,
  required String text,
  double confidence = 0.92,
}) => ReaderHistoryDto(
  utteranceId: id,
  originalText: text,
  currentText: text,
  revisionNumber: 0,
  capturedAt: '2026-07-16T00:00:00.000Z',
  generationId: BigInt.one,
  confidence: confidence,
  elapsedMs: BigInt.from(120),
  engineName: 'meikiocr',
  modelVersion: 'meiki-v0',
);

Widget testApp(FakeReaderApi api, {double width = 440}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: MediaQuery(
    data: MediaQueryData(size: Size(width, 780)),
    child: ReaderPanel(
      api: api,
      languageApi: EmptyLanguageApi(),
      resourceApi: ReadyResourceApi(),
      pollInterval: const Duration(milliseconds: 10),
    ),
  ),
);

Future<void> startAndConfigure(WidgetTester tester) async {
  await tester.tap(find.text('选择游戏窗口'));
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 20));
  expect(find.text('框选对话区域'), findsOneWidget);
  final confirm = find.text('使用此区域');
  await tester.ensureVisible(confirm);
  await tester.pump();
  await tester.tap(confirm);
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 20));
}

void main() {
  testWidgets('dynamic reader status is selectable', (tester) async {
    final api = FakeReaderApi();
    await tester.pumpWidget(testApp(api));
    await tester.pump();

    final statusSelection = find.byKey(
      const Key('reader-status-selection-area'),
    );
    expect(statusSelection, findsOneWidget);
    expect(
      find.descendant(of: statusSelection, matching: find.text('准备开始学习会话')),
      findsOneWidget,
    );
  });

  testWidgets('starts capture and confirms a normalized dialogue region', (
    tester,
  ) async {
    final api = FakeReaderApi();
    await tester.pumpWidget(testApp(api));
    await tester.pump();

    await startAndConfigure(tester);

    expect(api.configuredRegion, isNotNull);
    expect(api.configuredRegion!.width, closeTo(0.8, 0.001));
    expect(find.text('识别结果会显示在这里'), findsOneWidget);
  });

  testWidgets('presents OCR metadata and saves an editable revision', (
    tester,
  ) async {
    final api = FakeReaderApi();
    api.history = [historyItem(id: 'u1', text: '原始文本')];
    api.events.add(
      ReaderEventDto(
        kind: 'recognized',
        generationId: BigInt.one,
        utteranceId: 'u1',
        text: '原始文本',
        confidence: 0.92,
        elapsedMs: BigInt.from(120),
        engineName: 'meikiocr',
        modelVersion: 'meiki-v0',
      ),
    );
    await tester.pumpWidget(testApp(api));
    await tester.pump();
    await startAndConfigure(tester);
    await tester.pump(const Duration(milliseconds: 30));

    expect(find.text('原始文本'), findsOneWidget);
    expect(find.text('92.0%'), findsOneWidget);
    expect(find.text('120 ms'), findsOneWidget);
    expect(find.text('meikiocr · meiki-v0'), findsOneWidget);
    final metadataSelection = find.byKey(
      const Key('ocr-metadata-selection-area'),
    );
    expect(metadataSelection, findsOneWidget);
    for (final value in ['92.0%', '120 ms', 'meikiocr · meiki-v0']) {
      expect(
        find.descendant(of: metadataSelection, matching: find.text(value)),
        findsOneWidget,
      );
    }

    await tester.enterText(find.byKey(const Key('reader-editor')), '用户修正');
    await tester.tap(find.text('保存修正'));
    await tester.pump();
    expect(api.savedText, '用户修正');
  });

  testWidgets('marks low confidence and navigates deterministic history', (
    tester,
  ) async {
    final api = FakeReaderApi();
    api.history = [
      historyItem(id: 'u1', text: '第一句'),
      historyItem(id: 'u2', text: '第二句', confidence: 0.3),
    ];
    api.events.add(
      ReaderEventDto(
        kind: 'recognized',
        generationId: BigInt.two,
        utteranceId: 'u2',
        text: '第二句',
        confidence: 0.3,
        elapsedMs: BigInt.from(140),
        engineName: 'meikiocr',
        modelVersion: 'meiki-v0',
      ),
    );
    await tester.pumpWidget(testApp(api, width: 360));
    await tester.pump();
    await startAndConfigure(tester);
    await tester.pump(const Duration(milliseconds: 30));

    expect(find.byKey(const Key('low-confidence')), findsOneWidget);
    expect(find.text('第 2 / 2 句'), findsOneWidget);
    expect(
      find.descendant(
        of: find.byKey(const Key('history-position-selection-area')),
        matching: find.text('第 2 / 2 句'),
      ),
      findsOneWidget,
    );
    await tester.tap(find.byTooltip('上一句'));
    await tester.pump();
    expect(find.text('第一句'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('validates an imported profile and applies its region', (
    tester,
  ) async {
    final api = FakeReaderApi();
    await tester.pumpWidget(testApp(api));
    await tester.pump();

    await tester.tap(find.byTooltip('导入配置'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.widgetWithText(TextField, 'Game profile JSON'),
      '{"schema_version":1}',
    );
    await tester.tap(find.text('校验并导入'));
    await tester.pumpAndSettle();

    expect(api.validatedJson, '{"schema_version":1}');
    expect(find.text('配置已通过 schema 校验'), findsOneWidget);
    await startAndConfigure(tester);
    expect(api.configuredRegion!.x, closeTo(0.2, 0.001));
    expect(api.configuredRegion!.width, closeTo(0.7, 0.001));
  });

  testWidgets('manual recognition button requests the latest frame', (
    tester,
  ) async {
    final api = FakeReaderApi();
    await tester.pumpWidget(testApp(api));
    await tester.pump();
    await startAndConfigure(tester);

    await tester.tap(find.text('立即识别'));
    await tester.pump();

    expect(api.manualRecognitionCalls, 1);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
  });

  testWidgets('shows an actionable OCR failure without leaving monitoring', (
    tester,
  ) async {
    final api = FakeReaderApi();
    api.events.add(
      ReaderEventDto(
        kind: 'ocr_failed',
        generationId: BigInt.one,
        message: '模型文件校验失败',
      ),
    );
    await tester.pumpWidget(testApp(api));
    await tester.pump();
    await startAndConfigure(tester);
    await tester.pump(const Duration(milliseconds: 20));

    expect(find.textContaining('操作失败：模型文件校验失败'), findsOneWidget);
    expect(find.text('立即识别'), findsOneWidget);
  });

  testWidgets('global shortcut activation requests the same manual OCR path', (
    tester,
  ) async {
    final api = FakeReaderApi()..deliverShortcutActivation = true;
    await tester.pumpWidget(testApp(api));
    await tester.pump();
    await startAndConfigure(tester);
    await tester.pump(const Duration(milliseconds: 20));

    expect(api.manualRecognitionCalls, 1);
  });
}
