import 'dart:async';

import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../src/rust/api/resources.dart';
import 'resource_api.dart';

class ResourceCard extends StatefulWidget {
  const ResourceCard({
    super.key,
    this.api = const RustResourceApi(),
    this.pollInterval = const Duration(milliseconds: 250),
  });

  final ResourceApi api;
  final Duration pollInterval;

  @override
  State<ResourceCard> createState() => _ResourceCardState();
}

class _ResourceCardState extends State<ResourceCard> {
  ResourceStatusDto? _status;
  String? _error;
  Timer? _timer;
  bool _requestPending = false;

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  Future<void> _refresh() async {
    if (_requestPending) return;
    _requestPending = true;
    try {
      final status = await widget.api.status();
      if (!mounted) return;
      setState(() {
        _status = status;
        _error = status.state == 'error' ? status.message : null;
      });
      if (status.state == 'working') {
        _timer ??= Timer.periodic(widget.pollInterval, (_) => _refresh());
      } else {
        _timer?.cancel();
        _timer = null;
      }
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    } finally {
      _requestPending = false;
    }
  }

  Future<void> _startDownload() async {
    try {
      await widget.api.startDownload();
      await _refresh();
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _cancel() async {
    await widget.api.cancel();
    await _refresh();
  }

  Future<void> _showOfflineDialog() async {
    final paths = await showDialog<List<String>>(
      context: context,
      builder: (context) => const _OfflineResourceDialog(),
    );
    if (paths == null || !mounted) return;
    try {
      await widget.api.startOfflineInstall(
        analyzerArchivePath: paths[0],
        simplifiedDictionaryPath: paths[1],
        traditionalDictionaryPath: paths[2],
      );
      await _refresh();
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final status = _status;
    final working = status?.state == 'working';
    final ready = status?.state == 'ready';
    final ratio = status != null && status.total > BigInt.zero
        ? status.completed.toDouble() / status.total.toDouble()
        : null;
    return Card(
      key: const Key('phase5-resource-card'),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              strings.resourceTitle,
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 6),
            SelectionArea(
              key: const Key('resource-status-selection-area'),
              child: Text(status?.message ?? strings.resourceChecking),
            ),
            if (working) ...[
              const SizedBox(height: 10),
              LinearProgressIndicator(value: ratio?.clamp(0, 1)),
              if (ratio != null) ...[
                const SizedBox(height: 4),
                SelectionArea(
                  child: Text('${(ratio * 100).toStringAsFixed(1)}%'),
                ),
              ],
              TextButton(
                onPressed: _cancel,
                child: Text(strings.resourceCancel),
              ),
            ] else if (ready) ...[
              const SizedBox(height: 8),
              SelectionArea(
                key: const Key('resource-attribution-selection-area'),
                child: Text(strings.resourceAttribution),
              ),
            ] else ...[
              const SizedBox(height: 10),
              FilledButton(
                onPressed: _startDownload,
                child: Text(strings.resourceDownload),
              ),
              TextButton(
                onPressed: _showOfflineDialog,
                child: Text(strings.resourceOffline),
              ),
            ],
            if (_error != null)
              SelectionArea(
                child: Text(
                  _error!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _OfflineResourceDialog extends StatefulWidget {
  const _OfflineResourceDialog();

  @override
  State<_OfflineResourceDialog> createState() => _OfflineResourceDialogState();
}

class _OfflineResourceDialogState extends State<_OfflineResourceDialog> {
  final _analyzer = TextEditingController();
  final _simplified = TextEditingController();
  final _traditional = TextEditingController();

  @override
  void dispose() {
    _analyzer.dispose();
    _simplified.dispose();
    _traditional.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(strings.resourceOffline),
      content: SizedBox(
        width: 560,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: _analyzer,
              decoration: InputDecoration(
                labelText: strings.resourceAnalyzerPath,
              ),
            ),
            TextField(
              controller: _simplified,
              decoration: InputDecoration(
                labelText: strings.resourceSimplifiedPath,
              ),
            ),
            TextField(
              controller: _traditional,
              decoration: InputDecoration(
                labelText: strings.resourceTraditionalPath,
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(strings.cancel),
        ),
        FilledButton(
          onPressed: () {
            final paths = [
              _analyzer.text.trim(),
              _simplified.text.trim(),
              _traditional.text.trim(),
            ];
            if (paths.every((path) => path.isNotEmpty)) {
              Navigator.pop(context, paths);
            }
          },
          child: Text(strings.resourceValidateInstall),
        ),
      ],
    );
  }
}
