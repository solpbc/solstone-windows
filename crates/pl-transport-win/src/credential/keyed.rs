// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One writer per pairing path. Network and owner waits never hold this lock.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

pub(super) fn writer(path: &Path) -> io::Result<File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("writer.lock"))?;
    file.try_lock().map_err(|err| match err {
        TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
        TryLockError::Error(io) => io,
    })?;
    Ok(file)
}

#[cfg(any(windows, test))]
pub(crate) mod slot;
