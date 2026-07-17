import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../src/rust/api/language.dart';
import 'language_api.dart';

class LanguagePanel extends StatefulWidget {
  const LanguagePanel({
    super.key,
    required this.utteranceId,
    required this.revisionNumber,
    this.api = const RustLanguageApi(),
  });

  final String utteranceId;
  final int revisionNumber;
  final LanguageApi api;

  @override
  State<LanguagePanel> createState() => _LanguagePanelState();
}

class _LanguagePanelState extends State<LanguagePanel> {
  JapaneseAnalysisDto? _analysis;
  JapaneseTokenDto? _selected;
  DictionaryLookupDto? _lookup;
  Object? _error;
  bool _analyzing = true;
  bool _lookupPending = false;
  bool _showFurigana = true;
  String _targetLanguage = 'zh-CN';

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
      setState(() {
        _analysis = null;
        _selected = null;
        _lookup = null;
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
    setState(() {
      _selected = token;
      _lookup = null;
      _lookupPending = true;
      _error = null;
    });
    await _lookupSelected();
  }

  Future<void> _lookupSelected() async {
    final token = _selected;
    if (token == null) return;
    setState(() {
      _lookup = null;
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
              Row(
                children: [
                  Expanded(
                    child: SelectionArea(
                      key: const Key('selected-token-selection-area'),
                      child: Text(
                        '${_selected!.surface} · ${_selected!.lemma}',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                    ),
                  ),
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
    return SelectionArea(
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
                for (final sense in result.senses)
                  TextSpan(text: '\n${sense.displayedGloss}'),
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
