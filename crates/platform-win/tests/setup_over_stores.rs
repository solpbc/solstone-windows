// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What an interrupted Setup left behind, moved in beside what the app has made
//! since, and then opened by the stores that send it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use browser_host::custody::{BatchInput, BatchResult, Policy, Removal, Store};
use folders_source::FolderMode::On;
use platform_win::setup_over::{
    browser_restore_pending, finish_interrupted_restore, finish_interrupted_stores,
};
use solstone_vault::outbox::Outbox;
use solstone_vault::wire::NoteFile;
use solstone_vault::{Answer, Change, Clock, Engine, Line, SystemClock, Window};

struct Sides {
    _temp: tempfile::TempDir,
    root: PathBuf,
    kept: PathBuf,
}

fn sides() -> Sides {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Solstone");
    let kept = temp.path().join("Solstone.kept.aB3dE6gH9jK2mN5p");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&kept).unwrap();
    Sides {
        _temp: temp,
        root,
        kept,
    }
}

impl Sides {
    fn restore(&self) {
        finish_interrupted_restore(&self.root);
        let restored = finish_interrupted_stores(&self.root);
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!(restored.waiting, 0);
        assert!(!self.kept.exists());
    }
}

#[test]
fn browser_pages_from_both_sides_are_offered() {
    let sides = sides();
    let open = |root: PathBuf, now| {
        Store::open(
            root,
            Policy::default(),
            Box::new(|start, len| (format!("d{start}"), format!("s{start}_{len}"))),
            now,
        )
    };
    let folders = [&sides.kept, &sides.root].map(|side| side.join("browser-intake"));
    for (n, folder) in folders.iter().enumerate() {
        let now = NOW + n as u64 * 600_000;
        let mut store = open(folder.clone(), now);
        let records = [serde_json::json!({
            "t": "segment_start", "ts": 1, "ctx": format!("tab-{n}"), "site": "example.com",
            "blocks": [{"id": "b1", "text": "page"}]
        })];
        let batch = BatchInput {
            generation: "connection",
            inst: "inst-1",
            batch_id: &format!("{n:032x}"),
            queued_at_ms: now,
            records: &records,
        };
        assert!(matches!(
            store.offer(&batch, now),
            BatchResult::Accepted { .. }
        ));
        assert!(store.tick(now + 300_000));
        assert_eq!(store.outbox().len(), 1);
    }

    sides.restore();

    let mut store = open(folders[1].clone(), NOW + 1_200_000);
    let offered = store.outbox();
    assert_eq!(offered.len(), 2);
    for entry in &offered {
        assert!(store.reserve(entry));
        store.delivered(entry, NOW + 1_200_000).unwrap();
    }
    assert!(store.outbox().is_empty());
}

const NOW: u64 = 1_790_000_100_000;
const LATE: u64 = NOW + 9 * 86_400_000;
fn browser(sides: &Sides, now: u64) -> Store {
    Store::open_after_setup(
        sides.root.join("browser-intake"),
        Policy::default(),
        Box::new(|start, len| (format!("d{start}"), format!("s{start}_{len}"))),
        now,
        browser_restore_pending(&sides.root),
    )
}
fn page(store: &mut Store, inst: &str, n: u32, now: u64) -> BatchResult {
    store.offer(
        &BatchInput {
            generation: "g",
            inst,
            batch_id: &format!("{n:032x}"),
            queued_at_ms: now,
            records: &[serde_json::json!({"t":"segment_start","ctx":inst,"ts":now})],
        },
        now,
    )
}

