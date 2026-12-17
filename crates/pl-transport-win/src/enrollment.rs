// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Fresh pairing and first admitted request. No legacy transport or application
//! entry points participate in this exchange.

pub use crate::credential::keyed::slot::State;
use crate::credential::keyed::slot::{
    Action, Direct, Hosted, Identity, Slot, Snapshot, Unavailable,
};
use rustls::pki_types::{pem::PemObject, CertificateSigningRequestDer, PrivatePkcs8KeyDer};
use spl_core::{
    ca,
    http::HttpResponse,
    mark::{mark_from_jid, Mark},
    pairlink::v2::{parse, Invitation, RelayBundle, Route},
};
use spl_transport::credential::generate_p256_csr;
use spl_transport::keyed::{self, Enrollment, Failure, Generation, Request};
use std::{
    future::ready,
    net::Ipv4Addr,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::{timeout_at, Instant},
};
use zeroize::Zeroizing;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Storage,
    Occupied,
    BadInvitation,
    DifferentJournal,
    Unavailable,
    Uncertain,
    Revoked,
    ApprovalRequired,
}

impl From<Unavailable> for Error {
    fn from(_: Unavailable) -> Self {
        Self::Storage
    }
}

async fn connect(ip: Ipv4Addr, port: u16, deadline: Instant) -> Option<TcpStream> {
    if Instant::now() >= deadline {
        return None;
    }
    timeout_at(deadline, TcpStream::connect((ip, port)))
        .await
        .ok()?
        .ok()
}

/// An acknowledgement alone never confirms the pairing. Both outcomes
/// require comparison and a new connection.
pub struct Pending {
    pub session: Session,
    pub acknowledged: bool,
}

#[cfg(windows)]
pub async fn enroll(invitation: &str, label: &str, deadline: Instant) -> Result<Pending, Error> {
    let link = parse(invitation).ok_or(Error::BadInvitation)?;
    begin(Slot::local()?, link, label, deadline).await
}

async fn begin(
    slot: Slot,
    link: Invitation,
    label: &str,
    deadline: Instant,
) -> Result<Pending, Error> {
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    let route = link.route();
    let Route::Direct { addresses, port } = route else {
        let leg = keyed::pair_relay_home(&link, deadline)
            .await
            .map_err(|_| Error::Unavailable)?;
        return issue(slot, empty, route, leg, label, deadline, false).await;
    };
    let count = addresses.len();
    for (i, &ip) in addresses.iter().enumerate() {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let attempt = now + deadline.duration_since(now) / (count - i) as u32;
        let Some(stream) = connect(ip, *port, attempt).await else {
            continue;
        };
        let Ok(leg) = keyed::pair_home(stream, &link, attempt).await else {
            continue;
        };
        return issue(slot, empty, route, leg, label, deadline, false).await;
    }
    Err(Error::Unavailable)
}

fn route_for(
    route: &Route,
    record: &keyed::Unconfirmed,
) -> Option<(Vec<Ipv4Addr>, u16, Option<Hosted>)> {
    match (route, &record.relay) {
        (Route::Direct { addresses, port }, None) => Some((addresses.clone(), *port, None)),
        (Route::Relay(origin), Some(access)) => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
            let spki = ca::extract_spki_der(&record.ca).ok()?;
            let jid = spl_core::relay_window::jid_bytes_from_spki(&spki).ok()?;
            let bundle = RelayBundle::new(
                origin,
                jid,
                access.bearer(origin, now)?,
                access.expires(),
                now,
            )?;
            Some((
                vec![],
                0,
                Some(Hosted {
                    origin: origin.clone(),
                    bundle: bundle.wire(origin, jid, now)?.to_vec(),
                }),
            ))
        }
        _ => None,
    }
}

