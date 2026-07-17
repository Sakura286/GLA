import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../collection/collection_api.dart';
import '../l10n/app_localizations.dart';
import '../src/rust/api/collection.dart';
import '../src/rust/api/language.dart';
import 'language_api.dart';

class LanguagePanel extends StatefulWidget {
  const LanguagePanel({
    super.key,
    required this.utteranceId,
    required this.revisionNumber,
    this.api = const RustLanguageApi(),
    this.collectionApi = const RustCollectionApi(),
  });

  final String utteranceId;
  final int revisionNumber;
  final LanguageApi api;
  final CollectionApi collectionApi;

  @override
  State<LanguagePanel> createState() => _LanguagePanelState();
}

class _LanguagePanelState extends State<LanguagePanel> {
  JapaneseAnalysisDto? _analysis;
  JapaneseTokenDto? _selected;
  DictionaryLookupDto? _lookup;
  ({DictionaryResultDto result, DictionarySenseDto sense})? _selectedSense;
  CollectionStateDto? _collectionState;
  final Map<String, TapGestureRecognizer> _senseRecognizers = {};
  Object? _error;
  bool _analyzing = true;
  bool _lookupPending = false;
  bool _showFurigana = true;
  String _targetLanguage = 'zh-CN';

  @override
  void dispose() {
    _clearSenseRecognizers();
    super.dispose();
  }

  TapGestureRecognizer _recognizerFor(
    DictionaryResultDto result,
    DictionarySenseDto sense,
  ) {
    return _senseRecognizers.putIfAbsent(
      '${result.dictionaryId}/${result.entryKey}/${sense.ordinal}',
      () => TapGestureRecognizer()..onTap = () => _selectSense(result, sense),
    );
  }

  void _selectSense(DictionaryResultDto result, DictionarySenseDto sense) {
    setState(() => _selectedSense = (result: result, sense: sense));
  }

  void _clearSenseRecognizers() {
    for (final recognizer in _senseRecognizers.values) {
      recognizer.dispose();
    }
    _senseRecognizers.clear();
  }

  @override
  void initState() {
    super.initState();
    _analyze();
  }

