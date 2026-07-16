import '../src/rust/api/language.dart' as rust;

abstract interface class LanguageApi {
  Future<rust.JapaneseAnalysisDto> analyze(String utteranceId);

  Future<rust.DictionaryLookupDto> lookup({
    required String tokenId,
    required String targetLanguage,
    int limit = 20,
  });

  Future<void> replaceOverride({
    required String surface,
    String? lemma,
    required String reading,
  });

  Future<bool> removeOverride({required String surface, String? lemma});
}

class RustLanguageApi implements LanguageApi {
  const RustLanguageApi();

  @override
  Future<rust.JapaneseAnalysisDto> analyze(String utteranceId) =>
      rust.analyzeUtterance(utteranceId: utteranceId);

  @override
  Future<rust.DictionaryLookupDto> lookup({
    required String tokenId,
    required String targetLanguage,
    int limit = 20,
  }) => rust.lookupJapaneseToken(
    tokenId: tokenId,
    targetLanguage: targetLanguage,
    limit: limit,
  );

  @override
  Future<void> replaceOverride({
    required String surface,
    String? lemma,
    required String reading,
  }) => rust.replaceReadingOverride(
    surface: surface,
    lemma: lemma,
    reading: reading,
  );

  @override
  Future<bool> removeOverride({required String surface, String? lemma}) =>
      rust.removeReadingOverride(surface: surface, lemma: lemma);
}
