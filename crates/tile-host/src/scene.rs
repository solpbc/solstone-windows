// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One atomic cache for both packages and the dictionary. The app serializes
//! changes with pairing retirement. Only an attempt ticket can publish a reply.

use std::io::Write;

fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("new");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid scene")
}
fn digest(bytes: &[u8]) -> String {
    crate::package::sha256(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
use crate::{TilePackage, TilePackageInput};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

const MAX: usize = 512 * 1024;
const DAY: u64 = 86_400_000;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scene {
    #[default]
    Stars,
    Garden,
}

pub struct Bundle {
    stars: TilePackage,
    garden: TilePackage,
    pub words: Vec<String>,
}
impl Bundle {
    pub fn select(self, scene: Scene) -> (TilePackage, Vec<String>) {
        (
            match scene {
                Scene::Stars => self.stars,
                Scene::Garden => self.garden,
            },
            self.words,
        )
    }
}

struct Pin {
    size: usize,
    sha: &'static str,
    end: usize,
    root: &'static str,
    files: &'static [(&'static str, usize, usize, &'static str, &'static str)],
}

// Offsets and CIDs are fixed by the pinned CAR bytes. No manifest or
// response supplied by the server gets to select a path or a MIME type.
const STARS: Pin = Pin {
    size: 57981,
    sha: "5ae48a7311bd0ed2b7ad4ed96a34d693f980d6043e11a24968618a3715883c0d",
    end: 806,
    root: "bafyreieqba7dtlpebqb64taadn5qw62defzjkss4gid6oiyiv746lxa25q",
    files: &[
        (
            "/",
            844,
            420,
            "text/html; charset=utf-8",
            "bafkreif2mjimrbzm25cmtrifnrtq2nwfl33x6rswr76mzinnpcp2shprx4",
        ),
        (
            "/glow.js",
            1303,
            54524,
            "text/javascript; charset=utf-8",
            "bafkreiegblw2fcoqwmtjeeao4z77hgz2e7cddegsxedv7d6bfqrmd5bhdm",
        ),
        (
            "/icon.png",
            55865,
            1715,
            "image/png",
            "bafkreic7juobdbmno47jnuydfmqtmbl5dxc6d5merc6fopttdddnyd57d4",
        ),
        (
            "/style.css",
            57618,
            363,
            "text/css; charset=utf-8",
            "bafkreifdkj5oyijltqnjpxcoslb3z4k2r3lnd4gko74cnh4rth3tcd5tzi",
        ),
    ],
};
const GARDEN: Pin = Pin {
    size: 77970,
    sha: "702d5a5f7bd6a31a3c2da582d728149e05526330b12937d54718a04f40d6072b",
    end: 839,
    root: "bafyreichlgxqds2nfthutpsowyuvkiz4xaqouumsvqw3qvjhq7mxxdouhm",
    files: &[
        (
            "/",
            877,
            421,
            "text/html; charset=utf-8",
            "bafkreidqem5yp45zhhgzwaxaca2jrfpuubzbrmxyr6a2ymqmijwqpmulbi",
        ),
        (
            "/glow.js",
            1337,
            74477,
            "text/javascript; charset=utf-8",
            "bafkreietta5e7tbwmvyqttfggbngtc5f63i5rpw67qy24nkf6dzwje2ly4",
        ),
        (
            "/icon.png",
            75852,
            1717,
            "image/png",
            "bafkreicergs62bolenx4ghlczvwxfhrf5edb2jnisqpxwbe6s4bujhbzpq",
        ),
        (
            "/style.css",
            77607,
            363,
            "text/css; charset=utf-8",
            "bafkreifdkj5oyijltqnjpxcoslb3z4k2r3lnd4gko74cnh4rth3tcd5tzi",
        ),
    ],
};
impl Pin {
    fn verify(&self, encoded: &str) -> io::Result<TilePackage> {
        let bytes = STANDARD.decode(encoded).map_err(|_| invalid())?;
        if bytes.len() != self.size || digest(&bytes) != self.sha {
            return Err(invalid());
        }
        let inputs = self
            .files
            .iter()
            .map(|&(path, at, size, ty, cid)| TilePackageInput {
                path: path.into(),
                content_type: ty.into(),
                bytes: bytes[at..at + size].to_vec(),
                expected_cid: cid.into(),
                extra_csp: None,
            })
            .collect();
        TilePackage::from_verified_inputs(&bytes[2..self.end], self.root, inputs)
            .map_err(|_| invalid())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    v: u8,
    stars: String,
    garden: String,
    words: Vec<String>,
}

fn valid_words(words: &[String]) -> bool {
    let mut seen = HashSet::new();
    words.len() <= 256
        && words.iter().all(|s| {
            !s.is_empty()
                && s.trim() == s
                && s.encode_utf16().count() <= 48
                && !s.chars().any(char::is_control)
                && s.to_lowercase() == *s
                && seen.insert(s)
        })
}

fn verify(bytes: &[u8]) -> io::Result<Bundle> {
    if bytes.len() > MAX {
        return Err(invalid());
    }
    let wire: Wire = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if wire.v != 1 || !valid_words(&wire.words) {
        return Err(invalid());
    }
    Ok(Bundle {
        stars: STARS.verify(&wire.stars)?,
        garden: GARDEN.verify(&wire.garden)?,
        words: wire.words,
    })
}

pub fn capability(doc: &serde_json::Value) -> Option<bool> {
    let caps = doc.get("capabilities")?.as_array()?;
    caps.iter()
        .all(|v| v.is_string())
        .then(|| caps.iter().any(|v| v == "glow"))
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    binding: String,
    attempt: u64,
    success: Option<u64>,
    body: Option<String>,
    hash: String,
}

pub struct Ticket {
    binding: String,
    attempt: u64,
    generation: u64,
}
pub struct Cache {
    path: PathBuf,
    state: State,
    generation: u64,
}
impl Cache {
    pub fn open(root: &Path) -> io::Result<Self> {
        let path = root.join("bundle.json");
        fs::create_dir_all(root)?;
        let state = match fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => State::default(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            state,
            path,
            generation: 0,
        })
    }

