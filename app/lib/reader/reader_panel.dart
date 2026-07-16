import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../language/language_api.dart';
import '../language/language_panel.dart';
import '../l10n/app_localizations.dart';
import '../resources/resource_api.dart';
import '../resources/resource_card.dart';
import '../src/rust/api/reader.dart';
import 'reader_api.dart';

enum _ReaderPhase {
  loading,
  idle,
  selectingSource,
  selectingRegion,
  monitoring,
}

class ReaderPanel extends StatefulWidget {
  const ReaderPanel({
    super.key,
    this.api = const RustReaderApi(),
    this.languageApi = const RustLanguageApi(),
    this.resourceApi = const RustResourceApi(),
    this.pollInterval = const Duration(milliseconds: 120),
  });

  final ReaderApi api;
  final LanguageApi languageApi;
  final ResourceApi resourceApi;
  final Duration pollInterval;

  @override
  State<ReaderPanel> createState() => _ReaderPanelState();
}

class _ReaderPanelState extends State<ReaderPanel> {
  final _gameTitle = TextEditingController(text: 'Fate/stay night');
  final _platform = TextEditingController(text: 'steam');
  final _profileName = TextEditingController(text: 'Fate default');
  final _editor = TextEditingController();
  final _sampleStep = TextEditingController(text: '4');
  final _deltaThreshold = TextEditingController(text: '6');
  final _stableDuration = TextEditingController(text: '450');

  _ReaderPhase _phase = _ReaderPhase.loading;
  String _statusMessage = '';
  String? _error;
  bool _busy = false;
  bool _previewPending = false;
  bool _pollPending = false;
  bool _saving = false;
  bool _recognizing = false;
  bool _active = false;
  bool _showShortcutFallback = false;
  String? _restoreToken;
  FramePreviewDto? _preview;
  List<ReaderHistoryDto> _history = const [];
  int _historyIndex = -1;
  NormalizedSelection _selection = const NormalizedSelection(
    x: 0.1,
    y: 0.65,
    width: 0.8,
    height: 0.25,
  );
  Timer? _previewTimer;
  Timer? _eventTimer;

  @override
  void initState() {
    super.initState();
    _loadStatus();
  }

  Future<void> _loadStatus() async {
    try {
      final status = await widget.api.status();
      if (!mounted) return;
      setState(() {
        _phase = _ReaderPhase.idle;
        _statusMessage = status.message;
      });
    } catch (error) {
      if (!mounted) return;
      _setError(error);
      setState(() => _phase = _ReaderPhase.idle);
    }
  }

