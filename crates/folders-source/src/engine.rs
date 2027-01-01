// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Stateful multi-folder engine: recursive complete-listing walks, sorting,
//! five-minute windows, note net-edit tracking, one-hour document revision
//! cool-down, rename matching (NTFS file ID + content hash), delete-before-send,
//! pause-without-skipping, protocol-v3 staging, and pairing-safe durable state
//! (`folders/ledger.json`).
//!
//! Zero journal identity is stored in `ledger.json`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use observer_pl::ingest::{FilePart, FolderMeta};
use screenshots_source::Span;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use solstone_folder_sync::files::{ListingError, settled, sha256_hex, visit_directory};
use solstone_folder_sync::photo_contract::{
    CollectionWantedItem, FolderInterpretation, FolderPhotoConfigureRequest,
    FolderPhotoScanBatchRequest, FolderPhotoScanChangesRequest, FolderPhotoScanFinishRequest,
    FolderPhotoScanStartRequest, FolderPhotoStatusRequest, MetadataAck, PhotoCollectionRef,
    PhotoCollectionStatus, PixelReceiptAck, RangeSpec, WantedNonCopyStatus,
};
use solstone_folder_sync::photo_metadata::{
    SUPPORTED_STILL_EXTENSIONS, is_photo_library_package_dir,
};
use solstone_folder_sync::photo_sync::{
    PHOTO_STATUS_REFRESH_INTERVAL_MS, PhotoEdge, PhotoFolderState, PhotoIoCounters,
    PhotoMetadataProbeRequest, PhotoMetadataProbeResult, PreOptInEntry, WalkedPhotoFile,
};
use solstone_folder_sync::software_packages::{
    ImmediateDirClass, classify_immediate_dir, detect_tree_packages, is_silent_cache_dir_name,
    merge_package_prefixes, path_in_prefix_ci, path_under_prefixes_ci,
};

use crate::classify::{
    OverlapOutcome, classify_file_for_photo_path, could_be_content_for_photo_path, detect_overlap,
    expected_cloud_kind, folder_label, folder_name, is_junk_entry, is_partial_download,
    join_rel_path, normalize_path, paths_equal, strip_verbatim_prefix, symlink_stays_inside,
};
use crate::platform::{
    EntryReparseKind, FolderPlatform, PlatformPhotoEdge, file_id_to_inode, lasting_file_id_to_inode,
};
use crate::stamp::{Stamp, Window};
use crate::types::{
    ActivityVerb, BackfillEstimate, CloudDownloadPauseReason, CloudFetchOutcome,
    CloudReleaseOutcome, DeliveryMode, EstimateItem, FacetOption, FacetsAvailability, FileKind,
    FolderAttention, FolderDeclaration, FolderDeclaredState, FolderKinds, FolderMode,
    FolderSummary, FoldersDocument, MAX_CONTENT_BYTES, OverlapTarget, PathCheckResult,
    PlatformMetadata, PreviewSummary, SupportedList, TEXT_SAMPLE_LIMIT,
};
use crate::zone_identifier::{extension_lower, guess_mime, origin_domain, system_time_ms};

const LEDGER_FILE: &str = "ledger.json";
/// There while a journal was paired and the saved list doesn't have it yet.
const SETUP_OWED_FILE: &str = "setup-owed";
const PHOTOS_STATE_DIR: &str = "photos";
/// Checkpoint interval for persisting `Inventory::through`-only advances on idle walks.
pub const INVENTORY_THROUGH_CHECKPOINT_MS: i64 = 15 * 60 * 1_000;

/// Minimal snapshot of queued wanted photo items for off-lock preparation.
#[derive(Clone, Debug)]
pub struct WantedPrepBatch {
    pub root: PathBuf,
    pub allow_remote: bool,
    pub folder_healthy: bool,
    pub items: Vec<(CollectionWantedItem, PhotoFolderState)>,
}

/// Structural fingerprint of an [`solstone_folder_sync::arrival::Inventory`]
/// separating its top-level `through` timestamp from all structural fields
/// (`skipped`, `settling`, `outside`, and whether `through` is `Some`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InventoryFingerprint {
    pub(crate) through: Option<i64>,
    pub(crate) structural_digest: [u8; 32],
}

#[derive(Debug)]
struct InspectErr;

impl fmt::Display for InspectErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("inventory inspection failed")
    }
}

impl std::error::Error for InspectErr {}

impl serde::ser::Error for InspectErr {
    fn custom<T: fmt::Display>(_msg: T) -> Self {
        Self
    }
}

struct OptionI64Extractor {
    value: Option<i64>,
    in_some: bool,
}

impl serde::Serializer for &mut OptionI64Extractor {
    type Ok = ();
    type Error = InspectErr;
    type SerializeSeq = serde::ser::Impossible<(), InspectErr>;
    type SerializeTuple = serde::ser::Impossible<(), InspectErr>;
    type SerializeTupleStruct = serde::ser::Impossible<(), InspectErr>;
    type SerializeTupleVariant = serde::ser::Impossible<(), InspectErr>;
    type SerializeMap = serde::ser::Impossible<(), InspectErr>;
    type SerializeStruct = serde::ser::Impossible<(), InspectErr>;
    type SerializeStructVariant = serde::ser::Impossible<(), InspectErr>;

    fn serialize_none(self) -> Result<(), InspectErr> {
        if self.in_some {
            return Err(InspectErr);
        }
        self.value = None;
        Ok(())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), InspectErr> {
        if self.in_some {
            return Err(InspectErr);
        }
        self.in_some = true;
        value.serialize(&mut *self)
    }

    fn serialize_i64(self, v: i64) -> Result<(), InspectErr> {
        if !self.in_some {
            return Err(InspectErr);
        }
        self.value = Some(v);
        Ok(())
    }

    fn serialize_bool(self, _: bool) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_i8(self, _: i8) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_i16(self, _: i16) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_i32(self, _: i32) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_u8(self, _: u8) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_u16(self, _: u16) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_u32(self, _: u32) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_u64(self, _: u64) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_f32(self, _: f32) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_f64(self, _: f64) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_char(self, _: char) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_str(self, _: &str) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_unit(self) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
    ) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: &T,
    ) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), InspectErr> {
        Err(InspectErr)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, InspectErr> {
        Err(InspectErr)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, InspectErr> {
        Err(InspectErr)
    }
}

struct InventoryHasher {
    hasher: Sha256,
    depth: usize,
    saw_through: bool,
    through: Option<i64>,
}

impl InventoryHasher {
    fn new() -> Self {
        Self {
            hasher: Sha256::new(),
            depth: 0,
            saw_through: false,
            through: None,
        }
    }

    fn feed_tag_bytes(&mut self, tag: u8, bytes: &[u8]) {
        self.hasher.update([tag]);
        self.hasher.update((bytes.len() as u64).to_le_bytes());
        self.hasher.update(bytes);
    }
}

struct InventoryCompound<'a> {
    parent: &'a mut InventoryHasher,
    end_tag: u8,
}

impl serde::ser::SerializeSeq for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"E");
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeTuple for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"T");
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeTupleStruct for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"P");
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeTupleVariant for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"Q");
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeMap for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"K");
        key.serialize(&mut *self.parent)
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), InspectErr> {
        self.parent.hasher.update(b"V");
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeStruct for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), InspectErr> {
        self.parent.feed_tag_bytes(b'F', key.as_bytes());
        if self.parent.depth == 1 && key == "through" {
            if self.parent.saw_through {
                return Err(InspectErr);
            }
            let mut ext = OptionI64Extractor {
                value: None,
                in_some: false,
            };
            value.serialize(&mut ext)?;
            self.parent.saw_through = true;
            self.parent.through = ext.value;
            self.parent
                .hasher
                .update([if ext.value.is_some() { b'1' } else { b'0' }]);
            return Ok(());
        }
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl serde::ser::SerializeStructVariant for InventoryCompound<'_> {
    type Ok = ();
    type Error = InspectErr;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), InspectErr> {
        self.parent.feed_tag_bytes(b'F', key.as_bytes());
        value.serialize(&mut *self.parent)
    }

    fn end(self) -> Result<(), InspectErr> {
        self.parent.depth -= 1;
        self.parent.hasher.update([self.end_tag]);
        Ok(())
    }
}

impl<'a> serde::Serializer for &'a mut InventoryHasher {
    type Ok = ();
    type Error = InspectErr;
    type SerializeSeq = InventoryCompound<'a>;
    type SerializeTuple = InventoryCompound<'a>;
    type SerializeTupleStruct = InventoryCompound<'a>;
    type SerializeTupleVariant = InventoryCompound<'a>;
    type SerializeMap = InventoryCompound<'a>;
    type SerializeStruct = InventoryCompound<'a>;
    type SerializeStructVariant = InventoryCompound<'a>;

    fn serialize_bool(self, v: bool) -> Result<(), InspectErr> {
        self.hasher.update([b'b', u8::from(v)]);
        Ok(())
    }

    fn serialize_i8(self, v: i8) -> Result<(), InspectErr> {
        self.hasher.update([b'1', v as u8]);
        Ok(())
    }

    fn serialize_i16(self, v: i16) -> Result<(), InspectErr> {
        self.hasher.update(b"2");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_i32(self, v: i32) -> Result<(), InspectErr> {
        self.hasher.update(b"3");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_i64(self, v: i64) -> Result<(), InspectErr> {
        self.hasher.update(b"4");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<(), InspectErr> {
        self.hasher.update([b'5', v]);
        Ok(())
    }

    fn serialize_u16(self, v: u16) -> Result<(), InspectErr> {
        self.hasher.update(b"6");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_u32(self, v: u32) -> Result<(), InspectErr> {
        self.hasher.update(b"7");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_u64(self, v: u64) -> Result<(), InspectErr> {
        self.hasher.update(b"8");
        self.hasher.update(v.to_le_bytes());
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<(), InspectErr> {
        self.hasher.update(b"f");
        self.hasher.update(v.to_bits().to_le_bytes());
        Ok(())
    }

    fn serialize_f64(self, v: f64) -> Result<(), InspectErr> {
        self.hasher.update(b"d");
        self.hasher.update(v.to_bits().to_le_bytes());
        Ok(())
    }

    fn serialize_char(self, v: char) -> Result<(), InspectErr> {
        self.hasher.update(b"c");
        self.hasher.update((v as u32).to_le_bytes());
        Ok(())
    }

    fn serialize_str(self, v: &str) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b's', v.as_bytes());
        Ok(())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b'y', v);
        Ok(())
    }

    fn serialize_none(self) -> Result<(), InspectErr> {
        self.hasher.update(b"N");
        Ok(())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), InspectErr> {
        self.hasher.update(b"O");
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), InspectErr> {
        self.hasher.update(b"U");
        Ok(())
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b'u', name.as_bytes());
        Ok(())
    }

    fn serialize_unit_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
    ) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b'v', name.as_bytes());
        self.hasher.update(variant_index.to_le_bytes());
        self.feed_tag_bytes(b'w', variant.as_bytes());
        Ok(())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b'n', name.as_bytes());
        self.depth += 1;
        let res = value.serialize(&mut *self);
        self.depth -= 1;
        res
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), InspectErr> {
        self.feed_tag_bytes(b'm', name.as_bytes());
        self.hasher.update(variant_index.to_le_bytes());
        self.feed_tag_bytes(b'w', variant.as_bytes());
        self.depth += 1;
        let res = value.serialize(&mut *self);
        self.depth -= 1;
        res
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, InspectErr> {
        self.hasher.update(b"[");
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b']',
        })
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, InspectErr> {
        self.hasher.update(b"(");
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b')',
        })
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, InspectErr> {
        self.feed_tag_bytes(b'(', name.as_bytes());
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b')',
        })
    }

    fn serialize_tuple_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, InspectErr> {
        self.feed_tag_bytes(b'(', name.as_bytes());
        self.hasher.update(variant_index.to_le_bytes());
        self.feed_tag_bytes(b'w', variant.as_bytes());
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b')',
        })
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, InspectErr> {
        self.hasher.update(b"{");
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b'}',
        })
    }

    fn serialize_struct(
        self,
        name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, InspectErr> {
        self.feed_tag_bytes(b'R', name.as_bytes());
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b'r',
        })
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, InspectErr> {
        self.feed_tag_bytes(b'R', name.as_bytes());
        self.hasher.update(variant_index.to_le_bytes());
        self.feed_tag_bytes(b'w', variant.as_bytes());
        self.depth += 1;
        Ok(InventoryCompound {
            parent: self,
            end_tag: b'r',
        })
    }
}

pub(crate) fn inspect_inventory_value<T: Serialize>(value: &T) -> Result<InventoryFingerprint, ()> {
    let mut hasher = InventoryHasher::new();
    value.serialize(&mut hasher).map_err(|_| ())?;
    if !hasher.saw_through {
        return Err(());
    }
    let digest: [u8; 32] = hasher.hasher.finalize().into();
    Ok(InventoryFingerprint {
        through: hasher.through,
        structural_digest: digest,
    })
}

pub(crate) fn inspect_inventory(
    inv: &solstone_folder_sync::arrival::Inventory,
) -> Result<InventoryFingerprint, ()> {
    inspect_inventory_value(inv)
}
const LEDGER_VERSION: u32 = 1;
const LEFT_NAMES_KEPT: usize = 10_000;
/// A file time that has the next look read the file, in case it has other bytes now.
const READ_AGAIN: i128 = 0;
const SETTLE_MS: i64 = 2_000;
const PHOTO_SCAN_BUSY_BACKOFF_MS: i64 = 15_000;

/// Maximum online-only cloud files downloaded in one check pass.
pub const CLOUD_MAX_FILES_PER_CHECK: usize = 16;
/// Wall-clock budget across all cloud downloads in one check pass.
pub const CLOUD_CHECK_BUDGET: Duration = Duration::from_secs(20);
/// Per-file timeout when asking the cloud sync provider to download a file.
pub const CLOUD_PER_FILE_TIMEOUT: Duration = Duration::from_secs(30);
/// Backoff after a failed cloud download before retrying other files.
pub const CLOUD_FAILURE_BACKOFF_MS: i64 = 2 * 60 * 1_000;
/// Set-aside duration for one failing cloud file so it cannot stall the rest.
pub const CLOUD_FILE_SET_ASIDE_MS: i64 = 30 * 60 * 1_000;
/// Retry cooldown when a cloud-downloaded file cannot be released yet because
/// another process holds it open or the sync provider is busy.
pub const CLOUD_RELEASE_RETRY_MS: i64 = 5 * 60 * 1_000;
/// Maximum transient-busy release retries before leaving the local copy alone.
pub const CLOUD_RELEASE_MAX_RETRIES: u32 = 24;
/// Maximum queued cloud releases processed in one off-lock worker pass.
pub const CLOUD_RELEASE_MAX_PER_PASS: usize = 16;

const RETRY_MS: [i64; 4] = [30_000, 120_000, 600_000, 1_800_000];
/// Maximum companion content files per protocol-v3 folder segment upload
/// (64 files total including the activity JSONL).
pub const MAX_UPLOAD_CONTENT_PARTS: usize = 63;
/// Maximum preview items sent to `POST /app/devices/ingest/folder/estimate`.
pub const MAX_ESTIMATE_ITEMS: usize = 50_000;

/// Callback notified with `(event_ids, event_unix_secs)` when folder items are taken in.
pub type IntakeHook = Arc<dyn Fn(&[String], i64) + Send + Sync>;

/// One event inside a ready five-minute folder segment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PendingEvent {
    pub id: String,
    pub rel_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    pub verb: ActivityVerb,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub already_there: Option<bool>,
    pub kind: FileKind,
    pub delivery: DeliveryMode,
    pub event_ms: i64,
    #[serde(default)]
    pub observed_ms: i64,
    pub offset_s: i32,
    pub window: Window,
    pub window_end_ms: i64,
    pub metadata: PlatformMetadata,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    /// Text saved with the change, including a note later recognized as a document or transcript.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_payload: Option<String>,
    #[serde(default)]
    pub note_is_diff: bool,
    #[serde(default)]
    pub is_revision: bool,
    #[serde(default)]
    pub backfill: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<i64>,
    #[serde(default)]
    pub content_refused: bool,
    #[serde(default)]
    pub tries: u32,
}

/// Durable per-file record held per configured folder.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TrackedFile {
    pub rel_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    pub size_bytes: u64,
    pub mtime_ns: i128,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    pub kind: FileKind,
    pub delivery: DeliveryMode,
    /// True once the journal acknowledged this file (so a later local deletion
    /// emits `removed` rather than silently dropping).
    #[serde(default)]
    pub delivered_to_journal: bool,
    /// True when the file existed before `span_from_ms` and was intentionally
    /// excluded by the owner's range choice.
    #[serde(default)]
    pub excluded_before_span: bool,
    /// True when this previously delivered file lives beneath an excluded
    /// software package while `include_software_packages` is off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub excluded_software_package: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sent_hash: Option<String>,
    /// Baseline note text last sent/acknowledged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_note_text: Option<String>,
    /// The time of the last note change the journal acknowledged. It ignores a
    /// change older than the one it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_note_ms: Option<i64>,
    /// When an already-delivered document or transcript was last saved with a
    /// new hash, waiting for the one-hour cool-down before emitting a revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_revision_save_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_revision_hash: Option<String>,
    /// True only when THIS app triggered the cloud download for this file's
    /// local copy, so it may be released once the journal acknowledges it.
    #[serde(default)]
    pub fetched_from_cloud: bool,
}

impl TrackedFile {
    /// Lists saved before `last_note_ms` have only the file time that was sent.
    fn fill_last_note_ms(&mut self) {
        if self.kind == FileKind::Note && self.delivered_to_journal && self.last_note_ms.is_none() {
            self.last_note_ms = i64::try_from(self.mtime_ns / 1_000_000).ok();
        }
    }
}

/// One cloud file whose download THIS app triggered, pinned to its exact
/// size and modification time so a later owner open/edit never inherits release ownership.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CloudRequestedFile {
    pub rel_path: String,
    pub size_bytes: u64,
    pub mtime_ns: i128,
}

/// One app-downloaded cloud file queued for off-lock release after the engine
/// no longer needs its local copy.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PendingCloudRelease {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_inode: Option<(u64, u64)>,
    pub rel_path: String,
    pub size_bytes: u64,
    pub mtime_ns: i128,
    #[serde(default)]
    pub retry_after_ms: i64,
    #[serde(default)]
    pub attempts: u32,
}

/// One off-lock cloud release job handed from `Engine` to the worker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CloudReleaseJob {
    pub photo_inode: Option<(u64, u64)>,
    pub folder_id: String,
    pub root: PathBuf,
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub expected_size: u64,
    pub expected_mtime_ns: i128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingPhotoWalk {
    all_walked: Vec<WalkedPhotoFile>,
    photo_walked: Vec<WalkedPhotoFile>,
    complete_listing: bool,
    mounts: BTreeSet<String>,
    mounts_out: BTreeSet<String>,
    software_choice_epoch: u64,
}

impl PendingPhotoWalk {
    fn of(walk: &WalkOutcome, software_choice_epoch: u64) -> Self {
        let (all_walked, photo_walked) = walked_to_photo_files(&walk.files, &walk.mounts);
        let mut blocked = walk.mounts_out.clone();
        blocked.extend(walk.unreachable_prefixes.iter().cloned());
        Self {
            all_walked,
            photo_walked,
            complete_listing: walk.complete,
            mounts: walk.mounts.clone(),
            mounts_out: blocked,
            software_choice_epoch,
        }
    }

    /// Follow the held-out photos when the journal isn't asked about new ones.
    fn follow_held_out(&self, state: &mut PhotoFolderState) -> bool {
        let is_whole = self.complete_listing && self.mounts_out.is_empty();
        state.follow_held_out(&self.all_walked, is_whole.then_some(&self.mounts))
    }
}

/// Off-lock local photo metadata probe plan produced by `Engine::take_pending_photo_probes`.
#[derive(Clone, Debug)]
pub struct PendingPhotoProbePlan {
    pub folder_id: String,
    pub root: PathBuf,
    pub all_walked: Vec<WalkedPhotoFile>,
    pub photo_walked: Vec<WalkedPhotoFile>,
    pub complete_listing: bool,
    pub mounts: BTreeSet<String>,
    pub mounts_out: BTreeSet<String>,
    pub probes: Vec<PhotoMetadataProbeRequest>,
    pub(crate) software_choice_epoch: u64,
}

/// Durable record for one configured folder.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FolderRecord {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub label: String,
    pub mode: FolderMode,
    #[serde(default)]
    pub returning: bool,
    #[serde(default)]
    held_paused: bool,
    #[serde(default)]
    pub kinds: FolderKinds,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<FacetOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<OverlapTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_from_ms: Option<i64>,
    #[serde(default)]
    pub folder_seen: bool,
    #[serde(default)]
    pub inventory: solstone_folder_sync::arrival::Inventory,
    /// Owner's opt-in to download online-only cloud files from this folder.
    /// Off by default.
    #[serde(default)]
    pub downloads_from_cloud: bool,
    /// Owner's opt-in to bring in software packages (toolkits, libraries,
    /// build output) from this folder. Omitted on disk while off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_software_packages: Option<bool>,
    /// Owner-visible forward-slash relative paths of left-out software
    /// packages from the last look while `include_software_packages` is off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_packages: Vec<String>,
    /// Silent caches (`__pycache__`) and empty excluded packages from the
    /// last look while `include_software_packages` is off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent_excluded_packages: Vec<String>,
    /// Previously excluded package prefixes awaiting their first complete
    /// subtree listing after `include_software_packages` flipped on.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub software_span_prefixes: BTreeSet<String>,
    /// Files whose cloud download this app triggered and has not yet absorbed
    /// into `files` (persisted so crashes never orphan local copies).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cloud_requested: Vec<CloudRequestedFile>,
    /// App-downloaded files ready to be released off the engine lock.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_cloud_releases: Vec<PendingCloudRelease>,
    /// Consumed bytes still awaiting removal. A failed unlink must not re-arm a release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) absorbed_photo_downloads: Option<String>,
    #[serde(skip)]
    photo_downloads_waiting: bool,
    #[serde(default)]
    pub files: BTreeMap<String, TrackedFile>,
    #[serde(default)]
    pub pending: Vec<PendingEvent>,
    #[serde(default)]
    pub backfill_total: u64,
    #[serde(default)]
    pub backfill_done: u64,
    #[serde(default)]
    pub items_taken_in: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_taken_in_ms: Option<i64>,
    #[serde(default)]
    pub fallback_to_details: u64,
    /// Relative paths whose content or event was permanently refused by the journal.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub refused_files: BTreeSet<String>,
    /// Owner opt-in to the shared folder-photo selection path. Omitted on disk
    /// for pre-existing legacy folders until opted in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_path_opted_in: Option<bool>,
    /// Owner-chosen interpretation for shared folder photo selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_interpretation: Option<FolderInterpretation>,
    /// Prospective originals retention choice. Defaults to off (`None`) and is
    /// omitted from disk unless explicitly turned on (`Some(true)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_originals: Option<bool>,
    /// Whether the owner explicitly opted into historical photo selection for
    /// this folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_history_opted_in: Option<bool>,
    /// When a note or document last left a name, for the names the journal has seen
    /// one leave. It skips a change with a time it has already had.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left_names: BTreeMap<String, i64>,
    #[serde(skip)]
    pub attention: Option<FolderAttention>,
    #[serde(skip)]
    pub last_checked_ms: Option<i64>,
    #[serde(skip)]
    pub cant_read: u64,
    #[serde(skip)]
    pub preview: Option<PreviewSummary>,
    #[serde(skip)]
    pub is_cloud_folder: bool,
    #[serde(skip)]
    pub cloud_waiting: u64,
    #[serde(skip)]
    pub cloud_waiting_bytes: u64,
    #[serde(skip)]
    pub cloud_pause_reason: CloudDownloadPauseReason,
    #[serde(skip)]
    pub last_walk_complete: bool,
    #[serde(skip)]
    pub software_packages_rechecking: bool,
    #[serde(skip)]
    software_choice_epoch: u64,
    #[serde(skip)]
    pending_photo_walk: Option<PendingPhotoWalk>,
}

impl FolderRecord {
    // Confirmed changes follow a new pairing while the owner chooses its history.
    fn can_deliver_changes(&self) -> bool {
        self.attention.is_none()
            && (self.mode == FolderMode::On
                || (self.mode == FolderMode::SettingUp && !self.held_paused))
    }

    #[must_use]
    pub fn includes_software_packages(&self) -> bool {
        self.include_software_packages == Some(true)
    }

    #[must_use]
    pub fn uses_shared_photo_path(&self, journal_supports_folder_photos: bool) -> bool {
        journal_supports_folder_photos && self.photo_path_opted_in == Some(true)
    }

    #[must_use]
    pub fn interpretation(&self) -> FolderInterpretation {
        self.photo_interpretation
            .unwrap_or(FolderInterpretation::Mixed)
    }

    #[must_use]
    pub fn keeps_originals(&self) -> bool {
        self.keep_originals == Some(true)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
struct Ledger {
    v: u32,
    #[serde(default)]
    folders: Vec<FolderRecord>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pending_photo_turn_offs: BTreeSet<String>,
}

/// One staged five-minute segment ready to send to the journal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentDelivery {
    pub max_image_pixels: u64,
    pub max_content_bytes: u64,
    pub folder_id: String,
    pub folder_name: String,
    pub folder_root: PathBuf,
    pub facet: Option<String>,
    pub kinds: FolderKinds,
    pub window: Window,
    pub events: Vec<PendingEvent>,
    pub content_files: Vec<StagedContentFile>,
}

/// One content file included in a `SegmentDelivery`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedContentFile {
    pub event_id: String,
    pub rel_path: String,
    pub disk_path: PathBuf,
    pub kind: FileKind,
    pub content_hash: Option<String>,
    pub note_payload: Option<String>,
    pub note_is_diff: bool,
    pub is_revision: bool,
    pub needs_image_convert: bool,
}

/// Outcome of delivering one five-minute segment to the journal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeliveryOutcome {
    /// Segment accepted (`ok`, `duplicate`, `collision`, or `segment_removed`).
    Delivered,
    /// Segment accepted (`200 ok`), but the journal refused content for specific
    /// event IDs. Re-queues those events as details-only (`part: null`) and
    /// increments `fallback_to_details`.
    DeliveredWithRefusedContent(Vec<String>),
    /// Every item in the upload failed per-file validation (`400 folder_file_invalid`).
    /// Re-queues refused event IDs as details-only (`part: null`) and increments
    /// `fallback_to_details`.
    AllFilesRefused(Vec<String>),
    /// Permanent contract rejection (`400 folder_invalid`): drop malformed batch.
    InvalidPermanent,
    /// Transient failure, offline, `503 journal_read_failed`, or `400 folder_ahead`:
    /// retry with backoff.
    Hold,
}

/// Context of other configured sources used for overlap detection.
#[derive(Clone, Debug, Default)]
pub struct OverlapContext {
    pub obsidian: Option<(PathBuf, String)>,
    pub screenshots: Option<(PathBuf, String)>,
}

struct WalkedFile {
    rel_path: String,
    abs_path: PathBuf,
    file_id: Option<String>,
    size_bytes: u64,
    mtime_ns: i128,
    metadata: PlatformMetadata,
    is_screenshot: bool,
    is_placeholder: bool,
}

struct WalkOutcome {
    files: Vec<WalkedFile>,
    unreadable: u64,
    complete: bool,
    saw_cloud_entries: bool,
    /// Where other disks are mounted inside the folder and were listed.
    mounts: BTreeSet<String>,
    /// Where one is mounted and can't be reached now.
    mounts_out: BTreeSet<String>,
    /// Relative directory prefixes that failed to list or had per-entry errors.
    unreachable_prefixes: BTreeSet<String>,
    /// Owner-visible excluded software package prefixes.
    excluded_packages: Vec<String>,
    /// Silent excluded caches (`__pycache__`) and empty excluded packages.
    silent_excluded_packages: Vec<String>,
    /// Merged union of `excluded_packages` and `silent_excluded_packages`.
    retire_prefixes: Vec<String>,
}

/// Why the saved list of folders isn't in use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ListFault {
    /// It couldn't be read just now, and is read again at the next look.
    Unreadable,
    /// It is damaged or from a newer version. Only a folder the owner adds starts a new
    /// list, and this one is kept beside it.
    Unusable,
}

pub struct Engine {
    state_dir: PathBuf,
    platform: Arc<dyn FolderPlatform>,
    ledger: Ledger,
    /// While this is set nothing is taken in, sent, deleted or saved.
    list_fault: Option<ListFault>,
    /// The list has changes that couldn't be saved yet.
    unsaved: Cell<bool>,
    /// Folders whose photo state couldn't be saved yet.
    unsaved_photos: RefCell<BTreeSet<String>>,
    /// One of the unsaved changes is a choice the owner made.
    choice_unsaved: Cell<bool>,
    /// Adding a folder was refused because the saved list couldn't be read or replaced.
    add_refused: Cell<bool>,
    /// Folders whose photo state goes once the choice that lets go of it is saved.
    let_go: RefCell<BTreeSet<String>>,
    /// A journal was paired, and the saved list doesn't have it yet.
    setup_owed: Cell<bool>,
    supported: SupportedList,
    intake_hook: Option<IntakeHook>,
    cloud_fetch_paused_until_ms: i64,
    cloud_file_set_aside: HashMap<(String, String), i64>,
    journal_lists_folder_photos: Option<bool>,
    photo_states: HashMap<String, PhotoFolderState>,
    /// Folders whose photo state couldn't be read. Their photos wait until it is.
    unread_photos: BTreeSet<String>,
    photo_counters: Arc<PhotoIoCounters>,
    /// In-memory per-folder cache of local content-based screenshot probes
    /// (`rel_path -> (size_bytes, mtime_ns, has_content_marker)`). Populated
    /// only for confirmed-local (`!is_placeholder`) files and invalidated on
    /// size/mtime change, dehydration, disappearance, repoint, remove, or restart.
    local_screenshot_probes: HashMap<String, HashMap<String, (u64, i128, bool)>>,
    /// Last on-disk inventory fingerprint per folder ID, updated only when
    /// `write_ledger()` succeeds so idle `through`-only advances do not rewrite
    /// `ledger.json` every 5 seconds.
    persisted_inventory: RefCell<HashMap<String, Option<InventoryFingerprint>>>,
    /// True when at least one folder has an in-memory `inventory.through` newer
    /// than `ledger.json`, waiting for the checkpoint interval or clean shutdown.
    deferred_inventory_through: Cell<bool>,
}

impl Engine {
    pub fn open(state_dir: PathBuf, platform: Arc<dyn FolderPlatform>) -> Self {
        Self::open_with_counters(state_dir, platform, Arc::new(PhotoIoCounters::default()))
    }

    pub fn open_with_counters(
        state_dir: PathBuf,
        platform: Arc<dyn FolderPlatform>,
        photo_counters: Arc<PhotoIoCounters>,
    ) -> Self {
        let loaded = load_ledger(&state_dir);
        let list_fault = loaded.as_ref().err().copied();
        // Folders in a list that was set aside still own what is here.
        if let Ok((ledger, ListFile::Primary)) = &loaded
            && !has_list_set_aside(&state_dir)
        {
            sweep_orphan_photo_states(&state_dir, &ledger.folders);
        }
        let (mut ledger, file) = loaded.unwrap_or_else(|_| (empty_ledger(), ListFile::None));
        let backup = file == ListFile::Backup;
        let (photo_states, unread_photos) =
            load_photo_states(&state_dir, &ledger.folders, platform.now_ms());
        let mut ids = Vec::new();
        for folder in &mut ledger.folders {
            folder.is_cloud_folder = platform.is_cloud_folder(&folder.path);
            // A patch isn't a snapshot. Only the matching file can supply its bytes.
            for event in &mut folder.pending {
                if event.note_is_diff {
                    event.note_payload = None;
                    event.note_is_diff = false;
                }
            }
            drop_stale_documents(folder);
            date_after_removals(folder, &*platform);
            let photos = photo_states.get(&folder.id);
            let mut queue = std::mem::take(&mut folder.pending_cloud_releases);
            // Older selected photos shared the ordinary queue without an identity.
            // A backup alone cannot tell us whether the primary already claimed one.
            queue.retain_mut(|job| {
                if job.photo_inode.is_none() {
                    let tracked = folder.files.get(&job.rel_path);
                    if !is_still_photo_ext(extension_lower(Path::new(&job.rel_path)).as_deref())
                        || tracked
                            .is_some_and(|f| f.fetched_from_cloud || f.kind == FileKind::Screenshot)
                    {
                        return true;
                    }
                    job.photo_inode = legacy_photo_inode(folder, photos, &job.rel_path);
                }
                !backup
                    && job.photo_inode.is_some()
                    && crate::platform::validate_confined_rel_path(&job.rel_path).is_some()
            });
            folder.pending_cloud_releases = queue;
            ids.push(folder.id.clone());
        }
        let persisted_inventory: HashMap<String, Option<InventoryFingerprint>> = ledger
            .folders
            .iter()
            .map(|f| (f.id.clone(), inspect_inventory(&f.inventory).ok()))
            .collect();
        let mut engine = Self {
            state_dir,
            platform,
            ledger,
            list_fault,
            unsaved: Cell::new(false),
            unsaved_photos: RefCell::default(),
            choice_unsaved: Cell::new(false),
            add_refused: Cell::new(false),
            let_go: RefCell::default(),
            setup_owed: Cell::new(false),
            supported: SupportedList::default(),
            intake_hook: None,
            cloud_fetch_paused_until_ms: 0,
            cloud_file_set_aside: HashMap::new(),
            journal_lists_folder_photos: None,
            photo_states,
            unread_photos,
            photo_counters,
            local_screenshot_probes: HashMap::new(),
            persisted_inventory: RefCell::new(persisted_inventory),
            deferred_inventory_through: Cell::new(false),
        };
        for id in ids {
            engine.absorb_photo_cloud_requested_sidecar(&id);
        }
        if engine.list_fault.is_none() && engine.state_dir.join(SETUP_OWED_FILE).exists() {
            engine.restart_setup();
        }
        engine
    }

