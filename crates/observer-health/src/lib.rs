// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Health serialization.
//!
//! The [`HealthDump`](observer_model::HealthDump) is rendered to JSON here, once,
//! and that same bytes-shape is what the CLI prints for `--dump-state`, what the
//! per-session `/healthz` named-pipe endpoint returns, and what rides the
//! `health://changed` event. Keeping the encoding in one pure crate means the
//! three transports can never disagree about what "observing" looks like on the
//! wire.

#![forbid(unsafe_code)]

use std::io::{Read, Write};

use observer_model::{HealthDump, Presence};

/// Hard upper bound on a `/healthz` HTTP response read over a local stream.
pub const MAX_HEALTH_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Render a [`HealthDump`] as the canonical `--dump-state` / `/healthz` JSON
/// (pretty, stable). Returns an error only on a serializer fault.
pub fn to_pretty_json(dump: &HealthDump) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(dump)
}

/// Render a [`HealthDump`] as compact JSON for event payloads.
pub fn to_compact_json(dump: &HealthDump) -> Result<String, serde_json::Error> {
    serde_json::to_string(dump)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthQuery {
    Unavailable,
    Response(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthParseError {
    Empty,
    Malformed,
    NonSuccess,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DumpChoice {
    Live(Box<HealthDump>),
    NotRunning,
    Failed,
}

/// Parse raw HTTP response bytes into a [`HealthDump`].
pub fn parse_health_response(bytes: &[u8]) -> Result<HealthDump, HealthParseError> {
    let text = std::str::from_utf8(bytes).map_err(|_| HealthParseError::Malformed)?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or(HealthParseError::Malformed)?;
    let status_line = head.lines().next().ok_or(HealthParseError::Malformed)?;
    let mut parts = status_line.split_whitespace();
    let version = parts.next().ok_or(HealthParseError::Malformed)?;
    if version != "HTTP/1.0" && version != "HTTP/1.1" {
        return Err(HealthParseError::Malformed);
    }
    let code_str = parts.next().ok_or(HealthParseError::Malformed)?;
    if code_str.len() != 3 || !code_str.chars().all(|c| c.is_ascii_digit()) {
        return Err(HealthParseError::Malformed);
    }
    let code: u16 = code_str.parse().map_err(|_| HealthParseError::Malformed)?;
    if !(200..=299).contains(&code) {
        return Err(HealthParseError::NonSuccess);
    }
    if body.is_empty() {
        return Err(HealthParseError::Empty);
    }
    serde_json::from_str::<HealthDump>(body).map_err(|_| HealthParseError::Malformed)
}

/// Query a `/healthz` endpoint over an already-connected local stream.
///
/// The caller enforces connect/I/O timeouts and endpoint identity on `stream`.
/// Responses exceeding [`MAX_HEALTH_RESPONSE_BYTES`] return [`HealthQuery::Unavailable`]
/// rather than handing truncated bytes to [`parse_health_response`].
pub fn fetch_health_from_stream<S: Read + Write>(mut stream: S) -> HealthQuery {
    if stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return HealthQuery::Unavailable;
    }
    let mut response = Vec::new();
    let limit = (MAX_HEALTH_RESPONSE_BYTES as u64) + 1;
    if stream.take(limit).read_to_end(&mut response).is_err() {
        return HealthQuery::Unavailable;
    }
    if response.len() > MAX_HEALTH_RESPONSE_BYTES {
        return HealthQuery::Unavailable;
    }
    HealthQuery::Response(response)
}

/// Decide the dump choice from the query outcome and process presence.
pub fn decide_dump(query: HealthQuery, presence: Presence) -> DumpChoice {
    match query {
        HealthQuery::Response(bytes) => match parse_health_response(&bytes) {
            Ok(dump) => DumpChoice::Live(Box::new(dump)),
            Err(_) => match presence {
                Presence::Absent => DumpChoice::NotRunning,
                Presence::Present | Presence::Unknown => DumpChoice::Failed,
            },
        },
        HealthQuery::Unavailable => match presence {
            Presence::Absent => DumpChoice::NotRunning,
            Presence::Present | Presence::Unknown => DumpChoice::Failed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::AppPhase;

    fn sample() -> HealthDump {
        HealthDump {
            app_state: AppPhase::Idle,
            sources: vec![],
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: false,
            version: "0.1.0".into(),
            sync: observer_model::SyncSnapshot::default(),
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: Default::default(),
            pump_degraded: false,
            listener_faults: observer_model::ListenerFaults::default(),
            setup: Default::default(),
            pause_save_error: None,
            screenshots_state: None,
        }
    }

    #[test]
    fn pairing_capabilities_never_enter_any_health_json_transport() {
        let secret = "https://go.solstone.app/p#capability-canary";
        let mut legacy = serde_json::to_value(sample()).unwrap();
        legacy["setup"]["handoff_link"] = serde_json::json!(secret);
        legacy["setup"]["deferred_link"] = serde_json::json!(secret);
        legacy["setup"]["has_deferred_link"] = serde_json::json!(true);
        legacy["setup"]["handoff_id"] = serde_json::json!("11111111-1111-4111-8111-111111111111");
        let dump: HealthDump = serde_json::from_value(legacy).unwrap();
        for encoded in [
            to_pretty_json(&dump).unwrap(),
            to_compact_json(&dump).unwrap(),
            serde_json::to_string(&dump).unwrap(),
        ] {
            assert!(!encoded.contains(secret));
            let health: serde_json::Value = serde_json::from_str(&encoded).unwrap();
            assert!(health["setup"].get("handoff_link").is_none());
            assert!(health["setup"].get("deferred_link").is_none());
            assert_eq!(health["setup"]["has_deferred_link"], true);
            assert_eq!(
                health["setup"]["handoff_id"],
                "11111111-1111-4111-8111-111111111111"
            );
        }
    }

    #[test]
    fn round_trips_through_json() {
        let dump = sample();
        let json = to_pretty_json(&dump).unwrap();
        let back: HealthDump = serde_json::from_str(&json).unwrap();
        assert_eq!(dump, back);
    }

    #[test]
    fn app_state_serializes_as_snake_case_token() {
        let json = to_compact_json(&sample()).unwrap();
        assert!(json.contains("\"app_state\":\"idle\""));
    }

    #[test]
    fn parse_health_response_accepts_valid_200() {
        let dump = sample();
        let body = to_pretty_json(&dump).unwrap();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let parsed = parse_health_response(response.as_bytes()).unwrap();
        assert_eq!(parsed, dump);

        // HTTP/1.0 is also accepted
        let response_10 = format!("HTTP/1.0 200 OK\r\n\r\n{}", body);
        let parsed_10 = parse_health_response(response_10.as_bytes()).unwrap();
        assert_eq!(parsed_10, dump);
    }

    #[test]
    fn parse_health_response_rejects_malformed_and_nonsuccess() {
        let dump = sample();
        let body = to_pretty_json(&dump).unwrap();

        // 500 with valid body -> NonSuccess
        let resp_500 = format!("HTTP/1.1 500 Internal Server Error\r\n\r\n{}", body);
        assert_eq!(
            parse_health_response(resp_500.as_bytes()),
            Err(HealthParseError::NonSuccess)
        );

        // 404 -> NonSuccess
        let resp_404 = b"HTTP/1.1 404 Not Found\r\n\r\n";
        assert_eq!(
            parse_health_response(resp_404),
            Err(HealthParseError::NonSuccess)
        );

        // Empty body -> Empty
        let resp_empty = b"HTTP/1.1 200 OK\r\n\r\n";
        assert_eq!(
            parse_health_response(resp_empty),
            Err(HealthParseError::Empty)
        );

        // Missing separator -> Malformed
        let resp_no_sep = b"HTTP/1.1 200 OK";
        assert_eq!(
            parse_health_response(resp_no_sep),
            Err(HealthParseError::Malformed)
        );

        // Truncated JSON -> Malformed
        let resp_trunc = b"HTTP/1.1 200 OK\r\n\r\n{\"app_state\":";
        assert_eq!(
            parse_health_response(resp_trunc),
            Err(HealthParseError::Malformed)
        );

        // Non-object JSON -> Malformed
        let resp_array = b"HTTP/1.1 200 OK\r\n\r\n[1, 2, 3]";
        assert_eq!(
            parse_health_response(resp_array),
            Err(HealthParseError::Malformed)
        );
    }

    #[test]
    fn decide_dump_truth_table() {
        let dump = sample();
        let valid_body = to_pretty_json(&dump).unwrap();
        let valid_resp = format!("HTTP/1.1 200 OK\r\n\r\n{}", valid_body).into_bytes();
        let bad_resp = b"HTTP/1.1 500 Internal Server Error\r\n\r\n{}".to_vec();

        // Live regardless of presence when parse succeeds
        assert_eq!(
            decide_dump(HealthQuery::Response(valid_resp.clone()), Presence::Absent),
            DumpChoice::Live(Box::new(dump.clone()))
        );
        assert_eq!(
            decide_dump(HealthQuery::Response(valid_resp.clone()), Presence::Present),
            DumpChoice::Live(Box::new(dump.clone()))
        );
        assert_eq!(
            decide_dump(HealthQuery::Response(valid_resp), Presence::Unknown),
            DumpChoice::Live(Box::new(dump))
        );

        // Bad response + Absent -> NotRunning
        assert_eq!(
            decide_dump(HealthQuery::Response(bad_resp.clone()), Presence::Absent),
            DumpChoice::NotRunning
        );
        // Bad response + Present -> Failed
        assert_eq!(
            decide_dump(HealthQuery::Response(bad_resp.clone()), Presence::Present),
            DumpChoice::Failed
        );
        // Bad response + Unknown -> Failed
        assert_eq!(
            decide_dump(HealthQuery::Response(bad_resp), Presence::Unknown),
            DumpChoice::Failed
        );

        // Unavailable + Absent -> NotRunning
        assert_eq!(
            decide_dump(HealthQuery::Unavailable, Presence::Absent),
            DumpChoice::NotRunning
        );
        // Unavailable + Present -> Failed
        assert_eq!(
            decide_dump(HealthQuery::Unavailable, Presence::Present),
            DumpChoice::Failed
        );
        // Unavailable + Unknown -> Failed
        assert_eq!(
            decide_dump(HealthQuery::Unavailable, Presence::Unknown),
            DumpChoice::Failed
        );
    }

    #[test]
    fn stream_fetch_health_handles_success_nonsuccess_and_overflow() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        use std::thread;
        use std::time::Duration;

        let io_timeout = Duration::from_millis(500);
        let connect = |addr| {
            let stream = TcpStream::connect_timeout(&addr, io_timeout).unwrap();
            stream.set_read_timeout(Some(io_timeout)).unwrap();
            stream.set_write_timeout(Some(io_timeout)).unwrap();
            stream
        };

        // Success response
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\n\r\n{\"status\":\"ok\"}")
                    .unwrap();
            });
            let query = fetch_health_from_stream(connect(addr));
            assert!(matches!(query, HealthQuery::Response(bytes) if bytes.contains(&b'{')));
            handle.join().unwrap();
        }

        // Non-success response
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\n\r\n")
                    .unwrap();
            });
            let query = fetch_health_from_stream(connect(addr));
            assert!(
                matches!(query, HealthQuery::Response(bytes) if bytes.starts_with(b"HTTP/1.1 503"))
            );
            handle.join().unwrap();
        }

        // Oversized response (> MAX_HEALTH_RESPONSE_BYTES) -> Unavailable (never truncated)
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                let chunk = vec![b'a'; 64 * 1024];
                for _ in 0..((MAX_HEALTH_RESPONSE_BYTES / chunk.len()) + 2) {
                    if stream.write_all(&chunk).is_err() {
                        break;
                    }
                }
            });
            let query = fetch_health_from_stream(connect(addr));
            assert_eq!(query, HealthQuery::Unavailable);
            handle.join().unwrap();
        }
    }
}
