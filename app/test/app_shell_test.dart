import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/app_shell.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/reader/reader_panel.dart';
import 'package:gla_app/review/review_api.dart';
import 'package:gla_app/review/review_panel.dart';
import 'package:gla_app/src/rust/api/review.dart';

import 'reader_panel_test.dart'
    show EmptyLanguageApi, FakeReaderApi, ReadyResourceApi;

class EmptyReviewApi implements ReviewApi {
  @override
  Future<ReviewSessionDto> startReviewSession() async => const ReviewSessionDto(
    progress: ReviewProgressDto(
      studyDay: '2026-07-17',
      newUsed: 0,
      newLimit: 20,
      reviewUsed: 0,
      reviewLimit: 200,
    ),
    entries: [],
  );

  @override
  Future<ReviewPromptDto> reviewPrompt({required String cardId}) =>
      throw UnimplementedError();

  @override
  Future<void> revealReviewPrompt() => throw UnimplementedError();

  @override
  Future<ReviewSubmitDto> submitReviewRating({required String rating}) =>
      throw UnimplementedError();

  @override
  Future<ReviewLimitsDto> getReviewLimits() async =>
      const ReviewLimitsDto(newLimit: 20, reviewLimit: 200);

  @override
  Future<ReviewLimitsDto> updateReviewLimits({
    required int newLimit,
    required int reviewLimit,
  }) => throw UnimplementedError();
}

class CountingReviewApi extends EmptyReviewApi {
  int starts = 0;

  @override
  Future<ReviewSessionDto> startReviewSession() async {
    starts++;
    return super.startReviewSession();
  }
}

Widget shellApp({CountingReviewApi? reviewApi}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: AppShell(
    readerPanel: ReaderPanel(
      api: FakeReaderApi(),
      languageApi: EmptyLanguageApi(),
      resourceApi: ReadyResourceApi(),
    ),
    reviewPanel: ReviewPanel(api: reviewApi ?? EmptyReviewApi()),
    dataPanel: const Text('数据面板'),
  ),
);

void main() {
  testWidgets(
    'renders reader, review and data destinations with reader first',
    (tester) async {
      await tester.pumpWidget(shellApp());
      await tester.pump();

      expect(find.text('阅读'), findsOneWidget);
      expect(find.text('复习'), findsOneWidget);
      expect(find.text('数据'), findsOneWidget);
      expect(find.text('选择游戏窗口'), findsOneWidget);
    },
  );

  testWidgets('switching tabs preserves the reader tab state', (tester) async {
    await tester.pumpWidget(shellApp());
    await tester.pump();

    final readerStateBefore = tester.state(find.byType(ReaderPanel));
    expect(find.text('选择游戏窗口'), findsOneWidget);

    await tester.tap(find.text('复习'));
    await tester.pump();
    await tester.pump();

    expect(find.text('选择游戏窗口'), findsNothing);
    expect(find.text('今天没有需要复习的卡片'), findsOneWidget);

    await tester.tap(find.text('数据'));
    await tester.pump();

    expect(find.text('数据面板'), findsOneWidget);
    expect(find.text('选择游戏窗口'), findsNothing);

    await tester.tap(find.text('阅读'));
    await tester.pump();

    expect(find.text('选择游戏窗口'), findsOneWidget);
    expect(tester.state(find.byType(ReaderPanel)), same(readerStateBefore));
  });

  testWidgets('entering the review tab rebuilds its session', (tester) async {
    final reviewApi = CountingReviewApi();
    await tester.pumpWidget(shellApp(reviewApi: reviewApi));
    await tester.pump();
    expect(reviewApi.starts, 1);

    await tester.tap(find.text('复习'));
    await tester.pump();
    await tester.pump();
    expect(reviewApi.starts, 2);

    await tester.tap(find.text('阅读'));
    await tester.pump();
    await tester.tap(find.text('复习'));
    await tester.pump();
    await tester.pump();
    expect(reviewApi.starts, 3);
  });
}
