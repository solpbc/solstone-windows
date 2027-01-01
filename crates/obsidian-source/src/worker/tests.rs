// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The source's rules through the real engine, with a fake journal at the seam.
//! The app's own test drives the real client against the journal's literal bodies.

use super::*;
use solstone_vault::Clock;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicI64;

const T0: i64 = 1_794_155_400_000;

#[derive(Clone)]
struct TestClock(Arc<AtomicI64>);

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    fn offset_s_at(&self, _ms: i64) -> i32 {
        -7 * 3600
    }
}

/// The fake's name for itself: it must never reach the source's files.
const JOURNAL_MARKER: &str = "journal-instance-for-test";

#[derive(Default)]
struct FakeJournal {
    capability: Mutex<VecDeque<Capability>>,
    current_capability: Mutex<Option<Capability>>,
    vaults: Mutex<Option<VaultList>>,
    answers: Mutex<VecDeque<DeliveryResult>>,
    delivered: Mutex<Vec<(String, Delivery)>>,
    capability_calls: Mutex<u32>,
    pairing_changed: AtomicBool,
    name: Mutex<String>,
    /// Runs as an upload starts, which then never finishes.
    hang_after: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl FakeJournal {
    fn named(name: &str) -> Arc<Self> {
        let journal = Arc::new(Self::default());
        *journal.name.lock().unwrap() = name.to_owned();
        journal
    }
    fn delivered_count(&self) -> usize {
        self.delivered.lock().unwrap().len()
    }
}

impl FolderJournal for FakeJournal {
    type Upload = Delivery;
    type Reply = DeliveryResult;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            *self.capability_calls.lock().unwrap() += 1;
            let next = self.capability.lock().unwrap().pop_front();
            if let Some(next) = next {
                *self.current_capability.lock().unwrap() = Some(next);
            }
            self.current_capability
                .lock()
                .unwrap()
                .unwrap_or(Capability::Supported)
        })
    }
    fn deliver<'a>(&'a self, delivery: &'a Delivery) -> BoxFuture<'a, DeliveryResult> {
        Box::pin(async move {
            let name = self.name.lock().unwrap().clone();
            self.delivered
                .lock()
                .unwrap()
                .push((name, delivery.clone()));
            let hang = self.hang_after.lock().unwrap().take();
            if let Some(started) = hang {
                started();
                std::future::pending::<()>().await;
            }
            self.answers
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(DeliveryResult::Answer(Answer::Delivered))
        })
    }
    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move { !self.pairing_changed.swap(false, Ordering::AcqRel) })
    }
}

impl Journal for Arc<FakeJournal> {
    fn vault_list(&self) -> BoxFuture<'_, VaultList> {
        Box::pin(async move {
            self.vaults
                .lock()
                .unwrap()
                .take()
                .unwrap_or(VaultList::Listed(Vec::new()))
        })
    }
}

struct Fixture {
    temp: tempfile::TempDir,
    vault: PathBuf,
    clock: Arc<AtomicI64>,
    journal: Arc<FakeJournal>,
    worker: Worker<Arc<FakeJournal>>,
    handle: ObsidianHandle,
    paused: Arc<AtomicBool>,
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let vault = temp.path().join("Notes");
    fs::create_dir_all(vault.join(".obsidian")).unwrap();
    let clock = Arc::new(AtomicI64::new(T0));
    let engine = Engine::open(
        temp.path().join("state"),
        Arc::new(TestClock(Arc::clone(&clock))),
    )
    .unwrap();
    let journal = FakeJournal::named(JOURNAL_MARKER);
    let paused = Arc::new(AtomicBool::new(false));
    let read_paused = Arc::clone(&paused);
    let (handle, mut worker) = Worker::new(
        Some(engine),
        Arc::clone(&journal),
        Arc::new(move || read_paused.load(Ordering::SeqCst)),
    );
    worker.set_root(temp.path().join("state"));
    Fixture {
        temp,
        vault,
        clock,
        journal,
        worker,
        handle,
        paused,
    }
}

#[test]
fn sealed_files_count_during_partial_access_but_not_while_checking() {
    for (state, attention, expected) in [
        (State::On, None, 3),
        (State::Paused, None, 3),
        (State::Off, None, 0),
        (State::Checking, None, 0),
        (State::Confirm, None, 0),
        (State::WaitingForJournalUpdate, None, 0),
        (State::NeedsAttention, Some(Attention::VaultUnreadable), 0),
        (State::NeedsAttention, Some(Attention::Storage), 0),
        (State::NeedsAttention, Some(Attention::PartUnreadable), 3),
        (State::NeedsAttention, Some(Attention::FileRefused), 3),
    ] {
        assert_eq!(displayed_files(state, attention, 3), expected);
    }
}

