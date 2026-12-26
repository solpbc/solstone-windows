// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use jsonschema::{PatternOptions, Validator};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn schema(bytes: &[u8], len: usize, digest: &str, id: &str) -> Validator {
    assert_eq!(bytes.len(), len);
    assert_eq!(format!("{:x}", Sha256::digest(bytes)), digest);
    let schema: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(schema["$id"], id);
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    jsonschema::draft202012::options()
        .with_pattern_options(PatternOptions::fancy_regex())
        .should_validate_formats(true)
        .should_ignore_unknown_formats(false)
        .build(&schema)
        .unwrap()
}

fn entry_schema() -> Validator {
    schema(
        include_bytes!("../../schemas/transparency-ledger-entry/v1.json"),
        2_805,
        "b4889cc7195e13a32a76041349103c3829b19a363d49f27e0df62cbf65fb9476",
        "https://solpbc.org/schemas/transparency-ledger-entry/v1.json",
    )
}

fn latest_schema() -> Validator {
    schema(
        include_bytes!("../../schemas/transparency-latest/v1.json"),
        1_140,
        "46e655f17170105f73c5f1183e976d2100198bbeb16818d2e666bd6e4630b9a2",
        "https://solpbc.org/schemas/transparency-latest/v1.json",
    )
}

#[test]
fn transparency_schemas_are_exact_and_validate_runtime_values() {
    entry_schema().validate(&entry_vector()).unwrap();
    latest_schema().validate(&latest_vector()).unwrap();
}

#[test]
fn transparency_trust_anchor_name_and_location() {
    let path = include_str!("fixtures/transparency/public-key-path.txt").trim_end();
    assert_eq!(path, "releases/keys/solpbc-transparency-1.pub");
    assert_eq!(path.rsplit('/').next(), Some("solpbc-transparency-1.pub"));
}

#[test]
fn transparency_runtime_schemas_reject_boolean_numeric_fields_and_floats() {
    let mut entry = entry_vector();
    entry["seq"] = json!(true);
    assert!(entry_schema().validate(&entry).is_err());

    let mut entry = entry_vector();
    entry["artifacts"][0]["bytes"] = json!(1.5);
    assert!(entry_schema().validate(&entry).is_err());

    let mut latest = latest_vector();
    latest["chain_length"] = json!(false);
    assert!(latest_schema().validate(&latest).is_err());
}

#[test]
fn transparency_timestamps_require_canonical_utc_seconds() {
    for invalid in ["2026-07-22T00:00:00+00:00", "2026-07-22T00:00:00.1Z"] {
        let mut entry = entry_vector();
        entry["published_utc"] = json!(invalid);
        assert!(entry_schema().validate(&entry).is_err());

        let mut latest = latest_vector();
        latest["signed_at"] = json!(invalid);
        assert!(latest_schema().validate(&latest).is_err());
    }
}

fn entry_vector() -> Value {
    serde_json::from_slice(include_bytes!(
        "fixtures/transparency/entry-vector.canonical.json"
    ))
    .expect("parse entry vector")
}

fn latest_vector() -> Value {
    serde_json::from_slice(include_bytes!(
        "fixtures/transparency/latest-vector.canonical.json"
    ))
    .expect("parse latest vector")
}