  Future<void> _startSession() async {
    if (_busy || _gameTitle.text.trim().isEmpty) return;
    _cancelTimers();
    setState(() {
      _busy = true;
      _error = null;
      _phase = _ReaderPhase.selectingSource;
    });
    try {
      final started = await widget.api.start(
        gameTitle: _gameTitle.text.trim(),
        platformIdentifier: _optionalText(_platform.text),
        restoreToken: _restoreToken,
      );
      if (!mounted) return;
      setState(() {
        _busy = false;
        _active = true;
        _phase = _ReaderPhase.selectingRegion;
        _restoreToken = started.restoreToken;
        _showShortcutFallback =
            started.manualButtonFallback && !started.globalShortcutSupported;
      });
      await _refreshPreview();
      _previewTimer = Timer.periodic(
        const Duration(milliseconds: 300),
        (_) => _refreshPreview(),
      );
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _phase = _ReaderPhase.idle;
      });
      _setError(error);
    }
  }

  Future<void> _refreshPreview() async {
    if (_previewPending || _phase != _ReaderPhase.selectingRegion) return;
    _previewPending = true;
    try {
      final preview = await widget.api.preview();
      if (!mounted || preview == null) return;
      setState(() => _preview = preview);
    } catch (error) {
      if (mounted) _setError(error);
    } finally {
      _previewPending = false;
    }
  }

  Future<void> _confirmRegion() async {
    if (_busy || _preview == null) return;
    final sampleStep = int.tryParse(_sampleStep.text);
    final deltaThreshold = int.tryParse(_deltaThreshold.text);
    final stableDuration = int.tryParse(_stableDuration.text);
    if (sampleStep == null ||
        deltaThreshold == null ||
        stableDuration == null) {
      _setError(const FormatException('监测参数必须是整数'));
      return;
    }
    _previewTimer?.cancel();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await widget.api.configure(
        region: _selection,
        profileName: _profileName.text.trim(),
        sampleStep: sampleStep,
        meanDeltaThreshold: deltaThreshold,
        stableForMs: BigInt.from(stableDuration),
      );
      if (!mounted) return;
      setState(() {
        _busy = false;
        _phase = _ReaderPhase.monitoring;
        _statusMessage = '';
      });
      _eventTimer = Timer.periodic(widget.pollInterval, (_) => _pollEvent());
      unawaited(_listenForShortcut());
      await _pollEvent();
    } catch (error) {
      if (!mounted) return;
      setState(() => _busy = false);
      _setError(error);
    }
  }

  Future<void> _pollEvent() async {
    if (_pollPending || _phase != _ReaderPhase.monitoring) return;
    _pollPending = true;
    try {
      final event = await widget.api.poll();
      if (!mounted || event == null) return;
      if (event.kind == 'recognized') {
        setState(() => _recognizing = false);
        await _reloadHistory(focusUtteranceId: event.utteranceId);
      } else {
        final strings = AppLocalizations.of(context);
        final message = switch (event.kind) {
          'changed' => strings.changeDetected,
          'stabilizing' => strings.stabilizingText,
          'recognizing' => strings.recognizingText,
          'duplicate' => strings.duplicateIgnored,
          _ => event.message ?? event.kind,
        };
        setState(() {
          _statusMessage = message;
          _recognizing = event.kind == 'recognizing';
          if (event.kind == 'ocr_failed' || event.kind == 'capture_closed') {
            _error = event.message;
          }
        });
      }
    } catch (error) {
      if (mounted) {
        setState(() => _recognizing = false);
        _setError(error);
      }
    } finally {
      _pollPending = false;
    }
  }

  Future<void> _reloadHistory({String? focusUtteranceId}) async {
    final history = await widget.api.listHistory();
    if (!mounted) return;
    var index = history.isEmpty ? -1 : history.length - 1;
    if (focusUtteranceId != null) {
      final match = history.indexWhere(
        (item) => item.utteranceId == focusUtteranceId,
      );
      if (match >= 0) index = match;
    }
    setState(() {
      _history = history;
      _historyIndex = index;
      _statusMessage = '';
      _syncEditor();
    });
  }

  Future<void> _saveCorrection() async {
    final current = _currentHistory;
    if (_saving || current == null || _editor.text.isEmpty) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final updated = await widget.api.saveCorrection(
        utteranceId: current.utteranceId,
        correctedText: _editor.text,
      );
      if (!mounted) return;
      setState(() {
        _history = [..._history]..[_historyIndex] = updated;
        _saving = false;
        _syncEditor();
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => _saving = false);
      _setError(error);
    }
  }

  Future<void> _requestRecognition() async {
    if (_busy || _phase != _ReaderPhase.monitoring) return;
    setState(() {
      _error = null;
      _statusMessage = '';
      _recognizing = true;
    });
    try {
      await widget.api.recognizeLatest();
    } catch (error) {
      if (mounted) {
        setState(() => _recognizing = false);
        _setError(error);
      }
    }
  }

  Future<void> _listenForShortcut() async {
    while (mounted && _active && _phase == _ReaderPhase.monitoring) {
      try {
        await widget.api.waitForShortcut();
      } catch (_) {
        return;
      }
      if (!mounted || !_active || _phase != _ReaderPhase.monitoring) return;
      await _requestRecognition();
    }
  }

  void _navigateHistory(int delta) {
    final next = _historyIndex + delta;
    if (next < 0 || next >= _history.length) return;
    setState(() {
      _historyIndex = next;
      _syncEditor();
    });
  }

  void _syncEditor() {
    _editor.text = _currentHistory?.currentText ?? '';
    _editor.selection = TextSelection.collapsed(offset: _editor.text.length);
  }

  Future<void> _stopSession() async {
    if (_busy || !_active) return;
    _cancelTimers();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await widget.api.stop();
      if (!mounted) return;
      setState(() {
        _busy = false;
        _active = false;
        _phase = _ReaderPhase.idle;
        _preview = null;
        _statusMessage = '';
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => _busy = false);
      _setError(error);
    }
  }

  Future<void> _showImportDialog() async {
    final strings = AppLocalizations.of(context);
    final json = await showDialog<String>(
      context: context,
      builder: (context) => _ImportProfileDialog(strings: strings),
    );
    if (json == null || json.trim().isEmpty || !mounted) return;
    try {
      final profile = await widget.api.validateProfile(json);
      if (!mounted) return;
      setState(() {
        _gameTitle.text = profile.gameTitle;
        _platform.text = profile.platformIdentifier ?? '';
        _profileName.text = profile.profileName;
        _sampleStep.text = profile.sampleStep.toString();
        _deltaThreshold.text = profile.meanDeltaThreshold.toString();
        _stableDuration.text = profile.stableForMs.toString();
        _restoreToken = profile.restoreToken;
        _selection = NormalizedSelection(
          x: profile.regionX,
          y: profile.regionY,
          width: profile.regionWidth,
          height: profile.regionHeight,
        );
      });
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(strings.profileImported)));
      }
    } catch (error) {
      if (mounted) _setError(error);
    }
  }

  Future<void> _showExportDialog() async {
    final strings = AppLocalizations.of(context);
    try {
      final json = await widget.api.exportProfile();
      if (!mounted) return;
      await showDialog<void>(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(strings.exportProfile),
          content: SizedBox(width: 520, child: SelectableText(json)),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(strings.cancel),
            ),
            FilledButton.icon(
              onPressed: () async {
                await Clipboard.setData(ClipboardData(text: json));
                if (context.mounted) Navigator.pop(context);
                if (mounted) {
                  ScaffoldMessenger.of(this.context).showSnackBar(
                    SnackBar(content: Text(strings.profileCopied)),
                  );
                }
              },
              icon: const Icon(Icons.copy),
              label: Text(strings.copyProfile),
            ),
          ],
        ),
      );
    } catch (error) {
      if (mounted) _setError(error);
    }
  }

  void _setError(Object error) {
    setState(() => _error = error.toString());
  }

  void _cancelTimers() {
    _previewTimer?.cancel();
    _previewTimer = null;
    _eventTimer?.cancel();
    _eventTimer = null;
  }

  String? _optionalText(String value) {
    final trimmed = value.trim();
    return trimmed.isEmpty ? null : trimmed;
  }

  ReaderHistoryDto? get _currentHistory =>
      _historyIndex >= 0 && _historyIndex < _history.length
      ? _history[_historyIndex]
      : null;

  @override
  void dispose() {
    _cancelTimers();
    if (_active) unawaited(widget.api.stop());
    _gameTitle.dispose();
    _platform.dispose();
    _profileName.dispose();
    _editor.dispose();
    _sampleStep.dispose();
    _deltaThreshold.dispose();
    _stableDuration.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(strings.appTitle),
        actions: [
          IconButton(
            tooltip: strings.importProfile,
            onPressed: _busy ? null : _showImportDialog,
            icon: const Icon(Icons.file_open_outlined),
          ),
          IconButton(
            tooltip: strings.exportProfile,
            onPressed: _active && !_busy ? _showExportDialog : null,
            icon: const Icon(Icons.file_upload_outlined),
          ),
        ],
      ),
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _StatusCard(
                phase: _phase,
                message: _statusMessage,
                busy: _busy || _recognizing,
              ),
              if (_error != null) ...[
                const SizedBox(height: 12),
                MaterialBanner(
                  backgroundColor: Theme.of(context).colorScheme.errorContainer,
                  content: SelectionArea(
                    child: Text(strings.operationFailed(_error!)),
                  ),
                  actions: [
                    IconButton(
                      tooltip: strings.cancel,
                      onPressed: () => setState(() => _error = null),
                      icon: const Icon(Icons.close),
                    ),
                  ],
                ),
              ],
              const SizedBox(height: 16),
              switch (_phase) {
                _ReaderPhase.loading => const Center(
                  child: CircularProgressIndicator(),
                ),
                _ReaderPhase.idle => _buildSessionForm(strings),
                _ReaderPhase.selectingSource => _buildSelectingSource(strings),
                _ReaderPhase.selectingRegion => _buildRegionSelector(strings),
                _ReaderPhase.monitoring => _buildReader(strings),
              },
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildSessionForm(AppLocalizations strings) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ResourceCard(api: widget.resourceApi),
      const SizedBox(height: 16),
      TextField(
        controller: _gameTitle,
        decoration: InputDecoration(labelText: strings.gameTitleLabel),
      ),
      const SizedBox(height: 12),
      TextField(
        controller: _platform,
        decoration: InputDecoration(labelText: strings.platformLabel),
      ),
      const SizedBox(height: 20),
      FilledButton.icon(
        onPressed: _busy ? null : _startSession,
        icon: const Icon(Icons.screenshot_monitor),
        label: Text(strings.startSession),
      ),
    ],
  );

  Widget _buildSelectingSource(AppLocalizations strings) => Column(
    children: [
      const CircularProgressIndicator(),
      const SizedBox(height: 16),
      Text(strings.selectingSource, textAlign: TextAlign.center),
    ],
  );

  Widget _buildRegionSelector(AppLocalizations strings) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(
        strings.selectRegionTitle,
        style: Theme.of(context).textTheme.titleLarge,
      ),
      const SizedBox(height: 4),
      Text(strings.selectRegionHint),
      const SizedBox(height: 12),
      if (_preview == null)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 64),
          child: Column(
            children: [
              const CircularProgressIndicator(),
              const SizedBox(height: 12),
              Text(strings.waitingPreview),
            ],
          ),
        )
      else
        _RegionSelectionView(
          key: const Key('region-selector'),
          preview: _preview!,
          selection: _selection,
          onSelectionChanged: (selection) => setState(() {
            _selection = selection;
          }),
        ),
      const SizedBox(height: 12),
      TextField(
        controller: _profileName,
        decoration: InputDecoration(labelText: strings.profileNameLabel),
      ),
      ExpansionTile(
        tilePadding: EdgeInsets.zero,
        title: Text(strings.advancedSettings),
        children: [
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _sampleStep,
                  keyboardType: TextInputType.number,
                  decoration: InputDecoration(
                    labelText: strings.sampleStepLabel,
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: TextField(
                  controller: _deltaThreshold,
                  keyboardType: TextInputType.number,
                  decoration: InputDecoration(
                    labelText: strings.deltaThresholdLabel,
                  ),
                ),
              ),
            ],
          ),
          TextField(
            controller: _stableDuration,
            keyboardType: TextInputType.number,
            decoration: InputDecoration(labelText: strings.stableDurationLabel),
          ),
        ],
      ),
      if (_showShortcutFallback) ...[
        const SizedBox(height: 8),
        Text(strings.captureFallback),
      ],
      const SizedBox(height: 12),
      FilledButton(
        onPressed: _busy || _preview == null ? null : _confirmRegion,
        child: Text(strings.confirmRegion),
      ),
      TextButton(
        onPressed: _busy ? null : _stopSession,
        child: Text(strings.stopSession),
      ),
    ],
  );

  Widget _buildReader(AppLocalizations strings) {
    final current = _currentHistory;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (current == null)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 48),
            child: Text(strings.noHistory, textAlign: TextAlign.center),
          )
        else ...[
          _MetadataCard(item: current),
          const SizedBox(height: 12),
          TextField(
            key: const Key('reader-editor'),
            controller: _editor,
            minLines: 4,
            maxLines: 10,
            decoration: InputDecoration(
              labelText: strings.recognizedTextLabel,
              alignLabelWithHint: true,
              border: const OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: 12),
          FilledButton.icon(
            onPressed: _saving ? null : _saveCorrection,
            icon: const Icon(Icons.save_outlined),
            label: Text(
              _saving ? strings.savingCorrection : strings.saveCorrection,
            ),
          ),
          const SizedBox(height: 12),
          LanguagePanel(
            utteranceId: current.utteranceId,
            revisionNumber: current.revisionNumber,
            api: widget.languageApi,
          ),
          const SizedBox(height: 12),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              IconButton(
                tooltip: strings.previousSentence,
                onPressed: _historyIndex > 0
                    ? () => _navigateHistory(-1)
                    : null,
                icon: const Icon(Icons.arrow_back),
              ),
              Flexible(
                child: SelectionArea(
                  key: const Key('history-position-selection-area'),
                  child: Text(
                    strings.historyPosition(_historyIndex + 1, _history.length),
                    textAlign: TextAlign.center,
                  ),
                ),
              ),
              IconButton(
                tooltip: strings.nextSentence,
                onPressed: _historyIndex + 1 < _history.length
                    ? () => _navigateHistory(1)
                    : null,
                icon: const Icon(Icons.arrow_forward),
              ),
            ],
          ),
        ],
        const SizedBox(height: 20),
        FilledButton.tonalIcon(
          onPressed: _busy || _recognizing ? null : _requestRecognition,
          icon: const Icon(Icons.document_scanner_outlined),
          label: Text(strings.manualRecognize),
        ),
        const SizedBox(height: 8),
        OutlinedButton.icon(
          onPressed: _busy ? null : _stopSession,
          icon: const Icon(Icons.stop_circle_outlined),
          label: Text(strings.stopSession),
        ),
      ],
    );
  }
}

