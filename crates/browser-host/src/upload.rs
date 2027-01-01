// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Delivery of finalized browser periods to whichever confirmed journal is
//! current for each individual send.

use std::future::Future;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::custody::OutboxEntry;
use crate::hub::Hub;

/// The result of one upload attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadOutcome {
    Delivered,
    /// The owner deleted these pages in the journal. There is nothing to send.
    Removed,
    Held,
    /// The journal refused these pages for what they contain.
    Refused,
    Failed(&'static str),
}

/// One view of a journal connection.
pub trait Journal {
    fn same_connection(&self, current: &Self) -> bool;

    fn upload(
        &self,
        entry: &OutboxEntry,
        body: Vec<u8>,
    ) -> impl Future<Output = UploadOutcome> + Send;
}

/// Summary of one pass, for logs and delivery state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PassSummary {
    pub delivered: usize,
    pub remaining: usize,
    /// The pass stopped before the outbox was through: no journal, a held or
    /// failed send, or a local read that did not match.
    pub stalled: bool,
}

/// How long to wait before the next pass. A stalled pass doubles the wait
/// from five seconds up to five minutes; a pass that got through, or a change
/// in the journal connection, starts again at five seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryDelay {
    secs: u64,
}

impl RetryDelay {
    pub const FIRST: Duration = Duration::from_secs(5);
    pub const MAX: Duration = Duration::from_secs(300);

    pub fn new() -> Self {
        Self {
            secs: Self::FIRST.as_secs(),
        }
    }

    /// The wait after `pass`.
    pub fn after(&mut self, pass: &PassSummary) -> Duration {
        if pass.stalled {
            let wait = Duration::from_secs(self.secs);
            self.secs = (self.secs * 2).min(Self::MAX.as_secs());
            wait
        } else {
            self.reset();
            Self::FIRST
        }
    }

    pub fn reset(&mut self) {
        self.secs = Self::FIRST.as_secs();
    }
}

impl Default for RetryDelay {
    fn default() -> Self {
        Self::new()
    }
}

struct Reservation<'a> {
    hub: &'a Hub,
    entry: OutboxEntry,
    armed: bool,
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.hub.release(&self.entry);
        }
    }
}

/// Deliver pending periods oldest first, reloading the client before every
/// send and after every result. A reserved period is never discarded while its
/// upload is in flight.
pub async fn deliver_pending<J, F, Fut>(hub: &Hub, mut load: F) -> PassSummary
where
    J: Journal,
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<J>> + Send,
{
    let entries = hub.outbox();
    let mut summary = PassSummary {
        delivered: 0,
        remaining: entries.len(),
        stalled: false,
    };
    for entry in entries {
        let Some(journal) = load().await else {
            hub.set_refused(None);
            summary.stalled = true;
            return summary;
        };
        if !hub.reserve(&entry) {
            continue;
        }
        let mut reservation = Reservation {
            hub,
            entry: entry.clone(),
            armed: true,
        };
        let body = match std::fs::read(entry.pages_path()) {
            Ok(body)
                if body.len() as u64 == entry.size
                    && format!("{:x}", Sha256::digest(&body)) == entry.sha256 =>
            {
                body
            }
            read => {
                // Gone or changed, no later pass can send it. Any other read
                // error may pass.
                let damaged = match &read {
                    Ok(_) => true,
                    Err(error) => error.kind() == std::io::ErrorKind::NotFound,
                };
                let current = load().await;
                let still = current
                    .as_ref()
                    .is_some_and(|current| journal.same_connection(current));
                hub.set_refused((still && damaged).then_some(&entry));
                if still {
                    hub.set_delivery_failure(Some("local_io"));
                }
                summary.stalled = true;
                return summary;
            }
        };
        let outcome = journal.upload(&entry, body).await;
        let current = load().await;
        let still = current
            .as_ref()
            .is_some_and(|current| journal.same_connection(current));
        hub.set_refused((still && outcome == UploadOutcome::Refused).then_some(&entry));
        match outcome {
            UploadOutcome::Delivered | UploadOutcome::Removed => {
                if hub.delivered(&entry).is_err() {
                    if still {
                        hub.set_delivery_failure(Some("local_io"));
                    }
                    summary.stalled = true;
                    return summary;
                }
                reservation.armed = false;
                if outcome == UploadOutcome::Delivered {
                    summary.delivered += 1;
                } else {
                    tracing::info!(target: "browser", component = "delivery", outcome = "segment_removed", "browser delivery");
                }
                summary.remaining = summary.remaining.saturating_sub(1);
                if still {
                    hub.set_delivery_failure(None);
                }
            }
            UploadOutcome::Held => {
                if still {
                    hub.set_delivery_failure(None);
                }
                summary.stalled = true;
                return summary;
            }
            UploadOutcome::Refused | UploadOutcome::Failed(_) => {
                if still {
                    hub.set_delivery_failure(Some(match outcome {
                        UploadOutcome::Failed(code) => code,
                        _ => "journal_rejected",
                    }));
                }
                summary.stalled = true;
                return summary;
            }
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_pass_waits_longer_each_time_up_to_five_minutes() {
        let stalled = PassSummary {
            stalled: true,
            ..PassSummary::default()
        };
        let mut delay = RetryDelay::new();
        let waits: Vec<u64> = (0..9).map(|_| delay.after(&stalled).as_secs()).collect();
        assert_eq!(waits, vec![5, 10, 20, 40, 80, 160, 300, 300, 300]);
        assert_eq!(delay.after(&PassSummary::default()), RetryDelay::FIRST);
        assert_eq!(delay.after(&stalled), RetryDelay::FIRST);
        delay.reset();
        assert_eq!(delay.after(&stalled), RetryDelay::FIRST);
    }
}
