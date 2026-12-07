// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Tile opening, part of version 2 of the journal web host contract. The
//! journal's tiles page asks the app to open one tile in its own window, and the
//! app answers with one result. The page never sees the tile's session.

use serde_json::{json, Map, Value};

use crate::HostContractError;

/// The constants the journal publishes for this contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileContract {
    pub version: u64,
    pub capability: String,
    pub open: String,
    pub result: String,
    pub unsupported: String,
}

/// A request from the page to open one tile. `tile_id` is as the page sent it;
/// the app's open flow decides whether it names a tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileOpen {
    pub id: String,
    pub tile_id: String,
}

pub fn bundled_tile_contract() -> &'static [u8] {
    include_bytes!("../../../contracts/journal-web-host/tile-host-contract.json")
}

pub fn tile_contract(bytes: &[u8]) -> Result<TileContract, HostContractError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| HostContractError::Malformed)?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .ok_or(HostContractError::Malformed)
    };
    let version = value
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(HostContractError::Malformed)?;
    if version != 2 {
        return Err(HostContractError::Unsupported);
    }
    let statuses: Vec<&str> = value
        .get("statuses")
        .and_then(Value::as_array)
        .ok_or(HostContractError::Malformed)?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if !["opened", "unsupported", "unavailable"]
        .iter()
        .all(|status| statuses.contains(status))
    {
        return Err(HostContractError::Malformed);
    }
    Ok(TileContract {
        version,
        capability: text("capability")?,
        open: text("open")?,
        result: text("result")?,
        unsupported: text("unsupported")?,
    })
}

/// The page's open message. `id` is the request's, already checked by the
/// caller. A missing or non-text `tileId` comes through empty, so it gets an
/// answer rather than silence.
pub fn parse_open(id: String, message: &Map<String, Value>) -> TileOpen {
    let tile_id = message
        .get("tileId")
        .and_then(Value::as_str)
        .filter(|tile| tile.len() <= 64)
        .unwrap_or("")
        .to_owned();
    TileOpen { id, tile_id }
}

/// The one answer to an open request.
pub fn result_reply(
    contract: &TileContract,
    id: &str,
    status: &str,
    reason: Option<&str>,
) -> Value {
    let mut reply = json!({"type": contract.result, "id": id, "status": status});
    if let Some(reason) = reason {
        reply["reason"] = Value::from(reason);
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_tile_contract_reads_and_names_the_open_and_result_messages() {
        let contract = tile_contract(bundled_tile_contract()).unwrap();
        assert_eq!(contract.version, 2);
        assert_eq!(contract.capability, "solstoneJournalHost");
        assert_eq!(contract.open, "tile.open");
        assert_eq!(contract.result, "tile.result");
        assert_eq!(
            tile_contract(br#"{"version":3,"capability":"c","open":"o","result":"r","unsupported":"u","statuses":["opened","unsupported","unavailable"]}"#),
            Err(HostContractError::Unsupported)
        );
        assert_eq!(
            tile_contract(br#"{"version":2,"capability":"c","open":"o","result":"r","unsupported":"u","statuses":["opened"]}"#),
            Err(HostContractError::Malformed)
        );
    }

    #[test]
    fn an_open_carries_the_page_id_and_its_tile_id_as_sent() {
        let message =
            json!({"type":"tile.open","id":"tile-1","tileId":"tl_0123456789abcdef01234567"});
        let open = parse_open("tile-1".into(), message.as_object().unwrap());
        assert_eq!(open.tile_id, "tl_0123456789abcdef01234567");
        for bad in [
            json!({"type":"tile.open","id":"t"}),
            json!({"type":"tile.open","id":"t","tileId":7}),
            json!({"type":"tile.open","id":"t","tileId":"x".repeat(65)}),
        ] {
            assert_eq!(parse_open("t".into(), bad.as_object().unwrap()).tile_id, "");
        }
    }

    #[test]
    fn a_result_names_its_request_and_carries_a_reason_only_when_there_is_one() {
        let contract = tile_contract(bundled_tile_contract()).unwrap();
        assert_eq!(
            result_reply(&contract, "tile-1", "opened", None),
            json!({"type":"tile.result","id":"tile-1","status":"opened"})
        );
        assert_eq!(
            result_reply(&contract, "tile-2", "unavailable", Some("journal_offline")),
            json!({"type":"tile.result","id":"tile-2","status":"unavailable","reason":"journal_offline"})
        );
    }
}