    #[must_use]
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    #[must_use]
    pub fn photo_counters(&self) -> Arc<PhotoIoCounters> {
        Arc::clone(&self.photo_counters)
    }

    #[must_use]
    pub fn journal_lists_folder_photos(&self) -> Option<bool> {
        self.journal_lists_folder_photos
    }

    #[must_use]
    fn shared_photo_path_active(&self, folder: &FolderRecord) -> bool {
        !self.unread_photos.contains(&folder.id)
            && folder.uses_shared_photo_path(self.journal_lists_folder_photos == Some(true))
    }

    /// An opted-in folder's photos wait here unread until the journal says whether it
    /// takes folder photos, because that decides how they may go. They wait too while
    /// what is saved about them can't be read.
    fn holds_photos(&self, folder: &FolderRecord) -> bool {
        folder.photo_path_opted_in == Some(true)
            && (self.journal_lists_folder_photos.is_none()
                || self.unread_photos.contains(&folder.id))
    }

    /// Read a folder's photo state again if it couldn't be read before. A new choice
    /// about the folder doesn't wait for it: what is still unreadable is moved aside.
    fn read_photos_again(&mut self, folder_id: &str, is_choice: bool) {
        if !self.unread_photos.contains(folder_id) {
            return;
        }
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return;
        };
        let now_ms = self.platform.now_ms();
        let state = match load_photo_state(&self.state_dir, folder, now_ms) {
            Ok(state) => state,
            Err(_) if is_choice => {
                if let Some(path) = photo_state_path(&self.state_dir, folder_id) {
                    set_photo_state_aside(&path);
                }
                Some(lost_photo_state(now_ms))
            }
            Err(_) => return,
        };
        self.unread_photos.remove(folder_id);
        if let Some(state) = state {
            self.photo_states.insert(folder_id.to_owned(), state);
        }
        // What waited meanwhile was queued without knowing how photos go.
        if self.journal_lists_folder_photos == Some(true)
            && folder.photo_path_opted_in == Some(true)
            && send_photo_details_only(folder)
        {
            let _ = self.save();
        }
    }

    /// Update whether the paired journal advertises `folder_photos`.
    /// Brand-new `SettingUp` folders auto-enable the shared photo path when
    /// `listed == Some(true)`; pre-existing folders stay legacy until the owner
    /// explicitly opts them in.
    pub fn set_journal_lists_folder_photos(&mut self, listed: Option<bool>) {
        self.journal_lists_folder_photos = listed;
        if listed == Some(true) {
            let mut changed = false;
            for folder in &mut self.ledger.folders {
                if folder.mode == FolderMode::SettingUp
                    && !folder.returning
                    && folder.photo_path_opted_in.is_none()
                {
                    folder.photo_path_opted_in = Some(true);
                    changed = true;
                }
                if folder.photo_path_opted_in == Some(true) {
                    changed |= send_photo_details_only(folder);
                }
            }
            if changed {
                let _ = self.save();
            }
        }
    }

    pub fn set_intake_hook(&mut self, hook: IntakeHook) {
        self.intake_hook = Some(hook);
    }

    pub fn set_supported_list(&mut self, supported: SupportedList) {
        if self.supported == supported {
            return;
        }
        let journal_photos = self.journal_lists_folder_photos == Some(true);
        let mut mutated = false;
        // Entries confirmed offline must obey the negotiated kinds before upload.
        for folder in &mut self.ledger.folders {
            let shared_photo_path = folder.uses_shared_photo_path(journal_photos);
            let folder_root = folder.path.clone();
            let mut look_again = BTreeSet::new();
            let mut dropped_for_release: Vec<String> = Vec::new();
            let pending_before = folder.pending.len();
            folder.pending.retain_mut(|ev| {
                let held = ev.note_payload.as_deref().filter(|_| !ev.note_is_diff);
                if ev.verb == ActivityVerb::Removed
                    || (ev.verb == ActivityVerb::Renamed && held.is_none())
                    || ev.content_refused
                {
                    return true;
                }
                let path = join_rel_path(&folder_root, &ev.rel_path);
                let ext = ev.metadata.extension.as_deref();
                let is_local = self.platform.path_present(&folder_root, &path, true);
                if !is_local {
                    // Online-only placeholder queued offline as MetadataOnly: if the
                    // negotiated rules now make it content-eligible (including newly
                    // negotiated document or transcript extensions), defer it to cloud.
                    // Never promote photos or non-screenshot image placeholders when
                    // the shared photo path is active.
                    if ev.delivery == DeliveryMode::MetadataOnly
                        && ev.kind == FileKind::Other
                        && could_be_content_for_photo_path(
                            ext,
                            ev.metadata.size_bytes,
                            ev.kind == FileKind::Screenshot,
                            folder.kinds,
                            &supported,
                            shared_photo_path,
                        )
                    {
                        look_again.insert(ev.rel_path.clone());
                        mutated = true;
                        return false;
                    }
                }
                let has_sample = needs_text_sample(ext, &supported)
                    && ev.metadata.size_bytes <= supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT);
                let disk = if held.is_none() && is_local && has_sample {
                    self.platform
                        .read_file(
                            &folder_root,
                            &path,
                            supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT),
                        )
                        .ok()
                } else {
                    None
                };
                let sample = held.map(str::as_bytes).or(disk.as_deref());
                // Text that can't be read just now waits as it is. If it may now be of a
                // kind that's switched off, or too large, the next look tells first.
                if held.is_none()
                    && (!is_local || (has_sample && sample.is_none()))
                    && ev.delivery == DeliveryMode::Content
                    && matches!(
                        ev.kind,
                        FileKind::Note | FileKind::Document | FileKind::Transcript
                    )
                {
                    let kinds = folder.kinds;
                    if kinds.notes
                        && kinds.documents
                        && kinds.transcripts
                        && ev.metadata.size_bytes <= supported.max_content_bytes
                    {
                        return true;
                    }
                    look_again.insert(ev.rel_path.clone());
                    mutated = true;
                    return false;
                }
                let (kind, delivery) = classify_file_for_photo_path(
                    ext,
                    ev.metadata.size_bytes,
                    ev.kind == FileKind::Screenshot,
                    sample,
                    folder.kinds,
                    &supported,
                    shared_photo_path,
                );
                // Older ledgers have no refusal marker. A known kind already
                // reduced to details never needs its bytes promoted on reconnect.
                let delivery = if ev.delivery == DeliveryMode::MetadataOnly
                    && ev.kind == kind
                    && kind != FileKind::Other
                    && delivery == DeliveryMode::Content
                {
                    DeliveryMode::MetadataOnly
                } else {
                    delivery
                };
                if delivery == DeliveryMode::Content && !is_local && held.is_none() {
                    look_again.insert(ev.rel_path.clone());
                    mutated = true;
                    return false;
                }
                if (kind != ev.kind && (held.is_none() || !is_text(kind)))
                    || delivery != DeliveryMode::Content
                {
                    if ev.note_payload.is_some() || ev.note_is_diff {
                        mutated = true;
                    }
                    ev.note_payload = None;
                    ev.note_is_diff = false;
                    if delivery != DeliveryMode::Content && ev.content_hash.is_some() {
                        ev.content_hash = None;
                        mutated = true;
                    }
                }
                if ev.kind != kind || ev.delivery != delivery {
                    ev.kind = kind;
                    ev.delivery = delivery;
                    mutated = true;
                }
                if let Some(tracked) = folder.files.get_mut(&ev.rel_path)
                    && tracked.pending_revision_save_ms.is_none()
                    && (tracked.kind != kind || tracked.delivery != delivery)
                {
                    tracked.kind = kind;
                    tracked.delivery = delivery;
                    mutated = true;
                }
                if delivery == DeliveryMode::Ignore {
                    dropped_for_release.push(ev.rel_path.clone());
                    mutated = true;
                    return false;
                }
                true
            });
            if folder.pending.len() != pending_before {
                mutated = true;
            }
            for rel in dropped_for_release {
                if !folder.pending.iter().any(|p| p.rel_path == rel)
                    && let Some(tracked) = folder.files.get(&rel)
                    && tracked.fetched_from_cloud
                {
                    let releases_before = folder.pending_cloud_releases.len();
                    queue_cloud_release(
                        &mut folder.pending_cloud_releases,
                        rel,
                        tracked.size_bytes,
                        tracked.mtime_ns,
                    );
                    if folder.pending_cloud_releases.len() != releases_before {
                        mutated = true;
                    }
                }
            }
            for rel in look_again {
                let Some(tracked) = folder.files.get_mut(&rel) else {
                    continue;
                };
                mutated = true;
                if tracked.fetched_from_cloud {
                    folder.cloud_requested.push(CloudRequestedFile {
                        rel_path: rel.clone(),
                        size_bytes: tracked.size_bytes,
                        mtime_ns: tracked.mtime_ns,
                    });
                }
                if tracked.delivered_to_journal {
                    // Compared with what the journal has.
                    tracked.mtime_ns = tracked.mtime_ns.wrapping_sub(1);
                    tracked.content_hash.clone_from(&tracked.last_sent_hash);
                } else {
                    folder.inventory.skipped(&rel);
                    folder.files.remove(&rel);
                }
            }
            // A later ignored edit can still have an earlier note waiting to go.
            let waiting: BTreeSet<_> = folder
                .pending
                .iter()
                .map(|ev| ev.rel_path.as_str())
                .collect();
            let files_before = folder.files.len();
            folder.files.retain(|rel, t| {
                let keep = t.delivery != DeliveryMode::Ignore
                    || t.delivered_to_journal
                    || t.excluded_before_span
                    || waiting.contains(rel.as_str());
                if !keep {
                    folder.inventory.skipped(rel);
                }
                keep
            });
            if folder.files.len() != files_before {
                mutated = true;
            }
        }
        self.supported = supported;
        if mutated {
            let _ = self.save();
        }
    }

    #[must_use]
    pub fn supported_list(&self) -> &SupportedList {
        &self.supported
    }

    #[must_use]
    pub fn folders(&self) -> &[FolderRecord] {
        &self.ledger.folders
    }

    /// Whether any folder is active or has drainable background work queued.
    /// `can_drain_photo_turn_offs` should be `true` only when paired to a
    /// journal that has not reported `folder_photos` as `NotListed`, so
    /// undrainable turn-offs cannot spin an otherwise idle worker forever.
    #[must_use]
    pub fn has_active_work(&self, can_drain_photo_turn_offs: bool) -> bool {
        if can_drain_photo_turn_offs && !self.ledger.pending_photo_turn_offs.is_empty() {
            return true;
        }
        self.ledger.folders.iter().any(|f| {
            f.mode != FolderMode::Off
                || !f.pending_cloud_releases.is_empty()
                || f.pending_photo_walk.is_some()
                || !f.pending.is_empty()
        })
    }

    #[must_use]
    pub fn platform(&self) -> &Arc<dyn FolderPlatform> {
        &self.platform
    }

    /// Save the list. What couldn't be saved is tried again at every look.
    fn save(&self) -> io::Result<()> {
        let saved = self.write_ledger();
        self.unsaved.set(saved.is_err());
        if saved.is_ok() {
            self.delete_what_was_let_go();
            if self.setup_owed.take() {
                let _ = fs::remove_file(self.state_dir.join(SETUP_OWED_FILE));
            }
            self.note_all_saved();
        }
        saved
    }

    fn write_ledger(&self) -> io::Result<()> {
        if self.list_fault.is_some() {
            return Err(io::Error::other("the saved list isn't in use"));
        }
        let bytes = serde_json::to_vec_pretty(&self.ledger)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        atomic_write_with_backup(&self.state_dir.join(LEDGER_FILE), &bytes)?;
        let next_persisted: HashMap<String, Option<InventoryFingerprint>> = self
            .ledger
            .folders
            .iter()
            .map(|f| (f.id.clone(), inspect_inventory(&f.inventory).ok()))
            .collect();
        *self.persisted_inventory.borrow_mut() = next_persisted;
        self.deferred_inventory_through.set(false);
        Ok(())
    }

    /// The owner is told of a choice that couldn't be saved until nothing is owed.
    fn note_all_saved(&self) {
        if self.list_fault.is_none()
            && !self.unsaved.get()
            && self.unsaved_photos.borrow().is_empty()
        {
            self.choice_unsaved.set(false);
        }
    }

    /// Save a choice the owner made. It counts from now on either way, and the owner is
    /// told while it isn't saved.
    fn save_choice(&self) -> bool {
        let is_saved = self.save().is_ok() && self.unsaved_photos.borrow().is_empty();
        if !is_saved {
            self.choice_unsaved.set(true);
        }
        is_saved
    }

    /// Until a choice is saved, a restart goes back to the one before it, which needs
    /// these files.
    fn delete_what_was_let_go(&self) {
        for id in self.let_go.take() {
            let is_opted_in = self
                .ledger
                .folders
                .iter()
                .any(|f| f.id == id && f.photo_path_opted_in == Some(true));
            if !is_opted_in && !self.photo_states.contains_key(&id) {
                self.delete_photo_state_file(&id);
            }
        }
    }

    /// Whether something couldn't be saved, or the saved list couldn't be read, and is
    /// tried again.
    #[must_use]
    pub fn owes_a_retry(&self) -> bool {
        self.unsaved.get()
            || self.choice_unsaved.get()
            || !self.unsaved_photos.borrow().is_empty()
            || self.list_fault == Some(ListFault::Unreadable)
    }

    /// Try again to save what couldn't be saved.
    pub fn save_what_is_owed(&self) {
        let owed: Vec<String> = self.unsaved_photos.borrow().iter().cloned().collect();
        for id in &owed {
            if self.photo_states.contains_key(id) {
                self.save_photo_state(id);
            } else {
                self.unsaved_photos.borrow_mut().remove(id);
            }
        }
        if self.unsaved.get() {
            let _ = self.save();
        }
        self.note_all_saved();
    }

    /// Persist any deferred `Inventory::through`-only advance before clean shutdown.
    /// Skipped when `unsaved` or `list_fault` is set so a failed shutdown save is
    /// not attempted twice on a broken disk.
    pub fn flush_deferred_writes(&self) {
        if self.deferred_inventory_through.get() && !self.unsaved.get() && self.list_fault.is_none()
        {
            let _ = self.save();
        }
    }

    /// Read a list that couldn't be read before. `true` when its folders are back, which
    /// then ask the journal afresh what it takes.
    pub fn read_list_again(&mut self) -> bool {
        if self.list_fault != Some(ListFault::Unreadable) {
            return false;
        }
        let next = Self::open_with_counters(
            self.state_dir.clone(),
            Arc::clone(&self.platform),
            Arc::clone(&self.photo_counters),
        );
        if next.list_fault == Some(ListFault::Unreadable) {
            return false;
        }
        let setup_owed = self.setup_owed.get();
        *self = Self {
            intake_hook: self.intake_hook.take(),
            ..next
        };
        if setup_owed {
            self.restart_setup();
        }
        true
    }

    /// Make way for the first folder of a new list. The list it replaces is kept.
    fn start_new_list(&mut self) -> io::Result<()> {
        match self.list_fault {
            None => return Ok(()),
            Some(ListFault::Unreadable) => {
                return Err(io::Error::other("the saved list can't be read"));
            }
            Some(ListFault::Unusable) => {}
        }
        let list = self.state_dir.join(LEDGER_FILE);
        let aside = (1..=u32::MAX)
            .map(|n| set_aside_list_path(&self.state_dir, n))
            .find(|path| !path.exists() && !backup_path(path).exists())
            .ok_or_else(|| io::Error::other("no name to keep the saved list under"))?;
        // The backup goes first. Left behind, it would be read as the list.
        for (from, to) in [(backup_path(&list), backup_path(&aside)), (list, aside)] {
            match fs::rename(from, to) {
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                moved => moved?,
            }
        }
        let _ = fs::remove_file(self.state_dir.join(SETUP_OWED_FILE));
        self.list_fault = None;
        Ok(())
    }

    /// Check whether a candidate folder can be opened, already exists, or
    /// overlaps an Obsidian vault, screenshots folder, or another folder source.
    #[must_use]
    pub fn check_path(&self, raw_path: &Path, overlap_ctx: &OverlapContext) -> PathCheckResult {
        if !raw_path.is_dir() || fs::read_dir(raw_path).is_err() {
            return PathCheckResult::Refused {
                path: raw_path.display().to_string(),
            };
        }
        let canonical = normalize_path(raw_path);
        let name = folder_name(&canonical);
        let home = self.platform.home_dir();
        let label = folder_label(&canonical, &home);
        let existing: Vec<(&str, &Path, &str)> = self
            .ledger
            .folders
            .iter()
            .map(|f| (f.id.as_str(), f.path.as_path(), f.name.as_str()))
            .collect();
        let obs = overlap_ctx
            .obsidian
            .as_ref()
            .map(|(p, n)| (p.as_path(), n.as_str()));
        let shots = overlap_ctx
            .screenshots
            .as_ref()
            .map(|(p, n)| (p.as_path(), n.as_str()));
        match detect_overlap(&canonical, obs, shots, &existing) {
            OverlapOutcome::AlreadyAdded { id, name } => PathCheckResult::AlreadyAdded {
                folder_id: id,
                name,
            },
            OverlapOutcome::Overlap(target) => PathCheckResult::Overlaps {
                path: canonical.display().to_string(),
                name,
                label,
                target,
            },
            OverlapOutcome::None => PathCheckResult::Ready {
                path: canonical.display().to_string(),
                name,
                label,
            },
        }
    }

    /// Add a new folder in `SettingUp` mode (nothing leaves the device until
    /// `confirm_folder` is called). Returns the folder's id, or `Err` if the
    /// folder cannot be opened.
    pub fn begin_setup(
        &mut self,
        raw_path: &Path,
        overlap: Option<OverlapTarget>,
    ) -> Result<String, PathCheckResult> {
        if !raw_path.is_dir() || fs::read_dir(raw_path).is_err() {
            return Err(PathCheckResult::Refused {
                path: raw_path.display().to_string(),
            });
        }
        let canonical = normalize_path(raw_path);
        if let Some(existing) = self
            .ledger
            .folders
            .iter()
            .find(|f| paths_equal(&f.path, &canonical))
        {
            return Ok(existing.id.clone());
        }
        if self.start_new_list().is_err() {
            self.add_refused.set(true);
            return Err(PathCheckResult::Refused {
                path: raw_path.display().to_string(),
            });
        }
        self.add_refused.set(false);
        let name = folder_name(&canonical);
        let id = make_folder_id(&name, &canonical);
        let label = folder_label(&canonical, &self.platform.home_dir());
        let is_cloud_folder = self.platform.is_cloud_folder(&canonical);
        let photo_path_opted_in = (self.journal_lists_folder_photos == Some(true)).then_some(true);
        let record = FolderRecord {
            id: id.clone(),
            path: canonical,
            name,
            label,
            mode: FolderMode::SettingUp,
            returning: false,
            held_paused: false,
            kinds: FolderKinds::default(),
            facet: None,
            overlap,
            span_from_ms: None,
            folder_seen: true,
            inventory: Default::default(),
            downloads_from_cloud: false,
            include_software_packages: None,
            excluded_packages: Vec::new(),
            silent_excluded_packages: Vec::new(),
            software_span_prefixes: BTreeSet::new(),
            cloud_requested: Vec::new(),
            pending_cloud_releases: Vec::new(),
            absorbed_photo_downloads: None,
            photo_downloads_waiting: false,
            files: BTreeMap::new(),
            pending: Vec::new(),
            backfill_total: 0,
            backfill_done: 0,
            items_taken_in: 0,
            last_taken_in_ms: None,
            fallback_to_details: 0,
            refused_files: BTreeSet::new(),
            photo_path_opted_in,
            photo_interpretation: None,
            keep_originals: None,
            photo_history_opted_in: None,
            left_names: BTreeMap::new(),
            attention: None,
            last_checked_ms: None,
            cant_read: 0,
            preview: None,
            is_cloud_folder,
            cloud_waiting: 0,
            cloud_waiting_bytes: 0,
            cloud_pause_reason: CloudDownloadPauseReason::None,
            last_walk_complete: false,
            software_packages_rechecking: false,
            software_choice_epoch: 0,
            pending_photo_walk: None,
        };
        self.ledger.folders.push(record);
        self.save_choice();
        Ok(id)
    }

    /// Repoint an existing folder whose directory moved or was replaced.
    pub fn repoint_folder(&mut self, folder_id: &str, new_path: &Path) -> Result<(), String> {
        if !new_path.is_dir() || fs::read_dir(new_path).is_err() {
            return Err("refused".into());
        }
        self.read_photos_again(folder_id, true);
        let canonical = normalize_path(new_path);
        let name = folder_name(&canonical);
        let label = folder_label(&canonical, &self.platform.home_dir());
        let is_cloud_folder = self.platform.is_cloud_folder(&canonical);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return Err("not_found".into());
        };
        // A repoint keeps the folder id. Retire even unreadable records for the old root.
        if let Some(path) = photo_cloud_requested_path(&self.state_dir, folder_id) {
            retire_downloads(&path).map_err(|_| "refused".to_owned())?;
        }
        folder.absorbed_photo_downloads = None;
        folder.photo_downloads_waiting = false;
        folder.path = canonical;
        folder.inventory = Default::default();
        folder.name = name;
        folder.label = label;
        folder.folder_seen = true;
        folder.attention = None;
        folder.cant_read = 0;
        folder.refused_files.clear();
        folder.preview = None;
        folder.cloud_requested.clear();
        folder.pending_cloud_releases.clear();
        folder.is_cloud_folder = is_cloud_folder;
        folder.excluded_packages.clear();
        folder.silent_excluded_packages.clear();
        folder.software_span_prefixes.clear();
        folder.software_packages_rechecking = false;
        folder.software_choice_epoch = folder.software_choice_epoch.wrapping_add(1);
        folder.pending_photo_walk = None;
        self.local_screenshot_probes.remove(folder_id);
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.items.clear();
            ps.rejected_headers.clear();
            ps.pending_removed_ids.clear();
            ps.pending_wanted.clear();
            ps.uncovered_software_prefixes.clear();
            ps.bootstrap_zero_scan_pending = false;
            ps.needs_full_scan = true;
            ps.activate_on_full_scan = false;
            ps.needs_walk_before_full_scan = true;
            ps.pending_initial_range = Some(RangeSpec::none());
            ps.older_photo_history_scan_requested = false;
            ps.history_opted_in = false;
            ps.retry_after_ms = None;
            ps.last_reported_access = None;
            ps.status_refresh_needed = false;
            ps.last_wanted_range = None;
            ps.last_status_refreshed_ms = None;
            ps.journal_paused = false;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        Ok(())
    }

    /// Update enabled kinds on a folder (during setup or while active; changes
    /// apply going forward and never remove what is already in the journal).
    pub fn set_kinds(&mut self, folder_id: &str, kinds: FolderKinds) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let was_photos = self.ledger.folders[idx].kinds.photos;
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let folder = &mut self.ledger.folders[idx];
        let mut dropped_paths: Vec<String> = Vec::new();
        folder.pending.retain_mut(|event| {
            if kinds.enabled_for(event.kind) {
                return true;
            }
            if !kinds.other {
                dropped_paths.push(event.rel_path.clone());
                return false;
            }
            event.delivery = DeliveryMode::MetadataOnly;
            event.content_hash = None;
            event.note_payload = None;
            event.note_is_diff = false;
            true
        });
        for tracked in folder.files.values_mut() {
            if !kinds.enabled_for(tracked.kind) {
                tracked.delivery = if kinds.other {
                    DeliveryMode::MetadataOnly
                } else {
                    DeliveryMode::Ignore
                };
                tracked.pending_revision_save_ms = None;
                tracked.pending_revision_hash = None;
            }
        }
        {
            let files = &folder.files;
            folder
                .refused_files
                .retain(|rel| files.get(rel).is_none_or(|t| kinds.enabled_for(t.kind)));
        }
        // Queue off-lock release for any app-downloaded local copies that were
        // dropped from pending because the owner disabled their kind and `other`.
        for rel in dropped_paths {
            if !folder.pending.iter().any(|p| p.rel_path == rel)
                && let Some(tracked) = folder.files.get(&rel)
                && tracked.fetched_from_cloud
            {
                queue_cloud_release(
                    &mut folder.pending_cloud_releases,
                    rel,
                    tracked.size_bytes,
                    tracked.mtime_ns,
                );
            }
        }
        // Reconsider previously ignored (e.g. inspected ambiguous cloud) files
        // if newly enabled kinds could now admit them.
        folder.files.retain(|rel, t| {
            let keep = !(t.delivery == DeliveryMode::Ignore
                && !t.delivered_to_journal
                && !t.excluded_before_span);
            if !keep {
                folder.inventory.skipped(rel);
            }
            keep
        });
        folder.kinds = kinds;
        folder.preview = None;
        if opted_in {
            if was_photos && !kinds.photos {
                self.ledger
                    .pending_photo_turn_offs
                    .insert(folder_id.to_owned());
                if let Some(ps) = self.photo_states.get_mut(folder_id) {
                    ps.pending_wanted.clear();
                    self.save_photo_state(folder_id);
                }
            } else if !was_photos && kinds.photos {
                let was_pending_turn_off = self.ledger.pending_photo_turn_offs.remove(folder_id);
                let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
                ps.reenable(was_pending_turn_off);
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Whether `folder_id` is already opted into the shared photo path (used to
    /// skip redundant walks on idempotent `SetPhotoPath { enabled: true }` calls).
    #[must_use]
    pub fn is_photo_path_opted_in(&self, folder_id: &str) -> bool {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .is_some_and(|f| {
                f.photo_path_opted_in == Some(true)
                    && (f.mode == FolderMode::SettingUp
                        || self.photo_states.contains_key(folder_id))
            })
    }

    /// Opt a folder into or out of the shared folder-photo selection path.
    ///
    /// For an existing configured folder (`mode != SettingUp`), opting in
    /// snapshots all pre-existing files (tracked and live walk entries) into
    /// `pre_opt_in_excluded` and bootstraps a 0-item scan + conditional
    /// `initial_range: "none"` so only future arrivals enter photo selection
    /// without silent backfill. Until a listing has seen the whole folder, every
    /// photo found is held out.
    pub fn set_photo_path(
        &mut self,
        folder_id: &str,
        enabled: bool,
        include_history: bool,
    ) -> bool {
        let listing = if enabled && !self.is_photo_path_opted_in(folder_id) {
            self.ledger
                .folders
                .iter()
                .find(|f| f.id == folder_id && f.mode != FolderMode::SettingUp)
                .map(|f| {
                    walk_existing_files_for_opt_in_with_options(
                        &f.path,
                        &*self.platform,
                        f.includes_software_packages(),
                    )
                })
                .unwrap_or_default()
        } else {
            ExistingFiles::default()
        };
        self.set_photo_path_with_listing(folder_id, enabled, include_history, listing)
    }

    pub fn set_photo_path_with_listing(
        &mut self,
        folder_id: &str,
        enabled: bool,
        _include_history: bool,
        listing: ExistingFiles,
    ) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        if !enabled {
            self.ledger.folders[idx].photo_path_opted_in = None;
            self.ledger.folders[idx].photo_history_opted_in = None;
            self.ledger.folders[idx].preview = None;
            self.ledger.folders[idx].pending_photo_walk = None;
            self.photo_states.remove(folder_id);
            self.unread_photos.remove(folder_id);
            self.let_go.borrow_mut().insert(folder_id.to_owned());
            self.ledger
                .pending_photo_turn_offs
                .insert(folder_id.to_owned());
            self.save_choice();
            return true;
        }
        let is_existing = self.ledger.folders[idx].mode != FolderMode::SettingUp;
        if self.ledger.folders[idx].photo_path_opted_in == Some(true)
            && (!is_existing || self.photo_states.contains_key(folder_id))
        {
            // Idempotent no-op: never wipe items or re-exclude files, and never
            // honor include_history=true to bypass journal-side range confirmation.
            return true;
        }
        self.ledger.pending_photo_turn_offs.remove(folder_id);
        let mut existing_files = listing.files;
        existing_files.extend(
            self.ledger.folders[idx]
                .files
                .values()
                .map(|t| PreOptInEntry {
                    rel_path: t.rel_path.clone(),
                    inode: t.file_id.as_deref().map(file_id_to_inode),
                    lasting_id: t.file_id.as_deref().and_then(lasting_file_id_to_inode),
                    size_bytes: Some(t.size_bytes),
                    on_mount: is_under_any(&t.rel_path, &listing.mounts),
                }),
        );
        self.ledger.folders[idx].photo_path_opted_in = Some(true);
        self.ledger.folders[idx].photo_history_opted_in = None;
        self.ledger.folders[idx].preview = None;
        if self.journal_lists_folder_photos == Some(true) {
            send_photo_details_only(&mut self.ledger.folders[idx]);
        }
        if is_existing {
            let first_id = u64::try_from(self.platform.now_ms()).unwrap_or(1);
            let ps = self
                .photo_states
                .entry(folder_id.to_owned())
                .or_insert_with(|| PhotoFolderState::with_first_id(first_id));
            ps.opt_in_existing_folder(existing_files, listing.complete);
            self.save_photo_state(folder_id);
        }
        self.save_choice()
    }

    /// Set the owner-chosen interpretation for shared folder photo selection.
    pub fn set_photo_interpretation(
        &mut self,
        folder_id: &str,
        interpretation: FolderInterpretation,
    ) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.photo_interpretation = Some(interpretation);
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        if !is_setting_up && let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.interpretation_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Enable or disable prospective original-file retention on this folder.
    /// Defaults to off (`None` on disk); turning on applies forward-only.
    pub fn set_keep_originals(&mut self, folder_id: &str, enabled: bool) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.keep_originals = enabled.then_some(true);
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        if !is_setting_up && let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.keep_originals_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Explicitly request a metadata-only scan of held-out pre-opt-in older photos
    /// so the journal can populate history estimates for owner review in the journal UI.
    /// Never unlocks or sets an explicit historical range on its own.
    pub fn scan_older_photo_history(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.photo_path_opted_in != Some(true)
            || !folder.kinds.photos
            || folder.mode == FolderMode::SettingUp
        {
            return false;
        }
        let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
        ps.scan_older_photo_history();
        self.save_photo_state(folder_id);
        if self.unsaved_photos.borrow().contains(folder_id) {
            self.choice_unsaved.set(true);
        }
        true
    }

    /// Return the configured filesystem root for `folder_id`, if present.
    #[must_use]
    pub fn folder_path(&self, folder_id: &str) -> Option<PathBuf> {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| f.path.clone())
    }

    /// Whether `folder_id` currently brings in software packages.
    #[must_use]
    pub fn includes_software_packages(&self, folder_id: &str) -> bool {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .is_some_and(FolderRecord::includes_software_packages)
    }

    /// Set or clear the optional facet on a folder.
    /// Set or clear the optional facet on a folder.
    /// Blank/whitespace-only facet names are normalized to `None` so blank
    /// strings are never stored or sent downstream. Marks `facet_dirty` only on
    /// an actual post-setup change (including deliberate named → none clears so
    /// configure encodes `"facet": null`, while none → none omits `"facet"`).
    pub fn set_facet(&mut self, folder_id: &str, facet: Option<FacetOption>) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        let clean_facet = facet.and_then(|mut opt| {
            let trimmed = opt.name.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                opt.name = trimmed;
                Some(opt)
            }
        });
        let prev_name = folder
            .facet
            .as_ref()
            .map(|f| f.name.trim().to_owned())
            .filter(|s| !s.is_empty());
        let next_name = clean_facet.as_ref().map(|f| f.name.clone());
        folder.facet = clean_facet;
        if !is_setting_up
            && prev_name != next_name
            && let Some(ps) = self.photo_states.get_mut(folder_id)
        {
            ps.facet_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Turn downloading online-only cloud files on or off for one folder.
    /// Turning off is immediate while preserving release tracking for files
    /// this app already downloaded.
    pub fn set_downloads_from_cloud(&mut self, folder_id: &str, enabled: bool) -> bool {
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.downloads_from_cloud = enabled;
        folder.preview = None;
        if enabled {
            self.cloud_fetch_paused_until_ms = 0;
            self.cloud_file_set_aside
                .retain(|(fid, _), _| fid != folder_id);
        } else {
            folder.cloud_pause_reason = CloudDownloadPauseReason::None;
        }
        self.save_choice();
        true
    }

    /// Turn bringing in software packages on or off for one folder.
    ///
    /// Turning on on an active or paused folder seeds `software_span_prefixes`
    /// and photo-side `uncovered_software_prefixes` so newly uncovered package
    /// files follow `span_from_ms`, arrival dating (`already_there: true`), and
    /// photo-history rules. Turning off is immediate and sets
    /// `software_packages_rechecking` until the next preview or scan finishes.
    pub fn set_include_software_packages(&mut self, folder_id: &str, enabled: bool) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let was_enabled = self.ledger.folders[idx].includes_software_packages();
        let mode = self.ledger.folders[idx].mode;
        let has_photo_state = self.shared_photo_path_active(&self.ledger.folders[idx])
            || self.photo_states.contains_key(folder_id);
        let folder = &mut self.ledger.folders[idx];
        folder.include_software_packages = enabled.then_some(true);
        folder.software_choice_epoch = folder.software_choice_epoch.wrapping_add(1);
        folder.preview = None;
        folder.pending_photo_walk = None;

        let mut uncovered_for_photos: Vec<String> = Vec::new();
        if enabled {
            folder.software_packages_rechecking = false;
            if matches!(mode, FolderMode::On | FolderMode::Paused) {
                let mut uncovered = Vec::new();
                uncovered.extend(folder.excluded_packages.iter().cloned());
                uncovered.extend(folder.silent_excluded_packages.iter().cloned());
                for prefix in merge_package_prefixes(uncovered) {
                    folder.software_span_prefixes.insert(prefix.clone());
                    uncovered_for_photos.push(prefix);
                }
            }
            folder.excluded_packages.clear();
            folder.silent_excluded_packages.clear();
        } else {
            folder.software_span_prefixes.clear();
            if was_enabled
                && matches!(
                    mode,
                    FolderMode::SettingUp | FolderMode::On | FolderMode::Paused
                )
            {
                folder.software_packages_rechecking = true;
            }
        }
        if has_photo_state {
            if enabled && !uncovered_for_photos.is_empty() {
                let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
                let mut changed = false;
                for prefix in uncovered_for_photos {
                    changed |= ps.uncovered_software_prefixes.insert(prefix);
                }
                if changed {
                    self.save_photo_state(folder_id);
                }
            } else if !enabled
                && let Some(ps) = self.photo_states.get_mut(folder_id)
                && !ps.uncovered_software_prefixes.is_empty()
            {
                ps.uncovered_software_prefixes.clear();
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Scan a folder (recursively) and compute preview counts, total bytes,
    /// date span, and local fallback work estimate without sending anything.
    pub fn preview_folder(&mut self, folder_id: &str, span: Span) -> Option<PreviewSummary> {
        self.preview_folder_with_items(folder_id, span)
            .map(|(s, _)| s)
    }

    /// Like `preview_folder`, also returning the capped `EstimateItem` list for
    /// `POST /app/devices/ingest/folder/estimate`.
    pub fn preview_folder_with_items(
        &mut self,
        folder_id: &str,
        span: Span,
    ) -> Option<(PreviewSummary, Vec<EstimateItem>)> {
        let idx = self.ledger.folders.iter().position(|f| f.id == folder_id)?;
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let downloads_from_cloud = self.ledger.folders[idx].downloads_from_cloud;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let already_delivered: BTreeSet<String> = self.ledger.folders[idx]
            .files
            .iter()
            .filter(|(_, file)| file.delivered_to_journal)
            .map(|(path, _)| path.clone())
            .collect();

        let stamp = self.platform.now_stamp();
        let from_ms = span_start_ms(span, stamp, |seconds| self.platform.offset_s_at(seconds));
        let probes = self
            .local_screenshot_probes
            .entry(folder_id.to_owned())
            .or_default();
        let mut walk = match walk_folder_with_options(
            &root,
            &*self.platform,
            WalkOptions {
                allow_cloud_dir_list: true,
                read_ads: false,
                unchanged_tracked: None,
                screenshot_probes: Some(probes),
                include_software_packages: include_sw,
            },
        ) {
            Ok(w) => w,
            Err(_) => {
                let summary = PreviewSummary {
                    span: Some(span),
                    failed: true,
                    ..PreviewSummary::default()
                };
                if self.ledger.folders[idx].mode == FolderMode::SettingUp {
                    self.ledger.folders[idx].software_packages_rechecking = false;
                }
                self.ledger.folders[idx].preview = Some(summary.clone());
                return Some((summary, Vec::new()));
            }
        };
        let mut blocked_prefixes = walk.mounts_out.clone();
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());
        let preview_excluded = if !include_sw {
            let (next_excluded, next_silent, effective_retire) =
                reconcile_excluded_packages(&self.ledger.folders[idx], &walk, &blocked_prefixes);
            if !effective_retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes_ci(&f.rel_path, &effective_retire));
            }
            if self.ledger.folders[idx].mode == FolderMode::SettingUp {
                self.ledger.folders[idx].software_packages_rechecking = false;
                self.ledger.folders[idx].excluded_packages = next_excluded.clone();
                self.ledger.folders[idx].silent_excluded_packages = next_silent;
            }
            next_excluded
        } else {
            if self.ledger.folders[idx].mode == FolderMode::SettingUp {
                self.ledger.folders[idx].software_packages_rechecking = false;
                self.ledger.folders[idx].excluded_packages.clear();
                self.ledger.folders[idx].silent_excluded_packages.clear();
            }
            Vec::new()
        };
        self.ledger.folders[idx].is_cloud_folder =
            self.platform.is_cloud_folder(&root) || walk.saw_cloud_entries;

        let mut summary = PreviewSummary {
            span: Some(span),
            unreadable: walk.unreadable,
            excluded_packages: preview_excluded,
            first_date: (span != Span::All)
                .then(|| self.platform.stamp_at(from_ms).rfc3339()[..10].to_owned()),
            ..PreviewSummary::default()
        };
        let mut windows: BTreeSet<Window> = BTreeSet::new();
        let mut days: BTreeSet<String> = BTreeSet::new();
        let mut content_thoughts: u64 = 0;
        let mut estimate_items: Vec<EstimateItem> = Vec::new();

        for file in walk.files {
            if file.metadata.modified_ms < from_ms {
                continue;
            }
            if already_delivered.contains(&file.rel_path) {
                continue;
            }
            let (kind, delivery, note_bytes) = if file.is_placeholder {
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    summary.cloud_items += 1;
                    summary.cloud_bytes = summary.cloud_bytes.saturating_add(file.size_bytes);
                    if !downloads_from_cloud {
                        continue;
                    }
                    (
                        expected_cloud_kind(
                            file.metadata.extension.as_deref(),
                            file.size_bytes,
                            file.is_screenshot,
                            &self.supported,
                        ),
                        DeliveryMode::Content,
                        None,
                    )
                } else {
                    let (k, d) = classify_file_for_photo_path(
                        file.metadata.extension.as_deref(),
                        file.size_bytes,
                        file.is_screenshot,
                        None,
                        kinds,
                        &self.supported,
                        shared_photo_path,
                    );
                    (k, d, None)
                }
            } else {
                let sample =
                    if needs_text_sample(file.metadata.extension.as_deref(), &self.supported)
                        && file.size_bytes
                            <= self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT)
                    {
                        self.platform
                            .read_file(
                                &root,
                                &file.abs_path,
                                self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT),
                            )
                            .ok()
                    } else {
                        None
                    };
                let (k, d) = classify_file_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    sample.as_deref(),
                    kinds,
                    &self.supported,
                    shared_photo_path,
                );
                (k, d, sample)
            };
            if delivery == DeliveryMode::Ignore {
                continue;
            }
            summary.total_items += 1;
            match delivery {
                DeliveryMode::Content => {
                    summary.content_items += 1;
                    summary.content_bytes = summary.content_bytes.saturating_add(file.size_bytes);
                    content_thoughts += 1;
                    match kind {
                        FileKind::Note => summary.notes += 1,
                        FileKind::Document => summary.documents += 1,
                        FileKind::Transcript => summary.transcripts += 1,
                        FileKind::Screenshot => summary.screenshots += 1,
                        FileKind::Photo => summary.photos += 1,
                        FileKind::Other => summary.other += 1,
                    }
                }
                DeliveryMode::MetadataOnly => {
                    summary.metadata_only_items += 1;
                    if shared_photo_path && kind == FileKind::Photo && kinds.photos {
                        summary.photos += 1;
                    } else {
                        summary.other += 1;
                    }
                }
                DeliveryMode::Ignore => {}
            }
            let clamped_ms = file.metadata.modified_ms.min(stamp.ms);
            summary.oldest_ms = Some(summary.oldest_ms.map_or(clamped_ms, |o| o.min(clamped_ms)));
            summary.newest_ms = Some(summary.newest_ms.map_or(clamped_ms, |n| n.max(clamped_ms)));
            let ev_stamp = self.platform.stamp_at(clamped_ms);
            let w = ev_stamp.window();
            days.insert(w.day.clone());
            windows.insert(w);

            if estimate_items.len() < MAX_ESTIMATE_ITEMS {
                let has_content = delivery == DeliveryMode::Content;
                let content_hash = if has_content {
                    note_bytes.as_deref().map(sha256_hex)
                } else {
                    None
                };
                estimate_items.push(EstimateItem {
                    path: file.rel_path,
                    at: ev_stamp.rfc3339(),
                    file_type: file.metadata.extension.filter(|ft| {
                        !ft.is_empty() && ft.len() <= 64 && !ft.chars().any(char::is_control)
                    }),
                    kind_hint: if has_content {
                        kind.kind_hint().map(str::to_owned)
                    } else {
                        None
                    },
                    content_hash,
                    has_content,
                });
            }
        }

        summary.estimate = Some(BackfillEstimate {
            segments: windows.len() as u64,
            days: days.len() as u64,
            thoughts: content_thoughts,
            already_in_journal: 0,
            from_journal: false,
        });
        self.ledger.folders[idx].preview = Some(summary.clone());
        Some((summary, estimate_items))
    }

    /// Replace the cached preview estimate with the journal's own estimate.
    pub fn set_journal_estimate(&mut self, folder_id: &str, estimate: BackfillEstimate) {
        if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id)
            && let Some(preview) = folder.preview.as_mut()
        {
            preview.estimate = Some(estimate);
        }
    }

    /// Confirm setup or bring in older files without resuming a paused folder.
    /// Queue eligible files within `span` that haven't gone to this journal yet.
    pub fn confirm_folder(&mut self, folder_id: &str, span: Span) -> Result<(), String> {
        let idx = self
            .ledger
            .folders
            .iter()
            .position(|f| f.id == folder_id)
            .ok_or_else(|| "not_found".to_owned())?;
        if self.ledger.folders[idx].mode == FolderMode::Off {
            return Err("off".into());
        }
        self.read_photos_again(folder_id, true);
        if !self.ledger.folders[idx].kinds.any_selected() {
            return Err("no_kinds_selected".into());
        }
        let stamp = self.platform.now_stamp();
        let from_ms = span_start_ms(span, stamp, |seconds| self.platform.offset_s_at(seconds));
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let software_choice_epoch = self.ledger.folders[idx].software_choice_epoch;
        let was_setting_up = self.ledger.folders[idx].mode == FolderMode::SettingUp;
        let was_returning = self.ledger.folders[idx].returning;
        let restored_paused = self.ledger.folders[idx].held_paused;
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let holds_photos = self.holds_photos(&self.ledger.folders[idx]);
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let probes = self
            .local_screenshot_probes
            .entry(folder_id.to_owned())
            .or_default();
        let mut walk = match walk_folder_with_options(
            &root,
            &*self.platform,
            WalkOptions {
                allow_cloud_dir_list: true,
                read_ads: true,
                unchanged_tracked: None,
                screenshot_probes: Some(probes),
                include_software_packages: include_sw,
            },
        ) {
            Ok(w) => w,
            Err(_) => {
                self.ledger.folders[idx].software_packages_rechecking = false;
                return Err("unreadable".to_owned());
            }
        };
        let is_cloud_folder = self.platform.is_cloud_folder(&root) || walk.saw_cloud_entries;

        let mut blocked_prefixes = walk.mounts_out.clone();
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());

        let folder = &mut self.ledger.folders[idx];
        folder.mode = if folder.held_paused || folder.mode == FolderMode::Paused {
            FolderMode::Paused
        } else {
            FolderMode::On
        };
        folder.held_paused = false;
        folder.returning = true;
        folder.folder_seen = true;
        folder.is_cloud_folder = is_cloud_folder;
        folder.attention = None;
        folder.last_checked_ms = Some(stamp.ms);
        folder.last_walk_complete = walk.complete;
        folder.software_packages_rechecking = false;
        let cleared_span_prefixes: Vec<String>;
        let effective_retire: Vec<String>;
        if include_sw {
            folder.excluded_packages.clear();
            folder.silent_excluded_packages.clear();
            effective_retire = Vec::new();
            cleared_span_prefixes = folder
                .software_span_prefixes
                .iter()
                .filter(|prefix| !prefix_overlaps_blocked_ci(prefix, &blocked_prefixes))
                .cloned()
                .collect();
        } else {
            let (next_excluded, next_silent, retire) =
                reconcile_excluded_packages(folder, &walk, &blocked_prefixes);
            if !retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes_ci(&f.rel_path, &retire));
            }
            retire_software_packages(folder, &retire);
            folder.excluded_packages = next_excluded;
            folder.silent_excluded_packages = next_silent;
            folder.software_span_prefixes.clear();
            effective_retire = retire;
            cleared_span_prefixes = Vec::new();
        }
        let photo_walk_snapshot =
            (opted_in && kinds.photos).then(|| PendingPhotoWalk::of(&walk, software_choice_epoch));
        let listed: BTreeSet<String> = walk
            .files
            .iter()
            .map(|file| file.rel_path.clone())
            .collect();

        folder.cant_read = walk.unreadable;
        folder.span_from_ms = Some(match folder.span_from_ms {
            Some(prev) => prev.min(from_ms),
            None => from_ms,
        });
        let held_out_walk = if shared_photo_path {
            folder.pending_photo_walk = photo_walk_snapshot;
            None
        } else {
            photo_walk_snapshot
        };

        let held: BTreeSet<String> = folder
            .pending
            .iter()
            .filter(|ev| ev.verb != ActivityVerb::Renamed || ev.delivery == DeliveryMode::Content)
            .map(|ev| ev.rel_path.clone())
            .collect();
        let mut replaced_paths: HashSet<String> = HashSet::new();
        let mut new_pending: Vec<PendingEvent> = Vec::new();
        let mut queued_now = 0u64;
        let mut cloud_waiting = 0u64;
        let mut cloud_waiting_bytes = 0u64;
        for file in walk.files {
            if held.contains(&file.rel_path) {
                continue;
            }
            if let Some(existing) = folder.files.get_mut(&file.rel_path) {
                if existing.delivered_to_journal {
                    existing.excluded_software_package = false;
                    continue;
                }
                if existing.pending_revision_save_ms.is_some() {
                    continue;
                }
            }
            let sight = folder.inventory.sight_ci(
                &file.rel_path,
                file.metadata.modified_ms,
                stamp.ms,
                was_setting_up || folder.files.contains_key(&file.rel_path),
            );
            folder.inventory.settled(&file.rel_path);
            if file.metadata.modified_ms < from_ms {
                folder.files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        file_id: file.file_id,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind: FileKind::Other,
                        delivery: DeliveryMode::Ignore,
                        delivered_to_journal: false,
                        excluded_before_span: true,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                        fetched_from_cloud: false,
                    },
                );
                continue;
            }

            let (kind, delivery, note_bytes) = if file.is_placeholder {
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    // Remove any prior non-delivered ledger entry (from excluded_before_span
                    // or a restart_setup re-pairing) so the upcoming scan picks it up for download.
                    folder.files.remove(&file.rel_path);
                    cloud_waiting += 1;
                    cloud_waiting_bytes = cloud_waiting_bytes.saturating_add(file.size_bytes);
                    continue;
                }
                let (k, d) = classify_file_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                );
                (k, d, None)
            } else {
                let sample =
                    if needs_text_sample(file.metadata.extension.as_deref(), &self.supported)
                        && file.size_bytes
                            <= self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT)
                    {
                        match self.platform.read_file(
                            &root,
                            &file.abs_path,
                            self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT),
                        ) {
                            Ok(bytes) => Some(bytes),
                            Err(err) if is_in_use(&err) => {
                                // The next look takes it.
                                folder.files.remove(&file.rel_path);
                                continue;
                            }
                            Err(_) => None,
                        }
                    } else {
                        None
                    };
                let (k, d) = classify_file_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    sample.as_deref(),
                    kinds,
                    &self.supported,
                    shared_photo_path,
                );
                (k, d, sample)
            };
            if delivery == DeliveryMode::Ignore {
                continue;
            }

            let is_held = holds_photos && kind == FileKind::Photo;
            let content_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    self.platform
                        .read_file(&root, &file.abs_path, self.supported.max_content_bytes)
                        .map(|b| sha256_hex(&b))
                        .ok()
                }
            } else {
                None
            };
            let note_text = if kind == FileKind::Note && delivery == DeliveryMode::Content {
                note_bytes
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(str::to_owned)
            } else {
                None
            };

            let left = folder
                .left_names
                .get(&file.rel_path)
                .filter(|_| kind == FileKind::Note)
                .copied();
            let ev_ms = change_ms(sight.at_ms, left, stamp.ms);
            let ev_stamp = self.platform.stamp_at(ev_ms);
            let window = ev_stamp.window();
            let window_end_ms = ev_stamp.window_end_ms();
            let is_backfill = window_end_ms <= stamp.ms;
            let event_id = event_id_for(&folder.id, &file.rel_path, ActivityVerb::Added, ev_ms);

            replaced_paths.insert(file.rel_path.clone());
            new_pending.push(PendingEvent {
                id: event_id,
                rel_path: file.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Added,
                already_there: sight.already_there,
                kind,
                delivery,
                event_ms: ev_ms,
                observed_ms: stamp.ms,
                offset_s: ev_stamp.offset_s,
                window,
                window_end_ms,
                metadata: file.metadata,
                content_hash: content_hash.clone(),
                note_payload: note_text,
                note_is_diff: false,
                is_revision: false,
                backfill: is_backfill,
                retry_at_ms: None,
                content_refused: false,
                tries: 0,
            });
            folder.files.insert(
                file.rel_path.clone(),
                TrackedFile {
                    rel_path: file.rel_path,
                    file_id: file.file_id,
                    size_bytes: file.size_bytes,
                    mtime_ns: file.mtime_ns,
                    content_hash,
                    kind,
                    delivery,
                    delivered_to_journal: false,
                    excluded_before_span: false,
                    excluded_software_package: false,
                    last_sent_hash: None,
                    last_note_text: None,
                    last_note_ms: None,
                    pending_revision_save_ms: None,
                    pending_revision_hash: None,
                    fetched_from_cloud: false,
                },
            );
            queued_now += 1;
        }
        if !replaced_paths.is_empty() {
            folder
                .pending
                .retain(|p| !replaced_paths.contains(&p.rel_path));
            folder.pending.extend(new_pending);
        }

        folder.cloud_waiting = cloud_waiting;
        folder.cloud_waiting_bytes = cloud_waiting_bytes;
        if queued_now > 0 {
            folder.backfill_total = folder
                .backfill_done
                .saturating_add(folder.pending.iter().filter(|ev| ev.backfill).count() as u64);
        }
        if opted_in && kinds.photos {
            // Made even while the journal can't be asked, so a missing one is a lost one.
            let is_new_photo_state = !self.photo_states.contains_key(folder_id);
            let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
            if was_setting_up && (!was_returning || is_new_photo_state) {
                ps.prepare_new_folder_setup();
            }
            if was_setting_up && restored_paused {
                ps.pause_dirty = true;
            }
            if let Some(walk) = held_out_walk {
                walk.follow_held_out(ps);
            }
            self.save_photo_state(folder_id);
        }
        if !include_sw && !effective_retire.is_empty() {
            self.cloud_file_set_aside.retain(|(fid, rel), _| {
                fid != folder_id || !path_under_prefixes_ci(rel, &effective_retire)
            });
        }
        let folder = &mut self.ledger.folders[idx];
        let cleared_set: BTreeSet<&str> =
            cleared_span_prefixes.iter().map(String::as_str).collect();
        let mut outside_prefixes = blocked_prefixes;
        if !include_sw {
            outside_prefixes.extend(effective_retire.iter().cloned());
        } else {
            for prefix in &folder.software_span_prefixes {
                if !cleared_set.contains(prefix.as_str()) {
                    outside_prefixes.insert(prefix.clone());
                }
            }
        }
        folder.inventory.finish(
            stamp.ms,
            walk.complete,
            &outside_prefixes,
            &listed,
            |path| folder.files.contains_key(path),
        );
        for prefix in &cleared_span_prefixes {
            folder.files.retain(|rel, tracked| {
                !(tracked.excluded_software_package
                    && path_in_prefix_ci(rel, prefix)
                    && !listed.contains(rel))
            });
            folder.software_span_prefixes.remove(prefix);
            folder.inventory.cover_prefix_ci(prefix);
        }
        self.save_choice();
        Ok(())
    }

    /// Pause syncing for one folder. Scanning continues so no changes are skipped;
    /// delivery waits until `resume_folder` is called.
    pub fn pause_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.mode == FolderMode::On {
            folder.mode = FolderMode::Paused;
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pause_dirty = true;
                self.save_photo_state(folder_id);
            }
            self.save_choice();
            return true;
        }
        false
    }

    /// Resume syncing for one paused folder. Queued changes deliver immediately.
    pub fn resume_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.mode == FolderMode::Paused {
            folder.mode = FolderMode::On;
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pause_dirty = true;
                self.save_photo_state(folder_id);
            }
            self.save_choice();
            return true;
        }
        false
    }

    /// Turn a folder off. Stops watching and drops unsent queue entries;
    /// already-delivered journal records stay intact so re-enabling won't duplicate.
    pub fn turn_off_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let folder = &mut self.ledger.folders[idx];
        folder.mode = FolderMode::Off;
        folder.inventory = Default::default();
        folder.held_paused = false;
        folder.pending.clear();
        folder.cloud_requested.clear();
        folder.pending_photo_walk = None;
        // Keep `pending_cloud_releases`: the journal already has those files, so
        // the copies this app downloaded are still freed up after the folder is
        // turned off. Each release re-checks size, mtime and pins on disk first.
        for tracked in folder.files.values_mut() {
            tracked.pending_revision_save_ms = None;
            tracked.pending_revision_hash = None;
            tracked.fetched_from_cloud = false;
        }
        folder.backfill_total = 0;
        folder.backfill_done = 0;
        folder.attention = None;
        folder.cant_read = 0;
        folder.refused_files.clear();
        folder.cloud_waiting = 0;
        folder.cloud_waiting_bytes = 0;
        folder.cloud_pause_reason = CloudDownloadPauseReason::None;
        folder.software_span_prefixes.clear();
        folder.software_packages_rechecking = false;
        folder.software_choice_epoch = folder.software_choice_epoch.wrapping_add(1);
        self.local_screenshot_probes.remove(folder_id);
        if opted_in {
            self.ledger
                .pending_photo_turn_offs
                .insert(folder_id.to_owned());
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pending_wanted.clear();
                ps.uncovered_software_prefixes.clear();
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Start turning a previously off folder back on (enters `SettingUp` with
    /// `returning = true` so the owner picks how far back to catch up).
    pub fn turn_on_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        self.ledger.folders[idx].mode = FolderMode::SettingUp;
        self.ledger.folders[idx].returning = true;
        let was_pending_turn_off = self.ledger.pending_photo_turn_offs.remove(folder_id);
        if self.ledger.folders[idx].photo_path_opted_in == Some(true) {
            let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
            ps.reenable(was_pending_turn_off);
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Remove a folder from the app completely (nothing changes on disk or in
    /// the journal).
    pub fn remove_folder(&mut self, folder_id: &str) -> bool {
        let had_photo_path = self
            .ledger
            .folders
            .iter()
            .any(|f| f.id == folder_id && f.photo_path_opted_in == Some(true));
        let before = self.ledger.folders.len();
        self.ledger.folders.retain(|f| f.id != folder_id);
        let removed = self.ledger.folders.len() != before;
        if removed {
            self.local_screenshot_probes.remove(folder_id);
            self.photo_states.remove(folder_id);
            self.unread_photos.remove(folder_id);
            self.let_go.borrow_mut().insert(folder_id.to_owned());
            if had_photo_path {
                self.ledger
                    .pending_photo_turn_offs
                    .insert(folder_id.to_owned());
            }
            self.save_choice();
        }
        removed
    }

    /// Pairing principle 9: a new journal pairing restarts first setup on all
    /// active/paused folders while keeping the owner's granted folders, kinds,
    /// facet choice and previously confirmed work for the next marked journal.
    pub fn restart_setup(&mut self) {
        self.supported = SupportedList::default();
        // Until the list is saved as asking again, it is as it was for the journal before
        // this one. A mark beside it says so, for a restart.
        self.setup_owed.set(true);
        if self.list_fault.is_some() {
            let _ = fs::write(self.state_dir.join(SETUP_OWED_FILE), b"");
            return;
        }
        self.ledger.pending_photo_turn_offs.clear();
        self.local_screenshot_probes.clear();
        for folder in &mut self.ledger.folders {
            if matches!(folder.mode, FolderMode::On | FolderMode::Paused) {
                folder.held_paused = folder.mode == FolderMode::Paused;
                folder.mode = FolderMode::SettingUp;
                folder.returning = true;
            }
            for event in &mut folder.pending {
                event.tries = 0;
                event.retry_at_ms = None;
            }
            folder.span_from_ms = None;
            folder.inventory = Default::default();
            folder.preview = None;
            folder.cloud_waiting = 0;
            folder.cloud_waiting_bytes = 0;
            folder.cloud_pause_reason = CloudDownloadPauseReason::None;
            folder.pending_cloud_releases.clear();
            folder.pending_photo_walk = None;
            folder.left_names.clear();
            folder.refused_files.clear();
            folder.cant_read = 0;
            folder.software_span_prefixes.clear();
            folder.software_packages_rechecking = false;
            folder.software_choice_epoch = folder.software_choice_epoch.wrapping_add(1);
            for tracked in folder.files.values_mut() {
                tracked.delivered_to_journal = false;
                tracked.excluded_software_package = false;
                tracked.last_sent_hash = None;
                tracked.last_note_text = None;
                tracked.last_note_ms = None;
            }
        }
        let folder_flags: Vec<(String, bool)> = self
            .ledger
            .folders
            .iter()
            .map(|f| (f.id.clone(), f.held_paused))
            .collect();
        for (id, held_paused) in folder_flags {
            self.read_photos_again(&id, true);
            if let Some(ps) = self.photo_states.get_mut(&id) {
                ps.restart_setup();
                ps.uncovered_software_prefixes.clear();
                ps.pause_dirty = held_paused;
                self.save_photo_state(&id);
            }
        }
        if self.save().is_err() {
            let _ = fs::write(self.state_dir.join(SETUP_OWED_FILE), b"");
        }
    }

    /// Scan every `On` and `Paused` folder on disk, reconciling additions,
    /// edits, renames, one-hour document revisions, delete-before-send, and
    /// bounded local photo metadata probes.
    /// `Paused` folders STILL scan so changes are never skipped — only delivery
    /// and cloud downloads wait until resume.
    pub fn scan_all(&mut self) {
        self.scan_all_with_options(true, CloudDownloadPauseReason::None, None);
        self.run_pending_photo_probes();
    }

    /// Like `scan_all`, letting the worker pass computer-pause / offline gates
    /// and a cooperative cancellation flag for bounded cloud downloads.
    pub fn scan_all_with_options(
        &mut self,
        allow_cloud_fetch: bool,
        extra_pause_reason: CloudDownloadPauseReason,
        stop: Option<&AtomicBool>,
    ) {
        let now_ms = self.platform.now_ms();
        let any_cloud_folder = self
            .ledger
            .folders
            .iter()
            .any(|f| f.mode == FolderMode::On && (f.downloads_from_cloud || f.is_cloud_folder));
        let platform_pause = if any_cloud_folder {
            self.platform.cloud_download_pause_reason()
        } else {
            CloudDownloadPauseReason::None
        };
        let pause_reason = if platform_pause != CloudDownloadPauseReason::None {
            platform_pause
        } else {
            extra_pause_reason
        };
        let can_fetch_globally =
            allow_cloud_fetch && pause_reason == CloudDownloadPauseReason::None;
        let mut dirty = false;

        for idx in 0..self.ledger.folders.len() {
            let mode = self.ledger.folders[idx].mode;
            if matches!(mode, FolderMode::On | FolderMode::Paused) {
                let folder_can_fetch = can_fetch_globally && mode == FolderMode::On;
                let (changed, hydrated) =
                    self.scan_one(idx, now_ms, folder_can_fetch, pause_reason, stop);
                dirty |= changed;
                if hydrated > 0 {
                    let follow_ms = self.platform.now_ms();
                    let (follow_changed, _) =
                        self.scan_one(idx, follow_ms, false, pause_reason, stop);
                    dirty |= follow_changed;
                }
            }
            if matches!(
                mode,
                FolderMode::On | FolderMode::Paused | FolderMode::SettingUp
            ) {
                dirty |= self.enqueue_due_revisions(idx, now_ms);
            }
        }
        if dirty {
            let _ = self.save();
        }
    }

    fn scan_one(
        &mut self,
        idx: usize,
        now_ms: i64,
        allow_cloud_fetch: bool,
        pause_reason: CloudDownloadPauseReason,
        stop: Option<&AtomicBool>,
    ) -> (bool, usize) {
        if is_stopped(stop) {
            return (false, 0);
        }
        let folder_id = self.ledger.folders[idx].id.clone();
        self.read_photos_again(&folder_id, false);
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let software_choice_epoch = self.ledger.folders[idx].software_choice_epoch;
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let holds_photos = self.holds_photos(&self.ledger.folders[idx]);
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let allow_cloud_dir_list = self.ledger.folders[idx].mode == FolderMode::On
            && !matches!(
                pause_reason,
                CloudDownloadPauseReason::MeteredNetwork
                    | CloudDownloadPauseReason::Offline
                    | CloudDownloadPauseReason::SystemSuspending
            );
        let probes = self
            .local_screenshot_probes
            .entry(folder_id.clone())
            .or_default();
        let mut walk = match walk_folder_with_options(
            &root,
            &*self.platform,
            WalkOptions {
                allow_cloud_dir_list,
                read_ads: true,
                unchanged_tracked: Some(&self.ledger.folders[idx].files),
                screenshot_probes: Some(probes),
                include_software_packages: include_sw,
            },
        ) {
            Ok(w) => {
                self.ledger.folders[idx].attention = None;
                self.ledger.folders[idx].folder_seen = true;
                self.ledger.folders[idx].is_cloud_folder =
                    self.platform.is_cloud_folder(&root) || w.saw_cloud_entries;
                self.ledger.folders[idx].last_walk_complete = false;
                self.ledger.folders[idx].software_packages_rechecking = false;
                self.ledger.folders[idx].cant_read = w.unreadable;
                w
            }
            Err(ListingError::Missing) => {
                self.ledger.folders[idx].attention = Some(FolderAttention::Missing);
                self.ledger.folders[idx].last_checked_ms = Some(now_ms);
                self.ledger.folders[idx].software_packages_rechecking = false;
                return (false, 0);
            }
            Err(ListingError::Incomplete(_)) => {
                self.ledger.folders[idx].attention = Some(FolderAttention::Unreadable);
                self.ledger.folders[idx].last_checked_ms = Some(now_ms);
                self.ledger.folders[idx].software_packages_rechecking = false;
                return (false, 0);
            }
        };

        let mut changed = false;
        let mut blocked_prefixes = walk.mounts_out.clone();
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());

        let effective_retire: Vec<String>;
        if !include_sw {
            let (next_excluded, next_silent, retire) =
                reconcile_excluded_packages(&self.ledger.folders[idx], &walk, &blocked_prefixes);
            if !retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes_ci(&f.rel_path, &retire));
            }
            changed |= retire_software_packages(&mut self.ledger.folders[idx], &retire);
            if !retire.is_empty() {
                self.cloud_file_set_aside.retain(|(fid, rel), _| {
                    fid != &folder_id || !path_under_prefixes_ci(rel, &retire)
                });
            }
            let folder = &mut self.ledger.folders[idx];
            if folder.excluded_packages != next_excluded {
                folder.excluded_packages = next_excluded;
                changed = true;
            }
            if folder.silent_excluded_packages != next_silent {
                folder.silent_excluded_packages = next_silent;
                changed = true;
            }
            if !folder.software_span_prefixes.is_empty() {
                folder.software_span_prefixes.clear();
                changed = true;
            }
            effective_retire = retire;
        } else {
            effective_retire = Vec::new();
            let folder = &mut self.ledger.folders[idx];
            if !folder.excluded_packages.is_empty() {
                folder.excluded_packages.clear();
                changed = true;
            }
            if !folder.silent_excluded_packages.is_empty() {
                folder.silent_excluded_packages.clear();
                changed = true;
            }
        }

        if self.ledger.folders[idx].photo_downloads_waiting {
            self.recover_photo_downloads(idx, Some(&walk));
        }
        let photo_walk =
            (opted_in && kinds.photos).then(|| PendingPhotoWalk::of(&walk, software_choice_epoch));
        self.ledger.folders[idx].pending_photo_walk = None;
        if shared_photo_path {
            self.ledger.folders[idx].pending_photo_walk = photo_walk;
        } else if let Some(photo_walk) = photo_walk
            && let Some(ps) = self.photo_states.get_mut(&folder_id)
            && photo_walk.follow_held_out(ps)
        {
            self.save_photo_state(&folder_id);
        }

        let mut seen_paths: BTreeSet<String> = BTreeSet::new();
        let mut inventory = self.ledger.folders[idx].inventory.clone();
        let mut new_candidates: Vec<WalkedFile> = Vec::new();
        let mut modified_candidates: Vec<WalkedFile> = Vec::new();
        let mut re_dehydrated_cloud: Vec<WalkedFile> = Vec::new();
        let mut unsettled_new: BTreeSet<String> = BTreeSet::new();
        let mut unsettled_paths: BTreeSet<String> = BTreeSet::new();

        for file in walk.files {
            // Every present entry — local OR online-only cloud placeholder — is
            // recorded as seen so dehydrating a file never emits a false Removed.
            seen_paths.insert(file.rel_path.clone());
            if file.is_placeholder {
                // Once a file is dehydrated on disk, drop any stale request or
                // pending-release entry so a later owner open/edit can never
                // inherit release ownership.
                let before_req = self.ledger.folders[idx].cloud_requested.len();
                self.ledger.folders[idx]
                    .cloud_requested
                    .retain(|r| r.rel_path != file.rel_path);
                let before_rel = self.ledger.folders[idx].pending_cloud_releases.len();
                self.ledger.folders[idx]
                    .pending_cloud_releases
                    .retain(|r| r.rel_path != file.rel_path);
                if self.ledger.folders[idx].cloud_requested.len() != before_req
                    || self.ledger.folders[idx].pending_cloud_releases.len() != before_rel
                {
                    changed = true;
                }
            } else {
                // If an app-downloaded file waiting for release was modified on disk,
                // it now belongs to the owner — drop it from pending releases.
                let before_rel = self.ledger.folders[idx].pending_cloud_releases.len();
                self.ledger.folders[idx].pending_cloud_releases.retain(|r| {
                    !(r.rel_path == file.rel_path
                        && (r.size_bytes != file.size_bytes || r.mtime_ns != file.mtime_ns))
                });
                if self.ledger.folders[idx].pending_cloud_releases.len() != before_rel {
                    changed = true;
                }
            }
            if !settled(now_ms, file.metadata.modified_ms, SETTLE_MS) {
                unsettled_paths.insert(file.rel_path.clone());
                if !self.ledger.folders[idx].files.contains_key(&file.rel_path) {
                    let sight = inventory.sight_ci(
                        &file.rel_path,
                        file.metadata.modified_ms,
                        now_ms,
                        false,
                    );
                    if file.is_placeholder {
                        inventory.skipped(&file.rel_path);
                    } else {
                        inventory.defer(&file.rel_path, sight);
                    }
                    unsettled_new.extend(file.file_id);
                }
                continue;
            }
            let mut content = self.ledger.folders[idx]
                .pending
                .iter()
                .filter(|ev| ev.rel_path == file.rel_path && ev.delivery == DeliveryMode::Content);
            let first = file.is_placeholder.then(|| content.next()).flatten();
            // Only an untried snapshot of the current file can be read again.
            let keep_windows = first.is_some_and(|ev| {
                ev.note_payload.is_some()
                    && (ev.tries > 0
                        || content.next().is_some()
                        || ev.content_hash.is_none()
                        || self.ledger.folders[idx]
                            .files
                            .get(&file.rel_path)
                            .is_none_or(|t| t.content_hash != ev.content_hash))
            });
            let has_pending_content = first.is_some();
            match self.ledger.folders[idx].files.get_mut(&file.rel_path) {
                None => new_candidates.push(file),
                Some(tracked) => {
                    if tracked.excluded_software_package {
                        tracked.excluded_software_package = false;
                        changed = true;
                    }
                    if file.is_placeholder && tracked.fetched_from_cloud {
                        // Already dehydrated on disk; no longer needs release.
                        tracked.fetched_from_cloud = false;
                        changed = true;
                    }
                    if keep_windows {
                        re_dehydrated_cloud.push(file);
                        continue;
                    }
                    // If a queued Content file or pending revision got dehydrated on
                    // disk before delivery, unwedge the queue and re-evaluate as a
                    // cloud candidate instead of stalling waiting/progress forever.
                    if file.is_placeholder
                        && (has_pending_content || tracked.pending_revision_save_ms.is_some())
                    {
                        let delivered = tracked.delivered_to_journal;
                        tracked.pending_revision_save_ms = None;
                        tracked.pending_revision_hash = None;
                        if has_pending_content {
                            let dropped_backfill = self.ledger.folders[idx]
                                .pending
                                .iter()
                                .filter(|ev| {
                                    ev.rel_path == file.rel_path
                                        && ev.delivery == DeliveryMode::Content
                                        && ev.backfill
                                })
                                .count() as u64;
                            self.ledger.folders[idx].pending.retain_mut(|ev| {
                                if ev.rel_path != file.rel_path
                                    || ev.delivery != DeliveryMode::Content
                                {
                                    return true;
                                }
                                // A rename still goes. Its text follows once the file is local.
                                ev.delivery = DeliveryMode::MetadataOnly;
                                ev.content_hash = None;
                                ev.note_payload = None;
                                ev.verb == ActivityVerb::Renamed
                            });
                            if dropped_backfill > 0 {
                                self.ledger.folders[idx].backfill_total = self.ledger.folders[idx]
                                    .backfill_total
                                    .saturating_sub(dropped_backfill);
                                if !self.ledger.folders[idx]
                                    .pending
                                    .iter()
                                    .any(|ev| ev.backfill)
                                {
                                    self.ledger.folders[idx].backfill_total = 0;
                                    self.ledger.folders[idx].backfill_done = 0;
                                }
                            }
                        }
                        if !delivered {
                            self.ledger.folders[idx].files.remove(&file.rel_path);
                        } else if let Some(t) =
                            self.ledger.folders[idx].files.get_mut(&file.rel_path)
                        {
                            // Keep delivered_to_journal=true while forcing re-ingest once hydrated,
                            // compared with what the journal has.
                            t.mtime_ns = t.mtime_ns.wrapping_sub(1);
                            t.content_hash.clone_from(&t.last_sent_hash);
                        }
                        if could_be_content_for_photo_path(
                            file.metadata.extension.as_deref(),
                            file.size_bytes,
                            file.is_screenshot,
                            kinds,
                            &self.supported,
                            shared_photo_path,
                        ) {
                            re_dehydrated_cloud.push(file);
                        }
                        changed = true;
                        continue;
                    }
                    if tracked.size_bytes != file.size_bytes || tracked.mtime_ns != file.mtime_ns {
                        modified_candidates.push(file);
                    }
                }
            }
        }

        // Only a complete listing may treat disappeared paths as renames or
        // deletions. Unrelated partial downloads (e.g. a leftover `.crdownload`
        // in Downloads) are skipped individually and must never suppress rename
        // or delete-before-send reconciliation for the rest of the folder. A file now
        // at a path that hasn't settled waits for the look that can match the two. What
        // is on a mounted disk that is out isn't gone.
        let disappeared_paths: Vec<String> = if walk.complete {
            self.ledger.folders[idx]
                .files
                .iter()
                .filter(|(rel, tracked)| {
                    !seen_paths.contains(*rel)
                        && !tracked.excluded_software_package
                        && (include_sw || !path_under_prefixes_ci(rel, &effective_retire))
                        && !blocked_prefixes
                            .iter()
                            .any(|sub| path_in_prefix_ci(rel, sub))
                        && tracked
                            .file_id
                            .as_ref()
                            .is_none_or(|id| !unsettled_new.contains(id))
                })
                .map(|(rel, _)| rel.clone())
                .collect()
        } else {
            Vec::new()
        };

        // Reclaim retired `excluded_software_package` entries only when the
        // package directory was actually removed from disk on a complete listing
        // and is not beneath any downed mount or unreachable directory.
        if !include_sw && walk.complete {
            let before_gc = self.ledger.folders[idx].files.len();
            self.ledger.folders[idx].files.retain(|rel, tracked| {
                if !tracked.excluded_software_package {
                    return true;
                }
                if seen_paths.contains(rel) {
                    return true;
                }
                if path_under_prefixes_ci(rel, &effective_retire) {
                    return true;
                }
                if blocked_prefixes
                    .iter()
                    .any(|sub| path_in_prefix_ci(rel, sub))
                {
                    return true;
                }
                false
            });
            if self.ledger.folders[idx].files.len() != before_gc {
                changed = true;
            }
        }

        // Match renames first: same stable file_id OR same (size, sha256).
        let mut matched_disappeared: BTreeSet<String> = BTreeSet::new();
        let mut remaining_new: Vec<WalkedFile> = Vec::new();

        let disappeared_sizes: BTreeSet<u64> = disappeared_paths
            .iter()
            .filter_map(|p| self.ledger.folders[idx].files.get(p).map(|t| t.size_bytes))
            .collect();

        // Reading files can take long, so a stopped look leaves the rest as it was, for
        // the next one to find.
        for cand in new_candidates {
            if is_stopped(stop) {
                return (changed, 0);
            }
            let mut matched_old: Option<String> = None;
            // 1. Stable file ID match (NTFS/ReFS file_id:creation_time)
            if let Some(ref cand_id) = cand.file_id {
                for old_rel in &disappeared_paths {
                    if matched_disappeared.contains(old_rel) {
                        continue;
                    }
                    if self.ledger.folders[idx]
                        .files
                        .get(old_rel)
                        .and_then(|old| old.file_id.as_deref())
                        == Some(cand_id.as_str())
                    {
                        matched_old = Some(old_rel.clone());
                        break;
                    }
                }
            }
            // 2. Content hash match (local files only — never read a cloud placeholder,
            //    and never full-read unselected photos when the shared photo path is active).
            let skip_photo_hash = (shared_photo_path || holds_photos)
                && !cand.is_screenshot
                && is_still_photo_ext(cand.metadata.extension.as_deref());
            if matched_old.is_none()
                && !cand.is_placeholder
                && !skip_photo_hash
                && disappeared_sizes.contains(&cand.size_bytes)
                && let Ok(cand_hash) = self
                    .platform
                    .read_file(&root, &cand.abs_path, self.supported.max_content_bytes)
                    .map(|b| sha256_hex(&b))
            {
                for old_rel in &disappeared_paths {
                    if matched_disappeared.contains(old_rel) {
                        continue;
                    }
                    if self.ledger.folders[idx]
                        .files
                        .get(old_rel)
                        .is_some_and(|old| {
                            old.size_bytes == cand.size_bytes
                                && old.content_hash.as_deref() == Some(cand_hash.as_str())
                        })
                    {
                        matched_old = Some(old_rel.clone());
                        break;
                    }
                }
            }

            if let Some(old_rel) = matched_old {
                matched_disappeared.insert(old_rel.clone());
                if self.ledger.folders[idx].refused_files.remove(&old_rel) {
                    self.ledger.folders[idx]
                        .refused_files
                        .insert(cand.rel_path.clone());
                }
                for req in &mut self.ledger.folders[idx].cloud_requested {
                    if req.rel_path == old_rel {
                        req.rel_path = cand.rel_path.clone();
                    }
                }
                if let Some(mut old_tracked) = self.ledger.folders[idx].files.remove(&old_rel) {
                    let was_delivered = old_tracked.delivered_to_journal;
                    let folder_id = self.ledger.folders[idx].id.clone();
                    let edited = old_tracked.file_id.is_some()
                        && old_tracked.file_id == cand.file_id
                        && (old_tracked.size_bytes != cand.size_bytes
                            || old_tracked.mtime_ns != cand.mtime_ns);
                    old_tracked.rel_path = cand.rel_path.clone();
                    old_tracked.file_id = cand.file_id.clone();
                    if !edited {
                        old_tracked.size_bytes = cand.size_bytes;
                        old_tracked.mtime_ns = cand.mtime_ns;
                    }

                    let folder = &mut self.ledger.folders[idx];
                    // Waiting changes follow the file. A rename still waiting keeps its
                    // time, because something new may be at the old name since. A note's
                    // text is queued again, after whatever last freed the new name.
                    let mut rename: Option<PendingEvent> = None;
                    let mut waiting_text: Option<PendingEvent> = None;
                    let (mut was_tried, mut backfill) = (false, false);
                    folder.pending.retain_mut(|ev| {
                        if ev.rel_path != old_rel || ev.verb == ActivityVerb::Removed {
                            return true;
                        }
                        let has_text =
                            ev.delivery == DeliveryMode::Content && ev.note_payload.is_some();
                        if has_text {
                            was_tried |= ev.tries > 0;
                            backfill |= ev.backfill;
                            if waiting_text
                                .as_ref()
                                .is_none_or(|held| held.event_ms <= ev.event_ms)
                            {
                                waiting_text = Some(ev.clone());
                            }
                        }
                        if ev.verb == ActivityVerb::Renamed {
                            rename = Some(ev.clone());
                            return false;
                        }
                        ev.rel_path = cand.rel_path.clone();
                        !has_text
                    });
                    if was_delivered {
                        let event_ms = rename.as_ref().map_or(now_ms, |held| held.event_ms);
                        let previous_path = rename
                            .and_then(|held| held.previous_path)
                            .unwrap_or(old_rel);
                        // Back at the name the journal knows, only its text can be new.
                        if previous_path != cand.rel_path {
                            let ev_stamp = self.platform.stamp_at(event_ms);
                            folder.pending.push(PendingEvent {
                                id: event_id_for(
                                    &folder_id,
                                    &cand.rel_path,
                                    ActivityVerb::Renamed,
                                    event_ms,
                                ),
                                rel_path: cand.rel_path.clone(),
                                previous_path: Some(previous_path),
                                verb: ActivityVerb::Renamed,
                                already_there: None,
                                kind: old_tracked.kind,
                                delivery: DeliveryMode::MetadataOnly,
                                event_ms,
                                observed_ms: now_ms,
                                offset_s: ev_stamp.offset_s,
                                window: ev_stamp.window(),
                                window_end_ms: ev_stamp.window_end_ms(),
                                metadata: cand.metadata.clone(),
                                content_hash: old_tracked.content_hash.clone(),
                                note_payload: None,
                                note_is_diff: false,
                                is_revision: false,
                                backfill: false,
                                retry_at_ms: None,
                                content_refused: false,
                                tries: 0,
                            });
                        }
                    }
                    folder.files.insert(cand.rel_path.clone(), old_tracked);
                    if let Some(held) = waiting_text {
                        queue_note_change(
                            folder,
                            &*self.platform,
                            now_ms,
                            NoteChange {
                                rel_path: cand.rel_path.clone(),
                                kind: held.kind,
                                text: held.note_payload,
                                content_hash: held.content_hash,
                                metadata: cand.metadata.clone(),
                                backfill,
                                was_tried,
                            },
                        );
                    }
                    if edited {
                        // The same file with other bytes is an edit under its new name.
                        modified_candidates.push(cand);
                    }
                    changed = true;
                }
            } else {
                remaining_new.push(cand);
            }
        }

        // Delete-before-send & removed events on unmatched disappeared paths
        // (runs ONLY when `walk.complete`).
        if walk.complete {
            // By now a request has followed its file to a new name.
            let before_req = self.ledger.folders[idx].cloud_requested.len();
            self.ledger.folders[idx]
                .cloud_requested
                .retain(|req| seen_paths.contains(&req.rel_path));
            if self.ledger.folders[idx].cloud_requested.len() != before_req {
                changed = true;
            }
            let folder_id = self.ledger.folders[idx].id.clone();
            for old_rel in disappeared_paths {
                if matched_disappeared.contains(&old_rel) {
                    continue;
                }
                let Some(old) = self.ledger.folders[idx].files.remove(&old_rel) else {
                    continue;
                };
                self.ledger.folders[idx].refused_files.remove(&old_rel);
                changed = true;
                let mut known_as = old_rel.clone();
                let mut left_ms = now_ms;
                self.ledger.folders[idx].pending.retain(|ev| {
                    if ev.rel_path != old_rel || ev.verb == ActivityVerb::Removed {
                        return true;
                    }
                    if let Some(from) = &ev.previous_path {
                        known_as.clone_from(from);
                        left_ms = ev.event_ms;
                    }
                    false
                });
                // The journal may still hold its text as a note after it became a document.
                let is_note = old.kind == FileKind::Note || old.last_note_text.is_some();
                // Another file has the name now. A note's removal still goes first, unless
                // the new one was already sent ahead of it, as earlier versions could.
                let folder = &self.ledger.folders[idx];
                let has_other = if is_note {
                    folder
                        .files
                        .get(&known_as)
                        .is_some_and(|other| other.delivered_to_journal)
                        && !folder.pending.iter().any(|ev| ev.rel_path == known_as)
                } else {
                    seen_paths.contains(&known_as)
                };
                if !old.delivered_to_journal {
                    changed = true;
                } else if !old.excluded_before_span && !has_other {
                    // Say it for the name the journal knows. A note's goes at the time it
                    // left that name, before anything new there.
                    let ev_ms = if is_note { left_ms } else { now_ms };
                    let ev_stamp = self.platform.stamp_at(ev_ms);
                    let event_id =
                        event_id_for(&folder_id, &known_as, ActivityVerb::Removed, ev_ms);
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id,
                        rel_path: known_as,
                        previous_path: None,
                        verb: ActivityVerb::Removed,
                        already_there: None,
                        kind: old.kind,
                        delivery: DeliveryMode::MetadataOnly,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_stamp.window(),
                        window_end_ms: ev_stamp.window_end_ms(),
                        metadata: PlatformMetadata {
                            size_bytes: old.size_bytes,
                            modified_ms: now_ms,
                            created_ms: None,
                            extension: extension_lower(Path::new(&old_rel)),
                            mime: None,
                            origin_url: None,
                            referrer_url: None,
                            origin_domain: None,
                            zone_id: None,
                        },
                        content_hash: None,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill: false,
                        retry_at_ms: None,
                        content_refused: false,
                        tries: 0,
                    });
                    changed = true;
                }
            }
            let folder = &mut self.ledger.folders[idx];
            let before_refused = folder.refused_files.len();
            let files = &folder.files;
            folder.refused_files.retain(|rel| {
                seen_paths.contains(rel)
                    || files.contains_key(rel)
                    || blocked_prefixes
                        .iter()
                        .any(|sub| path_in_prefix_ci(rel, sub))
            });
            if folder.refused_files.len() != before_refused {
                changed = true;
            }
        }

        let mut cloud_candidates: Vec<WalkedFile> = re_dehydrated_cloud;
        let span_from_ms = self.ledger.folders[idx].span_from_ms;
        let sw_span_prefixes: Vec<String> = self.ledger.folders[idx]
            .software_span_prefixes
            .iter()
            .cloned()
            .collect();
        let folder_id = self.ledger.folders[idx].id.clone();
        // When each path was last left, whether or not that has gone yet.
        let mut left_ms = self.ledger.folders[idx].left_names.clone();
        left_ms.extend(
            self.ledger.folders[idx]
                .pending
                .iter()
                .filter_map(|ev| match ev.verb {
                    ActivityVerb::Removed => Some((ev.rel_path.clone(), ev.event_ms)),
                    ActivityVerb::Renamed => Some((ev.previous_path.clone()?, ev.event_ms)),
                    _ => None,
                }),
        );

        // Newly appeared files.
        for file in remaining_new {
            if is_stopped(stop) {
                return (changed, 0);
            }
            let under_sw_span = !sw_span_prefixes.is_empty()
                && path_under_prefixes_ci(&file.rel_path, &sw_span_prefixes);
            let sight =
                inventory.sight_ci(&file.rel_path, file.metadata.modified_ms, now_ms, false);
            inventory.settled(&file.rel_path);
            if under_sw_span && span_from_ms.is_some_and(|from| file.metadata.modified_ms < from) {
                self.ledger.folders[idx].files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        file_id: file.file_id,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind: FileKind::Other,
                        delivery: DeliveryMode::Ignore,
                        delivered_to_journal: false,
                        excluded_before_span: true,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                        fetched_from_cloud: false,
                    },
                );
                changed = true;
                continue;
            }
            if file.is_placeholder {
                if span_from_ms.is_some_and(|from| file.metadata.modified_ms < from) {
                    self.ledger.folders[idx].files.insert(
                        file.rel_path.clone(),
                        TrackedFile {
                            rel_path: file.rel_path,
                            file_id: file.file_id,
                            size_bytes: file.size_bytes,
                            mtime_ns: file.mtime_ns,
                            content_hash: None,
                            kind: FileKind::Other,
                            delivery: DeliveryMode::Ignore,
                            delivered_to_journal: false,
                            excluded_before_span: true,
                            excluded_software_package: false,
                            last_sent_hash: None,
                            last_note_text: None,
                            last_note_ms: None,
                            pending_revision_save_ms: None,
                            pending_revision_hash: None,
                            fetched_from_cloud: false,
                        },
                    );
                    changed = true;
                    continue;
                }
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    if under_sw_span {
                        inventory.defer(&file.rel_path, sight);
                    }
                    cloud_candidates.push(file);
                    continue;
                }
                let (kind, delivery) = classify_file_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                );
                if delivery == DeliveryMode::Ignore {
                    continue;
                }
                let ev_ms = sight.at_ms;
                let ev_stamp = self.platform.stamp_at(ev_ms);
                let window_end_ms = ev_stamp.window_end_ms();
                let is_backfill = under_sw_span && window_end_ms <= now_ms;
                let event_id = event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms);
                self.ledger.folders[idx].pending.push(PendingEvent {
                    id: event_id,
                    rel_path: file.rel_path.clone(),
                    previous_path: None,
                    verb: ActivityVerb::Added,
                    already_there: sight.already_there,
                    kind,
                    delivery,
                    event_ms: ev_ms,
                    observed_ms: now_ms,
                    offset_s: ev_stamp.offset_s,
                    window: ev_stamp.window(),
                    window_end_ms,
                    metadata: file.metadata,
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill: is_backfill,
                    retry_at_ms: None,
                    content_refused: false,
                    tries: 0,
                });
                if is_backfill {
                    self.ledger.folders[idx].backfill_total =
                        self.ledger.folders[idx].backfill_total.saturating_add(1);
                }
                self.ledger.folders[idx].files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        file_id: file.file_id,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind,
                        delivery,
                        delivered_to_journal: false,
                        excluded_before_span: false,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                        fetched_from_cloud: false,
                    },
                );
                changed = true;
                continue;
            }

            let arrived_from_cloud = take_cloud_requested(
                &mut self.ledger.folders[idx].cloud_requested,
                &file.rel_path,
                file.size_bytes,
                file.mtime_ns,
            );
            let note_bytes =
                if needs_text_sample(file.metadata.extension.as_deref(), &self.supported)
                    && file.size_bytes <= self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT)
                {
                    match self.platform.read_file(
                        &root,
                        &file.abs_path,
                        self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT),
                    ) {
                        Ok(bytes) => Some(bytes),
                        Err(err) if arrived_from_cloud || is_in_use(&err) => {
                            // What it is can't be told yet. Nothing is recorded, so the
                            // next look finds it again, and a copy this app downloaded is
                            // still its own to free.
                            if arrived_from_cloud {
                                self.ledger.folders[idx]
                                    .cloud_requested
                                    .push(CloudRequestedFile {
                                        rel_path: file.rel_path,
                                        size_bytes: file.size_bytes,
                                        mtime_ns: file.mtime_ns,
                                    });
                            }
                            continue;
                        }
                        Err(_) => None,
                    }
                } else {
                    None
                };
            let (kind, delivery) = classify_file_for_photo_path(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
                shared_photo_path,
            );
            if delivery == DeliveryMode::Ignore {
                if arrived_from_cloud {
                    // Remember this inspected cloud file so we do not re-download
                    // it on every scan, and queue off-lock release of our local copy.
                    let rel_for_release = file.rel_path.clone();
                    self.ledger.folders[idx].files.insert(
                        file.rel_path.clone(),
                        TrackedFile {
                            rel_path: file.rel_path,
                            file_id: file.file_id,
                            size_bytes: file.size_bytes,
                            mtime_ns: file.mtime_ns,
                            content_hash: None,
                            kind,
                            delivery: DeliveryMode::Ignore,
                            delivered_to_journal: false,
                            excluded_before_span: false,
                            excluded_software_package: false,
                            last_sent_hash: None,
                            last_note_text: None,
                            last_note_ms: None,
                            pending_revision_save_ms: None,
                            pending_revision_hash: None,
                            fetched_from_cloud: true,
                        },
                    );
                    queue_cloud_release(
                        &mut self.ledger.folders[idx].pending_cloud_releases,
                        rel_for_release,
                        file.size_bytes,
                        file.mtime_ns,
                    );
                    changed = true;
                }
                continue;
            }
            let is_held = holds_photos && kind == FileKind::Photo;
            let content_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    self.platform
                        .read_file(&root, &file.abs_path, self.supported.max_content_bytes)
                        .map(|b| sha256_hex(&b))
                        .ok()
                }
            } else {
                None
            };
            let note_text = if kind == FileKind::Note && delivery == DeliveryMode::Content {
                note_bytes
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(str::to_owned)
            } else {
                None
            };
            let left = left_ms
                .get(&file.rel_path)
                .filter(|_| kind == FileKind::Note)
                .copied();
            let ev_ms = change_ms(sight.at_ms, left, now_ms);
            let ev_stamp = self.platform.stamp_at(ev_ms);
            let window_end_ms = ev_stamp.window_end_ms();
            let event_id = event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms);
            let is_backfill = (arrived_from_cloud
                && window_end_ms <= now_ms
                && self.ledger.folders[idx].backfill_total > 0)
                || (under_sw_span && window_end_ms <= now_ms);
            if is_backfill {
                self.ledger.folders[idx].backfill_total =
                    self.ledger.folders[idx].backfill_total.saturating_add(1);
            }

            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id,
                rel_path: file.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Added,
                already_there: sight.already_there,
                kind,
                delivery,
                event_ms: ev_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_stamp.window(),
                window_end_ms,
                metadata: file.metadata,
                content_hash: content_hash.clone(),
                note_payload: note_text,
                note_is_diff: false,
                is_revision: false,
                backfill: is_backfill,
                retry_at_ms: None,
                content_refused: false,
                tries: 0,
            });
            self.ledger.folders[idx].files.insert(
                file.rel_path.clone(),
                TrackedFile {
                    rel_path: file.rel_path,
                    file_id: file.file_id,
                    size_bytes: file.size_bytes,
                    mtime_ns: file.mtime_ns,
                    content_hash,
                    kind,
                    delivery,
                    delivered_to_journal: false,
                    excluded_before_span: false,
                    excluded_software_package: false,
                    last_sent_hash: None,
                    last_note_text: None,
                    last_note_ms: None,
                    pending_revision_save_ms: None,
                    pending_revision_hash: None,
                    fetched_from_cloud: arrived_from_cloud,
                },
            );
            changed = true;
        }

        // Modified files: note edits coalesce in the 5-minute window; already-delivered
        // documents/transcripts enter the one-hour revision cool-down.
        for file in modified_candidates {
            if is_stopped(stop) {
                return (changed, 0);
            }
            // Keep out-of-range excluded files excluded if a cloud metadata touch
            // leaves them older than span_from_ms.
            if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path)
                && tracked.excluded_before_span
                && span_from_ms.is_some_and(|from| file.metadata.modified_ms < from)
            {
                tracked.size_bytes = file.size_bytes;
                tracked.mtime_ns = file.mtime_ns;
                changed = true;
                continue;
            }
            if file.is_placeholder {
                // One-shot delivered photos/screenshots do not emit revisions on mtime drift.
                if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path)
                    && tracked.delivered_to_journal
                    && matches!(tracked.kind, FileKind::Photo | FileKind::Screenshot)
                {
                    tracked.size_bytes = file.size_bytes;
                    tracked.mtime_ns = file.mtime_ns;
                    changed = true;
                    continue;
                }
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    // Keep prior size/mtime in ledger until hydrated so the next
                    // scan after download still processes the change.
                    cloud_candidates.push(file);
                    continue;
                }
                let (kind, delivery) = classify_file_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                );
                let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) else {
                    continue;
                };
                tracked.file_id = file.file_id;
                tracked.size_bytes = file.size_bytes;
                tracked.mtime_ns = file.mtime_ns;
                tracked.kind = kind;
                tracked.delivery = delivery;
                tracked.excluded_before_span = false;
                tracked.fetched_from_cloud = false;
                if delivery == DeliveryMode::MetadataOnly {
                    let ev_ms = file.metadata.modified_ms.min(now_ms);
                    let ev_stamp = self.platform.stamp_at(ev_ms);
                    let ev_window = ev_stamp.window();
                    let ev_window_end = ev_stamp.window_end_ms();
                    let backfill = replace_with_details(
                        &mut self.ledger.folders[idx],
                        &file.rel_path,
                        &ev_window,
                    );
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Edited, ev_ms),
                        rel_path: file.rel_path.clone(),
                        previous_path: None,
                        verb: ActivityVerb::Edited,
                        already_there: None,
                        kind,
                        delivery: DeliveryMode::MetadataOnly,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_window,
                        window_end_ms: ev_window_end,
                        metadata: file.metadata,
                        content_hash: None,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill,
                        retry_at_ms: None,
                        content_refused: false,
                        tries: 0,
                    });
                }
                changed = true;
                continue;
            }

            let arrived_from_cloud = take_cloud_requested(
                &mut self.ledger.folders[idx].cloud_requested,
                &file.rel_path,
                file.size_bytes,
                file.mtime_ns,
            );
            // A file that can't be read just now is left as it was, download and all, for
            // the next look to find.
            let request = arrived_from_cloud.then(|| CloudRequestedFile {
                rel_path: file.rel_path.clone(),
                size_bytes: file.size_bytes,
                mtime_ns: file.mtime_ns,
            });
            let note_bytes =
                if needs_text_sample(file.metadata.extension.as_deref(), &self.supported)
                    && file.size_bytes <= self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT)
                {
                    match self.platform.read_file(
                        &root,
                        &file.abs_path,
                        self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT),
                    ) {
                        Ok(bytes) => Some(bytes),
                        Err(_) => {
                            self.ledger.folders[idx].cloud_requested.extend(request);
                            continue;
                        }
                    }
                } else {
                    None
                };
            let (kind, delivery) = classify_file_for_photo_path(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
                shared_photo_path,
            );
            if delivery == DeliveryMode::Ignore {
                changed |= drop_unreadable(&mut self.ledger.folders[idx], &file.rel_path);
                if self.ledger.folders[idx]
                    .refused_files
                    .remove(&file.rel_path)
                {
                    changed = true;
                }
                if arrived_from_cloud {
                    if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) {
                        tracked.file_id = file.file_id;
                        tracked.size_bytes = file.size_bytes;
                        tracked.mtime_ns = file.mtime_ns;
                        tracked.kind = kind;
                        tracked.delivery = DeliveryMode::Ignore;
                        tracked.fetched_from_cloud = true;
                    }
                    queue_cloud_release(
                        &mut self.ledger.folders[idx].pending_cloud_releases,
                        file.rel_path.clone(),
                        file.size_bytes,
                        file.mtime_ns,
                    );
                    changed = true;
                }
                continue;
            }
            let is_held = holds_photos && kind == FileKind::Photo;
            let new_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    match self.platform.read_file(
                        &root,
                        &file.abs_path,
                        self.supported.max_content_bytes,
                    ) {
                        Ok(bytes) => Some(sha256_hex(&bytes)),
                        Err(_) => {
                            self.ledger.folders[idx].cloud_requested.extend(request);
                            continue;
                        }
                    }
                }
            } else {
                None
            };

            let original = self.ledger.folders[idx]
                .pending
                .iter()
                .find(|ev| ev.rel_path == file.rel_path && ev.verb == ActivityVerb::Added)
                .map(|ev| (ev.already_there, ev.event_ms));
            let is_waiting = self.ledger.folders[idx]
                .pending
                .iter()
                .any(|ev| ev.rel_path == file.rel_path && ev.delivery == DeliveryMode::Content);
            let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) else {
                continue;
            };
            changed = true;
            tracked.fill_last_note_ms();
            tracked.file_id = file.file_id;
            tracked.size_bytes = file.size_bytes;
            tracked.mtime_ns = file.mtime_ns;
            tracked.kind = kind;
            tracked.delivery = delivery;
            tracked.excluded_before_span = false;
            // Local edits belong to the owner; only freshly cloud-fetched updates
            // remain owned for release by this app.
            tracked.fetched_from_cloud = arrived_from_cloud;

            if new_hash.is_some() && new_hash == tracked.content_hash {
                if arrived_from_cloud {
                    queue_cloud_release(
                        &mut self.ledger.folders[idx].pending_cloud_releases,
                        file.rel_path.clone(),
                        file.size_bytes,
                        file.mtime_ns,
                    );
                    changed = true;
                }
                continue;
            }
            tracked.content_hash = new_hash.clone();

            let ev_ms = match original {
                Some((Some(false), at))
                    if delivery == DeliveryMode::Content && !tracked.delivered_to_journal =>
                {
                    at
                }
                _ => file.metadata.modified_ms.min(now_ms),
            };
            let ev_stamp = self.platform.stamp_at(ev_ms);
            let ev_window = ev_stamp.window();
            let ev_window_end = ev_stamp.window_end_ms();

            match (kind, delivery, tracked.delivered_to_journal) {
                (FileKind::Note, DeliveryMode::Content, _) => {
                    let folder = &mut self.ledger.folders[idx];
                    queue_note_change(
                        folder,
                        &*self.platform,
                        now_ms,
                        NoteChange {
                            rel_path: file.rel_path.clone(),
                            kind: FileKind::Note,
                            text: note_bytes.and_then(|bytes| String::from_utf8(bytes).ok()),
                            content_hash: new_hash,
                            metadata: file.metadata,
                            backfill: false,
                            was_tried: false,
                        },
                    );
                    if arrived_from_cloud
                        && !folder.pending.iter().any(|ev| ev.rel_path == file.rel_path)
                    {
                        queue_cloud_release(
                            &mut folder.pending_cloud_releases,
                            file.rel_path.clone(),
                            file.size_bytes,
                            file.mtime_ns,
                        );
                    }
                    folder.refused_files.remove(&file.rel_path);
                    changed = true;
                }
                (FileKind::Document | FileKind::Transcript, DeliveryMode::Content, true) => {
                    if new_hash.as_deref() == tracked.last_sent_hash.as_deref() {
                        tracked.pending_revision_save_ms = None;
                        tracked.pending_revision_hash = None;
                        if arrived_from_cloud {
                            queue_cloud_release(
                                &mut self.ledger.folders[idx].pending_cloud_releases,
                                file.rel_path.clone(),
                                file.size_bytes,
                                file.mtime_ns,
                            );
                        }
                    } else {
                        tracked.pending_revision_save_ms = Some(ev_ms);
                        tracked.pending_revision_hash = new_hash;
                    }
                    self.ledger.folders[idx]
                        .pending
                        .retain(|ev| ev.rel_path != file.rel_path || !ev.is_revision);
                    self.ledger.folders[idx]
                        .refused_files
                        .remove(&file.rel_path);
                    changed = true;
                }
                // A picture is only sent once, as it is when it goes.
                (_, DeliveryMode::Content, false)
                    if is_waiting || !matches!(kind, FileKind::Photo | FileKind::Screenshot) =>
                {
                    self.ledger.folders[idx]
                        .pending
                        .retain(|ev| ev.rel_path != file.rel_path);
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms),
                        rel_path: file.rel_path.clone(),
                        previous_path: None,
                        verb: ActivityVerb::Added,
                        already_there: original.map_or(Some(true), |(known, _)| known),
                        kind,
                        delivery: DeliveryMode::Content,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_window,
                        window_end_ms: ev_window_end,
                        metadata: file.metadata,
                        content_hash: new_hash,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill: false,
                        retry_at_ms: None,
                        content_refused: false,
                        tries: 0,
                    });
                    self.ledger.folders[idx]
                        .refused_files
                        .remove(&file.rel_path);
                    changed = true;
                }
                (_, DeliveryMode::MetadataOnly, _) => {
                    let backfill = replace_with_details(
                        &mut self.ledger.folders[idx],
                        &file.rel_path,
                        &ev_window,
                    );
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Edited, ev_ms),
                        rel_path: file.rel_path.clone(),
                        previous_path: None,
                        verb: ActivityVerb::Edited,
                        already_there: None,
                        kind,
                        delivery: DeliveryMode::MetadataOnly,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_window,
                        window_end_ms: ev_window_end,
                        metadata: file.metadata,
                        content_hash: None,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill,
                        retry_at_ms: None,
                        content_refused: false,
                        tries: 0,
                    });
                    self.ledger.folders[idx]
                        .refused_files
                        .remove(&file.rel_path);
                    changed = true;
                }
                _ => {
                    if arrived_from_cloud {
                        queue_cloud_release(
                            &mut self.ledger.folders[idx].pending_cloud_releases,
                            file.rel_path.clone(),
                            file.size_bytes,
                            file.mtime_ns,
                        );
                        changed = true;
                    }
                }
            }
        }

        self.ledger.folders[idx].last_checked_ms = Some(now_ms);
        self.ledger.folders[idx].last_walk_complete = walk.complete;

        // Earlier versions could leave a change behind at a name its note had moved on
        // from. It can never go, and would hold every later change to that note. The
        // last text goes with the note that has it.
        if walk.complete {
            let folder = &mut self.ledger.folders[idx];
            let before = folder.pending.len();
            let files = &folder.files;
            let mut left_texts: BTreeMap<String, PendingEvent> = BTreeMap::new();
            folder.pending.retain(|ev| {
                let is_kept = ev.kind != FileKind::Note
                    || ev.verb == ActivityVerb::Removed
                    || files.contains_key(&ev.rel_path);
                if !is_kept
                    && ev.note_payload.is_some()
                    && left_texts
                        .get(&ev.rel_path)
                        .is_none_or(|held| held.event_ms <= ev.event_ms)
                {
                    left_texts.insert(ev.rel_path.clone(), ev.clone());
                }
                is_kept
            });
            changed |= folder.pending.len() != before;
            for held in left_texts.into_values() {
                let moved_to = folder
                    .files
                    .values()
                    .filter(|t| t.kind == FileKind::Note && t.content_hash == held.content_hash)
                    // Not a copy of it that has already gone.
                    .min_by_key(|t| t.last_sent_hash == t.content_hash);
                let Some(rel_path) = moved_to.map(|t| t.rel_path.clone()) else {
                    continue;
                };
                queue_note_change(
                    folder,
                    &*self.platform,
                    now_ms,
                    NoteChange {
                        kind: held.kind,
                        rel_path,
                        text: held.note_payload,
                        content_hash: held.content_hash,
                        metadata: held.metadata,
                        backfill: held.backfill,
                        was_tried: held.tries > 0,
                    },
                );
            }
        }

        let folder = &mut self.ledger.folders[idx];
        let clearable_prefixes: Vec<String> = if include_sw {
            folder
                .software_span_prefixes
                .iter()
                .filter(|prefix| {
                    !prefix_overlaps_blocked_ci(prefix, &blocked_prefixes)
                        && !unsettled_paths
                            .iter()
                            .any(|rel| path_in_prefix_ci(rel, prefix))
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let clearable_set: BTreeSet<&str> = clearable_prefixes.iter().map(String::as_str).collect();
        let mut finish_outside = blocked_prefixes;
        if !include_sw {
            finish_outside.extend(effective_retire.iter().cloned());
        } else {
            for prefix in &folder.software_span_prefixes {
                if !clearable_set.contains(prefix.as_str()) {
                    finish_outside.insert(prefix.clone());
                }
            }
        }
        inventory.finish(
            now_ms,
            walk.complete,
            &finish_outside,
            &seen_paths,
            |path| folder.files.contains_key(path),
        );
        for prefix in &clearable_prefixes {
            let before_gc = folder.files.len();
            folder.files.retain(|rel, tracked| {
                !(tracked.excluded_software_package
                    && path_in_prefix_ci(rel, prefix)
                    && !seen_paths.contains(rel))
            });
            if folder.files.len() != before_gc {
                changed = true;
            }
            if folder.software_span_prefixes.remove(prefix) {
                changed = true;
            }
            inventory.cover_prefix_ci(prefix);
        }
        if inventory != folder.inventory {
            folder.inventory = inventory;
        }
        let persisted_fp = self
            .persisted_inventory
            .borrow()
            .get(&folder.id)
            .copied()
            .flatten();
        match inspect_inventory(&folder.inventory) {
            Ok(new_fp) => {
                let needs_persist = match persisted_fp {
                    None => true,
                    Some(prev_fp) => {
                        prev_fp.structural_digest != new_fp.structural_digest
                            || match (prev_fp.through, new_fp.through) {
                                (None, None) => false,
                                (None, Some(_)) | (Some(_), None) => true,
                                (Some(prev_t), Some(new_t)) => {
                                    new_t < prev_t
                                        || new_t.saturating_sub(prev_t)
                                            >= INVENTORY_THROUGH_CHECKPOINT_MS
                                }
                            }
                    }
                };
                if needs_persist {
                    changed = true;
                } else if persisted_fp.is_some_and(|p| p.through != new_fp.through) {
                    self.deferred_inventory_through.set(true);
                }
            }
            Err(()) => {
                tracing::warn!(
                    folder_id = %folder.id,
                    "inventory structural inspection failed; persisting ledger immediately"
                );
                changed = true;
            }
        }
        let cloud_waiting = cloud_candidates.len() as u64;
        let cloud_waiting_bytes = cloud_candidates
            .iter()
            .map(|f| f.size_bytes)
            .fold(0u64, u64::saturating_add);
        let downloads_enabled = self.ledger.folders[idx].downloads_from_cloud;
        let folder_mode = self.ledger.folders[idx].mode;
        self.ledger.folders[idx].cloud_waiting = cloud_waiting;
        self.ledger.folders[idx].cloud_waiting_bytes = cloud_waiting_bytes;
        self.ledger.folders[idx].cloud_pause_reason =
            if downloads_enabled && cloud_waiting > 0 && folder_mode == FolderMode::On {
                pause_reason
            } else {
                CloudDownloadPauseReason::None
            };

        let mut hydrated = 0usize;
        if allow_cloud_fetch
            && downloads_enabled
            && folder_mode == FolderMode::On
            && !cloud_candidates.is_empty()
        {
            self.cloud_file_set_aside.retain(|_, until| *until > now_ms);
            if now_ms >= self.cloud_fetch_paused_until_ms {
                cloud_candidates.sort_by(|a, b| {
                    b.metadata
                        .modified_ms
                        .cmp(&a.metadata.modified_ms)
                        .then_with(|| a.rel_path.cmp(&b.rel_path))
                });
                let batch_start = Instant::now();
                for cand in cloud_candidates {
                    if hydrated >= CLOUD_MAX_FILES_PER_CHECK
                        || batch_start.elapsed() >= CLOUD_CHECK_BUDGET
                    {
                        break;
                    }
                    if is_stopped(stop) {
                        break;
                    }
                    if hydrated > 0 {
                        let mid_pause = self.platform.cloud_download_pause_reason();
                        if mid_pause != CloudDownloadPauseReason::None {
                            self.ledger.folders[idx].cloud_pause_reason = mid_pause;
                            break;
                        }
                    }
                    if self
                        .cloud_file_set_aside
                        .get(&(folder_id.clone(), cand.rel_path.clone()))
                        .is_some_and(|&until| until > now_ms)
                    {
                        continue;
                    }
                    if self.ledger.folders[idx]
                        .pending
                        .iter()
                        .any(|ev| ev.rel_path == cand.rel_path && needs_its_file(ev))
                    {
                        continue;
                    }
                    if holds_photos
                        && !could_be_content_for_photo_path(
                            cand.metadata.extension.as_deref(),
                            cand.size_bytes,
                            cand.is_screenshot,
                            kinds,
                            &self.supported,
                            true,
                        )
                    {
                        continue;
                    }
                    match self.platform.fetch_from_cloud(
                        &root,
                        &cand.abs_path,
                        CLOUD_PER_FILE_TIMEOUT,
                    ) {
                        CloudFetchOutcome::Downloaded => {
                            let (req_size, req_mtime_ns) = fs::symlink_metadata(&cand.abs_path)
                                .ok()
                                .map(|m| {
                                    let mt = m
                                        .modified()
                                        .ok()
                                        .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
                                            Ok(d) => d.as_nanos() as i128,
                                            Err(e) => -(e.duration().as_nanos() as i128),
                                        })
                                        .unwrap_or(cand.mtime_ns);
                                    (m.len(), mt)
                                })
                                .unwrap_or((cand.size_bytes, cand.mtime_ns));
                            if let Some(file) =
                                self.ledger.folders[idx].files.get_mut(&cand.rel_path)
                            {
                                // Revisit even an unchanged file to account for this download.
                                file.mtime_ns = file.mtime_ns.wrapping_sub(1);
                            }
                            self.ledger.folders[idx]
                                .cloud_requested
                                .retain(|r| r.rel_path != cand.rel_path);
                            self.ledger.folders[idx]
                                .cloud_requested
                                .push(CloudRequestedFile {
                                    rel_path: cand.rel_path,
                                    size_bytes: req_size,
                                    mtime_ns: req_mtime_ns,
                                });
                            // Persist immediately so a crash mid-batch never
                            // loses release ownership for this downloaded copy.
                            let _ = self.save();
                            hydrated += 1;
                            changed = true;
                        }
                        CloudFetchOutcome::AlreadyLocal => {
                            // Never claim release ownership of an already-local file.
                            hydrated += 1;
                        }
                        CloudFetchOutcome::Failed => {
                            let fail_ms = self.platform.now_ms();
                            self.cloud_file_set_aside.insert(
                                (folder_id.clone(), cand.rel_path),
                                fail_ms.saturating_add(CLOUD_FILE_SET_ASIDE_MS),
                            );
                            self.cloud_fetch_paused_until_ms =
                                fail_ms.saturating_add(CLOUD_FAILURE_BACKOFF_MS);
                            break;
                        }
                    }
                }
            }
        }

        (changed, hydrated)
    }

    fn enqueue_due_revisions(&mut self, idx: usize, now_ms: i64) -> bool {
        let mut changed = false;
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let folder = &mut self.ledger.folders[idx];
        for tracked in folder.files.values_mut() {
            let Some(save_ms) = tracked.pending_revision_save_ms else {
                continue;
            };
            if now_ms.saturating_sub(save_ms) < self.supported.document_revision_cooldown_ms {
                continue;
            }
            let rel_path = tracked.rel_path.clone();
            let abs_path = join_rel_path(&folder.path, &rel_path);
            let Ok(handle) = self.platform.open_file(&folder.path, &abs_path) else {
                continue;
            };
            let Ok(fs_meta) = handle.metadata() else {
                continue;
            };
            let metadata = collect_metadata(&folder.path, &abs_path, &fs_meta, &*self.platform);
            // The journal may have recognized a new kind during the wait. Check
            // only this confirmed revision, even during setup for a new journal.
            let ext = metadata.extension.as_deref();
            let limit = self.supported.max_content_bytes.min(TEXT_SAMPLE_LIMIT);
            let sample = if needs_text_sample(ext, &self.supported) && metadata.size_bytes <= limit
            {
                let Ok(bytes) = self.platform.read_file(&folder.path, &abs_path, limit) else {
                    continue;
                };
                if tracked
                    .pending_revision_hash
                    .as_ref()
                    .is_some_and(|hash| *hash != sha256_hex(&bytes))
                {
                    continue;
                }
                Some(bytes)
            } else {
                None
            };
            let (kind, delivery) = classify_file_for_photo_path(
                ext,
                metadata.size_bytes,
                false,
                sample.as_deref(),
                folder.kinds,
                &self.supported,
                shared_photo_path,
            );
            tracked.pending_revision_save_ms = None;
            let rev_hash = tracked.pending_revision_hash.take();
            tracked.kind = kind;
            tracked.delivery = delivery;
            changed = true;
            if delivery == DeliveryMode::Ignore {
                if tracked.fetched_from_cloud {
                    queue_cloud_release(
                        &mut folder.pending_cloud_releases,
                        rel_path,
                        tracked.size_bytes,
                        tracked.mtime_ns,
                    );
                }
                continue;
            }
            let ev_stamp = self.platform.stamp_at(save_ms);
            let event_id = event_id_for(&folder.id, &rel_path, ActivityVerb::Revised, save_ms);
            folder.pending.push(PendingEvent {
                id: event_id,
                rel_path,
                previous_path: None,
                verb: ActivityVerb::Revised,
                already_there: None,
                kind,
                delivery,
                event_ms: save_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_stamp.window(),
                window_end_ms: ev_stamp.window_end_ms(),
                metadata,
                content_hash: rev_hash.filter(|_| delivery == DeliveryMode::Content),
                note_payload: None,
                note_is_diff: false,
                is_revision: true,
                backfill: false,
                retry_at_ms: None,
                content_refused: false,
                tries: 0,
            });
        }

        changed
    }

    /// Pick the next ready five-minute segment across all `On` folders
    /// (newest window first, honoring Band 4 newest-first backfill ordering).
    /// Returns `None` while paused by the computer or when no window is closed/due.
    pub fn next_delivery(&mut self, computer_paused: bool) -> Option<SegmentDelivery> {
        if computer_paused {
            return None;
        }
        let now_ms = self.platform.now_ms();
        let mut windows: BTreeMap<(Window, usize), Vec<&PendingEvent>> = BTreeMap::new();
        for (idx, folder) in self.ledger.folders.iter().enumerate() {
            if !folder.can_deliver_changes() {
                continue;
            }
            for event in ready_changes(&folder.pending, now_ms, self.holds_photos(folder)) {
                windows
                    .entry((event.window.clone(), idx))
                    .or_default()
                    .push(event);
            }
        }
        windows
            .into_iter()
            .rev()
            .find_map(|((window, idx), events)| {
                self.select_window(&self.ledger.folders[idx], window, events)
            })
    }

    fn select_window<'a>(
        &self,
        folder: &'a FolderRecord,
        window: Window,
        mut events: Vec<&'a PendingEvent>,
    ) -> Option<SegmentDelivery> {
        // Only a complete scan may infer a removal. A change whose file isn't there
        // (or not local for content) waits for the next one.
        let is_present = |ev: &PendingEvent| {
            ev.verb == ActivityVerb::Removed
                || self.platform.path_present(
                    &folder.path,
                    &join_rel_path(&folder.path, &ev.rel_path),
                    ev.delivery == DeliveryMode::Content,
                )
        };
        if let Some(stuck) = stuck_note(&events, &folder.pending).filter(|ev| is_present(ev)) {
            events = vec![stuck];
        }

        // Paths of notes with a change left out here: their newer ones wait too.
        let mut waiting: BTreeSet<&str> = BTreeSet::new();
        let mut selected_events: Vec<PendingEvent> = Vec::with_capacity(events.len().min(256));
        let mut staged_files = Vec::new();
        let mut staged_bytes = 0u64;
        for ev in events {
            // Bounded well below the wire line/byte caps, including two long origin URLs per row.
            if selected_events.len() >= 256 {
                break;
            }
            let is_note = ev.kind == FileKind::Note || ev.note_payload.is_some();
            let has_room = ev.delivery != DeliveryMode::Content
                || (staged_files.len() < MAX_UPLOAD_CONTENT_PARTS
                    && staged_bytes.saturating_add(ev.metadata.size_bytes) <= MAX_CONTENT_BYTES);
            if !has_room
                || ((is_note || follows_a_note(ev))
                    && note_paths(ev).any(|path| waiting.contains(path)))
                || !is_present(ev)
            {
                if is_note {
                    waiting.extend(note_paths(ev));
                }
                continue;
            }
            if ev.delivery != DeliveryMode::Content {
                selected_events.push(ev.clone());
                continue;
            }
            let ext = ev.metadata.extension.as_deref().unwrap_or("");
            let needs_image_convert = matches!(ev.kind, FileKind::Screenshot | FileKind::Photo)
                && self.supported.convertible_image_extensions.contains(ext);
            // Compressed images can expand up to the entire content allowance.
            // Reserve that space until the converter has measured its output.
            if needs_image_convert && !staged_files.is_empty() {
                continue;
            }
            staged_bytes = if needs_image_convert {
                MAX_CONTENT_BYTES
            } else {
                staged_bytes.saturating_add(ev.metadata.size_bytes)
            };
            staged_files.push(StagedContentFile {
                event_id: ev.id.clone(),
                rel_path: ev.rel_path.clone(),
                disk_path: join_rel_path(&folder.path, &ev.rel_path),
                kind: ev.kind,
                content_hash: ev.content_hash.clone(),
                note_payload: ev.note_payload.clone(),
                note_is_diff: ev.note_is_diff,
                is_revision: ev.is_revision,
                needs_image_convert,
            });
            selected_events.push(ev.clone());
        }

        let folder_id = folder.id.clone();
        let folder_name = folder.name.clone();
        let folder_root = folder.path.clone();
        let facet = folder.facet.as_ref().map(|f| f.name.clone());
        let kinds = folder.kinds;

        if selected_events.is_empty() {
            return None;
        }

        Some(SegmentDelivery {
            max_image_pixels: self.supported.max_image_pixels.min(67_108_864),
            max_content_bytes: self.supported.max_content_bytes.min(MAX_CONTENT_BYTES),
            folder_id,
            folder_name,
            folder_root,
            facet,
            kinds,
            window,
            events: selected_events,
            content_files: staged_files,
        })
    }

    /// Record the journal's reply for a delivered segment.
    pub fn record_outcome(&mut self, delivery: &SegmentDelivery, outcome: DeliveryOutcome) {
        let now_ms = self.platform.now_ms();
        let Some(folder) = self
            .ledger
            .folders
            .iter_mut()
            .find(|f| f.id == delivery.folder_id)
        else {
            return;
        };
        let ids: BTreeSet<&str> = delivery.events.iter().map(|e| e.id.as_str()).collect();

        match outcome {
            DeliveryOutcome::Delivered | DeliveryOutcome::DeliveredWithRefusedContent(_) => {
                let refused_set: BTreeSet<&str> = match &outcome {
                    DeliveryOutcome::DeliveredWithRefusedContent(paths) => {
                        folder.fallback_to_details = folder
                            .fallback_to_details
                            .saturating_add(paths.len() as u64);
                        paths.iter().map(String::as_str).collect()
                    }
                    _ => BTreeSet::new(),
                };
                let mut completed_backfill = 0u64;
                let mut fallback_events: Vec<PendingEvent> = Vec::new();
                let mut accepted_ids: Vec<String> = Vec::new();
                for ev in &delivery.events {
                    if refused_set.contains(ev.id.as_str()) {
                        if ev.verb != ActivityVerb::Removed {
                            folder.refused_files.insert(ev.rel_path.clone());
                        }
                        if ev.delivery == DeliveryMode::Content {
                            let mut meta_only = ev.clone();
                            meta_only.delivery = DeliveryMode::MetadataOnly;
                            meta_only.content_refused = true;
                            meta_only.content_hash = None;
                            meta_only.note_payload = None;
                            meta_only.retry_at_ms = None;
                            fallback_events.push(meta_only);
                            continue;
                        }
                    } else if ev.delivery == DeliveryMode::Content {
                        folder.refused_files.remove(&ev.rel_path);
                    }
                    if ev.backfill {
                        completed_backfill += 1;
                    }
                    folder.items_taken_in = folder.items_taken_in.saturating_add(1);
                    folder.last_taken_in_ms = Some(now_ms);
                    accepted_ids.push(ev.id.clone());
                    remember_left_name(&mut folder.left_names, ev, &self.supported.note_extensions);
                    if let Some(tracked) = folder.files.get_mut(&ev.rel_path) {
                        // A rename or a removal alone doesn't give the journal the file
                        // that has this name now.
                        tracked.delivered_to_journal |= ev.delivery == DeliveryMode::Content
                            || !matches!(ev.verb, ActivityVerb::Renamed | ActivityVerb::Removed);
                        if ev.kind == FileKind::Note {
                            tracked.last_note_ms = Some(ev.event_ms);
                        }
                        if ev.delivery == DeliveryMode::Content && ev.content_hash.is_some() {
                            tracked.last_sent_hash = ev.content_hash.clone();
                        }
                        // The journal lets go of a note's text once it has the file as
                        // a document.
                        if ev.delivery == DeliveryMode::Content {
                            if ev.kind == FileKind::Note {
                                tracked.last_note_text.clone_from(&ev.note_payload);
                            } else {
                                tracked.last_note_text = None;
                            }
                        }
                    }
                }
                if !accepted_ids.is_empty()
                    && let Some(ref hook) = self.intake_hook
                {
                    hook(&accepted_ids, now_ms.div_euclid(1_000));
                }
                folder.pending.retain(|ev| !ids.contains(ev.id.as_str()));
                folder.pending.extend(fallback_events);
                // Queue off-lock release for local copies that THIS app downloaded
                // once the journal has acknowledged them and no pending event or
                // revision waits.
                let mut seen_release: BTreeSet<&str> = BTreeSet::new();
                let to_release: Vec<(String, u64, i128)> = delivery
                    .events
                    .iter()
                    .filter_map(|ev| {
                        if !seen_release.insert(ev.rel_path.as_str()) {
                            return None;
                        }
                        let tracked = folder.files.get(&ev.rel_path)?;
                        if tracked.delivered_to_journal
                            && tracked.fetched_from_cloud
                            && tracked.pending_revision_save_ms.is_none()
                            && !folder.pending.iter().any(|p| p.rel_path == ev.rel_path)
                        {
                            Some((ev.rel_path.clone(), tracked.size_bytes, tracked.mtime_ns))
                        } else {
                            None
                        }
                    })
                    .collect();
                for (rel_path, size_bytes, mtime_ns) in to_release {
                    queue_cloud_release(
                        &mut folder.pending_cloud_releases,
                        rel_path,
                        size_bytes,
                        mtime_ns,
                    );
                }
                if completed_backfill > 0 {
                    folder.backfill_done = folder.backfill_done.saturating_add(completed_backfill);
                    let remaining_backfill = folder.pending.iter().any(|ev| ev.backfill);
                    if !remaining_backfill {
                        folder.backfill_total = 0;
                        folder.backfill_done = 0;
                    }
                }
            }
            DeliveryOutcome::AllFilesRefused(refused) => {
                let refused_set: BTreeSet<&str> = refused.iter().map(String::as_str).collect();
                let mut converted = 0u64;
                let mut converted_ids: BTreeSet<String> = BTreeSet::new();
                for ev in &mut folder.pending {
                    if !ids.contains(ev.id.as_str()) {
                        continue;
                    }
                    if ev.delivery == DeliveryMode::Content
                        && (refused_set.is_empty() || refused_set.contains(ev.id.as_str()))
                    {
                        ev.delivery = DeliveryMode::MetadataOnly;
                        ev.content_refused = true;
                        ev.content_hash = None;
                        ev.note_payload = None;
                        ev.retry_at_ms = None;
                        converted += 1;
                        converted_ids.insert(ev.id.clone());
                    }
                }
                if converted > 0 {
                    folder.fallback_to_details =
                        folder.fallback_to_details.saturating_add(converted);
                } else {
                    folder.pending.retain(|ev| !ids.contains(ev.id.as_str()));
                    let mut seen_rel: BTreeSet<&str> = BTreeSet::new();
                    for ev in &delivery.events {
                        if seen_rel.insert(ev.rel_path.as_str())
                            && !folder.pending.iter().any(|p| p.rel_path == ev.rel_path)
                            && let Some(tracked) = folder.files.get(&ev.rel_path)
                            && tracked.fetched_from_cloud
                            && tracked.pending_revision_save_ms.is_none()
                        {
                            queue_cloud_release(
                                &mut folder.pending_cloud_releases,
                                ev.rel_path.clone(),
                                tracked.size_bytes,
                                tracked.mtime_ns,
                            );
                        }
                    }
                }
                for ev in &delivery.events {
                    if ev.verb == ActivityVerb::Removed {
                        continue;
                    }
                    let is_refused = if refused_set.is_empty() {
                        converted == 0
                            || converted_ids.contains(ev.id.as_str())
                            || ev.delivery == DeliveryMode::Content
                    } else {
                        refused_set.contains(ev.id.as_str())
                    };
                    if is_refused {
                        folder.refused_files.insert(ev.rel_path.clone());
                    }
                }
            }
            DeliveryOutcome::InvalidPermanent => {
                for ev in &delivery.events {
                    if ev.verb != ActivityVerb::Removed {
                        folder.refused_files.insert(ev.rel_path.clone());
                    }
                }
                folder.pending.retain(|ev| !ids.contains(ev.id.as_str()));
                let mut seen_rel: BTreeSet<&str> = BTreeSet::new();
                for ev in &delivery.events {
                    if seen_rel.insert(ev.rel_path.as_str())
                        && !folder.pending.iter().any(|p| p.rel_path == ev.rel_path)
                        && let Some(tracked) = folder.files.get(&ev.rel_path)
                        && tracked.fetched_from_cloud
                        && tracked.pending_revision_save_ms.is_none()
                    {
                        queue_cloud_release(
                            &mut folder.pending_cloud_releases,
                            ev.rel_path.clone(),
                            tracked.size_bytes,
                            tracked.mtime_ns,
                        );
                    }
                }
            }
            DeliveryOutcome::Hold => {
                for ev in &mut folder.pending {
                    if ids.contains(ev.id.as_str()) {
                        let step = (ev.tries as usize).min(RETRY_MS.len() - 1);
                        ev.tries = ev.tries.saturating_add(1);
                        ev.retry_at_ms = Some(now_ms.saturating_add(RETRY_MS[step]));
                    }
                }
            }
        }
        let _ = self.save();
    }

    /// Return up to `max` due cloud release jobs for the worker to execute
    /// off the engine lock.
    #[must_use]
    pub fn take_due_cloud_releases(&self, max: usize) -> Vec<CloudReleaseJob> {
        self.due_cloud_releases(max, true)
    }

    pub(crate) fn due_cloud_releases(
        &self,
        max: usize,
        allow_photos: bool,
    ) -> Vec<CloudReleaseJob> {
        let now_ms = self.platform.now_ms();
        let mut jobs = Vec::new();
        // Until a choice is saved, a restart goes back to the one before it, which may
        // still need these copies.
        if self.choice_unsaved.get() {
            return jobs;
        }
        for folder in &self.ledger.folders {
            for item in &folder.pending_cloud_releases {
                if jobs.len() >= max {
                    return jobs;
                }
                if item.photo_inode.is_some() && (!allow_photos || folder.photo_downloads_waiting) {
                    continue;
                }
                if item.retry_after_ms > now_ms {
                    continue;
                }
                if folder.pending.iter().any(|p| p.rel_path == item.rel_path) {
                    continue;
                }
                let wanted_photo_holds_path = self.photo_states.get(&folder.id).is_some_and(|ps| {
                    ps.pending_wanted.keys().any(|cid| {
                        ps.items
                            .get(cid)
                            .is_some_and(|tracked| tracked.rel_path == item.rel_path)
                    })
                });
                if wanted_photo_holds_path {
                    continue;
                }
                jobs.push(CloudReleaseJob {
                    photo_inode: item.photo_inode,
                    folder_id: folder.id.clone(),
                    root: folder.path.clone(),
                    rel_path: item.rel_path.clone(),
                    abs_path: join_rel_path(&folder.path, &item.rel_path),
                    expected_size: item.size_bytes,
                    expected_mtime_ns: item.mtime_ns,
                });
            }
        }
        jobs
    }

    /// Spend a selected photo's release permission before calling Windows. If
    /// interrupted after this save, the copy may stay local but cannot be freed twice.
    pub(crate) fn claim_cloud_release(&mut self, job: &CloudReleaseJob) -> bool {
        if job.photo_inode.is_none() {
            return true;
        }
        let Some(idx) = self
            .ledger
            .folders
            .iter()
            .position(|f| f.id == job.folder_id && f.path == job.root)
        else {
            return false;
        };
        let queue = &mut self.ledger.folders[idx].pending_cloud_releases;
        let Some(pos) = queue
            .iter()
            .position(|r| r.rel_path == job.rel_path && r.photo_inode == job.photo_inode)
        else {
            return false;
        };
        let item = queue.remove(pos);
        let saved = self.save();
        // The worker is serialized. Keep the item for finish_cloud_release's Busy handling.
        self.ledger.folders[idx]
            .pending_cloud_releases
            .insert(pos, item);
        if let Err(err) = saved {
            tracing::warn!(%err, "could not claim photo release");
            return false;
        }
        true
    }

    /// Apply the tri-state result of one off-lock cloud release attempt.
    /// `Busy` keeps the release queued with a retry cooldown; `Released` and
    /// `KeepLocal` drop it and clear `fetched_from_cloud`.
    pub fn finish_cloud_release(&mut self, job: &CloudReleaseJob, outcome: CloudReleaseOutcome) {
        let now_ms = self.platform.now_ms();
        let Some(folder) = self
            .ledger
            .folders
            .iter_mut()
            .find(|f| f.id == job.folder_id)
        else {
            return;
        };
        let mut changed = false;
        match outcome {
            CloudReleaseOutcome::Released | CloudReleaseOutcome::KeepLocal => {
                let before = folder.pending_cloud_releases.len();
                folder.pending_cloud_releases.retain(|r| {
                    !(r.rel_path == job.rel_path
                        && r.size_bytes == job.expected_size
                        && r.mtime_ns == job.expected_mtime_ns)
                });
                if folder.pending_cloud_releases.len() != before {
                    changed = true;
                }
                if let Some(tracked) = folder.files.get_mut(&job.rel_path)
                    && tracked.fetched_from_cloud
                    && tracked.size_bytes == job.expected_size
                    && tracked.mtime_ns == job.expected_mtime_ns
                {
                    tracked.fetched_from_cloud = false;
                    changed = true;
                }
            }
            CloudReleaseOutcome::Busy => {
                let mut exhausted = false;
                if let Some(item) = folder.pending_cloud_releases.iter_mut().find(|r| {
                    r.rel_path == job.rel_path
                        && r.size_bytes == job.expected_size
                        && r.mtime_ns == job.expected_mtime_ns
                }) {
                    item.attempts = item.attempts.saturating_add(1);
                    if item.attempts >= CLOUD_RELEASE_MAX_RETRIES {
                        exhausted = true;
                    } else {
                        item.retry_after_ms = now_ms.saturating_add(CLOUD_RELEASE_RETRY_MS);
                    }
                    changed = true;
                }
                if exhausted {
                    folder.pending_cloud_releases.retain(|r| {
                        !(r.rel_path == job.rel_path
                            && r.size_bytes == job.expected_size
                            && r.mtime_ns == job.expected_mtime_ns)
                    });
                    if let Some(tracked) = folder.files.get_mut(&job.rel_path)
                        && tracked.size_bytes == job.expected_size
                        && tracked.mtime_ns == job.expected_mtime_ns
                    {
                        tracked.fetched_from_cloud = false;
                    }
                }
            }
        }
        if changed && let Err(err) = self.save() {
            tracing::warn!(%err, "could not save cloud release outcome");
        }
    }

    /// Synchronously run all currently due cloud releases (for tests and
    /// non-async callers; the background worker executes them off-lock).
    pub fn flush_cloud_releases(&mut self) {
        let jobs = self.take_due_cloud_releases(usize::MAX);
        for job in jobs {
            if !self.claim_cloud_release(&job) {
                continue;
            }
            let outcome = self.platform.release_cloud_job(&job);
            self.finish_cloud_release(&job, outcome);
        }
    }

    /// Count sealed folder items (closed 5-minute windows) and eligible waiting
    /// folder photos genuinely queued to sync at `now_ms`.
    #[must_use]
    pub fn sealed_waiting_count(&self, now_ms: i64, journal_lists: Option<bool>) -> u64 {
        if journal_lists == Some(false) {
            return 0;
        }
        let journal_photos = self.journal_lists_folder_photos == Some(true);
        let mut total: u64 = 0;
        for f in &self.ledger.folders {
            if !f.can_deliver_changes() {
                continue;
            }
            let closed_events = f
                .pending
                .iter()
                .filter(|e| e.window_end_ms <= now_ms)
                .count() as u64;
            total = total.saturating_add(closed_events);

            if f.mode == FolderMode::On
                && journal_photos
                && f.uses_shared_photo_path(true)
                && f.kinds.photos
                && !self.ledger.pending_photo_turn_offs.contains(&f.id)
                && let Some(waiting_photos) = self
                    .photo_states
                    .get(&f.id)
                    .and_then(|ps| ps.last_status.as_ref())
                    .map(|st| st.counts.waiting_on_device)
            {
                total = total.saturating_add(waiting_photos);
            }
        }
        total
    }

    /// Something is kept on this PC that the waiting count leaves out, because
    /// its folder or the journal can't send it yet. A folder that was on before
    /// and waits to be set up again counts: nothing new in it is seen. So do
    /// online-only files it has still to download.
    #[must_use]
    pub fn holds_back(&self, now_ms: i64, journal_lists: Option<bool>) -> bool {
        let journal_photos = self.journal_lists_folder_photos == Some(true);
        self.ledger
            .folders
            .iter()
            .filter(|f| f.mode != FolderMode::Off)
            .any(|f| {
                if (f.mode == FolderMode::SettingUp && f.returning)
                    || (f.downloads_from_cloud && f.cloud_waiting > 0)
                {
                    return true;
                }
                let sends = journal_lists != Some(false) && f.can_deliver_changes();
                let events = !sends && f.pending.iter().any(|e| e.window_end_ms <= now_ms);
                let photos = f.kinds.photos
                    && f.uses_shared_photo_path(true)
                    && !self.ledger.pending_photo_turn_offs.contains(&f.id)
                    && !(sends && journal_photos && f.mode == FolderMode::On)
                    && self
                        .photo_states
                        .get(&f.id)
                        .and_then(|ps| ps.last_status.as_ref())
                        .is_some_and(|st| st.counts.waiting_on_device > 0);
                events || photos
            })
    }

    /// Whether any active folder holds a refused file or unreadable entry.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        self.ledger
            .folders
            .iter()
            .filter(|f| f.mode != FolderMode::Off)
            .any(|f| !f.refused_files.is_empty() || f.cant_read > 0)
    }

    /// Build the IPC / UI status snapshot.
    #[must_use]
    pub fn document(
        &self,
        facets: Vec<FacetOption>,
        facets_state: FacetsAvailability,
        computer_paused: bool,
        paired: bool,
        offline: bool,
        journal_lists: Option<bool>,
    ) -> FoldersDocument {
        let folders = self
            .ledger
            .folders
            .iter()
            .map(|f| {
                let progress = if f.backfill_total > 0 && f.backfill_done < f.backfill_total {
                    Some([f.backfill_done, f.backfill_total])
                } else {
                    None
                };
                let ps_opt = self.photo_states.get(&f.id);
                let photo_status = ps_opt.and_then(|ps| ps.last_status.clone());
                let photo_interpretation = if ps_opt.is_some_and(|ps| ps.interpretation_dirty) {
                    f.interpretation()
                } else {
                    photo_status
                        .as_ref()
                        .and_then(|st| st.interpretation)
                        .unwrap_or_else(|| f.interpretation())
                };
                let keep_originals = if ps_opt.is_some_and(|ps| ps.keep_originals_dirty) {
                    f.keeps_originals()
                } else {
                    photo_status
                        .as_ref()
                        .map_or_else(|| f.keeps_originals(), |st| st.keep_originals)
                };
                let photo_history_opted_in = photo_status
                    .as_ref()
                    .is_some_and(PhotoCollectionStatus::is_photo_history_opted_in);
                let has_held_out_photo_history =
                    ps_opt.is_some_and(PhotoFolderState::has_held_out_photo_history);
                let older_photo_history_scanned =
                    ps_opt.is_some_and(PhotoFolderState::older_photo_history_scanned);
                FolderSummary {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    path: f.path.display().to_string(),
                    label: f.label.clone(),
                    mode: f.mode,
                    returning: f.returning,
                    kinds: f.kinds,
                    facet: f.facet.clone(),
                    overlap: f.overlap.clone(),
                    attention: f.attention,
                    preview: f.preview.clone(),
                    progress,
                    waiting: f.pending.len() as u64,
                    items_taken_in: f.items_taken_in,
                    last_taken_in_ms: f.last_taken_in_ms,
                    last_checked_ms: f.last_checked_ms,
                    cant_read: f.cant_read,
                    fallback_to_details: f.fallback_to_details,
                    journal_lists,
                    paused_by_computer: computer_paused && f.mode == FolderMode::On,
                    is_cloud_folder: f.is_cloud_folder
                        || f.downloads_from_cloud
                        || f.cloud_waiting > 0
                        || f.preview.as_ref().is_some_and(|p| p.cloud_items > 0),
                    downloads_from_cloud: f.downloads_from_cloud,
                    cloud_waiting: f.cloud_waiting,
                    cloud_waiting_bytes: f.cloud_waiting_bytes,
                    cloud_pause_reason: f.cloud_pause_reason,
                    include_software_packages: f.includes_software_packages(),
                    excluded_packages: f.excluded_packages.clone(),
                    software_packages_rechecking: f.software_packages_rechecking,
                    photo_path_opted_in: f.photo_path_opted_in == Some(true),
                    photo_interpretation,
                    keep_originals,
                    photo_history_opted_in,
                    has_held_out_photo_history,
                    older_photo_history_scanned,
                    photo_status,
                }
            })
            .collect();
        FoldersDocument {
            v: 1,
            folders,
            facets,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
            journal_lists_folder_photos: self.journal_lists_folder_photos,
            choice_unsaved: self.choice_unsaved.get(),
            add_refused: self.add_refused.get(),
        }
    }

    // ── Shared folder-photo worker coordination ─────────────────────────────

    fn try_save_photo_state(&self, folder_id: &str) -> io::Result<()> {
        let Some(ps) = self.photo_states.get(folder_id) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "missing photo state",
            ));
        };
        let saved = self.write_photo_state(folder_id, ps);
        let mut unsaved = self.unsaved_photos.borrow_mut();
        if saved.is_ok() {
            unsaved.remove(folder_id);
        } else {
            unsaved.insert(folder_id.to_owned());
        }
        saved
    }

    fn write_photo_state(&self, folder_id: &str, ps: &PhotoFolderState) -> io::Result<()> {
        let Some(path) = photo_state_path(&self.state_dir, folder_id) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid photo state path",
            ));
        };
        let bytes = ps
            .to_json_bytes()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        atomic_write_with_backup(&path, &bytes)
    }

    fn save_photo_state(&self, folder_id: &str) {
        let _ = self.try_save_photo_state(folder_id);
    }

    fn delete_photo_state_file(&self, folder_id: &str) {
        if let Some(path) = photo_state_path(&self.state_dir, folder_id) {
            let _ = fs::remove_file(&path);
            let _ = fs::remove_file(backup_path(&path));
            let _ = fs::remove_file(unread_photo_state_path(&path));
        }
        if let Some(sidecar) = photo_cloud_requested_path(&self.state_dir, folder_id)
            && let Err(err) = retire_downloads(&sidecar)
        {
            tracing::warn!(%err, "could not retire photo downloads");
        }
    }

    #[cfg(test)]
    #[must_use]
    pub(crate) fn photo_state(&self, folder_id: &str) -> Option<&PhotoFolderState> {
        self.photo_states.get(folder_id)
    }

    /// Take all pending folder walks awaiting off-lock local photo header probes.
    /// Never does disk I/O while holding `Engine`; placeholders are skipped with
    /// zero opens (`allow_remote = false` for unselected metadata probes).
    pub fn take_pending_photo_probes(&mut self) -> Vec<PendingPhotoProbePlan> {
        let mut plans = Vec::new();
        for idx in 0..self.ledger.folders.len() {
            let Some(pending) = self.ledger.folders[idx].pending_photo_walk.take() else {
                continue;
            };
            if !self.shared_photo_path_active(&self.ledger.folders[idx])
                || !self.ledger.folders[idx].kinds.photos
            {
                continue;
            }
            let folder_id = self.ledger.folders[idx].id.clone();
            let root = self.ledger.folders[idx].path.clone();
            let probes = if self.ledger.folders[idx].mode == FolderMode::SettingUp
                && !self.photo_states.contains_key(&folder_id)
            {
                let mut temp = PhotoFolderState::default();
                temp.plan_metadata_probes(&pending.all_walked, &pending.photo_walked, false)
            } else {
                let ps = self.photo_states.entry(folder_id.clone()).or_default();
                let mut state_changed = false;
                if !ps.uncovered_software_prefixes.is_empty() && !ps.has_photo_history_opted_in() {
                    state_changed |= ps.hold_out_uncovered_software_photos(
                        &pending.all_walked,
                        &pending.mounts_out,
                    );
                }
                let probes =
                    ps.plan_metadata_probes(&pending.all_walked, &pending.photo_walked, false);
                if state_changed || !probes.is_empty() {
                    self.save_photo_state(&folder_id);
                }
                probes
            };
            plans.push(PendingPhotoProbePlan {
                folder_id,
                root,
                all_walked: pending.all_walked,
                photo_walked: pending.photo_walked,
                complete_listing: pending.complete_listing,
                mounts: pending.mounts,
                mounts_out: pending.mounts_out,
                probes,
                software_choice_epoch: pending.software_choice_epoch,
            });
        }
        plans
    }

    /// Apply completed off-lock photo metadata probes back into `PhotoFolderState`.
    pub fn apply_photo_probe_results(
        &mut self,
        plan: PendingPhotoProbePlan,
        results: Vec<PhotoMetadataProbeResult>,
    ) {
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == plan.folder_id) else {
            return;
        };
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.software_choice_epoch != plan.software_choice_epoch
        {
            return;
        }
        let is_new = !self.photo_states.contains_key(&plan.folder_id);
        let ps = self.photo_states.entry(plan.folder_id.clone()).or_default();
        if is_new {
            ps.prepare_new_folder_setup();
        }
        let mut changed = false;
        if !ps.uncovered_software_prefixes.is_empty() && !ps.has_photo_history_opted_in() {
            changed |= ps.hold_out_uncovered_software_photos(&plan.all_walked, &plan.mounts_out);
        }
        changed |= ps.apply_walk_and_probes(
            &plan.all_walked,
            &plan.photo_walked,
            results,
            plan.complete_listing,
            &plan.mounts,
            &plan.mounts_out,
            false,
        );
        if !ps.uncovered_software_prefixes.is_empty() {
            changed |=
                ps.complete_uncovered_software_prefixes(&plan.photo_walked, &plan.mounts_out);
        }
        if changed || is_new {
            self.save_photo_state(&plan.folder_id);
        }
    }

    /// Synchronously run any pending local photo metadata probes (for synchronous
    /// tests and non-async callers; the worker runs them off the engine lock).
    pub fn run_pending_photo_probes(&mut self) {
        let plans = self.take_pending_photo_probes();
        if plans.is_empty() {
            return;
        }
        let edge = PlatformPhotoEdge::new(
            Arc::clone(&self.platform),
            Arc::clone(&self.photo_counters),
            None,
        );
        for plan in plans {
            let mut results = Vec::with_capacity(plan.probes.len());
            for req in &plan.probes {
                let outcome = edge.inspect_metadata(
                    &plan.root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    false,
                );
                results.push(PhotoMetadataProbeResult {
                    request: req.clone(),
                    outcome,
                });
            }
            self.apply_photo_probe_results(plan, results);
        }
    }

    pub fn absorb_photo_cloud_requested_sidecar(&mut self, folder_id: &str) {
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return;
        };
        self.recover_photo_downloads(idx, None);
    }

    fn recover_photo_downloads(&mut self, idx: usize, walk: Option<&WalkOutcome>) {
        let result = self.absorb_photo_downloads(idx, walk);
        self.ledger.folders[idx].photo_downloads_waiting = result.is_err();
        if let Err(err) = result {
            tracing::warn!(%err, "could not recover photo downloads");
        }
    }

    fn absorb_photo_downloads(&mut self, idx: usize, walk: Option<&WalkOutcome>) -> io::Result<()> {
        let folder = &mut self.ledger.folders[idx];
        let path = download_path(&self.state_dir, &folder.id)?;
        let Some((digest, mut entries)) = read_downloads(&path)? else {
            folder.absorbed_photo_downloads = None;
            return Ok(());
        };
        // Apply a walk's ownership losses before committing the digest, even
        // when the file that contains the stale evidence cannot be unlinked.
        let before = entries.len();
        if let Some(walk) = walk {
            entries.retain(|entry| {
                still_local(walk, &entry.rel_path, entry.size_bytes, entry.mtime_ns)
            });
            folder.pending_cloud_releases.retain(|job| {
                job.photo_inode.is_none()
                    || still_local(walk, &job.rel_path, job.size_bytes, job.mtime_ns)
            });
        }
        if folder.absorbed_photo_downloads.as_ref() == Some(&digest) {
            if walk.is_some() {
                self.save()?;
            }
        } else {
            let mut queue = folder.pending_cloud_releases.clone();
            for entry in &entries {
                let inode = match (&entry.root, entry.inode) {
                    (Some(root), Some(inode)) if root == &folder.path => inode,
                    (None, None) => {
                        let Some(inode) = legacy_photo_inode(
                            folder,
                            self.photo_states.get(&folder.id),
                            &entry.rel_path,
                        ) else {
                            continue;
                        };
                        inode
                    }
                    _ => continue,
                };
                if queue.iter().any(|r| {
                    r.rel_path == entry.rel_path
                        && r.photo_inode == Some(inode)
                        && r.size_bytes == entry.size_bytes
                        && r.mtime_ns == entry.mtime_ns
                }) {
                    continue;
                }
                queue.retain(|r| r.rel_path != entry.rel_path);
                queue.push(PendingCloudRelease {
                    rel_path: entry.rel_path.clone(),
                    size_bytes: entry.size_bytes,
                    mtime_ns: entry.mtime_ns,
                    photo_inode: Some(inode),
                    attempts: 0,
                    retry_after_ms: 0,
                });
            }
            let previous = std::mem::replace(&mut folder.pending_cloud_releases, queue);
            let prior_digest = folder.absorbed_photo_downloads.replace(digest);
            if let Err(err) = self.save() {
                let folder = &mut self.ledger.folders[idx];
                folder.pending_cloud_releases = previous;
                folder.absorbed_photo_downloads = prior_digest;
                if entries.len() != before {
                    // If the ledger is still unwritable, invalidate stale records
                    // in the recovery file itself, retaining every live download.
                    if entries.is_empty() {
                        retire_downloads(&path)?;
                    } else {
                        atomic_write_with_backup(&path, &serde_json::to_vec(&entries)?)?;
                        remove_if_present(&backup_path(&path))?;
                    }
                }
                return Err(err);
            }
        }
        retire_downloads(&path)?;
        self.ledger.folders[idx].absorbed_photo_downloads = None;
        Ok(())
    }

    #[must_use]
    pub fn pending_photo_turn_offs(&self) -> Vec<String> {
        self.ledger
            .pending_photo_turn_offs
            .iter()
            .cloned()
            .collect()
    }

    pub fn mark_photo_turn_off_completed(&mut self, folder_id: &str) {
        if self.ledger.pending_photo_turn_offs.remove(folder_id) {
            let _ = self.save();
        }
    }

    #[must_use]
    pub fn photo_sync_folder_ids(&self) -> Vec<String> {
        self.ledger
            .folders
            .iter()
            .filter(|f| {
                self.shared_photo_path_active(f)
                    && f.kinds.photos
                    && matches!(f.mode, FolderMode::On | FolderMode::Paused)
            })
            .map(|f| f.id.clone())
            .collect()
    }

    /// Build a `POST /folder/photos/status` request when folder health changes
    /// (missing/unreadable or recovery) OR when `runtime_collection` needs
    /// post-restart hydration before any upload/non-copy call.
    #[must_use]
    pub fn next_photo_status_report(
        &self,
        folder_id: &str,
        device_name: &str,
        computer_paused: bool,
    ) -> Option<FolderPhotoStatusRequest> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder) || !folder.kinds.photos {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.platform.now_ms();
        if ps.retry_after_ms.is_some_and(|at| at > now_ms) {
            return None;
        }
        let (access_state, attention_code, attention_detail) = match folder.attention {
            Some(FolderAttention::Missing) => (
                "unavailable".to_owned(),
                Some("folder_missing".to_owned()),
                Some("Watched folder is missing".to_owned()),
            ),
            Some(FolderAttention::Unreadable) => (
                "unavailable".to_owned(),
                Some("folder_unreadable".to_owned()),
                Some("Watched folder could not be read".to_owned()),
            ),
            None => ("authorized".to_owned(), None, None),
        };
        let desired = (access_state.clone(), attention_code.clone());
        let access_changed = match ps.last_reported_access.as_ref() {
            Some(prev) => prev != &desired,
            None => attention_code.is_some(),
        };
        let needs_hydration =
            ps.scan_completed && (ps.runtime_collection.is_none() || ps.last_status.is_none());
        let periodic_refresh_due = ps.needs_periodic_status_refresh()
            && ps
                .last_status_refreshed_ms
                .is_none_or(|at| now_ms.saturating_sub(at) >= PHOTO_STATUS_REFRESH_INTERVAL_MS);
        if !access_changed
            && !needs_hydration
            && !ps.status_refresh_needed
            && !periodic_refresh_due
            && !ps.needs_initial_seed_reconcile
        {
            return None;
        }
        Some(FolderPhotoStatusRequest {
            folder_id: folder.id.clone(),
            display_name: Some(folder.name.clone()),
            device_name: Some(device_name.to_owned()),
            device_kind: Some("windows".to_owned()),
            access_state,
            attention_code,
            attention_detail,
            waiting_count: ps.waiting_count(),
            scan_paused: folder.mode == FolderMode::Paused || computer_paused,
            source_enabled: true,
            recognized_export: ps.recognized_export.clone(),
        })
    }

    #[must_use]
    pub fn needs_immediate_photo_status_refresh(&self, folder_id: &str) -> bool {
        self.photo_states
            .get(folder_id)
            .is_some_and(|ps| ps.status_refresh_needed)
    }

    pub fn mark_photo_status_reported(
        &mut self,
        folder_id: &str,
        access_state: String,
        attention_code: Option<String>,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.platform.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.last_reported_access = Some((access_state, attention_code));
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            if ps.hydrate_status(status) {
                self.save_photo_state(folder_id);
            }
        }
    }

    pub fn mark_photo_initial_seed_reconcile_existing(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.needs_initial_seed_reconcile
        {
            ps.needs_initial_seed_reconcile = false;
            self.save_photo_state(folder_id);
        }
    }

    /// Build the next full scan `(start, batches, finish)` and durably spend any
    /// one-shot `activate_on_full_scan` and `initial_seed_pending` intents BEFORE
    /// returning `start` to be sent over the wire, so a lost reply after
    /// `scan/start` can never replay `activate: true` over a journal-side turn-off
    /// or replay initial setup seeds (`keep_originals`/`facet`/`interpretation`)
    /// over journal-side edits on `15.9` or `15.10`/`16.0`.
    #[must_use]
    pub fn next_photo_full_scan(
        &mut self,
        folder_id: &str,
        device_name: &str,
    ) -> Option<(
        FolderPhotoScanStartRequest,
        Vec<FolderPhotoScanBatchRequest>,
        FolderPhotoScanFinishRequest,
    )> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return None;
        }
        let now_ms = self.platform.now_ms();
        let (fid, fname, interp, keep_orig, facet) = (
            folder.id.clone(),
            folder.name.clone(),
            folder.interpretation(),
            folder.keeps_originals(),
            folder.facet.as_ref().map(|f| f.name.clone()),
        );
        let ps = self.photo_states.get_mut(folder_id)?;
        if !ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.needs_initial_seed_reconcile
            || !ps.uncovered_software_prefixes.is_empty()
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        let scan_id = format!("scan-{fid}-{now_ms}");
        let built = ps.build_full_scan(
            &fid,
            scan_id,
            &fname,
            device_name,
            "windows",
            interp,
            keep_orig,
            facet.as_deref(),
        );
        if let Some(rollback) = ps.spend_pre_send_full_scan()
            && self.try_save_photo_state(folder_id).is_err()
        {
            if let Some(ps_restore) = self.photo_states.get_mut(folder_id) {
                ps_restore.rollback_pre_send_full_scan_spend(rollback);
            }
            return None;
        }
        Some(built)
    }

    pub fn hydrate_photo_collection(&mut self, folder_id: &str, collection: PhotoCollectionRef) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.hydrate_collection(collection);
        }
    }

    pub fn mark_photo_scan_started(&mut self, folder_id: &str, collection: PhotoCollectionRef) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_scan_started(collection);
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_full_scan_completed(
        &mut self,
        folder_id: &str,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.platform.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_full_scan_completed(status);
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            ps.last_reported_access = Some(("authorized".to_owned(), None));
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_scan_restart(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.needs_full_scan = true;
            ps.retry_after_ms = None;
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_retry_backoff(&mut self, folder_id: &str) {
        let now_ms = self.platform.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.retry_after_ms = Some(now_ms.saturating_add(PHOTO_SCAN_BUSY_BACKOFF_MS));
        }
    }

    pub fn clear_photo_retry_backoff(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.retry_after_ms = None;
        }
    }

    #[must_use]
    pub fn next_photo_configure(&self, folder_id: &str) -> Option<FolderPhotoConfigureRequest> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.platform.now_ms();
        if !ps.scan_completed
            || ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.last_status.is_none()
            || !ps.has_pending_configure()
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        Some(FolderPhotoConfigureRequest {
            folder_id: folder.id.clone(),
            display_name: Some(folder.name.clone()),
            interpretation: ps.interpretation_dirty.then(|| folder.interpretation()),
            keep_originals: ps.keep_originals_dirty.then(|| folder.keeps_originals()),
            facet: ps.facet_dirty.then(|| {
                folder
                    .facet
                    .as_ref()
                    .map(|f| f.name.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            }),
            range: None,
            widen_range: None,
            initial_range: ps.pending_initial_range.clone(),
            paused: ps.pause_dirty.then_some(folder.mode == FolderMode::Paused),
            turn_off: false,
            keep_candidate_ids: Vec::new(),
            drop_candidate_ids: Vec::new(),
        })
    }

    pub fn mark_photo_configure_applied(
        &mut self,
        folder_id: &str,
        sent: &FolderPhotoConfigureRequest,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.platform.now_ms();
        let Some((cur_interp, cur_keep_orig, cur_facet, cur_paused)) = self
            .ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| {
                (
                    f.interpretation(),
                    f.keeps_originals(),
                    f.facet.as_ref().map(|fac| fac.name.clone()),
                    f.mode == FolderMode::Paused,
                )
            })
        else {
            return;
        };
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_configure_applied(
                sent,
                cur_interp,
                cur_keep_orig,
                cur_facet.as_deref(),
                cur_paused,
                status,
            );
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            self.save_photo_state(folder_id);
        }
    }

    #[must_use]
    pub fn next_photo_changes(&self, folder_id: &str) -> Vec<FolderPhotoScanChangesRequest> {
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return Vec::new();
        };
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return Vec::new();
        }
        let Some(ps) = self.photo_states.get(folder_id) else {
            return Vec::new();
        };
        let now_ms = self.platform.now_ms();
        if ps.retry_after_ms.is_some_and(|at| at > now_ms) {
            return Vec::new();
        }
        ps.build_pending_changes(folder_id, folder.last_walk_complete)
    }

    pub fn mark_photo_changes_applied(
        &mut self,
        folder_id: &str,
        req: &FolderPhotoScanChangesRequest,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.platform.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_changes_applied(req, status);
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            self.save_photo_state(folder_id);
        }
    }

    #[must_use]
    pub fn can_poll_photo_wanted(&self, folder_id: &str, computer_paused: bool) -> bool {
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return false;
        };
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.mode != FolderMode::On
            || computer_paused
            || folder.attention.is_some()
        {
            return false;
        }
        let Some(ps) = self.photo_states.get(folder_id) else {
            return false;
        };
        let now_ms = self.platform.now_ms();
        ps.scan_completed
            && !ps.needs_full_scan
            && !ps.needs_walk_before_full_scan
            && !ps.has_pending_configure()
            && ps.retry_after_ms.is_none_or(|at| at <= now_ms)
    }

    pub fn record_photo_wanted(
        &mut self,
        folder_id: &str,
        collection: PhotoCollectionRef,
        selection_revision: Option<String>,
        paused: bool,
        range: Option<RangeSpec>,
        wanted: Vec<CollectionWantedItem>,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.record_wanted_response(collection, selection_revision, paused, range, wanted)
        {
            self.save_photo_state(folder_id);
        }
    }

    /// Snapshot what the worker needs to prepare queued wanted photos outside
    /// the engine lock (never running WIC decode or Cloud Files hydration while
    /// holding `Engine`). Each queued item gets a minimal `PhotoFolderState`
    /// containing only the collection identity and that candidate's entries.
    #[must_use]
    pub fn photo_wanted_prep_context(
        &self,
        folder_id: &str,
        computer_paused: bool,
        allow_remote_globally: bool,
    ) -> Option<WantedPrepBatch> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.mode != FolderMode::On
            || computer_paused
        {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.platform.now_ms();
        if ps.pending_wanted.is_empty()
            || !ps.scan_completed
            || ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.has_pending_configure()
            || ps.journal_paused
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        let folder_healthy = folder.attention.is_none();
        let allow_remote = folder.downloads_from_cloud && allow_remote_globally;
        let items: Vec<(CollectionWantedItem, PhotoFolderState)> = ps
            .pending_wanted
            .values()
            .map(|lease| {
                let mut minimal = PhotoFolderState::default();
                minimal.runtime_collection = ps.runtime_collection.clone();
                if let Some(tracked) = ps.items.get(&lease.item.candidate_id) {
                    minimal
                        .items
                        .insert(lease.item.candidate_id.clone(), tracked.clone());
                }
                minimal
                    .pending_wanted
                    .insert(lease.item.candidate_id.clone(), lease.clone());
                (lease.item.clone(), minimal)
            })
            .collect();
        Some(WantedPrepBatch {
            root: folder.path.clone(),
            allow_remote,
            folder_healthy,
            items,
        })
    }

    pub fn mark_photo_revision_changed(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        current_revision: Option<&str>,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.note_revision_changed(candidate_id, current_revision)
        {
            self.save_photo_state(folder_id);
        }
    }

    /// Validate a folder segment `metadata_ack`. Never releases pending pixels.
    pub fn apply_photo_metadata_ack(
        &self,
        folder_id: &str,
        ack: &MetadataAck,
    ) -> Result<(), String> {
        let Some(ps) = self.photo_states.get(folder_id) else {
            return ack.validate().map_err(|e| e.to_string());
        };
        ps.apply_metadata_ack(ack)
    }

    /// Apply a verified `PixelReceiptAck` from `POST /app/devices/ingest` (`source = "photos"`),
    /// validating that the receipt binds to the submitted upload's collection, candidate, and
    /// wanted revision before releasing any pending lease or counting intake.
    pub fn apply_photo_receipt_ack(
        &mut self,
        folder_id: &str,
        submitted: &solstone_folder_sync::photo_contract::MetaPhotoUpload,
        ack: &PixelReceiptAck,
    ) -> bool {
        let released = self
            .photo_states
            .get_mut(folder_id)
            .is_some_and(|ps| ps.apply_pixel_receipt_ack(submitted, ack));
        if released {
            self.save_photo_state(folder_id);
            let now_ms = self.platform.now_ms();
            if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) {
                folder.items_taken_in = folder.items_taken_in.saturating_add(1);
                folder.last_taken_in_ms = Some(now_ms);
                if let Some(ref hook) = self.intake_hook {
                    let photo_id = format!("photo:{folder_id}:{}", ack.candidate_id);
                    hook(&[photo_id], now_ms.div_euclid(1_000));
                }
                let _ = self.save();
            }
        }
        released
    }

    pub fn release_photo_wanted_not_wanted(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        wanted_revision: &str,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.release_wanted_not_wanted(candidate_id, wanted_revision)
        {
            self.save_photo_state(folder_id);
        }
    }

    pub fn release_photo_wanted_after_non_copy(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        wanted_revision: &str,
        status: WantedNonCopyStatus,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.release_wanted_after_non_copy(candidate_id, wanted_revision, status);
            self.save_photo_state(folder_id);
        }
    }

    /// Per-folder declarations for `PUT /app/network/api/clients/self/sources`.
    /// Ordered by severity (`needs_attention` -> `paused` -> `on`) then `folder_id`
    /// ascending, omitting `off` and `setting_up` folders.
    #[must_use]
    pub fn declared_folders(&self, computer_paused: bool) -> Vec<FolderDeclaration> {
        let mut out = Vec::new();
        for folder in &self.ledger.folders {
            let state = match folder.mode {
                FolderMode::Off | FolderMode::SettingUp => continue,
                FolderMode::On | FolderMode::Paused if folder.attention.is_some() => {
                    FolderDeclaredState::NeedsAttention
                }
                FolderMode::Paused => FolderDeclaredState::Paused,
                FolderMode::On if computer_paused => FolderDeclaredState::Paused,
                FolderMode::On => FolderDeclaredState::On,
            };
            out.push(FolderDeclaration {
                id: folder.id.clone(),
                state,
            });
        }
        out.sort_by(|a, b| a.state.cmp(&b.state).then_with(|| a.id.cmp(&b.id)));
        out.dedup_by(|a, b| a.id == b.id);
        out
    }
}

