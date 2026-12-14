// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! WinRT tag and group are 16 characters. The launch URI carries the notice
//! id and the group digest, never the pairing binding.

use sha2::{Digest, Sha256};

const HEX: &[u8; 16] = b"0123456789abcdef";

fn hex16(digest: &[u8]) -> String {
    let mut out = String::with_capacity(16);
    for byte in digest.iter().take(8) {
        out.push(char::from(HEX[(byte >> 4) as usize]));
        out.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    out
}

/// First 16 hex characters of SHA-256 over the pairing binding, a 0 byte, and
/// the generation.
pub fn group_digest(binding: &str, generation: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(binding.as_bytes());
    hasher.update([0]);
    hasher.update(generation.as_bytes());
    hex16(&hasher.finalize())
}

/// First 16 hex characters of SHA-256 over the notice id.
pub fn tag_for(id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hex16(&hasher.finalize())
}

/// 32 lowercase hex characters. Callers pass a changing salt so each tap is new.
pub fn intent_from(salt: &[u8]) -> String {
    let digest = Sha256::digest(salt);
    let mut out = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        out.push(char::from(HEX[(byte >> 4) as usize]));
        out.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    out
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
    if !is_hex(id, 32) {
        return None;
    }
    let digest = query.strip_prefix("s=")?;
    if query.contains('&') || !is_hex(digest, 16) {
        return None;
    }
    Some(LaunchRef {
        id: id.to_owned(),
        digest: digest.to_owned(),
    })
}

pub(crate) fn is_notice_id(value: &str) -> bool {
    is_hex(value, 32)
}

/// The stored pending pair, accepted only when it is a valid launch.
pub fn pending_pair(id: &str, digest: &str) -> Option<(String, String)> {
    let parsed = parse_launch(&launch_uri(id, digest))?;
    Some((parsed.id, parsed.digest))
}

fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_is_sixteen_hex_and_omits_the_binding_from_the_launch() {
        let binding = "client-cert-sha256-value";
        let generation = "gen&1";
        let digest = group_digest(binding, generation);
        assert_eq!(digest.len(), 16);
        assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
        let mut hasher = Sha256::new();
        hasher.update(binding.as_bytes());
        hasher.update([0]);
        hasher.update(generation.as_bytes());
        assert_eq!(digest, hex16(&hasher.finalize()));
        assert_ne!(group_digest(binding, "other"), digest);
        let id = "0123456789abcdef0123456789abcdef";
        let uri = launch_uri(id, &digest);
        assert!(!uri.contains(binding));
        assert!(!uri.contains("client_cert_sha256"));
        assert_eq!(
            parse_launch(&uri),
            Some(LaunchRef {
                id: id.to_owned(),
                digest,
            })
        );
    }

    #[test]
    fn parser_rejects_every_other_shape() {
        let id = "0123456789abcdef0123456789abcdef";
        let digest = "0123456789abcdef";
        let ok = format!("solstone://notice/v1/{id}?s={digest}");
        assert!(parse_launch(&ok).is_some());
        for bad in [
            format!("solstone://notice/v1/{id}?p={digest}"),
            format!("solstone://notice/v1/{id}?s={digest}&x=1"),
            format!("solstone://notice/v1/{id}?s={digest}#frag"),
            format!("solstone://notice/v1/{id}"),
            format!("Solstone://notice/v1/{id}?s={digest}"),
            format!("solstone://notice/v1/{}?s={digest}", id.to_uppercase()),
            format!("https://notice/v1/{id}?s={digest}"),
            format!("solstone://notice/v2/{id}?s={digest}"),
            format!("solstone://pair#{id}"),
        ] {
            assert!(parse_launch(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_pending_pair_accepts_only_the_launch_shape() {
        let id = "0123456789abcdef0123456789abcdef";
        let digest = "0123456789abcdef";
        assert_eq!(
            pending_pair(id, digest),
            Some((id.to_owned(), digest.to_owned()))
        );
        assert!(pending_pair(&id.to_uppercase(), digest).is_none());
        assert!(pending_pair(id, &digest.to_uppercase()).is_none());
        assert!(pending_pair(id, "0123456789abcde").is_none());
        assert!(pending_pair(id, "0123456789abcdef0").is_none());
        assert!(pending_pair("short", digest).is_none());
        assert!(pending_pair(&format!("{id} "), digest).is_none());
        assert!(pending_pair(id, &format!("{digest}&x=1")).is_none());
        assert!(pending_pair("", "").is_none());
    }
}
