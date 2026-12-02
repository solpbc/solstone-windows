// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One confirmed Windows share item per pipe. No sender-supplied name is used as
//! a filesystem destination. A ready directory has the normal import store layout.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use crate::import_store::{self, valid_id, Item, Store};

const READY: &str = "windows-share";
const MAGIC: &[u8; 4] = b"SWS1";
const CAPTIONED_MAGIC: &[u8; 4] = b"SWS2";
// Leave room for JSON escaping and framing in the journal's 64 KiB upload control.
const MAX_CAPTION_BYTES: usize = 8192;

/// Report local acceptance only after the finished item is published. The lock
/// also distinguishes the previous writer's abandoned staging from a live copy.
pub fn receive(
    root: &Path,
    mut input: impl Read,
    now: u64,
    convert: impl FnOnce(&[u8]) -> Result<Vec<u8>, ()>,
) -> io::Result<()> {
    let mut header = [0; 14];
    input.read_exact(&mut header)?;
    if &header[..4] != MAGIC && &header[..4] != CAPTIONED_MAGIC {
        return Err(invalid());
    }
    let len = u16::from_le_bytes([header[4], header[5]]) as usize;
    let size = u64::from_le_bytes(header[6..].try_into().unwrap());
    if !(1..=1020).contains(&len) || size > crate::import_client::MAX_IMPORT_FILE_BYTES {
        return Err(invalid());
    }
    let caption_length = if &header[..4] == CAPTIONED_MAGIC {
        let mut length = [0; 4];
        input.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        if !(1..=MAX_CAPTION_BYTES).contains(&length) {
            return Err(invalid());
        }
        length
    } else {
        0
    };
    let mut encoded = vec![0; len];
    input.read_exact(&mut encoded)?;
    let name = std::str::from_utf8(&encoded).map_err(|_| invalid())?;
    if name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return Err(invalid());
    }

    let caption = if caption_length > 0 {
        let mut bytes = vec![0; caption_length];
        input.read_exact(&mut bytes)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid())?.trim();
        if text.is_empty() {
            return Err(invalid());
        }
        Some(import_store::IntakeContext::Caption(text.to_string()))
    } else {
        None
    };

    let ready = root.join(READY);
    fs::create_dir_all(&ready)?;
    let lock = writer_lock(&ready)?;
    lock.lock()?;
    remove_abandoned(&ready)?;
    let framed = Frame {
        reader: input,
        remaining: size,
        finished: false,
    };
    let mut framed = framed;
    // Independent commit byte means a provider that fails after its last data
    // block still cannot publish a truncated or abandoned transfer.
    if size == 0 {
        framed.finish()?;
    }
    import_store::stage_reader(
        &ready,
        Path::new(name),
        import_store::new_id()?,
        now,
        caption,
        (&mut framed, size),
        convert,
    )
    .map_err(|e| io::Error::other(e.reason))?;
    Ok(())
}

fn writer_lock(ready: &Path) -> io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(ready.join("writer.lock"))
}

fn remove_abandoned(ready: &Path) -> io::Result<()> {
    for entry in fs::read_dir(ready)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(".staging-"))
                .is_some_and(valid_id)
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

struct Frame<R> {
    reader: R,
    remaining: u64,
    finished: bool,
}

impl<R: Read> Frame<R> {
    fn finish(&mut self) -> io::Result<()> {
        let mut commit = [0; 1];
        self.reader.read_exact(&mut commit)?;
        if commit != [1] || self.reader.read(&mut commit)? != 0 {
            return Err(invalid());
        }
        self.finished = true;
        Ok(())
    }
}

impl<R: Read> Read for Frame<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.finished || out.is_empty() {
            return Ok(0);
        }
        let max = self.remaining.min(out.len() as u64) as usize;
        let n = self.reader.read(&mut out[..max])?;
        self.remaining -= n as u64;
        if self.remaining == 0 {
            self.finish()?;
        }
        Ok(n)
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid share item")
}

/// Only the running app admits items. A crash after rename is recovered by
/// Store::open. Polls and concurrent launches cannot replay a published ID.
pub fn admit(store: &mut Store) -> io::Result<Vec<(String, i64)>> {
    let ready = store.root().join(READY);
    let entries = match fs::read_dir(&ready) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    // A live transfer may take minutes. Never wait on its lock in the
    // normal import service, or remove its in-progress directory.
    let lock = writer_lock(&ready)?;
    if lock.try_lock().is_ok() {
        remove_abandoned(&ready)?;
    }
    drop(lock);
    let mut added = Vec::new();
    for entry in entries {
        match entry.and_then(|entry| admit_one(store, entry)) {
            Ok(Some(item)) => added.push(item),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(target: "import", kind = ?error.kind(), "shared item retained for retry")
            }
        }
    }
    Ok(added)
}

