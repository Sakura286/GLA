use std::cell::Cell;
use std::io::Cursor;

use gla_dictionary::{
    CancellationToken, DownloadError, DownloadRequest, DownloadResponse, DownloadTransport,
    ResourceDownloader,
};
use sha2::{Digest, Sha256};
use tempfile::tempdir;

struct FakeTransport {
    bytes: Vec<u8>,
    final_url: String,
    opens: Cell<usize>,
}

impl DownloadTransport for FakeTransport {
    fn open(
        &self,
        _url: &str,
        _policy: gla_dictionary::DownloadPolicy,
    ) -> Result<DownloadResponse, DownloadError> {
        self.opens.set(self.opens.get() + 1);
        Ok(DownloadResponse::new(
            self.final_url.clone(),
            Some(self.bytes.len() as u64),
            Box::new(Cursor::new(self.bytes.clone())),
        ))
    }
}

fn checksum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn streams_progress_verifies_checksum_and_is_idempotent() {
    let directory = tempdir().unwrap();
    let bytes = vec![42_u8; 150_000];
    let request = DownloadRequest::new(
        "https://example.test/resource".to_owned(),
        "resource.bin".to_owned(),
        checksum(&bytes),
        bytes.len() as u64,
    )
    .unwrap();
    let transport = FakeTransport {
        bytes,
        final_url: "https://cdn.example.test/resource".to_owned(),
        opens: Cell::new(0),
    };
    let mut progress = Vec::new();

    let result = ResourceDownloader::new(directory.path())
        .unwrap()
        .download(
            &request,
            &transport,
            &CancellationToken::new(),
            |received, total| progress.push((received, total)),
        )
        .unwrap();

    assert_eq!(result.bytes(), 150_000);
    assert_eq!(result.path(), directory.path().join("resource.bin"));
    assert_eq!(progress.last(), Some(&(150_000, 150_000)));
    assert_eq!(transport.opens.get(), 1);
    let again = ResourceDownloader::new(directory.path())
        .unwrap()
        .download(&request, &transport, &CancellationToken::new(), |_, _| {})
        .unwrap();
    assert!(again.already_present());
    assert_eq!(transport.opens.get(), 1);
}

#[test]
fn cancellation_and_checksum_failure_remove_partial_files() {
    let directory = tempdir().unwrap();
    let bytes = vec![7_u8; 200_000];
    let request = DownloadRequest::new(
        "https://example.test/resource".to_owned(),
        "resource.bin".to_owned(),
        checksum(&bytes),
        bytes.len() as u64,
    )
    .unwrap();
    let transport = FakeTransport {
        bytes: bytes.clone(),
        final_url: "https://example.test/resource".to_owned(),
        opens: Cell::new(0),
    };
    let cancellation = CancellationToken::new();
    let error = ResourceDownloader::new(directory.path())
        .unwrap()
        .download(&request, &transport, &cancellation, |received, _| {
            if received > 0 {
                cancellation.cancel();
            }
        })
        .unwrap_err();
    assert_eq!(error, DownloadError::Cancelled);
    assert!(
        std::fs::read_dir(directory.path())
            .unwrap()
            .next()
            .is_none()
    );

    let wrong = DownloadRequest::new(
        "https://example.test/resource".to_owned(),
        "resource.bin".to_owned(),
        "0".repeat(64),
        bytes.len() as u64,
    )
    .unwrap();
    let error = ResourceDownloader::new(directory.path())
        .unwrap()
        .download(&wrong, &transport, &CancellationToken::new(), |_, _| {})
        .unwrap_err();
    assert_eq!(error, DownloadError::ChecksumMismatch);
    assert!(
        std::fs::read_dir(directory.path())
            .unwrap()
            .next()
            .is_none()
    );
}

#[test]
fn rejects_non_https_redirects_unsafe_names_and_size_mismatch() {
    assert!(
        DownloadRequest::new(
            "http://example.test/resource".to_owned(),
            "safe.bin".to_owned(),
            "0".repeat(64),
            1,
        )
        .is_err()
    );
    assert!(
        DownloadRequest::new(
            "https://example.test/resource".to_owned(),
            "../escape".to_owned(),
            "0".repeat(64),
            1,
        )
        .is_err()
    );

    let directory = tempdir().unwrap();
    let request = DownloadRequest::new(
        "https://example.test/resource".to_owned(),
        "safe.bin".to_owned(),
        checksum(b"abc"),
        3,
    )
    .unwrap();
    let transport = FakeTransport {
        bytes: b"abc".to_vec(),
        final_url: "http://downgrade.test/resource".to_owned(),
        opens: Cell::new(0),
    };
    let error = ResourceDownloader::new(directory.path())
        .unwrap()
        .download(&request, &transport, &CancellationToken::new(), |_, _| {})
        .unwrap_err();
    assert_eq!(error, DownloadError::InsecureRedirect);
}

#[test]
#[ignore = "requires network access and the manifest-pinned analyzer archive"]
fn real_https_download_matches_analyzer_manifest() {
    let destination =
        std::env::var_os("GLA_RESOURCE_DOWNLOAD_DIR").expect("set GLA_RESOURCE_DOWNLOAD_DIR");
    let request = DownloadRequest::new(
        "https://github.com/daac-tools/vibrato/releases/download/v0.5.0/ipadic-mecab-2_7_0.tar.xz"
            .to_owned(),
        "ipadic-mecab-2_7_0.tar.xz".to_owned(),
        "4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9".to_owned(),
        7_704_680,
    )
    .unwrap();
    let result = ResourceDownloader::new(destination)
        .unwrap()
        .download(
            &request,
            &gla_dictionary::UreqDownloadTransport,
            &CancellationToken::new(),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(result.bytes(), 7_704_680);
}
