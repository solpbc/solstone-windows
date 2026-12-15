// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! WinRT tag and group are 16 characters. The launch URI carries the notice
//! id and the group digest, never the pairing binding.

use sha2::{Digest, Sha256};
use solstone_notice_presentation::protocol::valid_notice_id;

const HEX: &[u8; 16] = b"0123456789abcdef";

fn hex_n(digest: &[u8], bytes: usize) -> String {
    let mut out = String::with_capacity(bytes * 2);
    for byte in digest.iter().take(bytes) {
        out.push(char::from(HEX[(byte >> 4) as usize]));
        out.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    out
}

/// SHA-256 hex digest of a pairing binding, used on disk instead of the raw binding.
pub fn binding_hash(binding: &str) -> String {
    hex_n(&Sha256::digest(binding.as_bytes()), 32)
}

/// First 16 hex characters of SHA-256 over the pairing binding, a 0 byte, and
/// the generation.
pub fn group_digest(binding: &str, generation: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(binding.as_bytes());
    hasher.update([0]);
    hasher.update(generation.as_bytes());
    hex_n(&hasher.finalize(), 8)
}

/// First 16 hex characters of SHA-256 over the notice id.
pub fn tag_for(id: &str) -> String {
    hex_n(&Sha256::digest(id.as_bytes()), 8)
}

/// 32 lowercase hex characters. Callers pass a changing salt so each tap is new.
pub fn intent_from(salt: &[u8]) -> String {
    hex_n(&Sha256::digest(salt), 16)
}

pub fn launch_uri(id: &str, digest: &str) -> String {
    format!("solstone://notice/v1/{id}?s={digest}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRef {
    pub id: String,
    pub digest: String,
}

/// `solstone://notice/v1/<32 lowercase hex>?s=<16 lowercase hex>` and nothing else.
pub fn parse_launch(url: &str) -> Option<LaunchRef> {
    const PREFIX: &str = "solstone://notice/v1/";
    let rest = url.strip_prefix(PREFIX)?;
    if rest.contains('#') || rest.contains('@') {
        return None;
    }
    let (id, query) = rest.split_once('?')?;
    if !valid_notice_id(id) {
        return None;
    }
    let digest = query.strip_prefix("s=")?;
    if query.contains('&') || !is_hex16(digest) {
        return None;
    }
    Some(LaunchRef {
        id: id.to_owned(),
        digest: digest.to_owned(),
    })
}

/// The stored pending pair, accepted only when it is a valid launch.
pub fn pending_pair(id: &str, digest: &str) -> Option<(String, String)> {
    let parsed = parse_launch(&launch_uri(id, digest))?;
    Some((parsed.id, parsed.digest))
}

fn is_hex16(value: &str) -> bool {
    value.len() == 16
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_and_launch_uri_omit_binding_and_reject_malformed_shapes() {
        let binding = "client-cert-sha256-value";
        let digest = group_digest(binding, "gen&1");
        assert_eq!(digest.len(), 16);
        assert_ne!(group_digest(binding, "other"), digest);
        let id = "0123456789abcdef0123456789abcdef";
        let uri = launch_uri(id, &digest);
        assert!(!uri.contains(binding));
        assert_eq!(
            parse_launch(&uri),
            Some(LaunchRef {
                id: id.to_owned(),
                digest: digest.clone(),
            })
        );
        assert_eq!(pending_pair(id, &digest), Some((id.to_owned(), digest)));

        let d = "0123456789abcdef";
        for bad in [
            format!("solstone://notice/v1/{id}?p={d}"),
            format!("solstone://notice/v1/{id}?s={d}&x=1"),
            format!("solstone://notice/v1/{id}?s={d}#frag"),
            format!("solstone://notice/v1/{id}"),
            format!("Solstone://notice/v1/{id}?s={d}"),
            format!("solstone://notice/v1/{}?s={d}", id.to_uppercase()),
            format!("https://notice/v1/{id}?s={d}"),
            format!("solstone://notice/v2/{id}?s={d}"),
        ] {
            assert!(parse_launch(&bad).is_none(), "{bad}");
        }
        assert!(pending_pair(&id.to_uppercase(), d).is_none());
        assert!(pending_pair(id, "short").is_none());
        assert!(pending_pair("", "").is_none());
    }
}