fn only_receipt(folder: &Path) -> PathBuf {
    fs::read_dir(folder.join("receipts"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
}

// What older versions leave after discarding the period being filled.
fn discarded_while_open(folder: &Path) {
    let path = only_receipt(folder);
    let mut receipt: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    receipt["state"] = serde_json::json!("discarded");
    fs::write(path, receipt.to_string()).unwrap();
    fs::remove_dir_all(folder.join("open")).unwrap();
}

// Extend the history starting at batch zero. Even orders leave space
// for independently numbered receipts without a single tie.
fn older_history(path: &Path) {
    let mut receipt: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let install = path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .split_once('-')
        .unwrap()
        .0;
    let mut previous = format!("{:032x}", 0);
    for n in 2..=2050 {
        receipt["order"] = serde_json::json!(n * 2);
        receipt["previous"] = serde_json::json!(previous);
        previous = format!("{n:032x}");
        fs::write(
            path.with_file_name(format!("{install}-{previous}.json")),
            receipt.to_string(),
        )
        .unwrap();
    }
}

#[test]
fn restored_browser_histories_cannot_age_out_each_others_latest_receipt() {
    let sides = sides();
    let [kept, live] = [&sides.kept, &sides.root].map(|side| side.join("browser-intake"));
    for (n, folder) in [&kept, &live].into_iter().enumerate() {
        let mut s = Store::open(
            folder,
            Policy::default(),
            Box::new(|_, _| unreachable!()),
            NOW,
        );
        assert!(matches!(
            page(&mut s, "profile", n as u32, NOW),
            BatchResult::Accepted { .. }
        ));
        drop(s);
        discarded_while_open(folder);
    }
    let path = only_receipt(&live);
    let mut other: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    other["order"] = serde_json::json!(5);
    fs::write(path, other.to_string()).unwrap();
    older_history(&only_receipt(&kept));
    sides.restore();
    for _ in 0..2 {
        let mut s = browser(&sides, LATE);
        for n in [1, 2050] {
            assert!(matches!(
                page(&mut s, "profile", n, LATE),
                BatchResult::Duplicate { .. }
            ));
        }
    }
}

#[test]
fn interrupted_browser_restore_keeps_discarded_bytes_out_of_delivery() {
    for receipt_kept in [true, false] {
        let sides = sides();
        let live = sides.root.join("browser-intake");
        let kept = sides.kept.join("browser-intake");
        let mut store = browser(&sides, NOW);
        assert!(matches!(
            page(&mut store, "profile", 0, NOW),
            BatchResult::Accepted { .. }
        ));
        let period = store.period_id().unwrap().to_owned();
        let open = live.join("open").join(&period);
        let copies: Vec<_> = fs::read_dir(&open)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            })
            .collect();
        drop(store);
        discarded_while_open(&live);
        let path = only_receipt(&live);
        let mut neighbor = browser(&sides, NOW + 600_000);
        assert!(matches!(
            page(&mut neighbor, "other", 1, NOW + 600_000),
            BatchResult::Accepted { .. }
        ));
        let wanted = neighbor.period_id().unwrap().to_owned();
        drop(neighbor);
        let (path, split) = if receipt_kept {
            let to = kept.join("receipts").join(path.file_name().unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::rename(&path, &to).unwrap();
            (to, open)
        } else {
            // This receipt would be eligible if the kept bytes were overlooked.
            older_history(&path);
            (path, kept.join("open").join(&period))
        };
        fs::create_dir_all(&split).unwrap();
        for (name, bytes) in &copies {
            fs::write(split.join(name), bytes).unwrap();
        }
        assert_eq!(finish_interrupted_restore(&sides.root).left_for_app, 1);
        assert!(browser_restore_pending(&sides.root));
        let mut blocked = browser(&sides, LATE);
        assert!(blocked.status(LATE).failed);
        assert!(!blocked.reopen(LATE));
        assert_eq!(
            blocked.discard_refused(Some(&period), LATE),
            Removal::Unfinished
        );
        assert!(blocked.outbox().is_empty());
        assert!(path.exists());
        for (name, bytes) in &copies {
            assert_eq!(&fs::read(split.join(name)).unwrap(), bytes);
        }
        drop(blocked);
        sides.restore();
        assert!(!browser_restore_pending(&sides.root));
        let restored = browser(&sides, LATE);
        let offered = restored.outbox();
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].period_id, wanted);
    }
}

#[test]
fn replay_with_one_missing_receipt_cannot_publish_two_periods() {
    let sides = sides();
    let kept = sides.kept.join("browser-intake");
    let live = sides.root.join("browser-intake");
    let mut original = Store::open(
        &kept,
        Policy::default(),
        Box::new(|_, _| unreachable!()),
        NOW,
    );
    assert!(matches!(
        page(&mut original, "profile", 0, NOW),
        BatchResult::Accepted { .. }
    ));
    drop(original);
    // The first process stopped between committing the page and its receipt.
    fs::remove_file(only_receipt(&kept)).unwrap();
    let mut retry = Store::open(
        &live,
        Policy::default(),
        Box::new(|_, _| unreachable!()),
        NOW + 600_000,
    );
    assert!(matches!(
        page(&mut retry, "profile", 0, NOW + 600_000),
        BatchResult::Accepted { .. }
    ));
    drop(retry);
    sides.restore();
    let receipt = only_receipt(&live);
    let saved = fs::read(&receipt).unwrap();
    for _ in 0..2 {
        let mut s = browser(&sides, LATE);
        assert!(s.outbox().is_empty());
        assert!(s.status(LATE).failed);
        assert!(!s.reopen(LATE));
        assert_eq!(s.discard_refused(None, LATE), Removal::Unfinished);
        assert_eq!(fs::read_dir(live.join("open")).unwrap().count(), 2);
        assert_eq!(fs::read(&receipt).unwrap(), saved);
    }
}

