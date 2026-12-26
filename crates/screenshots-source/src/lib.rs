// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The screenshots source on Windows: the screenshots the owner takes, each
//! sent once to the paired journal at the second it was taken.
//!
//! Windows' own Screenshots folder gives up every image in it. A folder the
//! owner chooses gives up only what Windows' tools named (Snipping Tool's
//! dated name, the older `Screenshot (N)`) or Game Bar marked. Nothing is read
//! until the owner turns the source on, and nothing comes in until they choose
//! how far back to start. This crate holds the rules, the ledger and the
//! schedule; the app supplies the folder ([`Platform`]), the journal seam
//! ([`Journal`]) and the computer's pause.

#![forbid(unsafe_code)]

mod engine;
pub mod exif;
pub mod ledger;
pub mod privacy;
pub mod rules;
mod worker;

pub use engine::{
    prepare, Backlog, ConvertError, Engine, ListError, Listed, Pause, Platform, Prepared, SendJob,
    Sent, Status, Upload,
};
pub use observer_model::ScreenshotsState;
pub use rules::{Answer, Span, TakenFrom};
pub use solstone_folder_sync::files::sha256_hex;
pub use worker::{
    before_quit, stopped, BoxFuture, Capability, Delivery, Journal, Paused, Quit,
    ScreenshotsDocument, ScreenshotsHandle, CAPABILITY, CAPABILITY_RETRY, QUIT_CALL_TIMEOUT,
    SENDS_PER_LOOK, SOURCE,
};

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use worker::Worker;

/// Build the source: a handle for the rest of the app and the background work,
/// which the caller runs on its async runtime. The ledger is read with the
/// source's own work, never in the way of the app starting. A failure to open
/// leaves the rest of the app running, with this source unavailable.
pub fn start<J: Journal<Upload = Upload, Reply = Delivery>>(
    dir: PathBuf,
    platform: Arc<dyn Platform>,
    journal: J,
    paused: Paused,
    counters: Option<source_counters::SharedCounters>,
) -> (ScreenshotsHandle, impl Future<Output = ()> + Send + 'static) {
    let (handle, mut worker) = Worker::new(journal, paused);
    (handle, async move {
        let opened =
            tokio::task::spawn_blocking(move || Engine::open(dir, platform, counters)).await;
        match opened {
            Ok(Ok(engine)) => {
                worker.set_engine(engine);
                worker.publish();
                worker.run().await;
            }
            Ok(Err(error)) => {
                tracing::warn!(target: "screenshots", %error, "screenshots source is unavailable")
            }
            Err(error) => {
                tracing::warn!(target: "screenshots", %error, "screenshots source is unavailable")
            }
        }
    })
}

#[cfg(test)]
mod journal_deep_link_parity_tests {
    #[test]
    fn observer_model_folder_detail_path_matches_solstone_folder_sync_contract() {
        use observer_model::journal_target::{
            is_valid_journal_folder_detail_path as model_valid_detail,
            is_valid_sources_or_import_path,
        };
        use solstone_folder_sync::photo_contract::{
            is_valid_journal_folder_detail_path as contract_valid_detail,
            journal_folder_detail_path,
        };

        let real_cid = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let detail = journal_folder_detail_path("photos-1", Some(real_cid), false);
        let history = journal_folder_detail_path("photos-1", Some(real_cid), true);
        let cases = [
            detail.as_str(),
            history.as_str(),
            "/app/sources/folders/photos-1",
            "/app/sources/folders/photos-1?device_cid=",
            "/app/sources/folders/photos-1?device_cid=sha256:0123",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=other",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=history&extra=1",
            "/app/sources/folders/photos-1?device_cid=dev-1#frag",
            "/app/sources/folders/photos-1?device_cid=..%2Fbad",
            "/app/sources/folders/photos-1?device_cid=dev%201",
            "/app/sources/folders/photos-1?device_cid=dev%0A1",
            "/app/sources/folders/photos-1?device_cid=%ZZ",
            "/app/sources/folders/../x?device_cid=dev-1",
            "/app/sources/folders/-bad?device_cid=dev-1",
            "/app/sources/folders/BadCase?device_cid=dev-1",
        ];
        for path in cases {
            let expected = contract_valid_detail(path);
            assert_eq!(
                model_valid_detail(path),
                expected,
                "observer-model vs solstone-folder-sync parity mismatch for {path}"
            );
            assert_eq!(
                is_valid_sources_or_import_path(path),
                expected,
                "is_valid_sources_or_import_path mismatch for {path}"
            );
        }
        assert!(is_valid_sources_or_import_path(&detail));
        assert!(is_valid_sources_or_import_path(&history));
    }
}
