// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::oneshot;

use super::*;
use crate::engine::{ConvertError, Engine, ListError, Listed, Platform};
use crate::ledger::{Ledger, Outcome};
use crate::rules::{Span, TakenFrom};

const OWN: &str = r"C:\Users\ana\Pictures\Screenshots";
const CHOSEN: &str = r"C:\Users\ana\Desktop";
const HOME: &str = r"C:\Users\ana";
/// 2026-11-13 10:00 local, at UTC-7.
const NOW: i64 = (20_770 * 86_400 + 17 * 3600) * 1000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;

#[derive(Clone, Default)]
struct File {
    bytes: Vec<u8>,
    modified_ms: i64,
    created_ms: Option<i64>,
    hidden: bool,
    system: bool,
    cloud_only: bool,
    folder: bool,
    unreadable: bool,
}

#[derive(Default)]
struct Fs {
    privacy: std::sync::OnceLock<crate::privacy::History>,
    /// (folder, name) -> file
    files: Mutex<BTreeMap<(String, String), File>>,
    now_ms: AtomicI64,
    reads: Mutex<Vec<PathBuf>>,
    conversions: AtomicUsize,
    list_error: Mutex<Option<ListError>>,
    own: Mutex<Option<String>>,
    own_folder_calls: AtomicUsize,
}

impl Fs {
    fn put(&self, folder: &str, name: &str, file: File) {
        self.files
            .lock()
            .unwrap()
            .insert((folder.to_string(), name.to_string()), file);
    }

    fn remove(&self, folder: &str, name: &str) {
        self.files
            .lock()
            .unwrap()
            .remove(&(folder.to_string(), name.to_string()));
    }

    fn reads_of(&self, name: &str) -> usize {
        self.reads
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.to_str().unwrap().ends_with(name))
            .count()
    }

    fn advance(&self, ms: i64) {
        self.now_ms.fetch_add(ms, Ordering::SeqCst);
    }

    fn now(&self) -> i64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

impl Platform for Arc<Fs> {
    fn private_intervals(&self) -> Option<&crate::privacy::History> {
        self.privacy.get()
    }
    fn now_ms(&self) -> i64 {
        self.now()
    }
    fn offset_at(&self, _secs: i64) -> Option<i32> {
        Some(-7 * 3600)
    }
    fn own_folder(&self) -> Option<PathBuf> {
        self.own_folder_calls.fetch_add(1, Ordering::SeqCst);
        self.own.lock().unwrap().clone().map(PathBuf::from)
    }
    fn home(&self) -> Option<PathBuf> {
        Some(PathBuf::from(HOME))
    }
    fn list(&self, dir: &Path) -> Result<Vec<Listed>, ListError> {
        if let Some(error) = *self.list_error.lock().unwrap() {
            return Err(error);
        }
        let dir = dir.to_str().unwrap();
        let files = self.files.lock().unwrap();
        let listed: Vec<Listed> = files
            .iter()
            .filter(|((folder, _), _)| folder == dir)
            .map(|((folder, name), file)| Listed {
                path: PathBuf::from(format!("{folder}\\{name}")),
                name: name.clone(),
                size: file.bytes.len() as u64,
                modified_ms: file.modified_ms,
                created_ms: file.created_ms,
                regular: !file.folder,
                hidden: file.hidden,
                system: file.system,
                cloud_only: file.cloud_only,
            })
            .collect();
        if listed.is_empty() && !files.keys().any(|(folder, _)| folder == dir) && dir != OWN {
            return Err(ListError::Missing);
        }
        Ok(listed)
    }
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.reads.lock().unwrap().push(path.to_path_buf());
        let text = path.to_str().unwrap();
        let (folder, name) = text.rsplit_once('\\').unwrap();
        let files = self.files.lock().unwrap();
        match files.get(&(folder.to_string(), name.to_string())) {
            Some(file) if file.unreadable => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            Some(file) => Ok(file.bytes.clone()),
            None => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }
    fn to_png(&self, bytes: &[u8]) -> Result<Vec<u8>, ConvertError> {
        self.conversions.fetch_add(1, Ordering::SeqCst);
        if bytes.starts_with(b"BAD") {
            return Err(ConvertError::Undecodable);
        }
        if bytes.starts_with(b"BUSY") {
            return Err(ConvertError::Unavailable);
        }
        let (w, h) = if bytes.starts_with(b"HUGE") {
            (20_000, 20_000)
        } else {
            (4, 2)
        };
        Ok(png_sized(w, h, bytes))
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0; 4]);
}

fn png_sized(w: u32, h: u32, tag: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"tEXt", tag);
    chunk(&mut out, b"IEND", b"");
    out
}

fn png(tag: &str) -> Vec<u8> {
    png_sized(4, 2, tag.as_bytes())
}

fn game_bar_png(tag: &str) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &[0, 0, 0, 4, 0, 0, 0, 2, 8, 6, 0, 0, 0]);
    chunk(
        &mut out,
        b"iTXt",
        b"Microsoft.GameDVR.Title\0\0\0\0\0Desktop",
    );
    chunk(&mut out, b"tEXt", tag.as_bytes());
    chunk(&mut out, b"IEND", b"");
    out
}

/// A screenshot taken `ago` ms before NOW, in Windows' own folder.
fn shot(f: &Fixture, name: &str, ago: i64) {
    shot_in(f, OWN, name, png(name), ago);
}

fn shot_in(f: &Fixture, folder: &str, name: &str, bytes: Vec<u8>, ago: i64) {
    let at = f.fs.now() - ago;
    f.fs.put(
        folder,
        name,
        File {
            bytes,
            modified_ms: at,
            created_ms: Some(at),
            ..File::default()
        },
    );
}

struct FakeJournal {
    capability: Mutex<Capability>,
    answers: Mutex<VecDeque<Delivery>>,
    delivered: Mutex<Vec<Upload>>,
    capability_calls: AtomicUsize,
    during_send: Mutex<Option<ScreenshotsHandle>>,
    /// Sends never get an answer.
    is_silent: std::sync::atomic::AtomicBool,
}

impl FakeJournal {
    fn names(&self) -> Vec<String> {
        self.delivered
            .lock()
            .unwrap()
            .iter()
            .map(|u| u.file_hash.clone())
            .collect()
    }
    fn count(&self) -> usize {
        self.delivered.lock().unwrap().len()
    }
}

impl Journal for FakeJournal {
    type Upload = Upload;
    type Reply = Delivery;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            self.capability_calls.fetch_add(1, Ordering::SeqCst);
            *self.capability.lock().unwrap()
        })
    }
    fn deliver<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, Delivery> {
        Box::pin(async move {
            if let Some(handle) = self.during_send.lock().unwrap().take() {
                handle.restart_setup();
            }
            self.delivered.lock().unwrap().push(upload.clone());
            if self.is_silent.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            self.answers
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Delivery::Answered {
                    http_status: 200,
                    status: Some("ok".into()),
                    reason_code: None,
                })
        })
    }
    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move { true })
    }
}

struct Fixture {
    fs: Arc<Fs>,
    journal: Arc<FakeJournal>,
    worker: Worker<Arc<FakeJournal>>,
    handle: ScreenshotsHandle,
    paused: Arc<Mutex<Option<Pause>>>,
    counters: source_counters::SharedCounters,
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("screenshots");
    fixture_in(temp, dir, None)
}