#[test]
fn conflicting_browser_receipts_survive_on_both_sides() {
    let sides = sides();
    let mut s = browser(&sides, NOW);
    assert!(matches!(
        page(&mut s, "profile", 0, NOW),
        BatchResult::Accepted { .. }
    ));
    let live = only_receipt(&sides.root.join("browser-intake"));
    let pending = fs::read(&live).unwrap();
    drop(s);
    discarded_while_open(&sides.root.join("browser-intake"));
    let terminal = fs::read(&live).unwrap();
    let kept = sides
        .kept
        .join("browser-intake/receipts")
        .join(live.file_name().unwrap());
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::rename(&live, &kept).unwrap();
    fs::write(&live, &pending).unwrap();
    for _ in 0..2 {
        assert_eq!(finish_interrupted_stores(&sides.root).waiting, 1);
        assert_eq!(fs::read(&kept).unwrap(), terminal);
        assert_eq!(fs::read(&live).unwrap(), pending);
        assert!(browser(&sides, LATE).status(LATE).failed);
    }
    fs::remove_file(live).unwrap();
    sides.restore();
    fs::create_dir_all(sides.kept.join("logs")).unwrap();
    assert!(!browser_restore_pending(&sides.root));
    assert!(matches!(
        page(&mut browser(&sides, LATE), "profile", 0, LATE),
        BatchResult::Duplicate { .. }
    ));
}

#[test]
fn glow_notes_from_both_sides_are_offered_the_unfinished_one_included() {
    const KEPT: &str = "00000000-0000-4000-8000-000000000001";
    const OPEN: &str = "00000000-0000-4000-8000-000000000002";
    const LIVE: &str = "00000000-0000-4000-8000-000000000003";
    let sides = sides();
    let queues = [&sides.kept, &sides.root].map(|side| side.join("glow/outbox"));
    for queue in &queues {
        fs::create_dir_all(queue).unwrap();
    }
    for (queue, id, closed) in [
        (&queues[0], KEPT, true),
        (&queues[0], OPEN, false),
        (&queues[1], LIVE, true),
    ] {
        let mut draft = glow_input::queue::Draft::start(
            queue,
            id.into(),
            "2026-12-12T12:00:00.000-07:00".into(),
        )
        .unwrap();
        draft.mode(true, 0).unwrap();
        draft.begin_edit().unwrap();
        draft.replace(1_000, "note".into()).unwrap();
        if closed {
            draft.close(2_000).unwrap();
        }
    }

    sides.restore();

    glow_input::queue::recover(&queues[1]).unwrap();
    assert_eq!(glow_input::queue::pending(&queues[1]).unwrap().len(), 3);
}

#[test]
fn obsidian_files_from_both_sides_are_waiting_when_the_store_opens() {
    let sides = sides();
    let stores = [&sides.kept, &sides.root].map(|side| side.join("obsidian"));
    for (n, store) in stores.iter().enumerate() {
        drop(Engine::open(store.clone(), Arc::new(SystemClock)).unwrap());
        let mut outbox = Outbox::open(&store.join("outbox"), &store.join("aside")).unwrap();
        // One window on both sides, and one of its own.
        for segment in ["101500_300".to_string(), format!("11{n}000_300")] {
            outbox
                .write(&NoteFile {
                    window: Window {
                        day: "20261108".into(),
                        segment,
                    },
                    name: format!("obsidian_{n}.jsonl"),
                    bytes: b"{}\n".to_vec(),
                    lines: 1,
                    first_sight: 0,
                })
                .unwrap();
        }
    }

    sides.restore();

    drop(Engine::open(stores[1].clone(), Arc::new(SystemClock)).unwrap());
    let outbox = Outbox::open(&stores[1].join("outbox"), &stores[1].join("aside")).unwrap();
    assert_eq!(outbox.len(), 4);
    assert_eq!(outbox.aside_count(), 0);
}

/// 2026-11-08T09:30:00-07:00.
const T0: i64 = 1_794_155_400_000;
const MINUTE: i64 = 60_000;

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

