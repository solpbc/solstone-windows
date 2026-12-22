// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The status check that keeps "connected" earned when nothing else is heard.
//!
//! The app sets how often a check may go out (see
//! [`observer_model::journal_link`]); the upload coordinator runs the checks
//! and records every answer from the journal. Each check is one fresh dial.

use std::time::Duration;

use observer_model::journal_link::FOREGROUND_CHECK_SECS;
use tokio::sync::{watch, Notify};

/// Never more than one status check in this window, whatever asks for it.
pub const MIN_CHECK_SPACING: Duration = Duration::from_secs(FOREGROUND_CHECK_SECS);

/// Shared between the app, which sets the cadence, and the uploader.
#[derive(Debug)]
pub struct Liveness {
    cadence_secs: watch::Sender<u64>,
    pub(crate) resumed: Notify,
    pub(crate) recovered: Notify,
}

impl Default for Liveness {
    fn default() -> Self {
        let (cadence_secs, _) = watch::channel(FOREGROUND_CHECK_SECS);
        Self {
            cadence_secs,
            resumed: Notify::new(),
            recovered: Notify::new(),
        }
    }
}

impl Liveness {
    /// Check once nothing has been heard for `secs`; `0` stops idle checks.
    /// Notifies subscribers only when the value actually changes.
    pub fn set_cadence(&self, secs: u64) {
        self.cadence_secs.send_if_modified(|current| {
            if *current != secs {
                *current = secs;
                true
            } else {
                false
            }
        });
    }

    /// Current status-check cadence in whole seconds (`0` when stopped).
    pub fn cadence_secs(&self) -> u64 {
        *self.cadence_secs.borrow()
    }

    /// Subscribe to cadence changes. The value present at subscription time is
    /// already marked seen so callers do not experience a spurious initial wake.
    pub(crate) fn subscribe_cadence(&self) -> watch::Receiver<u64> {
        self.cadence_secs.subscribe()
    }

    /// Taking things in again after a pause, a lock or sleep: check as soon as
    /// the spacing allows, and stop backing off uploads.
    pub fn resumed(&self) {
        self.resumed.notify_one();
        self.recovered.notify_one();
    }
}