fn fixture_in(temp: tempfile::TempDir, dir: PathBuf, fs: Option<Arc<Fs>>) -> Fixture {
    let fs = fs.unwrap_or_else(|| {
        let fs = Arc::new(Fs::default());
        fs.now_ms.store(NOW, Ordering::SeqCst);
        *fs.own.lock().unwrap() = Some(OWN.to_string());
        fs
    });
    let journal = Arc::new(FakeJournal {
        capability: Mutex::new(Capability::Supported),
        answers: Mutex::new(VecDeque::new()),
        delivered: Mutex::new(Vec::new()),
        capability_calls: AtomicUsize::new(0),
        during_send: Mutex::new(None),
        is_silent: std::sync::atomic::AtomicBool::new(false),
    });
    let paused: Arc<Mutex<Option<Pause>>> = Arc::new(Mutex::new(None));
    let read = Arc::clone(&paused);
    let counters = source_counters::SharedCounters::open(temp.path(), "2026-11-13").unwrap();
    let (handle, mut worker) = Worker::new(
        Arc::clone(&journal),
        Arc::new(move || *read.lock().unwrap()),
    );
    let platform: Arc<dyn Platform> = Arc::new(Arc::clone(&fs));
    worker.set_engine(Engine::open(dir.clone(), platform, Some(counters.clone())).unwrap());
    worker.publish();
    Fixture {
        fs,
        journal,
        worker,
        handle,
        paused,
        counters,
        dir,
        _temp: temp,
    }
}

/// Quit and launch again over the same ledger and folder.
fn relaunch(f: Fixture) -> Fixture {
    let Fixture { fs, dir, _temp, .. } = f;
    fixture_in(_temp, dir, Some(fs))
}

async fn call(
    f: &mut Fixture,
    build: impl FnOnce(oneshot::Sender<ScreenshotsDocument>) -> Command,
) -> Status {
    let (reply, answer) = oneshot::channel();
    f.worker.handle(build(reply)).await;
    answer.await.unwrap().status
}

async fn turn_on(f: &mut Fixture) -> Status {
    call(f, Command::TurnOn).await
}

async fn confirm(f: &mut Fixture, span: Span) -> Status {
    call(f, |reply| Command::Confirm(span, reply)).await
}

/// Look at the folder now and send until nothing more goes.
async fn look(f: &mut Fixture) {
    f.worker.next_scan.defer(Duration::ZERO);
    for _ in 0..50 {
        if !f.worker.step().await {
            break;
        }
    }
    f.worker.publish();
}

fn status(f: &Fixture) -> Status {
    f.handle.status().unwrap()
}

fn outcomes(f: &Fixture) -> Vec<Outcome> {
    f.worker
        .engine
        .as_ref()
        .unwrap()
        .ledger()
        .items
        .iter()
        .map(|i| i.outcome)
        .collect()
}

fn count_for(s: &Status, span: Span) -> u32 {
    s.counts.as_ref().map_or(0, |c| c[&span])
}

// ── states ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn nothing_is_listed_until_the_owner_turns_it_on() {
    let mut f = fixture();
    shot(&f, "Screenshot (1).png", DAY);
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::NotSetUp);
    assert_eq!(
        f.fs.reads_of("Screenshot (1).png"),
        0,
        "nothing read while off"
    );
    assert!(status(&f).counts.is_none());

    let s = turn_on(&mut f).await;
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert_eq!(count_for(&s, Span::ThirtyDays), 1);
    assert!(s.windows_folder);
    assert_eq!(
        s.folder_line.as_deref(),
        Some("Pictures \u{203A} Screenshots")
    );
}

#[tokio::test]
async fn no_folder_resolving_waits_for_one_to_be_chosen() {
    let mut f = fixture();
    *f.fs.own.lock().unwrap() = None;
    f.worker.publish();
    assert_eq!(status(&f).state, ScreenshotsState::NoFolder);
    shot_in(
        &f,
        CHOSEN,
        "Screenshot 2026-11-12 090000.png",
        png("a"),
        DAY,
    );
    let s = call(&mut f, |r| Command::ChooseFolder(CHOSEN.into(), r)).await;
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert!(!s.windows_folder);
    assert_eq!(count_for(&s, Span::ThirtyDays), 1);
}

#[tokio::test]
async fn a_count_that_failed_waits_to_be_set_up() {
    let mut f = fixture();
    *f.fs.list_error.lock().unwrap() = Some(ListError::Unreadable);
    let s = turn_on(&mut f).await;
    assert_eq!(s.state, ScreenshotsState::Choosing, "not a fault");
    assert!(s.count_failed);
    assert!(!confirm(&mut f, Span::ThirtyDays)
        .await
        .state
        .eq(&ScreenshotsState::On));

    *f.fs.list_error.lock().unwrap() = None;
    let s = call(&mut f, Command::TryAgain).await;
    assert!(!s.count_failed);
    assert!(s.counts.is_some());
}

#[tokio::test]
async fn an_unreadable_listing_holds_backfill_until_the_folder_returns() {
    let mut f = fixture();
    shot(&f, "waiting.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    *f.fs.list_error.lock().unwrap() = Some(ListError::Unreadable);

    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
    assert_eq!(status(&f).waiting, 1);

    *f.fs.list_error.lock().unwrap() = None;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
}

#[tokio::test]
async fn windows_folder_not_made_yet_reads_empty_and_a_folder_that_went_away_needs_attention() {
    let mut f = fixture();
    *f.fs.own.lock().unwrap() = Some(r"C:\Users\ana\Pictures\Shots".into());
    let s = turn_on(&mut f).await;
    assert_eq!(
        s.state,
        ScreenshotsState::Choosing,
        "a folder Windows hasn't made yet"
    );
    assert_eq!(count_for(&s, Span::All), 0);

    let mut f = fixture();
    shot_in(&f, CHOSEN, "Screenshot (2).png", png("x"), DAY);
    call(&mut f, |r| Command::ChooseFolder(CHOSEN.into(), r)).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    f.fs.remove(CHOSEN, "Screenshot (2).png");
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::FolderMissing);
    assert_eq!(status(&f).folder_name.as_deref(), Some("Desktop"));
}

// ── what a folder gives up ──────────────────────────────────────────────────

#[tokio::test]
async fn windows_own_folder_takes_every_picture_and_a_chosen_folder_only_what_windows_named() {
    let mut f = fixture();
    for folder in [OWN, CHOSEN] {
        shot_in(
            &f,
            folder,
            "Screenshot (3).png",
            png(&format!("{folder}1")),
            DAY,
        );
        shot_in(
            &f,
            folder,
            "Screenshot 2026-11-12 140000.jpg",
            png(&format!("{folder}2")),
            DAY,
        );
        shot_in(
            &f,
            folder,
            "Desktop 2026.11.12 - 14.00.00.01.png",
            game_bar_png(folder),
            DAY,
        );
        shot_in(&f, folder, "holiday.png", png(&format!("{folder}3")), DAY);
        shot_in(&f, folder, "IMG_0042.jpg", png(&format!("{folder}4")), DAY);
    }
    let s = turn_on(&mut f).await;
    assert_eq!(
        count_for(&s, Span::All),
        5,
        "every picture in Windows' folder"
    );

    let s = call(&mut f, |r| Command::ChooseFolder(CHOSEN.into(), r)).await;
    assert_eq!(count_for(&s, Span::All), 3, "the named and the marked only");
    assert_eq!(
        f.fs.reads_of(r"Desktop\IMG_0042.jpg"),
        0,
        "an unnamed JPEG isn't even read"
    );

    // Choosing Windows' own folder is still Windows' own folder.
    let s = call(&mut f, |r| Command::ChooseFolder(OWN.into(), r)).await;
    assert!(s.windows_folder);
    assert_eq!(count_for(&s, Span::All), 5);
}

