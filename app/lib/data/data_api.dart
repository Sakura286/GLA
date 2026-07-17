import '../src/rust/api/data.dart' as rust;

abstract interface class DataApi {
  Future<rust.BackupStatusDto> getBackupStatus();

  Future<rust.ExportReportDto> exportUserArchive({
    required String destinationPath,
  });

  Future<rust.RestoreReportDto> restoreUserArchive({
    required String archivePath,
  });

  Future<rust.DataJobStateDto> dataJobState();

  Future<bool> cancelDataJob();
}

class RustDataApi implements DataApi {
  const RustDataApi();

  @override
  Future<rust.BackupStatusDto> getBackupStatus() => rust.getBackupStatus();

  @override
  Future<rust.ExportReportDto> exportUserArchive({
    required String destinationPath,
  }) => rust.exportUserArchive(destinationPath: destinationPath);

  @override
  Future<rust.RestoreReportDto> restoreUserArchive({
    required String archivePath,
  }) => rust.restoreUserArchive(archivePath: archivePath);

  @override
  Future<rust.DataJobStateDto> dataJobState() => rust.dataJobState();

  @override
  Future<bool> cancelDataJob() => rust.cancelDataJob();
}
