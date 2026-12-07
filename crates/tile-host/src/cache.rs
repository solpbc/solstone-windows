// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Tile manifests and resources kept on this device by CID, so a tile opens
//! without fetching bytes it already has. Every entry is checked against its
//! CID before it is written and again when it is read; an entry that no longer
//! matches is removed and fetched again. The total is capped, oldest first.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::package::verify_cid_v1;

/// The cap the app uses: room for two full packages.
pub const DEFAULT_CAP_BYTES: u64 = 64 * 1024 * 1024;

pub struct Cache {
    root: PathBuf,
    cap: u64,
}

/// A CID usable as a file name: base32 lowercase, as the journal writes it.
fn file_name(cid: &str) -> Option<&str> {
    (cid.len() >= 10
        && cid.len() <= 128
        && cid.starts_with('b')
        && cid.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')))
    .then_some(cid)
}

impl Cache {
    pub fn new(root: PathBuf, cap: u64) -> Self {
        Self { root, cap }
    }

    fn path(&self, cid: &str) -> Option<PathBuf> {
        file_name(cid).map(|name| self.root.join(name))
    }

    /// The bytes for `cid`, if held and still matching. `drisl` admits the
    /// DRISL codec (manifests); resources are raw.
    pub fn get(&self, cid: &str, drisl: bool) -> Option<Vec<u8>> {
        let path = self.path(cid)?;
        let bytes = fs::read(&path).ok()?;
        if !verify_cid_v1(cid, &bytes, drisl) {
            let _ = fs::remove_file(&path);
            return None;
        }
        // Mark it used, so eviction takes what has gone unused longest.
        if let Ok(file) = fs::File::options().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    /// Keep `bytes` for `cid`. Bytes that don't match their CID are never
    /// written. Returns whether the entry was kept.
    pub fn put(&self, cid: &str, bytes: &[u8], drisl: bool) -> bool {
        let Some(path) = self.path(cid) else {
            return false;
        };
        if bytes.len() as u64 > self.cap || !verify_cid_v1(cid, bytes, drisl) {
            return false;
        }
        if fs::create_dir_all(&self.root).is_err() {
            return false;
        }
        let partial = self.root.join(format!("{cid}.partial"));
        if fs::write(&partial, bytes).is_err() || fs::rename(&partial, &path).is_err() {
            let _ = fs::remove_file(&partial);
            return false;
        }
        self.evict(&path);
        true
    }

    /// Remove the oldest entries until the total fits the cap, never `keep`.
    fn evict(&self, keep: &Path) {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return;
        };
        let mut held: Vec<(SystemTime, u64, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                meta.is_file().then(|| {
                    (
                        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                        meta.len(),
                        entry.path(),
                    )
                })
            })
            .collect();
        let mut total: u64 = held.iter().map(|(_, len, _)| len).sum();
        held.sort_by_key(|(modified, _, _)| *modified);
        for (_, len, path) in held {
            if total <= self.cap {
                break;
            }
            if path == keep {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::compute_cid_v1;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tile-cache-test-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_held_entry_comes_back_without_a_fetch_and_a_tampered_one_is_dropped() {
        let root = scratch("tamper");
        let cache = Cache::new(root.clone(), DEFAULT_CAP_BYTES);
        let bytes = b"<!doctype html><p>probe</p>".to_vec();
        let cid = compute_cid_v1(0x55, &bytes);
        assert_eq!(cache.get(&cid, false), None);
        assert!(cache.put(&cid, &bytes, false));
        // Untampered: served as held.
        assert_eq!(cache.get(&cid, false), Some(bytes.clone()));
        // Tampered on disk: refused, removed, and so fetched again by the caller.
        fs::write(root.join(&cid), b"<p>changed</p>").unwrap();
        assert_eq!(cache.get(&cid, false), None);
        assert!(!root.join(&cid).exists());
        assert!(cache.put(&cid, &bytes, false));
        assert_eq!(cache.get(&cid, false), Some(bytes));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn bytes_that_do_not_match_their_cid_are_never_written() {
        let root = scratch("mismatch");
        let cache = Cache::new(root.clone(), DEFAULT_CAP_BYTES);
        let cid = compute_cid_v1(0x55, b"one");
        assert!(!cache.put(&cid, b"two", false));
        assert!(!root.join(&cid).exists());
        // A DRISL manifest CID is admitted only where asked for.
        let manifest = compute_cid_v1(0x71, b"manifest");
        assert!(!cache.put(&manifest, b"manifest", false));
        assert!(cache.put(&manifest, b"manifest", true));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_cid_that_is_not_a_plain_name_is_never_a_path() {
        let cache = Cache::new(scratch("names"), DEFAULT_CAP_BYTES);
        for bad in [
            "../bafy0000000000",
            "bafy/../../x",
            "BAFYUPPERCASE00",
            "bafy\\back0000",
            "short",
            "",
        ] {
            assert_eq!(cache.get(bad, true), None, "{bad}");
            assert!(!cache.put(bad, b"x", true), "{bad}");
        }
    }

    #[test]
    fn the_cap_removes_the_oldest_entries_first() {
        let root = scratch("cap");
        let cache = Cache::new(root.clone(), 250);
        let entries: Vec<(String, Vec<u8>)> = (0..3u8)
            .map(|n| {
                let bytes = vec![n; 100];
                (compute_cid_v1(0x55, &bytes), bytes)
            })
            .collect();
        for (cid, bytes) in &entries {
            assert!(cache.put(cid, bytes, false));
            // Distinct modified times on coarse file systems.
            let file = fs::File::options()
                .write(true)
                .open(root.join(cid))
                .unwrap();
            let age =
                SystemTime::now() - std::time::Duration::from_secs(10 * (3 - u64::from(bytes[0])));
            file.set_modified(age).unwrap();
        }
        // The third put pushed the total to 300: the oldest went.
        assert!(!root.join(&entries[0].0).exists());
        assert!(root.join(&entries[1].0).exists());
        assert!(root.join(&entries[2].0).exists());
        let _ = fs::remove_dir_all(root);
    }
}