#[test]
fn acknowledging_one_file_with_two_notes_notifies_the_waiting_count() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 7_200_000);
    write_note(&f.vault, "b.md", "beta", T0 - 7_200_000);
    let engine = f.worker.engine.as_mut().unwrap();
    engine.turn_on(&f.vault).unwrap();
    engine.apply_vault_list(&[]).unwrap();
    engine.scan(&AtomicBool::new(false)).unwrap();
    f.clock.fetch_add(600_000, Ordering::SeqCst);
    engine.close_due_windows(10).unwrap();
    engine.restart_send().unwrap();
    assert_eq!(engine.sealed_files(), 1);
    let checking = state(&f).status;
    assert_eq!(checking.state, State::Checking);
    assert_eq!(checking.sealed_waiting, 0);
    let engine = f.worker.engine.as_mut().unwrap();
    engine.apply_vault_list(&[]).unwrap();
    let delivery = engine.next_delivery().unwrap();
    let before = state(&f).status;
    assert_eq!(before.waiting, 2);
    assert_eq!(before.sealed_waiting, 1);
    let mut changes = f.handle.status_changes();
    changes.borrow_and_update();
    f.worker
        .engine
        .as_mut()
        .unwrap()
        .record_answer(&delivery, Answer::Delivered)
        .unwrap();
    let after = state(&f).status;
    assert_eq!(after.state, before.state);
    assert_eq!(after.attention, before.attention);
    assert_eq!(after.sealed_waiting, 0);
    assert!(changes.has_changed().unwrap());
}

#[tokio::test]
async fn declaration_waits_for_the_saved_vault_to_load() {
    let mut f = fixture();
    turn_on(&mut f).await;
    drop(f.worker);
    let (handle, mut worker) = Worker::new(None, f.journal, Arc::new(|| false));
    assert!(handle.status().is_none());
    assert_eq!(handle.document().status.state, State::Off);

    let engine = Engine::open(f.temp.path().join("state"), Arc::new(TestClock(f.clock))).unwrap();
    worker.set_engine(engine);
    worker.publish();
    let loaded = handle.status().unwrap();
    assert_eq!(loaded.state, State::On);
    assert_eq!(loaded.vault.as_deref(), Some("Notes"));
}

fn write_note(vault: &Path, name: &str, text: &str, mtime_ms: i64) {
    let path = vault.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_millis(mtime_ms as u64))
        .unwrap();
}

/// Drive the worker through a turn-on: the vault check, then the first scan.
async fn turn_on(f: &mut Fixture) -> ObsidianDocument {
    let (reply, answer) = oneshot::channel();
    f.worker
        .handle(Command::TurnOn {
            path: f.vault.to_str().unwrap().to_owned(),
            reply,
        })
        .await;
    let document = answer.await.unwrap();
    f.worker.step().await;
    f.worker.step().await;
    document
}

async fn steps_until_quiet(f: &mut Fixture) {
    for _ in 0..50 {
        f.worker.next_scan.defer(Duration::from_secs(3600));
        if !f.worker.step().await {
            return;
        }
    }
    panic!("the source never settled");
}

fn state(f: &Fixture) -> ObsidianDocument {
    f.worker.publish();
    f.handle.document()
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}

fn dump_tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut tree: Vec<_> = files_under(dir)
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .collect();
    tree.sort();
    tree
}

fn state_dir_holds(temp: &Path, needle: &str) -> bool {
    files_under(&temp.join("state"))
        .iter()
        .any(|path| String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).contains(needle))
}

#[tokio::test]
async fn a_journal_without_the_capability_holds_and_delivers_later() {
    let mut f = fixture();
    *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    turn_on(&mut f).await;
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 0, "nothing sent");
    assert_eq!(
        state(&f).status.state,
        State::WaitingForJournalUpdate,
        "waiting, not checking and not a fault"
    );

    // The journal is updated: only now does the vault check happen, then the send.
    *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
    f.worker.capability.clear();
    f.worker.step().await;
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1, "delivered now");
    assert_eq!(state(&f).status.state, State::On);
}

#[tokio::test]
async fn the_vault_check_waits_for_a_journal_that_takes_notes() {
    let mut f = fixture();
    *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
    *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
        vault: "Notes".into(),
        device: Some("studio".into()),
        last_synced_at: None,
    }]));
    turn_on(&mut f).await;
    assert!(
        f.journal.vaults.lock().unwrap().is_some(),
        "the list wasn't asked for yet"
    );

    *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
    f.worker.capability.clear();
    f.worker.step().await;
    assert_eq!(state(&f).status.state, State::Confirm);
    assert_eq!(f.journal.delivered_count(), 0);
}

#[tokio::test]
async fn a_file_gone_from_the_outbox_is_sent_again_from_the_vault() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 7_200_000);
    f.journal
        .answers
        .lock()
        .unwrap()
        .push_back(DeliveryResult::FileMissing);
    turn_on(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);
    let doc = state(&f);
    assert_eq!(doc.status.attention, None);
    assert_eq!(doc.status.waiting, 0, "the entry was dropped");

    // The next scan reports the note again, and it goes through.
    f.worker.next_scan.defer(Duration::ZERO);
    f.clock.fetch_add(11 * 60_000, Ordering::SeqCst);
    f.worker.step().await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.clock.fetch_add(11 * 60_000, Ordering::SeqCst);
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 2, "sent again");
    assert_eq!(state(&f).status.attention, None);
}

