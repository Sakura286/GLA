use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use thiserror::Error;

use crate::{DictionaryIndex, DictionaryIndexBuilder, DictionaryIndexSpec, NormalizedDictionary};

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryLegalMaterial {
    license_id: String,
    license_text: Vec<u8>,
    attribution: String,
}

impl DictionaryLegalMaterial {
    pub fn new(
        license_id: String,
        license_text: Vec<u8>,
        attribution: String,
    ) -> Result<Self, InstallError> {
        if license_id.is_empty()
            || license_text.is_empty()
            || attribution.is_empty()
            || license_text.contains(&0)
            || attribution.contains('\0')
        {
            return Err(InstallError::MissingLegalMaterial);
        }
        Ok(Self {
            license_id,
            license_text,
            attribution,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    Installed,
    AlreadyInstalled,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InstallError {
    #[error("resource root is unavailable")]
    RootUnavailable,
    #[error("dictionary license or attribution material is missing")]
    MissingLegalMaterial,
    #[error("dictionary installation was cancelled")]
    Cancelled,
    #[error("dictionary installation failed; the previous active version is unchanged")]
    InstallFailed,
    #[error("dictionary version is not installed")]
    NotInstalled,
    #[error("active dictionary version cannot be removed")]
    ActiveVersion,
    #[error("dictionary installation is corrupt; reinstall this version")]
    ReinstallRequired,
}

pub struct DictionaryInstallManager {
    root: PathBuf,
}

impl DictionaryInstallManager {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, InstallError> {
        let root = root.as_ref().to_owned();
        create_private_directory(&root)?;
        create_private_directory(&root.join("dictionaries"))?;
        Ok(Self { root })
    }

    pub fn install(
        &self,
        spec: &DictionaryIndexSpec,
        dictionary: &NormalizedDictionary,
        legal: &DictionaryLegalMaterial,
        cancellation: &CancellationToken,
    ) -> Result<InstallOutcome, InstallError> {
        if cancellation.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        let dictionary_root = self.dictionary_root(spec.dictionary_id());
        create_private_directory(&dictionary_root)?;
        let versions_root = dictionary_root.join("versions");
        create_private_directory(&versions_root)?;
        let final_path = versions_root.join(spec.version());
        if final_path.exists() {
            return self
                .validate_installed(&final_path, spec)
                .map(|()| InstallOutcome::AlreadyInstalled);
        }

        let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let staging = dictionary_root.join(format!(".staging-{}-{sequence}", std::process::id()));
        fs::create_dir(&staging).map_err(|_| InstallError::InstallFailed)?;
        set_mode(&staging, 0o700)?;
        let result = (|| {
            DictionaryIndexBuilder::build_normalized_cancellable(
                staging.join("dictionary.sqlite3"),
                spec,
                dictionary,
                || cancellation.is_cancelled(),
            )
            .map_err(|error| match error {
                crate::IndexError::Cancelled => InstallError::Cancelled,
                _ => InstallError::InstallFailed,
            })?;
            if cancellation.is_cancelled() {
                return Err(InstallError::Cancelled);
            }
            write_private_file(&staging.join("LICENSE.txt"), &legal.license_text)?;
            write_private_file(&staging.join("license-id"), legal.license_id.as_bytes())?;
            write_private_file(
                &staging.join("ATTRIBUTION.txt"),
                legal.attribution.as_bytes(),
            )?;
            self.validate_installed(&staging, spec)?;
            fs::rename(&staging, &final_path).map_err(|_| InstallError::InstallFailed)?;
            sync_directory(&versions_root)?;
            Ok(InstallOutcome::Installed)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result
    }

    pub fn activate(&self, spec: &DictionaryIndexSpec) -> Result<(), InstallError> {
        let dictionary_root = self.dictionary_root(spec.dictionary_id());
        let installed = dictionary_root.join("versions").join(spec.version());
        if !installed.exists() {
            return Err(InstallError::NotInstalled);
        }
        self.validate_installed(&installed, spec)?;
        create_private_directory(&dictionary_root)?;
        let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = dictionary_root.join(format!(".active-{}-{sequence}", std::process::id()));
        write_private_file(&temporary, spec.version().as_bytes())?;
        fs::rename(&temporary, dictionary_root.join("active"))
            .map_err(|_| InstallError::InstallFailed)?;
        sync_directory(&dictionary_root)
    }

    pub fn active_version(&self, dictionary_id: &str) -> Result<Option<String>, InstallError> {
        if !crate::index::is_safe_component(dictionary_id) {
            return Err(InstallError::RootUnavailable);
        }
        let marker = self.dictionary_root(dictionary_id).join("active");
        let mut file = match File::open(marker) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(InstallError::ReinstallRequired),
        };
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(257)
            .read_to_end(&mut bytes)
            .map_err(|_| InstallError::ReinstallRequired)?;
        let version = std::str::from_utf8(&bytes).map_err(|_| InstallError::ReinstallRequired)?;
        if bytes.len() > 256 || !crate::index::is_safe_component(version) {
            return Err(InstallError::ReinstallRequired);
        }
        Ok(Some(version.to_owned()))
    }

    pub fn open_active(&self, spec: &DictionaryIndexSpec) -> Result<DictionaryIndex, InstallError> {
        if self.active_version(spec.dictionary_id())?.as_deref() != Some(spec.version()) {
            return Err(InstallError::NotInstalled);
        }
        DictionaryIndex::open(
            self.dictionary_root(spec.dictionary_id())
                .join("versions")
                .join(spec.version())
                .join("dictionary.sqlite3"),
            spec,
        )
        .map_err(|_| InstallError::ReinstallRequired)
    }

    pub fn open_installed(
        &self,
        spec: &DictionaryIndexSpec,
    ) -> Result<DictionaryIndex, InstallError> {
        let version = self
            .dictionary_root(spec.dictionary_id())
            .join("versions")
            .join(spec.version());
        if !version.exists() {
            return Err(InstallError::NotInstalled);
        }
        self.validate_installed(&version, spec)?;
        DictionaryIndex::open(version.join("dictionary.sqlite3"), spec)
            .map_err(|_| InstallError::ReinstallRequired)
    }

    pub fn disable(&self, dictionary_id: &str) -> Result<(), InstallError> {
        if !crate::index::is_safe_component(dictionary_id) {
            return Err(InstallError::RootUnavailable);
        }
        let marker = self.dictionary_root(dictionary_id).join("active");
        match fs::remove_file(marker) {
            Ok(()) => sync_directory(&self.dictionary_root(dictionary_id)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(InstallError::InstallFailed),
        }
    }

    pub fn remove(&self, spec: &DictionaryIndexSpec) -> Result<(), InstallError> {
        if self.active_version(spec.dictionary_id())?.as_deref() == Some(spec.version()) {
            return Err(InstallError::ActiveVersion);
        }
        let versions_root = self.dictionary_root(spec.dictionary_id()).join("versions");
        let version = versions_root.join(spec.version());
        match fs::symlink_metadata(&version) {
            Ok(metadata) if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() => {
                fs::remove_dir_all(version).map_err(|_| InstallError::InstallFailed)?;
                sync_directory(&versions_root)
            }
            Ok(_) => Err(InstallError::ReinstallRequired),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(InstallError::InstallFailed),
        }
    }

    pub fn reconcile(&self) -> Result<usize, InstallError> {
        let dictionaries = self.root.join("dictionaries");
        let mut removed = 0_usize;
        for dictionary in fs::read_dir(dictionaries).map_err(|_| InstallError::RootUnavailable)? {
            let dictionary = dictionary.map_err(|_| InstallError::RootUnavailable)?;
            let file_type = dictionary
                .file_type()
                .map_err(|_| InstallError::RootUnavailable)?;
            if !file_type.is_dir() || file_type.is_symlink() {
                continue;
            }
            for entry in
                fs::read_dir(dictionary.path()).map_err(|_| InstallError::RootUnavailable)?
            {
                let entry = entry.map_err(|_| InstallError::RootUnavailable)?;
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    continue;
                };
                if !name.starts_with(".staging-") && !name.starts_with(".active-") {
                    continue;
                }
                let file_type = entry
                    .file_type()
                    .map_err(|_| InstallError::RootUnavailable)?;
                if file_type.is_dir() && !file_type.is_symlink() {
                    fs::remove_dir_all(entry.path()).map_err(|_| InstallError::InstallFailed)?;
                } else {
                    fs::remove_file(entry.path()).map_err(|_| InstallError::InstallFailed)?;
                }
                removed += 1;
            }
        }
        Ok(removed)
    }

    fn validate_installed(
        &self,
        path: &Path,
        spec: &DictionaryIndexSpec,
    ) -> Result<(), InstallError> {
        DictionaryIndex::open(path.join("dictionary.sqlite3"), spec)
            .map_err(|_| InstallError::ReinstallRequired)?;
        for name in ["LICENSE.txt", "license-id", "ATTRIBUTION.txt"] {
            let metadata =
                fs::metadata(path.join(name)).map_err(|_| InstallError::ReinstallRequired)?;
            if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 1024 * 1024 {
                return Err(InstallError::ReinstallRequired);
            }
        }
        Ok(())
    }

    fn dictionary_root(&self, dictionary_id: &str) -> PathBuf {
        self.root.join("dictionaries").join(dictionary_id)
    }
}

fn create_private_directory(path: &Path) -> Result<(), InstallError> {
    fs::create_dir_all(path).map_err(|_| InstallError::RootUnavailable)?;
    let metadata = fs::symlink_metadata(path).map_err(|_| InstallError::RootUnavailable)?;
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return Err(InstallError::RootUnavailable);
    }
    set_mode(path, 0o700)
}

fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), InstallError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| InstallError::InstallFailed)?;
    file.write_all(contents)
        .map_err(|_| InstallError::InstallFailed)?;
    file.sync_all().map_err(|_| InstallError::InstallFailed)?;
    let mut permissions = file
        .metadata()
        .map_err(|_| InstallError::InstallFailed)?
        .permissions();
    permissions.set_mode(0o400);
    file.set_permissions(permissions)
        .map_err(|_| InstallError::InstallFailed)
}

fn set_mode(path: &Path, mode: u32) -> Result<(), InstallError> {
    let mut permissions = fs::metadata(path)
        .map_err(|_| InstallError::RootUnavailable)?
        .permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).map_err(|_| InstallError::RootUnavailable)
}

fn sync_directory(path: &Path) -> Result<(), InstallError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| InstallError::InstallFailed)
}
