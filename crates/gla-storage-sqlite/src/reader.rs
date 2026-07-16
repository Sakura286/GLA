use gla_domain::{CaptureSessionId, OcrRun, Timestamp, Utterance, UtteranceId};
use rusqlite::{Connection, params};

use crate::{
    SqliteUtteranceRepository, StorageError, begin_write_transaction,
    codec::{parse_timestamp, parse_uuid},
};

pub struct SqliteReaderRepository;

#[derive(Debug, Clone, PartialEq)]
pub struct ReaderHistoryItem {
    pub utterance_id: UtteranceId,
    pub original_text: String,
    pub current_text: String,
    pub revision_number: u32,
    pub captured_at: Timestamp,
    pub generation_id: u64,
    pub engine_name: String,
    pub model_version: String,
    pub confidence: Option<f64>,
    pub elapsed_ms: u64,
}

impl SqliteReaderRepository {
    pub fn record_recognition(
        connection: &mut Connection,
        utterance: &Utterance,
        ocr_run: &OcrRun,
    ) -> Result<(), StorageError> {
        if ocr_run.utterance_id() != utterance.id() {
            return Err(StorageError::Conflict);
        }
        let generation_id =
            i64::try_from(ocr_run.generation_id()).map_err(|_| StorageError::NumericOutOfRange)?;
        let elapsed_ms =
            i64::try_from(ocr_run.elapsed_ms()).map_err(|_| StorageError::NumericOutOfRange)?;
        let transaction = begin_write_transaction(connection)?;
        SqliteUtteranceRepository::create(&transaction, utterance)?;
        transaction.execute(
            "INSERT INTO ocr_runs(id,utterance_id,generation_id,engine_name,model_version,confidence,elapsed_ms,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                ocr_run.id().to_string(),
                ocr_run.utterance_id().to_string(),
                generation_id,
                ocr_run.engine_name(),
                ocr_run.model_version(),
                ocr_run.confidence(),
                elapsed_ms,
                ocr_run.created_at().to_storage_string(),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn list_session(
        connection: &Connection,
        capture_session_id: CaptureSessionId,
    ) -> Result<Vec<ReaderHistoryItem>, StorageError> {
        let mut statement = connection.prepare(
            "SELECT u.id,u.original_text,r.corrected_text,r.revision_number,u.captured_at,
                    o.generation_id,o.engine_name,o.model_version,o.confidence,o.elapsed_ms
             FROM utterances u
             JOIN utterance_revisions r ON r.utterance_id=u.id
             JOIN ocr_runs o ON o.utterance_id=u.id
             WHERE u.capture_session_id=?1
               AND r.revision_number=(
                   SELECT MAX(latest.revision_number)
                   FROM utterance_revisions latest
                   WHERE latest.utterance_id=u.id
               )
             ORDER BY u.captured_at,u.id",
        )?;
        let rows = statement
            .query_map([capture_session_id.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<f64>>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|row| {
                Ok(ReaderHistoryItem {
                    utterance_id: UtteranceId::from_uuid(parse_uuid(&row.0, "utterances.id")?),
                    original_text: row.1,
                    current_text: row.2,
                    revision_number: row
                        .3
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    captured_at: parse_timestamp(&row.4, "utterances.captured_at")?,
                    generation_id: row
                        .5
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    engine_name: row.6,
                    model_version: row.7,
                    confidence: row.8,
                    elapsed_ms: row
                        .9
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                })
            })
            .collect()
    }
}
