import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/collection/collection_api.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/language/language_api.dart';
import 'package:gla_app/language/language_panel.dart';
import 'package:gla_app/src/rust/api/collection.dart';
import 'package:gla_app/src/rust/api/language.dart';

class FakeLanguageApi implements LanguageApi {
  @override
  Future<JapaneseAnalysisDto> analyze(String utteranceId) async {
    return const JapaneseAnalysisDto(
      revisionId: 'revision-1',
      revisionNumber: 0,
      tokens: [
        JapaneseTokenDto(
          id: 'token-1',
          ordinal: 0,
          surface: '今日',
          lemma: '今日',
          readingHiragana: 'きょう',
          partOfSpeech: ['名詞'],
          furiganaSegments: [FuriganaSegmentDto(surface: '今日', reading: 'きょう')],
          alignmentUncertain: false,
          readingOverridden: false,
        ),
        JapaneseTokenDto(
          id: 'token-2',
          ordinal: 1,
          surface: '本日',
          lemma: '本日',
          readingHiragana: 'ほんじつ',
          partOfSpeech: ['名詞'],
          furiganaSegments: [
            FuriganaSegmentDto(surface: '本日', reading: 'ほんじつ'),
          ],
          alignmentUncertain: false,
          readingOverridden: false,
        ),
      ],
    );
  }

  @override
  Future<DictionaryLookupDto> lookup({
    required String tokenId,
    required String targetLanguage,
    int limit = 20,
  }) async {
    return const DictionaryLookupDto(
      installed: true,
      results: [
        DictionaryResultDto(
          dictionaryId: 'dict-1',
          dictionaryTitle: 'Chinese Wiktionary',
          activeVersion: '2026-07-06',
          targetLanguage: 'zh-CN',
          entryKey: 'entry-1',
          term: '今日',
          reading: 'きょう',
          matchKind: 'surface',
          senses: [
            DictionarySenseDto(
              ordinal: 0,
              originalGloss: '今天；今日\n本日',
              displayedGloss: '今天；今日\n本日',
            ),
            DictionarySenseDto(
              ordinal: 1,
              originalGloss: '现在这一天',
              displayedGloss: '现在这一天',
            ),
          ],
          attributionUrl: 'https://zh.wiktionary.org/wiki/%E4%BB%8A%E6%97%A5',
        ),
        DictionaryResultDto(
          dictionaryId: 'dict-2',
          dictionaryTitle: 'Second Dictionary',
          activeVersion: '1.0',
          targetLanguage: 'zh-CN',
          entryKey: 'entry-2',
          term: '今日',
          matchKind: 'lemma',
          senses: [
            DictionarySenseDto(
              ordinal: 0,
              originalGloss: '本日、この日',
              displayedGloss: '本日、この日',
            ),
          ],
        ),
      ],
    );
  }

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

class FakeCollectionApi implements CollectionApi {
  int stateCalls = 0;
  int screenshotCalls = 0;
  int collectCalls = 0;
  int uncollectCalls = 0;

  bool collected = false;
  String? cardId;
  bool screenshot = true;
  String outcome = 'created';
  Object? collectError;
  Completer<void>? collectGate;

  String? collectedUtteranceId;
  String? collectedTokenId;
  String? collectedRevisionId;
  String? collectedDictionaryId;
  String? collectedDictionaryVersion;
  String? collectedEntryKey;
  int? collectedSenseOrdinal;
  String? collectedLemma;
  String? collectedReading;
  String? collectedUserDefinition;
  String? uncollectedCardId;

  @override
  Future<CollectionStateDto> collectionState({
    required String lemma,
    String? reading,
  }) async {
    stateCalls++;
    return CollectionStateDto(collected: collected, cardId: cardId);
  }

  @override
  Future<bool> screenshotAvailable({required String utteranceId}) async {
    screenshotCalls++;
    return screenshot;
  }

