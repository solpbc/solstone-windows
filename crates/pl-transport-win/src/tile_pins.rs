// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pinned tiles for the home deck: what the journal's status says about
//! tiles, how a pins reply is read, which icon a card may draw, and the
//! per-pairing copy that keeps cards in place across an offline relaunch.
//!
//! The stored copy is package metadata (ids, names, colours, origin, icon
//! CIDs) plus icon bytes by CID. It never holds journal content. It belongs to
//! one pairing and is forgotten on unpair, re-pair, and the first status that
//! says tiles are off.

use std::collections::BTreeMap;
use std::{fs, io, path::Path};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use spl_core::http::HttpResponse;

use crate::credential::{owner_state_write_guard, publish_staged_file, PairedState};
use crate::TransportError;

/// The status capability a tiles-enabled journal advertises.
pub const CAPABILITY: &str = "tiles";
/// The largest icon a card decodes.
pub const ICON_MAX_BYTES: usize = 256 * 1024;
/// The largest icon edge a card decodes, in pixels.
pub const ICON_MAX_EDGE: u32 = 1024;
/// The journal's own bound on a library; a longer pin list is malformed.
pub const MAX_PINS: usize = 128;

/// What the home deck may show about tiles, decoded so an absent revision and
/// a `null` one stay distinct.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "rev", rename_all = "snake_case")]
pub enum Availability {
    /// No `tiles` capability, or no `tiles_pins_rev` field: no cards at all.
    Off,
    /// `tiles_pins_rev: null`: the journal can't read its registry. Keep the
    /// last known cards.
    Unreadable,
    /// A revision: cards come from the pin list at that revision.
    On(String),
    /// The journal isn't reachable now. Keep the last known cards, quieter.
    Unknown,
}

/// The tiles half of one `/api/system/status` document.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusTiles {
    pub availability: Availability,
    /// Passed through exactly as status sends it, `None` when absent.
    pub dashboard_lock_revision: Option<serde_json::Value>,
}

/// Read the tiles fields from a status document.
#[must_use]
pub fn decode_status(status: &serde_json::Value) -> StatusTiles {
    let advertised = status
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|caps| caps.iter().any(|c| c.as_str() == Some(CAPABILITY)));
    let availability = match (advertised, status.get("tiles_pins_rev")) {
        (false, _) | (true, None) => Availability::Off,
        (true, Some(serde_json::Value::Null)) => Availability::Unreadable,
        (true, Some(serde_json::Value::String(rev))) if is_revision(rev) => {
            Availability::On(rev.clone())
        }
        // A malformed revision is not "off": keep what we have.
        (true, Some(_)) => Availability::Unreadable,
    };
    StatusTiles {
        availability,
        dashboard_lock_revision: status.get("dashboard_lock_revision").cloned(),
    }
}