#[tokio::test]
async fn pause_holds_windows_and_delivery_and_resume_delivers() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    f.paused.store(true, Ordering::SeqCst);
    turn_on(&mut f).await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 0);
    let doc = state(&f);
    assert_eq!(doc.status.state, State::Paused);
    assert_eq!(doc.status.waiting, 1, "scanned but held");

    f.paused.store(false, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1);
    assert_eq!(state(&f).status.state, State::On);
}

#[tokio::test]
async fn a_vault_listed_by_the_journal_sends_nothing_until_the_owner_continues() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
        vault: "Notes".into(),
        device: Some("studio".into()),
        last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
    }]));
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(
        f.journal.delivered_count(),
        0,
        "nothing sent before the answer"
    );
    let doc = state(&f);
    assert_eq!(doc.status.state, State::Confirm);
    let warning = doc.status.warning.unwrap();
    assert_eq!(warning.vault, "Notes");
    assert_eq!(warning.device.as_deref(), Some("studio"));
    assert_eq!(
        warning.last_synced_at.as_deref(),
        Some("2026-11-08T09:44:33-07:00")
    );

    let (reply, _answer) = oneshot::channel();
    f.worker.handle(Command::Continue(reply)).await;
    f.worker.step().await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1);
    assert_eq!(state(&f).status.state, State::On);
}

#[tokio::test]
async fn cancelling_the_warning_leaves_the_source_off_and_sends_nothing() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
        vault: "Notes".into(),
        device: None,
        last_synced_at: None,
    }]));
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    let (reply, answer) = oneshot::channel();
    f.worker.handle(Command::Cancel(reply)).await;
    assert_eq!(answer.await.unwrap().status.state, State::Off);
    assert_eq!(f.journal.delivered_count(), 0);
    assert_eq!(state(&f).status.waiting, 0);
}

#[tokio::test]
async fn an_older_journal_without_the_route_is_an_empty_list() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(Vec::new()));
    turn_on(&mut f).await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(state(&f).status.state, State::On);
    assert_eq!(f.journal.delivered_count(), 1);
}

#[tokio::test]
async fn a_new_pairing_re_asks_the_journal_before_sending() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);
    let asks = *f.journal.capability_calls.lock().unwrap();

    write_note(&f.vault, "b.md", "bbb", T0 - 3_600_000);
    f.worker.next_scan.defer(Duration::ZERO);
    f.journal.pairing_changed.store(true, Ordering::Release);
    *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
    f.worker.step().await;
    assert_eq!(
        *f.journal.capability_calls.lock().unwrap(),
        asks + 1,
        "the new pairing is asked first"
    );
    assert_eq!(f.journal.delivered_count(), 1, "nothing went");
    assert_eq!(state(&f).status.state, State::WaitingForJournalUpdate);
}

#[tokio::test]
async fn a_refused_folder_is_reported_and_leaves_the_source_off() {
    let mut f = fixture();
    let plain = f.vault.parent().unwrap().join("plain");
    fs::create_dir_all(&plain).unwrap();
    let (reply, answer) = oneshot::channel();
    f.worker
        .handle(Command::TurnOn {
            path: plain.to_str().unwrap().to_owned(),
            reply,
        })
        .await;
    let doc = answer.await.unwrap();
    assert_eq!(doc.refusal, Some(Refusal::NotAVault));
    assert_eq!(doc.status.state, State::Off);
    assert_eq!(f.journal.delivered_count(), 0);
}

#[tokio::test]
async fn the_answers_table_is_honoured_end_to_end() {
    let mut f = fixture();
    // Oldest window first: a.md's file is refused invalid. b.md's gets no answer,
    // then a retry, then an ahead hold, and finally goes through; c.md's follows.
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    write_note(&f.vault, "b.md", "bbb", T0 - 6_000_000);
    write_note(&f.vault, "c.md", "ccc", T0 - 4_800_000);
    f.journal.answers.lock().unwrap().extend([
        DeliveryResult::Answer(Answer::Invalid),
        DeliveryResult::NoAnswer,
        DeliveryResult::Answer(Answer::Retry),
        DeliveryResult::Answer(Answer::Ahead),
    ]);
    turn_on(&mut f).await;
    f.worker.step().await;
    // Invalid is set aside and the rest carry on: the next file is offered without alarming.
    assert_eq!(state(&f).status.state, State::On);
    assert_eq!(state(&f).status.attention, None);
    assert_eq!(
        state(&f).status.waiting,
        2,
        "the refused file no longer waits"
    );

    // No answer changes nothing: the file is offered again.
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 3);
    assert_eq!(state(&f).status.waiting, 2);

    // Retry backs off: nothing goes until the backoff has passed.
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 3, "backing off");
    f.clock.fetch_add(120_000, Ordering::SeqCst);
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 4, "tried again, ahead now");

    // Ahead holds the file for a few minutes and it is still waiting.
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 4, "held");
    assert_eq!(state(&f).status.waiting, 2);
    f.clock.fetch_add(6 * 60_000, Ordering::SeqCst);
    for _ in 0..3 {
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
    }
    let names: Vec<String> = f
        .journal
        .delivered
        .lock()
        .unwrap()
        .iter()
        .map(|(_, d)| d.name.clone())
        .collect();
    assert_eq!(f.journal.delivered_count(), 6, "every file went: {names:?}");
    let doc = state(&f);
    assert_eq!(doc.status.waiting, 0);
    // A refused file stays set aside without raising a source-wide fault.
    assert_eq!(doc.status.state, State::On);
    assert_eq!(doc.status.attention, None);
}