#[tokio::test]
async fn what_is_never_a_screenshot_stays_out() {
    let mut f = fixture();
    shot(&f, "real.png", DAY);
    shot_in(&f, OWN, "clip.mp4", b"video".to_vec(), DAY);
    shot_in(&f, OWN, "notes.txt", b"text".to_vec(), DAY);
    shot_in(&f, OWN, "desktop.ini", b"[x]".to_vec(), DAY);
    shot_in(&f, OWN, "a.png.crdownload", b"x".to_vec(), DAY);
    shot_in(&f, OWN, "fresh.png", png("fresh"), 1_000);
    let hidden = File {
        bytes: png("h"),
        modified_ms: NOW - DAY,
        hidden: true,
        ..File::default()
    };
    f.fs.put(OWN, "hidden.png", hidden);
    let system = File {
        bytes: png("s"),
        modified_ms: NOW - DAY,
        system: true,
        ..File::default()
    };
    f.fs.put(OWN, "system.png", system);
    let folder = File {
        modified_ms: NOW - DAY,
        folder: true,
        ..File::default()
    };
    f.fs.put(OWN, "inner.png", folder);
    let s = turn_on(&mut f).await;
    assert_eq!(count_for(&s, Span::All), 1);

    // A file still being written comes in once it has settled.
    f.fs.advance(3_000);
    let s = call(&mut f, Command::TryAgain).await;
    assert_eq!(count_for(&s, Span::All), 2);
}

#[tokio::test]
async fn an_odd_name_or_a_cut_short_image_leaves_the_next_one_to_go() {
    let mut f = fixture();
    shot(&f, "撮影した写真集.png", 3 * MINUTE);
    let mut cut_short = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0".to_vec();
    cut_short.extend_from_slice(&[0, 0, 0, 0, 4]);
    shot_in(&f, OWN, "part.webp", cut_short, 2 * MINUTE);
    shot(&f, "good.png", MINUTE);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    let good = crate::sha256_hex(&png("good.png"));
    assert!(f.journal.names().contains(&good));
    assert_eq!(f.journal.count(), 3);
}

#[tokio::test]
async fn the_capture_time_comes_from_the_name_then_the_creation_then_the_change() {
    let mut f = fixture();
    // Named 09:15:30 local on the 12th, created later.
    shot_in(
        &f,
        OWN,
        "Screenshot 2026-11-12 091530.png",
        png("n"),
        MINUTE,
    );
    shot_in(&f, OWN, "made.png", png("c"), 3 * MINUTE);
    f.fs.put(
        OWN,
        "changed.png",
        File {
            bytes: png("m"),
            modified_ms: NOW - 5 * MINUTE,
            created_ms: None,
            ..File::default()
        },
    );
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    let delivered = f.journal.delivered.lock().unwrap().clone();
    let by = |at: &str| delivered.iter().find(|u| u.captured_at == at).cloned();
    let named = by("2026-11-12T09:15:30-07:00").expect("the name's own time");
    assert_eq!(named.taken_from, TakenFrom::Platform);
    assert_eq!(
        (named.day.as_str(), named.segment.as_str()),
        ("20261112", "091530_1")
    );
    assert_eq!(
        by("2026-11-13T09:57:00-07:00").unwrap().taken_from,
        TakenFrom::Platform
    );
    assert_eq!(
        by("2026-11-13T09:55:00-07:00").unwrap().taken_from,
        TakenFrom::File
    );
}

// ── the confirm ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn an_unchanged_folder_is_looked_at_without_writing_the_ledger() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    look(&mut f).await;
    let ledger = f.dir.join(crate::ledger::FILE_NAME);
    std::fs::remove_file(&ledger).unwrap();
    for _ in 0..20 {
        f.fs.advance(15_000);
        look(&mut f).await;
    }
    assert!(!ledger.exists(), "nothing changed, so nothing was written");
    assert_eq!(status(&f).last_checked_ms, Some(f.fs.now()));

    shot(&f, "b.png", MINUTE);
    look(&mut f).await;
    assert!(ledger.exists(), "a new screenshot is written");
    assert_eq!(f.journal.count(), 2);
}

#[tokio::test]
async fn confirm_freezes_the_count_and_sends_each_hash_once() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    shot(&f, "b.png", 2 * DAY);
    shot_in(&f, OWN, "a copy.png", png("a.png"), DAY);
    let s = turn_on(&mut f).await;
    assert_eq!(
        count_for(&s, Span::ThirtyDays),
        2,
        "the copy is the same screenshot"
    );
    let s = confirm(&mut f, Span::ThirtyDays).await;
    assert_eq!(s.state, ScreenshotsState::BringingIn);
    assert_eq!(s.backlog.unwrap().total, 2);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 2);
    let s = status(&f);
    assert_eq!(s.state, ScreenshotsState::On);
    assert!(s.backlog.is_none());
    look(&mut f).await;
    assert_eq!(f.journal.count(), 2, "never twice");
    assert_eq!(f.counters.screenshot_count(), 2);

    let upload = &f.journal.delivered.lock().unwrap()[0];
    assert_eq!(upload.filename, "screenshot_screen.png");
    assert_eq!(upload.content_type, "image/png");
}

#[tokio::test]
async fn screenshots_from_before_the_chosen_span_stay_out_after_the_count() {
    let mut f = fixture();
    shot(&f, "recent.png", 2 * DAY);
    shot(&f, "old.png", 60 * DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    look(&mut f).await;
    assert_eq!(
        f.journal.count(),
        1,
        "the older one never becomes a new item"
    );
    assert_eq!(f.counters.screenshot_count(), 1);
}

#[tokio::test]
async fn nothing_from_before_today_starts_from_today() {
    let mut f = fixture();
    shot(&f, "yesterday.png", DAY);
    shot(&f, "this morning.png", 2 * 3_600_000);
    let s = turn_on(&mut f).await;
    assert_eq!(count_for(&s, Span::Nothing), 1);
    confirm(&mut f, Span::Nothing).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    shot(&f, "now.png", 3_000);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 2, "and each new one after");
}

#[tokio::test]
async fn a_second_backfill_counts_only_its_own_screenshots() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    shot(&f, "b.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    call(&mut f, Command::TurnOff).await;

    shot(&f, "c.png", 100 * DAY);
    let s = turn_on(&mut f).await;
    assert!(s.turned_back_on, "what's in already isn't brought in again");
    assert_eq!(count_for(&s, Span::Year), 1, "a and b are in");
    let s = confirm(&mut f, Span::Year).await;
    let backlog = s.backlog.unwrap();
    assert_eq!((backlog.done, backlog.total), (0, 1));
    look(&mut f).await;
    assert_eq!(f.journal.count(), 3);
}

#[tokio::test]
async fn backlog_done_counts_only_delivered_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut ledger = Ledger {
        consented: true,
        enabled: true,
        confirmed: true,
        ..Ledger::default()
    };
    for (id, outcome) in [
        ("delivered", Outcome::Delivered),
        ("refused", Outcome::Refused),
        ("unreadable", Outcome::Unreadable),
        ("deleted", Outcome::Deleted),
        ("pending", Outcome::Pending),
    ] {
        let mut item = crate::ledger::Item {
            frozen: true,
            outcome,
            ..Default::default()
        };
        item.shot.id = id.into();
        item.shot.path = format!(r"{OWN}\{id}.png");
        ledger.items.push(item);
    }
    ledger.save(dir.path()).unwrap();
    let fs: Arc<dyn Platform> = Arc::new(Arc::new(Fs::default()));
    let engine = Engine::open(dir.path().to_path_buf(), fs, None).unwrap();
    let s = engine.status(false, false);
    let backlog = s.backlog.unwrap();
    assert_eq!((backlog.done, backlog.total), (1, 5));
}

