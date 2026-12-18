// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use rcgen::{CertificateParams, KeyPair};
pub(crate) fn direct(n: u8) -> Direct {
    let ca_key = KeyPair::generate().unwrap();
    let ca = CertificateParams::default().self_signed(&ca_key).unwrap();
    let key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::default()
        .signed_by(&key, &ca, &ca_key)
        .unwrap()
        .der()
        .to_vec();
    Direct {
        identity: Identity {
            jid: spl_core::relay_window::jid_from_spki(&ca_key.public_key_der()).unwrap(),
            handle: [n; 16],
            cid: spl_core::ca::sha256(&leaf),
        },
        ca: ca.der().to_vec(),
        leaf,
        private_key: key.serialize_der(),
        device: [n; 32],
        addresses: vec![Ipv4Addr::LOCALHOST],
        port: 64321,
        hosted: None,
        local: false,
    }
}

pub(crate) fn profile() -> tempfile::TempDir {
    #[cfg(windows)]
    return tempfile::tempdir_in(platform_win::private_file::local_root().unwrap()).unwrap();
    #[cfg(not(windows))]
    tempfile::tempdir().unwrap()
}

fn provision(slot: &mut Slot, to: State) -> Snapshot {
    let before = slot.load().unwrap();
    let data = direct(5);
    let id = data.identity.clone();
    let staged = slot.stage(before, data).unwrap();
    if to == State::Unconfirmed {
        return staged;
    }
    let approved = slot.apply(staged, &id, Action::Approve).unwrap();
    if to == State::Approved {
        return approved;
    }
    slot.apply(approved, &id, Action::TrafficOk).unwrap()
}

#[test]
fn only_allowed_transitions_can_change_the_exact_saved_state() {
    use Action::*;
    use State::*;
    for from in [Unconfirmed, Approved, Confirmed] {
        for action in [Approve, Mismatch, Abandon, TrafficOk, Revoked] {
            let root = profile();
            let mut slot = Slot::at(root.path()).unwrap();
            let written = provision(&mut slot, from);
            let id = written.identity().unwrap().clone();
            let mut slot = Slot::at(root.path()).unwrap();
            let saved = slot.load().unwrap();
            assert!(saved.identity() == Some(&id) && saved.state() == Some(from));
            assert_eq!(slot.proof(&saved).is_ok(), from != Unconfirmed);
            assert_eq!(slot.confirmed(&saved).is_ok(), from == Confirmed);
            let bytes = fs::read(&slot.path).unwrap();
            let result = slot.apply(saved, &id, action);
            let expected = match (from, action) {
                (Unconfirmed, Approve) => Some(Approved),
                (Approved, TrafficOk) => Some(Confirmed),
                (Unconfirmed, Mismatch | Abandon)
                | (Approved, Abandon | Revoked)
                | (Confirmed, Revoked) => None,
                _ => {
                    assert!(result.is_err());
                    assert!(fs::read(&slot.path).unwrap() == bytes);
                    continue;
                }
            };
            assert!(result.unwrap().state() == expected);
            let stored = slot.load().unwrap();
            assert_eq!(stored.state(), expected);
            assert_eq!(stored.was_revoked(), action == Revoked);
        }
    }
}

#[test]
fn legacy_pairing_can_follow_only_a_verified_keyed_vacancy() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let first = provision(&mut slot, State::Confirmed);
    let mut credential = public_credential(&direct(3));
    credential.client_key_pem = "test-key".into();
    let legacy = credential::PairedState {
        credential: Some(credential),
        ..Default::default()
    };
    assert!(legacy.save(&slot.path).is_err());
    assert!(slot.current(&first));
    slot.disconnect_revision(first.revision().unwrap()).unwrap();
    let vacant = fs::read(&slot.path).unwrap();
    assert!(credential::PairedState::metadata_for_pair(&slot.path)
        .unwrap()
        .is_none());
    let mut damaged = vacant.clone();
    damaged.truncate(PREFIX.len() + 1);
    fs::write(&slot.path, &damaged).unwrap();
    assert!(legacy.save(&slot.path).is_err());
    assert_eq!(fs::read(&slot.path).unwrap(), damaged);
    fs::write(&slot.path, vacant).unwrap();
    // An intervening new invitation cannot be overwritten by an older reply.
    let next = provision(&mut slot, State::Unconfirmed);
    assert!(legacy.save(&slot.path).is_err());
    assert!(slot.current(&next));
    let id = next.identity().unwrap().clone();
    slot.apply(next, &id, Action::Mismatch).unwrap();
    legacy.save(&slot.path).unwrap();
    assert!(credential::PairedState::load(&slot.path)
        .unwrap()
        .is_paired());
}

