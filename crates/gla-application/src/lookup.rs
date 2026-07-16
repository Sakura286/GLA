use gla_dictionary::{IndexError, LookupCandidate, MatchKind};
use gla_domain::Token;

pub fn build_lookup_candidates(
    token: &Token,
    reading_is_override: bool,
    normalized_variants: &[String],
) -> Result<Vec<LookupCandidate>, IndexError> {
    let mut candidates = Vec::new();
    push_distinct(&mut candidates, token.surface(), MatchKind::Surface)?;
    if reading_is_override && let Some(reading) = token.reading_hiragana() {
        push_distinct(&mut candidates, reading, MatchKind::OverrideReading)?;
    }
    if token.lemma() != token.surface() {
        push_distinct(&mut candidates, token.lemma(), MatchKind::Lemma)?;
    }
    if !reading_is_override && let Some(reading) = token.reading_hiragana() {
        push_distinct(&mut candidates, reading, MatchKind::Reading)?;
    }
    for variant in normalized_variants {
        if !variant.is_empty() {
            push_distinct(&mut candidates, variant, MatchKind::Normalized)?;
        }
    }
    let preferred_reading = token.reading_hiragana();
    candidates
        .into_iter()
        .map(|candidate| {
            LookupCandidate::with_preferred_reading(
                candidate.key().to_owned(),
                candidate.kind(),
                preferred_reading.map(str::to_owned),
            )
        })
        .collect()
}

fn push_distinct(
    candidates: &mut Vec<LookupCandidate>,
    key: &str,
    kind: MatchKind,
) -> Result<(), IndexError> {
    if candidates.iter().any(|candidate| candidate.key() == key) {
        return Ok(());
    }
    candidates.push(LookupCandidate::with_preferred_reading(
        key.to_owned(),
        kind,
        None,
    )?);
    Ok(())
}