class _ImportProfileDialog extends StatefulWidget {
  const _ImportProfileDialog({required this.strings});

  final AppLocalizations strings;

  @override
  State<_ImportProfileDialog> createState() => _ImportProfileDialogState();
}

class _ImportProfileDialogState extends State<_ImportProfileDialog> {
  final _controller = TextEditingController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(widget.strings.importProfile),
    content: SizedBox(
      width: 520,
      child: TextField(
        controller: _controller,
        maxLines: 14,
        decoration: InputDecoration(labelText: widget.strings.profileJsonLabel),
      ),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: Text(widget.strings.cancel),
      ),
      FilledButton(
        onPressed: () => Navigator.pop(context, _controller.text),
        child: Text(widget.strings.validateImport),
      ),
    ],
  );
}

class _StatusCard extends StatelessWidget {
  const _StatusCard({
    required this.phase,
    required this.message,
    required this.busy,
  });

  final _ReaderPhase phase;
  final String message;
  final bool busy;

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final fallback = switch (phase) {
      _ReaderPhase.loading => strings.readerIdle,
      _ReaderPhase.idle => strings.readerIdle,
      _ReaderPhase.selectingSource => strings.selectingSource,
      _ReaderPhase.selectingRegion => strings.selectRegionTitle,
      _ReaderPhase.monitoring => strings.monitoringStatus,
    };
    return Card(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Row(
          children: [
            if (busy)
              const SizedBox.square(
                dimension: 18,
                child: CircularProgressIndicator(strokeWidth: 2),
              )
            else
              Icon(
                phase == _ReaderPhase.idle ? Icons.pause_circle : Icons.circle,
                size: 18,
                color: phase == _ReaderPhase.idle ? Colors.grey : Colors.green,
              ),
            const SizedBox(width: 10),
            Expanded(
              child: SelectionArea(
                key: const Key('reader-status-selection-area'),
                child: Text(message.isEmpty ? fallback : message),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _MetadataCard extends StatelessWidget {
  const _MetadataCard({required this.item});

  final ReaderHistoryDto item;

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final confidence = item.confidence;
    final lowConfidence = confidence != null && confidence < 0.5;
    return Card(
      key: lowConfidence ? const Key('low-confidence') : null,
      color: lowConfidence
          ? Theme.of(context).colorScheme.errorContainer
          : Theme.of(context).colorScheme.surfaceContainer,
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: SelectionArea(
          key: const Key('ocr-metadata-selection-area'),
          child: Wrap(
            spacing: 16,
            runSpacing: 8,
            children: [
              if (lowConfidence)
                Text(
                  strings.lowConfidence,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              Text(
                confidence == null
                    ? strings.unavailable
                    : '${(confidence * 100).toStringAsFixed(1)}%',
              ),
              Text(strings.milliseconds(item.elapsedMs.toInt())),
              Text('${item.engineName} · ${item.modelVersion}'),
            ],
          ),
        ),
      ),
    );
  }
}

class _RegionSelectionView extends StatefulWidget {
  const _RegionSelectionView({
    super.key,
    required this.preview,
    required this.selection,
    required this.onSelectionChanged,
  });

  final FramePreviewDto preview;
  final NormalizedSelection selection;
  final ValueChanged<NormalizedSelection> onSelectionChanged;

  @override
  State<_RegionSelectionView> createState() => _RegionSelectionViewState();
}

class _RegionSelectionViewState extends State<_RegionSelectionView> {
  Offset? _origin;

  @override
  Widget build(BuildContext context) => AspectRatio(
    aspectRatio: widget.preview.width / widget.preview.height,
    child: LayoutBuilder(
      builder: (context, constraints) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onPanStart: (details) {
          _origin = _normalize(details.localPosition, constraints.biggest);
        },
        onPanUpdate: (details) {
          final origin = _origin;
          if (origin == null) return;
          final current = _normalize(
            details.localPosition,
            constraints.biggest,
          );
          final left = math.min(origin.dx, current.dx);
          final top = math.min(origin.dy, current.dy);
          final width = math.max((origin.dx - current.dx).abs(), 0.01);
          final height = math.max((origin.dy - current.dy).abs(), 0.01);
          widget.onSelectionChanged(
            NormalizedSelection(
              x: left,
              y: top,
              width: math.min(width, 1 - left),
              height: math.min(height, 1 - top),
            ),
          );
        },
        child: Stack(
          fit: StackFit.expand,
          children: [
            Image.memory(widget.preview.pngBytes, fit: BoxFit.fill),
            CustomPaint(painter: _SelectionPainter(widget.selection)),
          ],
        ),
      ),
    ),
  );

  Offset _normalize(Offset point, Size size) => Offset(
    (point.dx / size.width).clamp(0.0, 1.0),
    (point.dy / size.height).clamp(0.0, 1.0),
  );
}

class _SelectionPainter extends CustomPainter {
  const _SelectionPainter(this.selection);

  final NormalizedSelection selection;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Rect.fromLTWH(
      selection.x * size.width,
      selection.y * size.height,
      selection.width * size.width,
      selection.height * size.height,
    );
    final shade = Paint()..color = Colors.black54;
    final path = Path()
      ..addRect(Offset.zero & size)
      ..addRect(rect)
      ..fillType = PathFillType.evenOdd;
    canvas.drawPath(path, shade);
    canvas.drawRect(
      rect,
      Paint()
        ..color = Colors.amber
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2,
    );
  }

  @override
  bool shouldRepaint(_SelectionPainter oldDelegate) =>
      oldDelegate.selection != selection;
}