#[tokio::test]
async fn held_files_carry_no_journal_identity_and_go_to_the_journal_paired_now() {
    let mut f = fixture();
    f.paused.store(true, Ordering::SeqCst);
    write_note(&f.vault, "a.md", "held while paused", T0 - 3_600_000);
    turn_on(&mut f).await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert!(
        !state_dir_holds(f.temp.path(), JOURNAL_MARKER),
        "held state names a journal"
    );

    // The owner pairs another journal while the file waits.
    *f.journal.name.lock().unwrap() = "the journal paired now".to_owned();
    f.journal.pairing_changed.store(true, Ordering::Release);
    f.paused.store(false, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    let delivered = f.journal.delivered.lock().unwrap().clone();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0, "the journal paired now");
    assert!(!state_dir_holds(f.temp.path(), JOURNAL_MARKER));
}

#[tokio::test]
async fn turning_it_off_keeps_what_is_waiting_for_later() {
    let mut f = fixture();
    f.paused.store(true, Ordering::SeqCst);
    write_note(&f.vault, "a.md", "kept", T0 - 3_600_000);
    turn_on(&mut f).await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(state(&f).status.waiting, 1);

    let (reply, answer) = oneshot::channel();
    f.worker.handle(Command::TurnOff(reply)).await;
    let doc = answer.await.unwrap();
    assert_eq!(doc.status.state, State::Off);

    f.paused.store(false, Ordering::SeqCst);
    turn_on(&mut f).await;
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1, "the waiting file went");
}

#[tokio::test]
async fn turning_off_does_not_wait_on_an_upload() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    let cancel = Arc::clone(&f.worker.cancel);
    let notify = Arc::clone(&f.worker.cancel_notify);
    *f.journal.hang_after.lock().unwrap() = Some(Box::new(move || {
        cancel.store(true, Ordering::Release);
        notify.notify_one();
    }));
    // Reaches the upload, which hangs until the cancel wins the race.
    turn_on(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1, "it started");
    assert_eq!(state(&f).status.waiting, 1, "and the file is still held");

    // Cancelled before an upload starts, nothing is attempted.
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1);
}

#[tokio::test]
async fn the_on_signal_follows_turning_it_on_and_off() {
    let mut f = fixture();
    let mut on = f.handle.on_changes();
    assert!(!*on.borrow_and_update());
    turn_on(&mut f).await;
    f.worker.publish();
    assert!(on.has_changed().unwrap());
    assert!(*on.borrow_and_update());

    let (reply, answer) = oneshot::channel();
    f.worker.handle(Command::TurnOff(reply)).await;
    answer.await.unwrap();
    assert!(on.has_changed().unwrap());
    assert!(!*on.borrow_and_update());
}

#[tokio::test]
async fn the_vault_is_byte_identical_after_a_full_run() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 7_200_000);
    write_note(&f.vault, "sub/b.md", "beta", T0 - 3_600_000);
    fs::write(f.vault.join(".obsidian/app.json"), b"{}").unwrap();
    let before = dump_tree(&f.vault);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 2);
    assert_eq!(dump_tree(&f.vault), before);
}

#[tokio::test]
async fn a_restart_sends_the_vault_again_after_the_same_name_check() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);
    let asks = *f.journal.capability_calls.lock().unwrap();

    *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
        vault: "Notes".into(),
        device: Some("studio".into()),
        last_synced_at: None,
    }]));
    f.handle.restart_send();
    f.worker.restart_if_asked().await;
    let doc = state(&f);
    assert_eq!(doc.status.state, State::Checking);
    assert_eq!(doc.status.vault.as_deref(), Some("Notes"), "the same vault");
    steps_until_quiet(&mut f).await;
    assert!(
        *f.journal.capability_calls.lock().unwrap() > asks,
        "the journal is asked again"
    );
    assert_eq!(state(&f).status.state, State::Confirm);
    assert_eq!(
        f.journal.delivered_count(),
        1,
        "not before the owner continues"
    );

    let (reply, _answer) = oneshot::channel();
    f.worker.handle(Command::Continue(reply)).await;
    f.worker.step().await;
    steps_until_quiet(&mut f).await;
    let delivered = f.journal.delivered.lock().unwrap().clone();
    assert_eq!(delivered.len(), 2, "the note went again");
    assert_eq!(delivered[1].1.first_sight, 1);
    let doc = state(&f);
    assert_eq!(doc.status.state, State::On);
    assert_eq!(doc.status.first_sync, None, "and the first send finished");
}

