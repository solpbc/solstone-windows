// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The tile view's decisions, kept here so the repository-local gate tests
//! them: what a journal answer means for an open, how a relay reply is read
//! and stripped before the tile sees it, and whether opening asks for unlock
//! first. The window and the WebView live in the app.

use serde_json::Value;
use spl_core::http::HttpResponse;

use crate::TransportError;

/// The largest relay answer the app accepts: the journal's 64 KiB
/// `tile_reply` plus its wrapper.
pub const MAX_RELAY_RESPONSE_BYTES: usize = 80 * 1024;
/// The largest blob the assembled request carries; a larger one streams.
/// The rest of the 4 MiB assembled bound is room for the response head.
pub const ASSEMBLED_BLOB_MAX_BYTES: u64 = (spl_core::mux::MAX_ASSEMBLED_BYTES - 64 * 1024) as u64;
/// The journal's bound on one package resource.
pub const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;

/// What an open says back, in the dashboard bridge's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenStatus {
    Opened,
    Unsupported,
    Unavailable,
}

impl OpenStatus {
    #[must_use]
    pub fn token(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Unsupported => "unsupported",
            Self::Unavailable => "unavailable",
        }
    }
}

/// One open's result. `reason` is a bridge token, never copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenOutcome {
    pub status: OpenStatus,
    pub reason: Option<&'static str>,
}

impl OpenOutcome {
    pub const OPENED: Self = Self {
        status: OpenStatus::Opened,
        reason: None,
    };
    /// Tiles are off for this pairing.
    pub const TILES_OFF: Self = Self {
        status: OpenStatus::Unsupported,
        reason: None,
    };
    /// Below the WebView2 floor.
    pub const PLATFORM_GATE: Self = Self {
        status: OpenStatus::Unsupported,
        reason: Some("platform_gate"),
    };
    pub const JOURNAL_OFFLINE: Self = Self {
        status: OpenStatus::Unavailable,
        reason: Some("journal_offline"),
    };
    pub const NOT_AVAILABLE: Self = Self {
        status: OpenStatus::Unavailable,
        reason: Some("not_available"),
    };
    pub const BUSY: Self = Self {
        status: OpenStatus::Unavailable,
        reason: Some("busy"),
    };
    /// The lock is on and this entry point can't unlock here.
    pub const LOCKED: Self = Self {
        status: OpenStatus::Unavailable,
        reason: Some("locked"),
    };
}

/// The `reason_code` of a journal error envelope, if the body is one.
#[must_use]
pub fn reason_code(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value
        .get("reason_code")
        .and_then(Value::as_str)
        .filter(|code| {
            !code.is_empty()
                && code.len() <= 64
                && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
        .map(str::to_owned)
}

/// A failed package, manifest, blob or session read, as an open outcome.
#[must_use]
pub fn open_failure(result: Result<&HttpResponse, &TransportError>) -> OpenOutcome {
    let response = match result {
        Ok(response) => response,
        Err(_) => return OpenOutcome::JOURNAL_OFFLINE,
    };
    match reason_code(&response.body).as_deref() {
        Some("session_limit") => OpenOutcome::BUSY,
        // The journal answered: its tile store can't serve this tile now.
        Some("store_unavailable") => OpenOutcome::NOT_AVAILABLE,
        _ if response.status == 503 || response.status == 502 || response.status == 504 => {
            OpenOutcome::JOURNAL_OFFLINE
        }
        // tile_not_found, invalid_state, a 403 to this device, a corrupt
        // registry, anything else: this tile can't open here now.
        _ => OpenOutcome::NOT_AVAILABLE,
    }
}

/// An open tile session: the journal's answer to `sessions/open`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedSession {
    pub session_id: String,
    pub tile_id: String,
    pub manifest_cid: String,
    pub ready: Value,
}

fn is_session_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// A `sessions/open` answer, or `None` when it isn't one for `tile_id`.
#[must_use]
pub fn parse_session_open(tile_id: &str, body: &[u8]) -> Option<OpenedSession> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let session_id = value.get("session_id")?.as_str()?;
    let opened_tile = value.get("tile_id")?.as_str()?;
    let manifest_cid = value.get("manifest_cid")?.as_str()?;
    let ready = value.get("ready")?;
    (is_session_id(session_id)
        && opened_tile == tile_id
        && crate::tile_pins::is_cid(manifest_cid)
        && ready.is_object())
    .then(|| OpenedSession {
        session_id: session_id.to_owned(),
        tile_id: opened_tile.to_owned(),
        manifest_cid: manifest_cid.to_owned(),
        ready: ready.clone(),
    })
}

