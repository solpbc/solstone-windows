// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Fresh pairing and first admitted request. No legacy transport or application
//! entry points participate in this exchange.

pub use crate::credential::keyed::slot::State;
use crate::credential::keyed::slot::{
    Action, Direct, Hosted, Identity, Slot, Snapshot, Unavailable,
};
use spl_core::{
    ca,
    http::HttpResponse,
    mark::{mark_from_jid, Mark},
    pairlink::v2::{parse, Invitation, Route},
};
use spl_transport::credential::GeneratedCsr;
use spl_transport::keyed::{self, DeviceInfo, Failure, Generation, Request, RouteBudget};
use spl_transport::DialOptions;
use std::{
    future::ready,
    net::Ipv4Addr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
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

#[cfg(any(windows, test))]
fn parse_pasted_invitation(input: &str) -> Option<Invitation> {
    let trimmed = input.trim();
    if let Some(frag) = crate::pairing::extract_desktop_fragment(trimmed) {
        if frag.contains('#') || frag.starts_with(observer_contract::CANONICAL_PREFIX) {
            return None;
        }
        return parse(frag);
    }
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        if !scheme.eq_ignore_ascii_case("https") {
            return None;
        }
        let (host_and_path, frag) = rest.split_once('#')?;
        if host_and_path.contains('?') || host_and_path.contains('@') {
            return None;
        }
        let (host, path) = host_and_path.split_once('/')?;
        if !host.eq_ignore_ascii_case("go.solstone.app") || host.contains(':') || path != "p" {
            return None;
        }
        if frag.is_empty()
            || frag.contains('#')
            || frag.starts_with(observer_contract::CANONICAL_PREFIX)
        {
            return None;
        }
        return parse(frag);
    }
    if trimmed.contains('#') {
        return None;
    }
    parse(trimmed)
}

#[cfg(windows)]
pub async fn enroll(invitation: &str, label: &str, deadline: Instant) -> Result<Pending, Error> {
    let link = parse_pasted_invitation(invitation).ok_or(Error::BadInvitation)?;
    begin(Slot::local()?, link, label, deadline).await
}

fn device_info(label: &str) -> DeviceInfo<'_> {
    DeviceInfo {
        device_label: label,
        platform: Some("windows"),
        client_label: None,
    }
}

struct Stager<'a> {
    slot: &'a mut Slot,
    empty: Option<Snapshot>,
    persisted: Option<Result<Snapshot, Unavailable>>,
    local: bool,
}

impl<'a> Stager<'a> {
    fn new(slot: &'a mut Slot, empty: Snapshot, local: bool) -> Self {
        Self {
            slot,
            empty: Some(empty),
            persisted: None,
            local,
        }
    }

    fn stage(
        &mut self,
        record: keyed::Unconfirmed,
        route: &Route,
        key: &GeneratedCsr,
        relay_bundle: Option<&[u8]>,
    ) -> bool {
        let pair = match (route, relay_bundle) {
            (Route::Direct { .. }, None) => {
                Direct::from_unconfirmed(record, route, key.key_pkcs8_der.clone(), self.local, 0)
            }
            (Route::Relay(origin), Some(wire)) if !self.local && record.relay.is_some() => {
                let mut private_key = key.key_pkcs8_der.clone();
                let direct = Direct {
                    identity: Identity {
                        jid: record.jid,
                        handle: record.id,
                        cid: ca::sha256(&record.leaf),
                    },
                    ca: record.ca,
                    leaf: record.leaf,
                    private_key: std::mem::take(&mut *private_key),
                    device: record.parents.dev,
                    addresses: Vec::new(),
                    port: 0,
                    hosted: Some(Hosted {
                        origin: origin.clone(),
                        bundle: wire.to_vec(),
                    }),
                    local: false,
                };
                direct.valid().then_some(direct)
            }
            _ => None,
        };
        let Some(pair) = pair else {
            return false;
        };
        let Some(vacant) = self.empty.take() else {
            return false;
        };
        let res = self.slot.stage(vacant, pair);
        let ok = res.is_ok();
        self.persisted = Some(res);
        ok
    }

    fn finish(self) -> Result<Snapshot, Error> {
        Ok(self.persisted.ok_or(Error::Unavailable)??)
    }
}

async fn begin(
    mut slot: Slot,
    link: Invitation,
    label: &str,
    deadline: Instant,
) -> Result<Pending, Error> {
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    let route = link.route();
    let mut stager = Stager::new(&mut slot, empty, false);
    let outcome = keyed::enroll_invitation(
        &link,
        device_info(label),
        deadline,
        &DialOptions::default(),
        |record, key, relay_bundle| stager.stage(record, route, key, relay_bundle),
    )
    .await;
    let saved = stager.finish()?;
    finish(slot, saved, outcome)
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
    let mut stager = Stager::new(&mut slot, empty, local);
    let outcome = keyed::enroll_leg(
        leg,
        route,
        device_info(label),
        deadline,
        |record, key, relay_bundle| stager.stage(record, route, key, relay_bundle),
    )
    .await;
    let saved = stager.finish()?;
    finish(slot, saved, outcome)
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
        self,
        request: Request<'_>,
        deadline: Instant,
        observed: impl FnMut(&Snapshot),
    ) -> Result<HttpResponse, Error> {
        if self.state == State::Unconfirmed {
            return Err(Error::ApprovalRequired);
        }
        let proof = self.slot.proof(&self.snapshot)?;
        let generation = Generation {
            id: self.identity.handle,
            device: &proof.device,
        };
        let state = Mutex::new((self.slot, Some(self.snapshot), observed, None::<bool>));
        let stale = AtomicBool::new(false);
        let result = keyed::request_route(
            proof.dial_route(&self.identity.jid),
            generation,
            request,
            RouteBudget::capped(deadline, keyed::DEFAULT_CANDIDATE_CAP),
            &DialOptions::default(),
            || {
                let guard = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let ok = guard
                    .1
                    .as_ref()
                    .is_some_and(|before| guard.0.current(before));
                if !ok {
                    stale.store(true, Ordering::Release);
                }
                ok
            },
            |id| {
                let mut guard = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (slot, snapshot, observed, admitted) = &mut *guard;
                let ok = id == self.identity.handle
                    && snapshot.take().is_some_and(|before| {
                        if self.state == State::Confirmed {
                            if !slot.current(&before) {
                                return false;
                            }
                            observed(&before);
                        } else {
                            let Ok(confirmed) =
                                slot.apply(before, &self.identity, Action::TrafficOk)
                            else {
                                return false;
                            };
                            observed(&confirmed);
                        }
                        true
                    });
                *admitted = Some(ok);
                ready(ok)
            },
        )
        .await;
        let (mut slot, mut snapshot, mut observed, admitted) = state
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (admitted, result) {
            (Some(false), _) => Err(Error::Storage),
            (Some(true), Ok(response)) => Ok(response),
            (Some(true), Err(_)) => Err(Error::Uncertain),
            (_, Err(Failure::Uncertain)) => Err(Error::Uncertain),
            (None, Err(Failure::Revoked(id))) if id == self.identity.handle => {
                let vacant = slot.apply(
                    snapshot.take().ok_or(Error::Storage)?,
                    &self.identity,
                    Action::Revoked,
                )?;
                observed(&vacant);
                Err(Error::Revoked)
            }
            _ if stale.load(Ordering::Acquire) => Err(Error::Storage),
            _ => Err(Error::Unavailable),
        }
    }
}

mod local;
pub mod setup;
pub mod traffic;
#[cfg(windows)]
pub use local::enroll_local;

#[cfg(test)]
mod tests;
