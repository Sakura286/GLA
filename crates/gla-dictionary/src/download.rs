use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use thiserror::Error;
use ureq::ResponseExt;

use crate::CancellationToken;

static DOWNLOAD_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRequest {
    url: String,
    file_name: String,
    expected_sha256: String,
    expected_bytes: u64,
}

impl DownloadRequest {
    pub fn new(
        url: String,
        file_name: String,
        expected_sha256: String,
        expected_bytes: u64,
    ) -> Result<Self, DownloadError> {
        if !is_https(&url)
            || !crate::index::is_safe_component(&file_name)
            || expected_sha256.len() != 64
            || !expected_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            || expected_bytes == 0
        {
            return Err(DownloadError::InvalidRequest);
        }
        Ok(Self {
            url,
            file_name,
            expected_sha256,
            expected_bytes,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadPolicy {
    pub max_redirects: u32,
    pub connect_timeout: Duration,
    pub global_timeout: Duration,
}

impl Default for DownloadPolicy {
    fn default() -> Self {
        Self {
            max_redirects: 5,
            connect_timeout: Duration::from_secs(30),
            global_timeout: Duration::from_secs(30 * 60),
        }
    }
}

pub struct DownloadResponse {
    final_url: String,
    content_length: Option<u64>,
    reader: Box<dyn Read>,
}

impl DownloadResponse {
    pub fn new(final_url: String, content_length: Option<u64>, reader: Box<dyn Read>) -> Self {
        Self {
            final_url,
            content_length,
            reader,
        }
    }
}

pub trait DownloadTransport {
    fn open(&self, url: &str, policy: DownloadPolicy) -> Result<DownloadResponse, DownloadError>;
}

pub struct UreqDownloadTransport;

impl DownloadTransport for UreqDownloadTransport {
    fn open(&self, url: &str, policy: DownloadPolicy) -> Result<DownloadResponse, DownloadError> {
        if !is_https(url) {
            return Err(DownloadError::InvalidRequest);
        }
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(policy.max_redirects)
            .max_redirects_will_error(true)
            .timeout_connect(Some(policy.connect_timeout))
            .timeout_global(Some(policy.global_timeout))
            .user_agent("GLA/0.1 resource downloader")
            .build()
            .new_agent();
        let response = agent
            .get(url)
            .header("accept-encoding", "identity")
            .call()
            .map_err(|_| DownloadError::Network)?;
        let final_url = response.get_uri().to_string();
        let content_length = response.body().content_length();
        Ok(DownloadResponse::new(
            final_url,
            content_length,
            Box::new(response.into_body().into_reader()),
        ))
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DownloadError {
    #[error("resource download request is invalid")]
    InvalidRequest,
    #[error("resource download directory is unavailable")]
    DestinationUnavailable,
    #[error("resource download failed")]
    Network,
    #[error("resource redirect downgraded from HTTPS")]
    InsecureRedirect,
    #[error("resource size does not match the manifest")]
    SizeMismatch,
    #[error("resource checksum does not match the manifest")]
    ChecksumMismatch,
    #[error("resource download was cancelled")]
    Cancelled,
    #[error("resource download could not be written safely")]
    WriteFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadResult {
    path: PathBuf,
    bytes: u64,
    already_present: bool,
}

impl DownloadResult {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub const fn already_present(&self) -> bool {
        self.already_present
    }
}

pub struct ResourceDownloader {
    destination: PathBuf,
    policy: DownloadPolicy,
}

impl ResourceDownloader {
    pub fn new(destination: impl AsRef<Path>) -> Result<Self, DownloadError> {
        let destination = destination.as_ref().to_owned();
        fs::create_dir_all(&destination).map_err(|_| DownloadError::DestinationUnavailable)?;
        let metadata = fs::symlink_metadata(&destination)
            .map_err(|_| DownloadError::DestinationUnavailable)?;
        if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
            return Err(DownloadError::DestinationUnavailable);
        }
        let mut permissions = metadata.permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&destination, permissions)
            .map_err(|_| DownloadError::DestinationUnavailable)?;
        Ok(Self {
            destination,
            policy: DownloadPolicy::default(),
        })
    }

    pub fn download(
        &self,
        request: &DownloadRequest,
        transport: &impl DownloadTransport,
        cancellation: &CancellationToken,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<DownloadResult, DownloadError> {
        if cancellation.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        let final_path = self.destination.join(&request.file_name);
        if final_path.exists() {
            verify_file(&final_path, request)?;
            return Ok(DownloadResult {
                path: final_path,
                bytes: request.expected_bytes,
                already_present: true,
            });
        }
        let mut response = transport.open(&request.url, self.policy)?;
        if !is_https(&response.final_url) {
            return Err(DownloadError::InsecureRedirect);
        }
        if response
            .content_length
            .is_some_and(|length| length != request.expected_bytes)
        {
            return Err(DownloadError::SizeMismatch);
        }
        let sequence = DOWNLOAD_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .destination
            .join(format!(".download-{}-{sequence}", std::process::id()));
        let result = (|| {
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)
                .map_err(|_| DownloadError::WriteFailed)?;
            let mut digest = Sha256::new();
            let mut received = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                if cancellation.is_cancelled() {
                    return Err(DownloadError::Cancelled);
                }
                let count = response
                    .reader
                    .read(&mut buffer)
                    .map_err(|_| DownloadError::Network)?;
                if count == 0 {
                    break;
                }
                received = received
                    .checked_add(u64::try_from(count).unwrap_or(u64::MAX))
                    .ok_or(DownloadError::SizeMismatch)?;
                if received > request.expected_bytes {
                    return Err(DownloadError::SizeMismatch);
                }
                digest.update(&buffer[..count]);
                output
                    .write_all(&buffer[..count])
                    .map_err(|_| DownloadError::WriteFailed)?;
                progress(received, request.expected_bytes);
            }
            if received != request.expected_bytes {
                return Err(DownloadError::SizeMismatch);
            }
            if encode_digest(digest.finalize()) != request.expected_sha256 {
                return Err(DownloadError::ChecksumMismatch);
            }
            output.sync_all().map_err(|_| DownloadError::WriteFailed)?;
            let mut permissions = output
                .metadata()
                .map_err(|_| DownloadError::WriteFailed)?
                .permissions();
            permissions.set_mode(0o400);
            output
                .set_permissions(permissions)
                .map_err(|_| DownloadError::WriteFailed)?;
            drop(output);
            fs::rename(&temporary, &final_path).map_err(|_| DownloadError::WriteFailed)?;
            File::open(&self.destination)
                .and_then(|directory| directory.sync_all())
                .map_err(|_| DownloadError::WriteFailed)?;
            Ok(DownloadResult {
                path: final_path,
                bytes: received,
                already_present: false,
            })
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}

fn verify_file(path: &Path, request: &DownloadRequest) -> Result<(), DownloadError> {
    let metadata = path.metadata().map_err(|_| DownloadError::WriteFailed)?;
    if !metadata.is_file() || metadata.len() != request.expected_bytes {
        return Err(DownloadError::SizeMismatch);
    }
    let mut file = File::open(path).map_err(|_| DownloadError::WriteFailed)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| DownloadError::WriteFailed)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    if encode_digest(digest.finalize()) == request.expected_sha256 {
        Ok(())
    } else {
        Err(DownloadError::ChecksumMismatch)
    }
}

fn encode_digest(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        })
}

fn is_https(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.bytes().any(|byte| byte.is_ascii_control())
}