  @override
  void didUpdateWidget(covariant LanguagePanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.utteranceId != widget.utteranceId ||
        oldWidget.revisionNumber != widget.revisionNumber) {
      _clearSenseRecognizers();
      setState(() {
        _analysis = null;
        _selected = null;
        _lookup = null;
        _selectedSense = null;
        _collectionState = null;
        _error = null;
        _analyzing = true;
      });
      _analyze();
    }
  }

  Future<void> _analyze() async {
    try {
      final analysis = await widget.api.analyze(widget.utteranceId);
      if (!mounted) return;
      setState(() {
        _analysis = analysis;
        _analyzing = false;
        _error = null;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _analyzing = false;
        _error = error;
      });
    }
  }

  Future<void> _select(JapaneseTokenDto token) async {
    _clearSenseRecognizers();
    setState(() {
      _selected = token;
      _lookup = null;
      _selectedSense = null;
      _collectionState = null;
      _lookupPending = true;
      _error = null;
    });
    await Future.wait([_lookupSelected(), _refreshCollectionState()]);
  }

  Future<void> _refreshCollectionState() async {
    final token = _selected;
    if (token == null) return;
    try {
      final state = await widget.collectionApi.collectionState(
        lemma: token.lemma,
        reading: token.readingHiragana,
      );
      if (!mounted || _selected?.id != token.id) return;
      setState(() => _collectionState = state);
    } catch (error) {
      if (!mounted || _selected?.id != token.id) return;
      setState(() => _error = error);
    }
  }

  Future<void> _lookupSelected() async {
    final token = _selected;
    if (token == null) return;
    _clearSenseRecognizers();
    setState(() {
      _lookup = null;
      _selectedSense = null;
      _lookupPending = true;
    });
    try {
      final lookup = await widget.api.lookup(
        tokenId: token.id,
        targetLanguage: _targetLanguage,
      );
      if (!mounted || _selected?.id != token.id) return;
      setState(() {
        _lookup = lookup;
        _lookupPending = false;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _lookupPending = false;
        _error = error;
      });
    }
  }

  bool _isSenseSelected(DictionaryResultDto result, DictionarySenseDto sense) {
    final selected = _selectedSense;
    return selected != null &&
        selected.result.dictionaryId == result.dictionaryId &&
        selected.result.entryKey == result.entryKey &&
        selected.sense.ordinal == sense.ordinal;
  }

  Future<void> _openCollectDialog() async {
    final selection = _selectedSense;
    final token = _selected;
    final analysis = _analysis;
    if (selection == null || token == null || analysis == null) return;
    final result = await showDialog<CollectionResultDto>(
      context: context,
      builder: (context) => _CollectDialog(
        token: token,
        result: selection.result,
        sense: selection.sense,
        screenshotAvailable: widget.collectionApi.screenshotAvailable(
          utteranceId: widget.utteranceId,
        ),
        onConfirm: (lemma, reading, userDefinition) =>
            widget.collectionApi.collect(
              utteranceId: widget.utteranceId,
              tokenId: token.id,
              revisionId: analysis.revisionId,
              dictionaryId: selection.result.dictionaryId,
              dictionaryVersion: selection.result.activeVersion,
              entryKey: selection.result.entryKey,
              senseOrdinal: selection.sense.ordinal,
              confirmedLemma: lemma,
              confirmedReading: reading,
              userDefinition: userDefinition,
            ),
      ),
    );
    if (result == null || !mounted) return;
    final strings = AppLocalizations.of(context);
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(_outcomeMessage(strings, result.outcome))),
    );
    await _refreshCollectionState();
  }

  Future<void> _uncollect() async {
    final cardId = _collectionState?.cardId;
    if (cardId == null) return;
    final strings = AppLocalizations.of(context);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(strings.uncollectConfirmTitle),
        content: Text(strings.uncollectConfirmMessage),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(strings.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(strings.uncollect),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    try {
      await widget.collectionApi.uncollect(cardId: cardId);
      if (!mounted) return;
      await _refreshCollectionState();
    } catch (error) {
      if (mounted) setState(() => _error = error);
    }
  }

  String _outcomeMessage(AppLocalizations strings, String outcome) =>
      switch (outcome) {
        'restored' => strings.collectionRestored,
        'example_added' => strings.collectionExampleAdded,
        'already_collected' => strings.collectionAlreadyCollected,
        _ => strings.collected,
      };

  Future<void> _changeTarget(int index) async {
    _targetLanguage = const ['zh-CN', 'en', 'ja'][index];
    await _lookupSelected();
  }

  Future<void> _editOverride() async {
    final token = _selected;
    if (token == null) return;
    final reading = await showDialog<String>(
      context: context,
      builder: (context) => _ReadingOverrideDialog(token: token),
    );
    if (reading == null || !mounted) return;
    try {
      await widget.api.replaceOverride(
        surface: token.surface,
        lemma: token.lemma,
        reading: reading,
      );
      if (!mounted) return;
      setState(() {
        _selected = null;
        _lookup = null;
        _analyzing = true;
      });
      await _analyze();
    } catch (error) {
      if (mounted) setState(() => _error = error);
    }
  }

  Future<void> _removeOverride() async {
    final token = _selected;
    if (token == null) return;
    try {
      await widget.api.removeOverride(
        surface: token.surface,
        lemma: token.lemma,
      );
      if (!mounted) return;
      setState(() {
        _selected = null;
        _lookup = null;
        _analyzing = true;
      });
      await _analyze();
    } catch (error) {
      if (mounted) setState(() => _error = error);
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return Card(
      key: const Key('language-panel'),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.languageAnalysisTitle),
              subtitle: Text(strings.furiganaToggle),
              value: _showFurigana,
              onChanged: (value) => setState(() => _showFurigana = value),
            ),
            if (_analyzing)
              const Center(child: CircularProgressIndicator())
            else if (_analysis != null)
              Wrap(
                spacing: 6,
                runSpacing: 8,
                children: _analysis!.tokens
                    .map(
                      (token) => _TokenTarget(
                        token: token,
                        showFurigana: _showFurigana,
                        selected: token.id == _selected?.id,
                        onTap: () => _select(token),
                      ),
                    )
                    .toList(),
              ),
            if (_error != null) ...[
              const SizedBox(height: 8),
              SelectionArea(
                child: Text(
                  strings.operationFailed(_error.toString()),
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            ],
            if (_selected != null) ...[
              const Divider(height: 24),
              SelectionArea(
                key: const Key('selected-token-selection-area'),
                child: Text(
                  '${_selected!.surface} · ${_selected!.lemma}',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              Wrap(
                spacing: 4,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  if (_collectionState?.collected == true) ...[
                    Chip(
                      key: const Key('collected-indicator'),
                      label: Text(strings.collected),
                    ),
                    TextButton(
                      onPressed: _uncollect,
                      child: Text(strings.uncollect),
                    ),
                  ],
                  TextButton(
                    onPressed: _editOverride,
                    child: Text(strings.editReading),
                  ),
                  if (_selected!.readingOverridden)
                    TextButton(
                      onPressed: _removeOverride,
                      child: Text(strings.removeReadingOverride),
                    ),
                ],
              ),
              DefaultTabController(
                length: 3,
                child: Column(
                  children: [
                    TabBar(
                      onTap: _changeTarget,
                      tabs: [
                        Tab(text: strings.chineseDictionary),
                        Tab(text: strings.englishDictionary),
                        Tab(text: strings.japaneseDictionary),
                      ],
                    ),
                    const SizedBox(height: 12),
                    _buildLookup(strings),
                  ],
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _buildLookup(AppLocalizations strings) {
    if (_lookupPending) return const CircularProgressIndicator();
    final lookup = _lookup;
    if (lookup == null) return const SizedBox.shrink();
    if (!lookup.installed) {
      return SelectionArea(child: Text(strings.dictionaryNotInstalled));
    }
    if (lookup.results.isEmpty) {
      return SelectionArea(child: Text(strings.noDictionaryMatch));
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SelectionArea(
          key: const Key('dictionary-result-selection-area'),
          child: Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Text.rich(
              TextSpan(
                children: [
                  for (final (index, result) in lookup.results.indexed) ...[
                    if (index > 0) const TextSpan(text: '\n\n'),
                    TextSpan(
                      text: result.reading == null
                          ? result.term
                          : '${result.term}【${result.reading}】',
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                    for (final sense in result.senses) ...[
                      const TextSpan(text: '\n'),
                      WidgetSpan(
                        alignment: PlaceholderAlignment.middle,
                        child: _SenseRadio(
                          key: Key(
                            'sense-row-${result.entryKey}-${sense.ordinal}',
                          ),
                          selected: _isSenseSelected(result, sense),
                          onTap: () => _selectSense(result, sense),
                        ),
                      ),
                      TextSpan(
                        text: ' ${sense.displayedGloss}',
                        recognizer: _recognizerFor(result, sense),
                      ),
                    ],
                    TextSpan(
                      text:
                          '\n${result.dictionaryTitle} · ${result.activeVersion} · CC BY-SA 4.0 · ${strings.modified}',
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                    if (result.attributionUrl != null)
                      TextSpan(text: '\n${result.attributionUrl}'),
                  ],
                ],
              ),
            ),
          ),
        ),
        Align(
          alignment: Alignment.centerLeft,
          child: FilledButton(
            key: const Key('collect-sense-button'),
            onPressed: _selectedSense == null ? null : _openCollectDialog,
            child: Text(strings.collectSense),
          ),
        ),
      ],
    );
  }
}

class _SenseRadio extends StatelessWidget {
  const _SenseRadio({super.key, required this.selected, required this.onTap});

  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return InkResponse(
      onTap: onTap,
      radius: 16,
      child: Icon(
        selected ? Icons.radio_button_checked : Icons.radio_button_off,
        size: 18,
      ),
    );
  }
}

class _CollectDialog extends StatefulWidget {
  const _CollectDialog({
    required this.token,
    required this.result,
    required this.sense,
    required this.screenshotAvailable,
    required this.onConfirm,
  });

  final JapaneseTokenDto token;
  final DictionaryResultDto result;
  final DictionarySenseDto sense;
  final Future<bool> screenshotAvailable;
  final Future<CollectionResultDto> Function(
    String confirmedLemma,
    String confirmedReading,
    String? userDefinition,
  )
  onConfirm;

  @override
  State<_CollectDialog> createState() => _CollectDialogState();
}

class _CollectDialogState extends State<_CollectDialog> {
  late final TextEditingController _lemma = TextEditingController(
    text: widget.token.lemma,
  );
  late final TextEditingController _reading = TextEditingController(
    text: widget.token.readingHiragana ?? '',
  );
  late final TextEditingController _definition = TextEditingController(
    text: widget.sense.displayedGloss,
  );
  bool _submitting = false;
  Object? _error;

  @override
  void dispose() {
    _lemma.dispose();
    _reading.dispose();
    _definition.dispose();
    super.dispose();
  }

  Future<void> _confirm() async {
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      final definition = _definition.text;
      final result = await widget.onConfirm(
        _lemma.text.trim(),
        _reading.text.trim(),
        definition == widget.sense.displayedGloss ? null : definition,
      );
      if (!mounted) return;
      Navigator.pop(context, result);
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = error;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(strings.collectDialogTitle),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            TextField(
              key: const Key('collect-lemma-field'),
              controller: _lemma,
              decoration: InputDecoration(labelText: strings.collectLemmaLabel),
            ),
            const SizedBox(height: 8),
            TextField(
              key: const Key('collect-reading-field'),
              controller: _reading,
              decoration: InputDecoration(
                labelText: strings.collectReadingLabel,
              ),
            ),
            const SizedBox(height: 8),
            TextField(
              key: const Key('collect-definition-field'),
              controller: _definition,
              minLines: 3,
              maxLines: 6,
              decoration: InputDecoration(
                labelText: strings.collectDefinitionLabel,
                alignLabelWithHint: true,
              ),
            ),
            const SizedBox(height: 12),
            Text(
              strings.collectionSource(
                widget.result.dictionaryTitle,
                widget.sense.ordinal + 1,
              ),
            ),
            FutureBuilder<bool>(
              future: widget.screenshotAvailable,
              builder: (context, snapshot) {
                if (!snapshot.hasData) return const SizedBox.shrink();
                return Text(
                  snapshot.data!
                      ? strings.screenshotAttached
                      : strings.screenshotUnavailable,
                );
              },
            ),
            if (_error != null) ...[
              const SizedBox(height: 8),
              Text(
                _error.toString(),
                key: const Key('collect-error'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: _submitting ? null : () => Navigator.pop(context),
          child: Text(strings.cancel),
        ),
        FilledButton(
          key: const Key('collect-confirm-button'),
          onPressed: _submitting ? null : _confirm,
          child: _submitting
              ? const SizedBox(
                  width: 18,
                  height: 18,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : Text(strings.confirmCollect),
        ),
      ],
    );
  }
}

class _TokenTarget extends StatelessWidget {
  const _TokenTarget({
    required this.token,
    required this.showFurigana,
    required this.selected,
    required this.onTap,
  });

  final JapaneseTokenDto token;
  final bool showFurigana;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return Semantics(
      button: true,
      selected: selected,
      excludeSemantics: true,
      label: token.alignmentUncertain
          ? strings.uncertainFurigana(token.surface)
          : token.surface,
      child: InkWell(
        key: Key('token-${token.id}'),
        onTap: onTap,
        borderRadius: BorderRadius.circular(6),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(6),
            border: Border.all(
              color: token.alignmentUncertain
                  ? Theme.of(context).colorScheme.error
                  : selected
                  ? Theme.of(context).colorScheme.primary
                  : Theme.of(context).colorScheme.outlineVariant,
              style: token.alignmentUncertain
                  ? BorderStyle.solid
                  : BorderStyle.solid,
              width: token.alignmentUncertain ? 2 : 1,
            ),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (showFurigana)
                Text(
                  token.furiganaSegments
                      .map((segment) => segment.reading ?? '')
                      .join(),
                  key: Key('furigana-${token.id}'),
                  style: Theme.of(context).textTheme.labelSmall,
                ),
              Text(token.surface),
            ],
          ),
        ),
      ),
    );
  }
}

class _ReadingOverrideDialog extends StatefulWidget {
  const _ReadingOverrideDialog({required this.token});

  final JapaneseTokenDto token;

  @override
  State<_ReadingOverrideDialog> createState() => _ReadingOverrideDialogState();
}

class _ReadingOverrideDialogState extends State<_ReadingOverrideDialog> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.token.readingHiragana,
  );

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(strings.editReading),
      content: TextField(
        key: const Key('reading-override-field'),
        controller: _controller,
        decoration: InputDecoration(labelText: strings.readingHiragana),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(strings.cancel),
        ),
        FilledButton(
          onPressed: () {
            final reading = _controller.text.trim();
            if (reading.isNotEmpty) Navigator.pop(context, reading);
          },
          child: Text(strings.saveReadingOverride),
        ),
      ],
    );
  }
}
