import '../src/rust/api/collection.dart' as rust;

abstract interface class CollectionApi {
  Future<rust.CollectionStateDto> collectionState({
    required String lemma,
    String? reading,
  });

  Future<bool> screenshotAvailable({required String utteranceId});

  Future<rust.CollectionResultDto> collect({
    required String utteranceId,
    required String tokenId,
    required String revisionId,
    required String dictionaryId,
    required String dictionaryVersion,
    required String entryKey,
    required int senseOrdinal,
    required String confirmedLemma,
    required String confirmedReading,
    String? userDefinition,
  });

  Future<void> uncollect({required String cardId});
}

class RustCollectionApi implements CollectionApi {
  const RustCollectionApi();

  @override
  Future<rust.CollectionStateDto> collectionState({
    required String lemma,
    String? reading,
  }) => rust.collectionState(lemma: lemma, reading: reading);

  @override
  Future<bool> screenshotAvailable({required String utteranceId}) =>
      rust.collectionScreenshotAvailable(utteranceId: utteranceId);

  @override
  Future<rust.CollectionResultDto> collect({
    required String utteranceId,
    required String tokenId,
    required String revisionId,
    required String dictionaryId,
    required String dictionaryVersion,
    required String entryKey,
    required int senseOrdinal,
    required String confirmedLemma,
    required String confirmedReading,
    String? userDefinition,
  }) => rust.collectVocabularySense(
    utteranceId: utteranceId,
    tokenId: tokenId,
    revisionId: revisionId,
    dictionaryId: dictionaryId,
    dictionaryVersion: dictionaryVersion,
    entryKey: entryKey,
    senseOrdinal: senseOrdinal,
    confirmedLemma: confirmedLemma,
    confirmedReading: confirmedReading,
    userDefinition: userDefinition,
  );

  @override
  Future<void> uncollect({required String cardId}) =>
      rust.uncollectVocabularyCard(cardId: cardId);
}
