//! Download manager: parallel, resumable-ish, checksum-verified downloads with
//! structured progress reporting.
//!
//! The frontend subscribes to `download://progress` events; each event carries a
//! [`Progress`] snapshot so the UI can render a single unified progress bar.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::error::{AetherError, Result};

/// A progress snapshot emitted while downloading or installing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// High level stage, e.g. `download`, `install`, `extract`, `launch`.
    pub stage: String,
    /// Human readable description of what is happening.
    pub label: String,
    /// Bytes completed so far across the whole task.
    pub current: u64,
    /// Total bytes expected, or 0 when unknown.
    pub total: u64,
    /// Number of finished files / total files.
    pub files_done: usize,
    pub files_total: usize,
    /// Set once the whole task is complete.
    pub finished: bool,
}

impl Progress {
    pub fn new(stage: &str, label: impl Into<String>) -> Self {
        Self {
            stage: stage.into(),
            label: label.into(),
            current: 0,
            total: 0,
            files_done: 0,
            files_total: 0,
            finished: false,
        }
    }

    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.current as f32 / self.total as f32) * 100.0
        }
    }
}

/// Callback used to stream [`Progress`] to the UI. Cheap to clone.
pub type ProgressSink = Arc<dyn Fn(Progress) + Send + Sync>;

/// A no-op sink for callers that don't care about progress.
pub fn silent() -> ProgressSink {
    Arc::new(|_| {})
}

/// One file to fetch.
#[derive(Clone)]
pub struct DownloadSpec {
    pub url: String,
    pub dest: PathBuf,
    /// Expected SHA-1 hex digest, when known.
    pub sha1: Option<String>,
    /// Expected size in bytes, used for progress totals before we have headers.
    pub size: u64,
    /// Optional human readable label for the UI.
    pub label: Option<String>,
    /// Extra HTTP headers to send with the request (e.g., `x-api-key`).
    pub headers: Vec<(String, String)>,
    root: Option<PathBuf>,
}

impl DownloadSpec {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            sha1: None,
            size: 0,
            label: None,
            headers: vec![],
            root: None,
        }
    }

    pub fn within(mut self, root: &Path) -> Self {
        self.root = Some(root.to_owned());
        self
    }

    pub fn with_sha1(mut self, sha1: impl Into<String>) -> Self {
        self.sha1 = Some(sha1.into());
        self
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = size;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn with_headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.headers.extend(headers);
        self
    }
}

/// Result of a batch download.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadReport {
    pub downloaded: usize,
    pub skipped: usize,
    pub bytes: u64,
}

pub fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Hash a file's contents with SHA-1.
pub async fn sha1_file(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<String> {
        use std::io::Read;
        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha1::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buf)?;
            if read == 0 {
                break;
            }
            hasher.update(&buf[..read]);
        }
        Ok(to_hex(&hasher.finalize()))
    })
    .await
    .map_err(|e| AetherError::msg(format!("hashing task failed: {e}")))?
}

/// True when the file exists and matches the expected checksum.
pub async fn is_valid(path: &Path, expected_sha1: Option<&str>) -> bool {
    if !path.exists() {
        return false;
    }
    match expected_sha1 {
        None => true,
        Some(expected) => match sha1_file(path).await {
            Ok(actual) => actual.eq_ignore_ascii_case(expected),
            Err(_) => false,
        },
    }
}

/// Download a single file, verifying its checksum when provided.
///
/// Returns `Ok(true)` when the file was fetched, `Ok(false)` when it already
/// existed and was valid.
pub async fn download_one(
    http: &reqwest::Client,
    spec: &DownloadSpec,
    on_bytes: &(dyn Fn(u64) + Send + Sync),
) -> Result<bool> {
    use super::path_security::{open_root, portable_relative, StagedFile};

    let (root_path, relative) = if let Some(root) = &spec.root {
        let relative = spec
            .dest
            .strip_prefix(root)
            .map_err(|_| AetherError::msg("Unsafe download destination."))?;
        (root.as_path(), relative)
    } else {
        let parent = spec
            .dest
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)?;
        let name = spec
            .dest
            .file_name()
            .ok_or_else(|| AetherError::msg("Missing download filename."))?;
        (parent, Path::new(name))
    };
    if !portable_relative(relative) {
        return Err(AetherError::msg("Unsafe download destination."));
    }
    let root = open_root(root_path)?;
    if root
        .metadata(relative)
        .is_ok_and(|metadata| metadata.is_file())
        && is_valid(&spec.dest, spec.sha1.as_deref()).await
    {
        return Ok(false);
    }

    let url = url::Url::parse(&spec.url).map_err(|_| AetherError::msg("Invalid download URL."))?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(AetherError::msg(
            "Downloads require HTTPS URLs without embedded credentials.",
        ));
    }
    let mut request = http.get(url.clone());
    for (name, value) in &spec.headers {
        if name.eq_ignore_ascii_case("x-api-key") && !crate::api::curseforge::accepts_api_key(&url)
        {
            return Err(AetherError::msg(
                "Refused to send a CurseForge key to another origin.",
            ));
        }
        let mut header = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| AetherError::msg("Invalid download request header."))?;
        header.set_sensitive(true);
        request = request.header(name, header);
    }
    let response = request.send().await?;
    crate::api::check_rate_limit(&response)?;
    if !response.status().is_success() {
        return Err(AetherError::msg(format!(
            "Download failed ({}).",
            response.status()
        )));
    }

    if let Some(parent) = relative
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        root.create_dir_all(parent)?;
    }
    let (staged, file) = StagedFile::new(&root)?;
    let mut file = tokio::fs::File::from_std(file.into_std());
    let mut hasher = Sha1::new();
    let mut stream = response.bytes_stream();

    use tokio::io::AsyncWriteExt;
    let mut bytes = 0_u64;
    let limit = if spec.size == 0 {
        4 * 1024 * 1024 * 1024
    } else {
        spec.size
    };
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        bytes += chunk.len() as u64;
        if bytes > limit {
            return Err(AetherError::msg("The download exceeded its size limit."));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        on_bytes(chunk.len() as u64);
    }
    file.flush().await?;
    drop(file);

    if let Some(expected) = spec.sha1.as_deref() {
        let actual = to_hex(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(AetherError::msg(format!(
                "Checksum mismatch for {}.",
                spec.dest.display()
            )));
        }
    }
    staged.commit(relative)?;
    Ok(true)
}

