import '../src/rust/api/resources.dart' as rust;

abstract interface class ResourceApi {
  Future<rust.ResourceStatusDto> status();

  Future<void> startDownload();

  Future<void> startOfflineInstall({
    required String analyzerArchivePath,
    required String simplifiedDictionaryPath,
    required String traditionalDictionaryPath,
  });

  Future<bool> cancel();
}

class RustResourceApi implements ResourceApi {
  const RustResourceApi();

  @override
  Future<rust.ResourceStatusDto> status() => rust.phase5ResourceStatus();

  @override
  Future<void> startDownload() => rust.startPhase5ResourceDownload();

  @override
  Future<void> startOfflineInstall({
    required String analyzerArchivePath,
    required String simplifiedDictionaryPath,
    required String traditionalDictionaryPath,
  }) => rust.startPhase5ResourceOfflineInstall(
    analyzerArchivePath: analyzerArchivePath,
    simplifiedDictionaryPath: simplifiedDictionaryPath,
    traditionalDictionaryPath: traditionalDictionaryPath,
  );

  @override
  Future<bool> cancel() => rust.cancelPhase5ResourceInstall();
}