#[tokio::test]
async fn turning_off_clears_the_pause_so_a_new_span_can_bring_it() {
    let mut f = fixture();
    turn_on(&mut f).await;
    confirm(&mut f, Span::Nothing).await;
    *f.paused.lock().unwrap() = Some(Pause { until_secs: None });
    look(&mut f).await;
    f.fs.advance(10 * MINUTE);
    shot(&f, "while paused.png", 5 * MINUTE);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
    *f.paused.lock().unwrap() = None;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0, "resuming doesn't catch it");

    call(&mut f, Command::TurnOff).await;
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1, "a new span is the owner's choice");
}

// ── pause ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn pause_skips_the_window_and_resume_does_not_catch_it() {
    let mut f = fixture();
    turn_on(&mut f).await;
    confirm(&mut f, Span::Nothing).await;
    look(&mut f).await;
    let paused_at = f.fs.now();
    *f.paused.lock().unwrap() = Some(Pause { until_secs: None });
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::Paused);
    f.fs.advance(10 * MINUTE);
    *f.paused.lock().unwrap() = None;
    look(&mut f).await;
    let resumed_at = f.fs.now();
    f.fs.advance(5_000);
    // Taken the moment the pause began, inside it, and the moment of resume.
    shot_in(&f, OWN, "at pause.png", png("p0"), f.fs.now() - paused_at);
    shot_in(
        &f,
        OWN,
        "during.png",
        png("p1"),
        f.fs.now() - paused_at - MINUTE,
    );
    shot_in(&f, OWN, "at resume.png", png("p2"), f.fs.now() - resumed_at);
    look(&mut f).await;
    let delivered = f.journal.names();
    assert_eq!(delivered.len(), 1, "only the moment of resume comes in");
    assert_eq!(status(&f).state, ScreenshotsState::On);
}

#[tokio::test]
async fn a_pause_that_ran_out_ends_when_it_was_due() {
    let mut f = fixture();
    turn_on(&mut f).await;
    confirm(&mut f, Span::Nothing).await;
    let until = f.fs.now() / 1000 + 300;
    *f.paused.lock().unwrap() = Some(Pause {
        until_secs: Some(until),
    });
    look(&mut f).await;
    // The app was away and came back long after the pause ran out.
    f.fs.advance(60 * MINUTE);
    *f.paused.lock().unwrap() = None;
    shot(&f, "after it ran out.png", 30 * MINUTE);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
}

#[tokio::test]
async fn what_was_chosen_from_before_still_goes_while_paused() {
    let mut f = fixture();
    shot(&f, "old.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    *f.paused.lock().unwrap() = Some(Pause { until_secs: None });
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
}

// ── delivery ────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_convertible_type_is_sent_as_png_once() {
    let mut f = fixture();
    shot_in(&f, OWN, "shot.gif", b"GIF89a-one".to_vec(), DAY);
    shot_in(&f, OWN, "shot.bmp", b"BM-two".to_vec(), DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    look(&mut f).await;
    let delivered = f.journal.delivered.lock().unwrap().clone();
    assert_eq!(delivered.len(), 2);
    for upload in &delivered {
        assert_eq!(upload.filename, "screenshot_screen.png");
        assert_eq!(upload.content_type, "image/png");
        assert!(upload.bytes.starts_with(b"\x89PNG"));
    }
}

#[tokio::test]
async fn a_size_or_type_the_journal_will_not_keep_stays_unsent_and_is_final() {
    let mut f = fixture();
    let mut big = png("big");
    big.resize(crate::rules::MAX_BYTES as usize + 1, 0);
    shot_in(&f, OWN, "big.png", big, DAY);
    shot_in(&f, OWN, "huge.tif", b"HUGE".to_vec(), DAY);
    shot_in(&f, OWN, "broken.heic", b"BAD".to_vec(), DAY);
    shot(&f, "fine.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1, "only the one it keeps");
    let s = status(&f);
    assert_eq!(s.cant_come_in, 3);
    assert_eq!(s.state, ScreenshotsState::On, "the count still completes");
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1, "final: not tried again");
}

#[tokio::test]
async fn a_converter_that_cannot_run_tries_again() {
    let mut f = fixture();
    shot_in(&f, OWN, "a.tiff", b"BUSY".to_vec(), DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(status(&f).waiting, 1);
    assert_eq!(status(&f).cant_come_in, 0);
}

#[tokio::test]
async fn a_file_deleted_before_send_counts_and_never_goes() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    shot(&f, "b.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    f.fs.remove(OWN, "a.png");
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert!(outcomes(&f).contains(&Outcome::Deleted));
    assert_eq!(
        status(&f).state,
        ScreenshotsState::On,
        "the deleted one counts as done"
    );
}

#[tokio::test]
async fn ahead_waits_and_invalid_is_final() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    shot(&f, "b.png", 2 * DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    f.journal.answers.lock().unwrap().extend([
        Delivery::Answered {
            http_status: 400,
            status: None,
            reason_code: Some("screenshot_invalid".into()),
        },
        Delivery::Answered {
            http_status: 409,
            status: None,
            reason_code: Some("screenshot_ahead".into()),
        },
    ]);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 2, "the look stops at the one that waits");
    let s = status(&f);
    assert_eq!(s.cant_come_in, 1);
    assert_eq!(s.waiting, 1);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 3, "the held one went again");
    assert_eq!(status(&f).waiting, 0);
}

#[tokio::test]
async fn at_most_eight_go_in_one_look() {
    let mut f = fixture();
    for n in 0..10 {
        shot(&f, &format!("{n}.png"), DAY + n);
    }
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    f.worker.next_scan.defer(Duration::ZERO);
    assert!(f.worker.step().await, "a full look asks for another");
    assert_eq!(f.journal.count(), SENDS_PER_LOOK);
    assert!(!f.worker.step().await);
    assert_eq!(f.journal.count(), 10);
}

#[tokio::test]
async fn an_older_journal_holds_the_shots() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    *f.journal.capability.lock().unwrap() = Capability::NotListed;
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
    let s = status(&f);
    assert!(s.waiting_for_journal);
    assert_eq!(s.waiting, 1);
    assert_eq!(s.state, ScreenshotsState::BringingIn, "on, not a fault");
}

#[tokio::test(start_paused = true)]
async fn a_journal_that_updates_is_asked_again() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    *f.journal.capability.lock().unwrap() = Capability::NotListed;
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    let asked = f.journal.capability_calls.load(Ordering::SeqCst);
    *f.journal.capability.lock().unwrap() = Capability::Supported;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0, "not before the minute is up");
    tokio::time::advance(CAPABILITY_RETRY + Duration::from_secs(1)).await;
    look(&mut f).await;
    assert!(f.journal.capability_calls.load(Ordering::SeqCst) > asked);
    assert_eq!(f.journal.count(), 1);
    assert!(!status(&f).waiting_for_journal);
}

#[tokio::test]
async fn a_new_screenshot_that_waits_across_ticks_does_not_trap() {
    let mut f = fixture();
    turn_on(&mut f).await;
    confirm(&mut f, Span::Nothing).await;
    *f.journal.capability.lock().unwrap() = Capability::Unknown;
    shot(&f, "a.png", 5_000);
    for _ in 0..5 {
        look(&mut f).await;
    }
    assert_eq!(status(&f).waiting, 1, "still waiting, still there");
    *f.journal.capability.lock().unwrap() = Capability::Supported;
    f.worker.capability.clear();
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
}