#[test]
fn stale_approvals_proofs_and_vacancies_are_not_reusable() {
    let root = profile();
    let mut a = Slot::at(root.path()).unwrap();
    let mut b = Slot::at(root.path()).unwrap();
    let first = a.load().unwrap();
    let staged = provision(&mut b, State::Unconfirmed);
    let id = staged.identity().unwrap().clone();
    let stale = a.load().unwrap();
    let approved = b.apply(staged, &id, Action::Approve).unwrap();
    assert!(a.apply(stale, &id, Action::Approve).is_err());
    let proof = a.load().unwrap();
    b.apply(approved, &id, Action::Revoked).unwrap();
    assert!(a.proof(&proof).is_err());
    assert!(a.stage(first, direct(2)).is_err());
    let empty = a.load().unwrap();
    let next = provision(&mut b, State::Unconfirmed);
    let id = next.identity().unwrap().clone();
    b.apply(next, &id, Action::Mismatch).unwrap();
    assert!(a.stage(empty, direct(3)).is_err());
    let live = provision(&mut a, State::Confirmed);
    let mut wrong = live.identity().unwrap().clone();
    wrong.handle[0] ^= 1;
    assert!(a.apply(live, &wrong, Action::Revoked).is_err());
    assert!(a.load().unwrap().state() == Some(State::Confirmed));
}

#[test]
fn refuse_uncertain_publication_and_require_fresh_open() {
    for fault in [Fault::BeforeRename, Fault::BeforeFlush, Fault::Substitute] {
        let root = profile();
        let mut slot = Slot::at(root.path()).unwrap();
        let saved = provision(&mut slot, State::Approved);
        let id = saved.identity().unwrap().clone();
        let old = slot.load().unwrap();
        slot.fault = Some(fault);
        assert!(slot.apply(saved, &id, Action::TrafficOk).is_err());
        assert!(slot.proof(&old).is_err());
        let restart = Slot::at(root.path()).unwrap();
        let state = restart.load().unwrap();
        assert!(state.identity() == Some(&id));
        assert!(
            state.state()
                == Some(if fault == Fault::BeforeRename {
                    State::Approved
                } else {
                    State::Confirmed
                })
        );
    }
}

#[test]
fn legacy_recovery_cannot_replace_sealed_or_damaged_state() {
    use credential::PairedState;
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let recovery = PairedState {
        setup_history_unavailable: true,
        ..Default::default()
    };
    let check = |path: &Path| {
        let before = fs::read(path).unwrap();
        assert!(PairedState::load(path).is_err());
        assert!(recovery.save(path).is_err());
        assert!(PairedState::set_aside_refused_client_key(path).is_err());
        assert!(before == fs::read(path).unwrap());
    };
    let active = provision(&mut slot, State::Unconfirmed);
    check(&slot.path);
    let id = active.identity().unwrap().clone();
    slot.apply(active, &id, Action::Mismatch).unwrap();
    check(&slot.path);
    for input in [
        b"{unreadable pairing".as_slice(),
        PREFIX,
        &[],
        &vec![1; LIMIT as usize + 1],
    ] {
        fs::write(&slot.path, input).unwrap();
        check(&slot.path);
        assert!(slot.load().is_err());
    }
}

