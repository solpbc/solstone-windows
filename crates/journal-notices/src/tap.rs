// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One activation opens once. A later activation, after that open finishes,
//! is a new tap. The host object is present either way. `intent` and `id`
//! are set only for a tap.

use crate::keys::{is_notice_id, launch_uri, parse_launch};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRecord {
    pub id: String,
    pub digest: String,
    pub intent: String,
    pub opened: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrival {
    Navigate(OpenRecord),
    Duplicate,
    Rejected,
}

pub fn deliver(current: Option<&OpenRecord>, id: &str, digest: &str, nonce: &str) -> Arrival {
    if parse_launch(&launch_uri(id, digest)).is_none() || !is_notice_id(nonce) {
        return Arrival::Rejected;
    }
    if let Some(current) = current {
        if current.id == id && current.digest == digest && !current.opened {
            return Arrival::Duplicate;
        }
    }
    Arrival::Navigate(OpenRecord {
        id: id.to_owned(),
        digest: digest.to_owned(),
        intent: nonce.to_owned(),
        opened: false,
    })
}

/// Foreground is the visible uncovered unlocked detail for this notice.
/// The page function's id is the evidence. A URL, a missing function, a failed
/// load, and the list are not.
pub fn notice_foreground(visible_id: Option<&str>, id: &str, covered: bool, locked: bool) -> bool {
    if covered || locked || !is_notice_id(id) {
        return false;
    }
    visible_id.is_some_and(|seen| seen == id)
}

/// A script result from `__solstoneVisibleNoticeId`. Anything else is unknown.
pub fn visible_notice_sample(raw: Option<&str>) -> Option<String> {
    let text = selection_text(raw)?;
    is_notice_id(&text).then_some(text)
}

/// Delay between selection reads while the same visible window and tap stay active.
pub const SELECTION_RETRY_MS: u64 = 2_000;
/// Same bound as the journal window's ready wait. The watch stops here.
pub const SELECTION_LOAD_MS: u64 = 45_000;

/// `{v:1, visible, intent, id}`. Both `intent` and `id` are null without a tap.
pub fn host_document(visible: Option<bool>, tap: Option<&OpenRecord>) -> String {
    let visible = match visible {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    };
    let (intent, id) = match tap {
        Some(tap) => (format!("\"{}\"", tap.intent), format!("\"{}\"", tap.id)),
        None => ("null".to_owned(), "null".to_owned()),
    };
    format!("{{\"v\":1,\"visible\":{visible},\"intent\":{intent},\"id\":{id}}}")
}

/// What a feed presentation may do to the page host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostUpdate {
    /// An unopened tap is on this page. Leave its host alone.
    Keep,
    /// No pending tap on this page. A quiet host is safe.
    Quiet,
}

/// Independent feed traffic must not clear a pending matching host.
pub fn host_update(pending: Option<&OpenRecord>, path: Option<&str>) -> HostUpdate {
    let pending_page = pending.is_some_and(|open| {
        !open.opened && path == Some(format!("/app/notifications/{}", open.id).as_str())
    });
    if pending_page {
        HostUpdate::Keep
    } else {
        HostUpdate::Quiet
    }
}

/// The host to publish once a window is the registered journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisteredHost {
    /// This window is not registered. Leave the initializer alone.
    Hold,
    /// Concrete `visible`, no tap. A plain history open is this.
    Quiet { document: String },
    /// The unopened tap for this page.
    Selection { document: String, intent: String },
}

