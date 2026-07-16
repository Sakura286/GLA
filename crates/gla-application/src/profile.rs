use gla_domain::{DomainError, NormalizedRegion};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const PROFILE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct GameProfileConfig {
    pub game_title: String,
    pub platform_identifier: Option<String>,
    pub profile_name: String,
    pub region: NormalizedRegion,
    pub sample_step: u32,
    pub mean_delta_threshold: u8,
    pub stable_for_ms: u64,
    pub restore_token: Option<String>,
}

#[derive(Debug, Error)]
pub enum ProfileDocumentError {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid profile: {0}")]
    Domain(#[from] DomainError),
    #[error("unsupported game-profile schema version {found}; expected {supported}")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("invalid game-profile field: {0}")]
    InvalidField(&'static str),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileDocument {
    schema_version: u32,
    game: GameDocument,
    profile: ReaderProfileDocument,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GameDocument {
    title: String,
    platform_identifier: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReaderProfileDocument {
    name: String,
    region: RegionDocument,
    monitoring: MonitoringDocument,
    restore_token: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionDocument {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MonitoringDocument {
    sample_step: u32,
    mean_delta_threshold: u8,
    stable_for_ms: u64,
}

impl GameProfileConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game_title: String,
        platform_identifier: Option<String>,
        profile_name: String,
        region: NormalizedRegion,
        sample_step: u32,
        mean_delta_threshold: u8,
        stable_for_ms: u64,
        restore_token: Option<String>,
    ) -> Result<Self, ProfileDocumentError> {
        if game_title.is_empty() {
            return Err(ProfileDocumentError::InvalidField("game.title"));
        }
        if profile_name.is_empty() {
            return Err(ProfileDocumentError::InvalidField("profile.name"));
        }
        if sample_step == 0 {
            return Err(ProfileDocumentError::InvalidField(
                "profile.monitoring.sample_step",
            ));
        }
        if stable_for_ms == 0 {
            return Err(ProfileDocumentError::InvalidField(
                "profile.monitoring.stable_for_ms",
            ));
        }
        Ok(Self {
            game_title,
            platform_identifier,
            profile_name,
            region,
            sample_step,
            mean_delta_threshold,
            stable_for_ms,
            restore_token,
        })
    }

    pub fn export_json(&self) -> Result<String, ProfileDocumentError> {
        let document = ProfileDocument {
            schema_version: PROFILE_SCHEMA_VERSION,
            game: GameDocument {
                title: self.game_title.clone(),
                platform_identifier: self.platform_identifier.clone(),
            },
            profile: ReaderProfileDocument {
                name: self.profile_name.clone(),
                region: RegionDocument {
                    x: self.region.x(),
                    y: self.region.y(),
                    width: self.region.width(),
                    height: self.region.height(),
                },
                monitoring: MonitoringDocument {
                    sample_step: self.sample_step,
                    mean_delta_threshold: self.mean_delta_threshold,
                    stable_for_ms: self.stable_for_ms,
                },
                restore_token: self.restore_token.clone(),
            },
        };
        serde_json::to_string_pretty(&document).map_err(Into::into)
    }

    pub fn import_json(json: &str) -> Result<Self, ProfileDocumentError> {
        let document: ProfileDocument = serde_json::from_str(json)?;
        if document.schema_version != PROFILE_SCHEMA_VERSION {
            return Err(ProfileDocumentError::UnsupportedVersion {
                found: document.schema_version,
                supported: PROFILE_SCHEMA_VERSION,
            });
        }
        let region = document.profile.region;
        Self::new(
            document.game.title,
            document.game.platform_identifier,
            document.profile.name,
            NormalizedRegion::new(region.x, region.y, region.width, region.height)?,
            document.profile.monitoring.sample_step,
            document.profile.monitoring.mean_delta_threshold,
            document.profile.monitoring.stable_for_ms,
            document.profile.restore_token,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::GameProfileConfig;
    use gla_domain::NormalizedRegion;

    fn fate_profile() -> GameProfileConfig {
        GameProfileConfig {
            game_title: "Fate/stay night REMASTERED".into(),
            platform_identifier: Some("steam:2396980".into()),
            profile_name: "Fate dialogue".into(),
            region: NormalizedRegion::new(0.08, 0.62, 0.84, 0.30).unwrap(),
            sample_step: 8,
            mean_delta_threshold: 5,
            stable_for_ms: 350,
            restore_token: Some("portal-token".into()),
        }
    }

    #[test]
    fn profile_json_round_trip_preserves_reader_configuration() {
        let profile = fate_profile();

        let json = profile.export_json().unwrap();
        let imported = GameProfileConfig::import_json(&json).unwrap();

        assert_eq!(imported, profile);
        assert!(json.contains("\"schema_version\": 1"));
    }

    #[test]
    fn profile_configuration_rejects_zero_monitoring_values() {
        let result = GameProfileConfig::new(
            "Fate/stay night REMASTERED".into(),
            None,
            "Fate dialogue".into(),
            NormalizedRegion::new(0.08, 0.62, 0.84, 0.30).unwrap(),
            0,
            5,
            0,
            None,
        );

        assert!(result.is_err());
    }

    #[test]
    fn profile_import_rejects_unknown_versions_and_fields() {
        let json = fate_profile().export_json().unwrap();
        let unknown_version = json.replace("\"schema_version\": 1", "\"schema_version\": 2");
        let unknown_field = json.replace(
            "\"schema_version\": 1",
            "\"schema_version\": 1,\n  \"unexpected\": true",
        );

        assert!(GameProfileConfig::import_json(&unknown_version).is_err());
        assert!(GameProfileConfig::import_json(&unknown_field).is_err());
    }
}