#[tokio::test]
async fn private_screenshots_stay_out_of_backfill_across_off_and_relaunch() {
    use crate::privacy::{History, Moment};
    let mut f = fixture();
    let t = |ago| Moment {
        ms: NOW - ago,
        offset_s: 0,
    };
    let h = History::open(f._temp.path(), t(DAY));
    h.begin(t(3 * MINUTE)).unwrap();
    shot(&f, "private.png", 2 * MINUTE);
    h.end(t(MINUTE)).unwrap();
    f.fs.privacy
        .get_or_init(|| History::open(f._temp.path(), t(0)));
    shot(&f, "before.png", 4 * MINUTE);
    shot(&f, "after.png", MINUTE / 2);
    assert_eq!(count_for(&turn_on(&mut f).await, Span::All), 2);
    call(&mut f, Command::TurnOff).await;
    let mut f = relaunch(f);
    assert_eq!(count_for(&turn_on(&mut f).await, Span::All), 2);
    confirm(&mut f, Span::All).await;
    look(&mut f).await;
    assert_eq!(f.fs.reads_of("private.png"), 0);
    assert_eq!(
        f.journal.names(),
        [
            crate::sha256_hex(&png("before.png")),
            crate::sha256_hex(&png("after.png"))
        ]
    );
}

#[tokio::test]
async fn a_cloud_file_is_counted_from_its_listing_and_read_only_when_it_is_sent() {
    let mut f = fixture();
    f.fs.put(
        OWN,
        "Screenshot (9).png",
        File {
            bytes: png("cloud"),
            modified_ms: NOW - DAY,
            created_ms: Some(NOW - DAY),
            cloud_only: true,
            ..File::default()
        },
    );
    let s = turn_on(&mut f).await;
    assert_eq!(count_for(&s, Span::ThirtyDays), 1);
    assert_eq!(
        f.fs.reads_of("Screenshot (9).png"),
        0,
        "the count read nothing"
    );
    confirm(&mut f, Span::ThirtyDays).await;
    assert_eq!(f.counters.screenshot_count(), 0, "not hashed yet");
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert_eq!(f.counters.screenshot_count(), 1);
}

#[tokio::test]
async fn a_screenshot_that_cannot_be_read_is_read_again() {
    let mut f = fixture();
    f.fs.put(
        OWN,
        "locked.png",
        File {
            bytes: png("locked"),
            modified_ms: NOW - DAY,
            created_ms: Some(NOW - DAY),
            unreadable: true,
            ..File::default()
        },
    );
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(status(&f).unreadable, 1);
    assert_eq!(f.journal.count(), 0);

    f.fs.files
        .lock()
        .unwrap()
        .get_mut(&(OWN.to_string(), "locked.png".to_string()))
        .unwrap()
        .unreadable = false;
    call(&mut f, Command::TryAgain).await;
    look(&mut f).await;
    assert_eq!(status(&f).unreadable, 0);
    assert_eq!(f.journal.count(), 1);
}

#[tokio::test]
async fn a_file_is_hashed_once_until_it_changes() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    for _ in 0..3 {
        call(&mut f, Command::TryAgain).await;
    }
    assert_eq!(f.fs.reads_of("a.png"), 1);
    shot(&f, "a.png", 10_000);
    call(&mut f, Command::TryAgain).await;
    assert_eq!(f.fs.reads_of("a.png"), 2);
}

// ── a new pairing ───────────────────────────────────────────────────────────

#[tokio::test]
async fn a_new_pairing_asks_again_and_sends_nothing_until_the_count() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);

    f.handle.restart_setup();
    f.worker.restart_if_asked().await;
    look(&mut f).await;
    let s = status(&f);
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert!(!s.turned_back_on, "a new journal, not a turn back on");
    assert!(s.returning, "it was on, so status can't say all caught up");
    assert_eq!(
        count_for(&s, Span::ThirtyDays),
        1,
        "the new journal gets what the old one had"
    );
    assert_eq!(f.journal.count(), 1, "nothing before the count");

    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 2, "sent again, to the new journal");
    assert_eq!(
        f.counters.screenshot_count(),
        1,
        "still one screenshot taken in"
    );
}

#[tokio::test]
async fn a_new_pairing_while_off_asks_again_when_turned_on() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    call(&mut f, Command::TurnOff).await;
    f.handle.restart_setup();
    f.worker.restart_if_asked().await;
    let s = turn_on(&mut f).await;
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert!(!s.turned_back_on);
    assert!(s.returning);
    assert!(!call(&mut f, Command::TurnOff).await.returning);
    assert_eq!(count_for(&s, Span::ThirtyDays), 1);
}

#[tokio::test]
async fn a_screenshot_waiting_when_a_new_pairing_lands_still_goes() {
    let mut f = fixture();
    turn_on(&mut f).await;
    confirm(&mut f, Span::Nothing).await;
    *f.journal.capability.lock().unwrap() = Capability::Unknown;
    shot(&f, "waiting.png", 5_000);
    look(&mut f).await;
    assert_eq!(status(&f).waiting, 1);

    *f.journal.capability.lock().unwrap() = Capability::Supported;
    f.handle.restart_setup();
    f.worker.restart_if_asked().await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0, "not before the count");
    confirm(&mut f, Span::Nothing).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
}

#[tokio::test]
async fn a_new_pairing_during_a_send_leaves_no_outcome_and_does_not_trap() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    shot(&f, "b.png", DAY + 1);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    *f.journal.during_send.lock().unwrap() = Some(f.handle.clone());
    f.worker.next_scan.defer(Duration::ZERO);
    f.worker.step().await;
    assert_eq!(f.journal.count(), 1, "the look stopped at the new pairing");
    assert!(
        !outcomes(&f).contains(&Outcome::Delivered),
        "the old journal's answer records nothing"
    );
    f.worker.restart_if_asked().await;
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::Choosing);
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 3, "both go to the new journal");
    assert_eq!(status(&f).state, ScreenshotsState::On);
}

// ── across launches ─────────────────────────────────────────────────────────

#[tokio::test]
async fn a_relaunch_starts_nothing_again_and_catches_up() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);

    // Quit, take one while the app is closed, launch again.
    let fs = Arc::clone(&f.fs);
    let mut f = relaunch(f);
    fs.advance(30 * MINUTE);
    shot(&f, "while closed.png", 10 * MINUTE);
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::On, "no chooser again");
    assert_eq!(
        f.journal.count(),
        1,
        "only the new one, to this launch's journal"
    );
    assert_eq!(f.journal.names().len(), 1);
}

#[tokio::test]
async fn a_ledger_saved_before_newer_fields_still_loads() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(crate::ledger::FILE_NAME),
        r#"{"v":1,"consented":true,"enabled":true,"confirmed":true,"items":[{"id":"ab","path":"C:\\x.png","outcome":"delivered"}]}"#,
    )
    .unwrap();
    let ledger = Ledger::load(&dir).unwrap();
    assert!(ledger.confirmed);
    assert_eq!(ledger.items[0].outcome, Outcome::Delivered);
    assert!(ledger.pause_windows.is_empty());
    let f = fixture_in(temp, dir, None);
    assert_eq!(status(&f).state, ScreenshotsState::On);
}

#[tokio::test]
async fn a_ledger_that_does_not_read_is_set_aside() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(crate::ledger::FILE_NAME), b"not json").unwrap();
    let f = fixture_in(temp, dir.clone(), None);
    assert_eq!(status(&f).state, ScreenshotsState::NotSetUp);
    assert!(dir.join("ledger.json.unreadable").exists());
}

#[tokio::test]
async fn the_running_source_takes_a_new_pairing_without_a_command() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    let Fixture {
        worker,
        handle,
        _temp,
        ..
    } = f;
    let mut state = handle.state_changes();
    let task = tokio::spawn(worker.run());
    handle.restart_setup();
    tokio::time::timeout(Duration::from_secs(10), async {
        while *state.borrow_and_update() != Some(ScreenshotsState::Choosing) {
            state.changed().await.unwrap();
        }
    })
    .await
    .expect("back to the chooser");
    task.abort();
}