  @override
  Future<CollectionResultDto> collect({
    required String utteranceId,
    required String tokenId,
    required String revisionId,
    required String dictionaryId,
    required String dictionaryVersion,
    required String entryKey,
    required int senseOrdinal,
    required String confirmedLemma,
    required String confirmedReading,
    String? userDefinition,
  }) async {
    collectCalls++;
    collectedUtteranceId = utteranceId;
    collectedTokenId = tokenId;
    collectedRevisionId = revisionId;
    collectedDictionaryId = dictionaryId;
    collectedDictionaryVersion = dictionaryVersion;
    collectedEntryKey = entryKey;
    collectedSenseOrdinal = senseOrdinal;
    collectedLemma = confirmedLemma;
    collectedReading = confirmedReading;
    collectedUserDefinition = userDefinition;
    await collectGate?.future;
    if (collectError != null) throw collectError!;
    collected = true;
    cardId = 'card-1';
    return CollectionResultDto(
      outcome: outcome,
      cardId: 'card-1',
      noteId: 'note-1',
      senseId: 'sense-1',
      exampleId: 'example-1',
      mediaAttached: screenshot,
    );
  }

  @override
  Future<void> uncollect({required String cardId}) async {
    uncollectCalls++;
    uncollectedCardId = cardId;
    collected = false;
    this.cardId = null;
  }
}

class _RustError implements Exception {
  const _RustError(this.message);

  final String message;

