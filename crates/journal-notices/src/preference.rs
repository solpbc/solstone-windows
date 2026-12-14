// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Local alert opt-in, per pairing. Absent means off. The file stores a hash,
//! not the pairing binding.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    on: BTreeMap<String, bool>,
}

fn key(binding: &str) -> String {
    let digest = Sha256::digest(binding.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Preferences {
    pub fn allows(&self, binding: &str) -> bool {
        self.on.get(&key(binding)).copied().unwrap_or(false)
    }

    pub fn set(&mut self, binding: &str, on: bool) {
        self.on.insert(key(binding), on);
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
    fn a_new_pairing_stays_off_and_does_not_copy_another() {
        let mut prefs = Preferences::default();
        assert!(!prefs.allows("pairing-a"));
        assert!(!prefs.allows("pairing-b"));
        prefs.set("pairing-a", true);
        assert!(prefs.allows("pairing-a"));
        assert!(!prefs.allows("pairing-b"));
        let document = prefs.document();
        assert!(!document.contains("pairing-a"));
        assert!(!document.contains("client_cert_sha256"));
    }
}