/// A relay answer, already stripped: the tile only ever gets `tile_reply`.
#[derive(Clone, Debug, PartialEq)]
pub enum RelayReply {
    /// Pass `tile_reply` to the tile. `open_record` is a validated journal
    /// path the app opens itself; the tile never sees it.
    Reply {
        tile_reply: Value,
        open_record: Option<String>,
    },
    /// The journal no longer knows this session (a lock-policy change, an
    /// update, a removal, idle expiry): close the view.
    SessionGone,
    /// No reply for the tile; the token is what it gets as its error.
    Failed(String),
}

/// Read one `POST …/sessions/{sid}/data` answer.
#[must_use]
pub fn classify_relay(result: Result<&HttpResponse, &TransportError>) -> RelayReply {
    let response = match result {
        Ok(response) => response,
        Err(_) => return RelayReply::Failed("journal_offline".into()),
    };
    if response.status != 200 {
        return match reason_code(&response.body) {
            Some(code) if code == "session_not_found" => RelayReply::SessionGone,
            Some(code) => RelayReply::Failed(code),
            None => RelayReply::Failed("unavailable".into()),
        };
    }
    if response.body.len() > MAX_RELAY_RESPONSE_BYTES {
        return RelayReply::Failed("too_large".into());
    }
    let Ok(value) = serde_json::from_slice::<Value>(&response.body) else {
        return RelayReply::Failed("invalid".into());
    };
    let Some(tile_reply) = value.get("tile_reply").filter(|v| v.is_object()).cloned() else {
        return RelayReply::Failed("invalid".into());
    };
    let open_record = value.get("host_action").and_then(|action| {
        (action.get("kind").and_then(Value::as_str) == Some("open_record"))
            .then(|| action.get("dashboard_path").and_then(Value::as_str))
            .flatten()
            .filter(|path| observer_model::journal_target::is_valid_tile_record_path(path))
            .map(str::to_owned)
    });
    RelayReply::Reply {
        tile_reply,
        open_record,
    }
}

/// How a blob of this size is fetched: assembled in one ordinary request, or
/// streamed. `None` is larger than the journal ever serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobFetch {
    Assembled,
    Streamed,
}

