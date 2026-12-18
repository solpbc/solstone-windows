// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One live setup presentation. Only a reference travels through the view.
//! The answer reopens the original disk revision under the pairing guard.
use super::*;
use crate::unknown_journals::mark_spec_for_jid;
use observer_model::{PairingPhase, PairingState};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
pub struct Setup {
    shown: Option<Presentation>,
    admitted: Option<(String, Slot, [u8; 32])>,
}

struct Presentation {
    reference: String,
    revision: [u8; 32],
    state: State,
    readable: bool,
}

fn view(phase: PairingPhase, detail: &str) -> PairingState {
    PairingState {
        phase,
        detail: Some(detail.to_owned()),
        ..Default::default()
    }
}

pub fn failure(error: Error, local: bool) -> PairingState {
    view(
        PairingPhase::Failed,
        match error {
            Error::Storage | Error::Occupied => "storage_unavailable",
            Error::DifferentJournal => "keyed_local_mismatch",
            _ if local => "keyed_local_failed",
            Error::BadInvitation => "keyed_invalid",
            _ => "keyed_interrupted",
        },
    )
}

/// A failed initial read has no trusted mark or association to disconnect.
/// Give only the read retry a reference, never a live admission.
pub fn unreadable() -> PairingState {
    let mut state = view(PairingPhase::Failed, "keyed_unavailable");
    state.binding = reference().unwrap_or_default();
    state
}

pub fn checking() -> PairingState {
    view(PairingPhase::Pairing, "keyed_checking")
}

pub fn desktop_invitation(text: &str) -> bool {
    crate::pairing::extract_desktop_fragment(text).is_some()
        && super::parse_pasted_invitation(text).is_some()
}

pub fn legacy_link(text: &str) -> bool {
    spl_core::pairlink::parse(text).is_ok()
}

fn reference() -> Result<String, Error> {
    let mut bytes = [0; 32];
    rustls::crypto::aws_lc_rs::default_provider()
        .secure_random
        .fill(&mut bytes)
        .map_err(|_| Error::Storage)?;
    Ok(format!("keyed-{}", ca::sha256_hex(&bytes)))
}

// Legacy setup metadata owns legacy files, including retirement history.
// A sealed vacancy can only be created from a previously empty profile.
pub fn owns_profile(path: &Path) -> bool {
    crate::credential::keyed::slot::has_prefix(path)
}

pub fn can_start(path: &Path) -> bool {
    let Some(root) = path.parent() else {
        return false;
    };
    let vacant = Slot::at(root)
        .and_then(|slot| slot.load())
        .is_ok_and(|s| s.identity().is_none());
    if !vacant {
        return false;
    }
    match crate::handoff::read_progress(root) {
        Ok(None) => true,
        Ok(Some(progress)) => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .is_ok_and(|now| progress.is_expired(now.as_millis() as u64)),
        Err(_) => false,
    }
}

impl Setup {
    pub(super) fn present(
        &mut self,
        slot: &Slot,
        saved: Snapshot,
        admitted: bool,
    ) -> Result<PairingState, Error> {
        self.admitted = None;
        let Some(state) = saved.state() else {
            if !slot.current(&saved) {
                return Err(Error::Storage);
            }
            self.shown = None;
            return Ok(if saved.was_revoked() {
                view(PairingPhase::NotPaired, "keyed_ended")
            } else {
                PairingState::default()
            });
        };
        let identity = saved.identity().ok_or(Error::Storage)?;
        let mark = mark_spec_for_jid(&identity.jid);
        let mut pairing = match state {
            State::Unconfirmed => view(
                PairingPhase::AwaitingConfirmation,
                if saved.is_local() {
                    "keyed_local"
                } else {
                    "keyed_compare"
                },
            ),
            State::Approved => view(PairingPhase::AwaitingConfirmation, "keyed_unfinished"),
            State::Confirmed if admitted => view(PairingPhase::Paired, "keyed_connected"),
            State::Confirmed => view(PairingPhase::Failed, "keyed_retained"),
        };
        pairing.mark = mark;
        pairing.binding = reference()?;
        if !slot.current(&saved) {
            return Err(Error::Storage);
        }
        self.shown = if admitted {
            self.admitted = Some((
                pairing.binding.clone(),
                slot.reopen_path()?,
                saved.revision().ok_or(Error::Storage)?,
            ));
            None
        } else {
            Some(Presentation {
                reference: pairing.binding.clone(),
                revision: saved.revision().ok_or(Error::Storage)?,
                state,
                readable: pairing.mark.is_some(),
            })
        };
        Ok(pairing)
    }

    /// Consume the exact admission from this presentation once. Startup may
    /// admit a durable `Confirmed` record directly so offline restarts install
    /// `Owner` and reconnect automatically; `Owner` still proves `AUTH` on dial
    /// before sending application bytes, and `Unconfirmed`/`Approved` records
    /// never auto-admit.
    pub fn take_owner(
        &mut self,
        binding: &str,
        reset: impl FnOnce(),
    ) -> Result<Option<traffic::Owner>, Error> {
        if !self
            .admitted
            .as_ref()
            .is_some_and(|(shown, ..)| shown == binding)
        {
            return Ok(None);
        }
        let (_, slot, expected) = self.admitted.take().ok_or(Error::Storage)?;
        let saved = slot.finish_sources(expected, reset)?;
        let owner = traffic::Owner::new(&slot, &saved)?;
        // Source reset can change the slot revision. Remember exactly the
        // installed generation for an offline disconnect from Settings.
        let credential = crate::credential::keyed::slot::public_credential(saved.confirmed()?);
        self.shown = Some(Presentation {
            reference: crate::ack::JournalIdentity::from_credential(&credential).client_cert_sha256,
            revision: saved.revision().ok_or(Error::Storage)?,
            state: State::Confirmed,
            readable: true,
        });
        Ok(Some(owner))
    }