/// Stage protocol-v3 `FolderMeta` and multipart `FilePart`s (`folder_<sha256>.jsonl`
/// + `c_01.<ext>` companion parts) in memory without hydrating cloud placeholders.
pub fn stage_delivery(
    delivery: &SegmentDelivery,
    platform: &dyn FolderPlatform,
) -> io::Result<(FolderMeta, Vec<FilePart>)> {
    stage_with_parts(delivery, platform).map(|(meta, parts, _)| (meta, parts))
}

/// Only companions actually present in the outgoing activity rows.
#[derive(Default)]
pub struct SentParts(Vec<(String, String, String)>);

impl SentParts {
    pub fn refused_ids(&self, files: &[observer_pl::ingest::RefusedFile]) -> Option<Vec<String>> {
        let mut seen = BTreeSet::new();
        files
            .iter()
            .map(|file| {
                if matches!(
                    file.reason_code.as_deref(),
                    Some("duplicate" | "collision" | "segment_removed" | "folder_invalid")
                ) {
                    return None;
                }
                let mut matches = self.0.iter().filter(|(path, part, _)| {
                    path == &file.path && file.part.as_ref().is_none_or(|p| p == part)
                });
                let (_, _, id) = matches.next()?;
                (matches.next().is_none() && seen.insert(id)).then(|| id.clone())
            })
            .collect()
    }
}