#[tokio::test]
async fn a_restart_of_a_source_never_turned_on_is_saved_as_off() {
    let mut f = fixture();
    let source = f.temp.path().join("state/source.json");
    assert!(!source.exists());

    f.handle.restart_send();
    f.worker.restart_if_asked().await;

    assert_eq!(state(&f).status.state, State::Off);
    assert!(source.exists());
}

#[tokio::test(start_paused = true)]
async fn a_restart_that_cant_be_saved_as_off_is_saved_later_without_a_notice() {
    let mut f = fixture();
    let state = f.temp.path().join("state");
    let blocked = state.join(".source.json.tmp");
    fs::create_dir_all(blocked.join("in-the-way")).unwrap();
    f.handle.restart_send();
    f.worker.restart_if_asked().await;
    tokio::spawn(f.worker.run());
    tokio::time::sleep(OFF_RETRY + TICK).await;
    assert!(!state.join("source.json").exists());
    assert!(!f.handle.document().choice_unsaved);

    fs::remove_dir_all(&blocked).unwrap();
    tokio::time::sleep(OFF_RETRY).await;
    assert!(!is_saved_on(&f.temp, &f.clock));
    assert!(state.join("source.json").exists());
}

#[tokio::test]
async fn a_changed_pairing_alone_sends_nothing_again() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);

    // A reconnect or a relaunch: asked again, but no restart.
    f.journal.pairing_changed.store(true, Ordering::Release);
    f.worker.restart_if_asked().await;
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);
    assert_eq!(state(&f).status.state, State::On);
}

#[tokio::test(start_paused = true)]
async fn the_running_source_takes_a_restart_without_a_command() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(f.journal.delivered_count(), 1);

    let Fixture {
        worker,
        handle,
        journal,
        temp: _temp,
        ..
    } = f;
    let task = tokio::spawn(worker.run());
    handle.restart_send();
    tokio::time::timeout(Duration::from_secs(20), async {
        while journal.delivered_count() < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the note went again");
    task.abort();
}

#[tokio::test]
async fn worker_turn_on_switches_vault_even_when_healthy_and_keeps_current_on_refusal() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    steps_until_quiet(&mut f).await;
    assert_eq!(state(&f).status.state, State::On);
    let first_name = state(&f).status.vault.clone();

    let not_a_vault = f.temp.path().join("plain-folder");
    std::fs::create_dir_all(&not_a_vault).unwrap();
    let (tx, rx) = oneshot::channel();
    f.worker
        .handle(Command::TurnOn {
            path: not_a_vault.to_string_lossy().into_owned(),
            reply: tx,
        })
        .await;
    let refused = rx.await.unwrap();
    assert!(refused.refusal.is_some());
    assert_eq!(refused.status.state, State::On);
    assert_eq!(refused.status.vault, first_name);

    let second = f.temp.path().join("SecondVault");
    std::fs::create_dir_all(second.join(".obsidian")).unwrap();
    let (tx, rx) = oneshot::channel();
    f.worker
        .handle(Command::TurnOn {
            path: second.to_string_lossy().into_owned(),
            reply: tx,
        })
        .await;
    let switched = rx.await.unwrap();
    assert!(switched.refusal.is_none());
    assert!(!switched.failed);
    assert_eq!(switched.status.vault.as_deref(), Some("SecondVault"));
}

#[tokio::test]
async fn unpausing_while_scan_deferred_scans_before_closing_due_windows() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
    f.paused.store(true, Ordering::SeqCst);
    turn_on(&mut f).await;
    assert_eq!(state(&f).status.waiting, 1);

    // Delete while paused and record the first miss.
    fs::remove_file(f.vault.join("a.md")).unwrap();
    f.clock.fetch_add(60_000, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;

    // Unpause while next_scan is deferred: step must scan (confirming delete)
    // before closing the already-due window.
    f.clock.fetch_add(60_000, Ordering::SeqCst);
    f.paused.store(false, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::from_secs(3600));
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 0);
    assert_eq!(state(&f).status.waiting, 0);
}

