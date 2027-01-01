// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::client::{ObserverClient, SourceAdvert};
use crate::ordinary_request::OrdinaryRequest;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TakeoutPostError {
    Oversized,
    Unavailable,
}

pub(crate) fn is_copy_upload_action(body: &serde_json::Value) -> bool {
    body.get("action")
        .and_then(|action| action.get("op"))
        .and_then(|op| op.as_str())
        == Some("copy")
}

/// A copy the journal received or linked. One it left out or held back added
/// nothing.
fn copy_went_in(status: u16, body: &[u8]) -> bool {
    status == 200
        && serde_json::from_slice::<serde_json::Value>(body)
            .ok()
            .is_some_and(|reply| matches!(reply["result"].as_str(), Some("received" | "linked")))
}

impl ObserverClient {
    /// The caller keeps this client for the run and checks that the active
    /// pairing still matches before and after dispatch.
    pub async fn takeout_photos_post(
        &self,
        body: &serde_json::Value,
    ) -> Result<(u16, Vec<u8>), TakeoutPostError> {
        let allowed = || {
            self.gate_open()
                && self.refusal_stop().is_none()
                && self.source_advert() != Some(SourceAdvert::Revoked)
        };
        if !allowed() {
            return Err(TakeoutPostError::Unavailable);
        }
        let bytes = serde_json::to_vec(body).map_err(|_| TakeoutPostError::Unavailable)?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(TakeoutPostError::Oversized);
        }
        let is_copy = is_copy_upload_action(body);
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let _transfer_guard = is_copy.then(|| self.transfer_activity().begin_transfer());
        let (response, _) = tokio::time::timeout(
            Duration::from_secs(120),
            self.ordinary_request(OrdinaryRequest::TakeoutPhotos, None, &headers, &bytes),
        )
        .await
        .map_err(|_| TakeoutPostError::Unavailable)?
        .map_err(|_| TakeoutPostError::Unavailable)?;
        if !allowed() {
            return Err(TakeoutPostError::Unavailable);
        }
        if is_copy && (200..300).contains(&response.status) {
            self.transfer_activity()
                .record_transferred_bytes(bytes.len() as u64);
        }
        if is_copy && copy_went_in(response.status, &response.body) {
            self.note_delivery();
        }
        Ok((response.status, response.body))
    }
}

#[cfg(test)]
mod tests {
    use super::is_copy_upload_action;
    use serde_json::json;

    #[test]
    fn only_copy_op_counts_as_transfer_activity() {
        assert!(is_copy_upload_action(&json!({"action": {"op": "copy"}})));
        for non_copy in ["status", "batch", "seal", "cancel", "claim", "finish"] {
            assert!(
                !is_copy_upload_action(&json!({"action": {"op": non_copy}})),
                "op={non_copy} must not activate transfer window"
            );
        }
        assert!(!is_copy_upload_action(&json!({})));
    }
}
