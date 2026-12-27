// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Wire transport seam and protocol-v3 response parsing for the folder source:
//! capability gate (`"folder"`), `/supported`, `/facets`, `/estimate`, and
//! five-minute segment delivery answer routing.

use std::collections::BTreeSet;

use solstone_folder_sync::photo_contract::{
    FOLDER_PHOTOS_CAPABILITY as CONTRACT_FOLDER_PHOTOS_CAPABILITY, FolderPhotoConfigureRequest,
    FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
    FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse, FolderPhotoScanFinishRequest,
    FolderPhotoScanFinishResponse, FolderPhotoScanStartRequest, FolderPhotoScanStartResponse,
    FolderPhotoStatusRequest, FolderPhotoStatusResponse, FolderPhotoWantedResponse,
    MetaPhotoUpload, MetadataAck, PHOTOS_INGEST_SOURCE as CONTRACT_PHOTOS_SOURCE,
    PhotoCollectionStatus, PixelReceiptAck, PixelReceiptClientClass, WantedNonCopyReport,
};
use solstone_folder_sync::worker::{BoxFuture, Capability, Journal as FolderJournal};

use crate::engine::{DeliveryOutcome, SegmentDelivery};
use crate::types::{
    BackfillEstimate, EstimateItem, FacetOption, FacetsAvailability, SupportedList,
};

/// Source identifier sent on device ingest (protocol v3).
pub const SOURCE: &str = "folder";
/// Source identifier sent on selected collection photo uploads (protocol v3).
pub const PHOTOS_SOURCE: &str = CONTRACT_PHOTOS_SOURCE;
/// Capability name advertised by `/api/system/status`.
pub const CAPABILITY: &str = "folder";
/// Capability name advertised by `/api/system/status` for shared folder photo selection.
pub const FOLDER_PHOTOS_CAPABILITY: &str = CONTRACT_FOLDER_PHOTOS_CAPABILITY;

/// Raw reply returned by the app's transport for one folder segment upload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderDeliveryReply {
    pub http_status: u16,
    pub status: Option<String>,
    pub reason_code: Option<String>,
    pub refused_ids: Vec<String>,
    pub metadata_ack: Option<serde_json::Value>,
}

/// Parse an optional `metadata_ack` JSON object from a folder segment reply.
/// Malformed or invalid values return `None` without breaking an accepted `200`.
#[must_use]
pub fn parse_optional_metadata_ack(raw: Option<&serde_json::Value>) -> Option<MetadataAck> {
    let value = raw?;
    match serde_json::from_value::<MetadataAck>(value.clone()) {
        Ok(ack) => match ack.validate() {
            Ok(()) => Some(ack),
            Err(error) => {
                tracing::warn!(%error, "ignoring invalid metadata_ack on accepted folder segment");
                None
            }
        },
        Err(_) => {
            tracing::warn!("ignoring malformed metadata_ack on accepted folder segment");
            None
        }
    }
}

/// Structured outcome of a `/app/devices/ingest/folder/photos/*` control route call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoRouteOutcome<T> {
    Ok(T),
    /// Journal returned `404` (`folder_photos_disabled`) — feature is off.
    Disabled,
    /// Journal returned `409 photos_scan_restart` — restart full scan from `scan/start`.
    ScanRestart,
    /// Journal returned `423 photos_scan_busy` — back off and retry.
    ScanBusy,
    /// Non-retryable client rejection (`400`, other `4xx`).
    Rejected {
        status: u16,
        reason_code: Option<String>,
    },
    /// `403` terminal pairing revocation.
    Forbidden,
    /// Network, `5xx`, stale capability, or malformed response — retry with backoff.
    Transient,
}

/// Structured outcome of uploading one selected collection photo (`source = "photos"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoUploadOutcome {
    /// Accepted with a verified `PixelReceiptAck` (`client_class == Delivered`).
    Receipt(Box<PixelReceiptAck>),
    /// Journal returned `409 photo_not_wanted` — release the lease cleanly.
    NotWanted { reason_code: Option<String> },
    /// Transient failure, offline, missing/malformed receipt, or retryable conflict.
    Hold {
        status_code: Option<u16>,
        reason_code: Option<String>,
    },
    /// Non-retryable client rejection (`400`, `413`, `422`, or `status: "failed"`).
    Attention {
        status_code: Option<u16>,
        reason_code: Option<String>,
    },
    /// Terminal pairing revocation (`403`).
    Forbidden,
    /// Active pairing changed while the upload was in flight.
    StaleCapability,
}