pub fn stage_with_parts(
    delivery: &SegmentDelivery,
    platform: &dyn FolderPlatform,
) -> io::Result<(FolderMeta, Vec<FilePart>, SentParts)> {
    let mut sent = SentParts::default();
    let mut staged_parts: HashMap<&str, (String, String)> = HashMap::new();
    let mut companion_parts: Vec<FilePart> = Vec::new();
    let mut next_index = 1usize;
    let mut remaining = MAX_CONTENT_BYTES;

    for content in &delivery.content_files {
        let bytes = platform.read_file(
            &delivery.folder_root,
            &content.disk_path,
            delivery.max_content_bytes.min(remaining),
        )?;
        if content.note_payload.is_none()
            && content
                .content_hash
                .as_ref()
                .is_some_and(|hash| *hash != sha256_hex(&bytes))
        {
            return Err(io::Error::other("file changed since scan"));
        }
        let orig_ext = Path::new(&content.rel_path)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric()));

        if let Some(ref note_text) = content.note_payload {
            let ext = orig_ext.as_deref().unwrap_or("md");
            let part_name = format!("c_{next_index:02}.{ext}");
            if note_text.len() as u64 > remaining {
                return Err(io::Error::other("segment size changed"));
            }
            let bytes = note_text.as_bytes().to_vec();
            remaining -= bytes.len() as u64;
            let hash = sha256_hex(&bytes);
            let content_type = guess_mime(Some(ext)).unwrap_or_else(|| "text/plain".to_owned());
            staged_parts.insert(content.event_id.as_str(), (part_name.clone(), hash));
            companion_parts.push(FilePart {
                filename: part_name,
                content_type,
                bytes,
            });
            next_index += 1;
        } else if content.needs_image_convert {
            if let Some(converted) = platform.convert_image(
                &bytes,
                content.kind,
                delivery.max_image_pixels,
                delivery.max_content_bytes,
            ) && converted.bytes.len() as u64 <= delivery.max_content_bytes.min(remaining)
            {
                remaining -= converted.bytes.len() as u64;
                let part_name = format!("c_{next_index:02}.{}", converted.extension);
                let hash = sha256_hex(&converted.bytes);
                staged_parts.insert(content.event_id.as_str(), (part_name.clone(), hash));
                companion_parts.push(FilePart {
                    filename: part_name,
                    content_type: converted.content_type.to_owned(),
                    bytes: converted.bytes,
                });
                next_index += 1;
            }
        } else {
            remaining -= bytes.len() as u64;
            let part_name = match orig_ext.as_deref() {
                Some(ext) => format!("c_{next_index:02}.{ext}"),
                None => format!("c_{next_index:02}.bin"),
            };
            let hash = sha256_hex(&bytes);
            let content_type = guess_mime(orig_ext.as_deref())
                .unwrap_or_else(|| "application/octet-stream".to_owned());
            staged_parts.insert(content.event_id.as_str(), (part_name.clone(), hash));
            companion_parts.push(FilePart {
                filename: part_name,
                content_type,
                bytes,
            });
            next_index += 1;
        }
    }

    let mut activity_bytes = Vec::new();
    for ev in &delivery.events {
        if ev.delivery != DeliveryMode::Content && ev.verb != ActivityVerb::Removed {
            let path = join_rel_path(&delivery.folder_root, &ev.rel_path);
            if !platform.path_present(&delivery.folder_root, &path, false) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "file is no longer present",
                ));
            }
        }
        let observed_ms = if ev.observed_ms != 0 {
            ev.observed_ms
        } else {
            ev.event_ms
        };
        let at = Stamp::new(ev.event_ms, ev.offset_s).rfc3339();
        let observed_at = Stamp::new(observed_ms, ev.offset_s).rfc3339();
        let created_at = ev
            .metadata
            .created_ms
            .map(|ms| Stamp::new(ms, ev.offset_s).rfc3339());
        let modified_at = Stamp::new(ev.metadata.modified_ms, ev.offset_s).rfc3339();
        let file_type = ev
            .metadata
            .extension
            .as_deref()
            .filter(|ft| !ft.is_empty() && ft.len() <= 64 && !ft.chars().any(char::is_control));

        let (part, content_hash) = if ev.verb != ActivityVerb::Removed {
            match staged_parts.get(ev.id.as_str()) {
                Some((p, h)) => {
                    sent.0.push((ev.rel_path.clone(), p.clone(), ev.id.clone()));
                    (Some(p.clone()), Some(h.clone()))
                }
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let kind_hint = part.as_ref().and_then(|_| ev.kind.kind_hint());

        let origin_url = clean_platform_str(ev.metadata.origin_url.as_deref());
        let referrer_url = clean_platform_str(ev.metadata.referrer_url.as_deref());
        let zone_id = ev.metadata.zone_id;

        let platform_val = if origin_url.is_some() || referrer_url.is_some() || zone_id.is_some() {
            let mut obj = serde_json::Map::new();
            if let Some(origin) = origin_url {
                obj.insert("origin_url".into(), Value::String(origin));
            }
            if let Some(referrer) = referrer_url {
                obj.insert("referrer_url".into(), Value::String(referrer));
            }
            if let Some(zid) = zone_id {
                obj.insert("zone_id".into(), Value::from(zid));
            }
            Some(Value::Object(obj))
        } else {
            None
        };

        let mut line = serde_json::Map::new();
        line.insert("v".into(), Value::from(1u32));
        line.insert("event".into(), Value::from(ev.verb.wire_event()));
        line.insert("path".into(), Value::from(ev.rel_path.as_str()));
        if ev.verb == ActivityVerb::Renamed
            && let Some(ref prev) = ev.previous_path
        {
            line.insert("previous_path".into(), Value::from(prev.as_str()));
        }
        line.insert("at".into(), Value::from(at));
        line.insert("observed_at".into(), Value::from(observed_at));
        if ev.verb == ActivityVerb::Added
            && let Some(known) = ev.already_there
        {
            line.insert("already_there".into(), Value::Bool(known));
        }
        if let Some(ft) = file_type {
            line.insert("file_type".into(), Value::from(ft));
        }
        line.insert("size".into(), Value::from(ev.metadata.size_bytes));
        if let Some(c) = created_at {
            line.insert("created_at".into(), Value::from(c));
        }
        line.insert("modified_at".into(), Value::from(modified_at));
        if let Some(h) = content_hash {
            line.insert("content_hash".into(), Value::from(h));
        }
        match part {
            Some(p) => line.insert("part".into(), Value::from(p)),
            None => line.insert("part".into(), Value::Null),
        };
        if let Some(kh) = kind_hint {
            line.insert("kind_hint".into(), Value::from(kh));
        }
        if let Some(plat) = platform_val {
            line.insert("platform".into(), plat);
        }

        let mut raw = serde_json::to_vec(&Value::Object(line))
            .map_err(|err| io::Error::other(err.to_string()))?;
        raw.push(b'\n');
        activity_bytes.extend_from_slice(&raw);
    }

    let activity_hash = sha256_hex(&activity_bytes);
    let activity_part = FilePart {
        filename: format!("folder_{activity_hash}.jsonl"),
        content_type: "application/x-ndjson".to_owned(),
        bytes: activity_bytes,
    };

    let meta = FolderMeta {
        v: 1,
        id: delivery.folder_id.clone(),
        name: wire_folder_name(&delivery.folder_name, &delivery.folder_id),
        facet: delivery.facet.clone(),
        kinds: delivery.kinds.enabled_names(),
    };

    let mut parts = Vec::with_capacity(1 + companion_parts.len());
    parts.push(activity_part);
    parts.extend(companion_parts);
    Ok((meta, parts, sent))
}