fn is_revision(rev: &str) -> bool {
    !rev.is_empty()
        && rev.len() <= 128
        && rev
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// `tl_` and 24 lowercase hex digits.
#[must_use]
pub fn is_tile_id(id: &str) -> bool {
    id.len() == 27
        && id.starts_with("tl_")
        && id[3..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A base32 CIDv1 as the journal writes them.
#[must_use]
pub fn is_cid(cid: &str) -> bool {
    (8..=128).contains(&cid.len())
        && cid.starts_with('b')
        && cid
            .bytes()
            .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
}

/// The SHA-256 digest a raw-codec CIDv1 (`b` + lowercase base32 of
/// `0x01 0x55 0x12 0x20` and 32 digest bytes) commits to, if it is one.
#[must_use]
pub fn raw_cid_digest(cid: &str) -> Option<[u8; 32]> {
    let text = cid.strip_prefix('b')?;
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer = 0u64;
    let mut bits = 0u32;
    for b in text.bytes() {
        let value = match b {
            b'a'..=b'z' => b - b'a',
            b'2'..=b'7' => b - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u64::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    out.strip_prefix(&[0x01, 0x55, 0x12, 0x20])?.try_into().ok()
}

/// Whether `bytes` are the blob `cid` names: a raw CID whose SHA-256 digest
/// matches them. An icon that fails this is not stored or drawn.
#[must_use]
pub fn icon_matches_cid(cid: &str, bytes: &[u8]) -> bool {
    raw_cid_digest(cid).is_some_and(|digest| {
        aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref() == digest
    })
}

/// The raw CID of `bytes`, for tests that need an honest icon.
#[cfg(test)]
pub(crate) fn raw_cid_for_test(bytes: &[u8]) -> String {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes);
    let mut raw = vec![0x01, 0x55, 0x12, 0x20];
    raw.extend_from_slice(digest.as_ref());
    let mut out = String::from("b");
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in raw {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(b"abcdefghijklmnopqrstuvwxyz234567"[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(
            b"abcdefghijklmnopqrstuvwxyz234567"[((buffer << (5 - bits)) & 31) as usize] as char,
        );
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinIcon {
    pub cid: String,
    pub content_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Where a pinned tile came from. Only what the card's origin line needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PinOrigin {
    Agent {
        label: String,
    },
    OwnerFile,
    AtprotoRecord {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handle_hint: Option<String>,
    },
    /// A kind this app doesn't know yet: the card shows no origin line.
    #[serde(other)]
    Other,
}

/// One pinned tile, as the home deck draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinItem {
    pub tile_id: String,
    pub manifest_cid: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<PinIcon>,
    pub origin: PinOrigin,
    pub pinned_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinsSnapshot {
    pub pins_rev: String,
    /// In the journal's order (`pinned_at_ms`, then id).
    pub items: Vec<PinItem>,
}

impl PinsSnapshot {
    /// Parse a `GET /app/tiles/api/pins` body. Items with an id or CID this
    /// app can't address are dropped rather than failing the whole list.
    pub fn from_body(body: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        struct Reply {
            pins_rev: String,
            items: Vec<serde_json::Value>,
        }
        let reply: Reply = serde_json::from_slice(body).ok()?;
        if !is_revision(&reply.pins_rev) || reply.items.len() > MAX_PINS {
            return None;
        }
        let mut items: Vec<PinItem> = reply
            .items
            .into_iter()
            .filter_map(|v| serde_json::from_value::<PinItem>(v).ok())
            .filter(|item| is_tile_id(&item.tile_id) && is_cid(&item.manifest_cid))
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        items.retain(|item| seen.insert(item.tile_id.clone()));
        items.sort_by(|a, b| {
            a.pinned_at_ms
                .cmp(&b.pinned_at_ms)
                .then_with(|| a.tile_id.cmp(&b.tile_id))
        });
        Some(Self {
            pins_rev: reply.pins_rev,
            items,
        })
    }
}

/// What one pins read means for the stored list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PinsReply {
    /// `200`: replace the list.
    Replace(PinsSnapshot),
    /// `304`: nothing changed.
    NotModified,
    /// `404`: this journal has no tiles routes. Tiles are off.
    Off,
    /// `401`/`403`: tiles aren't available to this device now. The pairing
    /// is untouched.
    Unavailable,
    /// `503 registry_corrupt`: keep the local list.
    Corrupt,
    /// Anything else, a timeout, or a body we can't read: keep the list.
    Failed,
}

pub fn classify_pins(result: Result<&HttpResponse, &TransportError>) -> PinsReply {
    let Ok(response) = result else {
        return PinsReply::Failed;
    };
    match response.status {
        200 => {
            PinsSnapshot::from_body(&response.body).map_or(PinsReply::Failed, PinsReply::Replace)
        }
        304 => PinsReply::NotModified,
        404 => PinsReply::Off,
        401 | 403 => PinsReply::Unavailable,
        503 if reason_code(&response.body).as_deref() == Some("registry_corrupt") => {
            PinsReply::Corrupt
        }
        _ => PinsReply::Failed,
    }
}

/// What an unpin answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpinReply {
    /// The journal took it (or the tile was already gone).
    Done,
    /// Refused for this device now. The pairing is untouched.
    Unavailable,
    /// Not reached, or an answer we can't use. The card stays.
    Failed,
}

pub fn classify_unpin(result: Result<&HttpResponse, &TransportError>) -> UnpinReply {
    match result {
        Ok(r) if r.status == 200 => UnpinReply::Done,
        Ok(r) if r.status == 404 && reason_code(&r.body).as_deref() == Some("tile_not_found") => {
            UnpinReply::Done
        }
        Ok(r) if matches!(r.status, 401 | 403) => UnpinReply::Unavailable,
        _ => UnpinReply::Failed,
    }
}

fn reason_code(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()?
        .get("reason_code")?
        .as_str()
        .map(str::to_owned)
}

const RASTER_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

fn largest_edge(sizes: Option<&str>) -> u32 {
    sizes
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|token| {
            let (w, h) = token.split_once(['x', 'X'])?;
            Some(w.parse::<u32>().ok()?.max(h.parse::<u32>().ok()?))
        })
        .max()
        .unwrap_or(0)
}

/// Choose the icon a card draws: a PNG, JPEG or WebP whose purpose is absent
/// or `any`, the smallest at least twice the chip's edge, else the largest.
/// `None` means the card draws a letter chip.
#[must_use]
pub fn pick_icon(icons: &[PinIcon], chip_px: u32) -> Option<&PinIcon> {
    let want = chip_px.saturating_mul(2);
    let usable = icons.iter().filter(|icon| {
        RASTER_TYPES.contains(&icon.content_type.as_str())
            && is_cid(&icon.cid)
            && icon
                .purpose
                .as_deref()
                .is_none_or(|p| p.split_whitespace().any(|t| t == "any"))
    });
    let mut best: Option<(&PinIcon, u32)> = None;
    for icon in usable {
        let edge = largest_edge(icon.sizes.as_deref());
        best = match best {
            None => Some((icon, edge)),
            Some((current, current_edge)) => {
                let better = match (current_edge >= want, edge >= want) {
                    (true, true) => edge < current_edge,
                    (false, true) => true,
                    (true, false) => false,
                    (false, false) => edge > current_edge,
                };
                Some(if better {
                    (icon, edge)
                } else {
                    (current, current_edge)
                })
            }
        };
    }
    best.map(|(icon, _)| icon)
}

/// Accept icon bytes only when they are the declared raster type, within the
/// byte cap, and no edge exceeds [`ICON_MAX_EDGE`].
#[must_use]
pub fn icon_bytes_ok(content_type: &str, bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > ICON_MAX_BYTES {
        return false;
    }
    let dims = match content_type {
        "image/png" => png_size(bytes),
        "image/jpeg" => jpeg_size(bytes),
        "image/webp" => webp_size(bytes),
        _ => None,
    };
    dims.is_some_and(|(w, h)| w > 0 && h > 0 && w <= ICON_MAX_EDGE && h <= ICON_MAX_EDGE)
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    (b.len() >= 24 && b[..8] == SIG && &b[12..16] == b"IHDR")
        .then(|| (be32(&b[16..20]), be32(&b[20..24])))
}

fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 4 || b[0] != 0xFF || b[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return None;
        }
        let marker = b[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if matches!(marker, 0xD8 | 0x01 | 0xD0..=0xD7) {
            i += 2;
            continue;
        }
        let len = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if len < 2 {
            return None;
        }
        let is_sof = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_sof {
            let s = b.get(i + 4..i + 9)?;
            let h = u32::from(u16::from_be_bytes([s[1], s[2]]));
            let w = u32::from(u16::from_be_bytes([s[3], s[4]]));
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 30 || &b[..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return None;
    }
    let le24 = |s: &[u8]| u32::from(s[0]) | (u32::from(s[1]) << 8) | (u32::from(s[2]) << 16);
    match &b[12..16] {
        b"VP8X" => Some((le24(&b[24..27]) + 1, le24(&b[27..30]) + 1)),
        b"VP8 " => (b[23..26] == [0x9D, 0x01, 0x2A]).then(|| {
            (
                u32::from(u16::from_le_bytes([b[26], b[27]]) & 0x3FFF),
                u32::from(u16::from_le_bytes([b[28], b[29]]) & 0x3FFF),
            )
        }),
        b"VP8L" => (b[20] == 0x2F).then(|| {
            let bits = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
            ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
        }),
        _ => None,
    }
}

/// One icon's bytes, kept by CID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredIcon {
    pub content_type: String,
    #[serde(with = "b64")]
    pub bytes: Vec<u8>,
}

mod b64 {
    use base64::Engine as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .map_err(serde::de::Error::custom)
    }
}

/// The last pin list for one pairing, with the icons its cards draw.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub pins_rev: Option<String>,
    pub items: Vec<PinItem>,
    pub icons: BTreeMap<String, StoredIcon>,
}

impl Stored {
    /// Keep only icons a current card still draws.
    pub fn prune_icons(&mut self, chip_px: u32) {
        let wanted: std::collections::BTreeSet<String> = self
            .items
            .iter()
            .filter_map(|item| pick_icon(&item.icons, chip_px).map(|icon| icon.cid.clone()))
            .collect();
        self.icons.retain(|cid, _| wanted.contains(cid));
    }
}

#[derive(Deserialize, Serialize)]
struct OnDisk {
    binding: String,
    value: Stored,
}

const STORE_EXT: &str = "tiles.json";
const STAGE_EXT: &str = "tiles.tmp";

/// The stored list for this pairing, if any.
#[must_use]
pub fn read(path: &Path, binding: &str) -> Option<Stored> {
    let data = fs::read(path.with_extension(STORE_EXT)).ok()?;
    let stored: OnDisk = serde_json::from_slice(&data).ok()?;
    let mut value = stored.value;
    // Icon bytes are rechecked on the way back in.
    value.icons.retain(|cid, icon| {
        icon_bytes_ok(&icon.content_type, &icon.bytes) && icon_matches_cid(cid, &icon.bytes)
    });
    (stored.binding == binding).then_some(value)
}

/// Called under the credential writer's lock on retirement or replacement,
/// beside the source list's own forget.
pub(crate) fn forget(path: &Path) -> io::Result<()> {
    for extension in [STAGE_EXT, STORE_EXT] {
        match fs::remove_file(path.with_extension(extension)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            result => result?,
        }
    }
    Ok(())
}

/// Replace (or, with `None`, forget) the stored list for `binding`. Refuses
/// when `binding` is no longer the confirmed pairing. Returns whether it wrote.
pub fn store(path: &Path, binding: &str, value: Option<&Stored>) -> Result<bool, TransportError> {
    let _guard = owner_state_write_guard();
    let Some(state) = PairedState::read_setup_metadata(path)? else {
        return Ok(false);
    };
    let Some(cred) = state.credential else {
        return Ok(false);
    };
    if state.retirement_intent.is_some()
        || crate::ack::JournalIdentity::from_credential(&cred).client_cert_sha256 != binding
    {
        return Ok(false);
    }
    match value {
        Some(value) => {
            let staged = path.with_extension(STAGE_EXT);
            let bytes = serde_json::to_vec(&OnDisk {
                binding: binding.into(),
                value: value.clone(),
            })?;
            if let Err(error) = fs::write(&staged, bytes) {
                let _ = fs::remove_file(&staged);
                return Err(error.into());
            }
            let result = publish_staged_file(&staged, &path.with_extension(STORE_EXT));
            if result.is_err() {
                let _ = fs::remove_file(staged);
            }
            result?;
        }
        None => forget(path)?,
    }
    Ok(true)
}

/// Base64 of icon bytes, for a caller that hands them to the webview whole.
#[must_use]
pub fn encode_icon(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TILE_A: &str = "tl_0123456789abcdef01234567";
    const TILE_B: &str = "tl_89abcdef0123456789abcdef";
    const CID: &str = "bafkreie2grvv6epokcwlxyj3dexqf2hkhuwxop2pg4p7koagzmg3frn4xi";

    fn response(status: u16, body: &[u8]) -> HttpResponse {
        HttpResponse {
            status,
            headers: Vec::new(),
            body: body.to_vec(),
        }
    }

    #[test]
    fn status_without_tiles_is_off_and_absent_null_and_value_stay_distinct() {
        // No capability at all: a shipped journal. Dark.
        let dark = json!({"capabilities": ["shared_sources"], "sources_rev": "x"});
        assert_eq!(decode_status(&dark).availability, Availability::Off);
        // A revision without the capability is still off.
        let stray = json!({"capabilities": [], "tiles_pins_rev": "abc"});
        assert_eq!(decode_status(&stray).availability, Availability::Off);
        // Capability without the field: off (absent), not unreadable.
        let absent = json!({"capabilities": ["tiles"]});
        assert_eq!(decode_status(&absent).availability, Availability::Off);
        // The contract's corrupt-registry vector: capability plus null.
        let corrupt = json!({"capabilities": ["shared_sources", "tiles"], "tiles_pins_rev": null});
        assert_eq!(
            decode_status(&corrupt).availability,
            Availability::Unreadable
        );
        let on = json!({"capabilities": ["tiles"], "tiles_pins_rev": "4f53cd"});
        assert_eq!(
            decode_status(&on).availability,
            Availability::On("4f53cd".into())
        );
        let odd = json!({"capabilities": ["tiles"], "tiles_pins_rev": 7});
        assert_eq!(decode_status(&odd).availability, Availability::Unreadable);
    }

    #[test]
    fn lock_revision_passes_through_only_when_present() {
        let none = json!({"capabilities": ["tiles"], "tiles_pins_rev": "a"});
        assert_eq!(decode_status(&none).dashboard_lock_revision, None);
        let null = json!({"dashboard_lock_revision": null});
        assert_eq!(
            decode_status(&null).dashboard_lock_revision,
            Some(serde_json::Value::Null)
        );
        let value = json!({"dashboard_lock_revision": {"rev": 3, "locked": true}});
        assert_eq!(
            decode_status(&value).dashboard_lock_revision,
            Some(json!({"rev": 3, "locked": true}))
        );
    }

    #[test]
    fn contract_pins_vector_parses_and_items_sort_by_pinned_at() {
        // The contract's `pins_200` vector.
        let vector = br#"{"items":[],"pins_rev":"4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"}"#;
        let PinsReply::Replace(snapshot) = classify_pins(Ok(&response(200, vector))) else {
            panic!("pins_200 must replace");
        };
        assert!(snapshot.items.is_empty());
        assert_eq!(snapshot.pins_rev.len(), 64);

        let body = json!({
            "pins_rev": "r2",
            "items": [
                {"tile_id": TILE_B, "manifest_cid": CID, "name": "B", "origin": {"kind": "owner_file"},
                 "pinned_at_ms": 20, "has_pending_update": false, "has_wasm_asset": false},
                {"tile_id": TILE_A, "manifest_cid": CID, "name": "who i talked with this month",
                 "short_name": "who i talked with", "theme_color": "#ffffff", "background_color": "#c2410c",
                 "icons": [{"src": "icon.png", "cid": CID, "content_type": "image/png", "sizes": "128x128"}],
                 "origin": {"kind": "agent", "label": "Claude"}, "pinned_at_ms": 10,
                 "has_pending_update": true, "has_wasm_asset": false},
                {"tile_id": "not-an-id", "manifest_cid": CID, "name": "x", "origin": {"kind": "owner_file"}, "pinned_at_ms": 1},
                {"tile_id": TILE_A, "manifest_cid": CID, "name": "dup", "origin": {"kind": "owner_file"}, "pinned_at_ms": 30},
                {"tile_id": "tl_aaaaaaaaaaaaaaaaaaaaaaaa", "manifest_cid": CID, "name": "C",
                 "origin": {"kind": "atproto_record", "uri": "at://x", "handle_hint": "alice.example.com"}, "pinned_at_ms": 40},
                {"tile_id": "tl_bbbbbbbbbbbbbbbbbbbbbbbb", "manifest_cid": CID, "name": "D",
                 "origin": {"kind": "something_new"}, "pinned_at_ms": 50}
            ]
        });
        let PinsReply::Replace(snapshot) =
            classify_pins(Ok(&response(200, body.to_string().as_bytes())))
        else {
            panic!("expected replace");
        };
        let ids: Vec<_> = snapshot.items.iter().map(|i| i.tile_id.as_str()).collect();
        assert_eq!(
            ids,
            [
                TILE_A,
                TILE_B,
                "tl_aaaaaaaaaaaaaaaaaaaaaaaa",
                "tl_bbbbbbbbbbbbbbbbbbbbbbbb"
            ]
        );
        assert_eq!(
            snapshot.items[0].origin,
            PinOrigin::Agent {
                label: "Claude".into()
            }
        );
        assert_eq!(
            snapshot.items[2].origin,
            PinOrigin::AtprotoRecord {
                handle_hint: Some("alice.example.com".into())
            }
        );
        assert_eq!(snapshot.items[3].origin, PinOrigin::Other);
    }

    #[test]
    fn pins_answers_map_without_ever_meaning_unpaired() {
        assert_eq!(
            classify_pins(Ok(&response(304, b""))),
            PinsReply::NotModified
        );
        assert_eq!(classify_pins(Ok(&response(404, b""))), PinsReply::Off);
        assert_eq!(
            classify_pins(Ok(&response(403, b""))),
            PinsReply::Unavailable
        );
        let corrupt =
            br#"{"error":"registry unreadable","reason_code":"registry_corrupt","detail":"x"}"#;
        assert_eq!(
            classify_pins(Ok(&response(503, corrupt))),
            PinsReply::Corrupt
        );
        assert_eq!(classify_pins(Ok(&response(503, b""))), PinsReply::Failed);
        assert_eq!(classify_pins(Ok(&response(500, b""))), PinsReply::Failed);
        assert_eq!(
            classify_pins(Ok(&response(200, b"<html>"))),
            PinsReply::Failed
        );
        let timeout = TransportError::Io(io::Error::new(io::ErrorKind::TimedOut, "t"));
        assert_eq!(classify_pins(Err(&timeout)), PinsReply::Failed);
    }

    #[test]
    fn unpin_answers() {
        assert_eq!(classify_unpin(Ok(&response(200, b"{}"))), UnpinReply::Done);
        let gone = br#"{"error":"x","reason_code":"tile_not_found","detail":"x"}"#;
        assert_eq!(classify_unpin(Ok(&response(404, gone))), UnpinReply::Done);
        assert_eq!(classify_unpin(Ok(&response(404, b""))), UnpinReply::Failed);
        assert_eq!(
            classify_unpin(Ok(&response(403, b""))),
            UnpinReply::Unavailable
        );
        assert_eq!(classify_unpin(Ok(&response(500, b""))), UnpinReply::Failed);
    }

    fn icon(ct: &str, sizes: Option<&str>, purpose: Option<&str>) -> PinIcon {
        PinIcon {
            cid: CID.into(),
            content_type: ct.into(),
            sizes: sizes.map(Into::into),
            purpose: purpose.map(Into::into),
        }
    }

    #[test]
    fn icon_choice_is_raster_any_purpose_smallest_at_least_twice_the_chip() {
        let icons = vec![
            icon("image/svg+xml", Some("any"), None),
            icon("image/png", Some("512x512"), None),
            icon("image/png", Some("96x96"), Some("any maskable")),
            icon("image/webp", Some("72x72"), None),
            icon("image/png", Some("256x256"), Some("maskable")),
        ];
        assert_eq!(
            pick_icon(&icons, 34).unwrap().sizes.as_deref(),
            Some("72x72")
        );
        assert_eq!(
            pick_icon(&icons, 40).unwrap().sizes.as_deref(),
            Some("96x96")
        );
        assert_eq!(
            pick_icon(&icons, 200).unwrap().sizes.as_deref(),
            Some("512x512")
        );
        assert_eq!(
            pick_icon(&icons, 400).unwrap().sizes.as_deref(),
            Some("512x512")
        );
        assert!(pick_icon(&[icon("image/svg+xml", None, None)], 34).is_none());
        assert!(pick_icon(&[icon("image/gif", None, None)], 34).is_none());
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0]);
        b
    }

    /// One (bytes, CID) pair computed outside every app (Python `hashlib`
    /// and `base64.b32encode`), shared verbatim by each app's icon check.
    #[test]
    fn icon_cid_check_reads_an_independent_vector() {
        let bytes = b"solstone tile icon cid vector 1";
        let raw = "bafkreiamwkjl4g2rn2cjsj7jc7ibor3fld6soilu2dr6su2xdgileu5mva";
        let dag_cbor = "bafyreiamwkjl4g2rn2cjsj7jc7ibor3fld6soilu2dr6su2xdgileu5mva";
        assert!(icon_matches_cid(raw, bytes));
        assert_eq!(raw_cid_for_test(bytes), raw);
        let mut changed = bytes.to_vec();
        changed[0] ^= 1;
        assert!(!icon_matches_cid(raw, &changed));
        assert!(!icon_matches_cid(dag_cbor, bytes));
        assert!(!icon_matches_cid(&raw[..raw.len() - 4], bytes));
        assert!(!icon_matches_cid("bafkrei!!", bytes));
    }

    #[test]
    fn icon_bytes_must_match_type_and_fit_the_caps() {
        assert!(icon_bytes_ok("image/png", &png(128, 128)));
        assert!(!icon_bytes_ok("image/png", &png(2048, 64)));
        assert!(!icon_bytes_ok("image/jpeg", &png(64, 64)));
        assert!(!icon_bytes_ok("image/svg+xml", b"<svg/>"));
        let mut big = png(64, 64);
        big.resize(ICON_MAX_BYTES + 1, 0);
        assert!(!icon_bytes_ok("image/png", &big));
        // A baseline JPEG header: SOI, APP0, SOF0 64x48.
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00,
            0x30, 0x00, 0x40, 0x01, 0x01, 0x11, 0x00,
        ];
        assert!(icon_bytes_ok("image/jpeg", &jpeg));
        // A VP8X WebP canvas 100x50.
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
        webp.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
        webp.extend_from_slice(&[99, 0, 0, 49, 0, 0]);
        assert!(icon_bytes_ok("image/webp", &webp));
    }

    #[test]
    fn ids_and_cids() {
        assert!(is_tile_id(TILE_A));
        assert!(!is_tile_id("tl_0123456789ABCDEF01234567"));
        assert!(!is_tile_id("tl_0123"));
        assert!(is_cid(CID));
        assert!(!is_cid("Qm123456789"));
        assert!(!is_cid("b../../etc"));
    }

    #[test]
    fn stored_icons_round_trip_and_prune_to_drawn_cards() {
        let mut stored = Stored {
            pins_rev: Some("r".into()),
            items: vec![PinItem {
                tile_id: TILE_A.into(),
                manifest_cid: CID.into(),
                name: "a".into(),
                short_name: None,
                theme_color: None,
                background_color: None,
                icons: vec![icon("image/png", Some("128x128"), None)],
                origin: PinOrigin::OwnerFile,
                pinned_at_ms: 1,
            }],
            icons: BTreeMap::new(),
        };
        stored.icons.insert(
            CID.into(),
            StoredIcon {
                content_type: "image/png".into(),
                bytes: png(64, 64),
            },
        );
        stored.icons.insert(
            "bafkreiunusedunusedunused".into(),
            StoredIcon {
                content_type: "image/png".into(),
                bytes: png(64, 64),
            },
        );
        stored.prune_icons(34);
        assert_eq!(stored.icons.len(), 1);
        let text = serde_json::to_string(&OnDisk {
            binding: "b".into(),
            value: stored.clone(),
        })
        .unwrap();
        let back: OnDisk = serde_json::from_str(&text).unwrap();
        assert_eq!(back.value, stored);
    }
}
