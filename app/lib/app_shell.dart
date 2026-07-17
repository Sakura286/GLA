import 'package:flutter/foundation.dart';

import 'package:flutter/material.dart';

import 'data/data_panel.dart';
import 'l10n/app_localizations.dart';
import 'reader/reader_panel.dart';
import 'review/review_panel.dart';

/// Carries the active destination index to panels kept alive by the
/// [IndexedStack], so a hidden panel can refresh its data when its tab
/// becomes visible again.
class AppShellScope extends InheritedNotifier<ValueNotifier<int>> {
  const AppShellScope({
    required ValueNotifier<int> activeTab,
    required super.child,
    super.key,
  }) : super(notifier: activeTab);

  static ValueListenable<int>? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AppShellScope>()?.notifier;
}

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    this.readerPanel = const ReaderPanel(),
    this.reviewPanel = const ReviewPanel(),
    this.dataPanel = const DataPanel(),
  });

  final Widget readerPanel;
  final Widget reviewPanel;
  final Widget dataPanel;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  int _index = 0;
  final ValueNotifier<int> _activeTab = ValueNotifier<int>(0);

  @override
  void dispose() {
    _activeTab.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    final destinations = [
      (
        icon: Icons.menu_book_outlined,
        label: strings.readerTabLabel,
        child: widget.readerPanel,
      ),
      (
        icon: Icons.rate_review_outlined,
        label: strings.reviewTabLabel,
        child: widget.reviewPanel,
      ),
      (
        icon: Icons.archive_outlined,
        label: strings.dataTabLabel,
        child: widget.dataPanel,
      ),
    ];
    return AppShellScope(
      activeTab: _activeTab,
      child: Scaffold(
        body: IndexedStack(
          index: _index,
          children: [for (final destination in destinations) destination.child],
        ),
        bottomNavigationBar: NavigationBar(
          selectedIndex: _index,
          onDestinationSelected: (index) {
            setState(() => _index = index);
            _activeTab.value = index;
          },
          destinations: [
            for (final destination in destinations)
              NavigationDestination(
                icon: Icon(destination.icon),
                label: destination.label,
              ),
          ],
        ),
      ),
    );
  }
}