#[tokio::test]
async fn failed_cancelled_and_try_again_scans_skip_close_but_deliver_packed_outbox() {
    let mut f = fixture();
    write_note(&f.vault, "packed.md", "already packed", T0 - 7_200_000);
    f.paused.store(true, Ordering::SeqCst);
    turn_on(&mut f).await;

    // Pack packed.md without delivering it.
    *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
    f.worker.capability.clear();
    f.paused.store(false, Ordering::SeqCst);
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 0);
    assert_eq!(state(&f).status.waiting, 1);

    // Pause and stage pending.md (due window, not yet packed).
    f.paused.store(true, Ordering::SeqCst);
    write_note(&f.vault, "pending.md", "still pending", T0 - 3_600_000);
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert_eq!(state(&f).status.waiting, 2);

    // Unreadable scan skips closing pending.md while still delivering packed.md.
    *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
    f.worker.capability.clear();
    let parked = f.temp.path().join("parked");
    fs::rename(&f.vault, &parked).unwrap();
    f.paused.store(false, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert!(!f.worker.last_scan_ok);
    assert_eq!(f.journal.delivered_count(), 1);
    assert_eq!(state(&f).status.waiting, 1);

    // Command::TryAgain against an unreadable vault also clears last_scan_ok and
    // defers next_scan, so the following step does not close pending.md.
    f.worker.last_scan_ok = true;
    let (tx, rx) = oneshot::channel();
    f.worker.handle(Command::TryAgain(tx)).await;
    let _ = rx.await.unwrap();
    assert!(!f.worker.last_scan_ok);
    f.worker.step().await;
    assert_eq!(f.journal.delivered_count(), 1);
    assert_eq!(state(&f).status.waiting, 1);

    // Restore vault; storage Err(_) clears last_scan_ok and skips close.
    fs::rename(&parked, &f.vault).unwrap();
    write_note(&f.vault, "trigger.md", "triggers save", T0 - 1_800_000);
    let tid = &solstone_vault::wire::sha256_hex(f.vault.to_str().unwrap().as_bytes())[..16];
    let tmp = f
        .temp
        .path()
        .join("state")
        .join("tables")
        .join(format!(".{tid}.json.tmp"));
    fs::create_dir(&tmp).unwrap();
    f.worker.last_scan_ok = true;
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    fs::remove_dir(&tmp).unwrap();
    assert!(!f.worker.last_scan_ok);
    assert_eq!(f.journal.delivered_count(), 1);

    // Cancelled scan clears last_scan_ok and skips close.
    for i in 0..1200 {
        write_note(&f.vault, &format!("c{i:04}.md"), "c", T0 - 1_200_000);
    }
    f.worker.cancel.store(true, Ordering::Release);
    f.worker.last_scan_ok = true;
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert!(!f.worker.last_scan_ok);
    assert_eq!(f.journal.delivered_count(), 1);

    // Once a clean scan completes, pending.md closes and delivers.
    for i in 0..1200 {
        fs::remove_file(f.vault.join(format!("c{i:04}.md"))).unwrap();
    }
    fs::remove_file(f.vault.join("trigger.md")).unwrap();
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert!(f.worker.last_scan_ok);
    assert_eq!(f.journal.delivered_count(), 2);
}