pub fn registered_host(
    current: Option<&str>,
    window_label: &str,
    visible: Option<bool>,
    pending: Option<&OpenRecord>,
    path: Option<&str>,
) -> RegisteredHost {
    if current != Some(window_label) {
        return RegisteredHost::Hold;
    }
    // A registered window never republishes the initializer's null.
    let visible = Some(visible.unwrap_or(false));
    let pending = pending.filter(|open| !open.opened);
    let matches = pending
        .as_ref()
        .is_some_and(|open| path == Some(format!("/app/notifications/{}", open.id).as_str()));
    if let Some(open) = pending.filter(|_| matches) {
        let document = host_document(visible, Some(open));
        RegisteredHost::Selection {
            document,
            intent: open.intent.clone(),
        }
    } else {
        RegisteredHost::Quiet {
            document: host_document(visible, None),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TapFile {
    pub memory: Option<OpenRecord>,
    pub stored_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionClock {
    /// Finished reads of this watch. The delay does not grow with the count.
    pub reads_already: u8,
    pub elapsed_ms: u64,
    /// The window that started this watch is still current.
    pub same_window: bool,
    /// The in-memory tap is still the one this watch opened.
    pub same_tap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionStep {
    /// Visible match of the current record. Drop the file only when its id is still this one.
    Retire { drop_stored: bool },
    /// Read this same window and tap again after `after_ms`. The load bound ends it.
    Again { after_ms: u64 },
    /// Still unmatched, or the view is not visible. Leave the unopened record and the file.
    Pending,
    /// A late or foreign body, a new window, or a newer tap. Leave the record and the file.
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetireResult {
    Both,
    MemoryOnly,
    Missed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resume {
    Leave,
    Open { id: String, digest: String },
}

/// `null` from the script is a missing selection, not a foreign one.
pub fn selection_text(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return None;
    }
    if let Ok(serde_json::Value::String(inner)) = serde_json::from_str::<serde_json::Value>(trimmed)
    {
        let inner = inner.trim();
        if inner.is_empty() || inner == "null" {
            return None;
        }
        return Some(inner.to_owned());
    }
    Some(trimmed.to_owned())
}

pub fn selection_step(
    file: &TapFile,
    visible: Option<bool>,
    body: Option<&str>,
    clock: SelectionClock,
) -> SelectionStep {
    if !clock.same_window || !clock.same_tap {
        return SelectionStep::Ignore;
    }
    // Cover and a hidden window stay unmatched. A visible flag of null does not count.
    if visible != Some(true) {
        return SelectionStep::Pending;
    }
    let Some(current) = file.memory.as_ref() else {
        return SelectionStep::Ignore;
    };
    if let Some(body) = body {
        if !selection_matches(current, body) {
            return SelectionStep::Ignore;
        }
        return SelectionStep::Retire {
            drop_stored: file.stored_id.as_deref() == Some(current.id.as_str()),
        };
    }
    if clock.elapsed_ms >= SELECTION_LOAD_MS {
        return SelectionStep::Pending;
    }
    let remaining = SELECTION_LOAD_MS - clock.elapsed_ms;
    // A short miss is not the last look. The same delay repeats until the bound.
    SelectionStep::Again {
        after_ms: SELECTION_RETRY_MS.min(remaining),
    }
}

/// Retire only when the in-memory record still matches. A stored id that has
/// moved on to B stays on disk.
pub fn retire_if_current(file: &mut TapFile, body: &str) -> RetireResult {
    let Some(current) = file.memory.clone() else {
        return RetireResult::Missed;
    };
    if !selection_matches(&current, body) {
        return RetireResult::Missed;
    }
    file.memory = None;
    if file.stored_id.as_deref() == Some(current.id.as_str()) {
        file.stored_id = None;
        RetireResult::Both
    } else {
        RetireResult::MemoryOnly
    }
}

/// A failed open drops the in-memory tap and leaves the durable one.
pub fn note_open_failed(file: &mut TapFile, intent: &str) {
    if file
        .memory
        .as_ref()
        .is_some_and(|open| open.intent == intent && !open.opened)
    {
        file.memory = None;
    }
}

/// A normal launch with nothing pending leaves the journal alone.
/// An in-memory tap that already opened stays put. It must not fall through
/// to a file the removal could not delete.
pub fn resume_target(
    memory: Option<&OpenRecord>,
    stored_id: Option<&str>,
    stored_digest: Option<&str>,
    navigating: bool,
    covered: bool,
) -> Resume {
    if navigating || covered {
        return Resume::Leave;
    }
    if let Some(open) = memory {
        if open.opened {
            return Resume::Leave;
        }
        return Resume::Open {
            id: open.id.clone(),
            digest: open.digest.clone(),
        };
    }
    if let (Some(id), Some(digest)) = (stored_id, stored_digest) {
        return Resume::Open {
            id: id.to_owned(),
            digest: digest.to_owned(),
        };
    }
    Resume::Leave
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingRemove {
    /// The file still names this record. Delete it under the tap lock.
    ThisFile,
    /// The file names a newer tap, or there is no file. Do not delete it.
    LeaveFile,
    /// This body is not the current tap.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetireFinish {
    /// Do not change the host.
    Missed,
    /// The current tap was retired. Publish whatever the lock holds afterward.
    Retired,
    /// The selection matched and the file delete failed. The memory record stays.
    Kept,
}

/// What to do with the pending file. Read `stored_id` under the tap lock.
pub fn pending_remove(file: &TapFile, body: &str) -> PendingRemove {
    let mut copy = file.clone();
    match retire_if_current(&mut copy, body) {
        RetireResult::Both => PendingRemove::ThisFile,
        RetireResult::MemoryOnly => PendingRemove::LeaveFile,
        RetireResult::Missed => PendingRemove::None,
    }
}

/// Apply the selection. `removed` is true only when this record's file was
/// deleted, or was already gone. A failed delete keeps the record and marks
/// it opened so a resume does not play it again while this process is up.
pub fn finish_retire(file: &mut TapFile, body: &str, removed: bool) -> RetireFinish {
    let before = file.memory.clone();
    match retire_if_current(file, body) {
        RetireResult::Missed => RetireFinish::Missed,
        RetireResult::MemoryOnly => RetireFinish::Retired,
        RetireResult::Both => {
            if removed {
                RetireFinish::Retired
            } else if let Some(mut record) = before {
                record.opened = true;
                file.stored_id = Some(record.id.clone());
                file.memory = Some(record);
                RetireFinish::Kept
            } else {
                RetireFinish::Missed
            }
        }
    }
}

/// True when the page published `{v:1, intent, id}` for this pending tap.
pub fn selection_matches(current: &OpenRecord, body: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return false;
    };
    value.get("v").and_then(|v| v.as_u64()) == Some(1)
        && value.get("intent").and_then(|v| v.as_str()) == Some(current.intent.as_str())
        && value.get("id").and_then(|v| v.as_str()) == Some(current.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const DIGEST: &str = "0123456789abcdef";
    const NONCE: &str = "abcdefabcdefabcdefabcdefabcdefab";
    const LATER: &str = "fedcba9876543210fedcba9876543210";

    #[test]
    fn the_same_activation_does_not_navigate_twice_and_a_later_one_does() {
        let first = deliver(None, ID, DIGEST, NONCE);
        let Arrival::Navigate(mut open) = first else {
            panic!("first");
        };
        assert!(matches!(
            deliver(Some(&open), ID, DIGEST, LATER),
            Arrival::Duplicate
        ));
        open.opened = true;
        match deliver(Some(&open), ID, DIGEST, LATER) {
            Arrival::Navigate(next) => {
                assert_eq!(next.intent, LATER);
                assert!(!next.opened);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_failed_load_does_not_suppress_and_a_rendered_detail_does() {
        assert!(
            !notice_foreground(None, ID, false, false),
            "a failed load or the list has no visible id"
        );
        assert!(!notice_foreground(Some(ID), ID, true, false));
        assert!(!notice_foreground(Some(ID), ID, false, true));
        assert!(notice_foreground(Some(ID), ID, false, false));
        assert!(
            !notice_foreground(Some(ID), LATER, false, false),
            "a visible A does not suppress B"
        );
        assert!(visible_notice_sample(None).is_none());
        assert!(visible_notice_sample(Some("null")).is_none());
        assert_eq!(
            visible_notice_sample(Some(&format!("\"{ID}\""))).as_deref(),
            Some(ID)
        );
        assert!(visible_notice_sample(Some("\"/app/notifications/\"")).is_none());
        assert!(visible_notice_sample(Some(
            "\"https://journal.example/app/notifications/0123456789abcdef0123456789abcdef\""
        ))
        .is_none());
        let quiet = host_document(Some(true), None);
        assert!(quiet.contains("\"intent\":null"));
        assert!(quiet.contains("\"id\":null"));
        assert!(quiet.contains("\"v\":1"));
        let tap = OpenRecord {
            id: ID.to_owned(),
            digest: DIGEST.to_owned(),
            intent: NONCE.to_owned(),
            opened: true,
        };
        let loud = host_document(Some(false), Some(&tap));
        assert!(loud.contains(&format!("\"intent\":\"{NONCE}\"")));
        assert!(loud.contains(&format!("\"id\":\"{ID}\"")));
        assert!(!loud.contains("client_cert_sha256"));
    }

    #[test]
    fn a_matching_selection_names_the_pending_tap() {
        let open = OpenRecord {
            id: ID.to_owned(),
            digest: DIGEST.to_owned(),
            intent: NONCE.to_owned(),
            opened: false,
        };
        let body = format!(r#"{{"v":1,"intent":"{NONCE}","id":"{ID}"}}"#);
        assert!(selection_matches(&open, &body));
        assert!(!selection_matches(&open, "null"));
        assert!(!selection_matches(
            &open,
            r#"{"v":1,"intent":"abcdefabcdefabcdefabcdefabcdefab","id":"00000000000000000000000000000000"}"#
        ));
    }

    fn record(id: &str, intent: &str) -> OpenRecord {
        OpenRecord {
            id: id.to_owned(),
            digest: DIGEST.to_owned(),
            intent: intent.to_owned(),
            opened: false,
        }
    }

    fn body(id: &str, intent: &str) -> String {
        format!(r#"{{"v":1,"intent":"{intent}","id":"{id}"}}"#)
    }

    fn clock(reads: u8, elapsed: u64) -> SelectionClock {
        SelectionClock {
            reads_already: reads,
            elapsed_ms: elapsed,
            same_window: true,
            same_tap: true,
        }
    }

    /// Fixture clock. Not installed WebView proof: the page body is supplied by the test.
    #[test]
    fn a_detail_visible_from_three_to_ten_seconds_retires_before_back() {
        let matched = body(ID, NONCE);
        let page = format!("/app/notifications/{ID}");
        let mut watched = TapFile {
            memory: Some(record(ID, NONCE)),
            stored_id: Some(ID.to_owned()),
        };
        assert!(selection_text(None).is_none());
        assert!(selection_text(Some("null")).is_none());
        assert_eq!(
            host_update(watched.memory.as_ref(), Some(&page)),
            HostUpdate::Keep,
            "an unrelated toast does not clear this host"
        );
        assert_eq!(
            selection_step(&watched, Some(false), Some(&matched), clock(1, 4_000)),
            SelectionStep::Pending,
            "cover stops without retiring"
        );
        assert_eq!(
            selection_step(
                &watched,
                Some(true),
                Some(&matched),
                SelectionClock {
                    reads_already: 1,
                    elapsed_ms: 4_000,
                    same_window: false,
                    same_tap: true,
                }
            ),
            SelectionStep::Ignore,
            "a different window does not consume the tap"
        );
        assert_eq!(
            selection_step(
                &watched,
                Some(true),
                None,
                SelectionClock {
                    reads_already: 1,
                    elapsed_ms: 4_000,
                    same_window: true,
                    same_tap: false,
                }
            ),
            SelectionStep::Ignore,
            "a newer tap stops this watch"
        );
        assert!(
            matches!(
                selection_step(&watched, Some(true), None, clock(2, 4_000)),
                SelectionStep::Again {
                    after_ms: SELECTION_RETRY_MS
                }
            ),
            "a missing or late bridge result does not retire"
        );
        assert_eq!(watched.stored_id.as_deref(), Some(ID));

        let dir = std::env::temp_dir().join(format!(
            "solstone-notice-pending-{}-{}",
            std::process::id(),
            NONCE
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pending = dir.join("notice-pending.json");
        let pair = crate::pending_pair(ID, DIGEST).expect("launch shape");
        std::fs::write(
            &pending,
            format!(r#"{{"id":"{}","digest":"{}"}}"#, pair.0, pair.1),
        )
        .unwrap();
        let mut elapsed = 0u64;
        let mut reads = 0u8;
        let mut retired_at = None;
        while elapsed < 10_000 {
            let shown = if (3_000..10_000).contains(&elapsed) {
                Some(matched.clone())
            } else {
                None
            };
            match selection_step(
                &watched,
                Some(true),
                shown.as_deref(),
                clock(reads, elapsed),
            ) {
                SelectionStep::Again { after_ms } => {
                    assert!(after_ms > 0 && after_ms <= SELECTION_RETRY_MS);
                    elapsed += after_ms;
                    reads = reads.saturating_add(1);
                }
                SelectionStep::Retire { drop_stored } => {
                    assert!(drop_stored);
                    let body = shown.expect("a retire carries the selection");
                    assert_eq!(pending_remove(&watched, &body), PendingRemove::ThisFile);
                    let removed = std::fs::remove_file(&pending).is_ok();
                    assert!(removed, "the temporary pending file deletes");
                    assert_eq!(
                        finish_retire(&mut watched, &body, removed),
                        RetireFinish::Retired
                    );
                    retired_at = Some(elapsed);
                    break;
                }
                other => panic!("{other:?} at {elapsed}"),
            }
            assert!(reads < 30, "the cadence did not retire");
        }
        let _ = std::fs::remove_dir_all(&dir);
        let retired_at = retired_at.expect("retire before Back");
        assert!((3_000..10_000).contains(&retired_at));
        assert!(!pending.exists());
        assert!(watched.memory.is_none());
        assert!(watched.stored_id.is_none());
        assert_eq!(
            resume_target(None, None, None, false, false),
            Resume::Leave,
            "a relaunch after the selection leaves the journal alone"
        );

        let sibling = TapFile {
            memory: Some(record(LATER, LATER)),
            stored_id: Some(LATER.to_owned()),
        };
        assert_eq!(
            selection_step(
                &sibling,
                Some(true),
                Some(&matched),
                clock(reads, retired_at)
            ),
            SelectionStep::Ignore
        );
        assert_eq!(sibling.stored_id.as_deref(), Some(LATER));
        assert_ne!(crate::tag_for(LATER), "state");
        assert_eq!(
            selection_step(&sibling, Some(true), None, clock(reads, SELECTION_LOAD_MS)),
            SelectionStep::Pending,
            "the load bound ends an empty watch"
        );
        assert_eq!(sibling.stored_id.as_deref(), Some(LATER));
    }

    #[test]
    fn a_plain_history_open_publishes_a_visible_host_and_does_not_invent_a_tap() {
        let label = "journal-1";
        let history = "/app/notifications/";
        assert_eq!(
            registered_host(None, label, Some(true), None, Some(history)),
            RegisteredHost::Hold,
            "no previous window has not registered"
        );
        match registered_host(Some(label), label, Some(true), None, Some(history)) {
            RegisteredHost::Quiet { document } => {
                assert!(document.contains("\"visible\":true"));
                assert!(document.contains("\"intent\":null"));
                assert!(document.contains("\"id\":null"));
                assert!(!document.contains("\"visible\":null"));
            }
            other => panic!("{other:?}"),
        }
        match registered_host(Some(label), label, None, None, Some(history)) {
            RegisteredHost::Quiet { document } => {
                assert!(document.contains("\"visible\":false"));
                assert!(!document.contains("\"visible\":null"));
            }
            other => panic!("{other:?}"),
        }
        let tap = record(ID, NONCE);
        match registered_host(Some(label), label, Some(true), Some(&tap), Some(history)) {
            RegisteredHost::Quiet { document } => {
                assert!(document.contains("\"intent\":null"));
                assert!(!document.contains(ID));
            }
            other => panic!("{other:?}"),
        }
        let path = format!("/app/notifications/{ID}");
        match registered_host(Some(label), label, Some(true), Some(&tap), Some(&path)) {
            RegisteredHost::Selection { document, intent } => {
                assert_eq!(intent, NONCE);
                assert!(document.contains(&format!("\"id\":\"{ID}\"")));
                assert!(document.contains("\"visible\":true"));
                assert!(!document.contains("\"digest\""));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            registered_host(
                Some("journal-2"),
                label,
                Some(true),
                Some(&tap),
                Some(&path)
            ),
            RegisteredHost::Hold
        );
    }

    #[test]
    fn an_unrelated_toast_keeps_the_pending_host() {
        let page = format!("/app/notifications/{ID}");
        let pending = record(ID, NONCE);
        assert_eq!(host_update(Some(&pending), Some(&page)), HostUpdate::Keep);
        let other = format!("/app/notifications/{LATER}");
        assert_eq!(host_update(Some(&pending), Some(&other)), HostUpdate::Quiet);
        assert_eq!(host_update(None, Some(&page)), HostUpdate::Quiet);
        assert_eq!(host_update(Some(&pending), None), HostUpdate::Quiet);
        let mut opened = pending.clone();
        opened.opened = true;
        assert_eq!(host_update(Some(&opened), Some(&page)), HostUpdate::Quiet);
    }

    #[test]
    fn a_late_selection_of_a_does_not_drop_superseding_b() {
        let mut file = TapFile {
            memory: Some(record(LATER, LATER)),
            stored_id: Some(LATER.to_owned()),
        };
        assert_eq!(
            selection_step(&file, Some(true), Some(&body(ID, NONCE)), clock(0, 0)),
            SelectionStep::Ignore
        );
        assert_eq!(
            retire_if_current(&mut file, &body(ID, NONCE)),
            RetireResult::Missed
        );
        assert_eq!(file.stored_id.as_deref(), Some(LATER));
        let mut stale_memory = TapFile {
            memory: Some(record(ID, NONCE)),
            stored_id: Some(LATER.to_owned()),
        };
        assert_eq!(
            retire_if_current(&mut stale_memory, &body(ID, NONCE)),
            RetireResult::MemoryOnly
        );
        assert_eq!(stale_memory.stored_id.as_deref(), Some(LATER));
    }

    #[test]
    fn a_failed_removal_keeps_the_open_and_a_newer_file_is_not_deleted() {
        let mut matched = TapFile {
            memory: Some(record(ID, NONCE)),
            stored_id: Some(ID.to_owned()),
        };
        assert_eq!(
            pending_remove(&matched, &body(ID, NONCE)),
            PendingRemove::ThisFile
        );
        assert_eq!(
            finish_retire(&mut matched, &body(ID, NONCE), false),
            RetireFinish::Kept
        );
        let kept = matched.memory.expect("memory stays");
        assert!(kept.opened);
        assert_eq!(kept.id, ID);
        assert_eq!(
            resume_target(Some(&kept), Some(ID), Some(DIGEST), false, false),
            Resume::Leave
        );
        let mut moved = TapFile {
            memory: Some(record(ID, NONCE)),
            stored_id: Some(LATER.to_owned()),
        };
        assert_eq!(
            pending_remove(&moved, &body(ID, NONCE)),
            PendingRemove::LeaveFile
        );
        assert_eq!(
            finish_retire(&mut moved, &body(ID, NONCE), false),
            RetireFinish::Retired
        );
        assert!(moved.memory.is_none());
        assert_eq!(moved.stored_id.as_deref(), Some(LATER));
        let mut current = TapFile {
            memory: Some(record(LATER, LATER)),
            stored_id: Some(LATER.to_owned()),
        };
        assert_eq!(
            pending_remove(&current, &body(ID, NONCE)),
            PendingRemove::None
        );
        assert_eq!(
            finish_retire(&mut current, &body(ID, NONCE), false),
            RetireFinish::Missed
        );
        assert_eq!(
            current.memory.as_ref().map(|open| open.id.as_str()),
            Some(LATER)
        );
    }

    #[test]
    fn a_failed_open_keeps_the_file_and_cover_waits_until_return() {
        let mut file = TapFile {
            memory: Some(record(ID, NONCE)),
            stored_id: Some(ID.to_owned()),
        };
        note_open_failed(&mut file, NONCE);
        assert!(
            file.memory.is_none(),
            "an ignored or failed navigation does not mark the tap opened"
        );
        assert_eq!(file.stored_id.as_deref(), Some(ID));
        assert_eq!(
            resume_target(None, Some(ID), Some(DIGEST), false, true),
            Resume::Leave
        );
        match resume_target(None, Some(ID), Some(DIGEST), false, false) {
            Resume::Open { id, digest } => {
                assert_eq!(id, ID);
                assert_eq!(digest, DIGEST);
            }
            Resume::Leave => panic!("return should open the stored tap"),
        }
        assert_eq!(resume_target(None, None, None, true, false), Resume::Leave);
    }
}
