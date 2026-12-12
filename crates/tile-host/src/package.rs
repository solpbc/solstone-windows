// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Verified in-memory DASL Web Tile package container for Windows.
//! Pure-Rust FIPS 180-4 SHA-256 + RFC 4648 base32/base64 (zero extra crate deps).

use std::collections::BTreeMap;

pub const MAX_RESOURCE_COUNT: usize = 256;
pub const MAX_RESOURCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
pub const WELL_KNOWN_PREFIX: &str = "/.well-known/web-tiles/";
pub const DATA_MODULE_PATH: &str = "/.well-known/web-tiles/data.js";
pub const SOLSTONE_MODULE_PATH: &str = "/.well-known/web-tiles/solstone.js";
pub const SOLSTONE_MODULE_SOURCE: &str =
    "export const proto = 'solstone.journal.tile'\nexport const v = 1\n";
pub const PIN_STORE_MODULE_PATH: &str = "/.well-known/web-tiles/pin-store.js";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileResource {
    pub path: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub cid: String,
    pub extra_csp: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TilePackageInput {
    pub path: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub expected_cid: String,
    pub extra_csp: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TilePackage {
    manifest_cid: String,
    resources: BTreeMap<String, TileResource>,
}

impl TilePackage {
    pub fn from_verified_inputs(
        manifest_bytes: &[u8],
        expected_manifest_cid: &str,
        inputs: Vec<TilePackageInput>,
    ) -> Result<Self, String> {
        if !verify_cid_v1(expected_manifest_cid, manifest_bytes, true) {
            return Err("bad_manifest_cid: manifest CID mismatch".to_owned());
        }
        if inputs.is_empty() || inputs.len() > MAX_RESOURCE_COUNT {
            return Err(format!("resource_limit: count={}", inputs.len()));
        }
        let mut total: usize = 0;
        let mut resources = BTreeMap::new();
        for inp in inputs {
            validate_path(&inp.path)?;
            let ct = validate_content_type(&inp.content_type)?;
            let extra = validate_extra_csp(inp.extra_csp.as_deref())?;
            if inp.bytes.len() > MAX_RESOURCE_BYTES {
                return Err(format!("resource_too_large: {}", inp.path));
            }
            total = total
                .checked_add(inp.bytes.len())
                .ok_or_else(|| "package_too_large".to_owned())?;
            if total > MAX_TOTAL_BYTES {
                return Err(format!("package_too_large: total={total}"));
            }
            if !verify_cid_v1(&inp.expected_cid, &inp.bytes, false) {
                return Err(format!("bad_blob_cid: {}", inp.path));
            }
            if resources.contains_key(&inp.path) {
                return Err(format!("duplicate_path: {}", inp.path));
            }
            resources.insert(
                inp.path.clone(),
                TileResource {
                    path: inp.path,
                    content_type: ct,
                    bytes: inp.bytes,
                    cid: inp.expected_cid,
                    extra_csp: extra,
                },
            );
        }
        if !resources.contains_key("/") {
            return Err("missing_root: missing '/' resource".to_owned());
        }
        Ok(Self {
            manifest_cid: expected_manifest_cid.to_owned(),
            resources,
        })
    }

    pub fn manifest_cid(&self) -> &str {
        &self.manifest_cid
    }

    pub fn get(&self, path: &str) -> Option<&TileResource> {
        self.resources.get(path)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResourceDecision<'a> {
    Forbidden {
        miss_log: Option<String>,
    },
    DataModule,
    SolstoneModule {
        bytes: &'static [u8],
        content_type: &'static str,
    },
    PinStoreModule,
    PackageAsset(&'a TileResource),
    NotFound {
        miss_path: String,
    },
}

pub fn resolve_request<'a>(
    closed: bool,
    authorized: bool,
    method: &str,
    uri: &str,
    origin: &str,
    pkg: &'a TilePackage,
) -> ResourceDecision<'a> {
    if closed || !authorized {
        return ResourceDecision::Forbidden { miss_log: None };
    }
    let prefix = format!("{origin}/");
    if !method.eq_ignore_ascii_case("GET") || !uri.starts_with(&prefix) {
        return ResourceDecision::Forbidden {
            miss_log: Some(format!("{method} {uri}")),
        };
    }
    let rest = &uri[origin.len()..];
    let no_frag = rest.split('#').next().unwrap_or("/");
    if no_frag.contains('?') {
        return ResourceDecision::Forbidden {
            miss_log: Some(format!("QUERY {uri}")),
        };
    }
    let path = if no_frag.is_empty() { "/" } else { no_frag };
    if path == DATA_MODULE_PATH {
        ResourceDecision::DataModule
    } else if path == SOLSTONE_MODULE_PATH {
        ResourceDecision::SolstoneModule {
            bytes: SOLSTONE_MODULE_SOURCE.as_bytes(),
            content_type: "text/javascript; charset=utf-8",
        }
    } else if path == PIN_STORE_MODULE_PATH {
        ResourceDecision::PinStoreModule
    } else if let Some(res) = pkg.get(path) {
        ResourceDecision::PackageAsset(res)
    } else {
        ResourceDecision::NotFound {
            miss_path: path.to_owned(),
        }
    }
}

pub fn validate_path(path: &str) -> Result<(), String> {
    if !path.starts_with('/') || path.len() > 512 {
        return Err(format!("invalid_path: {path}"));
    }
    if path
        .bytes()
        .any(|b| b == 0 || b == b'\\' || b == b'?' || b == b'#' || b < 0x20 || b == 0x7f)
    {
        return Err(format!("invalid_path: {path}"));
    }
    if path.contains("//") || path.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err(format!("invalid_path: {path}"));
    }
    if path.to_ascii_lowercase().starts_with(WELL_KNOWN_PREFIX) {
        return Err(format!("reserved_well_known: {path}"));
    }
    Ok(())
}

pub fn validate_content_type(ct: &str) -> Result<String, String> {
    let t = ct.trim();
    if t.is_empty() || t.len() > 160 || t.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(format!("invalid_mime: {ct}"));
    }
    let main = t.split(';').next().unwrap_or("").trim();
    let Some((ty, sub)) = main.split_once('/') else {
        return Err(format!("invalid_mime: {ct}"));
    };
    let ok_tok = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_alphanumeric()
                    || matches!(
                        b,
                        b'!' | b'#' | b'$' | b'&' | b'^' | b'_' | b'.' | b'+' | b'-'
                    )
            })
    };
    if !ok_tok(ty) || !ok_tok(sub) {
        return Err(format!("invalid_mime: {ct}"));
    }
    Ok(t.to_owned())
}

