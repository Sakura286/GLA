import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/collection/collection_api.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/language/language_api.dart';
import 'package:gla_app/language/language_panel.dart';
import 'package:gla_app/src/rust/api/collection.dart';
import 'package:gla_app/src/rust/api/language.dart';

const dictionaryResultText =
    '今日【きょう】\n'
    '\uFFFC 今天；今日\n'
    '本日\n'
    '\uFFFC 现在这一天\n'
    'Chinese Wiktionary · 2026-07-06 · CC BY-SA 4.0 · 已修改\n'
    'https://zh.wiktionary.org/wiki/%E4%BB%8A%E6%97%A5';

const dictionaryClipboardText =
    '今日【きょう】\n'
    ' 今天；今日\n'
    '本日\n'
    ' 现在这一天\n'
    'Chinese Wiktionary · 2026-07-06 · CC BY-SA 4.0 · 已修改\n'
    'https://zh.wiktionary.org/wiki/%E4%BB%8A%E6%97%A5';

class FakeCollectionApi implements CollectionApi {
  @override
  Future<CollectionStateDto> collectionState({
    required String lemma,
    String? reading,
  }) async => const CollectionStateDto(collected: false);

  @override
  Future<bool> screenshotAvailable({required String utteranceId}) async =>
      false;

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
  }) async => const CollectionResultDto(
    outcome: 'created',
    cardId: 'card-1',
    noteId: 'note-1',
    senseId: 'sense-1',
    exampleId: 'example-1',
    mediaAttached: false,
  );

  @override
  Future<void> uncollect({required String cardId}) async {}
}

class FakeLanguageApi implements LanguageApi {
  int analyzeCalls = 0;
  String? lookupLanguage;
  String? replacement;
  bool removed = false;

  JapaneseTokenDto token({bool overridden = false}) => JapaneseTokenDto(
    id: 'token-1',
    ordinal: 0,
    surface: '今日',
    lemma: '今日',
    readingHiragana: 'きょう',
    partOfSpeech: const ['名詞'],
    furiganaSegments: const [FuriganaSegmentDto(surface: '今日', reading: 'きょう')],
    alignmentUncertain: true,
    readingOverridden: overridden,
  );

  @override
  Future<JapaneseAnalysisDto> analyze(String utteranceId) async {
    analyzeCalls++;
    return JapaneseAnalysisDto(
      revisionId: 'revision-$analyzeCalls',
      revisionNumber: analyzeCalls - 1,
      tokens: [token(overridden: replacement != null && !removed)],
    );
  }

  @override
  Future<DictionaryLookupDto> lookup({
    required String tokenId,
    required String targetLanguage,
    int limit = 20,
  }) async {
    lookupLanguage = targetLanguage;
    if (targetLanguage != 'zh-CN') {
      return const DictionaryLookupDto(installed: false, results: []);
    }
    return const DictionaryLookupDto(
      installed: true,
      results: [
        DictionaryResultDto(
          dictionaryId: 'dict-ja-zh-wiktionary',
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
      ],
    );
  }

  @override
  Future<void> replaceOverride({
    required String surface,
    String? lemma,
    required String reading,
  }) async {
    replacement = reading;
    removed = false;
  }

  @override
  Future<bool> removeOverride({required String surface, String? lemma}) async {
    removed = true;
    return true;
  }
}

Widget app(
  FakeLanguageApi api, {
  FakeCollectionApi? collectionApi,
  int revision = 0,
}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: Scaffold(
    body: SingleChildScrollView(
      child: LanguagePanel(
        api: api,
        collectionApi: collectionApi ?? FakeCollectionApi(),
        utteranceId: 'utterance-1',
        revisionNumber: revision,
      ),
    ),
  ),
);

void main() {
  testWidgets('shows furigana by default and exposes uncertain alignment', (
    tester,
  ) async {
    final api = FakeLanguageApi();
    await tester.pumpWidget(app(api));
    await tester.pump();

    expect(find.text('今日'), findsOneWidget);
    expect(find.text('きょう'), findsOneWidget);
    expect(find.bySemanticsLabel('今日，假名对齐可能不准确'), findsOneWidget);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(find.text('きょう'), findsNothing);
  });

  testWidgets(
    'selecting a token shows attributed Chinese results and tab state',
    (tester) async {
      final api = FakeLanguageApi();
      await tester.pumpWidget(app(api));
      await tester.pump();
      await tester.tap(find.byKey(const Key('token-token-1')));
      await tester.pump();

      expect(
        find.descendant(
          of: find.byKey(const Key('selected-token-selection-area')),
          matching: find.text('今日 · 今日'),
        ),
        findsOneWidget,
      );
      expect(
        find.text(dictionaryResultText, findRichText: true),
        findsOneWidget,
      );

      await tester.tap(find.text('英文'));
      await tester.pump();
      expect(api.lookupLanguage, 'en');
      expect(find.text('尚未安装这个语种的词典'), findsOneWidget);
    },
  );

  testWidgets('term and multiline definitions share one selection area', (
    tester,
  ) async {
    final api = FakeLanguageApi();
    await tester.pumpWidget(app(api));
    await tester.pump();
    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();

    final selectionArea = find.byKey(
      const Key('dictionary-result-selection-area'),
    );
    expect(selectionArea, findsOneWidget);
    expect(
      find.descendant(
        of: selectionArea,
        matching: find.text(dictionaryResultText, findRichText: true),
      ),
      findsOneWidget,
    );
  });

  testWidgets('copied dictionary results preserve paragraph line breaks', (
    tester,
  ) async {
    String? clipboardText;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          if (call.method == 'Clipboard.setData') {
            clipboardText =
                (call.arguments as Map<Object?, Object?>)['text'] as String?;
          }
          return null;
        });
    addTearDown(
      () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null),
    );
    final api = FakeLanguageApi();
    await tester.pumpWidget(app(api));
    await tester.pump();
    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();

    final selectionArea = find.byKey(
      const Key('dictionary-result-selection-area'),
    );
    expect(selectionArea, findsOneWidget);
    await tester.tapAt(tester.getTopLeft(selectionArea) + const Offset(8, 8));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyC);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);

    expect(clipboardText, dictionaryClipboardText);
  });

  testWidgets('reading override is saved and forces reanalysis', (
    tester,
  ) async {
    final api = FakeLanguageApi();
    await tester.pumpWidget(app(api));
    await tester.pump();
    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();
    await tester.tap(find.text('修正读音'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('reading-override-field')),
      'こんにち',
    );
    await tester.tap(find.text('保存读音'));
    await tester.pumpAndSettle();

    expect(api.replacement, 'こんにち');
    expect(api.analyzeCalls, 2);
  });

  testWidgets('a new correction clears stale lookup and reanalyzes', (
    tester,
  ) async {
    final api = FakeLanguageApi();
    await tester.pumpWidget(app(api));
    await tester.pump();
    await tester.tap(find.byKey(const Key('token-token-1')));
    await tester.pump();
    expect(find.byKey(const Key('sense-row-entry-1-0')), findsOneWidget);

    await tester.pumpWidget(app(api, revision: 1));
    expect(find.byKey(const Key('sense-row-entry-1-0')), findsNothing);
    await tester.pump();
    expect(api.analyzeCalls, 2);
  });
}
