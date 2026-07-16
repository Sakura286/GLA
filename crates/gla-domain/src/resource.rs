use serde::Serialize;

use crate::{DomainError, ResourcePackageId, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Staging,
    Installed,
    Active,
    Failed,
    Removed,
}

impl ResourceState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Staging => "staging",
            Self::Installed => "installed",
            Self::Active => "active",
            Self::Failed => "failed",
            Self::Removed => "removed",
        }
    }

    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "staging" => Some(Self::Staging),
            "installed" => Some(Self::Installed),
            "active" => Some(Self::Active),
            "failed" => Some(Self::Failed),
            "removed" => Some(Self::Removed),
            _ => None,
        }
    }

    pub const fn is_queryable(self) -> bool {
        matches!(self, Self::Installed | Self::Active)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourcePackage {
    id: ResourcePackageId,
    kind: String,
    version: String,
    source_url: String,
    license_id: String,
    checksum: String,
    state: ResourceState,
    created_at: Timestamp,
}

impl ResourcePackage {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: ResourcePackageId,
        kind: String,
        version: String,
        source_url: String,
        license_id: String,
        checksum: String,
        state: ResourceState,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("kind", kind.as_str()),
            ("version", version.as_str()),
            ("source_url", source_url.as_str()),
            ("license_id", license_id.as_str()),
            ("checksum", checksum.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            id,
            kind,
            version,
            source_url,
            license_id,
            checksum,
            state,
            created_at,
        })
    }
    pub const fn id(&self) -> ResourcePackageId {
        self.id
    }
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn source_url(&self) -> &str {
        &self.source_url
    }
    pub fn license_id(&self) -> &str {
        &self.license_id
    }
    pub fn checksum(&self) -> &str {
        &self.checksum
    }
    pub const fn state(&self) -> ResourceState {
        self.state
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::{ResourcePackage, ResourceState};
    use crate::{ResourcePackageId, Timestamp};

    #[test]
    fn resource_state_distinguishes_partial_and_usable_installations() {
        let resource = ResourcePackage::new(
            ResourcePackageId::new(),
            "analyzer".into(),
            "v1".into(),
            "https://example.test".into(),
            "MIT".into(),
            "abc".into(),
            ResourceState::Staging,
            Timestamp::now(),
        )
        .unwrap();
        assert_eq!(resource.state(), ResourceState::Staging);
        assert!(!resource.state().is_queryable());
        assert!(ResourceState::Active.is_queryable());
    }
}
