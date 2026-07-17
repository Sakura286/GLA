import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../l10n/app_localizations.dart';
import '../src/rust/api/review.dart';
import '../app_shell.dart' show AppShellScope;
import 'review_api.dart';

enum _ReviewPhase {
  loading,
  empty,
  front,
  answer,
  submitting,
  completed,
  error,
}

class ReviewPanel extends StatefulWidget {
  const ReviewPanel({
    super.key,
    this.api = const RustReviewApi(),
    this.tabIndex = 1,
  });

  final ReviewApi api;

  /// Index of this panel inside the app shell's navigation, used to refresh
  /// the session when the tab becomes visible again.
  final int tabIndex;

  @override
  State<ReviewPanel> createState() => _ReviewPanelState();
}

class _ReviewPanelState extends State<ReviewPanel> {
  final _shortcutFocus = FocusNode();
  ValueListenable<int>? _activeTab;

  _ReviewPhase _phase = _ReviewPhase.loading;
  ReviewProgressDto? _progress;
  List<ReviewQueueEntryDto> _entries = const [];
  int _index = 0;
  ReviewCardDto? _card;
  String? _error;
  int _answered = 0;
  bool _quotaExhausted = false;

  @override
  void initState() {
    super.initState();
    _startSession();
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

  /// The shell keeps this panel alive while hidden; rebuild the session when
  /// the tab becomes visible so newly collected cards and restores show up.
  void _onTabActivated() {
    if (_activeTab?.value == widget.tabIndex && mounted) {
      _startSession();
    }
  }

  Future<void> _startSession() async {
    setState(() {
      _phase = _ReviewPhase.loading;
      _error = null;
    });
    try {
      final session = await widget.api.startReviewSession();
      if (!mounted) return;
      _progress = session.progress;
      _entries = session.entries;
      _index = 0;
      _answered = 0;
      if (session.entries.isEmpty) {
        final progress = session.progress;
        _quotaExhausted =
            progress.newLimit > 0 &&
            progress.reviewLimit > 0 &&
            progress.newUsed >= progress.newLimit &&
            progress.reviewUsed >= progress.reviewLimit;
        setState(() => _phase = _ReviewPhase.empty);
        return;
      }
      await _promptCurrent();
    } catch (error) {
      if (!mounted) return;
      _setError(error);
    }
  }

  Future<void> _promptCurrent() async {
    try {
      final prompt = await widget.api.reviewPrompt(
        cardId: _entries[_index].cardId,
      );
      if (!mounted) return;
      if (prompt.sessionExpired || prompt.card == null) {
        await _startSession();
        return;
      }
      setState(() {
        _card = prompt.card;
        _phase = _ReviewPhase.front;
      });
    } catch (error) {
      if (!mounted) return;
      _setError(error);
    }
  }

  Future<void> _reveal() async {
    if (_phase != _ReviewPhase.front) return;
    try {
      await widget.api.revealReviewPrompt();
      if (!mounted) return;
      setState(() => _phase = _ReviewPhase.answer);
    } catch (error) {
      if (!mounted) return;
      _setError(error);
    }
  }

  Future<void> _submit(String rating) async {
    if (_phase != _ReviewPhase.answer) return;
    setState(() => _phase = _ReviewPhase.submitting);
    try {
      final result = await widget.api.submitReviewRating(rating: rating);
      if (!mounted) return;
      final applied = result.applied;
      if (result.sessionExpired || applied == null) {
        await _startSession();
        return;
      }
      _progress = applied.progress;
      _answered++;
      _index++;
      if (_index >= _entries.length) {
        setState(() {
          _card = null;
          _phase = _ReviewPhase.completed;
        });
      } else {
        await _promptCurrent();
      }
    } catch (error) {
      if (!mounted) return;
      _setError(error);
    }
  }

  void _setError(Object error) {
    setState(() {
      _error = error.toString();
      _phase = _ReviewPhase.error;
    });
  }

  bool get _shortcutsActive {
    if (!_shortcutFocus.hasFocus) return false;
    final primaryContext = FocusManager.instance.primaryFocus?.context;
    if (primaryContext != null &&
        primaryContext.findAncestorWidgetOfExactType<EditableText>() != null) {
      return false;
    }
    return true;
  }

  void _handleSpace() {
    if (_shortcutsActive && _phase == _ReviewPhase.front) unawaited(_reveal());
  }

  void _handleDigit(String rating) {
    if (_shortcutsActive && _phase == _ReviewPhase.answer) {
      unawaited(_submit(rating));
    }
  }

  Future<void> _showLimitsDialog() async {
    ReviewLimitsDto limits;
    try {
      limits = await widget.api.getReviewLimits();
    } catch (error) {
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(error.toString())));
      }
      return;
    }
    if (!mounted) return;
    final saved = await showDialog<bool>(
      context: context,
      builder: (context) =>
          _ReviewLimitsDialog(api: widget.api, initial: limits),
    );
    if (saved == true && mounted) await _startSession();
  }

  @override
  void dispose() {
    _activeTab?.removeListener(_onTabActivated);
    _shortcutFocus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final progress = _progress;
    return Scaffold(
      appBar: AppBar(
        title: Text(strings.reviewTabLabel),
        actions: [
          IconButton(
            tooltip: strings.reviewLimitsTitle,
            onPressed: _showLimitsDialog,
            icon: const Icon(Icons.tune_outlined),
          ),
        ],
      ),
      body: SafeArea(
        child: CallbackShortcuts(
          bindings: {
            const SingleActivator(LogicalKeyboardKey.space): _handleSpace,
            const SingleActivator(LogicalKeyboardKey.digit1): () =>
                _handleDigit('again'),
            const SingleActivator(LogicalKeyboardKey.digit2): () =>
                _handleDigit('hard'),
            const SingleActivator(LogicalKeyboardKey.digit3): () =>
                _handleDigit('good'),
            const SingleActivator(LogicalKeyboardKey.digit4): () =>
                _handleDigit('easy'),
          },
          child: Focus(
            focusNode: _shortcutFocus,
            autofocus: true,
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (progress != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 16),
                      child: Text(
                        strings.dailyProgress(
                          progress.newUsed,
                          progress.newLimit,
                          progress.reviewUsed,
                          progress.reviewLimit,
                        ),
                        textAlign: TextAlign.center,
                        style: Theme.of(context).textTheme.labelLarge,
                      ),
                    ),
                  switch (_phase) {
                    _ReviewPhase.loading => const Center(
                      child: CircularProgressIndicator(),
                    ),
                    _ReviewPhase.empty => _buildEmpty(strings),
                    _ReviewPhase.front => _buildFront(strings, _card!),
                    _ReviewPhase.answer => _buildAnswer(
                      strings,
                      _card!,
                      submitting: false,
                    ),
                    _ReviewPhase.submitting => _buildAnswer(
                      strings,
                      _card!,
                      submitting: true,
                    ),
                    _ReviewPhase.completed => _buildCompleted(strings),
                    _ReviewPhase.error => _buildError(strings),
                  },
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildEmpty(AppLocalizations strings) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 48),
    child: Text(
      _quotaExhausted ? strings.reviewQuotaExhausted : strings.reviewEmpty,
      textAlign: TextAlign.center,
    ),
  );

  Widget _buildFront(AppLocalizations strings, ReviewCardDto card) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      SelectionArea(
        key: const Key('review-lemma-selection-area'),
        child: Text(
          card.lemma,
          textAlign: TextAlign.center,
          style: Theme.of(context).textTheme.headlineMedium,
        ),
      ),
      if (card.sentence != null) ...[
        const SizedBox(height: 12),
        SelectionArea(
          key: const Key('review-sentence-selection-area'),
          child: Text(card.sentence!, textAlign: TextAlign.center),
        ),
      ],
      const SizedBox(height: 24),
      FilledButton.icon(
        onPressed: _reveal,
        icon: const Icon(Icons.visibility_outlined),
        label: Text(strings.revealAnswer),
      ),
    ],
  );

  Widget _buildAnswer(
    AppLocalizations strings,
    ReviewCardDto card, {
    required bool submitting,
  }) {
    final attribution = [
      if (card.sourceTitle != null) card.sourceTitle!,
      if (card.sourceLicense != null) card.sourceLicense!,
      if (card.attributionUrl != null) card.attributionUrl!,
    ].join('\n');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SelectionArea(
          key: const Key('review-lemma-selection-area'),
          child: Text(
            card.lemma,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.headlineMedium,
          ),
        ),
        if (card.sentence != null) ...[
          const SizedBox(height: 12),
          SelectionArea(
            key: const Key('review-sentence-selection-area'),
            child: Text(card.sentence!, textAlign: TextAlign.center),
          ),
        ],
        const SizedBox(height: 16),
        Text(
          card.reading,
          textAlign: TextAlign.center,
          style: Theme.of(context).textTheme.titleMedium,
        ),
        const SizedBox(height: 8),
        SelectionArea(
          key: const Key('review-definition-selection-area'),
          child: Text(card.definition, textAlign: TextAlign.center),
        ),
        if (card.gameTitle != null) ...[
          const SizedBox(height: 8),
          Text(
            card.gameTitle!,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodySmall,
          ),
        ],
        if (card.speaker != null)
          Text(
            card.speaker!,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodySmall,
          ),
        if (attribution.isNotEmpty) ...[
          const SizedBox(height: 8),
          SelectionArea(
            key: const Key('review-attribution-selection-area'),
            child: Text(
              attribution,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.labelSmall,
            ),
          ),
        ],
        if (card.mediaPath != null) ...[
          const SizedBox(height: 12),
          Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 200),
              child: Image.file(
                File(card.mediaPath!),
                fit: BoxFit.contain,
                errorBuilder: (context, error, stackTrace) =>
                    Text(strings.reviewImageUnavailable),
              ),
            ),
          ),
        ],
        const SizedBox(height: 24),
        if (submitting)
          const Padding(
            padding: EdgeInsets.only(bottom: 12),
            child: Center(
              child: SizedBox.square(
                dimension: 18,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
            ),
          ),
        _buildRatingButtons(strings, card, enabled: !submitting),
      ],
    );
  }

  Widget _buildRatingButtons(
    AppLocalizations strings,
    ReviewCardDto card, {
    required bool enabled,
  }) {
    final ratings = [
      ('again', strings.ratingAgain, card.againDays),
      ('hard', strings.ratingHard, card.hardDays),
      ('good', strings.ratingGood, card.goodDays),
      ('easy', strings.ratingEasy, card.easyDays),
    ];
    return Wrap(
      alignment: WrapAlignment.center,
      spacing: 8,
      runSpacing: 8,
      children: [
        for (final (rating, label, days) in ratings)
          FilledButton.tonal(
            key: Key('rating-$rating'),
            onPressed: enabled ? () => _submit(rating) : null,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(label),
                Text(
                  strings.reviewIntervalDays(days),
                  style: Theme.of(context).textTheme.labelSmall,
                ),
              ],
            ),
          ),
      ],
    );
  }

  Widget _buildCompleted(AppLocalizations strings) => Column(
    children: [
      const SizedBox(height: 32),
      const Icon(Icons.check_circle_outline, size: 48),
      const SizedBox(height: 12),
      Text(
        strings.reviewCompleted(_answered),
        textAlign: TextAlign.center,
        style: Theme.of(context).textTheme.titleMedium,
      ),
    ],
  );

  Widget _buildError(AppLocalizations strings) => MaterialBanner(
    backgroundColor: Theme.of(context).colorScheme.errorContainer,
    content: SelectionArea(child: Text(strings.operationFailed(_error ?? ''))),
    actions: [TextButton(onPressed: _startSession, child: Text(strings.retry))],
  );
}