fn admit_one(store: &mut Store, entry: fs::DirEntry) -> io::Result<Option<(String, i64)>> {
    let name = entry.file_name();
    let Some(id) = name.to_str().filter(|id| valid_id(id)) else {
        return Ok(None);
    };
    if !entry.file_type()?.is_dir() {
        return Ok(None);
    }
    let item: Item = serde_json::from_reader(File::open(entry.path().join("item.json"))?)?;
    if item.id != id {
        return Err(invalid());
    }
    fs::rename(entry.path(), store.root().join(id))?;
    let counted = (item.id.clone(), item.added as i64);
    store.items.insert(item.id.clone(), item);
    Ok(Some(counted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn frame(name: &str, data: &[u8]) -> Vec<u8> {
        let mut frame = MAGIC.to_vec();
        frame.extend_from_slice(&(name.len() as u16).to_le_bytes());
        frame.extend_from_slice(&(data.len() as u64).to_le_bytes());
        frame.extend_from_slice(name.as_bytes());
        frame.extend_from_slice(data);
        frame.push(1);
        frame
    }

    fn save(root: &Path, frame: &[u8]) -> io::Result<()> {
        receive(root, frame, 1770000000, |_| panic!("unexpected conversion"))
    }

    fn captioned(name: &str, caption: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut encoded = frame(name, payload);
        encoded[..4].copy_from_slice(CAPTIONED_MAGIC);
        encoded.splice(14..14, (caption.len() as u32).to_le_bytes());
        let after_name = 18 + name.len();
        encoded.splice(after_name..after_name, caption.iter().copied());
        encoded
    }

    #[test]
    fn captioned_file_keeps_one_item_with_context_across_restart() {
        let root = tempdir().unwrap();
        let caption = "café 多行\nsecond line";
        save(
            root.path(),
            &captioned("photo.jpg", caption.as_bytes(), b"original"),
        )
        .unwrap();
        let mut store = Store::open(root.path().to_owned()).unwrap();
        let added = admit(&mut store).unwrap();
        assert_eq!(added.len(), 1);
        let reopened = Store::open(root.path().to_owned()).unwrap();
        let item = &reopened.items[&added[0].0];
        assert_eq!(item.caption.as_deref(), Some(caption));
        assert_eq!(fs::read(reopened.payload(&item.id)).unwrap(), b"original");
    }

    #[test]
    fn malformed_caption_never_publishes_a_file_without_its_context() {
        let root = tempdir().unwrap();
        let mut truncated = captioned("f.pdf", b"why", b"payload");
        truncated.pop();
        for bytes in [
            captioned("f.pdf", b"", b"x"),
            captioned("f.pdf", b"  ", b"x"),
            captioned("f.pdf", &[0xff], b"x"),
            captioned("f.pdf", &vec![b'x'; MAX_CAPTION_BYTES + 1], b"x"),
            truncated,
        ] {
            assert!(save(root.path(), &bytes).is_err());
        }
        let mut store = Store::open(root.path().to_owned()).unwrap();
        assert!(admit(&mut store).unwrap().is_empty());
    }

    #[test]
    fn incomplete_or_invalid_transfers_publish_nothing() {
        let root = tempdir().unwrap();
        let valid = frame("ok.txt", b"share");
        for end in 0..valid.len() {
            assert!(save(root.path(), &valid[..end]).is_err());
        }
        for bad in ["../bad.txt", "bad:alternate", "", "dir\\bad", "trailing."] {
            assert!(save(root.path(), &frame(bad, b"x")).is_err());
        }
        let mut extra = valid.clone();
        extra.push(0);
        assert!(save(root.path(), &extra).is_err());
        let mut huge = valid;
        huge[6..14].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(save(root.path(), &huge).is_err());
        let mut store = Store::open(root.path().to_owned()).unwrap();
        assert!(admit(&mut store).unwrap().is_empty());
        assert!(store.items.is_empty());
    }

    #[test]
    fn restart_reclaims_interrupted_copy_and_leaves_live_copy_alone() {
        let root = tempdir().unwrap();
        let ready = root.path().join(READY);
        let partial = ready.join(format!(".staging-{}", "a".repeat(64)));
        fs::create_dir_all(&partial).unwrap();
        let writing = writer_lock(&ready).unwrap();
        writing.lock().unwrap();
        let mut store = Store::open(root.path().to_owned()).unwrap();
        admit(&mut store).unwrap();
        assert!(partial.exists());
        drop(writing);
        admit(&mut store).unwrap();
        assert!(!partial.exists());
    }

    #[test]
    fn unreadable_item_does_not_block_healthy_siblings() {
        let root = tempdir().unwrap();
        let bad = root.path().join(READY).join("0".repeat(64));
        fs::create_dir_all(&bad).unwrap();
        fs::write(bad.join("item.json"), b"invalid").unwrap();
        save(root.path(), &frame("ok.txt", b"content")).unwrap();
        let mut store = Store::open(root.path().to_owned()).unwrap();
        assert_eq!(admit(&mut store).unwrap().len(), 1);
        assert!(bad.is_dir());
        assert!(admit(&mut store).unwrap().is_empty());
    }

    #[test]
    fn concurrent_identical_gestures_survive_restart_without_replay() {
        let root = tempdir().unwrap();
        let input = frame("résumé.txt", b"shared");
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| save(root.path(), &input).unwrap());
            }
        });
        let mut store = Store::open(root.path().to_owned()).unwrap();
        let added = admit(&mut store).unwrap();
        assert_eq!(added.len(), 2);
        assert_ne!(added[0].0, added[1].0);
        drop(store);
        let mut store = Store::open(root.path().to_owned()).unwrap();
        assert!(admit(&mut store).unwrap().is_empty());
        assert_eq!(store.items.len(), 2);
        for (id, item) in &store.items {
            assert_eq!(item.name, "résumé.txt");
            assert_eq!(
                fs::read(root.path().join(id).join("payload")).unwrap(),
                b"shared"
            );
        }
    }
}