async fn issue<S: AsyncRead + AsyncWrite + Unpin>(
    mut slot: Slot,
    empty: Snapshot,
    route: &Route,
    leg: keyed::PairingLeg<S>,
    label: &str,
    deadline: Instant,
    local: bool,
) -> Result<Pending, Error> {
    let key = generate_p256_csr(label).map_err(|_| Error::Unavailable)?;
    let csr = CertificateSigningRequestDer::from_pem_slice(key.csr_pem.as_bytes())
        .map_err(|_| Error::Unavailable)?;
    let private = Zeroizing::new(
        PrivatePkcs8KeyDer::from_pem_slice(key.key_pem.as_bytes())
            .map_err(|_| Error::Unavailable)?,
    );
    let device = Enrollment {
        csr: csr.as_ref(),
        spki: &key.public_key_spki_der,
        device_label: label,
        platform: Some("windows"),
        client_label: None,
    };
    let mut persisted = None;
    let mut parents = None;
    let outcome = leg
        .enroll(
            device,
            |record| {
                let Some((addresses, port, hosted)) = route_for(route, &record) else {
                    return ready(false);
                };
                let identity = Identity {
                    jid: record.jid,
                    handle: record.id,
                    cid: ca::sha256(&record.leaf),
                };
                let direct = Direct {
                    identity,
                    ca: record.ca,
                    leaf: record.leaf,
                    private_key: private.secret_pkcs8_der().to_vec(),
                    device: record.parents.dev,
                    addresses,
                    port,
                    hosted,
                    local,
                };
                parents = Some(record.parents);
                persisted = Some(slot.stage(empty, direct));
                ready(matches!(persisted, Some(Ok(_))))
            },
            deadline,
        )
        .await;
    // Parents wipes both keys on drop, including on cancellation. The Windows
    // disk type has only the device parent. No move parent is serialized.
    drop(parents);
    finish(slot, persisted.ok_or(Error::Unavailable)??, outcome)
}

fn finish(slot: Slot, saved: Snapshot, outcome: Result<(), Failure>) -> Result<Pending, Error> {
    if !slot.current(&saved) || saved.state() != Some(State::Unconfirmed) {
        return Err(Error::Storage);
    }
    Ok(Pending {
        session: Session::from_snapshot(slot, saved)?,
        acknowledged: outcome.is_ok(),
    })
}

/// One generation, captured at presentation. Never reopen by jid to answer.
pub struct Session {
    slot: Slot,
    snapshot: Snapshot,
    identity: Identity,
    state: State,
}

pub struct Comparison {
    session: Session,
    mark: Mark,
}

impl Comparison {
    pub fn is_local(&self) -> bool {
        self.session.snapshot.is_local()
    }

    pub fn mark(&self) -> &Mark {
        &self.mark
    }

    pub fn approve(mut self) -> Result<Session, Error> {
        self.session.snapshot = self.session.slot.apply(
            self.session.snapshot,
            &self.session.identity,
            Action::Approve,
        )?;
        self.session.state = State::Approved;
        Ok(self.session)
    }

    pub fn mismatch(mut self) -> Result<(), Error> {
        self.session.slot.apply(
            self.session.snapshot,
            &self.session.identity,
            Action::Mismatch,
        )?;
        Ok(())
    }
}

impl Session {
    #[cfg(windows)]
    pub fn open() -> Result<Option<Self>, Error> {
        Self::reopen(Slot::local()?)
    }

    fn reopen(slot: Slot) -> Result<Option<Self>, Error> {
        let saved = slot.load()?;
        if saved.identity().is_none() {
            return Ok(None);
        }
        Self::from_snapshot(slot, saved).map(Some)
    }

    fn from_snapshot(slot: Slot, snapshot: Snapshot) -> Result<Self, Error> {
        let identity = snapshot.identity().ok_or(Error::Storage)?.clone();
        let state = snapshot.state().ok_or(Error::Storage)?;
        Ok(Self {
            slot,
            snapshot,
            identity,
            state,
        })
    }

    pub fn state(&self) -> State {
        self.state
    }
    pub fn jid(&self) -> &str {
        &self.identity.jid
    }
    pub fn cid(&self) -> [u8; 32] {
        self.identity.cid
    }

    pub fn compare(self) -> Result<Comparison, Error> {
        if self.state != State::Unconfirmed || !self.slot.current(&self.snapshot) {
            return Err(Error::Storage);
        }
        let mark = mark_from_jid(self.jid()).map_err(|_| Error::Unavailable)?;
        Ok(Comparison {
            session: self,
            mark,
        })
    }

