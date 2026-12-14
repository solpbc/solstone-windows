// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Per-id revision, settled, and the feed cursor. `decide` is the only rule.

use std::collections::BTreeMap;

use solstone_notice_presentation::{
    decide, Arrival, Decision, Disposition, Effect, Fact, Revision,
};

use crate::keys::{group_digest, launch_uri, tag_for};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeState {
    Event,
    Active,
    Resolved,
    Withdrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeOp {
    Upsert,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeRow {
    pub id: String,
    /// Change-feed revision. On a snapshot this is the collection revision.
    pub feed_revision: u64,
    pub state: NoticeState,
    pub read: bool,
    pub alert: bool,
    pub op: NoticeOp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lens {
    pub preference: bool,
    pub permission: bool,
    pub foreground: bool,
    pub scope_changed: bool,
    pub same_scope: bool,
    pub arrival: Arrival,
}

impl Lens {
    pub fn live(foreground: bool) -> Self {
        Self {
            preference: true,
            permission: true,
            foreground,
            scope_changed: false,
            same_scope: true,
            arrival: Arrival::Live,
        }
    }

    pub fn catch_up() -> Self {
        Self {
            arrival: Arrival::CatchUp,
            foreground: false,
            ..Self::live(false)
        }
    }

    /// Replace the gates `catch_up` copies from a live lens. An opted-out
    /// outstanding toast clears. It does not post again.
    pub fn gated(mut self, preference: bool, permission: bool) -> Self {
        self.preference = preference;
        self.permission = permission;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct IdRec {
    revision: Option<u64>,
    settled: bool,
    outstanding: bool,
    seen_read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posted {
    pub id: String,
    pub tag: String,
    pub group: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consideration {
    pub fact: Fact,
    pub decision: Decision,
    pub tag: String,
    pub group: String,
    pub launch: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Book {
    pub cursor: Option<u64>,
    binding: String,
    generation: String,
    ids: BTreeMap<String, IdRec>,
}

impl Book {
    pub fn new(binding: impl Into<String>, generation: impl Into<String>) -> Self {
        Self {
            cursor: None,
            binding: binding.into(),
            generation: generation.into(),
            ids: BTreeMap::new(),
        }
    }

    pub fn generation(&self) -> &str {
        &self.generation
    }

    pub fn group(&self) -> String {
        group_digest(&self.binding, &self.generation)
    }

    /// Cursor and per-id records. The pairing binding is not in this document.
    pub fn to_cache(&self) -> String {
        let mut ids = serde_json::Map::new();
        for (id, rec) in &self.ids {
            ids.insert(
                id.clone(),
                serde_json::json!({
                    "revision": rec.revision,
                    "settled": rec.settled,
                    "outstanding": rec.outstanding,
                    "seen_read": rec.seen_read,
                }),
            );
        }
        serde_json::Value::Object({
            let mut root = serde_json::Map::new();
            root.insert(
                "since".to_owned(),
                match self.cursor {
                    Some(cursor) => serde_json::json!(cursor),
                    None => serde_json::Value::Null,
                },
            );
            root.insert("ids".to_owned(), serde_json::Value::Object(ids));
            root
        })
        .to_string()
    }

    pub fn load_cache(&mut self, text: &str) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
            return;
        };
        self.cursor = value.get("since").and_then(|v| v.as_u64());
        self.ids.clear();
        let Some(ids) = value.get("ids").and_then(|v| v.as_object()) else {
            return;
        };
        for (id, rec) in ids {
            if !crate::keys::is_notice_id(id) {
                continue;
            }
            self.ids.insert(
                id.clone(),
                IdRec {
                    revision: rec.get("revision").and_then(|v| v.as_u64()),
                    settled: rec
                        .get("settled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    outstanding: rec
                        .get("outstanding")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    seen_read: rec
                        .get("seen_read")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                },
            );
        }
    }

    pub fn settled(&self, id: &str) -> bool {
        self.ids.get(id).is_some_and(|rec| rec.settled)
    }

    pub fn per_id_revision(&self, id: &str) -> Option<u64> {
        self.ids.get(id).and_then(|rec| rec.revision)
    }

    pub fn outstanding(&self) -> Vec<Posted> {
        let group = self.group();
        self.ids
            .iter()
            .filter(|(_, rec)| rec.outstanding)
            .map(|(id, _)| Posted {
                id: id.clone(),
                tag: tag_for(id),
                group: group.clone(),
            })
            .collect()
    }

    pub fn consider(&self, row: &NoticeRow, lens: Lens) -> Consideration {
        let rec = self.ids.get(&row.id);
        let stored = rec.and_then(|rec| rec.revision);
        let revision = match stored {
            None => Revision::Newer,
            Some(stored) if row.feed_revision > stored => Revision::Newer,
            Some(stored) if row.feed_revision == stored => Revision::Same,
            Some(_) => Revision::Older,
        };
        let seen_read = rec.is_some_and(|rec| rec.seen_read);
        let disposition = if row.op == NoticeOp::Cancel {
            Some(Disposition::Withdrawn)
        } else {
            Some(match row.state {
                NoticeState::Event => Disposition::Event,
                NoticeState::Active => Disposition::Active,
                NoticeState::Resolved => Disposition::Resolved,
                NoticeState::Withdrawn => Disposition::Withdrawn,
            })
        };
        let fact = Fact {
            scope_changed: lens.scope_changed,
            same_scope: lens.same_scope,
            revision,
            arrival: lens.arrival,
            disposition,
            alert: row.alert,
            read: row.read,
            explicit_unread: seen_read && !row.read,
            settled: rec.is_some_and(|rec| rec.settled),
            outstanding: rec.is_some_and(|rec| rec.outstanding),
            permission: lens.permission,
            preference: lens.preference,
            foreground: lens.foreground,
        };
        let decision = decide(fact);
        let group = self.group();
        Consideration {
            fact,
            decision,
            tag: tag_for(&row.id),
            group: group.clone(),
            launch: launch_uri(&row.id, &group),
        }
    }

    /// Store `accept` and `remember` only when the effect completed. A failed
    /// local or sealed show completes nothing.
    pub fn commit(&mut self, row: &NoticeRow, decision: Decision, completed: bool) {
        let needs_post = matches!(decision.effect, Effect::Local | Effect::Sealed);
        if decision.effect == Effect::Reset
            || (needs_post && !completed)
            || (decision.effect == Effect::Clear && !completed)
        {
            return;
        }
        let rec = self.ids.entry(row.id.clone()).or_insert(IdRec {
            revision: None,
            settled: false,
            outstanding: false,
            seen_read: false,
        });
        if row.read && (decision.accept || decision.remember) {
            rec.seen_read = true;
        }
        if decision.accept {
            rec.revision = Some(row.feed_revision);
        }
        if decision.remember {
            rec.settled = true;
        }
        match decision.effect {
            Effect::Local | Effect::Sealed => rec.outstanding = true,
            Effect::Clear => rec.outstanding = false,
            Effect::Ignore | Effect::Inline | Effect::Reset => {}
        }
    }

    pub fn drop_scope(&mut self) -> Vec<Posted> {
        let outstanding = self.outstanding();
        self.ids.clear();
        outstanding
    }

    /// Advance the feed cursor only after every item in the body was applied.
    pub fn advance_cursor(&mut self, response_revision: u64, every_item_applied: bool) {
        if every_item_applied {
            self.cursor = Some(response_revision);
        }
    }

    /// A stored feed cursor resumes on the changes feed. A snapshot is for a
    /// book that has not stored one, or for a generation reset the caller runs
    /// itself. Catch-up of a failed show would accept that id and drop the retry.
    pub fn resume_changes(cursor: Option<u64>) -> bool {
        cursor.is_some()
    }

    /// Drop the changes cursor and keep every outstanding handle.
    pub fn invalidate_cursor(&mut self) {
        self.cursor = None;
    }

    /// `/changes` starts at the first snapshot revision. A later page must not move it.
    pub fn pin_opening_revision(&mut self, first_revision: u64) {
        self.cursor = Some(first_revision);
    }

    /// Outstanding ids absent from the first page. Absence itself is not removal.
    pub fn confirm_ids(&self, on_page: &[String]) -> Vec<String> {
        self.outstanding()
            .into_iter()
            .filter(|posted| !on_page.iter().any(|id| id == &posted.id))
            .map(|posted| posted.id)
            .collect()
    }
}

/// A missing toast identity has nothing to remove and must not stall a pairing.
/// One rejected removal waits for the next reconciliation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Done,
    Retry,
}

pub fn removal(identity_available: bool, removed: bool) -> Removal {
    if !identity_available || removed {
        Removal::Done
    } else {
        Removal::Retry
    }
}

/// Whether this arrival would alert if the open detail were unknown.
/// The host reads the page only then. Any other effect keeps its own rule.
pub fn interrupts_unless_visible(effect: Effect) -> bool {
    matches!(effect, Effect::Local | Effect::Sealed)
}

/// Classification of a single `GET /api/notifications/<id>` HTTP status.
/// `404` is confirmed absence (withdraws presentation and advances the cursor once
/// any clear completes); any other non-200 status is a transient retry that holds
/// the cursor back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailHttp {
    Ok,
    Absent,
    Retry,
}

pub fn detail_http(status: u16) -> DetailHttp {
    match status {
        200 => DetailHttp::Ok,
        404 => DetailHttp::Absent,
        _ => DetailHttp::Retry,
    }
}

/// A confirmed 404. The revision is the one already stored, so this is not a new alert.
pub fn confirmed_absent(id: &str, revision: u64) -> NoticeRow {
    NoticeRow {
        id: id.to_owned(),
        feed_revision: revision,
        state: NoticeState::Withdrawn,
        read: false,
        alert: false,
        op: NoticeOp::Cancel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";

    fn row(id: &str, feed: u64, state: NoticeState, read: bool, alert: bool) -> NoticeRow {
        NoticeRow {
            id: id.to_owned(),
            feed_revision: feed,
            state,
            read,
            alert,
            op: NoticeOp::Upsert,
        }
    }

    fn live_base() -> Lens {
        Lens::live(false)
    }

    #[test]
    fn vendored_labels_come_from_fixture_rows() {
        let book = Book::new("binding", "gen");
        let background = book.consider(&row(A, 1, NoticeState::Event, false, true), live_base());
        assert_eq!(background.decision.effect, Effect::Local);
        assert!(background.decision.accept);
        assert!(background.decision.remember);
        assert!(!background.fact.foreground);
        assert_eq!(background.fact.arrival, Arrival::Live);
        assert_eq!(background.fact.revision, Revision::Newer);

        let mut clear_book = Book::new("binding", "gen");
        clear_book.ids.insert(
            A.to_owned(),
            IdRec {
                revision: None,
                settled: false,
                outstanding: true,
                seen_read: false,
            },
        );
        let clear = clear_book.consider(
            &NoticeRow {
                op: NoticeOp::Cancel,
                alert: false,
                read: false,
                ..row(A, 2, NoticeState::Event, false, false)
            },
            live_base(),
        );
        assert_eq!(clear.decision.effect, Effect::Clear);
        assert!(clear.decision.accept);
        assert!(clear.decision.remember);
        assert_eq!(clear.fact.disposition, Some(Disposition::Withdrawn));
        assert!(clear.fact.outstanding);

        let mut keep = Book::new("binding", "gen");
        keep.ids.insert(
            A.to_owned(),
            IdRec {
                revision: Some(5),
                settled: false,
                outstanding: true,
                seen_read: false,
            },
        );
        let keep_row = row(A, 4, NoticeState::Event, false, true);
        let kept = keep.consider(&keep_row, live_base());
        assert_eq!(kept.fact.revision, Revision::Older);
        assert_eq!(kept.decision.effect, Effect::Ignore);
        assert!(!kept.decision.accept);
        assert!(!kept.decision.remember);
    }

    #[test]
    fn snapshot_settles_read_and_resolved_and_stores_the_collection_revision() {
        let mut book = Book::new("binding", "gen");
        let collection = 10;
        let unread = row(A, collection, NoticeState::Event, false, true);
        let read = row(B, collection, NoticeState::Event, true, false);
        let resolved_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let resolved = row(resolved_id, collection, NoticeState::Resolved, false, true);
        for item in [&unread, &read, &resolved] {
            let seen = book.consider(item, Lens::catch_up());
            assert_ne!(seen.decision.effect, Effect::Local);
            assert_ne!(seen.decision.effect, Effect::Sealed);
            book.commit(item, seen.decision, true);
        }
        assert!(!book.settled(A));
        assert!(book.settled(B));
        assert!(book.settled(resolved_id));
        assert_eq!(book.per_id_revision(A), Some(collection));
        assert_eq!(book.per_id_revision(B), Some(collection));
        assert!(book.outstanding().is_empty());
        book.advance_cursor(collection, true);
        assert_eq!(book.cursor, Some(collection));
    }

    #[test]
    fn same_feed_revision_is_ignore_even_when_content_would_be_newer() {
        let mut book = Book::new("binding", "gen");
        let first = row(A, 10, NoticeState::Event, false, true);
        let seen = book.consider(&first, Lens::catch_up());
        book.commit(&first, seen.decision, true);
        book.advance_cursor(10, true);
        let again = row(A, 10, NoticeState::Event, false, true);
        let live = book.consider(&again, live_base());
        assert_eq!(live.fact.revision, Revision::Same);
        assert_eq!(live.decision.effect, Effect::Ignore);
    }

    #[test]
    fn alert_false_leaves_an_outstanding_toast() {
        let mut book = Book::new("binding", "gen");
        book.ids.insert(
            A.to_owned(),
            IdRec {
                revision: Some(1),
                settled: false,
                outstanding: true,
                seen_read: false,
            },
        );
        let item = row(A, 2, NoticeState::Event, false, false);
        let seen = book.consider(&item, live_base());
        assert_eq!(seen.decision.effect, Effect::Ignore);
        assert!(!seen.decision.remember);
        book.commit(&item, seen.decision, true);
        assert_eq!(book.outstanding().len(), 1);
        assert_eq!(book.outstanding()[0].tag, tag_for(A));
    }

    #[test]
    fn a_later_unread_of_a_read_id_does_not_post_or_clear() {
        let mut book = Book::new("binding", "gen");
        let read = row(A, 10, NoticeState::Event, true, false);
        let seen = book.consider(&read, Lens::catch_up());
        book.commit(&read, seen.decision, true);
        assert!(book.settled(A));
        book.ids.get_mut(A).unwrap().outstanding = true;
        let unread = row(A, 11, NoticeState::Event, false, true);
        let later = book.consider(&unread, live_base());
        assert!(later.fact.explicit_unread);
        assert_eq!(later.decision.effect, Effect::Ignore);
        book.commit(&unread, later.decision, true);
        assert_eq!(book.outstanding().len(), 1);
    }

    #[test]
    fn reset_drops_outstanding_and_writes_nothing() {
        let mut book = Book::new("binding", "gen");
        let item = row(A, 3, NoticeState::Event, false, true);
        let seen = book.consider(&item, live_base());
        book.commit(&item, seen.decision, true);
        book.advance_cursor(3, true);
        let before = book.cursor;
        let dropped = book.drop_scope();
        assert_eq!(dropped.len(), 1);
        assert!(book.outstanding().is_empty());
        assert_eq!(book.cursor, before);
        let reset_item = row(A, 9, NoticeState::Event, false, true);
        let reset = book.consider(
            &reset_item,
            Lens {
                scope_changed: true,
                ..live_base()
            },
        );
        assert_eq!(reset.decision.effect, Effect::Reset);
        assert!(!reset.decision.accept);
        book.commit(&reset_item, reset.decision, true);
        assert!(book.per_id_revision(A).is_none());
        assert!(book.outstanding().is_empty());
    }

    #[test]
    fn cancel_without_detail_clears_only_that_pair() {
        let mut book = Book::new("binding", "gen");
        for id in [A, B] {
            book.ids.insert(
                id.to_owned(),
                IdRec {
                    revision: Some(1),
                    settled: true,
                    outstanding: true,
                    seen_read: false,
                },
            );
        }
        let cancel = NoticeRow {
            id: A.to_owned(),
            feed_revision: 4,
            state: NoticeState::Event,
            read: false,
            alert: false,
            op: NoticeOp::Cancel,
        };
        let seen = book.consider(&cancel, live_base());
        assert_eq!(seen.decision.effect, Effect::Clear);
        book.commit(&cancel, seen.decision, true);
        let left = book.outstanding();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, B);
        assert_ne!(tag_for(A), tag_for(B));
        assert_eq!(left[0].group, book.group());
        assert_ne!(left[0].tag, "state");
    }

    #[test]
    fn a_stored_cursor_resumes_changes_instead_of_catching_up_the_failed_show() {
        assert!(!Book::resume_changes(None));
        assert!(Book::resume_changes(Some(8)));
        let mut book = Book::new("binding", "gen");
        let a = row(A, 8, NoticeState::Event, false, true);
        let seen = book.consider(&a, live_base());
        assert_eq!(seen.decision.effect, Effect::Local);
        book.commit(&a, seen.decision, false);
        let catch_up = book.consider(&a, Lens::catch_up());
        assert_eq!(catch_up.decision.effect, Effect::Ignore);
        assert!(catch_up.decision.accept);
        book.commit(&a, catch_up.decision, true);
        let retry = book.consider(&a, live_base());
        assert_ne!(retry.decision.effect, Effect::Local);
        assert_eq!(book.per_id_revision(A), Some(8));
    }

    #[test]
    fn a_failed_show_retries_that_id_and_not_its_sibling() {
        let mut book = Book::new("binding", "gen");
        let a = row(A, 8, NoticeState::Event, false, true);
        let b = row(B, 8, NoticeState::Event, false, true);
        let seen_a = book.consider(&a, live_base());
        assert_eq!(seen_a.decision.effect, Effect::Local);
        book.commit(&a, seen_a.decision, false);
        let seen_b = book.consider(&b, live_base());
        assert_eq!(seen_b.decision.effect, Effect::Local);
        book.commit(&b, seen_b.decision, true);
        book.advance_cursor(8, false);
        assert_eq!(book.cursor, None);
        assert!(!book.settled(A));
        assert!(book.settled(B));
        let retry_a = book.consider(&a, live_base());
        assert_eq!(retry_a.decision.effect, Effect::Local);
        let retry_b = book.consider(&b, live_base());
        assert_eq!(retry_b.decision.effect, Effect::Ignore);
    }

    #[test]
    fn a_fully_applied_body_advances_past_a_same_item() {
        let mut book = Book::new("binding", "gen");
        let first = row(A, 5, NoticeState::Event, false, true);
        let seen = book.consider(&first, Lens::catch_up());
        book.commit(&first, seen.decision, true);
        book.advance_cursor(5, true);
        let same = row(A, 5, NoticeState::Event, false, true);
        let newer = row(B, 6, NoticeState::Event, false, true);
        let same_seen = book.consider(&same, live_base());
        assert_eq!(same_seen.fact.revision, Revision::Same);
        book.commit(&same, same_seen.decision, true);
        let newer_seen = book.consider(&newer, live_base());
        book.commit(&newer, newer_seen.decision, true);
        book.advance_cursor(6, true);
        assert_eq!(book.cursor, Some(6));
    }

    #[test]
    fn the_page_is_sampled_only_when_the_arrival_would_alert() {
        let book = Book::new("binding", "gen");
        let fresh = row(A, 1, NoticeState::Event, false, true);
        let alert = book.consider(&fresh, Lens::live(false));
        assert!(interrupts_unless_visible(alert.decision.effect));
        let read = book.consider(
            &row(A, 1, NoticeState::Event, true, false),
            Lens::live(false),
        );
        assert!(!interrupts_unless_visible(read.decision.effect));
        let silent = book.consider(
            &row(A, 1, NoticeState::Event, false, false),
            Lens::live(false),
        );
        assert!(!interrupts_unless_visible(silent.decision.effect));
        let opted_out = book.consider(&fresh, Lens::live(false).gated(false, true));
        assert!(!interrupts_unless_visible(opted_out.decision.effect));
        assert!(interrupts_unless_visible(Effect::Sealed));
        assert!(!interrupts_unless_visible(Effect::Clear));
        assert!(!interrupts_unless_visible(Effect::Inline));
        assert!(!interrupts_unless_visible(Effect::Ignore));
        assert!(!interrupts_unless_visible(Effect::Reset));
    }

    #[test]
    fn inline_when_the_notice_page_is_foreground_and_local_when_covered() {
        let book = Book::new("binding", "gen");
        let item = row(A, 1, NoticeState::Event, false, true);
        let inline = book.consider(&item, Lens::live(true));
        assert_eq!(inline.decision.effect, Effect::Inline);
        let covered = book.consider(&item, Lens::live(false));
        assert_eq!(covered.decision.effect, Effect::Local);
        assert!(!inline.launch.contains("binding"));
        assert!(inline.launch.starts_with("solstone://notice/v1/"));
    }

    #[test]
    fn the_cache_omits_the_pairing_binding() {
        let mut book = Book::new("client_cert_sha256-secret", "gen");
        let item = row(A, 4, NoticeState::Event, true, false);
        let seen = book.consider(&item, Lens::catch_up());
        book.commit(&item, seen.decision, true);
        book.advance_cursor(4, true);
        let text = book.to_cache();
        assert!(!text.contains("client_cert_sha256"));
        assert!(!text.contains("secret"));
        assert!(text.contains("\"since\":4"));
        let mut restored = Book::new("client_cert_sha256-secret", "gen");
        restored.load_cache(&text);
        assert_eq!(restored.cursor, Some(4));
        assert!(restored.settled(A));
    }

    fn outstanding(book: &mut Book, id: &str, revision: u64) {
        book.ids.insert(
            id.to_owned(),
            IdRec {
                revision: Some(revision),
                settled: false,
                outstanding: true,
                seen_read: false,
            },
        );
    }

    #[test]
    fn opted_out_catch_up_clears_an_outstanding_toast_and_an_enabled_one_stays() {
        let mut book = Book::new("binding", "gen");
        outstanding(&mut book, A, 4);
        outstanding(&mut book, B, 4);
        let off = book.consider(
            &row(A, 4, NoticeState::Event, false, true),
            Lens::catch_up().gated(false, true),
        );
        assert_eq!(off.decision.effect, Effect::Clear);
        book.commit(
            &row(A, 4, NoticeState::Event, false, true),
            off.decision,
            true,
        );
        let on = book.consider(
            &row(B, 4, NoticeState::Event, false, true),
            Lens::catch_up().gated(true, true),
        );
        assert_eq!(on.decision.effect, Effect::Ignore);
        book.commit(
            &row(B, 4, NoticeState::Event, false, true),
            on.decision,
            true,
        );
        let left = book.outstanding();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, B);
    }

    #[test]
    fn the_opening_revision_stays_on_the_first_page_and_unread_b_is_confirmed_by_id() {
        let mut book = Book::new("binding", "gen");
        outstanding(&mut book, A, 3);
        outstanding(&mut book, B, 3);
        book.advance_cursor(3, true);
        book.invalidate_cursor();
        assert!(book.cursor.is_none());
        assert_eq!(book.outstanding().len(), 2);
        book.pin_opening_revision(10);
        let later_page_revision = 14;
        assert_eq!(book.cursor, Some(10));
        assert_ne!(book.cursor, Some(later_page_revision));
        let confirm = book.confirm_ids(&[A.to_owned()]);
        assert_eq!(confirm, vec![B.to_owned()]);
        // A read observed while a later page is open. Its revision is not `since`.
        let read = row(A, later_page_revision, NoticeState::Event, true, false);
        let cleared = book.consider(&read, Lens::catch_up().gated(true, true));
        assert_eq!(cleared.decision.effect, Effect::Clear);
        book.commit(&read, cleared.decision, true);
        assert_eq!(book.cursor, Some(10));
        let present = row(B, 10, NoticeState::Event, false, true);
        let kept = book.consider(&present, Lens::catch_up().gated(true, true));
        assert_eq!(kept.decision.effect, Effect::Ignore);
        assert_ne!(kept.decision.effect, Effect::Local);
        book.commit(&present, kept.decision, true);
        let replay = row(B, 12, NoticeState::Event, false, true);
        let again = book.consider(&replay, live_base());
        assert_eq!(again.decision.effect, Effect::Ignore);
        let left = book.outstanding();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, B);
        assert!(book.outstanding().iter().all(|posted| posted.id != A));
        assert_eq!(book.cursor, Some(10));
    }

    #[test]
    fn a_same_generation_floor_gap_keeps_an_unrelated_toast() {
        use crate::feed::{feed_gap, parse_changes, FeedGap};

        // The journal's change view uses this shape when `since` is below the
        // retained floor: same generation, reset, and no items.
        let gap = parse_changes(&serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 40,
            "unread_total": 1,
            "reset": true,
            "items": []
        }))
        .expect("gap");
        assert!(gap.rows.is_empty());
        assert_eq!(feed_gap("gen", &gap), FeedGap::Reconcile);
        let mut book = Book::new("binding", "gen");
        outstanding(&mut book, A, 12);
        outstanding(&mut book, B, 12);
        book.advance_cursor(12, true);
        book.invalidate_cursor();
        assert!(book.cursor.is_none());
        assert_eq!(book.outstanding().len(), 2);
        let page = 40;
        book.pin_opening_revision(page);
        assert_eq!(book.cursor, Some(page));
        let read = row(A, page, NoticeState::Event, true, false);
        let cleared = book.consider(&read, Lens::catch_up().gated(true, true));
        assert_eq!(cleared.decision.effect, Effect::Clear);
        book.commit(&read, cleared.decision, true);
        let unread = row(B, 12, NoticeState::Event, false, true);
        let kept = book.consider(&unread, Lens::catch_up().gated(true, true));
        assert_eq!(kept.decision.effect, Effect::Ignore);
        assert_ne!(kept.decision.effect, Effect::Local);
        book.commit(&unread, kept.decision, true);
        let replay = row(B, page, NoticeState::Event, false, true);
        let again = book.consider(&replay, Lens::live(false));
        assert_eq!(again.decision.effect, Effect::Ignore);
        let left = book.outstanding();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, B);
        let replaced = parse_changes(&serde_json::json!({
            "protocol_version": 1,
            "generation": "other",
            "revision": 1,
            "reset": true,
            "items": []
        }))
        .expect("replaced");
        assert_eq!(feed_gap("gen", &replaced), FeedGap::Replace);
        let live = parse_changes(&serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 41,
            "reset": false,
            "items": [{"id": B, "op": "upsert", "revision": 41, "alert": true}]
        }))
        .expect("live");
        assert_eq!(feed_gap("gen", &live), FeedGap::Live);
    }

    #[test]
    fn a_missing_identity_does_not_retry_and_a_rejected_removal_does() {
        assert_eq!(removal(false, false), Removal::Done);
        assert_eq!(removal(true, true), Removal::Done);
        assert_eq!(removal(true, false), Removal::Retry);
        let mut book = Book::new("binding", "gen");
        outstanding(&mut book, A, 2);
        let row = confirmed_absent(A, 2);
        let seen = book.consider(&row, Lens::catch_up().gated(true, true));
        assert_eq!(seen.decision.effect, Effect::Clear);
        book.commit(&row, seen.decision, false);
        assert_eq!(book.outstanding().len(), 1);
        book.commit(&row, seen.decision, true);
        assert!(book.outstanding().is_empty());
    }

    #[test]
    fn a_stale_older_read_row_does_not_mark_seen_read() {
        let mut book = Book::new("binding", "gen");
        let fresh_unread = row(A, 10, NoticeState::Event, false, false);
        let snap = book.consider(&fresh_unread, Lens::catch_up().gated(true, true));
        assert!(snap.decision.accept);
        book.commit(&fresh_unread, snap.decision, true);

        // An older read row is ignored (neither accepted nor remembered) and
        // must not poison seen_read for a subsequent live arrival.
        let older_read = row(A, 5, NoticeState::Event, true, false);
        let ignored = book.consider(&older_read, Lens::live(false));
        assert_eq!(ignored.decision.effect, Effect::Ignore);
        assert!(!ignored.decision.accept);
        assert!(!ignored.decision.remember);
        book.commit(&older_read, ignored.decision, true);

        let newer_live = row(A, 11, NoticeState::Event, false, true);
        let alert = book.consider(&newer_live, Lens::live(false));
        assert!(!alert.fact.explicit_unread);
        assert_eq!(alert.decision.effect, Effect::Local);
    }

    #[test]
    fn detail_http_classifies_404_as_absent_and_other_errors_as_retry() {
        assert_eq!(detail_http(200), DetailHttp::Ok);
        assert_eq!(detail_http(404), DetailHttp::Absent);
        for status in [401, 403, 429, 500, 502, 503] {
            assert_eq!(detail_http(status), DetailHttp::Retry, "status {status}");
        }

        // 404 with a failed Clear keeps the item outstanding and holds the cursor;
        // once Clear completes, the cursor advances.
        let mut book = Book::new("binding", "gen");
        outstanding(&mut book, A, 10);
        book.advance_cursor(10, true);
        let absent_a = confirmed_absent(A, 11);
        let clear = book.consider(&absent_a, Lens::live(false));
        assert_eq!(clear.decision.effect, Effect::Clear);
        book.commit(&absent_a, clear.decision, false);
        book.advance_cursor(11, false);
        assert_eq!(book.outstanding().len(), 1);
        assert_eq!(book.cursor, Some(10));
        book.commit(&absent_a, clear.decision, true);
        assert!(book.outstanding().is_empty());

        // An unseen id returning 404 settles without alerting so the cursor advances,
        // while a non-404 Retry keeps every_item_applied false and leaves the cursor.
        let absent_b = confirmed_absent(B, 11);
        let ignore = book.consider(&absent_b, Lens::live(false));
        assert_eq!(ignore.decision.effect, Effect::Ignore);
        assert!(ignore.decision.accept);
        assert!(ignore.decision.remember);
        book.commit(&absent_b, ignore.decision, true);
        let retry_blocks = detail_http(503) == DetailHttp::Retry;
        book.advance_cursor(11, !retry_blocks);
        assert_eq!(book.cursor, Some(10));
        book.advance_cursor(11, detail_http(404) == DetailHttp::Absent);
        assert_eq!(book.cursor, Some(11));
        assert!(book.settled(B));
    }
}
