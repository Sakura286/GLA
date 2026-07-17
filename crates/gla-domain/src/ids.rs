use std::fmt;

use serde::Serialize;
use uuid::Uuid;

macro_rules! entity_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            pub const fn from_uuid(value: Uuid) -> Self {
                Self(value)
            }

            pub const fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0.hyphenated(), formatter)
            }
        }
    };
}

entity_id!(GameId);
entity_id!(GameProfileId);
entity_id!(CaptureSessionId);
entity_id!(UtteranceId);
entity_id!(UtteranceRevisionId);
entity_id!(OcrRunId);
entity_id!(AnalysisRunId);
entity_id!(TokenId);
entity_id!(DictionaryId);
entity_id!(DictionaryEntryId);
entity_id!(LexemeNoteId);
entity_id!(LexemeSenseId);
entity_id!(ExampleId);
entity_id!(MediaAssetId);
entity_id!(CardId);
entity_id!(ReviewStateId);
entity_id!(ReviewLogId);
entity_id!(SchedulerConfigId);
entity_id!(ReviewPromptId);
entity_id!(AiProviderId);
entity_id!(AiRequestId);
entity_id!(AiUsageId);
entity_id!(AiCacheId);
entity_id!(ResourcePackageId);
entity_id!(UserReadingOverrideId);
entity_id!(BackupRunId);

#[cfg(test)]
mod tests {
    use super::GameId;
    use uuid::Uuid;

    #[test]
    fn entity_id_displays_canonical_hyphenated_lowercase_uuid() {
        let uuid = Uuid::parse_str("A0B1C2D3-E4F5-4678-9ABC-DEF012345678").unwrap();
        let id = GameId::from_uuid(uuid);

        assert_eq!(id.to_string(), "a0b1c2d3-e4f5-4678-9abc-def012345678");
    }
}
