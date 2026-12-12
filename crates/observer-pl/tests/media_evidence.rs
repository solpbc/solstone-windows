// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

mod media;

use media::{listing, receipt, Descriptor, Evidence, Expected, File, Listing, Receipt, Row};
use observer_pl::ingest::{
    validate_receipt, FileDescriptors, IngestResponse, LocalFile, SegmentFileStatus,
    SegmentsEnvelope,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

const FILE: File<'static> = File {
    name: "display_1_screen.mp4",
    size: 3,
    sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
};

const LOCAL: Expected<'static> = Expected {
    segment: "120000_300",
    stream: "device",
    files: &[FILE],
};

#[derive(Deserialize)]
struct Case {
    id: String,
    kind: String,
    expected: String,
    body: Value,
}

fn check_post(case: &Case) -> Evidence {
    let raw = &case.body;
    let Ok(reply) = IngestResponse::deserialize(raw) else {
        return Evidence::Contradictory;
    };
    let local = LocalFile {
        name: FILE.name,
        size: FILE.size,
        sha256: FILE.sha256,
    };
    let native = validate_receipt(&reply, &[local]).is_ok();
    let descriptors = match &reply.file_descriptors {
        FileDescriptors::Decoded(files) => files.as_slice(),
        FileDescriptors::Absent => &[],
        FileDescriptors::Malformed => return Evidence::Contradictory,
    };
    let files: Vec<_> = descriptors
        .iter()
        .map(|d| Descriptor {
            submitted: Some(&d.submitted),
            file: File {
                name: &d.written,
                size: d.size,
                sha256: &d.sha256,
            },
            state: &d.disposition,
        })
        .collect();
    let original = match raw.get("segment_original") {
        Some(Value::String(key)) => Some(key.as_str()),
        None => None,
        _ => return Evidence::Contradictory,
    };
    let result = receipt(
        &LOCAL,
        Some(&Receipt {
            status: raw["status"].as_str().unwrap(),
            original,
            segment: reply.segment.as_deref(),
            existing: reply.existing_segment.as_deref(),
            refused: !reply.refused_files.is_empty(),
            files: &files,
        }),
    );
    if result == Evidence::Proven {
        assert!(native, "native receipt rejected {}", case.id);
    }
    if native && result != Evidence::Proven {
        println!("additional evidence needed for {}", case.id);
    }
    result
}

fn check_listing(raw: &Value) -> Evidence {
    if raw.is_null() {
        return listing(&LOCAL, None);
    }
    let Ok(reply) = SegmentsEnvelope::deserialize(raw) else {
        return Evidence::Contradictory;
    };
    let files: Vec<Vec<_>> = reply
        .items
        .iter()
        .map(|item| {
            item.files
                .iter()
                .map(|d| Descriptor {
                    submitted: d.submitted_name.as_deref(),
                    file: File {
                        name: &d.name,
                        size: d.size,
                        sha256: &d.sha256,
                    },
                    state: match d.status {
                        SegmentFileStatus::Present => "present",
                        SegmentFileStatus::Processed => "processed",
                        SegmentFileStatus::Missing => "missing",
                    },
                })
                .collect()
        })
        .collect();
    let rows: Vec<_> = reply
        .items
        .iter()
        .zip(&files)
        .map(|(item, files)| Row {
            key: &item.key,
            segment: item.segment.as_deref(),
            stream: item.stream.as_deref(),
            original: item.original_key.as_deref(),
            files,
        })
        .collect();
    listing(
        &LOCAL,
        Some(&Listing {
            version: reply.protocol_version,
            total: reply.total,
            rows: &rows,
        }),
    )
}

#[test]
fn ordinary_media_evidence() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("media/cases.json")).unwrap();
    let mut ids = HashSet::new();
    let mut proven = HashSet::new();
    for case in &cases {
        assert!(ids.insert(&case.id));
        let actual = match case.kind.as_str() {
            "post" => check_post(case),
            "list" => check_listing(&case.body),
            _ => panic!("unknown case {}", case.id),
        };
        assert_eq!(format!("{actual:?}"), case.expected, "{}", case.id);
        if actual == Evidence::Proven {
            proven.insert(case.kind.as_str());
        }
    }
    assert_eq!(proven, HashSet::from(["post", "list"]));
}

#[test]
fn a_receipt_requires_exactly_one_expected_file() {
    let reply = Receipt {
        status: "ok",
        segment: Some(LOCAL.segment),
        original: None,
        existing: None,
        refused: false,
        files: &[Descriptor {
            file: FILE,
            submitted: Some(FILE.name),
            state: "written",
        }],
    };
    for files in [&[][..], &[FILE, FILE][..]] {
        assert_eq!(
            receipt(&Expected { files, ..LOCAL }, Some(&reply)),
            Evidence::Contradictory
        );
    }
    assert_eq!(receipt(&LOCAL, None), Evidence::Unavailable);
}

#[test]
fn held_bytes_alone_do_not_bind_a_remapped_destination() {
    let reply = Receipt {
        status: "duplicate",
        segment: None,
        original: None,
        existing: Some("120000_3000"),
        refused: false,
        files: &[Descriptor {
            file: FILE,
            submitted: Some(FILE.name),
            state: "already_held",
        }],
    };
    assert_eq!(receipt(&LOCAL, Some(&reply)), Evidence::Incomplete);
    let bound = Expected {
        segment: "120000_3000",
        ..LOCAL
    };
    assert_eq!(receipt(&bound, Some(&reply)), Evidence::Proven);
    let foreign = Receipt {
        existing: Some("090000_3000"),
        ..reply
    };
    assert_eq!(receipt(&LOCAL, Some(&foreign)), Evidence::Contradictory);
}