#[must_use]
pub fn blob_fetch(size: u64) -> Option<BlobFetch> {
    if size <= ASSEMBLED_BLOB_MAX_BYTES {
        Some(BlobFetch::Assembled)
    } else if size <= MAX_ASSET_BYTES {
        Some(BlobFetch::Streamed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn response(status: u16, body: Value) -> HttpResponse {
        HttpResponse {
            status,
            headers: Vec::new(),
            body: serde_json::to_vec(&body).unwrap(),
        }
    }

    fn envelope(code: &str) -> Value {
        json!({"error": "x", "reason_code": code, "detail": ""})
    }

    #[test]
    fn open_failures_map_to_the_bridge_statuses() {
        let offline = TransportError::Io(std::io::Error::other("down"));
        assert_eq!(open_failure(Err(&offline)), OpenOutcome::JOURNAL_OFFLINE);
        assert_eq!(
            open_failure(Ok(&response(429, envelope("session_limit")))),
            OpenOutcome::BUSY
        );
        for code in ["tile_not_found", "invalid_state", "registry_corrupt"] {
            assert_eq!(
                open_failure(Ok(&response(404, envelope(code)))),
                OpenOutcome::NOT_AVAILABLE,
                "{code}"
            );
        }
        assert_eq!(
            open_failure(Ok(&response(403, json!({})))),
            OpenOutcome::NOT_AVAILABLE
        );
        assert_eq!(
            open_failure(Ok(&response(503, json!({})))),
            OpenOutcome::JOURNAL_OFFLINE
        );
        // The journal answered; it just can't serve this tile now.
        assert_eq!(
            open_failure(Ok(&response(503, envelope("store_unavailable")))),
            OpenOutcome::NOT_AVAILABLE
        );
        assert_eq!(OpenOutcome::PLATFORM_GATE.status.token(), "unsupported");
        assert_eq!(OpenOutcome::PLATFORM_GATE.reason, Some("platform_gate"));
    }

    #[test]
    fn a_session_open_is_read_only_for_the_tile_asked_for() {
        let tile = "tl_000000000000000000000001";
        let body = json!({
            "session_id": "ts_0123456789abcdef0123456789abcdef",
            "tile_id": tile,
            "manifest_cid": "bafyreiei43iqqdbyvllk4uwt72k3lippamhgodlnlxuyapttkouvx4umq4",
            "ready": {"proto": "solstone.journal.tile", "v": 1}
        });
        let bytes = serde_json::to_vec(&body).unwrap();
        let opened = parse_session_open(tile, &bytes).expect("vector parses");
        assert_eq!(opened.session_id, "ts_0123456789abcdef0123456789abcdef");
        assert!(parse_session_open("tl_000000000000000000000002", &bytes).is_none());
        let mut bad = body.clone();
        bad["session_id"] = json!("../x");
        assert!(parse_session_open(tile, &serde_json::to_vec(&bad).unwrap()).is_none());
        let mut bad = body;
        bad["ready"] = json!("x");
        assert!(parse_session_open(tile, &serde_json::to_vec(&bad).unwrap()).is_none());
    }

    #[test]
    fn the_relay_strips_host_action_and_opens_only_a_valid_record_path() {
        // The journal's own vector, with a tile reply that happens to carry
        // its own `host_action` key: the tile's data passes through as is.
        let sent = json!({"proto": "solstone.journal.tile", "v": 1, "id": "o-1", "ok": true,
            "result": {"opened": true, "host_action": "tile data"}});
        let ok = response(
            200,
            json!({
                "tile_reply": sent.clone(),
                "host_action": {"kind": "open_record", "target_kind": "recording",
                    "dashboard_path": "/app/transcripts/20261206?stream=_default#120000_60"}
            }),
        );
        match classify_relay(Ok(&ok)) {
            RelayReply::Reply {
                tile_reply,
                open_record,
            } => {
                // What the tile receives is exactly the journal's
                // `tile_reply`, byte for byte, and nothing of the envelope.
                let handed = serde_json::to_vec(&tile_reply).unwrap();
                assert_eq!(handed, serde_json::to_vec(&sent).unwrap());
                let text = String::from_utf8(handed).unwrap();
                assert!(!text.contains("dashboard_path"));
                assert!(!text.contains("/app/"));
                assert_eq!(
                    open_record.as_deref(),
                    Some("/app/transcripts/20261206?stream=_default#120000_60")
                );
            }
            other => panic!("{other:?}"),
        }
        for path in [
            "//evil.example/app/",
            "/app/../x",
            "https://x/app/",
            "/settings",
        ] {
            let reply = response(
                200,
                json!({"tile_reply": {"ok": true}, "host_action": {"kind": "open_record", "target_kind": "day", "dashboard_path": path}}),
            );
            assert_eq!(
                classify_relay(Ok(&reply)),
                RelayReply::Reply {
                    tile_reply: json!({"ok": true}),
                    open_record: None
                },
                "{path}"
            );
        }
        let other_kind = response(
            200,
            json!({"tile_reply": {"ok": true}, "host_action": {"kind": "navigate", "dashboard_path": "/app/x"}}),
        );
        assert!(matches!(
            classify_relay(Ok(&other_kind)),
            RelayReply::Reply {
                open_record: None,
                ..
            }
        ));
    }

    #[test]
    fn only_session_not_found_closes_and_other_errors_keep_their_code() {
        assert_eq!(
            classify_relay(Ok(&response(404, envelope("session_not_found")))),
            RelayReply::SessionGone
        );
        assert_eq!(
            classify_relay(Ok(&response(503, envelope("store_unavailable")))),
            RelayReply::Failed("store_unavailable".into())
        );
        assert_eq!(
            classify_relay(Ok(&response(413, envelope("payload_too_large")))),
            RelayReply::Failed("payload_too_large".into())
        );
        assert_eq!(
            classify_relay(Ok(&response(500, json!({"oops": 1})))),
            RelayReply::Failed("unavailable".into())
        );
        assert_eq!(
            classify_relay(Ok(&response(200, json!({"tile_reply": "x"})))),
            RelayReply::Failed("invalid".into())
        );
        let offline = TransportError::Io(std::io::Error::other("down"));
        assert_eq!(
            classify_relay(Err(&offline)),
            RelayReply::Failed("journal_offline".into())
        );
    }

    #[test]
    fn a_blob_streams_only_above_the_assembled_bound() {
        assert_eq!(blob_fetch(1), Some(BlobFetch::Assembled));
        assert_eq!(
            blob_fetch(ASSEMBLED_BLOB_MAX_BYTES),
            Some(BlobFetch::Assembled)
        );
        assert_eq!(
            blob_fetch(ASSEMBLED_BLOB_MAX_BYTES + 1),
            Some(BlobFetch::Streamed)
        );
        assert_eq!(blob_fetch(MAX_ASSET_BYTES), Some(BlobFetch::Streamed));
        assert_eq!(blob_fetch(MAX_ASSET_BYTES + 1), None);
    }
}
