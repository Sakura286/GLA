use std::sync::{Mutex, OnceLock, PoisonError};

use gla_application::{AppPaths, ReviewError, ReviewPrompt, ReviewSession, StudyClock};
use gla_domain::{CardId, ReviewQuotaClass, ReviewRating, Timestamp};
use gla_storage_sqlite::{
    open_connection, run_migrations, SqliteCardRepository, SqliteReviewRepository,
    SqliteReviewSettingsRepository,
};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewProgressDto {
    pub study_day: String,
    pub new_used: u32,
    pub new_limit: u32,
    pub review_used: u32,
    pub review_limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewQueueEntryDto {
    pub card_id: String,
    pub queue_class: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSessionDto {
    pub progress: ReviewProgressDto,
    pub entries: Vec<ReviewQueueEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewCardDto {
    pub card_id: String,
    pub queue_class: String,
    pub lemma: String,
    pub reading: String,
    pub definition: String,
    pub user_modified: bool,
    pub sentence: Option<String>,
    pub game_title: Option<String>,
    pub speaker: Option<String>,
    pub source_title: Option<String>,
    pub source_license: Option<String>,
    pub attribution_url: Option<String>,
    pub media_path: Option<String>,
    pub again_days: u32,
    pub hard_days: u32,
    pub good_days: u32,
    pub easy_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewPromptDto {
    pub session_expired: bool,
    pub card: Option<ReviewCardDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedReviewDto {
    pub next_due_at: String,
    pub idempotent_replay: bool,
    pub progress: ReviewProgressDto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSubmitDto {
    pub session_expired: bool,
    pub applied: Option<AppliedReviewDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewLimitsDto {
    pub new_limit: u32,
    pub review_limit: u32,
}

#[derive(Default)]
#[flutter_rust_bridge::frb(ignore)]
struct ReviewUiState {
    session: Option<ReviewSession>,
    prompt: Option<ReviewPrompt>,
}

fn review_ui_state() -> &'static Mutex<ReviewUiState> {
    static STATE: OnceLock<Mutex<ReviewUiState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(ReviewUiState::default()))
}

pub fn start_review_session(utc_offset_minutes: i32) -> Result<ReviewSessionDto, String> {
    let clock = study_clock(utc_offset_minutes)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    paths.prepare_private().map_err(|error| error.to_string())?;
    let database_path = paths.data.join("gla.sqlite3");
    let mut connection = open_connection(&database_path).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let session = ReviewSession::build(&database_path, &clock).map_err(review_error_message)?;
    let progress = progress_dto(&connection, session.study_day())?;
    let entries = session
        .entries()
        .iter()
        .map(|entry| ReviewQueueEntryDto {
            card_id: entry.card_id.to_string(),
            queue_class: quota_class_name(entry.queue_class).to_owned(),
        })
        .collect();
    let mut state = review_ui_state()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    state.session = Some(session);
    state.prompt = None;
    Ok(ReviewSessionDto { progress, entries })
}

pub fn review_prompt(card_id: String, utc_offset_minutes: i32) -> Result<ReviewPromptDto, String> {
    let card_id = Uuid::parse_str(&card_id)
        .map(CardId::from_uuid)
        .map_err(|_| "card id 无效".to_owned())?;
    let clock = study_clock(utc_offset_minutes)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut state = review_ui_state()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let session = match state.session.as_ref() {
        Some(session) => session,
        // A cleared session (for example right after a restore) reads as
        // expired so the UI rebuilds instead of surfacing an error.
        None => {
            return Ok(ReviewPromptDto {
                session_expired: true,
                card: None,
            });
        }
    };
    let prompt = match session.prompt(card_id, &clock) {
        Ok(prompt) => prompt,
        Err(ReviewError::SessionExpired) => {
            return Ok(ReviewPromptDto {
                session_expired: true,
                card: None,
            });
        }
        Err(error) => return Err(review_error_message(error)),
    };
    let queue_class = quota_class_of(session, card_id)?;
    let again_days = prompt.interval_days(ReviewRating::Again);
    let hard_days = prompt.interval_days(ReviewRating::Hard);
    let good_days = prompt.interval_days(ReviewRating::Good);
    let easy_days = prompt.interval_days(ReviewRating::Easy);
    let connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    let presentation = SqliteCardRepository::presentation(&connection, card_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "卡片不存在或已被移除".to_owned())?;
    let card = ReviewCardDto {
        card_id: card_id.to_string(),
        queue_class: quota_class_name(queue_class).to_owned(),
        lemma: presentation.lemma,
        reading: presentation.reading,
        definition: presentation.definition,
        user_modified: presentation.user_modified,
        sentence: presentation.sentence,
        game_title: presentation.game_title,
        speaker: presentation.speaker,
        source_title: presentation.source_title,
        source_license: presentation.source_license,
        attribution_url: presentation.attribution_url,
        media_path: presentation
            .media_relative_path
            .map(|relative| paths.data.join(relative).to_string_lossy().into_owned()),
        again_days,
        hard_days,
        good_days,
        easy_days,
    };
    state.prompt = Some(prompt);
    Ok(ReviewPromptDto {
        session_expired: false,
        card: Some(card),
    })
}

pub fn reveal_review_prompt() -> Result<(), String> {
    let mut state = review_ui_state()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let prompt = state
        .prompt
        .as_mut()
        .ok_or_else(|| "没有进行中的复习卡片".to_owned())?;
    prompt.reveal();
    Ok(())
}

pub fn submit_review_rating(
    rating: String,
    utc_offset_minutes: i32,
) -> Result<ReviewSubmitDto, String> {
    let rating = parse_rating(&rating)?;
    let clock = study_clock(utc_offset_minutes)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut state = review_ui_state()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let ReviewUiState {
        session,
        prompt: prompt_slot,
    } = &mut *state;
    let Some(session) = session.as_mut() else {
        // See review_prompt: a cleared session reads as expired.
        return Ok(ReviewSubmitDto {
            session_expired: true,
            applied: None,
        });
    };
    if prompt_slot
        .as_ref()
        .is_some_and(|prompt| !prompt.revealed())
    {
        return Err("请先显示答案再评分".to_owned());
    }
    let prompt = prompt_slot
        .take()
        .ok_or_else(|| "没有可提交的评分，请先显示答案".to_owned())?;
    match session.submit(&prompt, rating, &clock) {
        Ok(applied) => {
            let connection = open_connection(&paths.data.join("gla.sqlite3"))
                .map_err(|error| error.to_string())?;
            let progress = progress_dto(&connection, session.study_day())?;
            crate::api::backup::spawn_daily_backup(&paths);
            Ok(ReviewSubmitDto {
                session_expired: false,
                applied: Some(AppliedReviewDto {
                    next_due_at: applied.next_due_at.to_storage_string(),
                    idempotent_replay: applied.idempotent_replay,
                    progress,
                }),
            })
        }
        Err(ReviewError::SessionExpired) => Ok(ReviewSubmitDto {
            session_expired: true,
            applied: None,
        }),
        Err(error @ ReviewError::Storage(_)) => {
            *prompt_slot = Some(prompt);
            Err(review_error_message(error))
        }
        Err(error) => Err(review_error_message(error)),
    }
}

pub fn get_review_limits() -> Result<ReviewLimitsDto, String> {
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let settings =
        SqliteReviewSettingsRepository::get(&connection).map_err(|error| error.to_string())?;
    Ok(ReviewLimitsDto {
        new_limit: settings.new_limit(),
        review_limit: settings.review_limit(),
    })
}

/// Restore invalidates every in-memory review artifact: the restored
/// database is a different file, so the queued session and prompt must not
/// survive it. The UI rebuilds a session afterwards.
pub(crate) fn clear_session_for_restore() {
    let mut state = review_ui_state()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    state.session = None;
    state.prompt = None;
}

pub fn update_review_limits(new_limit: u32, review_limit: u32) -> Result<ReviewLimitsDto, String> {
    if new_limit > 9999 || review_limit > 9999 {
        return Err("每日上限需在 0 到 9999 之间".to_owned());
    }
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let settings = SqliteReviewSettingsRepository::update_limits(
        &connection,
        new_limit,
        review_limit,
        Timestamp::now(),
    )
    .map_err(|error| error.to_string())?;
    Ok(ReviewLimitsDto {
        new_limit: settings.new_limit(),
        review_limit: settings.review_limit(),
    })
}

fn study_clock(utc_offset_minutes: i32) -> Result<StudyClock, String> {
    StudyClock::new(Timestamp::now(), utc_offset_minutes).map_err(|_| "设备时区偏移无效".to_owned())
}

fn progress_dto(
    connection: &rusqlite::Connection,
    study_day: &str,
) -> Result<ReviewProgressDto, String> {
    let usage = SqliteReviewRepository::quota_usage(connection, study_day)
        .map_err(|error| error.to_string())?;
    let settings =
        SqliteReviewSettingsRepository::get(connection).map_err(|error| error.to_string())?;
    Ok(ReviewProgressDto {
        study_day: study_day.to_owned(),
        new_used: usage.new,
        new_limit: settings.new_limit(),
        review_used: usage.due_review,
        review_limit: settings.review_limit(),
    })
}

fn quota_class_of(session: &ReviewSession, card_id: CardId) -> Result<ReviewQuotaClass, String> {
    session
        .entries()
        .iter()
        .find(|entry| entry.card_id == card_id)
        .map(|entry| entry.queue_class)
        .ok_or_else(|| "该卡片不在当前复习队列中".to_owned())
}

const fn quota_class_name(queue_class: ReviewQuotaClass) -> &'static str {
    match queue_class {
        ReviewQuotaClass::New => "new",
        ReviewQuotaClass::DueReview => "due_review",
    }
}

fn parse_rating(value: &str) -> Result<ReviewRating, String> {
    match value {
        "again" => Ok(ReviewRating::Again),
        "hard" => Ok(ReviewRating::Hard),
        "good" => Ok(ReviewRating::Good),
        "easy" => Ok(ReviewRating::Easy),
        _ => Err("无效的评分".to_owned()),
    }
}

fn review_error_message(error: ReviewError) -> String {
    match error {
        ReviewError::UnsupportedSchedulerConfig => "当前复习调度配置不受支持".to_owned(),
        ReviewError::CardNotInSession => "该卡片不在当前复习队列中".to_owned(),
        ReviewError::PromptNotRevealed => "请先显示答案再评分".to_owned(),
        ReviewError::StateConflict => "卡片状态已变化，请重新开始复习会话".to_owned(),
        technical => technical.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_names_round_trip_for_the_dart_buttons() {
        for (name, rating) in [
            ("again", ReviewRating::Again),
            ("hard", ReviewRating::Hard),
            ("good", ReviewRating::Good),
            ("easy", ReviewRating::Easy),
        ] {
            assert_eq!(parse_rating(name), Ok(rating));
        }
        assert!(parse_rating("skip").is_err());
    }

    #[test]
    fn user_actionable_review_errors_are_localized() {
        assert_eq!(
            review_error_message(ReviewError::CardNotInSession),
            "该卡片不在当前复习队列中"
        );
        assert_eq!(
            review_error_message(ReviewError::StateConflict),
            "卡片状态已变化，请重新开始复习会话"
        );
    }

    #[test]
    fn a_cleared_session_reads_as_expired_so_the_ui_rebuilds() {
        clear_session_for_restore();

        let prompt = review_prompt("123e4567-e89b-42d3-a456-426614174000".to_owned(), 480).unwrap();
        assert!(prompt.session_expired);
        assert!(prompt.card.is_none());

        let submit = submit_review_rating("good".to_owned(), 480).unwrap();
        assert!(submit.session_expired);
        assert!(submit.applied.is_none());
    }
}