    pub fn abandon(mut self) -> Result<(), Error> {
        self.slot
            .apply(self.snapshot, &self.identity, Action::Abandon)?;
        Ok(())
    }
    pub async fn request(
        self,
        request: Request<'_>,
        deadline: Instant,
    ) -> Result<HttpResponse, Error> {
        self.request_observed(request, deadline, |_| {}).await
    }

    // A saved confirmation from an earlier process is not evidence about
    // this request. Report only the exact admission or retirement observed.
    async fn request_observed(
        mut self,
        request: Request<'_>,
        deadline: Instant,
        mut observed: impl FnMut(&Snapshot),
    ) -> Result<HttpResponse, Error> {
        if self.state == State::Unconfirmed {
            return Err(Error::ApprovalRequired);
        }
        let proof = self.slot.proof(&self.snapshot)?;
        let mut snapshot = Some(self.snapshot);
        // Storage guarantees exactly one route. Only 07 can have a next address.
        enum Leg<'a> {
            Direct(Ipv4Addr),
            Relay(&'a Hosted),
        }
        let count = proof.addresses.len().max(1);
        let routes = proof
            .addresses
            .into_iter()
            .map(Leg::Direct)
            .chain(proof.hosted.as_ref().map(Leg::Relay));
        for (i, route) in routes.enumerate() {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let attempt =
                now + deadline.duration_since(now) / count.saturating_sub(i).max(1) as u32;
            // Another process can abandon a pending pairing while the previous
            // address is answering. A later AUTH could promote it remotely.
            let before = snapshot.as_ref().ok_or(Error::Storage)?;
            if !self.slot.current(before) {
                return Err(Error::Storage);
            }
            let stream = if let Leg::Direct(ip) = route {
                let Some(stream) = connect(ip, proof.port, attempt).await else {
                    continue;
                };
                if !self.slot.current(before) {
                    return Err(Error::Storage);
                }
                Some(stream)
            } else {
                None
            };
            let mut admitted = None;
            let generation = Generation {
                id: self.identity.handle,
                device: &proof.device,
            };
            let req = Request {
                method: request.method,
                path: request.path,
                headers: request.headers,
                body: request.body,
            };
            let confirm = |id| {
                let ok = id == self.identity.handle
                    && snapshot.take().is_some_and(|before| {
                        if self.state == State::Confirmed {
                            if !self.slot.current(&before) {
                                return false;
                            }
                            observed(&before);
                        } else {
                            let Ok(confirmed) =
                                self.slot.apply(before, &self.identity, Action::TrafficOk)
                            else {
                                return false;
                            };
                            observed(&confirmed);
                        }
                        true
                    });
                admitted = Some(ok);
                ready(ok)
            };
            let result = match (route, stream) {
                (Leg::Direct(_), Some(stream)) => {
                    keyed::request_after_admission(stream, generation, req, attempt, confirm).await
                }
                (Leg::Relay(saved), None) => {
                    let relay = keyed::RelayDevice {
                        origin: &saved.origin,
                        jid: &self.identity.jid,
                        bundle: &saved.bundle,
                    };
                    relay
                        .request_after_admission(generation, req, deadline, confirm)
                        .await
                }
                _ => return Err(Error::Unavailable),
            };
            match (admitted, result) {
                (Some(false), _) => return Err(Error::Storage),
                (Some(true), Ok(response)) => return Ok(response),
                (Some(true), Err(_)) => return Err(Error::Uncertain),
                (_, Err(Failure::Uncertain)) => return Err(Error::Uncertain),
                (None, Err(Failure::Revoked(id))) if id == self.identity.handle => {
                    let vacant = self.slot.apply(
                        snapshot.take().ok_or(Error::Storage)?,
                        &self.identity,
                        Action::Revoked,
                    )?;
                    observed(&vacant);
                    return Err(Error::Revoked);
                }
                (None, Err(Failure::Unavailable)) => continue,
                _ => return Err(Error::Unavailable),
            }
        }
        Err(Error::Unavailable)
    }
}

mod local;
pub mod setup;
pub mod traffic;
#[cfg(windows)]
pub use local::enroll_local;

#[cfg(test)]
mod tests;