#[tokio::test(start_paused = true)]
async fn off_state_parks_without_polling_and_restart_flips_first_send_done() {
    let temp = tempfile::tempdir().unwrap();
    let vault = temp.path().join("vault");
    fs::create_dir_all(vault.join(".obsidian")).unwrap();
    write_note(&vault, "note.md", "body", T0 - 600_000);

    let clock = Arc::new(AtomicI64::new(T0));
    let state_dir = temp.path().join("state");
    // Seed a vault table with first_send_done = true, then turn off so State::Off has persisted table.
    {
        let mut eng =
            Engine::open(state_dir.clone(), Arc::new(TestClock(Arc::clone(&clock)))).unwrap();
        eng.turn_on(&vault).unwrap();
        eng.apply_vault_list(&[]).unwrap();
        eng.scan(&AtomicBool::new(false)).unwrap();
        clock.fetch_add(600_000, Ordering::SeqCst);
        let _ = eng.close_due_windows(10).unwrap();
        if let Some(d) = eng.next_delivery() {
            eng.record_answer(&d, Answer::Delivered).unwrap();
        }
        eng.turn_off().unwrap();
    }

    let paused_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let paused_calls_cb = Arc::clone(&paused_calls);
    let paused: Paused = Arc::new(move || {
        paused_calls_cb.fetch_add(1, Ordering::Relaxed);
        false
    });
    let eng = Engine::open(state_dir.clone(), Arc::new(TestClock(Arc::clone(&clock)))).unwrap();
    let journal = FakeJournal::named("j1");
    let (handle, worker) = Worker::new(Some(eng), Arc::clone(&journal), paused);
    let task = tokio::spawn(worker.run());

    // Initial boot publish runs once; afterward 60 s passes with 0 paused/publish calls.
    tokio::task::yield_now().await;
    let after_boot = paused_calls.load(Ordering::Relaxed);
    tokio::time::advance(Duration::from_secs(60)).await;
    tokio::task::yield_now().await;
    assert_eq!(paused_calls.load(Ordering::Relaxed), after_boot);

    // restart_send() while State::Off runs Engine::restart_send (flipping persisted
    // first_send_done to false), publishes, and returns to IDLE_WAIT.
    handle.restart_send();
    // The paused clock can't move while the worker has work running, so this
    // sleep ends only once the restart is saved, however slow the disk is.
    tokio::time::sleep(Duration::from_millis(1)).await;
    let after_restart = paused_calls.load(Ordering::Relaxed);
    assert!(after_restart > after_boot);
    // Verify persisted table's first_send_done actually flipped to false on disk.
    let tables_dir = state_dir.join("tables");
    let table_json: serde_json::Value = fs::read_dir(&tables_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .map(|e| serde_json::from_slice(&fs::read(e.path()).unwrap()).unwrap())
        .expect("persisted vault table json");
    assert_eq!(
        table_json["first_send_done"], false,
        "restart_send while Off must flip persisted first_send_done to false"
    );
    tokio::time::advance(Duration::from_secs(60)).await;
    tokio::task::yield_now().await;
    assert_eq!(paused_calls.load(Ordering::Relaxed), after_restart);

    // Turning on wakes immediately and runs scheduled steps (negative twin).
    let doc = handle.turn_on(vault.to_string_lossy().into_owned()).await;
    assert_ne!(doc.status.state, State::Off);
    let after_turn_on = paused_calls.load(Ordering::Relaxed);
    tokio::time::sleep(5 * TICK).await;
    assert!(paused_calls.load(Ordering::Relaxed) > after_turn_on);

    drop(handle);
    let _ = task.await;
}

#[tokio::test]
async fn clean_idle_on_worker_skips_close_dispatches_until_new_pending_windows() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "hello", T0 - 600_000);
    let vault_path = f.vault.clone();
    f.worker
        .with_engine(move |e| {
            e.turn_on(&vault_path).unwrap();
            e.apply_vault_list(&[]).unwrap();
        })
        .await;
    let dispatches = f.worker.close_dispatch_counter();
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    // Advance clock past window close so pending closes.
    f.clock.fetch_add(600_000, Ordering::SeqCst);
    f.worker.step().await;
    let after_close = dispatches.load(Ordering::Relaxed);
    assert!(after_close >= 1);

    // Now clean & idle with zero pending windows: subsequent idle steps perform 0 close dispatches.
    for _ in 0..5 {
        f.worker.step().await;
    }
    assert_eq!(dispatches.load(Ordering::Relaxed), after_close);

    // Creating a new note makes pending non-empty and re-arms close dispatch.
    write_note(&f.vault, "b.md", "world", T0 + 600_000);
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert!(dispatches.load(Ordering::Relaxed) > after_close);
}

fn is_saved_on(temp: &tempfile::TempDir, clock: &Arc<AtomicI64>) -> bool {
    let clock = Arc::new(TestClock(Arc::clone(clock)));
    Engine::open(temp.path().join("state"), clock)
        .unwrap()
        .is_on()
}

#[tokio::test(start_paused = true)]
async fn an_off_that_cant_be_saved_counts_at_once_and_is_saved_later() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    let saved = f.temp.path().join("state/source.json");
    let aside = f.temp.path().join("aside.json");
    // A folder with something in it can't be replaced by a file.
    fs::rename(&saved, &aside).unwrap();
    fs::create_dir_all(saved.join("in-the-way")).unwrap();

    let (reply, answer) = oneshot::channel();
    f.worker.handle(Command::TurnOff(reply)).await;
    let off = answer.await.unwrap();
    assert_eq!(off.status.state, State::Off);
    assert!(off.choice_unsaved);
    assert!(f.handle.document().choice_unsaved);
    let mut changes = f.handle.status_changes();
    changes.mark_unchanged();
    tokio::spawn(f.worker.run());
    tokio::time::sleep(3 * OFF_RETRY).await;
    assert!(f.handle.document().choice_unsaved);

    fs::remove_dir_all(&saved).unwrap();
    fs::rename(&aside, &saved).unwrap();
    assert!(is_saved_on(&f.temp, &f.clock), "the old choice is saved");
    tokio::time::sleep(OFF_RETRY + TICK).await;
    assert!(!f.handle.document().choice_unsaved);
    assert!(changes.has_changed().unwrap());
    assert!(!is_saved_on(&f.temp, &f.clock));
}

