// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A per-user journal target shared by scheme launches and the running app.

use crate::handoff::{acquire_handoff_lock, read_bounded, write_atomic_json, HandoffLock};
use serde::{Deserialize, Serialize};
use std::{fmt, io, path::Path};

const FILE: &str = "journal-target.json";
// A held join path can reach about three times the longest space ref.
const MAX_BYTES: usize = 8 * 1024;

const SOCIAL_JOIN_FILE: &str = "social-join.json";
// A space ref is at most 2048 bytes; JSON framing fits well inside 4 KiB.
const SOCIAL_JOIN_MAX_BYTES: usize = 4 * 1024;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub target: Option<String>,
    pub invalid_notice: bool,
}

/// A held social space invite persisted separately from `journal-target.json`
/// so normal `/app/open/...` links never overwrite or clear it.
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldSocialJoin {
    pub space_ref: Option<String>,
    #[serde(default)]
    pub pending_on_pair: bool,
}

impl fmt::Debug for HeldSocialJoin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeldSocialJoin")
            .field("has_space_ref", &self.space_ref.is_some())
            .field("pending_on_pair", &self.pending_on_pair)
            .finish()
    }
}

pub fn read(root: &Path) -> io::Result<Pending> {
    let bytes = match read_bounded(&root.join(FILE), MAX_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Pending::default()),
        Err(error) => return Err(error),
    };
    let pending: Pending = serde_json::from_slice(&bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid journal target file"))?;
    if pending
        .target
        .as_deref()
        .is_some_and(|t| !observer_model::journal_target::valid_held(t))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid journal target file",
        ));
    }
    Ok(pending)
}

fn update(root: &Path, change: impl FnOnce(&mut Pending)) -> io::Result<()> {
    let _lock = match acquire_handoff_lock(root)? {
        HandoffLock::Held(lock) => lock,
        HandoffLock::Busy => {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "journal target busy",
            ))
        }
    };
    let mut pending = read(root)?;
    change(&mut pending);
    write_atomic_json(&root.join(FILE), &pending, MAX_BYTES)
}

/// `None` requests the invalid-link notice without replacing a held valid link.
pub fn store(root: &Path, target: Option<&str>) -> io::Result<()> {
    if target.is_some_and(|t| !observer_model::journal_target::valid_held(t)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid journal target",
        ));
    }
    update(root, |pending| {
        if let Some(target) = target {
            pending.target = Some(target.to_owned());
        }
        pending.invalid_notice = target.is_none();
    })
}

pub fn take_invalid_notice(root: &Path) -> io::Result<bool> {
    if !read(root)?.invalid_notice {
        return Ok(false);
    }
    let mut notice = false;
    update(root, |pending| {
        notice = pending.invalid_notice;
        pending.invalid_notice = false;
    })?;
    Ok(notice)
}

pub fn clear_used(root: &Path, used: &str) -> io::Result<()> {
    update(root, |pending| {
        if pending.target.as_deref() == Some(used) {
            pending.target = None;
        }
    })
}

/// Unconditionally clear any pending journal target or invalid-link notice from disk,
/// healing corrupt or oversized files without touching held social invites.
pub fn clear(root: &Path) -> io::Result<()> {
    let _lock = match acquire_handoff_lock(root)? {
        HandoffLock::Held(lock) => lock,
        HandoffLock::Busy => {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "journal target busy",
            ));
        }
    };
    write_atomic_json(&root.join(FILE), &Pending::default(), MAX_BYTES)
}

pub fn read_social_join(root: &Path) -> io::Result<HeldSocialJoin> {
    let bytes = match read_bounded(&root.join(SOCIAL_JOIN_FILE), SOCIAL_JOIN_MAX_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(HeldSocialJoin::default());
        }
        Err(error) => return Err(error),
    };
    let mut held: HeldSocialJoin = serde_json::from_slice(&bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid social join file"))?;
    if held
        .space_ref
        .as_deref()
        .is_some_and(|space| !observer_model::journal_target::valid_space(space))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid social join file",
        ));
    }
    if held.space_ref.is_none() {
        held.pending_on_pair = false;
    }
    Ok(held)
}

fn update_social_join(root: &Path, change: impl FnOnce(&mut HeldSocialJoin)) -> io::Result<()> {
    let _lock = match acquire_handoff_lock(root)? {
        HandoffLock::Held(lock) => lock,
        HandoffLock::Busy => {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "social join busy",
            ));
        }
    };
    let mut held = read_social_join(root)?;
    change(&mut held);
    write_atomic_json(&root.join(SOCIAL_JOIN_FILE), &held, SOCIAL_JOIN_MAX_BYTES)
}