/// A vault, and the older store that has read it and holds changes in a window that
/// hasn't closed: a version since written over, and a note since removed.
struct Notes {
    sides: Sides,
    vault: PathBuf,
    clock: TestClock,
}

impl Notes {
    fn left_open() -> Self {
        let notes = Self {
            vault: PathBuf::new(),
            sides: sides(),
            clock: TestClock(Arc::new(AtomicI64::new(T0))),
        };
        let vault = notes.sides._temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let notes = Self { vault, ..notes };
        notes.write("a.md", "first", T0 - 60 * MINUTE);
        notes.write("gone.md", "bye", T0 - 60 * MINUTE);
        let mut engine = notes.open(&notes.kept());
        engine.turn_on(&notes.vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        scan(&mut engine);
        assert_eq!(deliver(&mut engine).len(), 2);

        notes.at(11 * MINUTE);
        notes.write("a.md", "second", T0 + 11 * MINUTE - 5_000);
        fs::remove_file(notes.vault.join("gone.md")).unwrap();
        scan(&mut engine);
        notes.at(12 * MINUTE);
        scan(&mut engine);
        assert!(engine.has_pending_windows());
        notes
    }

    fn kept(&self) -> PathBuf {
        self.sides.kept.join("obsidian")
    }

    fn live(&self) -> PathBuf {
        self.sides.root.join("obsidian")
    }

    fn open(&self, store: &Path) -> Engine {
        Engine::open(store.to_path_buf(), Arc::new(self.clock.clone())).unwrap()
    }

    fn at(&self, since_start: i64) {
        self.clock.0.store(T0 + since_start, Ordering::SeqCst);
    }

    fn write(&self, name: &str, text: &str, mtime_ms: i64) {
        let path = self.vault.join(name);
        fs::write(&path, text).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_millis(mtime_ms as u64))
            .unwrap();
    }
}

fn scan(engine: &mut Engine) {
    engine.scan(&AtomicBool::new(false)).unwrap();
}

/// Close what is due and answer for the journal: each line's change, note and text.
fn deliver(engine: &mut Engine) -> Vec<(Change, String, Option<String>)> {
    engine.close_due_windows(100).unwrap();
    let mut lines = Vec::new();
    while let Some(delivery) = engine.next_delivery() {
        for line in fs::read_to_string(&delivery.path).unwrap().lines() {
            let line: Line = serde_json::from_str(line).unwrap();
            lines.push((line.change, line.path, line.text));
        }
        engine.record_answer(&delivery, Answer::Delivered).unwrap();
    }
    lines
}

/// What the older store still had to send, which the vault no longer shows.
fn unclosed() -> Vec<(Change, String, Option<String>)> {
    vec![
        (Change::Changed, "a.md".into(), Some("second".into())),
        (Change::Removed, "gone.md".into(), None),
    ]
}

#[test]
fn a_removed_note_and_a_version_since_written_over_are_sent_once_each() {
    let notes = Notes::left_open();
    // The app started once without the older store, which is all it takes to make one.
    drop(notes.open(&notes.live()));
    notes.at(16 * MINUTE);
    notes.write("a.md", "third", T0 + 16 * MINUTE - 5_000);

    notes.sides.restore();

    let mut engine = notes.open(&notes.live());
    assert!(engine.is_on(), "the owner's choice comes back with it");
    scan(&mut engine);
    notes.at(30 * MINUTE);
    let mut expected = unclosed();
    expected.push((Change::Changed, "a.md".into(), Some("third".into())));
    assert_eq!(deliver(&mut engine), expected);
    scan(&mut engine);
    notes.at(60 * MINUTE);
    assert!(deliver(&mut engine).is_empty());
}

#[test]
fn a_window_stopped_while_closing_is_finished_by_the_restored_store() {
    let notes = Notes::left_open();
    let mut engine = notes.open(&notes.kept());
    notes.at(20 * MINUTE);
    // Something in the way of the closed file, once the close is written down.
    let day = notes.kept().join("outbox").join("20261108");
    fs::create_dir_all(day.parent().unwrap()).unwrap();
    fs::remove_dir_all(&day).ok();
    fs::write(&day, "").unwrap();
    assert!(engine.close_due_windows(100).is_err());
    assert!(notes.kept().join("close-commit.json").exists());
    drop(engine);
    fs::remove_file(&day).unwrap();
    drop(notes.open(&notes.live()));

    notes.sides.restore();

    let mut engine = notes.open(&notes.live());
    assert_eq!(deliver(&mut engine), unclosed());
}