/// Classify a raw HTTP status and body from `POST /app/devices/ingest` (`source = "photos"`).
///
/// Only HTTP `200` with `status` in `ok|collision|duplicate` AND a valid
/// `pixel_receipt_ack` (`client_class == Delivered`) matching the submitted
/// upload's `(collection, asset_id, wanted_revision)` produces
/// `PhotoUploadOutcome::Receipt`. Canonical `ack.rendition` metadata on
/// duplicate receipts is preserved without requiring equality with
/// `submitted.rendition`. Any `200` without a matching valid
/// `pixel_receipt_ack` (including one carrying only `metadata_ack` or a
/// receipt naming a different candidate/collection/revision) HOLDs and never
/// releases pending pixels.
#[must_use]
pub fn classify_photo_upload_response(
    http_status: u16,
    body: &[u8],
    submitted: &MetaPhotoUpload,
) -> PhotoUploadOutcome {
    let parsed = serde_json::from_slice::<serde_json::Value>(body).ok();
    let reason_code = parsed.as_ref().and_then(|val| {
        val.get("reason_code")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    });
    match http_status {
        200 => {
            let Some(val) = parsed else {
                return PhotoUploadOutcome::Hold {
                    status_code: Some(http_status),
                    reason_code: Some("malformed_json".to_owned()),
                };
            };
            match val.get("status").and_then(serde_json::Value::as_str) {
                Some("ok" | "collision" | "duplicate") => {
                    let Some(raw_ack) = val.get("pixel_receipt_ack") else {
                        return PhotoUploadOutcome::Hold {
                            status_code: Some(http_status),
                            reason_code: Some("missing_pixel_receipt_ack".to_owned()),
                        };
                    };
                    match serde_json::from_value::<PixelReceiptAck>(raw_ack.clone()) {
                        Ok(ack)
                            if ack.validate().is_ok()
                                && ack.client_class == PixelReceiptClientClass::Delivered =>
                        {
                            if ack.matches_upload(submitted) {
                                PhotoUploadOutcome::Receipt(Box::new(ack))
                            } else {
                                PhotoUploadOutcome::Hold {
                                    status_code: Some(http_status),
                                    reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
                                }
                            }
                        }
                        _ => PhotoUploadOutcome::Hold {
                            status_code: Some(http_status),
                            reason_code: Some("invalid_pixel_receipt_ack".to_owned()),
                        },
                    }
                }
                Some("failed") => PhotoUploadOutcome::Attention {
                    status_code: Some(http_status),
                    reason_code,
                },
                _ => PhotoUploadOutcome::Hold {
                    status_code: Some(http_status),
                    reason_code,
                },
            }
        }
        403 => PhotoUploadOutcome::Forbidden,
        409 => {
            if reason_code.as_deref() == Some("photo_not_wanted") {
                PhotoUploadOutcome::NotWanted { reason_code }
            } else {
                PhotoUploadOutcome::Hold {
                    status_code: Some(http_status),
                    reason_code,
                }
            }
        }
        400 | 413 | 422 => PhotoUploadOutcome::Attention {
            status_code: Some(http_status),
            reason_code,
        },
        _ => PhotoUploadOutcome::Hold {
            status_code: Some(http_status),
            reason_code,
        },
    }
}

