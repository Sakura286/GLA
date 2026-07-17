import 'package:flutter/material.dart';

import 'l10n/app_localizations.dart';
import 'reader/reader_panel.dart';
import 'review/review_panel.dart';

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    this.readerPanel = const ReaderPanel(),
    this.reviewPanel = const ReviewPanel(),
  });

  final Widget readerPanel;
  final Widget reviewPanel;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  int _index = 0;

  @override
  Widget build(BuildContext context) {
    final strings = AppLocalizations.of(context);
    // Phase 6B adds a third "数据" destination here for backup/export/restore.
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
    ];
    return Scaffold(
      body: IndexedStack(
        index: _index,
        children: [for (final destination in destinations) destination.child],
      ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _index,
        onDestinationSelected: (index) => setState(() => _index = index),
        destinations: [
          for (final destination in destinations)
            NavigationDestination(
              icon: Icon(destination.icon),
              label: destination.label,
            ),
        ],
      ),
    );
  }
}
