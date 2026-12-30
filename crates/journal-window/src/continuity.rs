// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One page per window. Page sequence numbers restart with a document. A
//! settlement answers a *host* sequence and never overrides Windows Hello.
use serde_json::{json, Value};
use std::sync::LazyLock;

pub const CONTRACT: &str =
    include_str!("../../../contracts/journal-web-host/continuity-host-contract.json");
static WORDS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(CONTRACT).expect("continuity contract"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ready,
    Settled { verified: bool },
    Blocked,
    Refused,
}

/// Only report what this host observed, never an inferred network cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageFailure {
    Preview,
    Renderer,
    Timeout,
    Unverified,
}

#[derive(Default, Debug)]
pub struct Page {
    document: Option<String>,
    seen: u64,
    sequence: u64,
    hidden: bool,
    screen_lock: bool,
    waiting: bool,
    showing: u64,
    failure: Option<PageFailure>,
    frame_failed: bool,
    recovering: bool,
    available: Option<bool>,
}

impl Page {
    pub fn hidden(&self) -> bool {
        self.hidden
    }
    pub fn retired(&self) -> bool {
        self.hidden && self.document.is_none()
    }
    pub fn covered(&self) -> bool {
        self.hidden || self.waiting || self.frame_failed
    }
    /// A failed preview says nothing about authentication. Keep the
    /// opaque cover until a fresh preview of the admitted page succeeds.
    pub fn frame_failed(&mut self) {
        self.frame_failed = !self.hidden;
    }
    pub fn retry_frame(&mut self) -> bool {
        !self.hidden && std::mem::take(&mut self.frame_failed)
    }
    /// A second loss before settlement needs an explicit retry.
    pub fn recover_renderer(&mut self) -> bool {
        if self.recovering {
            self.navigation();
            self.waiting = true;
            self.failure = Some(PageFailure::Renderer);
            false
        } else {
            self.recovering = true;
            true
        }
    }
    pub fn navigation(&mut self) {
        *self = Self {
            waiting: self.waiting || self.screen_lock,
            recovering: self.recovering,
            screen_lock: self.screen_lock,
            showing: self.showing.wrapping_add(1),
            ..Self::default()
        };
    }
    pub fn screen_locked(&mut self) -> Option<Value> {
        if self.document.is_some() || self.waiting {
            self.waiting = true;
            self.screen_lock = true;
            self.showing = self.showing.wrapping_add(1);
            return self.retry();
        }
        None
    }
    /// Only the injected top-frame adapter can identify one of the local
    /// fallback documents or an older lock-aware shell. Neither speaks v2.
    pub fn cold_document(&mut self, local: bool) {
        if self.document.is_none() && !self.hidden {
            self.waiting = false;
            self.failure = None;
            self.screen_lock &= local;
        }
    }
    pub fn deadline(&self) -> Option<u64> {
        (self.waiting && !self.hidden).then_some(self.showing)
    }
    pub fn silent(&mut self, showing: u64) -> bool {
        if self.deadline() == Some(showing) {
            self.failure.get_or_insert(PageFailure::Timeout);
            return true;
        }
        false
    }
    pub fn offline(&self) -> bool {
        self.failure().is_some()
    }

    pub fn failure(&self) -> Option<PageFailure> {
        if self.frame_failed {
            Some(PageFailure::Preview)
        } else if self.waiting {
            self.failure
        } else {
            None
        }
    }

    /// Covered only until the page answers, with nothing to say yet.
    pub fn returning(&self) -> bool {
        self.covered() && !self.offline()
    }

    pub fn message(&mut self, document: &str, message: &Value) -> Option<Action> {
        if self.retired()
            || message["version"] != WORDS["messageVersion"]
            || message["session"] != document
            || self.document.as_deref().is_some_and(|d| d != document)
            || message["id"].as_str()?.is_empty()
        {
            return None;
        }
        let seq = message["sequence"].as_u64()?;
        if seq <= self.seen || seq > 9_007_199_254_740_991 {
            return None;
        }
        let kind = &message["type"];
        let action = if kind == &WORDS["ready"] {
            self.document = Some(document.to_owned());
            Action::Ready
        } else if self.document.is_none() {
            return None;
        } else if kind == &WORDS["settled"]
            && WORDS["settledStates"]
                .as_array()?
                .contains(&message["state"])
        {
            let current = !self.hidden && message["answers"].as_u64()? == self.sequence;
            let verified = current && message["state"] != "unverified";
            if verified {
                self.recovering = false;
            }
            if current && self.waiting {
                self.waiting = !verified;
                self.screen_lock &= !verified;
                self.failure = (!verified).then_some(PageFailure::Unverified);
            }
            Action::Settled { verified }
        } else if kind == &WORDS["wake"] && !self.hidden {
            match message["reason"].as_str()? {
                "blocked" => Action::Blocked,
                "refused" => Action::Refused,
                _ => return None,
            }
        } else {
            return None;
        };
        self.seen = seq;
        Some(action)
    }