/// Decode a raw HTTP status and body from any `/app/devices/ingest/folder/photos/*` control route.
#[must_use]
pub fn decode_photo_route_response<T: serde::de::DeserializeOwned>(
    http_status: u16,
    body: &[u8],
) -> PhotoRouteOutcome<T> {
    if http_status == 200 {
        return match serde_json::from_slice::<T>(body) {
            Ok(parsed) => PhotoRouteOutcome::Ok(parsed),
            Err(_) => PhotoRouteOutcome::Transient,
        };
    }
    if http_status == 403 {
        return PhotoRouteOutcome::Forbidden;
    }
    if http_status == 404 {
        return PhotoRouteOutcome::Disabled;
    }
    let reason_code = serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("reason_code")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    if http_status == 409 && reason_code.as_deref() == Some("photos_scan_restart") {
        return PhotoRouteOutcome::ScanRestart;
    }
    if http_status == 423 {
        return PhotoRouteOutcome::ScanBusy;
    }
    if (400..500).contains(&http_status) {
        return PhotoRouteOutcome::Rejected {
            status: http_status,
            reason_code,
        };
    }
    PhotoRouteOutcome::Transient
}

/// Derive the protocol-v3 ingest `(day, segment)` window (`YYYYMMDD`, `HHMMSS_1`)
/// from an RFC 3339 capture timestamp (preserving its wall-clock offset day/time),
/// falling back to `fallback_now_ms` in UTC only when `captured_at_rfc3339` is absent.
#[must_use]
pub fn photo_envelope_window(
    captured_at_rfc3339: Option<&str>,
    fallback_now_ms: i64,
) -> (String, String) {
    if let Some(raw) = captured_at_rfc3339
        && let Some(parsed) = parse_rfc3339_window(raw)
    {
        return parsed;
    }
    let formatted = solstone_folder_sync::photo_metadata::format_epoch_ms_rfc3339(fallback_now_ms);
    parse_rfc3339_window(&formatted)
        .unwrap_or_else(|| ("19700101".to_owned(), "000000_1".to_owned()))
}

fn parse_rfc3339_window(raw: &str) -> Option<(String, String)> {
    let bytes = raw.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let is_digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    if !is_digits(0..4)
        || bytes[4] != b'-'
        || !is_digits(5..7)
        || bytes[7] != b'-'
        || !is_digits(8..10)
        || (bytes[10] != b'T' && bytes[10] != b't')
        || !is_digits(11..13)
        || bytes[13] != b':'
        || !is_digits(14..16)
        || bytes[16] != b':'
        || !is_digits(17..19)
    {
        return None;
    }
    let (Ok(month), Ok(day_num), Ok(hour), Ok(min), Ok(sec)) = (
        raw[5..7].parse::<u32>(),
        raw[8..10].parse::<u32>(),
        raw[11..13].parse::<u32>(),
        raw[14..16].parse::<u32>(),
        raw[17..19].parse::<u32>(),
    ) else {
        return None;
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day_num)
        || hour > 23
        || min > 59
        || sec > 59
    {
        return None;
    }
    let day = format!("{}{}{}", &raw[0..4], &raw[5..7], &raw[8..10]);
    let segment = format!("{}{}{}_1", &raw[11..13], &raw[14..16], &raw[17..19]);
    Some((day, segment))
}

/// Map a transport reply from `POST /app/devices/ingest` (`source = "folder"`)
/// onto a `DeliveryOutcome` per the protocol-v3 folder answers table.
#[must_use]
pub fn outcome_for(reply: &FolderDeliveryReply) -> DeliveryOutcome {
    if !reply.refused_ids.is_empty() {
        return match (
            reply.http_status,
            reply.status.as_deref(),
            reply.reason_code.as_deref(),
        ) {
            (200, Some("ok"), None | Some("folder_file_invalid")) => {
                DeliveryOutcome::DeliveredWithRefusedContent(reply.refused_ids.clone())
            }
            (400, None | Some("rejected"), Some("folder_file_invalid")) => {
                DeliveryOutcome::AllFilesRefused(reply.refused_ids.clone())
            }
            _ => DeliveryOutcome::Hold,
        };
    }
    if (200..300).contains(&reply.http_status)
        && matches!(
            reply.status.as_deref(),
            Some("ok" | "duplicate" | "collision")
        )
    {
        return DeliveryOutcome::Delivered;
    }
    match reply.reason_code.as_deref() {
        Some("segment_removed" | "duplicate" | "collision") => DeliveryOutcome::Delivered,
        Some("folder_file_invalid") => DeliveryOutcome::AllFilesRefused(reply.refused_ids.clone()),
        Some("folder_invalid") => DeliveryOutcome::InvalidPermanent,
        Some("folder_ahead" | "journal_read_failed") => DeliveryOutcome::Hold,
        _ => DeliveryOutcome::Hold,
    }
}

