// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! "Open this tile here": the one entry point a home card calls on tap.
//!
//! The tile view replaces this body. Until it lands the call opens nothing;
//! tiles are dark, so no card can reach it in a shipped journal.

use serde::Serialize;

#[allow(dead_code)] // `Opened` arrives with the tile view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum WebTileOpenResult {
    Opened,
    Unsupported { reason: &'static str },
    Unavailable { reason: &'static str },
}

#[tauri::command]
pub fn open_web_tile(
    window: tauri::WebviewWindow,
    tile_id: String,
    manifest_cid: String,
    title: String,
) -> WebTileOpenResult {
    let _ = (manifest_cid, title);
    if crate::logs::require_settings(&window).is_err()
        || !pl_transport_win::tile_pins::is_tile_id(&tile_id)
    {
        return WebTileOpenResult::Unavailable {
            reason: "invalid_request",
        };
    }
    WebTileOpenResult::Unsupported {
        reason: "no_tile_view",
    }
}