    fn state(&mut self, visibility: &str) -> Option<Value> {
        let session = self.document.as_deref()?;
        self.sequence += 1;
        let availability = match self.available {
            Some(true) => "available",
            Some(false) => "unavailable",
            None => "unknown",
        };
        Some(
            json!({"version":WORDS["messageVersion"],"session":session,"sequence":self.sequence,"visibility":visibility,"screenLocked":self.screen_lock,"availability":availability}),
        )
    }
    pub fn hide(&mut self) -> Option<Value> {
        self.document.as_ref()?;
        self.hidden = true;
        self.frame_failed = false;
        self.waiting = true;
        self.failure = None;
        self.state("hidden")
    }
    pub fn show(&mut self) -> Option<Value> {
        if !self.hidden || self.document.is_none() {
            return None;
        }
        self.hidden = false;
        self.showing = self.showing.wrapping_add(1);
        self.retry()
    }
    pub fn retire(&mut self) -> Option<Value> {
        self.hidden = true;
        self.frame_failed = false;
        self.waiting = true;
        let state = self.state("retired");
        self.document = None;
        state
    }
    pub fn retry(&mut self) -> Option<Value> {
        if self.hidden {
            return None;
        }
        self.available = None;
        self.state("visible")
    }
    pub fn connection(&mut self, available: bool) -> Option<Value> {
        if self.hidden || self.available == Some(available) {
            return None;
        }
        self.available = Some(available);
        self.state("visible")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_retry_never_overrides_a_new_lock_or_a_hide() {
        let mut page = Page {
            document: Some("doc".into()),
            ..Default::default()
        };
        page.frame_failed();
        assert!(page.covered() && page.offline());
        assert_eq!(page.failure(), Some(PageFailure::Preview));
        assert!(page.retry_frame() && !page.covered());
        page.frame_failed();
        page.screen_locked();
        assert!(page.retry_frame() && page.covered());
        page.frame_failed();
        page.hide();
        assert!(!page.retry_frame() && page.covered());
    }
    #[test]
    fn a_kept_page_comes_back_under_a_cover_with_nothing_to_say() {
        let mut page = Page {
            document: Some("doc".into()),
            ..Default::default()
        };
        assert!(!page.returning());
        page.hide();
        assert!(page.returning());
        page.show();
        assert!(page.covered() && page.returning());
        let showing = page.deadline().unwrap();
        assert!(page.silent(showing));
        assert_eq!(page.failure(), Some(PageFailure::Timeout));
        assert!(page.covered() && !page.returning());
    }
    #[test]
    fn one_automatic_recovery_until_a_current_answer() {
        let mut page = Page::default();
        assert!(page.recover_renderer());
        page.navigation();
        assert!(!page.recover_renderer());
        assert_eq!(page.failure(), Some(PageFailure::Renderer));
        assert!(page.offline() && page.covered());
        page.navigation();
        page.document = Some("doc".into());
        page.retry();
        let answer = json!({"type":"continuity.settled","session":"doc","version":1,"id":"q","sequence":1,"answers":1,"state":"content"});
        page.message("doc", &answer);
        assert!(!page.covered());
        assert!(page.recover_renderer());
    }
    #[test]
    fn journal_examples() {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../contracts/journal-web-host/conformance/continuity-cases.json"
        ))
        .unwrap();
        let session = cases["session"].as_str().unwrap();
        for row in cases["page_to_host"].as_array().unwrap() {
            // Frame and origin are checked by the injected adapter before the channel.
            if row.get("frame").is_some() || row.get("origin").is_some() {
                continue;
            }
            let mut page = Page {
                sequence: row["host_sequence"].as_u64().unwrap_or(1),
                seen: if row["document"] == "next" {
                    0
                } else {
                    row["seen_sequence"].as_u64().unwrap_or_default()
                },
                document: Some(
                    if row["document"] == "previous" {
                        "replaced"
                    } else {
                        session
                    }
                    .to_owned(),
                ),
                hidden: row["host_visibility"] == "preparing",
                waiting: true,
                ..Page::default()
            };
            let result = page.message(session, &row["message"]);
            assert_eq!(result.is_some(), row["accept"], "{}", row["name"]);
            if let Some(expect) = row["reveals"].as_bool() {
                assert_eq!(!page.covered(), expect, "{}", row["name"]);
            }
        }
    }
    #[test]
    fn stale_deadlines_and_local_invite_or_offline_retries() {
        let mut page = Page {
            document: Some("kept".into()),
            ..Default::default()
        };
        page.hide();
        page.show();
        let old = page.deadline().unwrap();
        page.hide();
        page.show();
        assert!(!page.silent(old));
        assert!(!page.offline());
        let current = page.deadline().unwrap();
        assert!(page.silent(current));
        assert_eq!(page.retry().unwrap()["session"], "kept");
        page.cold_document(true);
        assert!(page.covered());
        page.screen_locked();
        for _ in 0..3 {
            page.navigation();
            assert!(!page.silent(current));
            assert!(page.covered());
            page.cold_document(true);
            assert!(!page.covered());
        }
        page.navigation();
        assert!(page.covered());
        page.cold_document(false);
        assert!(!page.covered());
    }

    #[test]
    fn renderer_loss_and_screen_lock_require_the_replacement_to_answer() {
        let mut page = Page::default();
        let mut ready =
            json!({"type":"continuity.ready","session":"a","version":1,"id":"a","sequence":1});
        page.message("a", &ready);
        page.hide();
        page.screen_locked();
        page.show();
        page.navigation();
        assert!(page.covered());
        assert!(page.silent(page.deadline().unwrap()) && page.offline());
        assert!(page.retry().is_none());
        ready["session"] = json!("b");
        page.message("b", &ready);
        let first = page.retry().unwrap();
        assert_eq!(first["screenLocked"], true);
        let second = page.screen_locked().unwrap();
        let mut answer = json!({"type":"continuity.settled","session":"b","version":1,"id":"q","sequence":2,"answers":first["sequence"],"state":"content"});
        page.message("b", &answer);
        assert!(page.covered());
        answer["answers"] = second["sequence"].clone();
        answer["state"] = json!("locked");
        answer["sequence"] = json!(3);
        page.message("b", &answer);
        assert!(!page.covered());
        assert_eq!(page.retry().unwrap()["screenLocked"], false);
    }

    #[test]
    fn only_current_return_can_clear_the_fence() {
        let mut page = Page::default();
        assert!(page.hide().is_none());
        let mut msg =
            json!({"type":"continuity.ready","session":"doc","version":1,"id":"a","sequence":1});
        assert_eq!(page.message("doc", &msg), Some(Action::Ready));
        page.connection(true);
        page.hide();
        assert!(page.connection(false).is_none());
        let show = page.show().unwrap();
        assert_eq!(show["availability"], "unknown");
        msg["type"] = json!("continuity.settled");
        msg["state"] = json!("content");
        msg["answers"] = json!(1);
        msg["sequence"] = json!(2);
        page.message("doc", &msg);
        assert!(page.covered());
        msg["answers"] = show["sequence"].clone();
        msg["sequence"] = json!(3);
        msg["state"] = json!("unverified");
        page.message("doc", &msg);
        assert!(page.covered() && page.offline());
        assert_eq!(page.failure(), Some(PageFailure::Unverified));
        msg["sequence"] = json!(4);
        msg["state"] = json!("locked");
        page.message("doc", &msg);
        assert!(!page.covered());
        page.connection(false);
        assert!(!page.covered());
        page.retire();
        assert!(page.retired());
        msg["type"] = json!("continuity.ready");
        msg["sequence"] = json!(5);
        assert_eq!(page.message("doc", &msg), None);
        assert!(page.show().is_none());
        assert!(page.covered());
    }
}