#[tokio::test]
async fn choosing_another_folder_counts_again() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    shot_in(&f, CHOSEN, "Screenshot (1).png", png("other"), DAY);
    let s = call(&mut f, |r| Command::ChooseFolder(CHOSEN.into(), r)).await;
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert_eq!(s.folder_name.as_deref(), Some("Desktop"));
    assert_eq!(count_for(&s, Span::ThirtyDays), 1);
}

#[tokio::test]
async fn a_cloud_file_already_in_is_not_sent_again() {
    let mut f = fixture();
    let cloud = File {
        bytes: png("cloud"),
        modified_ms: NOW - DAY,
        created_ms: Some(NOW - DAY),
        cloud_only: true,
        ..File::default()
    };
    f.fs.put(OWN, "Screenshot (9).png", cloud);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    // Still only in the cloud on every later look.
    look(&mut f).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    call(&mut f, Command::TurnOff).await;
    let s = turn_on(&mut f).await;
    assert_eq!(count_for(&s, Span::ThirtyDays), 0, "it's in already");
}

#[tokio::test]
async fn never_turned_on_is_ready_to_set_up_and_turned_off_is_off() {
    let mut f = fixture();
    assert_eq!(status(&f).state, ScreenshotsState::NotSetUp);
    assert_eq!(turn_on(&mut f).await.state, ScreenshotsState::Choosing);
    let s = call(&mut f, Command::TurnOff).await;
    assert_eq!(s.state, ScreenshotsState::Off, "it was on, so now it's off");
    let f = relaunch(f);
    assert_eq!(
        status(&f).state,
        ScreenshotsState::Off,
        "and stays off across a launch"
    );
}

#[tokio::test]
async fn replacement_with_identical_stat_needs_a_fresh_scan() {
    let mut f = fixture();
    shot_in(&f, OWN, "same.png", png("first"), DAY);
    shot(&f, "next.png", MINUTE);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    let old = Ledger::load(&f.dir).unwrap().items[0].shot.id.clone();
    shot_in(&f, OWN, "same.png", png("other"), DAY);
    look(&mut f).await;
    assert_eq!(f.fs.reads_of("same.png"), 2, "count and prepare only");
    assert_eq!(f.fs.reads_of("next.png"), 2);
    assert_eq!(f.journal.count(), 1);
    assert_eq!(
        f.journal.delivered.lock().unwrap()[0].bytes,
        png("next.png")
    );
    let ledger = Ledger::load(&f.dir).unwrap();
    assert_eq!(ledger.items[0].shot.id, old);
    assert_eq!(ledger.items[0].outcome, Outcome::Deleted);
    assert_eq!(status(&f).waiting, 0);

    look(&mut f).await;
    assert_eq!(f.fs.reads_of("same.png"), 4, "fresh scan and prepare");
    assert_eq!(f.journal.count(), 2);
    assert_eq!(f.journal.delivered.lock().unwrap()[1].bytes, png("other"));
    let ledger = Ledger::load(&f.dir).unwrap();
    assert!(!ledger.items[2].frozen);
    assert_eq!(ledger.items[2].outcome, Outcome::Delivered);
    assert_ne!(ledger.items[2].shot.id, old);
    f = relaunch(f);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
}

#[tokio::test]
async fn replacement_does_not_inherit_the_game_bar_marker() {
    let mut f = fixture();
    let mut bytes = game_bar_png("first");
    shot_in(&f, CHOSEN, "clip.png", bytes.clone(), DAY);
    turn_on(&mut f).await;
    call(&mut f, |r| Command::ChooseFolder(CHOSEN.into(), r)).await;
    confirm(&mut f, Span::ThirtyDays).await;
    let marker = bytes.windows(9).position(|s| s == b"Microsoft").unwrap();
    bytes[marker] = b'X';
    shot_in(&f, CHOSEN, "clip.png", bytes, DAY);
    look(&mut f).await;
    look(&mut f).await;
    assert_eq!(outcomes(&f), [Outcome::Deleted]);
    assert_eq!(f.fs.reads_of("clip.png"), 3);
    assert_eq!(f.journal.count(), 0);
    f = relaunch(f);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
    shot_in(&f, CHOSEN, "clip.png", game_bar_png("second"), MINUTE);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert_eq!(
        f.journal.delivered.lock().unwrap()[0].bytes,
        game_bar_png("second")
    );
}

#[tokio::test]
async fn replacement_is_checked_before_conversion_and_cannot_inherit_frozen_history() {
    let mut f = fixture();
    shot_in(&f, OWN, "same.gif", b"GIF".to_vec(), DAY);
    shot(&f, "frozen.png", MINUTE);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    *f.paused.lock().unwrap() = Some(Pause { until_secs: None });
    shot_in(&f, OWN, "same.gif", b"BAD".to_vec(), 0);
    look(&mut f).await;
    assert_eq!(outcomes(&f), [Outcome::Deleted, Outcome::Delivered]);
    assert_eq!(f.journal.count(), 1);
    assert_eq!(
        f.journal.delivered.lock().unwrap()[0].bytes,
        png("frozen.png")
    );
    f = relaunch(f);
    f.fs.advance(MINUTE);
    look(&mut f).await;
    assert_eq!(outcomes(&f), [Outcome::Deleted, Outcome::Delivered]);
    assert_eq!(f.fs.conversions.load(Ordering::SeqCst), 0);
    shot_in(&f, OWN, "same.gif", b"GIF2".to_vec(), 0);
    f.fs.advance(MINUTE);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert_eq!(
        f.journal.delivered.lock().unwrap()[0].bytes,
        png_sized(4, 2, b"GIF2")
    );
}

#[tokio::test]
async fn replacement_with_new_stat_can_go_under_its_own_time_only() {
    let mut f = fixture();
    shot_in(&f, OWN, "same.png", png("first"), DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    shot_in(&f, OWN, "same.png", png("other"), MINUTE);
    look(&mut f).await;
    assert_eq!(outcomes(&f), [Outcome::Deleted, Outcome::Delivered]);
    assert_eq!(f.journal.count(), 1);
    let upload = f.journal.delivered.lock().unwrap()[0].clone();
    assert_eq!(upload.bytes, png("other"));
    assert_eq!(upload.captured_at, "2026-11-13T09:59:00-07:00");
    let ledger = Ledger::load(&f.dir).unwrap();
    assert_eq!(
        ledger.items[1].shot.captured_at,
        Some((NOW - MINUTE) / 1000)
    );
    assert_eq!(ledger.items[1].shot.id, upload.file_hash);
    assert!(!ledger.items[1].frozen);
}

#[tokio::test]
async fn replacement_outside_history_waits_for_a_new_choice() {
    let mut f = fixture();
    shot_in(&f, OWN, "same.png", png("first"), DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    shot_in(&f, OWN, "same.png", png("other"), 40 * DAY);
    look(&mut f).await;
    assert_eq!(outcomes(&f), [Outcome::Deleted]);
    assert_eq!(f.journal.count(), 0);
    f = relaunch(f);
    look(&mut f).await;
    f.handle.restart_setup();
    f.worker.restart_if_asked().await;
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::Choosing);
    assert_eq!(f.journal.count(), 0);
    confirm(&mut f, Span::All).await;
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert_eq!(f.journal.delivered.lock().unwrap()[0].bytes, png("other"));
}

#[tokio::test]
async fn held_cloud_replacement_preserves_the_delivered_copy_after_restart() {
    let mut f = fixture();
    shot(&f, "local.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    let mut cloud = File {
        bytes: png("local.png"),
        modified_ms: NOW - MINUTE,
        created_ms: Some(NOW - MINUTE),
        cloud_only: true,
        ..File::default()
    };
    f.fs.put(OWN, "cloud.png", cloud.clone());
    f.journal
        .answers
        .lock()
        .unwrap()
        .push_back(Delivery::Answered {
            http_status: 503,
            status: None,
            reason_code: None,
        });
    look(&mut f).await;
    assert_eq!(f.fs.reads_of("cloud.png"), 1);
    assert_eq!(outcomes(&f), [Outcome::Delivered, Outcome::Held]);
    let ledger = Ledger::load(&f.dir).unwrap();
    assert_eq!(ledger.items[0].shot.id, ledger.items[1].shot.id);
    f = relaunch(f);
    cloud.bytes = png("other.png");
    f.fs.put(OWN, "cloud.png", cloud);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 0);
    assert_eq!(outcomes(&f), [Outcome::Delivered, Outcome::Deleted]);
    f = relaunch(f);
    look(&mut f).await;
    assert_eq!(f.fs.reads_of("cloud.png"), 2);
    assert_eq!(f.journal.count(), 0);
    assert_eq!(outcomes(&f), [Outcome::Delivered, Outcome::Deleted]);
}