#[test]
fn refuse_legacy_or_recovery_evidence_arriving_after_probe() {
    for which in 0..3 {
        let root = profile();
        let mut slot = Slot::at(root.path()).unwrap();
        let before = slot.load().unwrap();
        let path = match which {
            0 => credential::refused_pairing_path(&slot.path),
            1 => credential::key_recovery_evidence_path(&slot.path),
            _ => slot.path.clone(),
        };
        fs::write(&path, b"{}").unwrap();
        assert!(slot.stage(before, direct(1)).is_err());
        assert!(slot.load().is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{}");
    }
}

#[test]
fn another_process_excludes_all_writers() {
    const CHILD: &str = "SOLSTONE_TEST_LOCK_ROOT";
    if let Some(root) = std::env::var_os(CHILD) {
        // Only probe a test-owned temporary profile.
        let root = PathBuf::from(root);
        assert!(root.join("lock-test").is_file());
        let slot = Slot::at(&root).unwrap();
        let _writer = super::super::writer(&slot.path).unwrap();
        println!("writer held");
        io::stdout().flush().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            io::stdin().read_line(&mut String::new()).unwrap();
            let _ = tx.send(());
        });
        rx.recv_timeout(std::time::Duration::from_secs(15)).unwrap();
        return;
    }
    use std::io::BufRead;
    use std::process::Stdio;
    let root = profile();
    fs::write(root.path().join("lock-test"), []).unwrap();
    let mut slot = Slot::at(root.path()).unwrap();
    let vacancy = slot.load().unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "credential::keyed::slot::tests::another_process_excludes_all_writers",
            "--nocapture",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .env(CHILD, root.path())
        .spawn()
        .unwrap();
    struct Reap(std::process::Child);
    impl Drop for Reap {
        fn drop(&mut self) {
            if !matches!(self.0.try_wait(), Ok(Some(_))) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }
    let mut reap = Reap(child);
    let child = &mut reap.0;
    let output = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in io::BufReader::new(output).lines() {
            if line.unwrap().ends_with("writer held") {
                tx.send(()).unwrap();
            }
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
    assert!(slot.stage(vacancy, direct(1)).is_err());
    assert!(credential::PairedState::default().save(&slot.path).is_err());
    assert!(credential::PairedState::set_aside_refused_client_key(&slot.path).is_err());
    assert!(!slot.path.exists());
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    reader.join().unwrap();
    provision(&mut slot, State::Unconfirmed);
}

thread_local! {
    pub(super) static SEALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static UNSEALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static STAGE_COLLISIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static STAGE_SEQ_OVERRIDE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

#[test]
fn readback_uses_the_verified_handle_only() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let before = slot.load().unwrap();
    let data = direct(1);
    let id = data.identity.clone();
    slot.fault = Some(Fault::RemoveAfterVerification);
    let written = slot.stage(before, data).unwrap();
    assert!(!slot.path.exists());
    assert!(written.identity() == Some(&id));
    assert!(written.state() == Some(State::Unconfirmed));
    assert!(!slot.current(&written));
    assert!(slot.apply(written, &id, Action::Approve).is_err());
}

#[test]
fn missing_publication_and_oversized_serialization_grant_nothing() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let before = slot.load().unwrap();
    let mut large = direct(1);
    large.private_key = vec![255; LIMIT as usize];
    let calls = SEALS.get();
    assert!(slot.stage(before, large).is_err());
    assert_eq!(SEALS.get(), calls);
    assert!(!slot.path.exists());
    slot.fault = Some(Fault::Disappear);
    let before = slot.load().unwrap();
    assert!(slot.stage(before, direct(1)).is_err());
    assert_eq!(SEALS.get(), calls + 1);
}

#[cfg(windows)]
#[test]
#[ignore = "requires isolated Windows accounts and two machines"]
fn native_copy_control() {
    use credential::{DpapiProtector, ProtectionError, Protector};
    let mode = std::env::var("TEST_COPY_MODE").unwrap();
    let artifact = PathBuf::from(std::env::var_os("TEST_COPY_ARTIFACT").unwrap());
    let dir = profile();
    let mut control = Slot::at(dir.path()).unwrap();
    provision(&mut control, State::Approved);
    let saved = control.load().unwrap();
    assert!(control.proof(&saved).is_ok());
    let read = || fs::read(&artifact).unwrap();
    if mode == "publish" {
        let bytes = fs::read(&control.path).unwrap();
        File::create_new(&artifact)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
        assert!(read() == bytes);
        return;
    }
    let bytes = read();
    let digest = std::env::var("TEST_COPY_SHA256").unwrap();
    assert_eq!(
        credential::hex_lower(&spl_core::ca::sha256(&bytes)),
        digest.to_lowercase()
    );
    let outer = DpapiProtector.unprotect(bytes.strip_prefix(PREFIX).unwrap());
    if mode == "another-machine" {
        assert!(matches!(outer, Err(ProtectionError::Refused)));
        return;
    }
    let inner = Zeroizing::new(outer.unwrap());
    let clear = DpapiProtector.unprotect(&inner);
    if mode == "another-user" {
        assert!(matches!(clear, Err(ProtectionError::Refused)));
        return;
    }
    assert_eq!(mode, "restart");
    let clear = Zeroizing::new(clear.unwrap());
    let record: Record = serde_json::from_slice(&clear).unwrap();
    assert!(matches!(record,Record::Paired{state:State::Approved, direct, ..} if direct.valid()));
}