#[test]
fn a_store_in_use_keeps_its_own_record_and_the_older_one_stays_whole() {
    let notes = Notes::left_open();
    let mut live = notes.open(&notes.live());
    live.turn_on(&notes.vault).unwrap();
    live.apply_vault_list(&[]).unwrap();
    scan(&mut live);
    drop(live);

    for _ in 0..3 {
        let restored = finish_interrupted_stores(&notes.sides.root);
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!((restored.moved, restored.waiting), (0, 1));
    }

    notes.at(30 * MINUTE);
    let sent = deliver(&mut notes.open(&notes.live()));
    assert_eq!(sent.len(), 1, "the one note the vault has now: {sent:?}");
    assert_eq!(deliver(&mut notes.open(&notes.kept())), unclosed());
}

#[test]
fn a_store_the_app_has_open_is_left_for_its_next_start() {
    let notes = Notes::left_open();
    let open = notes.open(&notes.live());

    let beside = finish_interrupted_restore(&notes.sides.root);

    assert_eq!((beside.moved, beside.left_for_app), (0, 1));
    assert!(beside.failed.is_empty(), "{:?}", beside.failed);
    drop(open);
    notes.sides.restore();
    notes.at(30 * MINUTE);
    assert_eq!(deliver(&mut notes.open(&notes.live())), unclosed());
}

/// The notes have to be checked and sent whole to a journal confirmed since.
#[test]
fn a_kept_store_does_not_come_back_on_for_a_new_journal() {
    let notes = Notes::left_open();
    let mut live = notes.open(&notes.live());
    live.restart_send().unwrap();
    live.turn_off().unwrap();
    drop(live);

    for _ in 0..2 {
        finish_interrupted_restore(&notes.sides.root);
        let restored = finish_interrupted_stores(&notes.sides.root);
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!((restored.moved, restored.waiting), (0, 1));
        assert!(!notes.open(&notes.live()).is_on());
    }
    notes.at(30 * MINUTE);
    assert_eq!(deliver(&mut notes.open(&notes.kept())), unclosed());
}

/// Windows won't move a folder with a file open in it, whoever asks.
#[cfg(windows)]
#[test]
fn an_empty_store_that_is_open_is_not_moved_from_under_the_app() {
    let notes = Notes::left_open();
    let open = notes.open(&notes.live());

    let restored = finish_interrupted_stores(&notes.sides.root);

    assert_eq!((restored.moved, restored.failed.len()), (0, 1));
    assert!(notes.kept().join("pending.log").exists());
    assert!(notes.live().join("pending.log").exists());
    drop(open);
    notes.sides.restore();
    notes.at(30 * MINUTE);
    assert_eq!(deliver(&mut notes.open(&notes.live())), unclosed());
}

struct Here(PathBuf);

impl folders_source::FolderPlatform for Here {
    fn offset_s_at(&self, _epoch_secs: i64) -> i32 {
        0
    }
    fn home_dir(&self) -> PathBuf {
        self.0.clone()
    }
}

struct Watched {
    sides: Sides,
    older: PathBuf,
    newer: PathBuf,
}

impl Watched {
    /// A kept record with one folder on, and no new record.
    fn kept() -> Self {
        let sides = sides();
        let [older, newer] = ["older", "newer"].map(|name| sides._temp.path().join(name));
        for folder in [&older, &newer] {
            fs::create_dir_all(folder).unwrap();
        }
        let watched = Self {
            sides,
            older,
            newer,
        };
        let mut kept = watched.open(&watched.sides.kept);
        let id = kept.begin_setup(&watched.older, None).unwrap();
        kept.confirm_folder(&id, folders_source::Span::Nothing)
            .unwrap();
        drop(kept);
        assert_eq!(watched.folders(&watched.sides.kept), [("older".into(), On)]);
        watched
    }

    fn open(&self, side: &Path) -> folders_source::engine::Engine {
        let platform = Here(self.sides._temp.path().to_path_buf());
        folders_source::engine::Engine::open(side.join("folders"), Arc::new(platform))
    }

    fn folders(&self, side: &Path) -> Vec<(String, folders_source::FolderMode)> {
        let engine = self.open(side);
        let folders = engine.folders().iter();
        folders.map(|f| (f.name.clone(), f.mode)).collect()
    }
}

