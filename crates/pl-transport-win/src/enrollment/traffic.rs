// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! All mux connections for one admitted Windows pairing share a retirement
//! boundary. The owner retains the revision, never a cached copy of the keys.

use super::{Action, Error, Failure, Generation, Identity, Slot, Snapshot, State};
use spl_transport::{
    journal_bridge::CarrierOpener,
    keyed::{CarrierRoute, Carriers, RelayDevice},
    DialedCarrier, TransportError,
};
use std::{
    future::{ready, Future},
    net::SocketAddrV4,
    pin::Pin,
    sync::Mutex,
    time::Duration,
};
use tokio::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Active,
    Retired,
    Revoked,
    Storage,
}

pub struct Owner {
    slot: Slot,
    revision: [u8; 32],
    identity: Identity,
    carriers: Carriers,
    status: Mutex<Status>,
    changed: Option<std::sync::Arc<tokio::sync::Notify>>,
}

impl Owner {
    pub(super) fn new(slot: &Slot, saved: &Snapshot) -> Result<Self, Error> {
        let identity = slot.confirmed(saved)?.identity.clone();
        Ok(Self {
            slot: slot.reopen_path()?,
            revision: saved.revision().ok_or(Error::Storage)?,
            carriers: Carriers::new(identity.handle),
            identity,
            status: Mutex::new(Status::Active),
            changed: None,
        })
    }

    pub(crate) fn notify_changes(&mut self, changed: std::sync::Arc<tokio::sync::Notify>) {
        self.changed = Some(changed);
    }

    fn notify(&self) {
        if let Some(wake) = &self.changed {
            wake.notify_one();
        }
    }

    pub fn status(&self) -> Status {
        *self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn stop(&self, reason: Status) {
        self.carriers.retire();
        let mut status = self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *status == Status::Active {
            *status = reason;
            self.notify();
        }
    }

    pub fn retire(&self) {
        self.stop(Status::Retired);
    }

    // A local close can coincide with the final poll of a verified refusal.
    // Never skip the guarded write because another opener already stopped.
    fn revoke(&self) {
        self.carriers.retire();
        let mut status = self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *status == Status::Revoked {
            return;
        }
        let result = self.slot.reopen_path().and_then(|mut slot| {
            let saved = slot.load()?;
            if saved.revision() != Some(self.revision) {
                return Err(super::Unavailable);
            }
            slot.apply(saved, &self.identity, Action::Revoked)
        });
        *status = if result.is_ok() {
            Status::Revoked
        } else {
            Status::Storage
        };
        self.notify();
    }

    fn snapshot(&self) -> Option<Snapshot> {
        if self.status() != Status::Active {
            return None;
        }
        match self.slot.load() {
            Ok(saved)
                if saved.revision() == Some(self.revision)
                    && saved.state() == Some(State::Confirmed)
                    && saved.identity() == Some(&self.identity) =>
            {
                Some(saved)
            }
            _ => {
                self.stop(Status::Storage);
                None
            }
        }
    }

    // JournalIdentity and the mark use the public certificates. No signing
    // material, access bundle, or legacy dial target leaves the slot.
    pub(crate) fn public_identity(&self) -> Option<(crate::credential::Credential, bool)> {
        let saved = self.snapshot()?;
        let record = self.slot.confirmed(&saved).ok()?;
        Some((record.public_credential(), record.hosted.is_some()))
    }

    pub fn is_current(&self) -> bool {
        self.snapshot().is_some() && self.status() == Status::Active
    }

    async fn dial(&self, limit: Instant) -> Result<DialedCarrier, TransportError> {
        let unavailable = TransportError::NoEndpoint;
        let saved = self.snapshot().ok_or(TransportError::NoEndpoint)?;
        let Ok(proof) = self.slot.proof(&saved) else {
            self.stop(Status::Storage);
            return Err(unavailable);
        };
        drop(saved);
        let count = proof.addresses.len().max(1);
        for i in 0..count {
            if !self.is_current() {
                break;
            }
            let now = Instant::now();
            if now >= limit {
                break;
            }
            let deadline = now + limit.duration_since(now) / (count - i) as u32;
            let route = if let Some(relay) = &proof.hosted {
                CarrierRoute::Relay(RelayDevice {
                    origin: &relay.origin,
                    jid: &self.identity.jid,
                    bundle: &relay.bundle,
                })
            } else {
                CarrierRoute::Direct(SocketAddrV4::new(proof.addresses[i], proof.port))
            };
            let generation = Generation {
                id: self.identity.handle,
                device: &proof.device,
            };
            let result = self
                .carriers
                .request_after_admission(route, generation, deadline, |id| {
                    ready(id == self.identity.handle && self.is_current())
                })
                .await;
            match result {
                Ok(leg) => return Ok(leg),
                Err(Failure::Revoked(id)) if id == self.identity.handle => {
                    self.revoke();
                    break;
                }
                Err(Failure::Unavailable) => continue,
                Err(_) => break,
            }
        }
        Err(unavailable)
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
}