fn hosted() -> Direct {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD as enc, Engine};
    let mut data = direct(7);
    let jid = &data.identity.jid;
    let uuid = "12345678-1234-7000-8000-123456789abc";
    let header = serde_json::json!({"alg":"EdDSA","typ":"JWT","kid":uuid});
    let claims = serde_json::json!({"ver":2,"scope":"session.dial","iss":"relay.example",
        "sub":format!("instance:{jid}"),"instance_id":jid,"aud":"spl-relay","iat":1,"exp":100,"jti":uuid});
    let token = format!(
        "{}.{}.{}",
        enc.encode(header.to_string()),
        enc.encode(claims.to_string()),
        enc.encode([0u8; 64])
    );
    let origin = "https://relay.example";
    let mut bundle = vec![2];
    for value in [origin, &token] {
        bundle.extend((value.len() as u16).to_be_bytes());
        bundle.extend(value.as_bytes());
    }
    bundle.extend(100u64.to_be_bytes());
    data.addresses.clear();
    data.port = 0;
    data.hosted = Some(Hosted {
        origin: origin.to_string(),
        bundle,
    });
    data
}

#[test]
fn routes_are_validated_before_staging() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let mut wrong = hosted();
    wrong.hosted.as_mut().unwrap().origin = "https://other.example".to_string();
    let mut invalid = direct(1);
    invalid.port = 0;
    let mut foreign = direct(1);
    foreign.identity.cid[0] ^= 1;
    let mut local = direct(1);
    local.local = true;
    local.addresses = vec![Ipv4Addr::new(192, 0, 2, 10)];
    for data in [wrong, invalid, foreign, local] {
        let vacant = slot.load().unwrap();
        assert!(slot.stage(vacant, data).is_err());
        assert!(!slot.path.exists());
    }
    let vacant = slot.load().unwrap();
    slot.stage(vacant, hosted()).unwrap();
    assert!(slot.load().unwrap().state() == Some(State::Unconfirmed));
}

#[cfg(windows)]
#[test]
fn inherited_acl_and_second_name_are_refused() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    provision(&mut slot, State::Confirmed);
    let original = fs::read(&slot.path).unwrap();
    let alias = root.path().join("alias");
    fs::hard_link(&slot.path, &alias).unwrap();
    assert!(slot.load().is_err());
    fs::remove_file(&alias).unwrap();
    assert!(slot.load().is_ok());
    fs::remove_file(&slot.path).unwrap();
    fs::write(&slot.path, original).unwrap();
    assert!(slot.load().is_err());
    assert!(has_prefix(&slot.path));
}