    pub fn binding(&self) -> &str {
        &self.state.binding
    }

    pub fn load(&self, binding: &str) -> io::Result<Bundle> {
        if binding.is_empty() || self.state.binding != binding {
            return Err(invalid());
        }
        let body = self.state.body.as_ref().ok_or_else(invalid)?.as_bytes();
        if digest(body) != self.state.hash {
            return Err(invalid());
        }
        verify(body)
    }

    pub fn revoke(&mut self) -> io::Result<()> {
        self.generation += 1;
        self.state = State::default();
        atomic(&self.path, &serde_json::to_vec(&self.state)?)
    }

    /// Called only for a confirmed pairing with fresh positive capability.
    /// Persist the attempt first, even if the network subsequently fails.
    pub fn reserve(&mut self, binding: &str, now_ms: u64) -> io::Result<Option<Ticket>> {
        if binding.is_empty() {
            return Err(invalid());
        }
        if self.state.binding != binding {
            if !self.state.binding.is_empty() {
                self.revoke()?;
            }
            self.state.binding = binding.into();
        } else if now_ms.saturating_sub(self.state.attempt) < 15_000
            || self
                .state
                .success
                .is_some_and(|t| now_ms.saturating_sub(t) < DAY)
        {
            return Ok(None);
        }
        self.state.attempt = now_ms;
        self.generation += 1;
        atomic(&self.path, &serde_json::to_vec(&self.state)?)?;
        Ok(Some(Ticket {
            binding: binding.into(),
            attempt: now_ms,
            generation: self.generation,
        }))
    }

    pub fn publish(&mut self, ticket: Ticket, bytes: &[u8], now_ms: u64) -> io::Result<()> {
        if self.state.binding != ticket.binding
            || self.state.attempt != ticket.attempt
            || self.generation != ticket.generation
        {
            return Err(invalid());
        }
        verify(bytes)?;
        let next = State {
            binding: ticket.binding,
            attempt: ticket.attempt,
            success: Some(now_ms),
            body: Some(String::from_utf8(bytes.to_vec()).map_err(|_| invalid())?),
            hash: digest(bytes),
        };
        atomic(&self.path, &serde_json::to_vec(&next)?)?;
        self.state = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strict_status_and_list() {
        assert_eq!(capability(&json!({"capabilities":["glow"]})), Some(true));
        assert_eq!(capability(&json!({"capabilities":[]})), Some(false));
        assert_eq!(capability(&json!({"capabilities":[1,"glow"]})), None);
        assert_eq!(capability(&json!({})), None);
        assert!(valid_words(&[]));
        assert!(valid_words(&["larkspur".into()]));
        for word in ["ABC", " a", "a\n", "", &"🌱".repeat(25)] {
            assert!(!valid_words(&[word.into()]));
        }
        assert!(!valid_words(&["b".into(), "b".into()]));
        assert!(verify(&vec![0; MAX + 1]).is_err());
    }

    #[test]
    fn reserve_on_disk_and_fence_old_results() {
        let d = tempfile::tempdir().unwrap();
        let mut c = Cache::open(d.path()).unwrap();
        let t = c.reserve("one", 100).unwrap().unwrap();
        c = Cache::open(d.path()).unwrap();
        assert!(c.reserve("one", 15_099).unwrap().is_none());
        assert!(c.reserve("one", 15_100).unwrap().is_some());
        c.revoke().unwrap();
        assert!(c.reserve("two", 100).unwrap().is_some());
        assert!(c.publish(t, b"{}", 101).is_err());
    }

    #[test]
    #[ignore = "requires both published .glow files in GLOW_BASES"]
    fn published_bases() {
        let bases = PathBuf::from(std::env::var_os("GLOW_BASES").unwrap());
        let read = |name: &str| STANDARD.encode(fs::read(bases.join(name)).unwrap());
        let mut doc = json!({"v":1,"stars":read("stars.glow"),"garden":read("garden.glow"),"words":["larkspur"]});
        let d = tempfile::tempdir().unwrap();
        let mut c = Cache::open(d.path()).unwrap();
        assert!(c.load("").is_err());
        assert!(c.load("one").is_err());
        let t = c.reserve("one", 1).unwrap().unwrap();
        assert!(c.load("one").is_err());
        c.publish(t, &serde_json::to_vec(&doc).unwrap(), 1).unwrap();
        c = Cache::open(d.path()).unwrap();
        assert!(c.reserve("one", DAY).unwrap().is_none());
        let original = doc["garden"].clone();
        doc["garden"] = doc["stars"].clone();
        let t = c.reserve("one", DAY + 1).unwrap().unwrap();
        assert!(c
            .publish(t, &serde_json::to_vec(&doc).unwrap(), DAY + 1)
            .is_err());
        c = Cache::open(d.path()).unwrap();
        assert_eq!(c.load("one").unwrap().words, ["larkspur"]);
        assert!(c.load("two").is_err());
        doc["garden"] = original;
        doc["words"] = json!([]);
        assert!(c.reserve("one", DAY + 15_000).unwrap().is_none());
        let t = c.reserve("one", DAY + 15_001).unwrap().unwrap();
        c.publish(t, &serde_json::to_vec(&doc).unwrap(), DAY + 15_001)
            .unwrap();
        assert!(c.load("one").unwrap().words.is_empty());
        c.state.body.as_mut().unwrap().pop();
        assert!(c.load("one").is_err());
    }
}
