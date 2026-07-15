import 'package:flutter/material.dart';

import 'health_screen.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  runApp(const GlaApp());
}

/// Root of the GLA Phase 0 shell. Later phases replace the single health
/// screen with the reader, review, dictionary, settings and AI features.
class GlaApp extends StatelessWidget {
  const GlaApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'GLA',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(seedColor: Colors.indigo),
        useMaterial3: true,
      ),
      home: const HealthScreen(),
    );
  }
}
