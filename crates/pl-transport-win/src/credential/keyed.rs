// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One writer per pairing path. Network and owner waits never hold this lock.

use std::fs::{File, OpenOptions};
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
    file.try_lock()?;
    Ok(file)
}

#[cfg(any(windows, test))]
#[allow(dead_code)] // The enrollment and admission callers land separately.
pub(crate) mod slot;
