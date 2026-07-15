import 'package:flutter/material.dart';

import 'src/rust/api/health.dart';

/// Signature for the Rust health-check call. Defaults to the real generated
/// [healthCheck]; tests inject fakes to drive loading / result / error states.
typedef HealthCheckFn = Future<HealthReport> Function();

/// Phase 0 screen: invokes the Rust core and renders its health result.
class HealthScreen extends StatefulWidget {
  const HealthScreen({super.key, this.runHealthCheck = healthCheck});

  final HealthCheckFn runHealthCheck;

  @override
  State<HealthScreen> createState() => _HealthScreenState();
}

enum _Status { loading, ready, failed }

class _HealthScreenState extends State<HealthScreen> {
  _Status _status = _Status.loading;
  HealthReport? _report;
  Object? _error;

  @override
  void initState() {
    super.initState();
    _run();
  }

  Future<void> _run() async {
    setState(() {
      _status = _Status.loading;
      _report = null;
      _error = null;
    });
    try {
      final report = await widget.runHealthCheck();
      if (!mounted) return;
      setState(() {
        _report = report;
        _status = _Status.ready;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _error = error;
        _status = _Status.failed;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('GLA')),
      body: Center(child: _body()),
    );
  }

  Widget _body() {
    switch (_status) {
      case _Status.loading:
        return const _Pending();
      case _Status.failed:
        return _Failure(error: _error!, onRetry: _run);
      case _Status.ready:
        return _Result(report: _report!);
    }
  }
}

class _Pending extends StatelessWidget {
  const _Pending();

  @override
  Widget build(BuildContext context) {
    return const Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        CircularProgressIndicator(),
        SizedBox(height: 16),
        Text('Checking Rust core…'),
      ],
    );
  }
}

class _Result extends StatelessWidget {
  const _Result({required this.report});

  final HealthReport report;

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(
          report.healthy ? Icons.check_circle : Icons.warning,
          color: report.healthy ? Colors.green : Colors.orange,
          size: 48,
        ),
        const SizedBox(height: 12),
        Text(
          report.message,
          key: const Key('health-message'),
          style: Theme.of(context).textTheme.titleMedium,
        ),
        const SizedBox(height: 4),
        Text(
          'gla-ffi v${report.ffiCrateVersion}',
          key: const Key('health-version'),
        ),
      ],
    );
  }
}

class _Failure extends StatelessWidget {
  const _Failure({required this.error, required this.onRetry});

  final Object error;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const Icon(Icons.error_outline, color: Colors.red, size: 48),
        const SizedBox(height: 12),
        Text('Bridge error: $error'),
        const SizedBox(height: 12),
        ElevatedButton(onPressed: onRetry, child: const Text('Retry')),
      ],
    );
  }
}
