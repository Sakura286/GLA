import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gla_app/data/data_api.dart';
import 'package:gla_app/data/data_panel.dart';
import 'package:gla_app/l10n/app_localizations.dart';
import 'package:gla_app/src/rust/api/data.dart';

class FakeDataApi implements DataApi {
  BackupStatusDto? status = const BackupStatusDto(
    lastSuccessAt: '2026-07-17T06:30:00.000Z',
    lastFailureAt: null,
    lastFailureReason: null,
    retainedBackups: 3,
  );
  Object? statusError;
  ExportReportDto? exportReport = ExportReportDto(
    destination: '/home/user/Documents/gla-archive.zip',
    memberCount: 4,
    mediaIncluded: 2,
    mediaMissing: 0,
    personalDictionariesIncluded: 0,
    archiveBytes: BigInt.from(204800),
  );
  Object? exportError;
  RestoreReportDto? restoreReport = const RestoreReportDto(
    restoredMembers: 4,
    mediaRestored: 2,
    safetyBackup: 'gla-backup-20260717T063000.000Z.sqlite3',
    resourcesRequiringReinstall: [],
  );
  Object? restoreError;
  String? exportedTo;
  String? restoredFrom;
  int cancelCalls = 0;
  Completer<ExportReportDto>? pendingExport;
  Completer<RestoreReportDto>? pendingRestore;

  @override
  Future<BackupStatusDto> getBackupStatus() async {
    if (statusError != null) throw statusError!;
    return status!;
  }

  @override
  Future<ExportReportDto> exportUserArchive({
    required String destinationPath,
  }) async {
    exportedTo = destinationPath;
    if (pendingExport != null) return pendingExport!.future;
    if (exportError != null) throw exportError!;
    return exportReport!;
  }

  @override
  Future<RestoreReportDto> restoreUserArchive({
    required String archivePath,
  }) async {
    restoredFrom = archivePath;
    if (pendingRestore != null) return pendingRestore!.future;
    if (restoreError != null) throw restoreError!;
    return restoreReport!;
  }

  @override
  Future<DataJobStateDto> dataJobState() async =>
      const DataJobStateDto(running: false, kind: null);

  @override
  Future<bool> cancelDataJob() async {
    cancelCalls++;
    return true;
  }
}

Widget dataApp(
  FakeDataApi api, {
  SavePathPicker? savePathPicker,
  OpenPathPicker? openPathPicker,
}) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: Scaffold(
    body: DataPanel(
      api: api,
      savePathPicker: savePathPicker ?? (name) async => '/picked/$name',
      openPathPicker: openPathPicker ?? () async => '/picked/archive.zip',
    ),
  ),
);

void main() {
  testWidgets('shows the last backup time and retained count', (tester) async {
    final api = FakeDataApi();
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    expect(find.textContaining('最近备份：'), findsOneWidget);
    expect(find.text('已保留 3 份备份'), findsOneWidget);
    expect(find.byKey(const Key('backup-last-failure')), findsNothing);
  });

  testWidgets('shows a failed backup as an actionable error', (tester) async {
    final api = FakeDataApi()
      ..status = const BackupStatusDto(
        lastSuccessAt: '2026-07-17T06:30:00.000Z',
        lastFailureAt: '2026-07-17T07:30:00.000Z',
        lastFailureReason: 'disk full',
        retainedBackups: 3,
      );
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    expect(find.textContaining('最近备份失败：'), findsOneWidget);
    expect(find.textContaining('disk full'), findsOneWidget);
  });

  testWidgets('shows the never-backed-up hint', (tester) async {
    final api = FakeDataApi()
      ..status = const BackupStatusDto(
        lastSuccessAt: null,
        lastFailureAt: null,
        lastFailureReason: null,
        retainedBackups: 0,
      );
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    expect(find.textContaining('尚未创建备份'), findsOneWidget);
  });

  testWidgets('export warns about unencrypted content before writing', (
    tester,
  ) async {
    final api = FakeDataApi();
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('导出档案'));
    await tester.pump();
    expect(find.text('导出前请注意'), findsOneWidget);
    expect(find.textContaining('未加密'), findsOneWidget);
    expect(api.exportedTo, isNull);

    await tester.tap(find.text('继续导出'));
    await tester.pump();
    await tester.pump();
    expect(api.exportedTo, startsWith('/picked/gla-archive-'));
    expect(find.textContaining('已导出 4 个条目'), findsOneWidget);
    expect(
      find.textContaining('/home/user/Documents/gla-archive.zip'),
      findsOneWidget,
    );
  });

  testWidgets('dismissing the export warning never touches the archive', (
    tester,
  ) async {
    final api = FakeDataApi();
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('导出档案'));
    await tester.pump();
    await tester.tap(find.text('取消'));
    await tester.pump();

    expect(api.exportedTo, isNull);
  });

  testWidgets('a running export can be cancelled and shows the outcome', (
    tester,
  ) async {
    final api = FakeDataApi()..pendingExport = Completer<ExportReportDto>();
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('导出档案'));
    await tester.pump();
    await tester.tap(find.text('继续导出'));
    await tester.pump();
    expect(find.text('正在导出…'), findsOneWidget);

    await tester.tap(find.byKey(const Key('data-job-cancel')));
    expect(api.cancelCalls, 1);
    api.pendingExport!.completeError('导出已取消');
    await tester.pump();
    await tester.pump();

    expect(find.textContaining('导出已取消'), findsOneWidget);
    expect(find.text('导出档案'), findsOneWidget);
  });

  testWidgets('an export failure shows the localized error', (tester) async {
    final api = FakeDataApi()..exportError = '目标文件已存在，请选择其他文件名';
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('导出档案'));
    await tester.pump();
    await tester.tap(find.text('继续导出'));
    await tester.pump();
    await tester.pump();

    expect(find.textContaining('目标文件已存在'), findsOneWidget);
  });

  testWidgets('restore warns, restores and reports reconciliation', (
    tester,
  ) async {
    final api = FakeDataApi()
      ..restoreReport = const RestoreReportDto(
        restoredMembers: 5,
        mediaRestored: 3,
        safetyBackup: 'gla-backup-20260717T070000.000Z.sqlite3',
        resourcesRequiringReinstall: ['analyzer v1'],
      );
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('选择档案并恢复'));
    await tester.pump();
    expect(find.text('恢复前请注意'), findsOneWidget);
    expect(find.textContaining('替换当前的全部学习数据'), findsOneWidget);
    expect(api.restoredFrom, isNull);

    await tester.tap(find.text('继续恢复'));
    await tester.pump();
    await tester.pump();

    expect(api.restoredFrom, '/picked/archive.zip');
    expect(find.textContaining('恢复完成：5 个条目、3 张截图'), findsOneWidget);
    expect(find.textContaining('需要重新安装：analyzer v1'), findsOneWidget);
    expect(find.textContaining('阅读与复习会话已重置'), findsOneWidget);
  });

  testWidgets('restore failure keeps the current state actionable', (
    tester,
  ) async {
    final api = FakeDataApi()..restoreError = '压缩包已损坏或不完整';
    await tester.pumpWidget(dataApp(api));
    await tester.pump();

    await tester.tap(find.text('选择档案并恢复'));
    await tester.pump();
    await tester.tap(find.text('继续恢复'));
    await tester.pump();
    await tester.pump();

    expect(find.textContaining('压缩包已损坏或不完整'), findsOneWidget);
    expect(find.text('选择档案并恢复'), findsOneWidget);
  });
}