  @override
  String toString() => message;
}

Widget testApp(
  FakeLanguageApi languageApi,
  FakeCollectionApi collectionApi, {
  double width = 440,
}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: MediaQuery(
    data: MediaQueryData(size: Size(width, 780)),
    child: Scaffold(
      body: SingleChildScrollView(
        child: LanguagePanel(
          api: languageApi,
          collectionApi: collectionApi,
          utteranceId: 'utterance-1',
          revisionNumber: 0,
        ),
      ),
    ),
  ),
);

Future<void> selectToken(WidgetTester tester) async {
  await tester.tap(find.byKey(const Key('token-token-1')));
  await tester.pump();
}

Future<void> openCollectDialog(
  WidgetTester tester, {
  String rowKey = 'sense-row-entry-1-0',
}) async {
  await selectToken(tester);
  await tester.tap(find.byKey(Key(rowKey)));
  await tester.pump();
  await tester.tap(find.text('收藏此释义'));
  await tester.pumpAndSettle();
}

String fieldText(WidgetTester tester, String key) =>
    tester.widget<TextField>(find.byKey(Key(key))).controller!.text;

void main() {
  testWidgets('each sense renders as its own selectable row', (tester) async {
    await tester.pumpWidget(testApp(FakeLanguageApi(), FakeCollectionApi()));
    await tester.pump();
    await selectToken(tester);

    final firstRow = find.byKey(const Key('sense-row-entry-1-0'));
    final secondRow = find.byKey(const Key('sense-row-entry-1-1'));
    final otherResultRow = find.byKey(const Key('sense-row-entry-2-0'));
    expect(firstRow, findsOneWidget);
    expect(secondRow, findsOneWidget);
    expect(otherResultRow, findsOneWidget);
    expect(
      find.textContaining('今天；今日\n本日', findRichText: true),
      findsOneWidget,
    );
    expect(find.textContaining('现在这一天', findRichText: true), findsOneWidget);
    expect(find.textContaining('本日、この日', findRichText: true), findsOneWidget);

    FilledButton collectButton() => tester.widget<FilledButton>(
      find.ancestor(
        of: find.text('收藏此释义'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(collectButton().onPressed, isNull);

    await tester.tap(firstRow);
    await tester.pump();
    expect(collectButton().onPressed, isNotNull);
    expect(
      find.descendant(
        of: firstRow,
        matching: find.byIcon(Icons.radio_button_checked),
      ),
      findsOneWidget,
    );

    await tester.tap(otherResultRow);
    await tester.pump();
    expect(
      find.descendant(
        of: firstRow,
        matching: find.byIcon(Icons.radio_button_off),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: otherResultRow,
        matching: find.byIcon(Icons.radio_button_checked),
      ),
      findsOneWidget,
    );

    await tester.tap(find.text('收藏此释义'));
    await tester.pumpAndSettle();
    expect(find.text('收藏词汇'), findsOneWidget);
  });

  testWidgets(
    'confirmation dialog prefills fields and shows source and screenshot state',
    (tester) async {
      final collectionApi = FakeCollectionApi();
      await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
      await tester.pump();
      await openCollectDialog(tester, rowKey: 'sense-row-entry-1-1');

      expect(collectionApi.screenshotCalls, 1);
      expect(find.text('收藏词汇'), findsOneWidget);
      expect(fieldText(tester, 'collect-lemma-field'), '今日');
      expect(fieldText(tester, 'collect-reading-field'), 'きょう');
      expect(fieldText(tester, 'collect-definition-field'), '现在这一天');
      expect(find.text('来源：Chinese Wiktionary · 第 2 条释义'), findsOneWidget);
      expect(find.text('将附带截图'), findsOneWidget);
      expect(find.text('无可用截图'), findsNothing);
    },
  );

  testWidgets('dialog reports when no screenshot is available', (tester) async {
    final collectionApi = FakeCollectionApi()..screenshot = false;
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await openCollectDialog(tester);

    expect(find.text('无可用截图'), findsOneWidget);
    expect(find.text('将附带截图'), findsNothing);
  });

  testWidgets(
    'confirming collects the selected sense without a user definition',
    (tester) async {
      final collectionApi = FakeCollectionApi();
      await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
      await tester.pump();
      await openCollectDialog(tester, rowKey: 'sense-row-entry-1-1');
      await tester.tap(find.text('确认收藏'));
      await tester.pumpAndSettle();

      expect(collectionApi.collectCalls, 1);
      expect(collectionApi.collectedUtteranceId, 'utterance-1');
      expect(collectionApi.collectedTokenId, 'token-1');
      expect(collectionApi.collectedRevisionId, 'revision-1');
      expect(collectionApi.collectedDictionaryId, 'dict-1');
      expect(collectionApi.collectedDictionaryVersion, '2026-07-06');
      expect(collectionApi.collectedEntryKey, 'entry-1');
      expect(collectionApi.collectedSenseOrdinal, 1);
      expect(collectionApi.collectedLemma, '今日');
      expect(collectionApi.collectedReading, 'きょう');
      expect(collectionApi.collectedUserDefinition, isNull);
    },
  );

  testWidgets('edited fields are passed to collect', (tester) async {
    final collectionApi = FakeCollectionApi();
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await openCollectDialog(tester);
    await tester.enterText(
      find.byKey(const Key('collect-lemma-field')),
      ' 本日 ',
    );
    await tester.enterText(
      find.byKey(const Key('collect-reading-field')),
      ' ほんじつ ',
    );
    await tester.enterText(
      find.byKey(const Key('collect-definition-field')),
      '自定义释义',
    );
    await tester.tap(find.text('确认收藏'));
    await tester.pumpAndSettle();

    expect(collectionApi.collectedLemma, '本日');
    expect(collectionApi.collectedReading, 'ほんじつ');
    expect(collectionApi.collectedUserDefinition, '自定义释义');
  });

  testWidgets('confirm button shows a loading state while collecting', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi()..collectGate = Completer<void>();
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await openCollectDialog(tester);

    await tester.tap(find.text('确认收藏'));
    await tester.pump();

    final confirm = tester.widget<FilledButton>(
      find.byKey(const Key('collect-confirm-button')),
    );
    expect(confirm.onPressed, isNull);
    expect(
      find.descendant(
        of: find.byKey(const Key('collect-confirm-button')),
        matching: find.byType(CircularProgressIndicator),
      ),
      findsOneWidget,
    );

    collectionApi.collectGate!.complete();
    await tester.pumpAndSettle();
    expect(find.text('收藏词汇'), findsNothing);
  });

  for (final (outcome, message) in [
    ('created', '已收藏'),
    ('restored', '已恢复收藏'),
    ('example_added', '已添加例句'),
    ('already_collected', '此前已收藏'),
  ]) {
    testWidgets('collect outcome $outcome shows $message', (tester) async {
      final collectionApi = FakeCollectionApi()..outcome = outcome;
      await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
      await tester.pump();
      await openCollectDialog(tester);
      await tester.tap(find.text('确认收藏'));
      await tester.pumpAndSettle();

      expect(
        find.descendant(
          of: find.byType(SnackBar),
          matching: find.text(message),
        ),
        findsOneWidget,
      );
    });
  }

  testWidgets('a collect failure shows the Rust error and keeps the dialog', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi()
      ..collectError = _RustError('收藏失败：词典条目已被更新，请重新查词');
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await openCollectDialog(tester);
    await tester.enterText(
      find.byKey(const Key('collect-definition-field')),
      '用户修改后的释义',
    );
    await tester.tap(find.text('确认收藏'));
    await tester.pumpAndSettle();

    expect(find.text('收藏词汇'), findsOneWidget);
    expect(find.byKey(const Key('collect-error')), findsOneWidget);
    expect(find.text('收藏失败：词典条目已被更新，请重新查词'), findsOneWidget);
    final confirm = tester.widget<FilledButton>(
      find.byKey(const Key('collect-confirm-button')),
    );
    expect(confirm.onPressed, isNotNull);
    expect(fieldText(tester, 'collect-definition-field'), '用户修改后的释义');
  });

  testWidgets('a collected token shows an indicator and an uncollect action', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi()
      ..collected = true
      ..cardId = 'card-1';
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await selectToken(tester);

    expect(find.byKey(const Key('collected-indicator')), findsOneWidget);
    expect(find.text('已收藏'), findsOneWidget);
    expect(find.text('取消收藏'), findsOneWidget);
  });

  testWidgets('collection state is re-queried on every token selection', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi();
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    expect(collectionApi.stateCalls, 0);

    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();
    expect(collectionApi.stateCalls, 1);
    expect(find.byKey(const Key('collected-indicator')), findsNothing);

    await tester.tap(find.byKey(const Key('token-token-2')));
    await tester.pump();
    expect(collectionApi.stateCalls, 2);

    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();
    expect(collectionApi.stateCalls, 3);
  });

