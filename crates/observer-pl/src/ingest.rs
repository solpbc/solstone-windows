// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Protocol-v3 linked-device ingest wire types and custody proof.

use std::collections::{BTreeMap, HashSet};

use observer_model::{accept_iana_tz, LocalZone};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One file submitted in a protocol-v3 multipart upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePart {
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// The local multipart-construction failure detectable before sending.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IngestMultipartError {
    #[error("ingest upload requires at least one file")]
    EmptyFiles,
    #[error("duplicate ingest filename: {0}")]
    DuplicateFilename(String),
}

#[derive(Debug, Serialize, Clone)]
struct IngestEnvelope {
    day: String,
    segment: String,
    files: Vec<EnvelopeFile>,
    /// The device sub-stream, when not the primary capture (e.g. `browser`).
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<IngestMeta>,
}

#[derive(Debug, Serialize, Clone, Default)]
struct IngestMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    tz: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    utc_offset_seconds: Option<i64>,
    /// Where the segment's audio came from: `microphone`, `computer` or both.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    audio_sources: Vec<String>,
    /// A screenshot's capture moment, for the `screenshots` source.
    #[serde(skip_serializing_if = "Option::is_none")]
    screenshot: Option<ScreenshotMeta>,
    /// Folder identity and owner choices, for the `folder` source.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<FolderMeta>,
    /// Collection photo identity and receipt binding, for the `photos` source.
    #[serde(skip_serializing_if = "Option::is_none")]
    photo: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Clone)]
struct ScreenshotMeta {
    v: u32,
    captured_at: String,
    taken_from: String,
}

/// Checked `meta.folder` metadata carried on protocol-v3 watched-folder uploads.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct FolderMeta {
    pub v: u32,
    pub id: String,
    pub name: String,
    pub facet: Option<String>,
    pub kinds: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
struct EnvelopeFile {
    submitted: String,
}

/// A protocol-v3 multipart upload whose envelope is derived from its file
/// parts. The envelope file list cannot be supplied independently.
#[derive(Debug, Clone)]
pub struct IngestMultipart {
    boundary: String,
    envelope: IngestEnvelope,
    files: Vec<FilePart>,
}

impl IngestMultipart {
    /// Construct an upload for `day` and `segment`, rejecting duplicate submitted
    /// names before they can reach the server.
    pub fn new(
        boundary: impl Into<String>,
        day: impl Into<String>,
        segment: impl Into<String>,
        files: Vec<FilePart>,
    ) -> Result<Self, IngestMultipartError> {
        if files.is_empty() {
            return Err(IngestMultipartError::EmptyFiles);
        }
        let mut names = HashSet::with_capacity(files.len());
        for file in &files {
            if !names.insert(file.filename.as_str()) {
                return Err(IngestMultipartError::DuplicateFilename(
                    file.filename.clone(),
                ));
            }
        }
        let envelope = IngestEnvelope {
            day: day.into(),
            segment: segment.into(),
            files: files
                .iter()
                .map(|file| EnvelopeFile {
                    submitted: file.filename.clone(),
                })
                .collect(),
            source: None,
            meta: None,
        };
        Ok(Self {
            boundary: boundary.into(),
            envelope,
            files,
        })
    }

    /// Attach the zone used to compute `day` and `segment` on this attempt.
    ///
    /// Callers that call neither this nor [`Self::with_audio_sources`] leave the
    /// envelope without a `meta` key. `tz` is omitted unless [`accept_iana_tz`]
    /// accepts it; the offset is still sent. A later attempt passes a new zone
    /// rather than reusing this one.
    pub fn with_zone(mut self, zone: &LocalZone) -> Self {
        let tz = zone
            .tz
            .as_deref()
            .and_then(accept_iana_tz)
            .map(str::to_owned);
        let meta = self.envelope.meta.get_or_insert_with(IngestMeta::default);
        meta.tz = tz;
        meta.utc_offset_seconds = Some(zone.utc_offset_seconds);
        self
    }