    pub fn defer_admission(&mut self) -> PairingState {
        let Some((reference, _, revision)) = self.admitted.take() else {
            return unreadable();
        };
        let mut state = view(PairingPhase::Failed, "keyed_retained");
        state.binding = reference.clone();
        self.shown = Some(Presentation {
            reference,
            revision,
            state: State::Confirmed,
            readable: true,
        });
        state
    }

    pub fn can_disconnect(&self, binding: &str) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.reference == binding && shown.state == State::Confirmed)
    }

    #[cfg(windows)]
    pub fn disconnect(&mut self, binding: &str) -> Result<bool, Error> {
        self.disconnect_in(Slot::local()?, binding)
    }

    pub(super) fn disconnect_in(&mut self, mut slot: Slot, binding: &str) -> Result<bool, Error> {
        let Some(shown) = &self.shown else {
            return Ok(false);
        };
        if shown.reference != binding || shown.state != State::Confirmed {
            return Ok(false);
        }
        // Local choice only. No journal request or remote revocation verdict.
        slot.disconnect_revision(shown.revision)?;
        self.shown = None;
        Ok(true)
    }

    pub fn staged(&mut self, pending: Pending) -> Result<PairingState, Error> {
        let s = pending.session;
        self.present(&s.slot, s.snapshot, false)
    }

    pub(super) fn resume_in(&mut self, slot: Slot) -> Result<Option<PairingState>, Error> {
        let saved = slot.load()?;
        if saved.revision().is_none() {
            return Ok(None);
        }
        let confirmed = saved.state() == Some(State::Confirmed);
        self.present(&slot, saved, confirmed).map(Some)
    }

    #[cfg(windows)]
    pub fn resume(&mut self, path: &Path) -> Result<Option<PairingState>, Error> {
        *self = Self::default();
        if crate::credential::PairedState::read_setup_metadata(path).is_ok() {
            return Ok(None);
        }
        self.resume_in(Slot::local()?)
    }

    #[cfg(windows)]
    pub async fn answer(
        &mut self,
        shown: &PairingState,
        action: &str,
        checking: impl FnOnce(),
    ) -> Result<Option<PairingState>, Error> {
        self.answer_in(Slot::local()?, shown, action, checking)
            .await
    }

    pub(super) async fn answer_in(
        &mut self,
        slot: Slot,
        shown: &PairingState,
        action: &str,
        checking: impl FnOnce(),
    ) -> Result<Option<PairingState>, Error> {
        if shown.detail.as_deref() == Some("keyed_unavailable") {
            if action != "retry" || shown.binding.is_empty() {
                return Ok(None);
            }
            *self = Self::default();
            return self.resume_in(slot);
        }
        self.respond(slot, &shown.binding, action, checking).await
    }

    pub(super) async fn respond(
        &mut self,
        mut slot: Slot,
        binding: &str,
        action: &str,
        checking: impl FnOnce(),
    ) -> Result<Option<PairingState>, Error> {
        let Some(shown) = &self.shown else {
            return Ok(None);
        };
        let allowed = match (shown.state, action) {
            (State::Unconfirmed, "confirm" | "reject") => shown.readable,
            (State::Unconfirmed, "recompute")
            | (State::Approved | State::Confirmed, "retry")
            | (State::Approved, "abandon") => true,
            _ => false,
        };
        if shown.reference != binding || !allowed {
            return Ok(None);
        }
        let saved = slot.load()?;
        if saved.revision() != Some(shown.revision) || saved.state() != Some(shown.state) {
            return Ok(None);
        }
        let shown_state = shown.state;
        self.shown = None;
        if shown_state == State::Confirmed {
            return self.present(&slot, saved, true).map(Some);
        }
        if action == "recompute" {
            return self.present(&slot, saved, false).map(Some);
        }
        let identity = saved.identity().ok_or(Error::Storage)?.clone();
        if matches!(action, "reject" | "abandon") {
            let reason = if action == "reject" {
                Action::Mismatch
            } else {
                Action::Abandon
            };
            let vacant = slot.apply(saved, &identity, reason)?;
            if !slot.current(&vacant) {
                return Ok(None);
            }
            return Ok(Some(if action == "reject" {
                view(PairingPhase::NotPaired, "keyed_mismatch")
            } else {
                PairingState::default()
            }));
        }
        let saved = if action == "confirm" {
            slot.apply(saved, &identity, Action::Approve)?
        } else {
            saved
        };
        let mut expected = saved.revision().ok_or(Error::Storage)?;
        let mut admitted = false;
        let next_slot = slot.reopen_path()?;
        let session = Session::from_snapshot(slot, saved)?;
        checking();
        let result = session
            .request_observed(
                Request {
                    method: "GET",
                    path: "/app/link/local-endpoints",
                    headers: &[],
                    body: &[],
                },
                Instant::now() + Duration::from_secs(10),
                |observed| {
                    admitted = observed.state() == Some(State::Confirmed);
                    if let Some(next) = observed.revision() {
                        expected = next;
                    }
                },
            )
            .await;
        if matches!(result, Err(Error::Storage)) {
            return Err(Error::Storage);
        }
        let current = next_slot.load()?;
        if current.revision() != Some(expected) {
            // Discard the reply. Only the current slot may replace Checking.
            return self.present(&next_slot, current, false).map(Some);
        }
        self.present(&next_slot, current, admitted).map(Some)
    }
}
