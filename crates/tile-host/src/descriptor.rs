// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The journal's package descriptor (`GET /app/tiles/api/tiles/{id}/package`),
//! read into what the host needs. The descriptor's resource list is
//! authoritative for paths, content types and headers; every byte is still
//! checked against its CID when the package is built.

use serde_json::Value;

/// Headers the journal admits on a resource that the host does not take from
/// the tile: it serves its own, stricter ones.
const IGNORED_HEADERS: &[&str] = &[
    "content-type",
    "content-language",
    "content-disposition",
    "content-encoding",
    "referrer-policy",
    "permissions-policy",
    "sourcemap",
    "speculation-rules",
    "x-content-type-options",
];

/// One resource the descriptor lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub path: String,
    pub cid: String,
    pub size: u64,
    pub content_type: String,
    /// The resource's own `content-security-policy`, added to the host's.
    pub extra_csp: Option<String>,
}

/// The parts of a descriptor an open uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descriptor {
    pub tile_id: String,
    pub manifest_cid: String,
    pub name: String,
    /// Where the tile came from, in the pin list's shape (`kind`, `label` or
    /// `uri`, `handle_hint`). The app renders it; absent from older journals.
    pub origin: Option<Value>,
    pub resources: Vec<Resource>,
}

impl Descriptor {
    /// The sum of every resource's declared size.
    pub fn total_size(&self) -> u64 {
        self.resources.iter().map(|r| r.size).sum()
    }
}

/// Read a descriptor for `tile_id`. `Err` carries a short token for the log.
pub fn parse(tile_id: &str, body: &[u8]) -> Result<Descriptor, &'static str> {
    let value: Value = serde_json::from_slice(body).map_err(|_| "descriptor_json")?;
    let text = |v: &Value, key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    if text(&value, "tile_id").as_deref() != Some(tile_id) {
        return Err("descriptor_tile_id");
    }
    let manifest_cid = text(&value, "manifest_cid").ok_or("descriptor_manifest")?;
    let name = text(&value, "name").unwrap_or_default();
    let list = value
        .get("resources")
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty())
        .ok_or("descriptor_resources")?;
    let mut resources = Vec::with_capacity(list.len());
    for item in list {
        let path = text(item, "path").ok_or("resource_path")?;
        let cid = text(item, "cid").ok_or("resource_cid")?;
        let content_type = text(item, "content_type").ok_or("resource_content_type")?;
        let size = item
            .get("size")
            .and_then(Value::as_u64)
            .ok_or("resource_size")?;
        let mut extra_csp = None;
        if let Some(headers) = item.get("headers") {
            let headers = headers.as_object().ok_or("resource_headers")?;
            for (name, value) in headers {
                let value = value.as_str().ok_or("resource_headers")?;
                match name.as_str() {
                    "content-security-policy" => extra_csp = Some(value.to_owned()),
                    known if IGNORED_HEADERS.contains(&known) => {}
                    _ => return Err("resource_header_unsupported"),
                }
            }
        }
        resources.push(Resource {
            path,
            cid,
            size,
            content_type,
            extra_csp,
        });
    }
    Ok(Descriptor {
        tile_id: tile_id.to_owned(),
        manifest_cid,
        name,
        origin: value.get("origin").filter(|o| o.is_object()).cloned(),
        resources,
    })
}

/// The longest a caption part (a tile's name or origin) runs, in characters.
pub const CAPTION_PART_MAX_CHARS: usize = 48;

/// A tile-supplied name or origin label made safe for the window caption:
/// control, format and invisible characters removed (so it can't reorder,
/// hide or spoof the rest of the caption), the caption's own `·` separator and
/// its lookalikes removed, whitespace collapsed, and the length capped with `…`.
pub fn caption_part(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| !c.is_control() && !invisible(c) && !dot_like(c))
        .collect();
    let words: Vec<&str> = cleaned.split(' ').filter(|w| !w.is_empty()).collect();
    let joined = words.join(" ");
    if joined.chars().count() <= CAPTION_PART_MAX_CHARS {
        return joined;
    }
    let mut cut: String = joined.chars().take(CAPTION_PART_MAX_CHARS - 1).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}