pub fn validate_extra_csp(csp: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = csp else { return Ok(None) };
    if raw.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err("bad_csp: control char".to_owned());
    }
    let lower = raw.to_ascii_lowercase();
    for tok in ["report-uri", "report-to"] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(tok) {
            let abs = start + pos;
            let before_ok =
                abs == 0 || matches!(lower.as_bytes()[abs - 1], b';' | b',' | b' ' | b'\t');
            let end = abs + tok.len();
            let after_ok = end == lower.len()
                || matches!(lower.as_bytes()[end], b';' | b':' | b' ' | b'\t' | b',');
            if before_ok && after_ok {
                return Err(format!("forbidden_csp_reporting: {tok}"));
            }
            start = end;
        }
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}

pub fn compute_cid_v1(codec: u8, data: &[u8]) -> String {
    assert!(codec == 0x55 || codec == 0x71, "unsupported multicodec");
    let digest = sha256(data);
    let mut raw = [0u8; 36];
    raw[0] = 0x01;
    raw[1] = codec;
    raw[2] = 0x12;
    raw[3] = 0x20;
    raw[4..].copy_from_slice(&digest);
    format!("b{}", base32_lower_nopad(&raw))
}

pub fn verify_cid_v1(expected: &str, data: &[u8], allow_drisl: bool) -> bool {
    if !expected.starts_with('b') || expected.len() < 10 {
        return false;
    }
    if expected == compute_cid_v1(0x55, data) {
        return true;
    }
    allow_drisl && expected == compute_cid_v1(0x71, data)
}

fn base32_lower_nopad(bytes: &[u8]) -> String {
    const ALPHA: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHA[((buf >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHA[((buf << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() || b == b'=' {
            continue;
        }
        let val: u32 = match b {
            b'A'..=b'Z' => u32::from(b - b'A'),
            b'a'..=b'z' => u32::from(b - b'a' + 26),
            b'0'..=b'9' => u32::from(b - b'0' + 52),
            b'+' => 62,
            b'/' => 63,
            _ => return Err(format!("invalid base64 byte {b}")),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn sha256(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(msg.len() + 72);
    padded.extend_from_slice(msg);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}
