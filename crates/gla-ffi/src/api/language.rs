use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use gla_application::{
    analyze_revision, build_lookup_candidates, load_phase5_analyzer, open_phase5_dictionary,
    AnalysisLimits, AppPaths,
};
use gla_dictionary::MatchKind;
use gla_domain::{Timestamp, Token, UserReadingOverride, UserReadingOverrideId, UtteranceId};
use gla_storage_sqlite::{
    begin_write_transaction, open_connection, run_migrations, SqliteCompleteAnalysisRepository,
    SqliteReadingOverrideRepository, SqliteUtteranceRepository,
};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuriganaSegmentDto {
    pub surface: String,
    pub reading: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JapaneseTokenDto {
    pub id: String,
    pub ordinal: u32,
    pub surface: String,
    pub lemma: String,
    pub reading_hiragana: Option<String>,
    pub part_of_speech: Vec<String>,
    pub conjugation: Option<String>,
    pub furigana_segments: Vec<FuriganaSegmentDto>,
    pub alignment_uncertain: bool,
    pub reading_overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JapaneseAnalysisDto {
    pub revision_id: String,
    pub revision_number: u32,
    pub tokens: Vec<JapaneseTokenDto>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictionarySenseDto {
    pub ordinal: u32,
    pub original_gloss: String,
    pub displayed_gloss: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictionaryResultDto {
    pub dictionary_id: String,
    pub dictionary_title: String,
    pub active_version: String,
    pub target_language: String,
    pub entry_key: String,
    pub term: String,
    pub reading: Option<String>,
    pub match_kind: String,
    pub senses: Vec<DictionarySenseDto>,
    pub attribution_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictionaryLookupDto {
    pub installed: bool,
    pub results: Vec<DictionaryResultDto>,
}

#[derive(Default)]
#[flutter_rust_bridge::frb(ignore)]
struct LanguageState {
    tokens: HashMap<String, CachedToken>,
}

#[flutter_rust_bridge::frb(ignore)]
struct CachedToken {
    token: Token,
    reading_overridden: bool,
}

fn language_state() -> &'static Mutex<LanguageState> {
    static STATE: OnceLock<Mutex<LanguageState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(LanguageState::default()))
}

pub fn analyze_utterance(utterance_id: String) -> Result<JapaneseAnalysisDto, String> {
    let utterance_id = parse_utterance_id(&utterance_id)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    paths.prepare_private().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let revision = SqliteUtteranceRepository::current_revision(&connection, utterance_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "找不到要分析的文本修订".to_owned())?;
    let overrides = SqliteReadingOverrideRepository::list_active(&connection)
        .map_err(|error| error.to_string())?;
    let analyzer = load_phase5_analyzer(&paths).map_err(|error| error.to_string())?;
    let analysis = analyze_revision(
        &analyzer,
        &revision,
        &overrides,
        AnalysisLimits::default(),
        Timestamp::now(),
    )
    .map_err(|error| error.to_string())?;
    SqliteCompleteAnalysisRepository::record(&mut connection, analysis.run(), analysis.tokens())
        .map_err(|error| error.to_string())?;

    let mut state = language_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.tokens.clear();
    let tokens = analysis
        .tokens()
        .iter()
        .map(|token| {
            let overridden = matching_override(token, &overrides).is_some();
            state.tokens.insert(
                token.id().to_string(),
                CachedToken {
                    token: token.clone(),
                    reading_overridden: overridden,
                },
            );
            token_dto(token, overridden)
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(JapaneseAnalysisDto {
        revision_id: revision.id().to_string(),
        revision_number: revision.revision_number(),
        tokens,
    })
}

pub fn lookup_japanese_token(
    token_id: String,
    target_language: String,
    limit: u32,
) -> Result<DictionaryLookupDto, String> {
    if target_language != "zh-CN" {
        return Ok(DictionaryLookupDto {
            installed: false,
            results: Vec::new(),
        });
    }
    let state = language_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cached = state
        .tokens
        .get(&token_id)
        .ok_or_else(|| "所选 token 已经过期，请重新分析当前文本".to_owned())?;
    let candidates = build_lookup_candidates(&cached.token, cached.reading_overridden, &[])
        .map_err(|error| error.to_string())?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let index = open_phase5_dictionary(&paths).map_err(|error| error.to_string())?;
    let results = index
        .lookup(
            &candidates,
            usize::try_from(limit).unwrap_or(usize::MAX).min(100),
        )
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|entry| DictionaryResultDto {
            dictionary_id: index.dictionary_id().to_owned(),
            dictionary_title: index.title().to_owned(),
            active_version: index.version().to_owned(),
            target_language: index.target_language().to_owned(),
            entry_key: entry.entry_key().to_owned(),
            term: entry.term().to_owned(),
            reading: entry.reading().map(str::to_owned),
            match_kind: match_kind_name(entry.match_kind()).to_owned(),
            senses: entry
                .senses()
                .iter()
                .map(|sense| DictionarySenseDto {
                    ordinal: sense.ordinal(),
                    original_gloss: sense.original_gloss().to_owned(),
                    displayed_gloss: sense.displayed_gloss().to_owned(),
                })
                .collect(),
            attribution_url: entry.attribution_url().map(str::to_owned),
        })
        .collect();
    Ok(DictionaryLookupDto {
        installed: true,
        results,
    })
}

pub fn replace_reading_override(
    surface: String,
    lemma: Option<String>,
    reading: String,
) -> Result<(), String> {
    let value = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        surface,
        lemma,
        reading,
        Timestamp::now(),
    )
    .map_err(|error| error.to_string())?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let transaction =
        begin_write_transaction(&mut connection).map_err(|error| error.to_string())?;
    SqliteReadingOverrideRepository::replace(&transaction, &value)
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

pub fn remove_reading_override(surface: String, lemma: Option<String>) -> Result<bool, String> {
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let transaction =
        begin_write_transaction(&mut connection).map_err(|error| error.to_string())?;
    let removed =
        SqliteReadingOverrideRepository::remove_active(&transaction, &surface, lemma.as_deref())
            .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(removed)
}

fn token_dto(token: &Token, reading_overridden: bool) -> Result<JapaneseTokenDto, String> {
    Ok(JapaneseTokenDto {
        id: token.id().to_string(),
        ordinal: token
            .ordinal()
            .try_into()
            .map_err(|_| "token ordinal exceeds the bridge limit".to_owned())?,
        surface: token.surface().to_owned(),
        lemma: token.lemma().to_owned(),
        reading_hiragana: token.reading_hiragana().map(str::to_owned),
        part_of_speech: token.part_of_speech().to_vec(),
        conjugation: token.conjugation().map(str::to_owned),
        furigana_segments: token
            .furigana_segments()
            .iter()
            .map(|segment| FuriganaSegmentDto {
                surface: segment.surface().to_owned(),
                reading: segment.reading().map(str::to_owned),
            })
            .collect(),
        alignment_uncertain: token.alignment_uncertain(),
        reading_overridden,
    })
}

fn matching_override<'a>(
    token: &Token,
    overrides: &'a [UserReadingOverride],
) -> Option<&'a UserReadingOverride> {
    overrides
        .iter()
        .find(|value| value.surface() == token.surface() && value.lemma() == Some(token.lemma()))
        .or_else(|| {
            overrides
                .iter()
                .find(|value| value.surface() == token.surface() && value.lemma().is_none())
        })
}

fn parse_utterance_id(value: &str) -> Result<UtteranceId, String> {
    Uuid::parse_str(value)
        .map(UtteranceId::from_uuid)
        .map_err(|_| "utterance id 无效".to_owned())
}

const fn match_kind_name(kind: MatchKind) -> &'static str {
    match kind {
        MatchKind::Surface => "surface",
        MatchKind::OverrideReading => "override_reading",
        MatchKind::Lemma => "lemma",
        MatchKind::Reading => "reading",
        MatchKind::Normalized => "normalized",
    }
}

#[cfg(test)]
mod tests {
    use gla_domain::{AnalysisRunId, FuriganaSegment, TextRange, TokenId};

    use super::*;

    #[test]
    fn token_bridge_dto_preserves_furigana_and_uncertainty() {
        let token = Token::new(
            TokenId::new(),
            AnalysisRunId::new(),
            0,
            "今日".into(),
            "今日".into(),
            Some("キョウ".into()),
            Some("きょう".into()),
            vec!["名詞".into()],
            None,
            TextRange::new(0, 6).unwrap(),
            vec![FuriganaSegment::new("今日".into(), Some("きょう".into())).unwrap()],
            true,
        )
        .unwrap();

        let dto = token_dto(&token, true).unwrap();

        assert_eq!(dto.surface, "今日");
        assert_eq!(dto.furigana_segments[0].reading.as_deref(), Some("きょう"));
        assert!(dto.alignment_uncertain);
        assert!(dto.reading_overridden);
    }
}