fn wire_folder_name(name: &str, id: &str) -> String {
    let mut label = String::new();
    for c in name.trim().chars().filter(|c| !c.is_control()) {
        if label.len() + c.len_utf8() > 128 {
            break;
        }
        label.push(c);
    }
    if label.trim().is_empty() {
        id.to_owned()
    } else {
        label
    }
}

fn clean_platform_str(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    if trimmed.len() <= 2048 {
        return Some(trimmed.to_owned());
    }
    let mut end = 2048;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    Some(trimmed[..end].to_owned())
}

fn legacy_photo_inode(
    folder: &FolderRecord,
    photos: Option<&PhotoFolderState>,
    rel: &str,
) -> Option<(u64, u64)> {
    if make_folder_id(&folder.name, &folder.path) != folder.id {
        return None;
    }
    let tracked = folder
        .files
        .get(rel)
        .and_then(|f| f.file_id.as_deref())
        .map(file_id_to_inode);
    let photo = photos.and_then(|ps| ps.items.values().find(|item| item.rel_path == rel)?.inode);
    match (tracked, photo) {
        (Some(a), Some(b)) if a != b => None,
        _ => tracked.or(photo),
    }
}

/// Which file the list was read from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ListFile {
    Primary,
    Backup,
    /// There is none yet.
    None,
}

