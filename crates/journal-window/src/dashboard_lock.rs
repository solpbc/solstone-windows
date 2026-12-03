// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::time::{Duration, Instant};

/// One mounted journal window. Admission is never written to disk.
#[derive(Default)]
pub struct Admission {
    admitted: bool,
    away: Option<Instant>,
    timeout: Option<Duration>,
    generation: u64,
    prompting: bool,
}

impl Admission {
    pub fn prompting(&self) -> bool {
        self.prompting
    }
    pub fn unlocked(&self) -> bool {
        self.admitted
    }
    pub fn covered(&self) -> bool {
        !self.admitted || self.away.is_some()
    }
    pub fn document_changed(&mut self) {
        self.cancel_prompt();
        self.timeout = None;
    }
    fn cancel_prompt(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.prompting = false;
    }
    pub fn lock(&mut self) {
        self.cancel_prompt();
        self.admitted = false;
    }
    pub fn begin_prompt(&mut self) -> Option<u64> {
        if self.prompting || self.admitted {
            return None;
        }
        self.prompting = true;
        Some(self.generation)
    }
    pub fn finish_prompt(&mut self, ticket: u64, verified: bool) -> Option<bool> {
        if !self.prompting || self.generation != ticket {
            return None;
        }
        self.cancel_prompt();
        self.admitted = verified;
        self.away = None;
        Some(verified)
    }
    pub fn set_interval(&mut self, seconds: u64) {
        self.timeout = Some(Duration::from_secs(seconds));
    }
    pub fn focus(&mut self, focused: bool, now: Instant) {
        if !self.admitted {
            return;
        }
        if !focused {
            self.away.get_or_insert(now);
        }
        if self.away.is_some_and(|left| {
            now.duration_since(left) >= self.timeout.unwrap_or(Duration::from_secs(300))
        }) {
            self.lock();
        }
        if focused {
            self.away = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn admitted() -> Admission {
        let mut state = Admission::default();
        let ticket = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(ticket, true), Some(true));
        state
    }
    #[test]
    fn absence_conceals_immediately_and_expires_at_the_boundary() {
        let now = Instant::now();
        let mut state = admitted();
        state.focus(false, now);
        assert!(state.covered());
        state.focus(true, now + Duration::from_secs(299));
        assert!(!state.covered());
        state.set_interval(60);
        state.focus(false, now);
        state.focus(true, now + Duration::from_secs(60));
        assert!(!state.unlocked());
    }
    #[test]
    fn superseded_prompt_cannot_admit_and_a_fresh_prompt_can() {
        let mut state = Admission::default();
        let first = state.begin_prompt().unwrap();
        assert!(state.begin_prompt().is_none());
        state.lock();
        let second = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(first, true), None);
        state.document_changed();
        assert_eq!(state.finish_prompt(second, true), None);
        let third = state.begin_prompt().unwrap();
        state.focus(false, Instant::now());
        assert_eq!(state.finish_prompt(third, true), Some(true));
        state.set_interval(0);
        state.focus(false, Instant::now());
        assert!(!state.unlocked());
    }
}
