import '../src/rust/api/reader.dart' as rust;

class NormalizedSelection {
  const NormalizedSelection({
    required this.x,
    required this.y,
    required this.width,
    required this.height,
  });

  final double x;
  final double y;
  final double width;
  final double height;
}

abstract interface class ReaderApi {
  Future<rust.ReaderStatusDto> status();

  Future<rust.CaptureStartDto> start({
    required String gameTitle,
    String? platformIdentifier,
    String? restoreToken,
  });

  Future<rust.FramePreviewDto?> preview();

  Future<void> configure({
    required NormalizedSelection region,
    required String profileName,
    required int sampleStep,
    required int meanDeltaThreshold,
    required BigInt stableForMs,
  });

  Future<rust.ReaderEventDto?> poll();

  Future<BigInt> recognizeLatest();

  Future<void> waitForShortcut();

  Future<List<rust.ReaderHistoryDto>> listHistory();

  Future<rust.ReaderHistoryDto> saveCorrection({
    required String utteranceId,
    required String correctedText,
  });

  Future<String> exportProfile();

  Future<rust.GameProfileDto> validateProfile(String json);

  Future<void> stop();
}

class RustReaderApi implements ReaderApi {
  const RustReaderApi();

  @override
  Future<rust.ReaderStatusDto> status() => rust.readerStatus();

  @override
  Future<rust.CaptureStartDto> start({
    required String gameTitle,
    String? platformIdentifier,
    String? restoreToken,
  }) => rust.startReaderCapture(
    gameTitle: gameTitle,
    platformIdentifier: platformIdentifier,
    restoreToken: restoreToken,
  );

  @override
  Future<rust.FramePreviewDto?> preview() => rust.readerPreview();

  @override
  Future<void> configure({
    required NormalizedSelection region,
    required String profileName,
    required int sampleStep,
    required int meanDeltaThreshold,
    required BigInt stableForMs,
  }) => rust.configureReaderRegion(
    regionX: region.x,
    regionY: region.y,
    regionWidth: region.width,
    regionHeight: region.height,
    profileName: profileName,
    sampleStep: sampleStep,
    meanDeltaThreshold: meanDeltaThreshold,
    stableForMs: stableForMs,
  );

  @override
  Future<rust.ReaderEventDto?> poll() => rust.pollReaderEvent();

  @override
  Future<BigInt> recognizeLatest() => rust.requestReaderRecognition();

  @override
  Future<void> waitForShortcut() => rust.waitForReaderShortcut();

  @override
  Future<List<rust.ReaderHistoryDto>> listHistory() => rust.listReaderHistory();

  @override
  Future<rust.ReaderHistoryDto> saveCorrection({
    required String utteranceId,
    required String correctedText,
  }) => rust.saveReaderCorrection(
    utteranceId: utteranceId,
    correctedText: correctedText,
  );

  @override
  Future<String> exportProfile() => rust.exportActiveGameProfile();

  @override
  Future<rust.GameProfileDto> validateProfile(String json) =>
      rust.validateGameProfileJson(json: json);

  @override
  Future<void> stop() => rust.stopReaderCapture();
}