    /// Say where the segment's audio came from (`microphone`, `computer`), so
    /// the journal knows whether the owner's own voice could be in it. An empty
    /// list says nothing.
    pub fn with_audio_sources(mut self, sources: &[String]) -> Self {
        if !sources.is_empty() {
            self.envelope
                .meta
                .get_or_insert_with(IngestMeta::default)
                .audio_sources = sources.to_vec();
        }
        self
    }

    /// Say when a screenshot was taken: `captured_at` is RFC 3339 with its own
    /// offset, `taken_from` is `platform` or `file`. `day` and `segment` must be
    /// that moment's date and second in that offset.
    pub fn with_screenshot(mut self, captured_at: &str, taken_from: &str) -> Self {
        self.envelope
            .meta
            .get_or_insert_with(IngestMeta::default)
            .screenshot = Some(ScreenshotMeta {
            v: 1,
            captured_at: captured_at.to_owned(),
            taken_from: taken_from.to_owned(),
        });
        self
    }

    /// Attach `meta.folder` metadata for a protocol-v3 watched-folder upload.
    pub fn with_folder(mut self, folder: FolderMeta) -> Self {
        self.envelope
            .meta
            .get_or_insert_with(IngestMeta::default)
            .folder = Some(folder);
        self
    }

    /// Attach `meta.photo` metadata for a protocol-v3 selected collection photo upload.
    pub fn with_photo(mut self, photo: serde_json::Value) -> Self {
        self.envelope
            .meta
            .get_or_insert_with(IngestMeta::default)
            .photo = Some(photo);
        self
    }

    /// Upload into the named device sub-stream instead of the primary capture
    /// stream. The journal validates the name and names the stream itself.
    pub fn with_source(mut self, source: &str) -> Self {
        self.envelope.source = Some(source.to_owned());
        self
    }

    /// Multipart content type, including this request's boundary.
    pub fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    /// Serialize the multipart body. The envelope is a text part and therefore
    /// intentionally has no `filename` attribute.
    pub fn serialize(&self) -> Result<Vec<u8>, serde_json::Error> {
        let envelope = serde_json::to_vec(&self.envelope)?;
        let mut out = Vec::new();
        write_text_part(
            &mut out,
            &self.boundary,
            "envelope",
            "application/json",
            &envelope,
        );
        for file in &self.files {
            out.extend_from_slice(format!("--{}\r\n", self.boundary).as_bytes());
            out.extend_from_slice(
                format!(
                    "Content-Disposition: form-data; name=\"files\"; filename=\"{}\"\r\n",
                    file.filename
                )
                .as_bytes(),
            );
            out.extend_from_slice(
                format!("Content-Type: {}\r\n\r\n", file.content_type).as_bytes(),
            );
            out.extend_from_slice(&file.bytes);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes());
        Ok(out)
    }
}

fn write_text_part(
    out: &mut Vec<u8>,
    boundary: &str,
    name: &str,
    content_type: &str,
    value: &[u8],
) {
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{name}\"\r\n").as_bytes(),
    );
    out.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
    out.extend_from_slice(value);
    out.extend_from_slice(b"\r\n");
}

/// Response status from `/app/devices/ingest`.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IngestStatus {
    Ok,
    Duplicate,
    Collision,
    Conflict,
    Failed,
}

impl IngestStatus {
    /// Whether the response lets reconciliation prove custody.
    pub fn is_accepted(self) -> bool {
        matches!(self, Self::Ok | Self::Duplicate | Self::Collision)
    }
}

/// One custody receipt per submitted file returned by `/app/devices/ingest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDescriptor {
    pub submitted: String,
    pub written: String,
    pub size: u64,
    pub sha256: String,
    pub disposition: String,
}

/// The parsed state of the `file_descriptors` field in an [`IngestResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub enum FileDescriptors {
    #[default]
    Absent,
    Malformed,
    Decoded(Vec<FileDescriptor>),
}