/// Durably hold a validated social space reference on disk without touching
/// `journal-target.json`.
pub fn store_social_join(root: &Path, space_ref: &str) -> io::Result<()> {
    if !observer_model::journal_target::valid_space(space_ref) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid social space reference",
        ));
    }
    let _lock = match acquire_handoff_lock(root)? {
        HandoffLock::Held(lock) => lock,
        HandoffLock::Busy => {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "social join busy",
            ));
        }
    };
    let held = HeldSocialJoin {
        space_ref: Some(space_ref.to_owned()),
        pending_on_pair: true,
    };
    write_atomic_json(&root.join(SOCIAL_JOIN_FILE), &held, SOCIAL_JOIN_MAX_BYTES)
}

/// Clear the pre-pairing resume flag while keeping the held space reference on disk.
pub fn clear_social_join_pending_on_pair(root: &Path) -> io::Result<()> {
    update_social_join(root, |held| {
        held.pending_on_pair = false;
    })
}

/// Clear the held social invite only if it still matches the reference that was handed off.
pub fn clear_social_join_used(root: &Path, used_space_ref: &str) -> io::Result<()> {
    update_social_join(root, |held| {
        if held.space_ref.as_deref() == Some(used_space_ref) {
            held.space_ref = None;
            held.pending_on_pair = false;
        }
    })
}

/// Unconditionally discard any held social invite from disk.
pub fn discard_social_join(root: &Path) -> io::Result<()> {
    let _lock = match acquire_handoff_lock(root)? {
        HandoffLock::Held(lock) => lock,
        HandoffLock::Busy => {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "social join busy",
            ));
        }
    };
    write_atomic_json(
        &root.join(SOCIAL_JOIN_FILE),
        &HeldSocialJoin::default(),
        SOCIAL_JOIN_MAX_BYTES,
    )
}

#[cfg(test)]
mod social_join_tests {
    use super::*;

    const SPACE_A: &str =
        "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
    const SPACE_B: &str =
        "at:space/did:web:journal.example.com%3A8443/app.solstone.memory.shared/3lbtb5mvqxk9z";

    #[test]
    fn held_social_join_persists_independently_of_open_targets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(read_social_join(root).unwrap(), HeldSocialJoin::default());

        store_social_join(root, SPACE_A).unwrap();
        let held = read_social_join(root).unwrap();
        assert_eq!(held.space_ref.as_deref(), Some(SPACE_A));
        assert!(held.pending_on_pair);

        // Debug representation never exposes the space ref or DID.
        let debug = format!("{held:?}");
        assert!(!debug.contains("did:plc:"));
        assert!(!debug.contains("at:space/"));
        assert!(debug.contains("has_space_ref: true"));

        // Storing, noticing, and clearing a normal `/app/open/...` target leaves
        // the held social invite untouched.
        store(root, Some("Aa-_~090020")).unwrap();
        store(root, None).unwrap();
        assert!(take_invalid_notice(root).unwrap());
        clear_used(root, "Aa-_~090020").unwrap();
        assert!(read(root).unwrap().target.is_none());
        assert_eq!(
            read_social_join(root).unwrap().space_ref.as_deref(),
            Some(SPACE_A)
        );

        // Clearing pending_on_pair keeps space_ref intact.
        clear_social_join_pending_on_pair(root).unwrap();
        let after_eval = read_social_join(root).unwrap();
        assert_eq!(after_eval.space_ref.as_deref(), Some(SPACE_A));
        assert!(!after_eval.pending_on_pair);

        // A newer invite survives clearing an earlier one.
        store_social_join(root, SPACE_B).unwrap();
        clear_social_join_used(root, SPACE_A).unwrap();
        assert_eq!(
            read_social_join(root).unwrap().space_ref.as_deref(),
            Some(SPACE_B)
        );
        clear_social_join_used(root, SPACE_B).unwrap();
        assert_eq!(read_social_join(root).unwrap(), HeldSocialJoin::default());

