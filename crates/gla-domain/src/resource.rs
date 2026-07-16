use serde::Serialize;

use crate::{DomainError, ResourcePackageId, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourcePackage {
    id: ResourcePackageId,
    kind: String,
    version: String,
    source_url: String,
    license_id: String,
    checksum: String,
    installed: bool,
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
        installed: bool,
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
            installed,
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
    pub const fn installed(&self) -> bool {
        self.installed
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
