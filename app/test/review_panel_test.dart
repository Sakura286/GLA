import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/review/review_api.dart';
import 'package:gla_app/review/review_panel.dart';
import 'package:gla_app/src/rust/api/review.dart';

class FakeReviewApi implements ReviewApi {
  final List<String> calls = [];
  final List<ReviewSessionDto> sessions = [];
  final Map<String, ReviewPromptDto> prompts = {};
  final List<ReviewSubmitDto> submits = [];
  final List<String> submittedRatings = [];
  ReviewLimitsDto limits = const ReviewLimitsDto(
    newLimit: 20,
    reviewLimit: 200,
  );
  ReviewLimitsDto? updatedLimits;
  Completer<ReviewSubmitDto>? pendingSubmit;
  Object? startError;
  Object? promptError;
  Object? submitError;
  Object? limitsError;
  int revealCalls = 0;

  @override
  Future<ReviewSessionDto> startReviewSession() async {
    calls.add('start');
    if (startError != null) throw startError!;
    if (sessions.isEmpty) throw StateError('no scripted session');
    return sessions.removeAt(0);
  }

  @override
  Future<ReviewPromptDto> reviewPrompt({required String cardId}) async {
    calls.add('prompt:$cardId');
    if (promptError != null) throw promptError!;
    final prompt = prompts[cardId];
    if (prompt == null) throw StateError('no scripted prompt for $cardId');
    return prompt;
  }

  @override
  Future<void> revealReviewPrompt() async {
    revealCalls++;
  }

  @override
  Future<ReviewSubmitDto> submitReviewRating({required String rating}) async {
    submittedRatings.add(rating);
    if (pendingSubmit != null) return pendingSubmit!.future;
    if (submitError != null) throw submitError!;
    if (submits.isEmpty) throw StateError('no scripted submit');
    return submits.removeAt(0);
  }

  @override
  Future<ReviewLimitsDto> getReviewLimits() async => limits;

  @override
  Future<ReviewLimitsDto> updateReviewLimits({
    required int newLimit,
    required int reviewLimit,
  }) async {
    if (limitsError != null) throw limitsError!;
    updatedLimits = ReviewLimitsDto(
      newLimit: newLimit,
      reviewLimit: reviewLimit,
    );
    limits = updatedLimits!;
    return limits;
  }
}

ReviewProgressDto reviewProgress({
  int newUsed = 0,
  int newLimit = 20,
  int reviewUsed = 0,
  int reviewLimit = 200,
}) => ReviewProgressDto(
  studyDay: '2026-07-17',
  newUsed: newUsed,
  newLimit: newLimit,
  reviewUsed: reviewUsed,
  reviewLimit: reviewLimit,
);

ReviewCardDto reviewCard({
  String cardId = 'card-1',
  String queueClass = 'due_review',
  String lemma = '食べる',
  String reading = 'たべる',
  String definition = '吃',
  String? sentence,
  String? gameTitle,
  String? speaker,
  String? sourceTitle,
  String? sourceLicense,
  String? attributionUrl,
  String? mediaPath,
  int againDays = 1,
  int hardDays = 2,
  int goodDays = 3,
  int easyDays = 5,
}) => ReviewCardDto(
  cardId: cardId,
  queueClass: queueClass,
  lemma: lemma,
  reading: reading,
  definition: definition,
  userModified: false,
  sentence: sentence,
  gameTitle: gameTitle,
  speaker: speaker,
  sourceTitle: sourceTitle,
  sourceLicense: sourceLicense,
  attributionUrl: attributionUrl,
  mediaPath: mediaPath,
  againDays: againDays,
  hardDays: hardDays,
  goodDays: goodDays,
  easyDays: easyDays,
);

ReviewSessionDto sessionWith(
  List<ReviewQueueEntryDto> entries, {
  ReviewProgressDto? progress,
}) =>
    ReviewSessionDto(progress: progress ?? reviewProgress(), entries: entries);

ReviewQueueEntryDto entry(String cardId, [String queueClass = 'due_review']) =>
    ReviewQueueEntryDto(cardId: cardId, queueClass: queueClass);

ReviewSubmitDto accepted(ReviewProgressDto progress) => ReviewSubmitDto(
  sessionExpired: false,
  applied: AppliedReviewDto(
    nextDueAt: '2026-07-18T00:00:00.000Z',
    idempotentReplay: false,
    progress: progress,
  ),
);

