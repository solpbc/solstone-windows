// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Fixture and wire documents for the v1 notice feed. Titles and bodies stay
//! on the detail the app shows. They are not stored on a row.

use crate::book::{NoticeOp, NoticeRow, NoticeState};
use crate::keys::is_notice_id;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub generation: String,
    pub revision: u64,
    pub rows: Vec<NoticeRow>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeBody {
    pub generation: String,
    pub revision: u64,
    pub reset: bool,
    pub rows: Vec<NoticeRow>,
}

/// A reset in the stored generation is a gap in the change log. The journal
/// sends one when `since` is below the retained floor or ahead of the store,
/// with no items. Handles stay until reconciliation. A different generation
/// replaces the group. The reset body itself is not applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedGap {
    Replace,
    Reconcile,
    Live,
}

pub fn feed_gap(stored_generation: &str, body: &ChangeBody) -> FeedGap {
    if stored_generation != body.generation {
        FeedGap::Replace
    } else if body.reset {
        FeedGap::Reconcile
    } else {
        FeedGap::Live
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDetail {
    pub id: String,
    pub state: NoticeState,
    pub read: bool,
    pub alert: Option<bool>,
    pub content_revision: u64,
    pub attention_revision: u64,
    /// Collection generation on the detail document.
    pub generation: String,
    /// Collection revision on the detail document, not the item's content revision.
    pub collection_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemText {
    pub title: String,
    pub body: String,
}

/// JSON integer `protocol_version`. `1.0` and `"1"` are not version 1.
pub fn protocol_version(body: &serde_json::Value) -> Option<u64> {
    match body.get("protocol_version")? {
        serde_json::Value::Number(number) if number.is_u64() => number.as_u64(),
        _ => None,
    }
}

pub fn parse_snapshot(body: &serde_json::Value) -> Option<Snapshot> {
    if protocol_version(body) != Some(1) {
        return None;
    }
    let generation = body.get("generation")?.as_str()?.to_owned();
    let revision = body.get("revision")?.as_u64()?;
    let rows = rows_of(body.get("items")?, revision, true)?;
    let next_cursor = body
        .get("cursor")
        .and_then(|value| value.as_str().map(str::to_owned));
    Some(Snapshot {
        generation,
        revision,
        rows,
        next_cursor,
    })
}

pub fn parse_changes(body: &serde_json::Value) -> Option<ChangeBody> {
    if protocol_version(body) != Some(1) {
        return None;
    }
    let generation = body.get("generation")?.as_str()?.to_owned();
    let revision = body.get("revision")?.as_u64()?;
    let reset = body
        .get("reset")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let rows = rows_of(body.get("items")?, revision, false)?;
    Some(ChangeBody {
        generation,
        revision,
        reset,
        rows,
    })
}

pub fn parse_detail(body: &serde_json::Value) -> Option<(ItemDetail, ItemText)> {
    if protocol_version(body) != Some(1) {
        return None;
    }
    let item = body.get("item")?;
    let id = item.get("id")?.as_str()?;
    if !is_notice_id(id) {
        return None;
    }
    let generation = body.get("generation")?.as_str()?.to_owned();
    let collection_revision = body.get("revision")?.as_u64()?;
    Some((
        ItemDetail {
            id: id.to_owned(),
            state: state_of(item.get("state")?.as_str()?)?,
            read: item.get("read")?.as_bool()?,
            alert: item.get("alert").and_then(|value| value.as_bool()),
            content_revision: item.get("revision")?.as_u64()?,
            attention_revision: item.get("attention_revision")?.as_u64()?,
            generation,
            collection_revision,
        },
        ItemText {
            title: item.get("title")?.as_str()?.to_owned(),
            body: item.get("body")?.as_str()?.to_owned(),
        },
    ))
}

/// The detail is for this generation and this requested id. A late body that
/// names another generation or another id is not a show.
pub fn detail_in_scope(detail: &ItemDetail, generation: &str, requested_id: &str) -> bool {
    detail.generation == generation && detail.id == requested_id
}

pub fn row_from_detail(detail: &ItemDetail, feed_revision: u64, change_alert: bool) -> NoticeRow {
    NoticeRow {
        id: detail.id.clone(),
        feed_revision,
        state: detail.state,
        read: detail.read,
        alert: detail.alert.unwrap_or(change_alert),
        op: NoticeOp::Upsert,
    }
}

fn rows_of(
    items: &serde_json::Value,
    collection_revision: u64,
    snapshot: bool,
) -> Option<Vec<NoticeRow>> {
    let items = items.as_array()?;
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let id = item.get("id")?.as_str()?;
        if !is_notice_id(id) {
            return None;
        }
        let feed_revision = if snapshot {
            collection_revision
        } else {
            item.get("revision")?.as_u64()?
        };
        let op = if snapshot {
            NoticeOp::Upsert
        } else {
            match item.get("op").and_then(|value| value.as_str()) {
                Some("cancel") => NoticeOp::Cancel,
                Some("upsert") | None => NoticeOp::Upsert,
                Some(_) => return None,
            }
        };
        let state = if op == NoticeOp::Cancel {
            NoticeState::Withdrawn
        } else {
            state_of(
                item.get("state")
                    .and_then(|value| value.as_str())
                    .unwrap_or("event"),
            )?
        };
        rows.push(NoticeRow {
            id: id.to_owned(),
            feed_revision,
            state,
            read: item
                .get("read")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            alert: item
                .get("alert")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            op,
        });
    }
    Some(rows)
}

fn state_of(value: &str) -> Option<NoticeState> {
    Some(match value {
        "event" => NoticeState::Event,
        "active" => NoticeState::Active,
        "resolved" => NoticeState::Resolved,
        "withdrawn" => NoticeState::Withdrawn,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn protocol_one_is_an_integer_only() {
        let one = serde_json::json!({"protocol_version": 1});
        assert_eq!(protocol_version(&one), Some(1));
        assert_eq!(
            protocol_version(&serde_json::json!({"protocol_version": 1.0})),
            None
        );
        assert_eq!(
            protocol_version(&serde_json::json!({"protocol_version": "1"})),
            None
        );
    }

    #[test]
    fn snapshot_uses_the_collection_revision_not_the_content_revision() {
        let body = serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 10,
            "cursor": null,
            "items": [{
                "id": A,
                "state": "event",
                "read": false,
                "alert": true,
                "revision": 99,
                "attention_revision": 3
            }]
        });
        let snapshot = parse_snapshot(&body).expect("snapshot");
        assert_eq!(snapshot.rows[0].feed_revision, 10);
        assert!(snapshot.rows[0].alert);
        assert!(snapshot.next_cursor.is_none());
    }

    #[test]
    fn detail_keeps_content_revision_off_the_feed_row() {
        let body = serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 4,
            "item": {
                "id": A,
                "state": "active",
                "read": false,
                "alert": false,
                "title": "hello",
                "body": "there",
                "revision": 80,
                "attention_revision": 7
            }
        });
        let (detail, text) = parse_detail(&body).expect("detail");
        assert_eq!(detail.content_revision, 80);
        assert_eq!(detail.attention_revision, 7);
        assert_eq!(detail.generation, "gen");
        assert_eq!(detail.collection_revision, 4);
        assert!(detail_in_scope(&detail, "gen", A));
        assert!(!detail_in_scope(&detail, "other", A));
        assert!(!detail_in_scope(
            &detail,
            "gen",
            "abcdef0123456789abcdef0123456789"
        ));
        assert_eq!(text.title, "hello");
        let row = row_from_detail(&detail, 11, true);
        assert_eq!(row.feed_revision, 11);
        assert!(!row.alert);
        let mut stripped = body;
        if let Some(map) = stripped.as_object_mut() {
            map.remove("generation");
        }
        assert!(parse_detail(&stripped).is_none());
    }

    #[test]
    fn changes_keep_each_item_revision_and_a_bad_op_drops_the_body() {
        use crate::book::{NoticeOp, NoticeState};

        let other = "abcdef0123456789abcdef0123456789";
        let body = serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 12,
            "reset": true,
            "items": [
                {"id": A, "op": "upsert", "revision": 9, "state": "event"},
                {"id": other, "op": "cancel", "revision": 8}
            ]
        });
        let changes = parse_changes(&body).expect("changes");
        assert!(changes.reset);
        assert_eq!(changes.revision, 12);
        assert_eq!(changes.rows[0].feed_revision, 9);
        assert!(!changes.rows[0].alert);
        assert_eq!(changes.rows[1].op, NoticeOp::Cancel);
        assert_eq!(changes.rows[1].state, NoticeState::Withdrawn);
        assert_eq!(changes.rows[1].feed_revision, 8);
        assert!(parse_changes(&serde_json::json!({
            "protocol_version": 1,
            "generation": "gen",
            "revision": 1,
            "items": [{"id": A, "op": "nope", "revision": 1}]
        }))
        .is_none());
    }
}