class _ReviewLimitsDialog extends StatefulWidget {
  const _ReviewLimitsDialog({required this.api, required this.initial});

  final ReviewApi api;
  final ReviewLimitsDto initial;

  @override
  State<_ReviewLimitsDialog> createState() => _ReviewLimitsDialogState();
}

class _ReviewLimitsDialogState extends State<_ReviewLimitsDialog> {
  late final _newLimit = TextEditingController(
    text: widget.initial.newLimit.toString(),
  );
  late final _reviewLimit = TextEditingController(
    text: widget.initial.reviewLimit.toString(),
  );
  String? _newLimitError;
  String? _reviewLimitError;
  String? _submitError;
  bool _saving = false;

  static int? _parseLimit(String value) {
    final parsed = int.tryParse(value.trim());
    if (parsed == null || parsed < 0 || parsed > 9999) return null;
    return parsed;
  }

  Future<void> _save() async {
    final strings = AppLocalizations.of(context);
    final newLimit = _parseLimit(_newLimit.text);
    final reviewLimit = _parseLimit(_reviewLimit.text);
    setState(() {
      _newLimitError = newLimit == null ? strings.reviewLimitInvalid : null;
      _reviewLimitError = reviewLimit == null
          ? strings.reviewLimitInvalid
          : null;
      _submitError = null;
    });
    if (newLimit == null || reviewLimit == null) return;
    setState(() => _saving = true);
    try {
      await widget.api.updateReviewLimits(
        newLimit: newLimit,
        reviewLimit: reviewLimit,
      );
      if (!mounted) return;
      Navigator.pop(context, true);
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _submitError = error.toString();
      });
    }
  }

  @override
  void dispose() {
    _newLimit.dispose();
    _reviewLimit.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(strings.reviewLimitsTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          TextField(
            key: const Key('new-limit-field'),
            controller: _newLimit,
            keyboardType: TextInputType.number,
            decoration: InputDecoration(
              labelText: strings.reviewNewLimitLabel,
              errorText: _newLimitError,
            ),
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('review-limit-field'),
            controller: _reviewLimit,
            keyboardType: TextInputType.number,
            decoration: InputDecoration(
              labelText: strings.reviewDueLimitLabel,
              errorText: _reviewLimitError,
            ),
          ),
          if (_submitError != null) ...[
            const SizedBox(height: 12),
            Text(
              _submitError!,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(strings.cancel),
        ),
        FilledButton(
          onPressed: _saving ? null : _save,
          child: Text(strings.saveLimits),
        ),
      ],
    );
  }
}