/// Format characters (Unicode category Cf), variation selectors and the
/// characters that draw as nothing: each can hide or reorder text unseen.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061C}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Characters that read as the caption's own `·` separator.
fn dot_like(c: char) -> bool {
    matches!(
        c,
        '\u{00B7}'
            | '\u{0387}'
            | '\u{16EB}'
            | '\u{2022}'
            | '\u{2024}'
            | '\u{2027}'
            | '\u{2219}'
            | '\u{22C5}'
            | '\u{2981}'
            | '\u{25CF}'
            | '\u{2E30}'
            | '\u{2E31}'
            | '\u{2E33}'
            | '\u{30FB}'
            | '\u{FF65}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "tl_0123456789abcdef01234567";

    fn body(headers: Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "tile_id": ID, "manifest_cid": "bafyman", "manifest_url": "/app/tiles/api/manifests/bafyman",
            "name": "probe", "origin": {"kind": "agent", "label": "sol"}, "short_name": null, "sizing": null, "icons": [], "has_wasm_asset": false,
            "resources": [
                {"path": "/index.html", "cid": "bafyhtml", "size": 120, "content_type": "text/html; charset=utf-8", "headers": headers},
                {"path": "/app.js", "cid": "bafyjs", "size": 40, "content_type": "text/javascript"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn a_descriptor_reads_paths_types_and_sizes_from_its_resource_list() {
        let d = parse(ID, &body(json!({}))).unwrap();
        assert_eq!(d.manifest_cid, "bafyman");
        assert_eq!(d.name, "probe");
        assert_eq!(d.origin, Some(json!({"kind": "agent", "label": "sol"})));
        assert_eq!(d.resources.len(), 2);
        assert_eq!(d.resources[0].content_type, "text/html; charset=utf-8");
        assert_eq!(d.resources[1].path, "/app.js");
        assert_eq!(d.total_size(), 160);
    }

    #[test]
    fn a_resource_csp_reaches_the_host_and_an_unknown_header_refuses() {
        let d = parse(
            ID,
            &body(json!({"content-security-policy": "img-src 'none'"})),
        )
        .unwrap();
        assert_eq!(d.resources[0].extra_csp.as_deref(), Some("img-src 'none'"));
        let d = parse(
            ID,
            &body(
                json!({"content-language": "en", "x-content-type-options": "nosniff",
                "permissions-policy": "camera=*", "content-type": "text/plain"}),
            ),
        )
        .unwrap();
        assert_eq!(d.resources[0].extra_csp, None);
        // The descriptor's own field wins over a header naming another type.
        assert_eq!(d.resources[0].content_type, "text/html; charset=utf-8");
        assert_eq!(
            parse(ID, &body(json!({"set-cookie": "a=b"}))),
            Err("resource_header_unsupported")
        );
        assert_eq!(
            parse(ID, &body(json!({"content-security-policy": 7}))),
            Err("resource_headers")
        );
    }

    #[test]
    fn a_descriptor_for_another_tile_or_without_resources_is_refused() {
        assert_eq!(
            parse("tl_ffffffffffffffffffffffff", &body(json!({}))),
            Err("descriptor_tile_id")
        );
        let empty =
            serde_json::to_vec(&json!({"tile_id": ID, "manifest_cid": "m", "resources": []}))
                .unwrap();
        assert_eq!(parse(ID, &empty), Err("descriptor_resources"));
        assert_eq!(parse(ID, b"nope"), Err("descriptor_json"));
    }

    #[test]
    fn a_caption_part_cannot_reorder_spoof_or_overrun_the_caption() {
        assert_eq!(caption_part("weather"), "weather");
        assert_eq!(caption_part("  two\n\tlines  "), "two lines");
        // Direction overrides, isolates, zero-width and control characters go.
        assert_eq!(
            caption_part("a\u{202E}gpj.exe\u{2066}b\u{200B}c\u{0007}"),
            "agpj.exebc"
        );
        // The caption's own separator can't be forged inside a part.
        assert_eq!(caption_part("tile · from sol"), "tile from sol");
        let long = "x".repeat(200);
        let capped = caption_part(&long);
        assert_eq!(capped.chars().count(), CAPTION_PART_MAX_CHARS);
        assert!(capped.ends_with('…'));
        assert_eq!(caption_part("\u{202E}\u{200F}"), "");
        // Lookalikes of the separator and characters that draw as nothing.
        for dot in [
            '\u{0387}', '\u{2219}', '\u{22C5}', '\u{2027}', '\u{FF65}', '\u{16EB}', '\u{2E31}',
        ] {
            assert_eq!(caption_part(&format!("a {dot} b")), "a b");
        }
        for hidden in [
            '\u{00AD}',
            '\u{180E}',
            '\u{FE0F}',
            '\u{E0041}',
            '\u{FFF9}',
            '\u{034F}',
            '\u{115F}',
            '\u{1160}',
            '\u{3164}',
            '\u{FFA0}',
            '\u{2064}',
        ] {
            assert_eq!(caption_part(&format!("a{hidden}b")), "ab");
        }
        // Ordinary text from other scripts stays.
        assert_eq!(caption_part("café 天気"), "café 天気");
    }
}