impl<'de> Deserialize<'de> for FileDescriptors {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = match Option::<serde_json::Value>::deserialize(deserializer)? {
            Some(v) => v,
            None => return Ok(Self::Absent),
        };
        match value {
            serde_json::Value::Null => Ok(Self::Absent),
            serde_json::Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let serde_json::Value::Object(map) = item else {
                        return Ok(Self::Malformed);
                    };
                    let Some(submitted) = map.get("submitted").and_then(|v| v.as_str()) else {
                        return Ok(Self::Malformed);
                    };
                    let Some(written) = map.get("written").and_then(|v| v.as_str()) else {
                        return Ok(Self::Malformed);
                    };
                    let Some(size) = map.get("size").and_then(|v| v.as_u64()) else {
                        return Ok(Self::Malformed);
                    };
                    let Some(sha256) = map.get("sha256").and_then(|v| v.as_str()) else {
                        return Ok(Self::Malformed);
                    };
                    let Some(disposition) = map.get("disposition").and_then(|v| v.as_str()) else {
                        return Ok(Self::Malformed);
                    };
                    out.push(FileDescriptor {
                        submitted: submitted.to_owned(),
                        written: written.to_owned(),
                        size,
                        sha256: sha256.to_owned(),
                        disposition: disposition.to_owned(),
                    });
                }
                Ok(Self::Decoded(out))
            }
            _ => Ok(Self::Malformed),
        }
    }
}

/// One per-file refusal reported on a folder ingest response.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RefusedFile {
    pub path: String,
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub reason_code: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

/// The consumed fields of an ingest response.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IngestResponse {
    pub status: IngestStatus,
    #[serde(default)]
    pub segment: Option<String>,
    #[serde(default)]
    pub existing_segment: Option<String>,
    #[serde(default)]
    pub reason_code: Option<String>,
    #[serde(default)]
    pub file_descriptors: FileDescriptors,
    #[serde(default)]
    pub refused_files: Vec<RefusedFile>,
}

/// Error response from a protocol-v3 ingest endpoint.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IngestError {
    pub error: String,
    pub reason_code: String,
    pub detail: String,
}

/// Root ingest manifest returned by `/app/devices/ingest/manifest`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IngestManifest {
    pub days: BTreeMap<String, ManifestDay>,
}

/// One root-manifest day entry.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ManifestDay {
    pub segments: u64,
}

/// A per-day ingest manifest returned by `/app/devices/ingest/manifest/{day}`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DayManifest {
    pub version: u64,
    pub day: String,
    pub segments: BTreeMap<String, DayManifestSegment>,
}

/// Files recorded for one segment in a day manifest.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DayManifestSegment {
    pub files: Vec<SegmentFile>,
}

/// The protocol-v3 segments response.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SegmentsEnvelope {
    pub items: Vec<SegmentItem>,
    pub total: u64,
    pub protocol_version: u64,
}

/// One segment returned by `/app/devices/ingest/segments/{day}`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SegmentItem {
    pub key: String,
    #[serde(default)]
    pub observed: bool,
    pub files: Vec<SegmentFile>,
    #[serde(default)]
    pub original_key: Option<String>,
    /// Physical segment directory basename, present when the listing key is an alias.
    #[serde(default)]
    pub segment: Option<String>,
    /// Physical stream directory, present with `segment` for an alias.
    #[serde(default)]
    pub stream: Option<String>,
}

/// A validated upload receipt proving that the journal durably recorded the upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadReceipt {
    server_segment: String,
    files: Vec<FileDescriptor>,
}

impl UploadReceipt {
    pub fn server_segment(&self) -> &str {
        &self.server_segment
    }

    pub fn files(&self) -> &[FileDescriptor] {
        &self.files
    }
}