        // Discarding clears the held invite without touching an open target.
        store(root, Some("Bb-_~090020")).unwrap();
        store_social_join(root, SPACE_A).unwrap();
        discard_social_join(root).unwrap();
        assert_eq!(read_social_join(root).unwrap(), HeldSocialJoin::default());
        assert_eq!(read(root).unwrap().target.as_deref(), Some("Bb-_~090020"));
    }

    #[test]
    fn clear_heals_stale_and_corrupt_targets_preserves_social_join_and_reports_busy_lock() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        store_social_join(root, SPACE_A).unwrap();
        store(root, Some("Aa-_~090020")).unwrap();
        store(root, None).unwrap();
        clear(root).unwrap();
        let cleared = read(root).unwrap();
        assert!(cleared.target.is_none());
        assert!(!cleared.invalid_notice);
        assert_eq!(
            read_social_join(root).unwrap().space_ref.as_deref(),
            Some(SPACE_A)
        );

        // Corrupt and oversize journal-target.json heal cleanly without failing.
        std::fs::write(root.join(FILE), b"{corrupt").unwrap();
        assert_eq!(read(root).err().unwrap().kind(), io::ErrorKind::InvalidData);
        clear(root).unwrap();
        assert!(read(root).unwrap().target.is_none());
        assert!(!read(root).unwrap().invalid_notice);

        std::fs::write(root.join(FILE), vec![b'a'; MAX_BYTES + 1]).unwrap();
        assert_eq!(read(root).err().unwrap().kind(), io::ErrorKind::InvalidData);
        clear(root).unwrap();
        assert!(read(root).unwrap().target.is_none());

        // Held handoff lock returns WouldBlock instead of racing.
        let held = match acquire_handoff_lock(root).unwrap() {
            HandoffLock::Held(lock) => lock,
            HandoffLock::Busy => panic!("unexpected busy lock"),
        };
        assert_eq!(clear(root).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        drop(held);
        assert_eq!(
            read_social_join(root).unwrap().space_ref.as_deref(),
            Some(SPACE_A)
        );
    }

    #[test]
    fn social_join_revalidates_on_write_and_read_and_respects_lock() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        for invalid in [
            "",
            "/app/experiences/?join=x",
            "at:space/did:key:bad/app.solstone.memory.shared/3l",
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/other.collection/3l",
        ] {
            let err = store_social_join(root, invalid).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            assert!(!err.to_string().contains("did:"));
        }

        store_social_join(root, SPACE_A).unwrap();
        let held = match acquire_handoff_lock(root).unwrap() {
            HandoffLock::Held(lock) => lock,
            HandoffLock::Busy => panic!("unexpected busy lock"),
        };
        assert_eq!(
            store_social_join(root, SPACE_B).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(
            discard_social_join(root).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(held);
        assert_eq!(
            read_social_join(root).unwrap().space_ref.as_deref(),
            Some(SPACE_A)
        );

        // Corrupt JSON, invalid persisted space_ref, unknown field, and oversize file fail closed.
        for bad in [
            br#"{"space_ref":"not-a-space"}"#.as_slice(),
            br#"{"space_ref":null,"extra":true}"#.as_slice(),
            b"{not json".as_slice(),
        ] {
            std::fs::write(root.join(SOCIAL_JOIN_FILE), bad).unwrap();
            assert_eq!(
                read_social_join(root).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        std::fs::write(
            root.join(SOCIAL_JOIN_FILE),
            vec![b'a'; SOCIAL_JOIN_MAX_BYTES + 1],
        )
        .unwrap();
        assert_eq!(
            read_social_join(root).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );

        // Discard recovers cleanly from a corrupt file.
        discard_social_join(root).unwrap();
        assert_eq!(read_social_join(root).unwrap(), HeldSocialJoin::default());
    }
}

#[cfg(all(test, feature = "transport-tests"))]
mod tests {
    use super::*;

    #[test]
    fn held_link_survives_notice_and_a_newer_arrival_survives_consumption() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(read(root).unwrap().target.is_none());
        store(root, Some("Aa-_~090020")).unwrap();
        store(root, None).unwrap();
        assert!(take_invalid_notice(root).unwrap());
        assert!(!take_invalid_notice(root).unwrap());
        assert_eq!(read(root).unwrap().target.as_deref(), Some("Aa-_~090020"));
        store(root, Some("Bb")).unwrap();
        clear_used(root, "Aa-_~090020").unwrap();
        assert_eq!(read(root).unwrap().target.as_deref(), Some("Bb"));
        clear_used(root, "Bb").unwrap();
        assert!(read(root).unwrap().target.is_none());

        let space = format!(
            "at:space/did:web:{}/app.solstone.memory.shared/3lbtb5mvqxk2c",
            "a".repeat(1990)
        );
        let observer_model::journal_target::Ingress::Join(join) =
            observer_model::journal_target::classify(&format!(
                "solstone://social/join?space={space}"
            ))
        else {
            panic!("valid invite refused");
        };
        store(root, Some(&join)).unwrap();
        assert_eq!(read(root).unwrap().target.as_deref(), Some(join.as_str()));
        clear_used(root, &join).unwrap();
        assert!(read(root).unwrap().target.is_none());
        assert!(store(root, Some("/app/experiences/?join=x")).is_err());
    }

    #[test]
    fn failed_or_busy_store_preserves_the_incumbent_and_bounded_reads_refuse_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        store(root, Some("incumbent")).unwrap();
        assert!(store(root, Some("bad/")).is_err());
        let held = match acquire_handoff_lock(root).unwrap() {
            HandoffLock::Held(lock) => lock,
            HandoffLock::Busy => panic!("unexpected busy lock"),
        };
        assert_eq!(
            store(root, Some("later")).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(held);
        assert_eq!(read(root).unwrap().target.as_deref(), Some("incumbent"));
        std::fs::write(root.join(FILE), vec![b'a'; MAX_BYTES + 1]).unwrap();
        assert_eq!(read(root).err().unwrap().kind(), io::ErrorKind::InvalidData);
    }
}
