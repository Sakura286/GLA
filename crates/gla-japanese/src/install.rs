use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::AnalyzerArchiveResource;

static INSTALL_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzerInstallSpec {
    version: String,
    dictionary_sha256: String,
}

impl AnalyzerInstallSpec {
    pub fn new(version: String, dictionary_sha256: String) -> Result<Self, AnalyzerInstallError> {
        if !safe_component(&version)
            || dictionary_sha256.len() != 64
            || !dictionary_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(AnalyzerInstallError::InvalidSpec);
        }
        Ok(Self {
            version,
            dictionary_sha256,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalyzerInstallOutcome {
    Installed,
    AlreadyInstalled,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AnalyzerInstallError {
    #[error("analyzer install specification is invalid")]
    InvalidSpec,
    #[error("analyzer resource root is unavailable")]
    RootUnavailable,
    #[error("analyzer installation failed; the active version is unchanged")]
    InstallFailed,
    #[error("analyzer version is not installed")]
    NotInstalled,
    #[error("active analyzer version cannot be removed")]
    ActiveVersion,
    #[error("analyzer installation is corrupt; reinstall this version")]
    ReinstallRequired,
}

pub struct AnalyzerInstallManager {
    root: PathBuf,
}

impl AnalyzerInstallManager {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, AnalyzerInstallError> {
        let root = root.as_ref().join("analyzer");
        private_directory(&root)?;
        private_directory(&root.join("versions"))?;
        Ok(Self { root })
    }

    pub fn install(
        &self,
        spec: &AnalyzerInstallSpec,
        resource: &AnalyzerArchiveResource,
    ) -> Result<AnalyzerInstallOutcome, AnalyzerInstallError> {
        let versions = self.root.join("versions");
        let final_path = versions.join(&spec.version);
        if final_path.exists() {
            self.validate(&final_path, spec)?;
            return Ok(AnalyzerInstallOutcome::AlreadyInstalled);
        }
        let sequence = INSTALL_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let staging = self
            .root
            .join(format!(".staging-{}-{sequence}", std::process::id()));
        fs::create_dir(&staging).map_err(|_| AnalyzerInstallError::InstallFailed)?;
        set_mode(&staging, 0o700)?;
        let result = (|| {
            write_private(&staging.join("system.dic.zst"), resource.dictionary())?;
            write_private(&staging.join("COPYING"), resource.copying())?;
            write_private(&staging.join("NOTICE"), resource.notice())?;
            self.validate(&staging, spec)?;
            fs::rename(&staging, &final_path).map_err(|_| AnalyzerInstallError::InstallFailed)?;
            sync_directory(&versions)?;
            Ok(AnalyzerInstallOutcome::Installed)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(staging);
        }
        result
    }

    pub fn activate(&self, spec: &AnalyzerInstallSpec) -> Result<(), AnalyzerInstallError> {
        let installed = self.root.join("versions").join(&spec.version);
        if !installed.exists() {
            return Err(AnalyzerInstallError::NotInstalled);
        }
        self.validate(&installed, spec)?;
        let sequence = INSTALL_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .root
            .join(format!(".active-{}-{sequence}", std::process::id()));
        write_private(&temporary, spec.version.as_bytes())?;
        fs::rename(temporary, self.root.join("active"))
            .map_err(|_| AnalyzerInstallError::InstallFailed)?;
        sync_directory(&self.root)
    }

    pub fn active_version(&self) -> Result<Option<String>, AnalyzerInstallError> {
        let mut file = match File::open(self.root.join("active")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(AnalyzerInstallError::ReinstallRequired),
        };
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(257)
            .read_to_end(&mut bytes)
            .map_err(|_| AnalyzerInstallError::ReinstallRequired)?;
        let version =
            std::str::from_utf8(&bytes).map_err(|_| AnalyzerInstallError::ReinstallRequired)?;
        if bytes.len() > 256 || !safe_component(version) {
            return Err(AnalyzerInstallError::ReinstallRequired);
        }
        Ok(Some(version.to_owned()))
    }

    pub fn active_dictionary_path(
        &self,
        spec: &AnalyzerInstallSpec,
    ) -> Result<PathBuf, AnalyzerInstallError> {
        if self.active_version()?.as_deref() != Some(spec.version()) {
            return Err(AnalyzerInstallError::NotInstalled);
        }
        let version = self.root.join("versions").join(&spec.version);
        self.validate(&version, spec)?;
        Ok(version.join("system.dic.zst"))
    }

    pub fn installed_dictionary_path(
        &self,
        spec: &AnalyzerInstallSpec,
    ) -> Result<PathBuf, AnalyzerInstallError> {
        let version = self.root.join("versions").join(&spec.version);
        if !version.exists() {
            return Err(AnalyzerInstallError::NotInstalled);
        }
        self.validate(&version, spec)?;
        Ok(version.join("system.dic.zst"))
    }

    pub fn disable(&self) -> Result<(), AnalyzerInstallError> {
        match fs::remove_file(self.root.join("active")) {
            Ok(()) => sync_directory(&self.root),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AnalyzerInstallError::InstallFailed),
        }
    }

    pub fn remove(&self, spec: &AnalyzerInstallSpec) -> Result<(), AnalyzerInstallError> {
        if self.active_version()?.as_deref() == Some(spec.version()) {
            return Err(AnalyzerInstallError::ActiveVersion);
        }
        let versions = self.root.join("versions");
        let version = versions.join(spec.version());
        match fs::symlink_metadata(&version) {
            Ok(metadata) if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() => {
                fs::remove_dir_all(version).map_err(|_| AnalyzerInstallError::InstallFailed)?;
                sync_directory(&versions)
            }
            Ok(_) => Err(AnalyzerInstallError::ReinstallRequired),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AnalyzerInstallError::InstallFailed),
        }
    }

    pub fn reconcile(&self) -> Result<usize, AnalyzerInstallError> {
        let mut removed = 0;
        for entry in fs::read_dir(&self.root).map_err(|_| AnalyzerInstallError::RootUnavailable)? {
            let entry = entry.map_err(|_| AnalyzerInstallError::RootUnavailable)?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !name.starts_with(".staging-") && !name.starts_with(".active-") {
                continue;
            }
            let file_type = entry
                .file_type()
                .map_err(|_| AnalyzerInstallError::RootUnavailable)?;
            if file_type.is_dir() && !file_type.is_symlink() {
                fs::remove_dir_all(entry.path())
                    .map_err(|_| AnalyzerInstallError::InstallFailed)?;
            } else {
                fs::remove_file(entry.path()).map_err(|_| AnalyzerInstallError::InstallFailed)?;
            }
            removed += 1;
        }
        sync_directory(&self.root)?;
        Ok(removed)
    }

    fn validate(
        &self,
        path: &Path,
        spec: &AnalyzerInstallSpec,
    ) -> Result<(), AnalyzerInstallError> {
        if file_checksum(&path.join("system.dic.zst"))? != spec.dictionary_sha256 {
            return Err(AnalyzerInstallError::ReinstallRequired);
        }
        for name in ["COPYING", "NOTICE"] {
            let metadata = fs::metadata(path.join(name))
                .map_err(|_| AnalyzerInstallError::ReinstallRequired)?;
            if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 1024 * 1024 {
                return Err(AnalyzerInstallError::ReinstallRequired);
            }
        }
        Ok(())
    }
}

fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && !value.contains("..")
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'-' | b'_' | b'.' | b'@' | b'+')
        })
}