/// Why an upload response cannot serve as a valid upload receipt.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReceiptFault {
    #[error("file_descriptors field is absent")]
    Absent,
    #[error("file_descriptors field is malformed")]
    Malformed,
    #[error("ingest status is not accepted: {0:?}")]
    StatusNotAccepted(IngestStatus),
    #[error("missing server segment in accepted response")]
    MissingServerSegment,
    #[error("missing existing_segment in duplicate response")]
    DuplicateMissingExistingSegment,
    #[error("duplicate submitted name: {0}")]
    DuplicateSubmittedName(String),
    #[error("missing local file in receipt: {0}")]
    MissingLocalFile(String),
    #[error("extra submitted file in receipt: {0}")]
    ExtraSubmittedFile(String),
    #[error("file count mismatch: expected {expected}, got {actual}")]
    FileCountMismatch { expected: usize, actual: usize },
    #[error("invalid sha256 format for file {0}: {1}")]
    Sha256InvalidHex(String, String),
    #[error("sha256 mismatch for file {name}: expected {expected}, got {actual}")]
    Sha256Mismatch {
        name: String,
        expected: String,
        actual: String,
    },
    #[error("size mismatch for file {name}: expected {expected}, got {actual}")]
    SizeMismatch {
        name: String,
        expected: u64,
        actual: u64,
    },
    #[error("file disposition received_not_written for {name}")]
    ReceivedNotWritten { name: String },
    #[error("unknown file disposition {disposition} for {name}")]
    UnknownDisposition { name: String, disposition: String },
}

fn is_sha256_lower(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Validate that `response` serves as a durable upload receipt matching all `local_files`.
pub fn validate_receipt(
    response: &IngestResponse,
    local_files: &[LocalFile<'_>],
) -> Result<UploadReceipt, ReceiptFault> {
    let descriptors = match &response.file_descriptors {
        FileDescriptors::Absent => return Err(ReceiptFault::Absent),
        FileDescriptors::Malformed => return Err(ReceiptFault::Malformed),
        FileDescriptors::Decoded(descriptors) => descriptors,
    };

    let server_segment = match response.status {
        IngestStatus::Ok | IngestStatus::Collision => response
            .segment
            .as_ref()
            .ok_or(ReceiptFault::MissingServerSegment)?
            .clone(),
        IngestStatus::Duplicate => response
            .existing_segment
            .as_ref()
            .ok_or(ReceiptFault::DuplicateMissingExistingSegment)?
            .clone(),
        status => return Err(ReceiptFault::StatusNotAccepted(status)),
    };

    let mut seen_submitted = HashSet::with_capacity(descriptors.len());
    for desc in descriptors {
        if !seen_submitted.insert(&desc.submitted) {
            return Err(ReceiptFault::DuplicateSubmittedName(desc.submitted.clone()));
        }
    }

    if descriptors.len() != local_files.len() {
        return Err(ReceiptFault::FileCountMismatch {
            expected: local_files.len(),
            actual: descriptors.len(),
        });
    }

    for local in local_files {
        let Some(desc) = descriptors.iter().find(|d| d.submitted == local.name) else {
            return Err(ReceiptFault::MissingLocalFile(local.name.to_owned()));
        };
        if !is_sha256_lower(&desc.sha256) {
            return Err(ReceiptFault::Sha256InvalidHex(
                desc.submitted.clone(),
                desc.sha256.clone(),
            ));
        }
        if desc.sha256 != local.sha256 {
            return Err(ReceiptFault::Sha256Mismatch {
                name: desc.submitted.clone(),
                expected: local.sha256.to_owned(),
                actual: desc.sha256.clone(),
            });
        }
        if desc.size != local.size {
            return Err(ReceiptFault::SizeMismatch {
                name: desc.submitted.clone(),
                expected: local.size,
                actual: desc.size,
            });
        }
        match desc.disposition.as_str() {
            "written" | "already_held" => {}
            "received_not_written" => {
                return Err(ReceiptFault::ReceivedNotWritten {
                    name: desc.submitted.clone(),
                })
            }
            unknown => {
                return Err(ReceiptFault::UnknownDisposition {
                    name: desc.submitted.clone(),
                    disposition: unknown.to_owned(),
                })
            }
        }
    }

    for desc in descriptors {
        if !local_files.iter().any(|l| l.name == desc.submitted) {
            return Err(ReceiptFault::ExtraSubmittedFile(desc.submitted.clone()));
        }
    }

    Ok(UploadReceipt {
        server_segment,
        files: descriptors.clone(),
    })
}

/// One server-listed file.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SegmentFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub status: SegmentFileStatus,
    #[serde(default)]
    pub submitted_name: Option<String>,
}

impl SegmentFile {
    /// The submission name, falling back to the written name when the journal
    /// did not rename the file.
    pub fn submitted_or_name(&self) -> &str {
        self.submitted_name.as_deref().unwrap_or(&self.name)
    }
}

/// Closed custody vocabulary from the protocol-v3 projection.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SegmentFileStatus {
    Present,
    Missing,
    Processed,
}