fn empty_ledger() -> Ledger {
    Ledger {
        v: LEDGER_VERSION,
        ..Ledger::default()
    }
}

/// The saved list. Its backup is older, so it is read only when the list is missing. In
/// place of one that can't be used, it could undo a choice the owner made since.
fn load_ledger(state_dir: &Path) -> Result<(Ledger, ListFile), ListFault> {
    let list = state_dir.join(LEDGER_FILE);
    for (path, file) in [
        (&list, ListFile::Primary),
        (&backup_path(&list), ListFile::Backup),
    ] {
        match fs::read(path) {
            Ok(bytes) => {
                return serde_json::from_slice::<Ledger>(&bytes)
                    .ok()
                    .filter(|ledger| ledger.v == LEDGER_VERSION)
                    .map(|ledger| (ledger, file))
                    .ok_or(ListFault::Unusable);
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(ListFault::Unreadable),
        }
    }
    Ok((empty_ledger(), ListFile::None))
}

/// Where a list this version can't use is kept, the `n`th time.
fn set_aside_list_path(state_dir: &Path, n: u32) -> PathBuf {
    let name = format!("{LEDGER_FILE}.unread");
    state_dir.join(if n == 1 { name } else { format!("{name}-{n}") })
}

fn has_list_set_aside(state_dir: &Path) -> bool {
    let first = set_aside_list_path(state_dir, 1);
    first.exists() || backup_path(&first).exists()
}

fn valid_folder_id_filename(folder_id: &str) -> bool {
    !folder_id.is_empty()
        && !folder_id.contains('/')
        && !folder_id.contains('\\')
        && !folder_id.contains("..")
        && folder_id != "."
}

fn photo_state_path(state_dir: &Path, folder_id: &str) -> Option<PathBuf> {
    if !valid_folder_id_filename(folder_id) {
        return None;
    }
    Some(
        state_dir
            .join(PHOTOS_STATE_DIR)
            .join(format!("{folder_id}.json")),
    )
}

fn photo_cloud_requested_path(state_dir: &Path, folder_id: &str) -> Option<PathBuf> {
    if !valid_folder_id_filename(folder_id) {
        return None;
    }
    Some(
        state_dir
            .join(PHOTOS_STATE_DIR)
            .join(format!("{folder_id}.cloud_requested.json")),
    )
}

fn backup_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

fn temp_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

fn atomic_write_with_backup(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = temp_path(path);
    let bak = backup_path(path);
    {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    // A stop part-way never leaves only the backup: the new file takes the old one's
    // place in one step.
    if path.exists() && fs::copy(path, &bak).is_err() {
        let _ = fs::remove_file(&bak);
    }
    fs::rename(&tmp, path)
}

/// The file, or its backup when the file is missing, or `None` when both are.
fn read_with_backup(path: &Path) -> io::Result<Option<Vec<u8>>> {
    for path in [path, &backup_path(path)] {
        match fs::read(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            result => return result.map(Some),
        }
    }
    Ok(None)
}

#[derive(Serialize, Deserialize)]
struct PhotoDownload {
    rel_path: String,
    size_bytes: u64,
    mtime_ns: i128,
    root: Option<PathBuf>,
    inode: Option<(u64, u64)>,
}

fn download_path(state_dir: &Path, folder_id: &str) -> io::Result<PathBuf> {
    photo_cloud_requested_path(state_dir, folder_id).ok_or(io::ErrorKind::InvalidInput.into())
}

fn read_downloads(path: &Path) -> io::Result<Option<(String, Vec<PhotoDownload>)>> {
    let bytes = match fs::read(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => match fs::read(backup_path(path)) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        },
        result => result?,
    };
    let entries: Vec<PhotoDownload> =
        serde_json::from_slice(&bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    if entries.iter().any(|e| {
        crate::platform::validate_confined_rel_path(&e.rel_path).is_none()
            || e.root.is_some() != e.inode.is_some()
    }) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some((sha256_hex(&bytes), entries)))
}

fn still_local(walk: &WalkOutcome, rel: &str, size: u64, mtime: i128) -> bool {
    match walk.files.iter().find(|file| file.rel_path == rel) {
        Some(file) => !file.is_placeholder && file.size_bytes == size && file.mtime_ns == mtime,
        None => !walk.complete,
    }
}

fn retire_downloads(path: &Path) -> io::Result<()> {
    // The primary remains authoritative until there is no older generation to replay.
    remove_if_present(&backup_path(path))?;
    remove_if_present(path)
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Persist the download before decoding or uploading a selected photo.
pub fn record_photo_cloud_hydrated_sidecar(
    state_dir: &Path,
    folder_id: &str,
    root: &Path,
    rel_path: &str,
    stamp: crate::PhotoStamp,
) {
    let record = || -> io::Result<()> {
        let path = download_path(state_dir, folder_id)?;
        let mut entries = read_downloads(&path)?
            .map(|(_, rows)| rows)
            .unwrap_or_default();
        entries.retain(|e| e.rel_path != rel_path);
        entries.push(PhotoDownload {
            rel_path: rel_path.to_owned(),
            size_bytes: stamp.size_bytes,
            mtime_ns: stamp.mtime_ns,
            root: Some(root.to_owned()),
            inode: Some(stamp.inode),
        });
        atomic_write_with_backup(&path, &serde_json::to_vec(&entries)?)
    };
    if let Err(err) = record() {
        tracing::warn!(%err, "could not save photo download");
    }
}

/// The journal asks for the photos it wants from an opted-in folder, so the ones
/// waiting here go as details only. Returns `true` if anything changed.
fn send_photo_details_only(folder: &mut FolderRecord) -> bool {
    let mut changed = false;
    let mut dropped_for_release: Vec<String> = Vec::new();
    let delivery = if folder.kinds.photos || folder.kinds.other {
        DeliveryMode::MetadataOnly
    } else {
        DeliveryMode::Ignore
    };
    folder.pending.retain_mut(|ev| {
        if ev.kind != FileKind::Photo || ev.delivery != DeliveryMode::Content {
            return true;
        }
        changed = true;
        if delivery == DeliveryMode::Ignore {
            dropped_for_release.push(ev.rel_path.clone());
            return false;
        }
        ev.delivery = delivery;
        ev.content_hash = None;
        ev.note_payload = None;
        ev.note_is_diff = false;
        true
    });
    for tracked in folder.files.values_mut() {
        if tracked.kind == FileKind::Photo && tracked.delivery == DeliveryMode::Content {
            tracked.delivery = delivery;
            changed = true;
        }
    }
    for rel in dropped_for_release {
        if !folder.pending.iter().any(|p| p.rel_path == rel)
            && let Some(tracked) = folder.files.get(&rel)
            && tracked.fetched_from_cloud
        {
            queue_cloud_release(
                &mut folder.pending_cloud_releases,
                rel,
                tracked.size_bytes,
                tracked.mtime_ns,
            );
        }
    }
    changed
}

/// Photo state that couldn't be read is kept beside the one that replaces it.
fn unread_photo_state_path(path: &Path) -> PathBuf {
    path.with_extension("json.unread")
}

/// Keep photo state that makes no sense beside the one that replaces it. An older
/// backup must not come back in its place.
fn set_photo_state_aside(path: &Path) {
    let backup = backup_path(path);
    let unread = if path.exists() { path } else { &backup };
    if fs::rename(unread, unread_photo_state_path(path)).is_ok() {
        let _ = fs::remove_file(&backup);
    }
}

/// What is saved about a folder's photos, or `Err` when it can't be read just now.
/// What is gone or makes no sense is lost, and is kept beside the new state.
fn load_photo_state(
    state_dir: &Path,
    folder: &FolderRecord,
    now_ms: i64,
) -> io::Result<Option<PhotoFolderState>> {
    let Some(path) = photo_state_path(state_dir, &folder.id) else {
        return Ok(None);
    };
    let opted_in = folder.photo_path_opted_in == Some(true);
    match read_with_backup(&path) {
        Ok(Some(bytes)) => {
            let state = PhotoFolderState::parse_json_bytes(&bytes);
            if state.is_some() || !opted_in {
                return Ok(state);
            }
            set_photo_state_aside(&path);
        }
        Err(_) if !opted_in => return Ok(None),
        // Nothing is kept for a folder until its setup is confirmed with photos on.
        Ok(None) => {
            if !opted_in || folder.mode == FolderMode::SettingUp || !folder.kinds.photos {
                return Ok(None);
            }
        }
        Err(err) => return Err(err),
    }
    Ok(Some(lost_photo_state(now_ms)))
}

fn lost_photo_state(now_ms: i64) -> PhotoFolderState {
    PhotoFolderState::lost(u64::try_from(now_ms).unwrap_or(1))
}

/// Every folder's photo state, and the folders whose state can't be read just now.
fn load_photo_states(
    state_dir: &Path,
    folders: &[FolderRecord],
    now_ms: i64,
) -> (HashMap<String, PhotoFolderState>, BTreeSet<String>) {
    let mut states = HashMap::new();
    let mut unread = BTreeSet::new();
    for folder in folders {
        match load_photo_state(state_dir, folder, now_ms) {
            Ok(Some(state)) => {
                states.insert(folder.id.clone(), state);
            }
            Ok(None) => {}
            Err(_) => {
                unread.insert(folder.id.clone());
            }
        }
    }
    (states, unread)
}

fn sweep_orphan_photo_states(state_dir: &Path, folders: &[FolderRecord]) {
    let dir = state_dir.join(PHOTOS_STATE_DIR);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let live: BTreeSet<&str> = folders.iter().map(|f| f.id.as_str()).collect();
    for entry in entries.flatten() {
        let path = entry.path();
        let keep = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            n.strip_suffix(".json")
                .or_else(|| n.strip_suffix(".json.bak"))
                .or_else(|| n.strip_suffix(".json.unread"))
                .is_some_and(|id| live.contains(id.strip_suffix(".cloud_requested").unwrap_or(id)))
        });
        if !keep {
            let _ = fs::remove_file(path);
        }
    }
}