fn private_directory(path: &Path) -> Result<(), AnalyzerInstallError> {
    fs::create_dir_all(path).map_err(|_| AnalyzerInstallError::RootUnavailable)?;
    let metadata = fs::symlink_metadata(path).map_err(|_| AnalyzerInstallError::RootUnavailable)?;
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return Err(AnalyzerInstallError::RootUnavailable);
    }
    set_mode(path, 0o700)
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), AnalyzerInstallError> {
    if bytes.is_empty() {
        return Err(AnalyzerInstallError::InstallFailed);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| AnalyzerInstallError::InstallFailed)?;
    file.write_all(bytes)
        .map_err(|_| AnalyzerInstallError::InstallFailed)?;
    file.sync_all()
        .map_err(|_| AnalyzerInstallError::InstallFailed)?;
    let mut permissions = file
        .metadata()
        .map_err(|_| AnalyzerInstallError::InstallFailed)?
        .permissions();
    permissions.set_mode(0o400);
    file.set_permissions(permissions)
        .map_err(|_| AnalyzerInstallError::InstallFailed)
}

fn file_checksum(path: &Path) -> Result<String, AnalyzerInstallError> {
    let mut file = File::open(path).map_err(|_| AnalyzerInstallError::ReinstallRequired)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| AnalyzerInstallError::ReinstallRequired)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        }))
}

fn set_mode(path: &Path, mode: u32) -> Result<(), AnalyzerInstallError> {
    let mut permissions = fs::metadata(path)
        .map_err(|_| AnalyzerInstallError::RootUnavailable)?
        .permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).map_err(|_| AnalyzerInstallError::RootUnavailable)
}

fn sync_directory(path: &Path) -> Result<(), AnalyzerInstallError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| AnalyzerInstallError::InstallFailed)
}
