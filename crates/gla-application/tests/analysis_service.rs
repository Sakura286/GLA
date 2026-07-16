use gla_application::{AnalysisLimits, analyze_revision};
use gla_domain::{
    AnalysisRunId, TextRange, Timestamp, Token, TokenId, UserReadingOverride,
    UserReadingOverrideId, UtteranceId, UtteranceRevision, UtteranceRevisionId,
};
use gla_japanese::{AnalyzerDescriptor, AnalyzerError, JapaneseAnalyzer};

struct FakeAnalyzer {
    descriptor: AnalyzerDescriptor,
}

impl JapaneseAnalyzer for FakeAnalyzer {
    fn descriptor(&self) -> &AnalyzerDescriptor {
        &self.descriptor
    }

    fn analyze(
        &self,
        analysis_run_id: AnalysisRunId,
        text: &str,
    ) -> Result<Vec<Token>, AnalyzerError> {
        Ok(vec![Token::new(
            TokenId::new(),
            analysis_run_id,
            0,
            text.to_owned(),
            text.to_owned(),
            Some("キョウ".to_owned()),
            Some("きょう".to_owned()),
            vec!["名詞".to_owned()],
            None,
            TextRange::new(0, text.len()).unwrap(),
            Vec::new(),
            false,
        )?])
    }
}

fn analyzer() -> FakeAnalyzer {
    FakeAnalyzer {
        descriptor: AnalyzerDescriptor::new(
            "fake-vibrato".to_owned(),
            "a".repeat(64),
            "config-v1".to_owned(),
        )
        .unwrap(),
    }
}

#[test]
fn analysis_is_bounded_versioned_and_applies_reading_overrides() {
    let revision = UtteranceRevision::new(
        UtteranceRevisionId::new(),
        UtteranceId::new(),
        1,
        "今日".to_owned(),
        "user_correction".to_owned(),
        Timestamp::now(),
    )
    .unwrap();
    let override_value = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".to_owned(),
        Some("今日".to_owned()),
        "こんにち".to_owned(),
        Timestamp::now(),
    )
    .unwrap();

    let completed = analyze_revision(
        &analyzer(),
        &revision,
        &[override_value],
        AnalysisLimits::default(),
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(completed.run().revision_id(), revision.id());
    assert_eq!(completed.run().engine_name(), "fake-vibrato");
    assert_eq!(completed.run().resource_revision(), "a".repeat(64));
    assert_eq!(completed.tokens().len(), 1);
    assert_eq!(completed.tokens()[0].reading_hiragana(), Some("こんにち"));
    assert_eq!(
        completed.tokens()[0].analysis_run_id(),
        completed.run().id()
    );
}

#[test]
fn input_limit_is_checked_before_analyzer_work() {
    let revision = UtteranceRevision::new(
        UtteranceRevisionId::new(),
        UtteranceId::new(),
        1,
        "long".repeat(20),
        "user_correction".to_owned(),
        Timestamp::now(),
    )
    .unwrap();
    let limits = AnalysisLimits {
        max_input_bytes: 8,
        max_tokens: 10,
    };
    assert!(analyze_revision(&analyzer(), &revision, &[], limits, Timestamp::now()).is_err());
}
