import '../src/rust/api/review.dart' as rust;

abstract interface class ReviewApi {
  Future<rust.ReviewSessionDto> startReviewSession();

  Future<rust.ReviewPromptDto> reviewPrompt({required String cardId});

  Future<void> revealReviewPrompt();

  Future<rust.ReviewSubmitDto> submitReviewRating({required String rating});

  Future<rust.ReviewLimitsDto> getReviewLimits();

  Future<rust.ReviewLimitsDto> updateReviewLimits({
    required int newLimit,
    required int reviewLimit,
  });
}

class RustReviewApi implements ReviewApi {
  const RustReviewApi();

  int get _utcOffsetMinutes => DateTime.now().timeZoneOffset.inMinutes;

  @override
  Future<rust.ReviewSessionDto> startReviewSession() =>
      rust.startReviewSession(utcOffsetMinutes: _utcOffsetMinutes);

  @override
  Future<rust.ReviewPromptDto> reviewPrompt({required String cardId}) =>
      rust.reviewPrompt(cardId: cardId, utcOffsetMinutes: _utcOffsetMinutes);

  @override
  Future<void> revealReviewPrompt() => rust.revealReviewPrompt();

  @override
  Future<rust.ReviewSubmitDto> submitReviewRating({required String rating}) =>
      rust.submitReviewRating(
        rating: rating,
        utcOffsetMinutes: _utcOffsetMinutes,
      );

  @override
  Future<rust.ReviewLimitsDto> getReviewLimits() => rust.getReviewLimits();

  @override
  Future<rust.ReviewLimitsDto> updateReviewLimits({
    required int newLimit,
    required int reviewLimit,
  }) => rust.updateReviewLimits(newLimit: newLimit, reviewLimit: reviewLimit);
}