impl SegmentFileStatus {
    pub fn is_held(self) -> bool {
        matches!(self, Self::Present | Self::Processed)
    }

    fn is_terminal(self) -> bool {
        matches!(self, Self::Present | Self::Processed)
    }
}

/// Locally attested file data supplied to [`prove_custody`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalFile<'a> {
    pub name: &'a str,
    pub sha256: &'a str,
    pub size: u64,
}

/// A completed server custody witness. The server segment key can only be
/// obtained from a [`CustodyProof::Confirmed`] result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustodyWitness {
    server_segment: String,
    files: Vec<CustodyFileWitness>,
}

impl CustodyWitness {
    pub fn server_segment(&self) -> &str {
        &self.server_segment
    }

    /// Server facts for each locally matched file, available only after the
    /// complete custody proof succeeds.
    pub fn files(&self) -> &[CustodyFileWitness] {
        &self.files
    }
}

/// Server custody facts for one submitted file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustodyFileWitness {
    pub submitted_name: String,
    pub sha256: String,
    pub size: u64,
    pub status: SegmentFileStatus,
}

/// Which independently fetched listing supplied a failed file assertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustodySource {
    DayManifest,
    Segments,
}

/// A named reason a server response cannot earn local cleanup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustodyFailure {
    DayAbsentFromRootManifest {
        day: String,
    },
    DayManifestDayMismatch {
        expected: String,
        actual: String,
    },
    SegmentAbsentFromDayManifest {
        segment_key: String,
    },
    ProtocolVersionMismatch {
        actual: u64,
    },
    SegmentsTotalMismatch {
        total: u64,
        item_count: usize,
    },
    DuplicateListingKey {
        key: String,
    },
    PhysicalCoordinatesMalformed {
        key: String,
    },
    SegmentAbsentFromSegments {
        segment_key: String,
    },
    FileCountMismatch {
        source: CustodySource,
        expected: usize,
        actual: usize,
    },
    FileMissing {
        source: CustodySource,
        name: String,
    },
    FileRenamed {
        source: CustodySource,
        expected: String,
        actual: String,
    },
    FileSha256Mismatch {
        source: CustodySource,
        name: String,
        expected: String,
        actual: String,
    },
    FileSizeMismatch {
        source: CustodySource,
        name: String,
        expected: u64,
        actual: u64,
    },
    FileCustodyNotTerminal {
        source: CustodySource,
        name: String,
        status: SegmentFileStatus,
    },
}

/// Result of the complete three-read custody check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustodyProof {
    Confirmed(CustodyWitness),
    Unconfirmed(CustodyFailure),
}

/// Validate response-wide protocol-3 listing invariants before a consumer
/// attempts key or custody matching.
pub fn validate_segments_envelope(segments: &SegmentsEnvelope) -> Result<(), CustodyFailure> {
    if segments.protocol_version != 3 {
        return Err(CustodyFailure::ProtocolVersionMismatch {
            actual: segments.protocol_version,
        });
    }
    if segments.total != segments.items.len() as u64 {
        return Err(CustodyFailure::SegmentsTotalMismatch {
            total: segments.total,
            item_count: segments.items.len(),
        });
    }
    let mut listing_keys = HashSet::with_capacity(segments.items.len());
    for item in &segments.items {
        if !listing_keys.insert(item.key.as_str()) {
            return Err(CustodyFailure::DuplicateListingKey {
                key: item.key.clone(),
            });
        }
        if item.segment.is_some() != item.stream.is_some()
            || item.segment.as_deref().is_some_and(str::is_empty)
            || item.stream.as_deref().is_some_and(str::is_empty)
        {
            return Err(CustodyFailure::PhysicalCoordinatesMalformed {
                key: item.key.clone(),
            });
        }
    }
    Ok(())
}