#[test]
fn slot_operations_avoid_redundant_unseals() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let before = slot.load().unwrap();

    let u0 = UNSEALS.get();
    let staged = slot.stage(before, direct(9)).unwrap();
    assert_eq!(UNSEALS.get(), u0, "stage must not unseal");
    assert!(slot.current(&staged));
    assert_eq!(UNSEALS.get(), u0, "current must not unseal");

    let id = staged.identity().unwrap().clone();
    let approved = slot.apply(staged, &id, Action::Approve).unwrap();
    assert_eq!(UNSEALS.get(), u0, "approve must not unseal");
    let confirmed = slot.apply(approved, &id, Action::TrafficOk).unwrap();
    assert_eq!(UNSEALS.get(), u0, "traffic_ok must not unseal");
    let initial_rev = confirmed.revision().unwrap();

    let loaded = slot.load().unwrap();
    assert_eq!(UNSEALS.get(), u0 + 1, "load must unseal exactly once");
    assert_eq!(loaded.revision(), Some(initial_rev));

    let mut resets = 0;
    let finished = slot.finish_sources(initial_rev, || resets += 1).unwrap();
    assert_eq!(resets, 1);
    assert_eq!(
        UNSEALS.get(),
        u0 + 2,
        "finish_sources (dirty) must unseal exactly once"
    );
    let finished_rev = finished.revision().unwrap();
    let again = slot.finish_sources(finished_rev, || resets += 1).unwrap();
    assert_eq!(resets, 1);
    assert_eq!(
        UNSEALS.get(),
        u0 + 3,
        "finish_sources (clean) must unseal exactly once"
    );
    assert_eq!(again.revision(), Some(finished_rev));

    slot.revoke_revision(finished_rev).unwrap();
    assert_eq!(UNSEALS.get(), u0 + 3, "revoke_revision must not unseal");
    assert!(slot.load().unwrap().identity().is_none());
}

#[test]
fn publish_handles_large_record_and_skips_colliding_stage_file() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let before = slot.load().unwrap();

    struct ResetStageSeq;
    impl Drop for ResetStageSeq {
        fn drop(&mut self) {
            STAGE_SEQ_OVERRIDE.set(None);
        }
    }

    // Force sequence 0 on this thread so PID-reuse collision recovery is tested
    // deterministically without racing concurrent publishes on other threads.
    let colliding = slot
        .path
        .with_extension(format!("{}.0.sealed", std::process::id()));
    fs::write(&colliding, b"keep").unwrap();
    let _reset = ResetStageSeq;
    STAGE_SEQ_OVERRIDE.set(Some(0));

    let mut large = direct(4);
    large.private_key = vec![0x5a; 8 * 1024]; // > 32 KiB as JSON byte array, well below LIMIT
    let expected_id = large.identity.clone();
    let expected_device = large.device;
    let c0 = STAGE_COLLISIONS.get();
    let written = slot.stage(before, large).unwrap();
    assert_eq!(
        STAGE_COLLISIONS.get(),
        c0 + 1,
        "stage must retry past the colliding staging file"
    );
    assert_eq!(
        fs::read(&colliding).unwrap(),
        b"keep",
        "pre-existing staging file must not be deleted"
    );

    let loaded = slot.load().unwrap();
    assert_eq!(loaded.revision(), written.revision());
    assert!(loaded.identity() == Some(&expected_id));
    let approved = slot.apply(loaded, &expected_id, Action::Approve).unwrap();
    assert_eq!(*approved.proof().unwrap().device, expected_device);
}

#[test]
fn read_only_slot_loads_and_has_prefix_ignores_non_files() {
    let root = profile();
    let mut slot = Slot::at(root.path()).unwrap();
    let written = provision(&mut slot, State::Confirmed);

    assert!(has_prefix(&slot.path));
    assert!(!has_prefix(root.path()));
    assert!(!has_prefix(&root.path().join("missing.json")));
    let legacy = root.path().join("legacy.json");
    fs::write(&legacy, b"{}").unwrap();
    assert!(!has_prefix(&legacy));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let link = root.path().join("link.json");
        std::os::unix::fs::symlink(&slot.path, &link).unwrap();
        assert!(!has_prefix(&link));

        fs::set_permissions(&slot.path, fs::Permissions::from_mode(0o400)).unwrap();
        let loaded = slot.load();
        let rev = slot.revision_checked();
        let prefixed = has_prefix(&slot.path);
        fs::set_permissions(&slot.path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(loaded.unwrap().revision(), written.revision());
        assert_eq!(rev.unwrap(), written.revision());
        assert!(prefixed);
    }

    #[cfg(windows)]
    {
        let mut perms = fs::metadata(&slot.path).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&slot.path, perms.clone()).unwrap();
        let loaded = slot.load();
        let rev = slot.revision_checked();
        let prefixed = has_prefix(&slot.path);
        perms.set_readonly(false);
        fs::set_permissions(&slot.path, perms).unwrap();
        assert_eq!(loaded.unwrap().revision(), written.revision());
        assert_eq!(rev.unwrap(), written.revision());
        assert!(prefixed);
    }
}
