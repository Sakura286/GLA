import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import '../l10n/app_localizations.dart';
import '../src/rust/api/data.dart';
import '../app_shell.dart' show AppShellScope;
import 'data_api.dart';

typedef SavePathPicker = Future<String?> Function(String suggestedName);
typedef OpenPathPicker = Future<String?> Function();

Future<String?> _defaultSavePathPicker(String suggestedName) async {
  final location = await getSaveLocation(suggestedName: suggestedName);
  return location?.path;
}

Future<String?> _defaultOpenPathPicker() async {
  final file = await openFile(
    acceptedTypeGroups: [
      const XTypeGroup(label: 'GLA archive', extensions: ['zip']),
    ],
  );
  return file?.path;
}

enum _JobPhase { idle, exporting, restoring }

class DataPanel extends StatefulWidget {
  const DataPanel({
    super.key,
    this.api = const RustDataApi(),
    this.savePathPicker = _defaultSavePathPicker,
    this.openPathPicker = _defaultOpenPathPicker,
    this.tabIndex = 2,
  });

  final DataApi api;
  final SavePathPicker savePathPicker;
  final OpenPathPicker openPathPicker;

  /// Index of this panel inside the app shell's navigation, used to refresh
  /// the backup status when the tab becomes visible again.
  final int tabIndex;

  @override
  State<DataPanel> createState() => _DataPanelState();
}

class _DataPanelState extends State<DataPanel> {
  BackupStatusDto? _status;
  String? _statusError;
  _JobPhase _phase = _JobPhase.idle;
  String? _exportMessage;
  String? _restoreMessage;
  bool _exportIsError = false;
  bool _restoreIsError = false;
  ValueListenable<int>? _activeTab;

  @override
  void initState() {
    super.initState();
    _loadStatus();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final tab = AppShellScope.maybeOf(context);
    if (tab != _activeTab) {
      _activeTab?.removeListener(_onTabActivated);
      _activeTab = tab;
      _activeTab?.addListener(_onTabActivated);
    }
  }

  void _onTabActivated() {
    if (_activeTab?.value == widget.tabIndex && mounted) {
      _loadStatus();
    }
  }

  @override
  void dispose() {
    _activeTab?.removeListener(_onTabActivated);
    super.dispose();
  }