Widget reviewApp(FakeReviewApi api, {double width = 440}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: MediaQuery(
    data: MediaQueryData(size: Size(width, 780)),
    child: ReviewPanel(api: api),
  ),
);

void main() {
  testWidgets('loads a session and shows the first card front', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(sentence: 'ご飯を食べる。'),
      );
    await tester.pumpWidget(reviewApp(api));
    expect(find.byType(CircularProgressIndicator), findsOneWidget);

    await tester.pump();
    expect(find.text('食べる'), findsOneWidget);
    expect(find.text('ご飯を食べる。'), findsOneWidget);
    expect(find.text('たべる'), findsNothing);
    expect(find.text('吃'), findsNothing);
    expect(api.calls, ['start', 'prompt:card-1']);
  });

  testWidgets('shows the nothing-due empty state', (tester) async {
    final api = FakeReviewApi()..sessions.add(sessionWith(const []));
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    expect(find.text('今天没有需要复习的卡片'), findsOneWidget);
    expect(find.text('今日新卡与复习配额均已用完，明天继续'), findsNothing);
  });

  testWidgets('shows the quota-exhausted empty state when both quotas '
      'are spent', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(
        sessionWith(
          const [],
          progress: reviewProgress(newUsed: 20, reviewUsed: 200),
        ),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    expect(find.text('今日新卡与复习配额均已用完，明天继续'), findsOneWidget);
    expect(find.text('今天没有需要复习的卡片'), findsNothing);
  });

  testWidgets('front hides the answer and reveal exposes every field', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(
          sentence: 'ご飯を食べる。',
          gameTitle: 'Fate/stay night',
          speaker: 'セイバー',
          sourceTitle: 'Chinese Wiktionary',
          sourceLicense: 'CC BY-SA 4.0',
          attributionUrl: 'https://example.org/entry',
        ),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    expect(find.text('たべる'), findsNothing);
    expect(find.text('吃'), findsNothing);
    expect(find.text('Fate/stay night'), findsNothing);
    expect(find.text('セイバー'), findsNothing);
    expect(
      find.byKey(const Key('review-attribution-selection-area')),
      findsNothing,
    );

    await tester.tap(find.text('显示答案'));
    await tester.pump();

    expect(api.revealCalls, 1);
    expect(find.text('たべる'), findsOneWidget);
    expect(find.text('吃'), findsOneWidget);
    expect(find.text('Fate/stay night'), findsOneWidget);
    expect(find.text('セイバー'), findsOneWidget);
    final attribution = find.byKey(
      const Key('review-attribution-selection-area'),
    );
    expect(attribution, findsOneWidget);
    expect(
      find.descendant(
        of: attribution,
        matching: find.text(
          'Chinese Wiktionary\nCC BY-SA 4.0\nhttps://example.org/entry',
          findRichText: true,
        ),
      ),
      findsOneWidget,
    );
  });

  testWidgets('space reveals the answer', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pump();

    expect(api.revealCalls, 1);
    expect(find.text('たべる'), findsOneWidget);
  });

  testWidgets('digits 1-4 map to again/hard/good/easy after reveal', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(
        sessionWith([entry('c1'), entry('c2'), entry('c3'), entry('c4')]),
      );
    for (final id in ['c1', 'c2', 'c3', 'c4']) {
      api.prompts[id] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(cardId: id),
      );
      api.submits.add(accepted(reviewProgress(reviewUsed: 1)));
    }
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    for (final digit in [
      LogicalKeyboardKey.digit1,
      LogicalKeyboardKey.digit2,
      LogicalKeyboardKey.digit3,
      LogicalKeyboardKey.digit4,
    ]) {
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      await tester.pump();
      await tester.sendKeyEvent(digit);
      await tester.pump();
      await tester.pump();
    }

    expect(api.submittedRatings, ['again', 'hard', 'good', 'easy']);
  });

  testWidgets('digits are ignored before reveal and while submitting', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      )
      ..pendingSubmit = Completer<ReviewSubmitDto>();
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.digit1);
    await tester.pump();
    expect(api.submittedRatings, isEmpty);

    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.digit3);
    await tester.pump();
    expect(api.submittedRatings, ['good']);

    // While the submission is pending the buttons are disabled and
    // further digits are ignored.
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('rating-again')))
          .onPressed,
      isNull,
    );
    await tester.sendKeyEvent(LogicalKeyboardKey.digit1);
    await tester.pump();
    expect(api.submittedRatings, ['good']);

    api.pendingSubmit!.complete(accepted(reviewProgress(reviewUsed: 1)));
    await tester.pump();
    await tester.pump();
    expect(find.text('今日复习完成，共复习 1 张卡片'), findsOneWidget);
  });

  testWidgets('rating buttons show the DTO day intervals', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(againDays: 1, hardDays: 2, goodDays: 3, easyDays: 5),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();
    await tester.tap(find.text('显示答案'));
    await tester.pump();

    final expected = {
      'rating-again': ('忘记', '1 天'),
      'rating-hard': ('困难', '2 天'),
      'rating-good': ('良好', '3 天'),
      'rating-easy': ('简单', '5 天'),
    };
    expected.forEach((key, value) {
      final button = find.byKey(Key(key));
      expect(button, findsOneWidget);
      expect(
        find.descendant(of: button, matching: find.text(value.$1)),
        findsOneWidget,
      );
      expect(
        find.descendant(of: button, matching: find.text(value.$2)),
        findsOneWidget,
      );
    });
  });

  testWidgets('progress header tracks new and due-review quotas separately', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('due-1'), entry('new-1', 'new')]))
      ..prompts['due-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(cardId: 'due-1', lemma: '宿題'),
      )
      ..prompts['new-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(cardId: 'new-1', lemma: '新しい', queueClass: 'new'),
      )
      ..submits.add(accepted(reviewProgress(reviewUsed: 1)))
      ..submits.add(accepted(reviewProgress(newUsed: 1, reviewUsed: 1)));
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    expect(find.text('新卡 0/20 · 复习 0/200'), findsOneWidget);

    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.tap(find.text('良好'));
    await tester.pump();
    await tester.pump();

    expect(find.text('新卡 0/20 · 复习 1/200'), findsOneWidget);
    expect(find.text('新しい'), findsOneWidget);

    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.tap(find.text('简单'));
    await tester.pump();
    await tester.pump();

    expect(find.text('新卡 1/20 · 复习 1/200'), findsOneWidget);
  });

  testWidgets('shows the completion message with final progress after the '
      'last card', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      )
      ..submits.add(accepted(reviewProgress(reviewUsed: 5)));
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();
    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.tap(find.text('简单'));
    await tester.pump();
    await tester.pump();

    expect(find.text('今日复习完成，共复习 1 张卡片'), findsOneWidget);
    expect(find.text('新卡 0/20 · 复习 5/200'), findsOneWidget);
  });

  testWidgets('rebuilds the session automatically when the submit reports '
      'expiry', (tester) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..sessions.add(sessionWith([entry('card-2')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(cardId: 'card-1', lemma: '最初'),
      )
      ..prompts['card-2'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(cardId: 'card-2', lemma: '再構築'),
      )
      ..submits.add(const ReviewSubmitDto(sessionExpired: true));
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();
    expect(find.text('最初'), findsOneWidget);

    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.tap(find.text('忘记'));
    await tester.pump();
    await tester.pump();

    expect(api.calls.where((call) => call == 'start').length, 2);
    expect(find.text('再構築'), findsOneWidget);
  });

  testWidgets('shows the localized error and retries session start', (
    tester,
  ) async {
    final api = FakeReviewApi()..startError = StateError('复习会话加载失败');
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    expect(find.textContaining('复习会话加载失败'), findsOneWidget);
    expect(find.text('重试'), findsOneWidget);

    api.startError = null;
    api.sessions.add(sessionWith([entry('card-1')]));
    api.prompts['card-1'] = ReviewPromptDto(
      sessionExpired: false,
      card: reviewCard(),
    );
    await tester.tap(find.text('重试'));
    await tester.pump();
    await tester.pump();

    expect(find.text('食べる'), findsOneWidget);
  });

  testWidgets('a submit failure shows the error state and retry rebuilds', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      )
      ..submitError = StateError('评分保存失败');
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();
    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.tap(find.text('良好'));
    await tester.pump();

    expect(find.textContaining('评分保存失败'), findsOneWidget);

    api.submitError = null;
    api.sessions.add(sessionWith([entry('card-1')]));
    api.prompts['card-1'] = ReviewPromptDto(
      sessionExpired: false,
      card: reviewCard(),
    );
    await tester.tap(find.text('重试'));
    await tester.pump();
    await tester.pump();

    expect(find.text('食べる'), findsOneWidget);
  });

  testWidgets('limits dialog rejects invalid input without calling the API', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.tap(find.byTooltip('每日上限'));
    await tester.pumpAndSettle();
    expect(find.text('20'), findsOneWidget);
    expect(find.text('200'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('new-limit-field')), 'abc');
    await tester.tap(find.text('保存'));
    await tester.pump();

    expect(find.text('请输入 0–9999 的整数'), findsOneWidget);
    expect(api.updatedLimits, isNull);
    expect(find.byKey(const Key('new-limit-field')), findsOneWidget);

    await tester.enterText(find.byKey(const Key('new-limit-field')), '10000');
    await tester.tap(find.text('保存'));
    await tester.pump();

    expect(find.text('请输入 0–9999 的整数'), findsOneWidget);
    expect(api.updatedLimits, isNull);
  });

  testWidgets('limits dialog persists valid limits and rebuilds the session', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..sessions.add(sessionWith(const []))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.tap(find.byTooltip('每日上限'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('new-limit-field')), '30');
    await tester.enterText(find.byKey(const Key('review-limit-field')), '300');
    await tester.tap(find.text('保存'));
    await tester.pumpAndSettle();

    expect(
      api.updatedLimits,
      const ReviewLimitsDto(newLimit: 30, reviewLimit: 300),
    );
    expect(api.calls.where((call) => call == 'start').length, 2);
    expect(find.text('今天没有需要复习的卡片'), findsOneWidget);
  });

  testWidgets('limits dialog shows the Rust error when persistence fails', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      )
      ..limitsError = StateError('上限保存失败');
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.tap(find.byTooltip('每日上限'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('new-limit-field')), '30');
    await tester.tap(find.text('保存'));
    await tester.pump();

    expect(find.textContaining('上限保存失败'), findsOneWidget);
    expect(api.updatedLimits, isNull);
    expect(find.byKey(const Key('new-limit-field')), findsOneWidget);
  });

  testWidgets('shortcuts are ignored while a limits text field has focus', (
    tester,
  ) async {
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    await tester.tap(find.byTooltip('每日上限'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('new-limit-field')));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.sendKeyEvent(LogicalKeyboardKey.digit1);
    await tester.pump();

    expect(api.revealCalls, 0);
    expect(api.submittedRatings, isEmpty);

    await tester.tap(find.text('取消'));
    await tester.pumpAndSettle();
  });

  testWidgets('360px layout with image and speaker does not overflow', (
    tester,
  ) async {
    final tempDir = Directory.systemTemp.createTempSync('review_panel_test');
    addTearDown(() => tempDir.deleteSync(recursive: true));
    final imageFile = File('${tempDir.path}/crop.png')
      ..writeAsBytesSync(
        base64Decode(
          'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
        ),
      );
    tester.view.physicalSize = const Size(360, 780);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(
          sentence: 'これはとても長い例文です。画面からはみ出さないことを確認するための文章。',
          gameTitle: 'Fate/stay night',
          speaker: 'セイバー',
          sourceTitle: 'Chinese Wiktionary',
          sourceLicense: 'CC BY-SA 4.0',
          attributionUrl: 'https://example.org/entry',
          mediaPath: imageFile.path,
        ),
      );
    await tester.pumpWidget(reviewApp(api, width: 360));
    await tester.pump();
    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 100)),
    );
    await tester.pump();

    expect(find.byType(Image), findsOneWidget);
    expect(find.text('セイバー'), findsOneWidget);
    expect(find.byKey(const Key('rating-again')), findsOneWidget);
    expect(find.byKey(const Key('rating-easy')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('review texts are selectable and keep line breaks on copy', (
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
    final api = FakeReviewApi()
      ..sessions.add(sessionWith([entry('card-1')]))
      ..prompts['card-1'] = ReviewPromptDto(
        sessionExpired: false,
        card: reviewCard(
          sentence: 'ご飯を食べる。',
          sourceTitle: 'Chinese Wiktionary',
          sourceLicense: 'CC BY-SA 4.0',
          attributionUrl: 'https://example.org/entry',
        ),
      );
    await tester.pumpWidget(reviewApp(api));
    await tester.pump();

    Future<void> copyFrom(Finder area) async {
      await tester.tapAt(tester.getTopLeft(area) + const Offset(8, 8));
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyC);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    }

    await copyFrom(find.byKey(const Key('review-sentence-selection-area')));
    expect(clipboardText, 'ご飯を食べる。');

    await tester.tap(find.text('显示答案'));
    await tester.pump();
    await copyFrom(find.byKey(const Key('review-attribution-selection-area')));
    expect(
      clipboardText,
      'Chinese Wiktionary\nCC BY-SA 4.0\nhttps://example.org/entry',
    );
  });
}