  testWidgets('a successful collect refreshes the collected indicator', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi();
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await openCollectDialog(tester);
    await tester.tap(find.text('确认收藏'));
    await tester.pumpAndSettle();

    expect(collectionApi.stateCalls, greaterThanOrEqualTo(2));
    expect(find.byKey(const Key('collected-indicator')), findsOneWidget);
  });

  testWidgets('uncollect asks for confirmation before deleting the card', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi()
      ..collected = true
      ..cardId = 'card-1';
    await tester.pumpWidget(testApp(FakeLanguageApi(), collectionApi));
    await tester.pump();
    await selectToken(tester);

    await tester.tap(find.text('取消收藏'));
    await tester.pumpAndSettle();
    expect(find.text('取消收藏将移除这张词汇卡片。'), findsOneWidget);

    await tester.tap(find.text('取消'));
    await tester.pumpAndSettle();
    expect(collectionApi.uncollectCalls, 0);
    expect(find.byKey(const Key('collected-indicator')), findsOneWidget);

    await tester.tap(find.text('取消收藏'));
    await tester.pumpAndSettle();
    await tester.tap(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.widgetWithText(FilledButton, '取消收藏'),
      ),
    );
    await tester.pumpAndSettle();

    expect(collectionApi.uncollectCalls, 1);
    expect(collectionApi.uncollectedCardId, 'card-1');
    expect(find.byKey(const Key('collected-indicator')), findsNothing);
  });

  testWidgets('sense rows and the collect flow fit a 360px layout', (
    tester,
  ) async {
    final collectionApi = FakeCollectionApi();
    await tester.pumpWidget(
      testApp(FakeLanguageApi(), collectionApi, width: 360),
    );
    await tester.pump();
    await openCollectDialog(tester);
    expect(tester.takeException(), isNull);

    await tester.tap(find.text('确认收藏'));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(find.byKey(const Key('collected-indicator')), findsOneWidget);
    expect(find.text('取消收藏'), findsOneWidget);
  });
}