#[test]
fn the_open_app_does_not_save_its_folder_record_over_the_kept_one() {
    let watched = Watched::kept();
    let mut app = watched.open(&watched.sides.root);

    let beside = finish_interrupted_restore(&watched.sides.root);
    assert_eq!((beside.moved, beside.left_for_app), (0, 1));
    app.begin_setup(&watched.newer, None).unwrap();
    app.begin_setup(&watched.older, None).unwrap();
    drop(app);

    let next = finish_interrupted_stores(&watched.sides.root);
    assert_eq!((next.moved, next.waiting), (0, 1));
    assert_eq!(watched.folders(&watched.sides.root).len(), 2);
    assert_eq!(watched.folders(&watched.sides.kept), [("older".into(), On)]);
}

#[test]
fn a_kept_folder_record_comes_back_when_the_app_made_no_new_one() {
    let watched = Watched::kept();
    drop(watched.open(&watched.sides.root));

    watched.sides.restore();

    assert_eq!(watched.folders(&watched.sides.root), [("older".into(), On)]);
}

#[test]
fn a_folder_turned_off_since_an_older_unfinished_restore_stays_off() {
    let watched = Watched::kept();
    let older = watched
        .sides
        .root
        .with_file_name("Solstone.kept.olderOlderOlder1");
    fs::rename(&watched.sides.kept, &older).unwrap();
    fs::write(older.join("hotkey.json"), "{}").unwrap();
    std::thread::sleep(Duration::from_millis(60));
    fs::create_dir_all(watched.sides.kept.join("folders")).unwrap();
    fs::copy(
        older.join("folders/ledger.json"),
        watched.sides.kept.join("folders/ledger.json"),
    )
    .unwrap();
    let mut newer = watched.open(&watched.sides.kept);
    let id = newer.folders()[0].id.clone();
    assert!(newer.turn_off_folder(&id));
    drop(newer);

    finish_interrupted_restore(&watched.sides.root);
    let restored = finish_interrupted_stores(&watched.sides.root);

    assert!(restored.failed.is_empty(), "{:?}", restored.failed);
    let live = watched.folders(&watched.sides.root);
    assert_eq!(live.len(), 1);
    assert_ne!(live[0].1, On);
    assert!(watched.sides.root.join("hotkey.json").exists());
}

/// Each folder has to be set up again for a journal confirmed since.
#[test]
fn a_kept_folder_record_does_not_come_back_on_for_a_new_journal() {
    let watched = Watched::kept();
    watched.open(&watched.sides.root).restart_setup();

    for _ in 0..2 {
        finish_interrupted_restore(&watched.sides.root);
        let restored = finish_interrupted_stores(&watched.sides.root);
        assert_eq!((restored.moved, restored.waiting), (0, 1));
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!(watched.folders(&watched.sides.root), []);
    }
    assert_eq!(watched.folders(&watched.sides.kept), [("older".into(), On)]);
}

#[test]
fn sessions_held_when_the_owner_turned_them_off_go_when_they_are_turned_on() {
    let sides = sides();
    let home = sides._temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let state = |side: &Path, agent: &str, enabled: bool| {
        // With a home of its own, nothing outside this test is read.
        let state = serde_json::json!({
            "enabled": enabled, "selected_home": home, "files": {}, "seen": [], "covered": [],
            "history_day": 0, "fallback": {}, "error": false,
        });
        let folder = side.join("agent-sessions").join(agent);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("state.json"), state.to_string()).unwrap();
        folder
    };
    let call = |side: &Path, op: &str, source: &str| {
        solstone_agent_sessions::dispatch(side, op, source, "").unwrap()
    };
    let token = format!("20261212-120000_300-{}", "a".repeat(64));
    for side in [&sides.kept, &sides.root] {
        state(side, "codex", true);
        let folder = state(side, "claude_code", true);
        if side == &sides.kept {
            fs::write(folder.join(format!("agent_{token}.json")), "{}").unwrap();
            assert_eq!(call(side, "next", "")["token"], *token);
        }
        call(side, "off", "claude_code");
    }
    assert!(call(&sides.kept, "next", "").is_null());
    // A source that was never turned on has no mark.
    fs::remove_file(sides.root.join("agent-sessions/claude_code/held")).unwrap();

    sides.restore();

    assert!(call(&sides.root, "next", "").is_null());
    state(&sides.root, "claude_code", false);
    call(&sides.root, "on", "claude_code");
    assert_eq!(call(&sides.root, "next", "")["token"], *token);
}