#[tokio::test]
async fn two_consecutive_unreadable_listings_surface_folder_unreadable_and_recover() {
    let mut f = fixture();
    shot(&f, "a.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::On);

    // First background unreadable scan stays quiet (transient tolerance).
    *f.fs.list_error.lock().unwrap() = Some(ListError::Unreadable);
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::On);

    // Second consecutive unreadable scan surfaces FolderUnreadable.
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::FolderUnreadable);

    // Recovery on a readable scan clears FolderUnreadable and resets the streak.
    *f.fs.list_error.lock().unwrap() = None;
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::On);

    // Explicit TryAgain fails fast on the first unreadable scan.
    *f.fs.list_error.lock().unwrap() = Some(ListError::Unreadable);
    let s = call(&mut f, Command::TryAgain).await;
    assert_eq!(s.state, ScreenshotsState::FolderUnreadable);

    // A missing folder takes precedence over FolderUnreadable.
    *f.fs.list_error.lock().unwrap() = Some(ListError::Missing);
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::FolderMissing);

    // Missing -> Unreadable transition clears self.missing so TryAgain surfaces FolderUnreadable.
    *f.fs.list_error.lock().unwrap() = Some(ListError::Missing);
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::FolderMissing);
    *f.fs.list_error.lock().unwrap() = Some(ListError::Unreadable);
    call(&mut f, Command::TryAgain).await;
    assert_eq!(status(&f).state, ScreenshotsState::FolderUnreadable);

    // Re-pairing clears FolderUnreadable and returns to Choosing.
    f.handle.restart_setup();
    f.worker.restart_if_asked().await;
    *f.fs.list_error.lock().unwrap() = None;
    look(&mut f).await;
    assert_eq!(status(&f).state, ScreenshotsState::Choosing);
}

#[tokio::test]
async fn privacy_unavailable_fails_closed_without_raising_folder_unreadable() {
    use crate::privacy::{History, Moment};

    let t = |ago| Moment {
        ms: NOW - ago,
        offset_s: 0,
    };

    // Before confirmation: corrupt private-intervals.json fails count cleanly, stays Choosing.
    let mut pre = fixture();
    shot(&pre, "waiting.png", DAY);
    std::fs::write(pre._temp.path().join("private-intervals.json"), b"{corrupt").unwrap();
    pre.fs
        .privacy
        .get_or_init(|| History::open(pre._temp.path(), t(0)));
    let s = turn_on(&mut pre).await;
    assert_eq!(s.state, ScreenshotsState::Choosing);
    assert!(s.count_failed);

    // Once confirmed, corrupt private-intervals.json holds delivery fail-closed via
    // engine.rs PrivacyUnavailable without raising FolderUnreadable across repeated scans or TryAgain.
    let mut f = fixture();
    shot(&f, "waiting.png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    let Fixture { dir, _temp, .. } = f;
    std::fs::write(_temp.path().join("private-intervals.json"), b"{corrupt").unwrap();
    let mut f = fixture_in(_temp, dir, None);
    shot(&f, "waiting.png", DAY);
    f.fs.privacy
        .get_or_init(|| History::open(f._temp.path(), t(0)));
    look(&mut f).await;
    look(&mut f).await;
    let s = call(&mut f, Command::TryAgain).await;
    assert_eq!(f.journal.count(), 0);
    assert_eq!(s.state, ScreenshotsState::BringingIn);
    assert_eq!(s.waiting, 1);

    // When privacy state is repaired, delivery resumes cleanly.
    let Fixture { dir, _temp, .. } = f;
    std::fs::remove_file(_temp.path().join("private-intervals.json")).unwrap();
    let mut f = fixture_in(_temp, dir, None);
    shot(&f, "waiting.png", DAY);
    f.fs.privacy
        .get_or_init(|| History::open(f._temp.path(), t(0)));
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert_eq!(status(&f).state, ScreenshotsState::On);
}

#[tokio::test(start_paused = true)]
async fn disabled_worker_parks_without_polling_and_wakes_immediately_on_turn_on() {
    let Fixture {
        worker,
        handle,
        fs,
        _temp,
        ..
    } = fixture();
    let task = tokio::spawn(worker.run());

    // Initial startup publishes once and then parks.
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_millis(50)).await;
    tokio::task::yield_now().await;
    let calls_after_boot = fs.own_folder_calls.load(Ordering::SeqCst);
    assert!(
        calls_after_boot > 0,
        "initial boot publish must query own_folder at least once"
    );

    // Advancing 60s of virtual time while disabled must trigger ZERO own_folder() polls.
    tokio::time::advance(Duration::from_secs(60)).await;
    tokio::task::yield_now().await;
    assert_eq!(
        fs.own_folder_calls.load(Ordering::SeqCst),
        calls_after_boot,
        "disabled screenshots worker must not poll every 1s"
    );

    // Turning on wakes the parked worker immediately.
    let doc = handle.turn_on().await.expect("turn_on reply");
    assert_eq!(doc.status.state, ScreenshotsState::Choosing);
    assert!(fs.own_folder_calls.load(Ordering::SeqCst) > calls_after_boot);

    drop(handle);
    let _ = task.await;
}

// ── choices that can't be saved, and quitting ───────────────────────────────

/// Keep the ledger from being replaced, whoever asks, with a folder that has something
/// in it where the new file is first written.
fn block_saves(dir: &Path, is_blocked: bool) {
    let tmp = dir.join("ledger.json.tmp");
    if is_blocked {
        std::fs::create_dir_all(tmp.join("in-the-way")).unwrap();
    } else {
        std::fs::remove_dir_all(tmp).unwrap();
    }
}

async fn source_that_is_on() -> Fixture {
    let mut f = fixture();
    shot(&f, "Screenshot (1).png", DAY);
    turn_on(&mut f).await;
    confirm(&mut f, Span::ThirtyDays).await;
    f
}

/// Ask for Off without waiting for the answer.
async fn ask_off(handle: &ScreenshotsHandle) {
    let handle = handle.clone();
    tokio::spawn(async move { handle.turn_off().await });
    tokio::task::yield_now().await;
}

