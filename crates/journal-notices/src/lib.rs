// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Subscriber records for one paired journal. The presentation rule is the
//! vendored `decide`. This crate does not open a network connection.

mod book;
mod device;
mod door;
mod feed;
mod keys;
mod preference;
mod probe;
mod tap;

pub use book::{
    confirmed_absent, detail_http, interrupts_unless_visible, removal, Book, Consideration,
    DetailHttp, Lens, NoticeOp, NoticeRow, NoticeState, Posted, Removal,
};
pub use device::{
    binding_hash, classify_device_post, device_post_body, format_rfc3339_utc_secs,
    is_valid_event_id, parse_rfc3339_utc_secs, DeviceEvent, DeviceEventKind, DeviceFlushPolicy,
    DeviceLoadError, DevicePendingBook, DevicePostOutcome, DevicePostSnapshot, DEVICE_BACKOFF_SECS,
    DEVICE_PENDING_CAP,
};
pub use door::{
    history_click, history_door, named_door, uncover, DoorState, HistoryClick, HistoryDoor,
};
pub use feed::{
    detail_in_scope, feed_gap, parse_changes, parse_detail, parse_snapshot, protocol_version,
    row_from_detail, ChangeBody, FeedGap, ItemDetail, ItemText, Snapshot,
};
pub use keys::{
    group_digest, intent_from, launch_uri, parse_launch, pending_pair, tag_for, LaunchRef,
};
pub use preference::Preferences;
pub use probe::{classify_probe, follow_on, holds_without_probe, Probe, ProbeHttp};
pub use solstone_notice_presentation::Effect;
pub use tap::{
    deliver, finish_retire, host_document, host_update, note_open_failed, notice_foreground,
    pending_remove, registered_host, resume_target, retire_if_current, selection_matches,
    selection_step, selection_text, visible_notice_sample, Arrival, HostUpdate, OpenRecord,
    PendingRemove, RegisteredHost, Resume, RetireFinish, RetireResult, SelectionClock,
    SelectionStep, TapFile, SELECTION_LOAD_MS, SELECTION_RETRY_MS,
};
