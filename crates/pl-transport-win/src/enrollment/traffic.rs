// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! All mux connections for one admitted Windows pairing share a retirement
//! boundary. The owner retains the revision and public certificates, never a
//! cached copy of the signing or device keys.

use super::{Error, Failure, Generation, Identity, Slot, Snapshot, State};
use crate::credential::keyed::slot::{self, Proof, ReadError};
use spl_transport::{
    journal_bridge::CarrierOpener,
    keyed::{Carriers, RouteBudget},
    DialedCarrier, TransportError,
};
use std::{
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::Duration,
};
use tokio::time::Instant;

const ACTIVE: u8 = 0;
const RETIRED: u8 = 1;
const REVOKED: u8 = 2;
const STORAGE: u8 = 3;
// Internal non-active, non-terminal state held while a verified revocation
// writes the vacancy on spawn_blocking so concurrent stop(Storage) cannot
// overwrite it or trigger settle() prematurely.
const REVOKING: u8 = 4;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Active,
    Retired,
    Revoked,
    Storage,
}

impl Status {
    fn from_raw(raw: u8) -> Self {
        match raw {
            RETIRED => Self::Retired,
            REVOKED => Self::Revoked,
            STORAGE => Self::Storage,
            // ACTIVE and internal REVOKING both report non-terminal Active.
            _ => Self::Active,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Current,
    Busy,
    Stopped,
}

enum WatchState {
    Active(Box<slot::DirWatch>),
    Failed,
    Closed,
}

struct OwnerState {
    slot: Slot,
    revision: [u8; 32],
    identity: Identity,
    carriers: Carriers,
    status: AtomicU8,
    seen_generation: AtomicU64,
    pending_revokes: AtomicUsize,
    revoke_lock: Mutex<()>,
    watch: Mutex<WatchState>,
    changed: OnceLock<(Arc<AtomicBool>, Arc<tokio::sync::Notify>)>,
}

impl OwnerState {
    fn is_active(&self) -> bool {
        self.status.load(Ordering::Acquire) == ACTIVE
    }

    fn status(&self) -> Status {
        Status::from_raw(self.status.load(Ordering::Acquire))
    }

    fn notify(&self) {
        if let Some((dirty, wake)) = self.changed.get() {
            dirty.store(true, Ordering::Release);
            wake.notify_one();
        }
    }

    fn close_watch(&self) {
        *self
            .watch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = WatchState::Closed;
    }

    fn watch_dirty(&self) -> bool {
        let mut guard = self
            .watch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &mut *guard {
            WatchState::Active(watch) => match watch.poll_changed() {
                Ok(false) => false,
                Ok(true) => {
                    let _ = slot::bump_generation();
                    true
                }
                Err(_) => {
                    *guard = WatchState::Failed;
                    let _ = slot::bump_generation();
                    true
                }
            },
            WatchState::Failed | WatchState::Closed => true,
        }
    }

    fn stop(&self, reason: Status) {
        if self
            .status
            .compare_exchange(ACTIVE, reason as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.notify();
        }
        // Retire after publishing status so callers woken by Carriers::retired
        // immediately observe the terminal state; the winning transition sets
        // the dirty flag before calling its own retire().
        self.carriers.retire();
        self.close_watch();
    }

    // Transition to REVOKING and retire carriers synchronously to fence
    // stop(Storage) while the blocking vacancy write runs. Returns None if
    // revocation already completed.
    fn begin_revoke(self: &Arc<Self>) -> Option<RevokePermit> {
        self.pending_revokes.fetch_add(1, Ordering::AcqRel);
        let permit = match self.status.compare_exchange(
            ACTIVE,
            REVOKING,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Err(REVOKED) => {
                self.pending_revokes.fetch_sub(1, Ordering::AcqRel);
                None
            }
            _ => Some(RevokePermit {
                state: Arc::clone(self),
                disarmed: false,
            }),
        };
        self.carriers.retire();
        self.close_watch();
        permit
    }

    fn fail_revoke(&self) {
        if self
            .status
            .compare_exchange(REVOKING, STORAGE, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.notify();
        }
        self.carriers.retire();
        self.close_watch();
    }

    // A local close can coincide with the final poll of a verified refusal.
    // Never skip the guarded write because another opener already stopped.
    fn run_revoke(&self) {
        let _guard = self
            .revoke_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.status.load(Ordering::Acquire) == REVOKED {
            return;
        }
        let result = self
            .slot
            .reopen_path()
            .and_then(|mut slot| slot.revoke_revision(self.revision));
        let next = if result.is_ok() { REVOKED } else { STORAGE };
        self.status.store(next, Ordering::Release);
        self.notify();
    }

    fn check_revision(&self) -> Check {
        if !self.is_active() {
            return Check::Stopped;
        }
        let current_gen = slot::generation();
        match self.slot.revision_checked() {
            Ok(Some(rev)) if rev == self.revision => {
                self.seen_generation
                    .fetch_max(current_gen, Ordering::AcqRel);
                Check::Current
            }
            Err(ReadError::Busy) => Check::Busy,
            _ => {
                self.stop(Status::Storage);
                Check::Stopped
            }
        }
    }

    fn load_proof(&self) -> Option<Proof> {
        if !self.is_active() {
            return None;
        }
        let current_gen = slot::generation();
        match self.slot.load_checked() {
            Ok(saved)
                if saved.revision() == Some(self.revision)
                    && saved.state() == Some(State::Confirmed)
                    && saved.identity() == Some(&self.identity) =>
            {
                if let Ok(proof) = saved.proof() {
                    self.seen_generation
                        .fetch_max(current_gen, Ordering::AcqRel);
                    Some(proof)
                } else {
                    self.stop(Status::Storage);
                    None
                }
            }
            Err(ReadError::Busy) => None,
            _ => {
                self.stop(Status::Storage);
                None
            }
        }
    }
}

struct RevokePermit {
    state: Arc<OwnerState>,
    disarmed: bool,
}

impl RevokePermit {
    fn run(mut self) {
        self.state.run_revoke();
        self.disarmed = true;
        self.state.pending_revokes.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Drop for RevokePermit {
    fn drop(&mut self) {
        if !self.disarmed && self.state.pending_revokes.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.state.fail_revoke();
        }
    }
}

pub struct Owner {
    state: Arc<OwnerState>,
    public: (crate::credential::Credential, bool),
}

impl Owner {
    pub(super) fn new(slot: &Slot, saved: &Snapshot) -> Result<Self, Error> {
        let record = saved.confirmed()?;
        let revision = saved.revision().ok_or(Error::Storage)?;
        let identity = record.identity.clone();
        let public = (slot::public_credential(record), record.hosted.is_some());
        let reopened = slot.reopen_path()?;
        let watch = match reopened.open_watch() {
            Ok(watch) => WatchState::Active(Box::new(watch)),
            Err(_) => WatchState::Failed,
        };
        let gen_before = slot::generation();
        if reopened.revision_checked() != Ok(Some(revision)) {
            return Err(Error::Storage);
        }
        Ok(Self {
            state: Arc::new(OwnerState {
                slot: reopened,
                revision,
                carriers: Carriers::new(identity.handle),
                identity,
                status: AtomicU8::new(ACTIVE),
                seen_generation: AtomicU64::new(gen_before),
                pending_revokes: AtomicUsize::new(0),
                revoke_lock: Mutex::new(()),
                watch: Mutex::new(watch),
                changed: OnceLock::new(),
            }),
            public,
        })
    }

    pub(crate) fn notify_changes(
        &mut self,
        dirty: Arc<AtomicBool>,
        changed: Arc<tokio::sync::Notify>,
    ) {
        let _ = self.state.changed.set((dirty, changed));
        if self.status() != Status::Active {
            self.state.notify();
        }
    }

    pub fn status(&self) -> Status {
        self.state.status()
    }

    pub fn is_active(&self) -> bool {
        self.state.is_active()
    }

    pub fn retire(&self) {
        self.state.stop(Status::Retired);
    }

    #[cfg(test)]
    fn revoke(&self) {
        if let Some(permit) = self.state.begin_revoke() {
            permit.run();
        }
    }

    #[cfg(test)]
    pub(crate) fn seen_generation(&self) -> u64 {
        self.state.seen_generation.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(crate) fn force_watch_failed(&self) {
        *self
            .state
            .watch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = WatchState::Failed;
    }

    // JournalIdentity and the mark use the public certificates. No signing
    // material, access bundle, or legacy dial target leaves the slot.
    pub(crate) fn public_identity(&self) -> Option<(crate::credential::Credential, bool)> {
        self.is_active().then(|| self.public.clone())
    }

    pub fn is_current(&self) -> bool {
        if !self.is_active() {
            return false;
        }
        let dirty = self.state.watch_dirty();
        let current_gen = slot::generation();
        if !dirty && self.state.seen_generation.load(Ordering::Acquire) == current_gen {
            return true;
        }
        self.state.check_revision() == Check::Current
    }

    async fn dial(&self, limit: Instant) -> Result<DialedCarrier, TransportError> {
        let unavailable = TransportError::NoEndpoint;
        if !self.is_active() {
            return Err(unavailable);
        }
        let load_state = Arc::clone(&self.state);
        let proof = match tokio::task::spawn_blocking(move || load_state.load_proof()).await {
            Ok(Some(proof)) => proof,
            Ok(None) => return Err(unavailable),
            Err(_) => {
                self.state.stop(Status::Storage);
                return Err(unavailable);
            }
        };
        let handle = self.state.identity.handle;
        let generation = Generation {
            id: handle,
            device: &proof.device,
        };
        let result = self
            .state
            .carriers
            .dial_route(
                proof.dial_route(&self.state.identity.jid),
                generation,
                RouteBudget::uncapped(limit),
                || self.is_active(),
                |id| {
                    let confirm_state = Arc::clone(&self.state);
                    async move {
                        if id != handle || !confirm_state.is_active() {
                            return false;
                        }
                        let check_state = Arc::clone(&confirm_state);
                        match tokio::task::spawn_blocking(move || check_state.check_revision())
                            .await
                        {
                            Ok(Check::Current) => true,
                            Ok(Check::Busy | Check::Stopped) => false,
                            Err(_) => {
                                confirm_state.stop(Status::Storage);
                                false
                            }
                        }
                    }
                },
            )
            .await;
        match result {
            Ok((leg, _path)) => Ok(leg),
            Err(Failure::Revoked(id)) if id == handle => {
                if let Some(permit) = self.state.begin_revoke() {
                    let _ = tokio::task::spawn_blocking(move || permit.run()).await;
                }
                Err(unavailable)
            }
            Err(_) => Err(unavailable),
        }
    }
}

impl CarrierOpener for Owner {
    fn proxy_headers(
        &self,
        headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, TransportError> {
        // Called on each new stream, including reuse of a live carrier.
        if !self.is_current() {
            return Err(TransportError::NoEndpoint);
        }
        Ok(crate::client::bridge_headers(
            crate::client::v3_headers(),
            headers,
        ))
    }

    fn dial_carrier(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<DialedCarrier, TransportError>> + Send + '_>> {
        Box::pin(self.dial(Instant::now() + Duration::from_secs(10)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_close_cannot_discard_an_already_verified_revocation() {
        let (root, _listener, owner) = super::super::tests::persistent::fixture().await;
        let slot = Slot::at(root.path()).unwrap();
        owner.retire();
        assert_eq!(owner.status(), Status::Retired);
        assert!(slot.load().unwrap().state() == Some(State::Confirmed));
        assert!(owner.dial_carrier().await.is_err());

        // Model the interval between matching Failure::Revoked and applying it.
        owner.revoke();
        assert_eq!(owner.status(), Status::Revoked);
        assert!(slot.load().unwrap().identity().is_none());
    }

    #[tokio::test]
    async fn revoking_fences_concurrent_storage_stop_and_notifies_on_finish() {
        let (root, _listener, owner) = super::super::tests::persistent::fixture().await;
        let mut owner = Arc::into_inner(owner).unwrap();
        let dirty = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(tokio::sync::Notify::new());
        owner.notify_changes(Arc::clone(&dirty), Arc::clone(&wake));

        let permit = owner.state.begin_revoke().expect("first revoke permit");
        assert!(!owner.is_active());
        assert_eq!(owner.status(), Status::Active);
        assert!(owner.proxy_headers(&[]).is_err());

        // Dropping a concurrent second permit must not fail_revoke while the
        // first permit is still live.
        let second = owner.state.begin_revoke().expect("second revoke permit");
        drop(second);
        assert_eq!(owner.status(), Status::Active);
        assert!(!dirty.load(Ordering::Acquire));

        // Concurrent storage stop during the blocking vacancy write must not
        // overwrite REVOKING or trigger settle prematurely.
        owner.state.stop(Status::Storage);
        assert_eq!(owner.status(), Status::Active);
        assert!(!dirty.load(Ordering::Acquire));

        let notified = wake.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        permit.run();
        notified.await;

        assert_eq!(owner.status(), Status::Revoked);
        assert!(dirty.load(Ordering::Acquire));
        assert!(Slot::at(root.path())
            .unwrap()
            .load()
            .unwrap()
            .identity()
            .is_none());
        assert!(owner.state.begin_revoke().is_none());
    }

    #[tokio::test]
    async fn fail_revoke_and_late_notify_changes_surface_terminal_state() {
        let (_root, _listener, owner) = super::super::tests::persistent::fixture().await;
        let mut owner = Arc::into_inner(owner).unwrap();
        let dirty = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(tokio::sync::Notify::new());
        owner.notify_changes(Arc::clone(&dirty), Arc::clone(&wake));

        // Dropping the last active permit (e.g. cancelled/panicked detached
        // spawn_blocking task) transitions REVOKING -> STORAGE and notifies.
        let permit = owner.state.begin_revoke().expect("revoke permit");
        drop(permit);
        assert_eq!(owner.status(), Status::Storage);
        assert!(dirty.load(Ordering::Acquire));

        let (_root2, _listener2, owner2) = super::super::tests::persistent::fixture().await;
        let mut owner2 = Arc::into_inner(owner2).unwrap();
        owner2.retire();
        let dirty2 = Arc::new(AtomicBool::new(false));
        let wake2 = Arc::new(tokio::sync::Notify::new());
        owner2.notify_changes(Arc::clone(&dirty2), Arc::clone(&wake2));
        assert!(dirty2.load(Ordering::Acquire));
    }
}
