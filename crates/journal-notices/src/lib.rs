// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows-specific helpers layered over the vendored `solstone-notice-presentation`
//! crate: WinRT toast keys, local alert preferences, device-problem history, and
//! click-to-open tap state. This crate does not open network connections.

mod device;
mod keys;
mod preference;
mod tap;

pub use device::{
    device_post_body, format_rfc3339_utc_secs, is_valid_event_id, parse_rfc3339_utc_secs,
    DeviceEvent, DeviceEventKind, DeviceFlushPolicy, DeviceLoadError, DevicePendingBook,
    DevicePostSnapshot, DEVICE_BACKOFF_SECS, DEVICE_PENDING_CAP,
};
pub use keys::{
    binding_hash, group_digest, intent_from, launch_uri, parse_launch, pending_pair, tag_for,
    LaunchRef,
};
pub use preference::Preferences;
pub use solstone_notice_presentation::{
    self as presentation, backoff, book, protocol, Arrival as PresentationArrival, Decision,
    Disposition, Effect, Fact, Revision,
};
pub use tap::{
    deliver, finish_retire, host_document, host_update, note_open_failed, notice_foreground,
    pending_remove, registered_host, resume_target, retire_if_current, selection_matches,
    selection_step, selection_text, visible_notice_sample, Arrival, HostUpdate, OpenRecord,
    PendingRemove, RegisteredHost, Resume, RetireFinish, RetireResult, SelectionClock,
    SelectionStep, TapFile, SELECTION_LOAD_MS, SELECTION_RETRY_MS,
};