pub(crate) fn is_still_photo_ext(ext: Option<&str>) -> bool {
    ext.is_some_and(|e| {
        SUPPORTED_STILL_EXTENSIONS
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}

fn is_under_any(rel_path: &str, dirs: &BTreeSet<String>) -> bool {
    dirs.iter().any(|dir| {
        rel_path
            .strip_prefix(dir.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

fn walked_to_photo_files(
    files: &[WalkedFile],
    mounts: &BTreeSet<String>,
) -> (Vec<WalkedPhotoFile>, Vec<WalkedPhotoFile>) {
    let mut all = Vec::with_capacity(files.len());
    let mut photos = Vec::new();
    for f in files {
        let wf = WalkedPhotoFile {
            rel_path: f.rel_path.clone(),
            inode: f.file_id.as_deref().map(file_id_to_inode),
            lasting_id: f.file_id.as_deref().and_then(lasting_file_id_to_inode),
            on_mount: is_under_any(&f.rel_path, mounts),
            size_bytes: f.size_bytes,
            mtime_ms: f.metadata.modified_ms,
            resident: !f.is_placeholder,
            is_placeholder: f.is_placeholder,
            is_screenshot: f.is_screenshot,
            extension: f.metadata.extension.clone(),
        };
        if !wf.is_screenshot && is_still_photo_ext(wf.extension.as_deref()) {
            photos.push(wf.clone());
        }
        all.push(wf);
    }
    (all, photos)
}

/// What was in a folder when it was opted in.
#[derive(Debug, Default)]
pub struct ExistingFiles {
    pub files: Vec<PreOptInEntry>,
    /// Whether the listing saw the whole folder.
    pub complete: bool,
    /// Where other disks are mounted inside the folder, whether or not they are in.
    mounts: BTreeSet<String>,
}

/// Walk an existing folder off-lock to capture every pre-existing file before
/// opting into the shared photo path without history.
#[must_use]
pub fn walk_existing_files_for_opt_in(root: &Path, platform: &dyn FolderPlatform) -> ExistingFiles {
    walk_existing_files_for_opt_in_with_options(root, platform, false)
}

/// Like `walk_existing_files_for_opt_in`, honoring `include_software_packages`.
#[must_use]
pub fn walk_existing_files_for_opt_in_with_options(
    root: &Path,
    platform: &dyn FolderPlatform,
    include_software_packages: bool,
) -> ExistingFiles {
    walk_folder_with_options(
        root,
        platform,
        WalkOptions {
            allow_cloud_dir_list: true,
            read_ads: false,
            unchanged_tracked: None,
            screenshot_probes: None,
            include_software_packages,
        },
    )
    .map(|mut walk| {
        let (files, _) = walked_to_photo_files(&walk.files, &walk.mounts);
        let complete =
            walk.complete && walk.mounts_out.is_empty() && walk.unreachable_prefixes.is_empty();
        walk.mounts.append(&mut walk.mounts_out);
        ExistingFiles {
            files: files.iter().map(PreOptInEntry::of).collect(),
            complete,
            mounts: walk.mounts,
        }
    })
    .unwrap_or_default()
}

/// Whether a look is to end now: the owner chose something, the app is quitting or the
/// computer is going to sleep.
fn is_stopped(stop: Option<&AtomicBool>) -> bool {
    stop.is_some_and(|flag| flag.load(Ordering::Acquire))
}

/// Whether a file couldn't be read because another app has it, or part of it, to itself:
/// Windows' sharing and lock violations.
fn is_in_use(err: &io::Error) -> bool {
    matches!(err.raw_os_error(), Some(32 | 33))
}

fn take_cloud_requested(
    requested: &mut Vec<CloudRequestedFile>,
    rel_path: &str,
    size_bytes: u64,
    mtime_ns: i128,
) -> bool {
    let matched = requested
        .iter()
        .any(|r| r.rel_path == rel_path && r.size_bytes == size_bytes && r.mtime_ns == mtime_ns);
    requested.retain(|r| r.rel_path != rel_path);
    matched
}

fn queue_cloud_release(
    queue: &mut Vec<PendingCloudRelease>,
    rel_path: String,
    size_bytes: u64,
    mtime_ns: i128,
) {
    queue.retain(|r| r.rel_path != rel_path);
    queue.push(PendingCloudRelease {
        photo_inode: None,
        rel_path,
        size_bytes,
        mtime_ns,
        retry_after_ms: 0,
        attempts: 0,
    });
}

fn collect_metadata_no_ads(path: &Path, fs_meta: &fs::Metadata) -> PlatformMetadata {
    let modified_ms = fs_meta.modified().map(system_time_ms).unwrap_or(0);
    let created_ms = fs_meta.created().ok().map(system_time_ms);
    let extension = extension_lower(path);
    let mime = guess_mime(extension.as_deref());
    PlatformMetadata {
        size_bytes: fs_meta.len(),
        modified_ms,
        created_ms,
        extension,
        mime,
        origin_url: None,
        referrer_url: None,
        origin_domain: None,
        zone_id: None,
    }
}

fn collect_metadata(
    root: &Path,
    path: &Path,
    fs_meta: &fs::Metadata,
    platform: &dyn FolderPlatform,
) -> PlatformMetadata {
    let mut meta = collect_metadata_no_ads(path, fs_meta);
    let zone = platform
        .read_zone_identifier(root, path)
        .unwrap_or_default();
    let origin_dom = zone.origin_url.as_deref().and_then(origin_domain);
    meta.origin_url = zone.origin_url;
    meta.referrer_url = zone.referrer_url;
    meta.origin_domain = origin_dom;
    meta.zone_id = zone.zone_id;
    meta
}

fn needs_text_sample(ext: Option<&str>, supported: &SupportedList) -> bool {
    ext.is_some_and(|e| {
        supported.note_extensions.contains(e)
            || (supported.transcript_extensions.contains(e) && !matches!(e, "vtt" | "srt"))
    })
}

fn span_start_ms(span: Span, now: Stamp, offset_at: impl Fn(i64) -> i32) -> i64 {
    use jiff::{Span as CalendarSpan, Timestamp, tz::Offset};
    let duration = match span {
        Span::All => return i64::MIN,
        Span::ThirtyDays => CalendarSpan::new().days(30),
        Span::SixMonths => CalendarSpan::new().months(6),
        Span::Year => CalendarSpan::new().years(1),
        Span::Nothing => CalendarSpan::new(),
    };
    let start = Timestamp::from_millisecond(now.ms).ok().and_then(|ts| {
        let today = Offset::from_seconds(now.offset_s)
            .ok()?
            .to_datetime(ts)
            .date();
        let first = today.checked_sub(duration).ok()?;
        Offset::UTC.to_timestamp(first.at(0, 0, 0, 0)).ok()
    });
    let Some(start) = start else {
        return now.local_midnight_ms();
    };
    let wall = start.as_second();
    // Locate the first instant of this civil day in the device's zone, including
    // offset changes between now and the target day and skipped local midnight.
    let (mut left, mut right) = (wall - 86_400, wall + 86_400);
    while left < right {
        let mid = left + (right - left) / 2;
        if mid + i64::from(offset_at(mid)) < wall {
            left = mid + 1;
        } else {
            right = mid;
        }
    }
    left * 1_000
}

/// Build a deterministic client-assigned folder ID matching
/// `^[a-z0-9][a-z0-9_-]{0,63}$` (protocol v3 contract).
fn make_folder_id(name: &str, canonical: &Path) -> String {
    let key = canonical.to_string_lossy().to_lowercase();
    let hash = &sha256_hex(key.as_bytes())[..8];
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if (ch == '-' || ch == '_' || ch == ' ') && !slug.is_empty() && !last_dash {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        format!("folder-{hash}")
    } else {
        format!("{slug}-{hash}")
    }
}

/// Whether a newer change to `rel_path` in `window` takes this one's place. A
/// rename says something else, so it stays.
fn replaces(ev: &PendingEvent, rel_path: &str, window: &Window) -> bool {
    ev.rel_path == rel_path
        && ev.window == *window
        && !matches!(ev.verb, ActivityVerb::Renamed | ActivityVerb::Removed)
}

/// Whether a change waits to read its file when it goes, so it can only go while the
/// file still has the same bytes.
fn needs_its_file(ev: &PendingEvent) -> bool {
    ev.delivery == DeliveryMode::Content && ev.note_payload.is_none()
}

/// Drop the waiting changes that a file going as details only takes the place of:
/// those in its window, and any that need the bytes it had. Says whether one was
/// part of the first import.
fn replace_with_details(folder: &mut FolderRecord, rel_path: &str, window: &Window) -> bool {
    let mut backfill = false;
    folder.pending.retain(|ev| {
        let goes =
            replaces(ev, rel_path, window) || (ev.rel_path == rel_path && needs_its_file(ev));
        backfill |= goes && ev.backfill;
        !goes
    });
    if let Some(tracked) = folder.files.get_mut(rel_path) {
        tracked.pending_revision_save_ms = None;
        tracked.pending_revision_hash = None;
    }
    backfill
}

/// Drop the waiting changes of a file that is no longer taken in, when they need the
/// bytes it had. Says whether there were any.
fn drop_unreadable(folder: &mut FolderRecord, rel_path: &str) -> bool {
    let before = folder.pending.len();
    folder
        .pending
        .retain(|ev| ev.rel_path != rel_path || !needs_its_file(ev));
    if folder.pending.len() == before {
        return false;
    }
    // If it gets those bytes back, they are still to go.
    if let Some(tracked) = folder.files.get_mut(rel_path) {
        tracked.content_hash = None;
        tracked.mtime_ns = READ_AGAIN;
    }
    if !folder.pending.iter().any(|ev| ev.backfill) {
        folder.backfill_total = 0;
        folder.backfill_done = 0;
    }
    true
}

/// A note's text as it is on disk now.
struct NoteChange {
    kind: FileKind,
    rel_path: String,
    text: Option<String>,
    content_hash: Option<String>,
    metadata: PlatformMetadata,
    backfill: bool,
    /// Sent before without an answer, so the journal may have it.
    was_tried: bool,
}

/// When a change happened: the file's own time, or now when that isn't later than
/// the note's `last` change. An older copy put back would otherwise be ignored.
fn change_ms(file_ms: i64, last: Option<i64>, now_ms: i64) -> i64 {
    let file_ms = file_ms.min(now_ms);
    if last.is_some_and(|last| file_ms <= last) {
        now_ms
    } else {
        file_ms
    }
}

/// Queue a note's current text, once per five-minute window. Text the journal
/// already has goes again only when another change to the note is still waiting.
fn queue_note_change(
    folder: &mut FolderRecord,
    platform: &dyn FolderPlatform,
    now_ms: i64,
    change: NoteChange,
) {
    let rel_path = change.rel_path;
    // It may have been a document until now, or have become one since.
    let is_document = match folder.files.get_mut(&rel_path) {
        Some(tracked) if tracked.kind == FileKind::Note => {
            tracked.pending_revision_save_ms = None;
            tracked.pending_revision_hash = None;
            false
        }
        tracked => tracked.is_some(),
    };
    let tracked = folder.files.get(&rel_path);
    let last = folder
        .pending
        .iter()
        .filter(|ev| note_paths(ev).any(|path| path == rel_path))
        .map(|ev| ev.event_ms)
        .chain(tracked.and_then(|t| t.last_note_ms))
        .chain(folder.left_names.get(&rel_path).copied())
        .max();
    let baseline = tracked
        .filter(|_| change.kind == FileKind::Note)
        .and_then(|t| t.last_note_text.as_deref());
    let undone = baseline
        .zip(change.text.as_deref())
        .is_some_and(|(before, after)| before.lines().eq(after.lines()));
    let verb = if baseline.is_some() || change.text.is_none() {
        ActivityVerb::Edited
    } else {
        ActivityVerb::Added
    };
    let original = folder
        .pending
        .iter()
        .rev()
        .find(|ev| ev.rel_path == rel_path && ev.verb == ActivityVerb::Added);
    let sight = folder
        .inventory
        .sight_ci(&rel_path, change.metadata.modified_ms, now_ms, true);
    let already_there = original.map_or(sight.already_there, |ev| ev.already_there);
    let mut event_ms = change_ms(sight.at_ms, last, now_ms);
    if let Some(ev) = original
        && verb == ActivityVerb::Added
        && ev.already_there == Some(false)
        && ev.window == platform.stamp_at(event_ms).window()
        && last == Some(ev.event_ms)
    {
        event_ms = ev.event_ms;
    }
    let stamp = platform.stamp_at(event_ms);
    let window = stamp.window();

    // One that was tried without an answer may be in the journal.
    let mut was_tried = change.was_tried;
    let mut backfill = change.backfill;
    folder.pending.retain(|ev| {
        // A document's bytes, or text that couldn't be read when it was queued, may
        // never match the file again, and would hold this one.
        let is_unread = is_text(ev.kind)
            && !(is_document && ev.kind != FileKind::Note)
            && ev.rel_path == rel_path
            && ev.delivery == DeliveryMode::Content
            && ev.note_payload.is_none();
        let is_kept = !replaces(ev, &rel_path, &window) && !(is_unread && change.text.is_some());
        if !is_kept {
            was_tried |= ev.tries > 0;
            backfill |= ev.backfill;
        }
        is_kept
    });
    // A rename waiting in this window takes the text with it, in one line, unless it
    // was tried already or another note has had the name since.
    let rename = folder.pending.iter().position(|ev| {
        ev.rel_path == rel_path
            && ev.verb == ActivityVerb::Renamed
            && ev.window == window
            && ev.tries == 0
    });
    let rename = rename.filter(|&at| {
        change.text.is_some()
            && !folder.pending.iter().enumerate().any(|(other, ev)| {
                other != at
                    && ev.event_ms >= folder.pending[at].event_ms
                    && note_paths(ev).any(|path| path == rel_path)
            })
    });
    let carries_text = !undone
        || was_tried
        || folder.pending.iter().enumerate().any(|(other, ev)| {
            Some(other) != rename && ev.rel_path == rel_path && ev.delivery == DeliveryMode::Content
        });
    if let Some(at) = rename {
        let rename = &mut folder.pending[at];
        rename.delivery = if carries_text {
            DeliveryMode::Content
        } else {
            DeliveryMode::MetadataOnly
        };
        if carries_text {
            rename.kind = change.kind;
        }
        rename.observed_ms = now_ms;
        rename.metadata = change.metadata;
        rename.content_hash = change.content_hash;
        rename.note_payload = change.text.filter(|_| carries_text);
        rename.content_refused = false;
        rename.backfill |= backfill;
        rename.tries = u32::from(was_tried);
        return;
    }
    if !carries_text {
        return;
    }
    folder.pending.push(PendingEvent {
        id: event_id_for(&folder.id, &rel_path, verb, event_ms),
        rel_path,
        previous_path: None,
        verb,
        already_there,
        kind: change.kind,
        delivery: DeliveryMode::Content,
        event_ms,
        observed_ms: now_ms,
        offset_s: stamp.offset_s,
        window,
        window_end_ms: stamp.window_end_ms(),
        metadata: change.metadata,
        content_hash: change.content_hash,
        note_payload: change.text,
        note_is_diff: false,
        is_revision: false,
        backfill,
        retry_at_ms: None,
        content_refused: false,
        tries: u32::from(was_tried),
    });
}

fn is_ordered(ev: &PendingEvent) -> bool {
    ev.kind == FileKind::Note
        || ev.note_payload.is_some()
        || matches!(ev.verb, ActivityVerb::Removed | ActivityVerb::Renamed)
}

/// A document's content replaces the note that had its name, so it goes after any
/// note text still waiting there.
fn follows_a_note(ev: &PendingEvent) -> bool {
    is_text(ev.kind) && !is_ordered(ev) && ev.delivery == DeliveryMode::Content
}

fn is_text(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::Note | FileKind::Document | FileKind::Transcript
    )
}

/// Keep when the journal saw a name a note can have left, until something is there
/// again.
fn remember_left_name(
    left_names: &mut BTreeMap<String, i64>,
    ev: &PendingEvent,
    note_extensions: &BTreeSet<String>,
) {
    let left = match ev.verb {
        ActivityVerb::Removed => Some(&ev.rel_path),
        _ => {
            left_names.remove(&ev.rel_path);
            ev.previous_path.as_ref()
        }
    };
    let can_be_note = |path: &&String| {
        extension_lower(Path::new(path)).is_some_and(|ext| note_extensions.contains(&ext))
    };
    if let Some(path) = left.filter(can_be_note) {
        left_names.insert(path.clone(), ev.event_ms);
        if left_names.len() > LEFT_NAMES_KEPT
            && let Some(oldest) = left_names.iter().min_by_key(|(_, ms)| **ms)
        {
            let oldest = oldest.0.clone();
            left_names.remove(&oldest);
        }
    }
}

/// Earlier versions kept changes whose bytes are gone. One could never go, and held
/// everything else in its window.
fn drop_stale_documents(folder: &mut FolderRecord) {
    let files = &mut folder.files;
    let downloaded = &mut folder.cloud_requested;
    for file in files.values_mut() {
        if file.kind == FileKind::Note || file.delivery != DeliveryMode::Content {
            file.pending_revision_save_ms = None;
            file.pending_revision_hash = None;
        }
        if file.kind != FileKind::Note
            && let Some(text) = &file.last_note_text
            && file.last_sent_hash != Some(sha256_hex(text.as_bytes()))
        {
            // The journal has had the document since, so it no longer holds this text.
            file.last_note_text = None;
        }
    }
    folder.pending.retain(|ev| {
        if ev.content_hash.is_none() || !needs_its_file(ev) {
            return true;
        }
        match files.get_mut(&ev.rel_path) {
            None => false,
            // Some were marked as notes, but a note's change carries its text.
            Some(file) if file.kind == FileKind::Note => file.content_hash == ev.content_hash,
            // As it was when the change was made, so there is nothing to check. An earlier
            // version could give a new version's change the old one's hash, so those are
            // read again.
            Some(file)
                if !ev.is_revision
                    && file.content_hash == ev.content_hash
                    && file.size_bytes == ev.metadata.size_bytes
                    && file.mtime_ns.div_euclid(1_000_000)
                        == i128::from(ev.metadata.modified_ms) =>
            {
                true
            }
            Some(file) => {
                file.content_hash.clone_from(&ev.content_hash);
                // Until its size or time changes, a copy this app downloaded is still
                // its own to free.
                if file.fetched_from_cloud && file.mtime_ns != READ_AGAIN {
                    downloaded.push(CloudRequestedFile {
                        rel_path: ev.rel_path.clone(),
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                    });
                }
                file.mtime_ns = READ_AGAIN;
                true
            }
        }
    });
}

/// Earlier versions gave a note put back with its old time that time, even with its
/// removal still waiting. It goes after the removal now, so it's dated just after it.
fn date_after_removals(folder: &mut FolderRecord, platform: &dyn FolderPlatform) {
    let mut last_ms: HashMap<String, i64> = HashMap::new();
    for ev in &mut folder.pending {
        if ev.verb == ActivityVerb::Removed {
            last_ms.insert(ev.rel_path.clone(), ev.event_ms);
        } else if ev.note_payload.is_some()
            && ev.verb != ActivityVerb::Renamed
            && let Some(last) = last_ms.get_mut(&ev.rel_path)
        {
            if ev.event_ms > *last {
                *last = ev.event_ms;
                continue;
            }
            *last += 1;
            let stamp = platform.stamp_at(*last);
            ev.event_ms = *last;
            ev.offset_s = stamp.offset_s;
            ev.window = stamp.window();
            ev.window_end_ms = stamp.window_end_ms();
            ev.id = event_id_for(&folder.id, &ev.rel_path, ev.verb, *last);
        }
    }
}

/// The paths a change names: the file's own, and the one it was renamed from.
fn note_paths(ev: &PendingEvent) -> impl Iterator<Item = &str> {
    std::iter::once(ev.rel_path.as_str()).chain(ev.previous_path.as_deref())
}

/// A folder's changes that can go now, oldest first. The journal ignores a note
/// change older than the one it holds, so a change waits until the one before it
/// on each of its paths can go in the same upload. A removal has no such check, and
/// takes away whatever note is there, so any file's has its place too, and so does
/// the rename that says which name to remove.
fn ready_changes(pending: &[PendingEvent], now_ms: i64, holds_photos: bool) -> Vec<&PendingEvent> {
    let mut changes: Vec<&PendingEvent> = pending.iter().collect();
    changes.sort_by(|a, b| {
        a.event_ms
            .cmp(&b.event_ms)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    // The window the latest change on each path goes in, or `None` while it waits.
    let mut latest: HashMap<&str, Option<&Window>> = HashMap::new();
    let last_text: HashMap<&str, i64> = changes
        .iter()
        .filter(|ev| ev.note_payload.is_some())
        .map(|ev| (ev.rel_path.as_str(), ev.event_ms))
        .collect();
    changes.retain(|ev| {
        let is_held =
            holds_photos && ev.kind == FileKind::Photo && ev.delivery == DeliveryMode::Content;
        let is_due =
            !is_held && ev.window_end_ms <= now_ms && ev.retry_at_ms.is_none_or(|at| at <= now_ms);
        if follows_a_note(ev)
            && let Some(last_ms) = last_text.get(ev.rel_path.as_str())
        {
            return is_due
                && *last_ms <= ev.event_ms
                && latest.get(ev.rel_path.as_str()) == Some(&Some(&ev.window));
        }
        if !is_ordered(ev) {
            return is_due;
        }
        let is_ready = is_due
            && note_paths(ev).all(|path| {
                latest
                    .get(path)
                    .is_none_or(|before| *before == Some(&ev.window))
            });
        for path in note_paths(ev) {
            latest.insert(path, is_ready.then_some(&ev.window));
        }
        is_ready
    });
    changes
}

/// One bad file holds its whole window, so once notes there have used up their retry
/// steps and newer changes wait behind them, they go one at a time, oldest first.
fn stuck_note<'a>(
    ready: &[&'a PendingEvent],
    pending: &'a [PendingEvent],
) -> Option<&'a PendingEvent> {
    let is_stuck = |ev: &PendingEvent| is_ordered(ev) && ev.tries as usize >= RETRY_MS.len();
    if !ready.iter().any(|ev| is_stuck(ev)) {
        return None;
    }
    let mut newest: HashMap<&str, i64> = HashMap::new();
    for ev in pending
        .iter()
        .filter(|ev| is_ordered(ev) || follows_a_note(ev))
    {
        for path in note_paths(ev) {
            let end = newest.entry(path).or_insert(ev.window_end_ms);
            *end = ev.window_end_ms.max(*end);
        }
    }
    let holds_newer = ready
        .iter()
        .any(|ev| is_stuck(ev) && note_paths(ev).any(|path| newest[path] > ev.window_end_ms));
    if !holds_newer {
        return None;
    }
    let mut older: BTreeSet<&str> = BTreeSet::new();
    ready.iter().copied().find(|ev| {
        if !is_ordered(ev) {
            return false;
        }
        let is_first = note_paths(ev).all(|path| !older.contains(path));
        older.extend(note_paths(ev));
        is_first && is_stuck(ev)
    })
}

fn event_id_for(folder_id: &str, rel_path: &str, verb: ActivityVerb, event_ms: i64) -> String {
    let raw = format!("{folder_id}:{rel_path}:{}:{event_ms}", verb.as_str());
    sha256_hex(raw.as_bytes())
}

fn prefix_overlaps_blocked_ci(prefix: &str, blocked: &BTreeSet<String>) -> bool {
    blocked
        .iter()
        .any(|b| path_in_prefix_ci(prefix, b) || path_in_prefix_ci(b, prefix))
}

/// Merge fresh walk exclusions with previously-excluded prefixes that overlap
/// downed mounts or unreachable/cloud-deferred directories, returning
/// `(excluded_packages, silent_excluded_packages, effective_retire)`.
fn reconcile_excluded_packages(
    folder: &FolderRecord,
    walk: &WalkOutcome,
    blocked_prefixes: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut next_excluded = walk.excluded_packages.clone();
    let mut next_silent = walk.silent_excluded_packages.clone();
    if !blocked_prefixes.is_empty() {
        for prev in &folder.excluded_packages {
            if prefix_overlaps_blocked_ci(prev, blocked_prefixes) {
                next_excluded.push(prev.clone());
            }
        }
        for prev in &folder.silent_excluded_packages {
            if prefix_overlaps_blocked_ci(prev, blocked_prefixes) {
                next_silent.push(prev.clone());
            }
        }
        next_excluded = merge_package_prefixes(next_excluded);
        next_silent.retain(|p| !path_under_prefixes_ci(p, &next_excluded));
        next_silent = merge_package_prefixes(next_silent);
    }
    let mut retire = walk.retire_prefixes.clone();
    retire.extend(next_excluded.iter().cloned());
    retire.extend(next_silent.iter().cloned());
    let effective_retire = merge_package_prefixes(retire);
    (next_excluded, next_silent, effective_retire)
}

/// Silently retire pending events and tracked files beneath `retire_prefixes`
/// while `include_software_packages` is off. Delivered records remain in
/// `folder.files` with `excluded_software_package = true` so zero `removed`
/// lines fire and toggling back on does not duplicate already-delivered items.
fn retire_software_packages(folder: &mut FolderRecord, retire_prefixes: &[String]) -> bool {
    if retire_prefixes.is_empty() {
        return false;
    }
    let mut changed = false;
    let before_pending = folder.pending.len();
    let mut dropped_backfill = 0u64;
    folder.pending.retain(|ev| {
        if path_under_prefixes_ci(&ev.rel_path, retire_prefixes) {
            if ev.backfill {
                dropped_backfill += 1;
            }
            return false;
        }
        true
    });
    if folder.pending.len() != before_pending {
        changed = true;
        if dropped_backfill > 0 {
            folder.backfill_total = folder.backfill_total.saturating_sub(dropped_backfill);
            if !folder.pending.iter().any(|ev| ev.backfill) {
                folder.backfill_total = 0;
                folder.backfill_done = 0;
            }
        }
    }
    let before_refused = folder.refused_files.len();
    folder
        .refused_files
        .retain(|rel| !path_under_prefixes_ci(rel, retire_prefixes));
    if folder.refused_files.len() != before_refused {
        changed = true;
    }

    let mut drop_undelivered = Vec::new();
    for (rel, tracked) in &mut folder.files {
        if !path_under_prefixes_ci(rel, retire_prefixes) {
            continue;
        }
        if !tracked.delivered_to_journal {
            drop_undelivered.push(rel.clone());
        } else if !tracked.excluded_software_package
            || tracked.pending_revision_save_ms.is_some()
            || tracked.pending_revision_hash.is_some()
            || tracked.fetched_from_cloud
        {
            tracked.excluded_software_package = true;
            tracked.pending_revision_save_ms = None;
            tracked.pending_revision_hash = None;
            tracked.fetched_from_cloud = false;
            changed = true;
        }
    }
    for rel in drop_undelivered {
        folder.files.remove(&rel);
        changed = true;
    }

    let before_req = folder.cloud_requested.len();
    folder
        .cloud_requested
        .retain(|r| !path_under_prefixes_ci(&r.rel_path, retire_prefixes));
    if folder.cloud_requested.len() != before_req {
        changed = true;
    }
    changed
}

struct WalkOptions<'a> {
    allow_cloud_dir_list: bool,
    read_ads: bool,
    unchanged_tracked: Option<&'a BTreeMap<String, TrackedFile>>,
    screenshot_probes: Option<&'a mut HashMap<String, (u64, i128, bool)>>,
    include_software_packages: bool,
}

struct DirWork {
    dir: PathBuf,
    prefix: String,
    name: String,
    sibling_dirs: Arc<Vec<String>>,
    sibling_files: Arc<Vec<String>>,
}

struct PendingSubdir {
    canon_raw: PathBuf,
    canon_clean: PathBuf,
    rel_path: String,
    name: String,
    is_disk: bool,
    is_placeholder: bool,
}

struct RawFileEntry {
    rel_path: String,
    abs_path: PathBuf,
    file_id: Option<String>,
    size_bytes: u64,
    mtime_ns: i128,
    base_meta: PlatformMetadata,
    fs_meta: fs::Metadata,
    is_placeholder: bool,
}

/// Recursively walk `root` in three stages:
/// 1. Metadata-only directory traversal + Phase A software-package pruning.
/// 2. Phase B tree-level software-package detection & filtering (before ANY
///    Zone.Identifier ADS read, PNG content probe, or cloud-entry accounting).
/// 3. Post-filter ADS, screenshot-content, and privacy-interval probes ONLY on
///    surviving non-package files.
fn walk_folder_with_options(
    root: &Path,
    platform: &dyn FolderPlatform,
    mut opts: WalkOptions<'_>,
) -> Result<WalkOutcome, ListingError> {
    if !root.exists() {
        return Err(ListingError::Missing);
    }
    let canonical_raw = fs::canonicalize(root).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            ListingError::Missing
        } else {
            ListingError::Incomplete(err)
        }
    })?;
    let canonical_root = strip_verbatim_prefix(&canonical_raw);
    if canonical_root != strip_verbatim_prefix(root) {
        return Err(ListingError::Incomplete(io::Error::other(
            "selected folder moved",
        )));
    }

    let own_folder = platform.screenshots_own_folder();
    let mut seen_local_probes: BTreeSet<String> = BTreeSet::new();
    let mut out = WalkOutcome {
        files: Vec::new(),
        unreadable: 0,
        complete: true,
        saw_cloud_entries: false,
        mounts: BTreeSet::new(),
        mounts_out: BTreeSet::new(),
        unreachable_prefixes: BTreeSet::new(),
        excluded_packages: Vec::new(),
        silent_excluded_packages: Vec::new(),
        retire_prefixes: Vec::new(),
    };
    let empty_sibs: Arc<Vec<String>> = Arc::new(Vec::new());
    let mut stack: Vec<DirWork> = vec![DirWork {
        dir: canonical_raw.clone(),
        prefix: String::new(),
        name: String::new(),
        sibling_dirs: Arc::clone(&empty_sibs),
        sibling_files: Arc::clone(&empty_sibs),
    }];
    let mut visited_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    visited_dirs.insert(canonical_root.clone());

    let mut phase_a_shown: Vec<String> = Vec::new();
    let mut phase_a_silent: Vec<String> = Vec::new();
    let mut raw_files: Vec<RawFileEntry> = Vec::new();
    let mut empty_dirs: Vec<String> = Vec::new();
    let mut placeholder_dirs: Vec<String> = Vec::new();
    let mut broken_symlink_dirs: Vec<(String, u64)> = Vec::new();

    while let Some(work) = stack.pop() {
        let is_root = work.prefix.is_empty();
        let dir_ids = platform.file_ids_in_dir(&work.dir);
        let mut dir_had_entry_error = false;
        let mut entry_errors: u64 = 0;
        let mut dir_broken_symlinks: u64 = 0;
        let mut child_dirs: Vec<String> = Vec::new();
        let mut child_files: Vec<String> = Vec::new();
        let mut pending_subdirs: Vec<PendingSubdir> = Vec::new();
        let mut pending_files: Vec<RawFileEntry> = Vec::new();
        let mut dir_mounts_out: Vec<String> = Vec::new();
        let mut dir_deferred_cloud_subdirs: Vec<String> = Vec::new();
        let mut dir_silent_cache_subdirs: Vec<String> = Vec::new();

        let result = visit_directory(&work.dir, |entry| {
            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                return Ok(());
            };
            if is_junk_entry(name) {
                return Ok(());
            }
            if is_partial_download(name) {
                return Ok(());
            }
            let abs_path = entry.path();
            let rel_path = if is_root {
                name.to_owned()
            } else {
                format!("{}/{name}", work.prefix)
            };
            let Ok(sym_meta) = entry.metadata() else {
                if is_root || opts.include_software_packages {
                    entry_errors += 1;
                    out.unreachable_prefixes.insert(rel_path);
                } else {
                    dir_had_entry_error = true;
                }
                return Ok(());
            };
            if platform.is_hidden_or_system(&sym_meta) {
                return Ok(());
            }
            let reparse = match platform.classify_entry_reparse(&abs_path, &sym_meta) {
                Ok(v) => v,
                Err(_) => {
                    if is_root || opts.include_software_packages {
                        entry_errors += 1;
                        out.unreachable_prefixes.insert(rel_path);
                    } else {
                        dir_had_entry_error = true;
                    }
                    return Ok(());
                }
            };
            let is_link = reparse == EntryReparseKind::SymlinkOrNonCloud;
            let is_disk = is_link && platform.is_disk_mount(&abs_path);
            if is_link && !symlink_stays_inside(&canonical_root, &abs_path) {
                // What was on a disk that is out isn't gone.
                if is_disk && fs::canonicalize(&abs_path).is_err() {
                    dir_mounts_out.push(rel_path);
                }
                return Ok(());
            }
            let (meta, is_placeholder) = if is_link {
                match fs::metadata(&abs_path) {
                    Ok(target_meta) => {
                        let ph = platform.is_cloud_placeholder(&abs_path, &target_meta);
                        (target_meta, ph)
                    }
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {
                        dir_broken_symlinks += 1;
                        return Ok(());
                    }
                    Err(_) => {
                        if is_root || opts.include_software_packages {
                            entry_errors += 1;
                            out.unreachable_prefixes.insert(rel_path);
                        } else {
                            dir_had_entry_error = true;
                        }
                        return Ok(());
                    }
                }
            } else {
                (sym_meta, reparse == EntryReparseKind::CloudPlaceholder)
            };
            if rel_path.len() > 1024
                || rel_path.contains('\\')
                || rel_path.chars().any(char::is_control)
            {
                return Ok(());
            }
            if meta.is_dir() {
                if is_photo_library_package_dir(name) {
                    return Ok(());
                }
                child_dirs.push(name.to_owned());
                if !opts.include_software_packages && is_silent_cache_dir_name(name) {
                    dir_silent_cache_subdirs.push(rel_path);
                    return Ok(());
                }
                if is_placeholder && !opts.allow_cloud_dir_list {
                    dir_deferred_cloud_subdirs.push(rel_path);
                    return Ok(());
                }
                match fs::canonicalize(&abs_path) {
                    Ok(canon_raw) => {
                        let canon_clean = strip_verbatim_prefix(&canon_raw);
                        if crate::classify::path_starts_with_ci(&canon_clean, &canonical_root) {
                            pending_subdirs.push(PendingSubdir {
                                canon_raw,
                                canon_clean,
                                rel_path,
                                name: name.to_owned(),
                                is_disk,
                                is_placeholder,
                            });
                        }
                    }
                    Err(_) => {
                        if is_root || opts.include_software_packages {
                            entry_errors += 1;
                            out.unreachable_prefixes.insert(rel_path);
                        } else {
                            dir_had_entry_error = true;
                        }
                    }
                }
                return Ok(());
            }
            if !meta.is_file() {
                return Ok(());
            }
            child_files.push(name.to_owned());
            let size_bytes = meta.len();
            let mtime_ns = meta
                .modified()
                .ok()
                .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
                    Ok(d) => d.as_nanos() as i128,
                    Err(e) => -(e.duration().as_nanos() as i128),
                })
                .unwrap_or(0);
            let base_meta = collect_metadata_no_ads(&abs_path, &meta);
            let file_id = dir_ids.get(&name_os).cloned();
            pending_files.push(RawFileEntry {
                rel_path,
                abs_path,
                file_id,
                size_bytes,
                mtime_ns,
                base_meta,
                fs_meta: meta,
                is_placeholder,
            });
            Ok(())
        });

        match result {
            Ok(()) => {}
            Err(ListingError::Missing) if is_root => {
                return Err(ListingError::Missing);
            }
            Err(ListingError::Incomplete(err)) if is_root => {
                return Err(ListingError::Incomplete(err));
            }
            Err(_) => {
                out.unreadable += 1;
                out.complete = false;
                out.unreachable_prefixes.insert(work.prefix);
                continue;
            }
        }

        if entry_errors > 0 {
            out.unreadable += entry_errors;
            out.complete = false;
        }
        // Complete-directory-only guard while filtering software packages:
        // never classify a partial listing on non-symlink entry errors.
        if !is_root && !opts.include_software_packages && dir_had_entry_error {
            out.unreadable += 1;
            out.complete = false;
            out.unreachable_prefixes.insert(work.prefix);
            continue;
        }

        if !is_root && !opts.include_software_packages {
            let c_dirs: Vec<&str> = child_dirs.iter().map(String::as_str).collect();
            let c_files: Vec<&str> = child_files.iter().map(String::as_str).collect();
            let s_dirs: Vec<&str> = work.sibling_dirs.iter().map(String::as_str).collect();
            let s_files: Vec<&str> = work.sibling_files.iter().map(String::as_str).collect();
            match classify_immediate_dir(&work.name, &c_dirs, &c_files, &s_dirs, &s_files) {
                ImmediateDirClass::SilentCache | ImmediateDirClass::ExcludeEmptyPackage => {
                    phase_a_silent.push(work.prefix);
                    continue;
                }
                ImmediateDirClass::ExcludePackage => {
                    phase_a_shown.push(work.prefix);
                    continue;
                }
                ImmediateDirClass::Keep => {}
            }
        }

        if dir_broken_symlinks > 0 {
            broken_symlink_dirs.push((work.prefix.clone(), dir_broken_symlinks));
        }
        for mount_out in dir_mounts_out {
            out.mounts_out.insert(mount_out);
        }
        phase_a_silent.extend(dir_silent_cache_subdirs);
        for deferred_cloud in dir_deferred_cloud_subdirs {
            out.complete = false;
            out.unreachable_prefixes.insert(deferred_cloud.clone());
            placeholder_dirs.push(deferred_cloud);
        }
        if !is_root && child_dirs.is_empty() && child_files.is_empty() {
            empty_dirs.push(format!("{}/", work.prefix));
        }
        raw_files.extend(pending_files);
        let next_sib_dirs = Arc::new(child_dirs);
        let next_sib_files = Arc::new(child_files);
        for sub in pending_subdirs {
            if sub.is_placeholder {
                placeholder_dirs.push(sub.rel_path.clone());
            }
            if visited_dirs.insert(sub.canon_clean) {
                if sub.is_disk {
                    out.mounts.insert(sub.rel_path.clone());
                }
                stack.push(DirWork {
                    dir: sub.canon_raw,
                    prefix: sub.rel_path,
                    name: sub.name,
                    sibling_dirs: Arc::clone(&next_sib_dirs),
                    sibling_files: Arc::clone(&next_sib_files),
                });
            }
        }
    }

    // Stage 2: Phase B tree detection & filtering BEFORE any ADS, screenshot
    // content, or cloud-placeholder accounting.
    if !opts.include_software_packages {
        let mut blocked = out.mounts_out.clone();
        blocked.extend(out.unreachable_prefixes.iter().cloned());
        let hits = detect_tree_packages(
            raw_files
                .iter()
                .map(|f| f.rel_path.as_str())
                .chain(empty_dirs.iter().map(String::as_str)),
        );
        let mut shown = phase_a_shown;
        let mut silent = phase_a_silent;
        for hit in hits {
            if prefix_overlaps_blocked_ci(&hit.rel_path, &blocked) {
                continue;
            }
            if hit.silent || hit.empty {
                silent.push(hit.rel_path);
            } else {
                shown.push(hit.rel_path);
            }
        }
        out.excluded_packages = merge_package_prefixes(shown);
        silent.retain(|p| !path_under_prefixes_ci(p, &out.excluded_packages));
        out.silent_excluded_packages = merge_package_prefixes(silent);
        let mut retire = out.excluded_packages.clone();
        retire.extend(out.silent_excluded_packages.iter().cloned());
        out.retire_prefixes = merge_package_prefixes(retire);

        if !out.retire_prefixes.is_empty() {
            raw_files.retain(|f| !path_under_prefixes_ci(&f.rel_path, &out.retire_prefixes));
            out.mounts
                .retain(|d| !path_under_prefixes_ci(d, &out.retire_prefixes));
            out.mounts_out
                .retain(|d| !path_under_prefixes_ci(d, &out.retire_prefixes));
            placeholder_dirs.retain(|d| !path_under_prefixes_ci(d, &out.retire_prefixes));
            broken_symlink_dirs
                .retain(|(d, _)| d.is_empty() || !path_under_prefixes_ci(d, &out.retire_prefixes));
        }
    }

    // Stage 3: Post-filter ADS, screenshot-content, and cloud accounting ONLY
    // on surviving non-package files.
    let broken_symlinks: u64 = broken_symlink_dirs.into_iter().map(|(_, n)| n).sum();
    if broken_symlinks > 0 {
        out.unreadable += broken_symlinks;
        out.complete = false;
    }
    out.saw_cloud_entries |= !placeholder_dirs.is_empty();
    out.files.reserve(raw_files.len());
    for raw in raw_files {
        if raw.is_placeholder {
            out.saw_cloud_entries = true;
        }
        let by_name = platform.is_screenshot_by_name_with_own(&raw.abs_path, own_folder.as_deref());
        let (platform_meta, is_screenshot) = if raw.is_placeholder {
            if let Some(probes) = opts.screenshot_probes.as_deref_mut() {
                probes.remove(&raw.rel_path);
            }
            // Never read Zone.Identifier ADS or file bytes on an online-only file.
            (raw.base_meta, by_name)
        } else {
            let unchanged_tracked = opts
                .unchanged_tracked
                .and_then(|files| files.get(&raw.rel_path))
                .is_some_and(|t| t.size_bytes == raw.size_bytes && t.mtime_ns == raw.mtime_ns);
            let pm = if !opts.read_ads || unchanged_tracked {
                raw.base_meta
            } else {
                collect_metadata(root, &raw.abs_path, &raw.fs_meta, platform)
            };
            let is_png = pm
                .extension
                .as_deref()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
            let shot = if by_name {
                if let Some(probes) = opts.screenshot_probes.as_deref_mut() {
                    probes.remove(&raw.rel_path);
                }
                true
            } else if !is_png {
                false
            } else if let Some(probes) = opts.screenshot_probes.as_deref_mut() {
                if let Some(&(cached_size, cached_mtime, cached_shot)) = probes.get(&raw.rel_path)
                    && cached_size == raw.size_bytes
                    && cached_mtime == raw.mtime_ns
                {
                    seen_local_probes.insert(raw.rel_path.clone());
                    cached_shot
                } else if let Some(probed) =
                    platform.is_screenshot_by_content(root, &raw.abs_path, pm.extension.as_deref())
                {
                    probes.insert(raw.rel_path.clone(), (raw.size_bytes, raw.mtime_ns, probed));
                    seen_local_probes.insert(raw.rel_path.clone());
                    probed
                } else {
                    probes.remove(&raw.rel_path);
                    out.unreadable += 1;
                    out.complete = false;
                    continue;
                }
            } else if let Some(probed) =
                platform.is_screenshot_by_content(root, &raw.abs_path, pm.extension.as_deref())
            {
                probed
            } else {
                out.unreadable += 1;
                out.complete = false;
                continue;
            };
            (pm, shot)
        };
        if is_screenshot
            && crate::platform::is_image_path(&raw.abs_path)
            && let Some(history) = platform.private_intervals()
            && let Err(err) = history.check(&raw.abs_path, &raw.fs_meta)
        {
            if err.kind() != io::ErrorKind::NotFound {
                out.complete = false;
                out.unreadable += 1;
            }
            continue;
        }
        out.files.push(WalkedFile {
            rel_path: raw.rel_path,
            abs_path: raw.abs_path,
            file_id: raw.file_id,
            size_bytes: raw.size_bytes,
            mtime_ns: raw.mtime_ns,
            metadata: platform_meta,
            is_screenshot,
            is_placeholder: raw.is_placeholder,
        });
    }
    if out.complete
        && let Some(probes) = opts.screenshot_probes.as_deref_mut()
    {
        probes.retain(|k, _| seen_local_probes.contains(k));
    }
    Ok(out)
}
#[cfg(test)]
mod range_tests {
    use super::*;
    fn stamp(utc: &str) -> i64 {
        utc.parse::<jiff::Timestamp>().unwrap().as_millisecond()
    }

    #[test]
    fn local_midnight_uses_calendar_days_clamped_months_and_the_offset_on_that_day() {
        let spring = stamp("2024-03-10T07:00:00Z") / 1000;
        let offset = |seconds| {
            if seconds < spring {
                -5 * 3600
            } else {
                -4 * 3600
            }
        };
        for (span, today, first) in [
            (
                Span::ThirtyDays,
                "2024-04-09T18:00:00Z",
                "2024-03-10T05:00:00Z",
            ),
            (
                Span::Nothing,
                "2024-03-10T17:00:00Z",
                "2024-03-10T05:00:00Z",
            ),
            (
                Span::SixMonths,
                "2024-08-31T16:00:00Z",
                "2024-02-29T05:00:00Z",
            ),
            (Span::Year, "2024-02-29T16:00:00Z", "2023-02-28T05:00:00Z"),
        ] {
            let ms = stamp(today);
            assert_eq!(
                span_start_ms(span, Stamp::new(ms, offset(ms / 1000)), offset),
                stamp(first)
            );
        }
    }
}