/// Download many files in parallel, reporting aggregate progress.
pub async fn download_many(
    http: reqwest::Client,
    specs: Vec<DownloadSpec>,
    concurrency: usize,
    stage: &str,
    sink: ProgressSink,
) -> Result<DownloadReport> {
    if specs.is_empty() {
        sink(Progress {
            stage: stage.into(),
            label: "Nothing to download".into(),
            current: 0,
            total: 0,
            files_done: 0,
            files_total: 0,
            finished: true,
        });
        return Ok(DownloadReport::default());
    }

    let total_bytes: u64 = specs.iter().map(|s| s.size).sum();
    let files_total = specs.len();
    let downloaded = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let files_done = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let skipped = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));

    // Initial snapshot so the UI immediately shows a bar.
    sink(Progress {
        stage: stage.into(),
        label: format!("Preparing {files_total} files…"),
        current: 0,
        total: total_bytes,
        files_done: 0,
        files_total,
        finished: false,
    });

    let results: Vec<Result<bool>> = futures::stream::iter(specs.into_iter().map(|spec| {
        let http = http.clone();
        let sink = sink.clone();
        let downloaded = downloaded.clone();
        let files_done = files_done.clone();
        let skipped = skipped.clone();
        let bytes = bytes.clone();
        async move {
            let label = spec
                .label
                .clone()
                .or_else(|| {
                    spec.dest
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                })
                .unwrap_or_else(|| "file".into());

            let on_bytes = |n: u64| {
                let new_total = bytes.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n;
                sink(Progress {
                    stage: stage.to_string(),
                    label: format!("Downloading {label}"),
                    current: new_total,
                    total: total_bytes,
                    files_done: files_done.load(std::sync::atomic::Ordering::Relaxed) as usize,
                    files_total,
                    finished: false,
                });
            };

            let result = download_one(&http, &spec, &on_bytes).await;
            let done = files_done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            match &result {
                Ok(true) => {
                    downloaded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                Ok(false) => {
                    skipped.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                Err(_) => {}
            }
            sink(Progress {
                stage: stage.to_string(),
                label: format!("Downloading {label}"),
                current: bytes.load(std::sync::atomic::Ordering::Relaxed),
                total: total_bytes.max(bytes.load(std::sync::atomic::Ordering::Relaxed)),
                files_done: done as usize,
                files_total,
                finished: false,
            });
            result
        }
    }))
    .buffer_unordered(concurrency.max(1))
    .collect()
    .await;

    // Surface the first error, if any.
    let mut report = DownloadReport::default();
    for result in results {
        result?;
    }
    report.downloaded = downloaded.load(std::sync::atomic::Ordering::Relaxed) as usize;
    report.skipped = skipped.load(std::sync::atomic::Ordering::Relaxed) as usize;
    report.bytes = bytes.load(std::sync::atomic::Ordering::Relaxed);

    sink(Progress {
        stage: stage.into(),
        label: format!("Finished {files_total} files"),
        current: report.bytes,
        total: report.bytes,
        files_done: files_total,
        files_total,
        finished: true,
    });

    Ok(report)
}

/// Fetch a JSON document with a helpful error message.
pub async fn get_json<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
) -> Result<T> {
    let url = url::Url::parse(url).map_err(|_| AetherError::msg("Invalid metadata URL."))?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(AetherError::msg(
            "Metadata requests require HTTPS URLs without embedded credentials.",
        ));
    }
    let res = http.get(url).send().await?;
    crate::api::check_rate_limit(&res)?;
    if !res.status().is_success() {
        return Err(AetherError::msg(format!(
            "Metadata request failed with status {}.",
            res.status()
        )));
    }
    Ok(res.json::<T>().await?)
}