/// Prove that the v3 manifest, day manifest, and segments response together
/// witness every local file for `segment_key` on `day`.
pub fn prove_custody(
    manifest: &IngestManifest,
    day_manifest: &DayManifest,
    segments: &SegmentsEnvelope,
    day: &str,
    segment_key: &str,
    local: &[LocalFile<'_>],
) -> CustodyProof {
    if !manifest.days.contains_key(day) {
        return CustodyProof::Unconfirmed(CustodyFailure::DayAbsentFromRootManifest {
            day: day.to_owned(),
        });
    }
    if day_manifest.day != day {
        return CustodyProof::Unconfirmed(CustodyFailure::DayManifestDayMismatch {
            expected: day.to_owned(),
            actual: day_manifest.day.clone(),
        });
    }
    let Some(day_segment) = day_manifest.segments.get(segment_key) else {
        return CustodyProof::Unconfirmed(CustodyFailure::SegmentAbsentFromDayManifest {
            segment_key: segment_key.to_owned(),
        });
    };
    if let Err(failure) = validate_segments_envelope(segments) {
        return CustodyProof::Unconfirmed(failure);
    }
    let Some(segment) = segments.items.iter().find(|item| item.key == segment_key) else {
        return CustodyProof::Unconfirmed(CustodyFailure::SegmentAbsentFromSegments {
            segment_key: segment_key.to_owned(),
        });
    };
    if let Err(failure) = prove_files(CustodySource::DayManifest, &day_segment.files, local) {
        return CustodyProof::Unconfirmed(failure);
    }
    if let Err(failure) = prove_files(CustodySource::Segments, &segment.files, local) {
        return CustodyProof::Unconfirmed(failure);
    }
    CustodyProof::Confirmed(CustodyWitness {
        server_segment: segment.key.clone(),
        files: segment
            .files
            .iter()
            .map(|file| CustodyFileWitness {
                submitted_name: file.submitted_or_name().to_owned(),
                sha256: file.sha256.clone(),
                size: file.size,
                status: file.status,
            })
            .collect(),
    })
}

fn prove_files(
    source: CustodySource,
    files: &[SegmentFile],
    local: &[LocalFile<'_>],
) -> Result<(), CustodyFailure> {
    if files.len() != local.len() {
        return Err(CustodyFailure::FileCountMismatch {
            source,
            expected: local.len(),
            actual: files.len(),
        });
    }
    for local_file in local {
        let Some(file) = files
            .iter()
            .find(|file| file.submitted_or_name() == local_file.name)
        else {
            if let Some(file) = files.iter().find(|file| file.name == local_file.name) {
                return Err(CustodyFailure::FileRenamed {
                    source,
                    expected: local_file.name.to_owned(),
                    actual: file.submitted_or_name().to_owned(),
                });
            }
            return Err(CustodyFailure::FileMissing {
                source,
                name: local_file.name.to_owned(),
            });
        };
        if file.sha256 != local_file.sha256 {
            return Err(CustodyFailure::FileSha256Mismatch {
                source,
                name: local_file.name.to_owned(),
                expected: local_file.sha256.to_owned(),
                actual: file.sha256.clone(),
            });
        }
        if file.size != local_file.size {
            return Err(CustodyFailure::FileSizeMismatch {
                source,
                name: local_file.name.to_owned(),
                expected: local_file.size,
                actual: file.size,
            });
        }
        if !file.status.is_terminal() {
            return Err(CustodyFailure::FileCustodyNotTerminal {
                source,
                name: local_file.name.to_owned(),
                status: file.status,
            });
        }
    }
    Ok(())
}
