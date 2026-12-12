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
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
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
        Ok((response.status, response.body))
    }
}