/// Journal operations needed by the folder worker beyond `FolderJournal`.
pub trait FolderTransport:
    FolderJournal<Upload = SegmentDelivery, Reply = Option<DeliveryOutcome>> + Send + Sync + 'static
{
    fn is_paired(&self) -> bool;
    fn is_offline(&self) -> bool;
    fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)>;
    fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>>;
    fn fetch_estimate(
        &self,
        folder_id: String,
        items: Vec<EstimateItem>,
    ) -> BoxFuture<'_, Option<BackfillEstimate>>;

    fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async { Capability::NotListed })
    }

    fn photo_scan_start(
        &self,
        _req: FolderPhotoScanStartRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_batch(
        &self,
        _req: FolderPhotoScanBatchRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_finish(
        &self,
        _req: FolderPhotoScanFinishRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_changes(
        &self,
        _req: FolderPhotoScanChangesRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_status(
        &self,
        _req: FolderPhotoStatusRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_configure(
        &self,
        _req: FolderPhotoConfigureRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_wanted(
        &self,
        _folder_id: String,
        _limit: usize,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_non_copy(
        &self,
        _req: WantedNonCopyReport,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn upload_collection_photo(
        &self,
        _submitted_filename: String,
        _bytes: Vec<u8>,
        _meta_photo: MetaPhotoUpload,
        _captured_at: Option<String>,
    ) -> BoxFuture<'_, PhotoUploadOutcome> {
        Box::pin(async {
            PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            }
        })
    }
}

/// Parse `GET /app/devices/ingest/folder/facets` JSON response.
#[must_use]
pub fn parse_facets(body: &[u8]) -> Option<Vec<FacetOption>> {
    #[derive(serde::Deserialize)]
    struct WireFacet {
        name: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        muted: bool,
    }
    #[derive(serde::Deserialize)]
    struct WireList {
        facets: Vec<WireFacet>,
    }
    let parsed: WireList = serde_json::from_slice(body).ok()?;
    let mut out: Vec<FacetOption> = parsed
        .facets
        .into_iter()
        .filter(|f| !f.muted && !f.name.trim().is_empty())
        .map(|f| FacetOption {
            title: if f.title.trim().is_empty() {
                f.name.clone()
            } else {
                f.title
            },
            name: f.name,
            color: f.color,
        })
        .collect();
    out.sort_by_key(|a| a.title.to_lowercase());
    Some(out)
}

/// Parse `GET /app/devices/ingest/folder/supported` JSON response.
#[must_use]
pub fn parse_supported_list(body: &[u8]) -> Option<SupportedList> {
    #[derive(serde::Deserialize, Default)]
    struct WireThresholds {
        #[serde(default)]
        structured_prose_min_words: Option<usize>,
        #[serde(default)]
        structured_prose_min_heading_levels: Option<usize>,
        #[serde(default)]
        long_prose_min_words: Option<usize>,
    }
    #[derive(serde::Deserialize, Default)]
    struct WireKind {
        #[serde(default)]
        extensions: Vec<String>,
        #[serde(default)]
        convert_to_png_on_device: Vec<String>,
        #[serde(default)]
        thresholds: Option<WireThresholds>,
    }
    #[derive(serde::Deserialize, Default)]
    struct WireKinds {
        #[serde(default)]
        notes: WireKind,
        #[serde(default)]
        documents: WireKind,
        #[serde(default)]
        transcripts: WireKind,
        #[serde(default)]
        screenshots: WireKind,
        #[serde(default)]
        photos: WireKind,
    }
    #[derive(serde::Deserialize)]
    struct WireSupported {
        #[serde(default)]
        ruleset_version: Option<u32>,
        #[serde(default)]
        max_file_bytes: Option<u64>,
        #[serde(default)]
        max_note_bytes: Option<u64>,
        #[serde(default)]
        max_image_pixels: Option<u64>,
        #[serde(default)]
        document_revision_cooldown_seconds: Option<i64>,
        kinds: WireKinds,
    }

    let wire: WireSupported = serde_json::from_slice(body).ok()?;
    if wire.kinds.notes.extensions.is_empty()
        && wire.kinds.documents.extensions.is_empty()
        && wire.kinds.transcripts.extensions.is_empty()
    {
        return None;
    }
    let mut list = SupportedList::default();
    let norm = |items: Vec<String>| -> BTreeSet<String> {
        items
            .into_iter()
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    };

    let notes = norm(wire.kinds.notes.extensions);
    if !notes.is_empty() {
        list.note_extensions = notes;
    }

    let docs: BTreeSet<String> = norm(wire.kinds.documents.extensions)
        .into_iter()
        .filter(|ext| !list.note_extensions.contains(ext))
        .collect();
    if !docs.is_empty() {
        list.document_extensions = docs;
    }
    if let Some(th) = wire.kinds.documents.thresholds {
        if let Some(w) = th.structured_prose_min_words {
            list.note_structured_words = w;
        }
        if let Some(h) = th.structured_prose_min_heading_levels {
            list.note_heading_levels = h;
        }
        if let Some(w) = th.long_prose_min_words {
            list.note_long_words = w;
        }
    }

    let transcripts: BTreeSet<String> = norm(wire.kinds.transcripts.extensions)
        .into_iter()
        // CSV, TSV and HTML also carry transcripts. Let the signature
        // decide their kind before consulting the owner's switches.
        .filter(|ext| {
            matches!(ext.as_str(), "csv" | "tsv" | "html" | "json")
                || !list.document_extensions.contains(ext)
        })
        .collect();
    if !transcripts.is_empty() {
        list.transcript_extensions = transcripts;
    }

    let mut accepted_images = norm(wire.kinds.screenshots.extensions);
    accepted_images.extend(norm(wire.kinds.photos.extensions));
    if !accepted_images.is_empty() {
        list.accepted_image_extensions = accepted_images;
    }

    let mut convertible = norm(wire.kinds.screenshots.convert_to_png_on_device);
    convertible.extend(norm(wire.kinds.photos.convert_to_png_on_device));
    if !convertible.is_empty() {
        list.convertible_image_extensions = convertible;
    }

    if let Some(v) = wire.ruleset_version {
        list.ruleset_version = v;
    }
    if let Some(max) = wire.max_file_bytes {
        list.max_content_bytes = max;
    }
    if let Some(max) = wire.max_note_bytes {
        list.max_note_bytes = max;
    }
    if let Some(px) = wire.max_image_pixels {
        list.max_image_pixels = px;
    }
    if let Some(secs) = wire.document_revision_cooldown_seconds
        && secs > 0
    {
        list.document_revision_cooldown_ms = secs.saturating_mul(1_000);
    }
    list.from_journal = true;
    Some(list)
}

/// Parse `POST /app/devices/ingest/folder/estimate` JSON response.
#[must_use]
pub fn parse_estimate(body: &[u8]) -> Option<BackfillEstimate> {
    #[derive(serde::Deserialize)]
    struct WireEstimate {
        segments: u64,
        days: u64,
        thoughts: u64,
        #[serde(default)]
        already_in_journal: u64,
    }
    let wire: WireEstimate = serde_json::from_slice(body).ok()?;
    Some(BackfillEstimate {
        segments: wire.segments,
        days: wire.days,
        thoughts: wire.thoughts,
        already_in_journal: wire.already_in_journal,
        from_journal: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_kinds_do_not_confirm_the_builtin_list() {
        assert!(parse_supported_list(br#"{}"#).is_none());
        assert!(parse_supported_list(br#"{"kinds":{}}"#).is_none());
    }

    #[test]
    fn parses_protocol_v3_supported_list() {
        let raw = br#"{
          "version": 1,
          "ruleset_version": 8,
          "window_seconds": 300,
          "max_file_bytes": 67108864,
          "max_note_bytes": 4194304,
          "max_image_pixels": 67108864,
          "document_revision_cooldown_seconds": 3600,
          "kinds": {
            "notes": { "extensions": ["md", "markdown", "txt", "log"], "mode": "first_sight_and_net_change" },
            "documents": {
              "extensions": ["pdf", "md", "markdown", "txt", "log"],
              "mode": "each_revision",
              "thresholds": {
                "structured_prose_min_words": 1500,
                "structured_prose_min_heading_levels": 2,
                "long_prose_min_words": 5000
              }
            },
            "transcripts": {
              "extensions": ["vtt", "srt", "md", "markdown", "txt", "log", "json", "csv", "tsv", "html"],
              "mode": "each_revision"
            },
            "screenshots": {
              "extensions": ["png", "jpg", "jpeg", "webp"],
              "convert_to_png_on_device": ["heic", "heif", "tif", "tiff", "gif", "bmp"],
              "mode": "once"
            },
            "photos": {
              "extensions": ["png", "jpg", "jpeg", "webp"],
              "convert_to_png_on_device": ["heic", "heif", "tif", "tiff", "gif", "bmp"],
              "mode": "once"
            },
            "other": { "extensions": [], "mode": "metadata_only" }
          },
          "activity_only": { "model_passes": 0 }
        }"#;
        let parsed = parse_supported_list(raw).unwrap();
        assert!(parsed.from_journal);
        assert_eq!(parsed.ruleset_version, 8);
        assert_eq!(parsed.max_content_bytes, 67_108_864);
        assert_eq!(parsed.max_note_bytes, 4_194_304);
        assert_eq!(parsed.document_revision_cooldown_ms, 3_600_000);
        assert!(parsed.note_extensions.contains("log"));
        assert!(parsed.document_extensions.contains("pdf"));
        assert!(!parsed.document_extensions.contains("docx"));
        assert!(parsed.transcript_extensions.contains("vtt"));
        assert!(parsed.convertible_image_extensions.contains("heic"));
    }

    #[test]
    fn parses_protocol_v3_facets_and_estimate() {
        let facets_raw = br##"{
          "facets": [
            { "name": "work", "title": "Work", "color": "#2f6fdd" },
            { "name": "personal", "title": "Personal", "color": "#2f6fdd" }
          ]
        }"##;
        let facets = parse_facets(facets_raw).unwrap();
        assert_eq!(facets.len(), 2);
        assert_eq!(facets[0].name, "personal");
        assert_eq!(facets[1].name, "work");

        let est_raw = br#"{
          "items": 2,
          "content_items": 1,
          "activity_only_items": 1,
          "already_in_journal": 3,
          "segments": 2,
          "content_segments": 1,
          "activity_only_segments": 1,
          "days": 2,
          "thoughts": 1,
          "backfill_paused": false
        }"#;
        let est = parse_estimate(est_raw).unwrap();
        assert!(est.from_journal);
        assert_eq!(est.segments, 2);
        assert_eq!(est.days, 2);
        assert_eq!(est.thoughts, 1);
        assert_eq!(est.already_in_journal, 3);
    }

    #[test]
    fn maps_folder_answers_table_outcomes() {
        for reason in ["duplicate", "folder_invalid"] {
            assert_eq!(
                outcome_for(&FolderDeliveryReply {
                    http_status: 400,
                    status: None,
                    reason_code: Some(reason.into()),
                    refused_ids: vec!["one".into()],
                    metadata_ack: None,
                }),
                DeliveryOutcome::Hold
            );
        }
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 200,
                status: Some("ok".into()),
                reason_code: None,
                refused_ids: vec![],
                metadata_ack: None,
            }),
            DeliveryOutcome::Delivered
        );
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 200,
                status: Some("ok".into()),
                reason_code: None,
                refused_ids: vec!["bad.pdf".into()],
                metadata_ack: None,
            }),
            DeliveryOutcome::DeliveredWithRefusedContent(vec!["bad.pdf".into()])
        );
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 400,
                status: Some("rejected".into()),
                reason_code: Some("folder_file_invalid".into()),
                refused_ids: vec!["bad.pdf".into()],
                metadata_ack: None,
            }),
            DeliveryOutcome::AllFilesRefused(vec!["bad.pdf".into()])
        );
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 400,
                status: Some("rejected".into()),
                reason_code: Some("folder_ahead".into()),
                refused_ids: vec![],
                metadata_ack: None,
            }),
            DeliveryOutcome::Hold
        );
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 503,
                status: None,
                reason_code: Some("journal_read_failed".into()),
                refused_ids: vec![],
                metadata_ack: None,
            }),
            DeliveryOutcome::Hold
        );
        assert_eq!(
            outcome_for(&FolderDeliveryReply {
                http_status: 400,
                status: Some("rejected".into()),
                reason_code: Some("folder_invalid".into()),
                refused_ids: vec![],
                metadata_ack: None,
            }),
            DeliveryOutcome::InvalidPermanent
        );
    }

    #[test]
    fn photo_upload_and_route_classification_enforce_strict_receipt_and_window_rules() {
        let submitted = MetaPhotoUpload {
            v: 1,
            asset_id: "cand-1".to_owned(),
            cloud_id: None,
            collection: solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                device_cid: "dev-1".to_owned(),
                folder_id: "fld-1".to_owned(),
            },
            wanted_revision: "wrev-1".to_owned(),
            delivery_mode: solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512,
            rendition_kind: solstone_folder_sync::photo_contract::RenditionKind::Preview,
            sender_original_sha256: None,
            submitter_local_id: Some("cand-1".to_owned()),
            rendition: None,
        };
        let valid_ack = serde_json::json!({
            "status": "ok",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-1",
                "rendition": {
                    "rendition_kind": "preview"
                },
                "client_class": "delivered"
            }
        });
        assert!(matches!(
            classify_photo_upload_response(
                200,
                &serde_json::to_vec(&valid_ack).unwrap(),
                &submitted
            ),
            PhotoUploadOutcome::Receipt(ack) if ack.candidate_id == "cand-1"
        ));

        // Swapped candidate_id / wanted_revision / collection MUST HOLD and never release.
        let swapped_candidate = serde_json::json!({
            "status": "ok",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "candidate_id": "cand-2",
                "wanted_revision": "wrev-1",
                "rendition": { "rendition_kind": "preview" },
                "client_class": "delivered"
            }
        });
        assert_eq!(
            classify_photo_upload_response(
                200,
                &serde_json::to_vec(&swapped_candidate).unwrap(),
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(200),
                reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
            }
        );

        let wrong_revision = serde_json::json!({
            "status": "ok",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-other",
                "rendition": { "rendition_kind": "preview" },
                "client_class": "delivered"
            }
        });
        assert_eq!(
            classify_photo_upload_response(
                200,
                &serde_json::to_vec(&wrong_revision).unwrap(),
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(200),
                reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
            }
        );

        let wrong_collection = serde_json::json!({
            "status": "ok",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-other"
                },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-1",
                "rendition": { "rendition_kind": "preview" },
                "client_class": "delivered"
            }
        });
        assert_eq!(
            classify_photo_upload_response(
                200,
                &serde_json::to_vec(&wrong_collection).unwrap(),
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(200),
                reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
            }
        );

        // Duplicate receipt carrying canonical Original rendition metadata is accepted and preserved.
        let dup_canonical = serde_json::json!({
            "status": "duplicate",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-1",
                "rendition": {
                    "rendition_kind": "original",
                    "revision": "rev-canonical-orig"
                },
                "client_class": "delivered"
            }
        });
        match classify_photo_upload_response(
            200,
            &serde_json::to_vec(&dup_canonical).unwrap(),
            &submitted,
        ) {
            PhotoUploadOutcome::Receipt(ack) => {
                assert_eq!(ack.candidate_id, "cand-1");
                assert_eq!(
                    ack.rendition.rendition_kind,
                    solstone_folder_sync::photo_contract::RenditionKind::Original
                );
                assert_eq!(
                    ack.rendition.revision.as_deref(),
                    Some("rev-canonical-orig")
                );
            }
            other => {
                panic!("expected duplicate Receipt preserving canonical rendition, got {other:?}")
            }
        }

        // 200 carrying metadata_ack instead of pixel_receipt_ack MUST HOLD.
        let metadata_only = serde_json::json!({
            "status": "ok",
            "metadata_ack": {
                "ack_kind": "metadata_activity",
                "releases_pending_pixels": false,
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "segment": {
                    "day": "20260715",
                    "stream": "folder",
                    "segment": "120000_300"
                },
                "events_accepted": 1,
                "pending_pixels_remaining": 1
            }
        });
        assert!(matches!(
            classify_photo_upload_response(
                200,
                &serde_json::to_vec(&metadata_only).unwrap(),
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(200),
                ..
            }
        ));
        assert!(parse_optional_metadata_ack(metadata_only.get("metadata_ack")).is_some());

        assert_eq!(
            classify_photo_upload_response(
                409,
                br#"{"reason_code":"photo_not_wanted"}"#,
                &submitted
            ),
            PhotoUploadOutcome::NotWanted {
                reason_code: Some("photo_not_wanted".into()),
            }
        );
        assert!(matches!(
            classify_photo_upload_response(
                409,
                br#"{"reason_code":"journal_write_failed"}"#,
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(409),
                ..
            }
        ));
        assert_eq!(
            classify_photo_upload_response(403, br#"{}"#, &submitted),
            PhotoUploadOutcome::Forbidden
        );
        assert!(matches!(
            classify_photo_upload_response(400, br#"{"reason_code":"photo_invalid"}"#, &submitted),
            PhotoUploadOutcome::Attention {
                status_code: Some(400),
                ..
            }
        ));

        // Route decoding: 403/404/409 restart/423 busy/503 transient.
        assert_eq!(
            decode_photo_route_response::<serde_json::Value>(403, b"{}"),
            PhotoRouteOutcome::Forbidden
        );
        assert_eq!(
            decode_photo_route_response::<serde_json::Value>(404, b"{}"),
            PhotoRouteOutcome::Disabled
        );
        assert_eq!(
            decode_photo_route_response::<serde_json::Value>(
                409,
                br#"{"reason_code":"photos_scan_restart"}"#
            ),
            PhotoRouteOutcome::ScanRestart
        );
        assert_eq!(
            decode_photo_route_response::<serde_json::Value>(423, b"{}"),
            PhotoRouteOutcome::ScanBusy
        );
        assert_eq!(
            decode_photo_route_response::<serde_json::Value>(503, b"{}"),
            PhotoRouteOutcome::Transient
        );

        // Capture-day window derivation preserves offset wall-clock day/time and falls back to UTC.
        assert_eq!(
            photo_envelope_window(Some("2026-07-15T23:45:12-07:00"), 0),
            ("20260715".to_owned(), "234512_1".to_owned())
        );
        assert_eq!(
            photo_envelope_window(Some("2026-07-16T01:02:03Z"), 0),
            ("20260716".to_owned(), "010203_1".to_owned())
        );
        assert_eq!(
            photo_envelope_window(None, 1_784_116_800_000),
            ("20260715".to_owned(), "120000_1".to_owned())
        );

        // Valid metadata_ack parses cleanly; malformed or releases_pending_pixels=true degrades to None.
        assert!(
            parse_optional_metadata_ack(Some(&serde_json::json!({
                "ack_kind": "metadata_activity",
                "releases_pending_pixels": false,
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "segment": {
                    "day": "20260715",
                    "stream": "folder",
                    "segment": "120000_300"
                },
                "events_accepted": 1,
                "pending_pixels_remaining": 1
            })))
            .is_some()
        );
        assert!(
            parse_optional_metadata_ack(Some(&serde_json::json!({
                "ack_kind": "metadata_activity",
                "releases_pending_pixels": true,
                "collection": {
                    "kind": "folder",
                    "device_cid": "dev-1",
                    "folder_id": "fld-1"
                },
                "segment": {
                    "day": "20260715",
                    "stream": "folder",
                    "segment": "120000_300"
                },
                "events_accepted": 1,
                "pending_pixels_remaining": 0
            })))
            .is_none()
        );
    }
}
