// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Local alert opt-in, per pairing. Absent means off. The file stores a hash,
//! not the pairing binding.

use std::collections::BTreeMap;

use crate::keys::binding_hash;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    on: BTreeMap<String, bool>,
}

impl Preferences {
    pub fn allows(&self, binding: &str) -> bool {
        !binding.is_empty()
            && self
                .on
                .get(&binding_hash(binding))
                .copied()
                .unwrap_or(false)
    }

    pub fn set(&mut self, binding: &str, on: bool) {
        if !binding.is_empty() {
            self.on.insert(binding_hash(binding), on);
        }
    }

    /// Retain only `binding`'s entry, returning `true` when foreign keys were dropped.
    pub fn retain_binding(&mut self, binding: &str) -> bool {
        let keep = binding_hash(binding);
        let before = self.on.len();
        self.on.retain(|key, _| key == &keep);
        self.on.len() != before
    }

    pub fn is_empty(&self) -> bool {
        self.on.is_empty()
    }

    pub fn document(&self) -> String {
        serde_json::to_string(&self.on).unwrap_or_else(|_| "{}".to_owned())
    }

    pub fn load(document: &str) -> Self {
        let on = serde_json::from_str(document).unwrap_or_default();
        Self { on }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_isolate_pairings_and_retain_strips_foreign_entries() {
        let mut prefs = Preferences::default();
        assert!(!prefs.allows("pairing-a"));
        prefs.set("pairing-a", true);
        prefs.set("pairing-b", true);
        assert!(prefs.allows("pairing-a"));
        assert!(!prefs.document().contains("pairing-a"));

        assert!(prefs.retain_binding("pairing-a"));
        assert!(prefs.allows("pairing-a"));
        assert!(!prefs.allows("pairing-b"));
        assert!(!prefs.retain_binding("pairing-a"));
    }
}