  Future<void> _loadStatus() async {
    try {
      final status = await widget.api.getBackupStatus();
      if (!mounted) return;
      setState(() {
        _status = status;
        _statusError = null;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => _statusError = '$error');
    }
  }

  Future<void> _export() async {
    final strings = AppLocalizations.of(context);
    final path = await widget.savePathPicker(_suggestedArchiveName());
    if (!mounted || path == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(strings.exportWarningTitle),
        content: Text(strings.exportWarningMessage),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(strings.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(strings.exportConfirm),
          ),
        ],
      ),
    );
    if (!mounted || confirmed != true) return;
    setState(() {
      _phase = _JobPhase.exporting;
      _exportMessage = null;
      _exportIsError = false;
    });
    try {
      final report = await widget.api.exportUserArchive(destinationPath: path);
      if (!mounted) return;
      setState(() {
        _exportMessage = strings.exportCompleted(
          report.memberCount,
          report.archiveBytes.toInt() ~/ 1024,
          report.destination,
        );
        if (report.mediaMissing > 0) {
          _exportMessage =
              '$_exportMessage\n${strings.exportMediaMissing(report.mediaMissing)}';
        }
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _exportMessage = '$error';
        _exportIsError = true;
      });
    } finally {
      if (mounted) setState(() => _phase = _JobPhase.idle);
    }
  }

  Future<void> _restore() async {
    final strings = AppLocalizations.of(context);
    final path = await widget.openPathPicker();
    if (!mounted || path == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(strings.restoreWarningTitle),
        content: Text(strings.restoreWarningMessage),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(strings.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(strings.restoreConfirm),
          ),
        ],
      ),
    );
    if (!mounted || confirmed != true) return;
    setState(() {
      _phase = _JobPhase.restoring;
      _restoreMessage = null;
      _restoreIsError = false;
    });
    try {
      final report = await widget.api.restoreUserArchive(archivePath: path);
      if (!mounted) return;
      setState(() {
        _restoreMessage = strings.restoreCompleted(
          report.restoredMembers,
          report.mediaRestored,
          report.safetyBackup,
        );
        if (report.resourcesRequiringReinstall.isNotEmpty) {
          _restoreMessage =
              '$_restoreMessage\n${strings.restoreReinstallRequired(report.resourcesRequiringReinstall.join('、'))}';
        }
        _restoreMessage = '$_restoreMessage\n${strings.restoreRestartHint}';
      });
      await _loadStatus();
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _restoreMessage = '$error';
        _restoreIsError = true;
      });
    } finally {
      if (mounted) setState(() => _phase = _JobPhase.idle);
    }
  }

  String _suggestedArchiveName() {
    final stamp = DateFormat('yyyyMMdd-HHmmss').format(DateTime.now());
    return 'gla-archive-$stamp.zip';
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final running = _phase != _JobPhase.idle;
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        _buildBackupSection(strings),
        const SizedBox(height: 16),
        _buildJobSection(
          strings,
          title: strings.exportSectionTitle,
          description: strings.exportDescription,
          buttonLabel: strings.exportButton,
          running: _phase == _JobPhase.exporting,
          runningLabel: strings.exportRunning,
          onPressed: running ? null : _export,
          message: _exportMessage,
          isError: _exportIsError,
        ),
        const SizedBox(height: 16),
        _buildJobSection(
          strings,
          title: strings.restoreSectionTitle,
          description: strings.restoreDescription,
          buttonLabel: strings.restoreButton,
          running: _phase == _JobPhase.restoring,
          runningLabel: strings.restoreRunning,
          onPressed: running ? null : _restore,
          message: _restoreMessage,
          isError: _restoreIsError,
        ),
        if (running) ...[
          const SizedBox(height: 16),
          OutlinedButton.icon(
            key: const Key('data-job-cancel'),
            onPressed: () => widget.api.cancelDataJob(),
            icon: const Icon(Icons.stop_circle_outlined),
            label: Text(strings.cancelDataJob),
          ),
        ],
      ],
    );
  }

  Widget _buildBackupSection(AppLocalizations strings) {
    final theme = Theme.of(context);
    final status = _status;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              strings.backupSectionTitle,
              style: theme.textTheme.titleMedium,
            ),
            const SizedBox(height: 8),
            if (_statusError != null)
              Text(
                _statusError!,
                style: TextStyle(color: theme.colorScheme.error),
              )
            else if (status == null)
              const Text('…')
            else ...[
              Text(
                key: const Key('backup-last-success'),
                status.lastSuccessAt == null
                    ? strings.backupNeverRun
                    : strings.backupLastSuccess(
                        _formatInstant(status.lastSuccessAt!),
                      ),
              ),
              Text(strings.backupRetained(status.retainedBackups)),
              if (status.lastFailureReason != null)
                Text(
                  key: const Key('backup-last-failure'),
                  strings.backupLastFailure(
                    _formatInstant(status.lastFailureAt ?? ''),
                    status.lastFailureReason!,
                  ),
                  style: TextStyle(color: theme.colorScheme.error),
                ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _buildJobSection(
    AppLocalizations strings, {
    required String title,
    required String description,
    required String buttonLabel,
    required bool running,
    required String runningLabel,
    required VoidCallback? onPressed,
    required String? message,
    required bool isError,
  }) {
    final theme = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: theme.textTheme.titleMedium),
            const SizedBox(height: 8),
            Text(description),
            const SizedBox(height: 12),
            if (running)
              Row(
                children: [
                  const SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  ),
                  const SizedBox(width: 8),
                  Text(runningLabel),
                ],
              )
            else
              FilledButton(onPressed: onPressed, child: Text(buttonLabel)),
            if (message != null) ...[
              const SizedBox(height: 12),
              SelectableText(
                message,
                style: isError
                    ? TextStyle(color: theme.colorScheme.error)
                    : null,
              ),
            ],
          ],
        ),
      ),
    );
  }

  String _formatInstant(String utc) {
    final parsed = DateTime.tryParse(utc);
    if (parsed == null) return utc;
    return DateFormat('yyyy-MM-dd HH:mm').format(parsed.toLocal());
  }
}