#[tokio::test(start_paused = true)]
async fn an_off_of_a_source_never_turned_on_is_saved_later_too() {
    let mut f = fixture();
    let state = f.temp.path().join("state");
    let saved = state.join("source.json");
    assert!(!saved.exists());
    // Where the new file is first written, so that nothing at all is saved.
    let blocked = state.join(".source.json.tmp");
    fs::create_dir_all(blocked.join("in-the-way")).unwrap();
    f.worker.turn_off().await;
    assert!(!saved.exists());
    fs::remove_dir_all(&blocked).unwrap();
    tokio::spawn(f.worker.run());
    tokio::time::sleep(OFF_RETRY + TICK).await;
    // An older store put back later is told apart from this one by it.
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
    assert_eq!(saved["enabled"], false);
}

#[tokio::test(start_paused = true)]
async fn an_off_still_waiting_at_quit_is_saved() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    turn_on(&mut f).await;
    let handle = f.handle.clone();
    tokio::spawn(async move { handle.turn_off().await });
    tokio::task::yield_now().await;
    // Both are waiting before the worker first runs.
    let handle = f.handle.clone();
    let quit = tokio::spawn(async move { handle.shutdown().await });
    tokio::task::yield_now().await;
    tokio::spawn(f.worker.run());
    quit.await.unwrap();
    assert!(!is_saved_on(&f.temp, &f.clock));
    // Asked again once it has, it returns at once.
    let again = tokio::time::Instant::now();
    f.handle.shutdown().await;
    assert!(again.elapsed().is_zero());
}

#[tokio::test(start_paused = true)]
async fn quitting_doesnt_wait_on_an_upload() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
    let (reply, _answer) = oneshot::channel();
    let path = f.vault.to_str().unwrap().to_owned();
    f.worker.handle(Command::TurnOn { path, reply }).await;
    *f.journal.hang_after.lock().unwrap() = Some(Box::new(|| {}));
    tokio::spawn(f.worker.run());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(f.journal.delivered_count(), 1, "it started");
    let asked = tokio::time::Instant::now();
    f.handle.shutdown().await;
    assert!(asked.elapsed() < Duration::from_secs(1));
    assert!(is_saved_on(&f.temp, &f.clock));
}

#[tokio::test]
async fn has_refused_tracks_aside_and_too_large_notifies_and_clears_when_off() {
    let mut f = fixture();
    write_note(&f.vault, "a.md", "alpha", T0 - 7_200_000);
    f.journal
        .answers
        .lock()
        .unwrap()
        .push_back(DeliveryResult::Answer(Answer::Invalid));

    let mut changes = f.handle.status_changes();
    changes.borrow_and_update();

    turn_on(&mut f).await;
    f.worker.step().await;
    let doc = state(&f);
    assert_eq!(doc.status.state, State::On);
    assert_eq!(doc.status.aside_count, 1);
    assert!(f.handle.has_refused());
    assert!(changes.has_changed().unwrap());

    // restart_send while on restores aside/ into the outbox and clears has_refused.
    changes.borrow_and_update();
    f.handle.restart_send();
    f.worker.restart_if_asked().await;
    assert_eq!(state(&f).status.aside_count, 0);
    assert!(!f.handle.has_refused());
    assert!(changes.has_changed().unwrap());

    // Refusing the restored note again sets aside_count = 1 and has_refused = true.
    f.journal
        .answers
        .lock()
        .unwrap()
        .push_back(DeliveryResult::Answer(Answer::Invalid));
    changes.borrow_and_update();
    steps_until_quiet(&mut f).await;
    assert_eq!(state(&f).status.aside_count, 1);
    assert!(f.handle.has_refused());
    assert!(changes.has_changed().unwrap());

    // Turning off clears has_refused even while the refused file sits in aside/.
    changes.borrow_and_update();
    let (reply, answer) = oneshot::channel();
    f.worker.handle(Command::TurnOff(reply)).await;
    assert_eq!(answer.await.unwrap().status.state, State::Off);
    assert!(!f.handle.has_refused());
    assert!(changes.has_changed().unwrap());

    // Turning back on restores aside/ back into outbox and delivers it cleanly.
    turn_on(&mut f).await;
    assert_eq!(state(&f).status.aside_count, 0);
    assert!(!f.handle.has_refused());
    steps_until_quiet(&mut f).await;
    assert!(!f.handle.has_refused());

    // A note over MAX_NOTE_BYTES sets too_large > 0 -> has_refused == true and notifies.
    changes.borrow_and_update();
    write_note(
        &f.vault,
        "huge.md",
        &"x".repeat(solstone_vault::MAX_NOTE_BYTES + 1),
        T0 - 60_000,
    );
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    let big_doc = state(&f);
    assert_eq!(big_doc.status.too_large, 1);
    assert!(f.handle.has_refused());
    assert!(changes.has_changed().unwrap());

    // Removing the oversized note clears too_large and has_refused and notifies.
    changes.borrow_and_update();
    fs::remove_file(f.vault.join("huge.md")).unwrap();
    f.clock.fetch_add(120_000, Ordering::SeqCst);
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    let cleared = state(&f);
    assert_eq!(cleared.status.too_large, 0);
    assert!(!f.handle.has_refused());
    assert!(changes.has_changed().unwrap());
}