#[tokio::test(start_paused = true)]
async fn an_off_that_cant_be_saved_counts_at_once_and_is_saved_later() {
    let mut f = source_that_is_on().await;
    block_saves(&f.dir, true);
    let off = call(&mut f, Command::TurnOff).await;
    assert_eq!(off.state, ScreenshotsState::Off);
    assert!(off.choice_unsaved);
    let mut changes = f.handle.status_changes();
    changes.mark_unchanged();
    tokio::spawn(f.worker.run());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(f.handle.status().unwrap().choice_unsaved);
    assert!(Ledger::load(&f.dir).unwrap().enabled);

    block_saves(&f.dir, false);
    tokio::time::sleep(SCAN_IDLE + TICK).await;
    assert!(!f.handle.status().unwrap().choice_unsaved);
    assert!(changes.has_changed().unwrap());
    assert!(!Ledger::load(&f.dir).unwrap().enabled);
    assert_eq!(f.journal.count(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_receipt_that_cant_be_saved_is_saved_later_without_a_notice() {
    let mut f = source_that_is_on().await;
    block_saves(&f.dir, true);
    look(&mut f).await;
    assert_eq!(f.journal.count(), 1);
    assert!(!status(&f).choice_unsaved);
    block_saves(&f.dir, false);
    tokio::spawn(f.worker.run());
    tokio::time::sleep(SCAN_IDLE + TICK).await;
    let saved = Ledger::load(&f.dir).unwrap();
    assert_eq!(saved.items[0].outcome, Outcome::Delivered);
}

#[tokio::test(start_paused = true)]
async fn an_off_still_waiting_at_quit_is_saved() {
    let f = source_that_is_on().await;
    ask_off(&f.handle).await;
    // Both are waiting before the worker first runs.
    let quit = tokio::spawn({
        let handle = f.handle.clone();
        async move { handle.shutdown().await }
    });
    tokio::task::yield_now().await;
    tokio::spawn(f.worker.run());
    quit.await.unwrap();
    assert!(!Ledger::load(&f.dir).unwrap().enabled);
    // Asked again once it has, it returns at once.
    let again = tokio::time::Instant::now();
    f.handle.shutdown().await;
    assert!(again.elapsed().is_zero());
}

#[tokio::test(start_paused = true)]
async fn an_off_chosen_during_a_send_that_outlasts_quitting_is_saved() {
    let f = source_that_is_on().await;
    f.journal.is_silent.store(true, Ordering::SeqCst);
    tokio::spawn(f.worker.run());
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(f.journal.count(), 1);
    ask_off(&f.handle).await;
    let asked = tokio::time::Instant::now();
    f.handle.shutdown().await;
    assert!(asked.elapsed() < Duration::from_secs(4));
    assert!(!Ledger::load(&f.dir).unwrap().enabled);
}

#[tokio::test]
async fn refused_and_unreadable_clear_on_delete_replace_turn_off_confirm_and_restart_setup() {
    // 1. Delete clears Refused and advances status_changes; unsettled mid-write and
    //    OneDrive cloud-only placeholders at the same path do NOT false-clear Refused.
    {
        let mut f = fixture();
        shot_in(&f, OWN, "bad.heic", b"BAD".to_vec(), DAY);
        turn_on(&mut f).await;
        confirm(&mut f, Span::ThirtyDays).await;

        let mut changes = f.handle.status_changes();
        changes.borrow_and_update();
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert!(changes.has_changed().unwrap());

        // Mid-write unsettled file at the same path must keep Refused.
        shot_in(&f, OWN, "bad.heic", png("partial"), 500);
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);

        // OneDrive cloud-only placeholder at the same path must keep Refused.
        f.fs.put(
            OWN,
            "bad.heic",
            File {
                bytes: b"BAD".to_vec(),
                modified_ms: NOW - DAY,
                created_ms: Some(NOW - DAY),
                cloud_only: true,
                ..File::default()
            },
        );
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);

        // Deleting the file clears Refused and advances status_changes.
        changes.borrow_and_update();
        f.fs.remove(OWN, "bad.heic");
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert!(changes.has_changed().unwrap());
    }

    // 2. Replacing a refused file in place with a different readable file clears Refused
    //    and delivers the replacement.
    {
        let mut f = fixture();
        shot_in(&f, OWN, "shot.png", png("refused-by-journal"), DAY);
        turn_on(&mut f).await;
        confirm(&mut f, Span::ThirtyDays).await;
        f.journal
            .answers
            .lock()
            .unwrap()
            .push_back(Delivery::Answered {
                http_status: 400,
                status: None,
                reason_code: Some("screenshot_invalid".into()),
            });
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert_eq!(f.journal.count(), 1);

        let mut changes = f.handle.status_changes();
        changes.borrow_and_update();
        shot_in(&f, OWN, "shot.png", png("fixed-replacement"), MINUTE);
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert_eq!(f.journal.count(), 2);
        assert!(changes.has_changed().unwrap());
    }

    // 3. Hydrated `cloud:<path>` Prepared::Refused (file_hash: None) stays Refused
    //    without looping or double-counting count_taken, and still clears when replaced/deleted.
    {
        let mut f = fixture();
        f.fs.put(
            OWN,
            "cloud-bad.heic",
            File {
                bytes: b"BAD".to_vec(),
                modified_ms: NOW - DAY,
                created_ms: Some(NOW - DAY),
                cloud_only: true,
                ..File::default()
            },
        );
        turn_on(&mut f).await;
        confirm(&mut f, Span::ThirtyDays).await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert_eq!(f.fs.conversions.load(Ordering::SeqCst), 1);
        assert_eq!(f.counters.screenshot_count(), 0);

        // Simulate OneDrive hydrating the same refused file in place.
        f.fs.files
            .lock()
            .unwrap()
            .get_mut(&(OWN.to_string(), "cloud-bad.heic".to_string()))
            .unwrap()
            .cloud_only = false;
        look(&mut f).await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert_eq!(outcomes(&f), [Outcome::Refused]);
        assert_eq!(
            f.fs.conversions.load(Ordering::SeqCst),
            1,
            "hydrated refused cloud item must not loop prepare/convert"
        );
        assert_eq!(
            f.counters.screenshot_count(),
            0,
            "hydrated refused cloud item must not increment count_taken"
        );

        // Replacing the hydrated file with a valid file clears Refused and delivers.
        shot_in(&f, OWN, "cloud-bad.heic", b"GOOD".to_vec(), MINUTE);
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert_eq!(f.journal.count(), 1);
    }

    // 4. turn_off() -> turn_on() -> confirm(Span::Nothing) clears out-of-span Refused and Unreadable.
    {
        let mut f = fixture();
        shot_in(&f, OWN, "old-bad.heic", b"BAD".to_vec(), 2 * DAY);
        f.fs.put(
            OWN,
            "old-locked.png",
            File {
                bytes: png("locked"),
                modified_ms: NOW - 2 * DAY,
                created_ms: Some(NOW - 2 * DAY),
                unreadable: true,
                ..File::default()
            },
        );
        turn_on(&mut f).await;
        confirm(&mut f, Span::ThirtyDays).await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert_eq!(status(&f).unreadable, 1);

        call(&mut f, Command::TurnOff).await;
        turn_on(&mut f).await;
        confirm(&mut f, Span::Nothing).await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert_eq!(status(&f).unreadable, 0);
    }

    // 5. restart_setup() clears prior Refused and Unreadable so Journal A never poisons Journal B.
    {
        let mut f = fixture();
        shot_in(&f, OWN, "refused-a.png", png("refused-on-a"), 2 * DAY);
        f.fs.put(
            OWN,
            "locked-a.png",
            File {
                bytes: png("locked"),
                modified_ms: NOW - 2 * DAY,
                created_ms: Some(NOW - 2 * DAY),
                unreadable: true,
                ..File::default()
            },
        );
        turn_on(&mut f).await;
        confirm(&mut f, Span::ThirtyDays).await;
        f.journal
            .answers
            .lock()
            .unwrap()
            .push_back(Delivery::Answered {
                http_status: 400,
                status: None,
                reason_code: Some("screenshot_invalid".into()),
            });
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 1);
        assert_eq!(status(&f).unreadable, 1);

        f.handle.restart_setup();
        f.worker.restart_if_asked().await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert_eq!(status(&f).unreadable, 0);
        confirm(&mut f, Span::Nothing).await;
        look(&mut f).await;
        assert_eq!(status(&f).cant_come_in, 0);
        assert_eq!(status(&f).unreadable, 0);
    }
}
