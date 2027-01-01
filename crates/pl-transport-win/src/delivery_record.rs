// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The kept note of which journal has accepted something from this PC, so a
//! newly connected journal isn't told that everything is already in it.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use observer_model::TransferActivityWindow;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Record {
    journal: String,
}

/// Restore the record at `path` into `window`, and keep later changes there.
/// A record that can't be read restores nothing.
pub fn keep(window: &TransferActivityWindow, path: PathBuf) {
    let restored = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
        .map(|record| record.journal);
    window.restore_delivered_to(restored);
    window.set_on_delivered(Arc::new(move |journal| {
        if let Err(error) = write(&path, journal) {
            tracing::warn!(target: "pl_upload", kind = ?error.kind(), "delivery record not kept");
        }
    }));
}

fn write(path: &Path, journal: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(&Record {
        journal: journal.to_owned(),
    })
    .map_err(io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_survives_a_restart_and_a_damaged_one_confirms_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("first-delivery.json");

        let window = TransferActivityWindow::new();
        keep(&window, path.clone());
        assert_eq!(window.delivered_to(), None);
        window.record_delivery("journal-one");

        let restarted = TransferActivityWindow::new();
        keep(&restarted, path.clone());
        assert_eq!(restarted.delivered_to().as_deref(), Some("journal-one"));

        fs::write(&path, b"not json").unwrap();
        let damaged = TransferActivityWindow::new();
        keep(&damaged, path);
        assert_eq!(damaged.delivered_to(), None);
    }
}
