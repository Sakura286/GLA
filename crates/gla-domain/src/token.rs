use serde::Serialize;

use crate::{AnalysisRunId, DomainError, TokenId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TextRange {
    start: usize,
    end: usize,
}

impl TextRange {
    pub fn new(start: usize, end: usize) -> Result<Self, DomainError> {
        if end < start {
            return Err(DomainError::InvalidTextRange);
        }
        Ok(Self { start, end })
    }

    pub const fn start(self) -> usize {
        self.start
    }

    pub const fn end(self) -> usize {
        self.end
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FuriganaSegment {
    surface: String,
    reading: Option<String>,
}

impl FuriganaSegment {
    pub fn new(surface: String, reading: Option<String>) -> Result<Self, DomainError> {
        if surface.is_empty() {
            return Err(DomainError::EmptyField { field: "surface" });
        }
        Ok(Self { surface, reading })
    }

    pub fn surface(&self) -> &str {
        &self.surface
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Token {
    id: TokenId,
    analysis_run_id: AnalysisRunId,
    ordinal: usize,
    surface: String,
    lemma: String,
    reading_katakana: Option<String>,
    reading_hiragana: Option<String>,
    part_of_speech: Vec<String>,
    conjugation: Option<String>,
    source_range: TextRange,
    furigana_segments: Vec<FuriganaSegment>,
    alignment_uncertain: bool,
}

impl Token {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: TokenId,
        analysis_run_id: AnalysisRunId,
        ordinal: usize,
        surface: String,
        lemma: String,
        reading_katakana: Option<String>,
        reading_hiragana: Option<String>,
        part_of_speech: Vec<String>,
        conjugation: Option<String>,
        source_range: TextRange,
        furigana_segments: Vec<FuriganaSegment>,
        alignment_uncertain: bool,
    ) -> Result<Self, DomainError> {
        if surface.is_empty() {
            return Err(DomainError::EmptyField { field: "surface" });
        }
        if lemma.is_empty() {
            return Err(DomainError::EmptyField { field: "lemma" });
        }
        Ok(Self {
            id,
            analysis_run_id,
            ordinal,
            surface,
            lemma,
            reading_katakana,
            reading_hiragana,
            part_of_speech,
            conjugation,
            source_range,
            furigana_segments,
            alignment_uncertain,
        })
    }

    pub fn validate_against(&self, text: &str) -> Result<(), DomainError> {
        if self.source_range.end > text.len() {
            return Err(DomainError::TextRangeOutOfBounds);
        }
        if !text.is_char_boundary(self.source_range.start)
            || !text.is_char_boundary(self.source_range.end)
        {
            return Err(DomainError::InvalidUtf8Boundary);
        }
        if text.get(self.source_range.start..self.source_range.end) != Some(self.surface.as_str()) {
            return Err(DomainError::TextRangeSurfaceMismatch);
        }
        Ok(())
    }

    pub const fn id(&self) -> TokenId {
        self.id
    }

    pub const fn analysis_run_id(&self) -> AnalysisRunId {
        self.analysis_run_id
    }

    pub const fn ordinal(&self) -> usize {
        self.ordinal
    }

    pub fn surface(&self) -> &str {
        &self.surface
    }

    pub fn lemma(&self) -> &str {
        &self.lemma
    }

    pub const fn source_range(&self) -> TextRange {
        self.source_range
    }

    pub fn part_of_speech(&self) -> &[String] {
        &self.part_of_speech
    }

    pub fn furigana_segments(&self) -> &[FuriganaSegment] {
        &self.furigana_segments
    }

    pub fn reading_katakana(&self) -> Option<&str> {
        self.reading_katakana.as_deref()
    }

    pub fn reading_hiragana(&self) -> Option<&str> {
        self.reading_hiragana.as_deref()
    }

    pub fn conjugation(&self) -> Option<&str> {
        self.conjugation.as_deref()
    }

    pub const fn alignment_uncertain(&self) -> bool {
        self.alignment_uncertain
    }
}

pub fn validate_token_sequence(text: &str, tokens: &[Token]) -> Result<(), DomainError> {
    let Some(first) = tokens.first() else {
        return Ok(());
    };
    let analysis_run_id = first.analysis_run_id;
    let mut previous_end = 0;
    for (expected_ordinal, token) in tokens.iter().enumerate() {
        if token.analysis_run_id != analysis_run_id {
            return Err(DomainError::MixedAnalysisRuns);
        }
        if token.ordinal != expected_ordinal {
            return Err(DomainError::InvalidTokenOrdinal);
        }
        if token.source_range.start < previous_end {
            return Err(DomainError::OverlappingTokenRanges);
        }
        token.validate_against(text)?;
        previous_end = token.source_range.end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{TextRange, Token, validate_token_sequence};
    use crate::{AnalysisRunId, DomainError, TokenId};

    fn token(range: TextRange) -> Token {
        Token::new(
            TokenId::new(),
            AnalysisRunId::new(),
            0,
            "日".into(),
            "日".into(),
            None,
            None,
            vec![],
            None,
            range,
            vec![],
            false,
        )
        .unwrap()
    }

    #[test]
    fn token_range_must_be_in_bounds_and_on_utf8_boundaries() {
        assert_eq!(
            token(TextRange::new(1, 3).unwrap()).validate_against("日本"),
            Err(DomainError::InvalidUtf8Boundary)
        );
        assert_eq!(
            token(TextRange::new(0, 7).unwrap()).validate_against("日本"),
            Err(DomainError::TextRangeOutOfBounds)
        );
        assert_eq!(
            token(TextRange::new(0, 3).unwrap()).validate_against("日本"),
            Ok(())
        );
    }

    #[test]
    fn token_surface_must_equal_its_utf8_byte_slice() {
        assert_eq!(
            token(TextRange::new(3, 6).unwrap()).validate_against("日本"),
            Err(DomainError::TextRangeSurfaceMismatch)
        );
    }

    #[test]
    fn token_sequence_requires_ordinals_and_non_overlapping_ranges() {
        let run = AnalysisRunId::new();
        let make = |ordinal, surface: &str, start, end| {
            Token::new(
                TokenId::new(),
                run,
                ordinal,
                surface.into(),
                surface.into(),
                None,
                None,
                vec![],
                None,
                TextRange::new(start, end).unwrap(),
                vec![],
                false,
            )
            .unwrap()
        };
        let ordered = vec![make(0, "日", 0, 3), make(1, "本", 3, 6)];
        assert_eq!(validate_token_sequence("日本", &ordered), Ok(()));

        let wrong_ordinal = vec![make(0, "日", 0, 3), make(2, "本", 3, 6)];
        assert_eq!(
            validate_token_sequence("日本", &wrong_ordinal),
            Err(DomainError::InvalidTokenOrdinal)
        );

        let overlap = vec![make(0, "日本", 0, 6), make(1, "本", 3, 6)];
        assert_eq!(
            validate_token_sequence("日本", &overlap),
            Err(DomainError::OverlappingTokenRanges)
        );
    }
}
