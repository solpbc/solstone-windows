// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Relay-form pairing ceremony adapter.
//!
//! Production relay pairing delegates directly to `spl_transport`'s shared implementation.

use spl_core::pairlink::RelayPairLink;

use crate::credential::Credential;
use crate::{ObserverHandle, TransportError};

pub async fn pair_over_relay(
    link: &RelayPairLink,
    device_label: &str,
) -> Result<Credential, TransportError> {
    pair_over_relay_observed(link, device_label, None).await
}

/// [`pair_over_relay`] with an operation-scoped observation seam attached.
pub async fn pair_over_relay_observed(
    link: &RelayPairLink,
    device_label: &str,
    observer: ObserverHandle,
) -> Result<Credential, TransportError> {
    crate::pairing::require_https(&link.relay_origin)?;
    let hints = crate::pairing::pairing_hints();
    let result = spl_transport::relay_pairing::pair_over_relay_observed(
        link,
        device_label,
        &hints,
        observer.as_deref(),
    )
    .await;

    crate::pairing::handle_shared_pairing_result(result)
}
