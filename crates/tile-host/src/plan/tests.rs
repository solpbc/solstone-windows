// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

const ID: &str = "tl_0123456789abcdef01234567";

fn block_on<F: Future>(future: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
    }
}

fn read(lock: LockRevision) -> StatusRead {
    StatusRead::Read {
        tiles_on: true,
        lock,
    }
}

fn rev(text: &str) -> LockRevision {
    LockRevision::Revision(text.into())
}

const OPEN: Hello = Hello {
    protected: false,
    journal_admitted: false,
};

/// A recording fake of the app's effects.
struct Fake {
    log: RefCell<Vec<String>>,
    last_known_on: bool,
    runtime: Option<&'static str>,
    status: StatusRead,
    hello: Hello,
    reload_holds: bool,
    prompt_ok: bool,
    packages: RefCell<VecDeque<Result<&'static str, Refusal>>>,
    sessions: RefCell<VecDeque<Result<&'static str, Refusal>>>,
    current_revision: Option<LockRevision>,
    register: Result<(), Refusal>,
    locks: Generation,
    bump_at: Option<&'static str>,
    next_session: Cell<u32>,
    /// The tile already open, with the revision it opened under.
    open_tile: Option<(&'static str, LockRevision)>,
    /// What `current_revision` says after registration.
    revision_after_register: RefCell<Option<LockRevision>>,
}

impl Fake {
    fn new(status: StatusRead) -> Self {
        Self {
            log: RefCell::default(),
            last_known_on: true,
            runtime: Some("152.0.3000.0"),
            status,
            hello: OPEN,
            reload_holds: true,
            prompt_ok: true,
            packages: RefCell::new(VecDeque::from([Ok("bafyman")])),
            sessions: RefCell::new(VecDeque::from([Ok("bafyman")])),
            current_revision: None,
            register: Ok(()),
            locks: Generation::new(),
            bump_at: None,
            next_session: Cell::new(0),
            open_tile: None,
            revision_after_register: RefCell::new(None),
        }
    }

    fn step(&self, name: impl Into<String>) {
        let name = name.into();
        if self.bump_at == Some(name.split(':').next().unwrap_or("")) {
            self.locks.bump();
        }
        self.log.borrow_mut().push(name);
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    fn logged(&self, name: &str) -> bool {
        self.log.borrow().iter().any(|entry| entry == name)
    }

    fn status_lock(&self) -> LockRevision {
        match &self.status {
            StatusRead::Read { lock, .. } => lock.clone(),
            _ => LockRevision::Unknown,
        }
    }
}

impl OpenEffects for Fake {
    type Window = u32;
    type Package = &'static str;

    async fn last_known_on(&self) -> bool {
        self.step("last_known");
        self.last_known_on
    }
    async fn runtime_version(&self) -> Option<String> {
        self.step("runtime");
        self.runtime.map(str::to_owned)
    }
    fn lock_ticket(&self) -> Ticket {
        self.step("ticket");
        self.locks.capture()
    }
    fn lock_holds(&self, ticket: Ticket) -> bool {
        self.locks.holds(ticket)
    }
    async fn status(&self, _entry: Entry) -> StatusRead {
        self.step("status");
        self.status.clone()
    }
    async fn hello(&self) -> Hello {
        self.step("hello");
        self.hello
    }
    fn reload_holds(&self, _revision: &LockRevision) -> bool {
        self.step("reload_holds");
        self.reload_holds
    }
    async fn focus_if_open(&self, tile_id: &str, revision: &LockRevision) -> bool {
        let focused = self
            .open_tile
            .as_ref()
            .is_some_and(|(open, under)| *open == tile_id && under == revision);
        if focused {
            self.step("focus");
        }
        focused
    }
    async fn hello_window(&self) -> Option<u32> {
        self.step("hello_window");
        Some(7)
    }
    async fn hello_prompt(&self, _window: &u32) -> bool {
        self.step("hello_prompt");
        self.prompt_ok
    }
    fn drop_window(&self, window: u32) {
        self.step(format!("drop_window:{window}"));
    }
    async fn journal_pin(&self) {
        self.step("journal_pin");
    }
    async fn close_open_tile(&self, keep_window: bool) {
        self.step(format!("close_open_tile:{keep_window}"));
    }
    async fn package(&self, _tile_id: &str) -> Result<(String, &'static str), Refusal> {
        self.step("package");
        let next = self
            .packages
            .borrow_mut()
            .pop_front()
            .unwrap_or(Ok("bafyman"));
        next.map(|cid| (cid.to_owned(), cid))
    }
    async fn session_open(&self, _tile_id: &str) -> Result<Session, Refusal> {
        self.step("session_open");
        let n = self.next_session.get() + 1;
        self.next_session.set(n);
        let next = self
            .sessions
            .borrow_mut()
            .pop_front()
            .unwrap_or(Ok("bafyman"));
        next.map(|cid| Session {
            id: format!("s{n}"),
            manifest_cid: cid.to_owned(),
            ready: json!({"ready": true}),
        })
    }
    fn session_close(&self, session_id: &str) {
        self.step(format!("session_close:{session_id}"));
    }
    fn current_revision(&self) -> LockRevision {
        let registered = self.log.borrow().iter().any(|e| e.starts_with("register"));
        if registered {
            if let Some(after) = self.revision_after_register.borrow().clone() {
                return after;
            }
        }
        self.current_revision
            .clone()
            .unwrap_or_else(|| self.status_lock())
    }
    async fn register(
        &self,
        window: Option<u32>,
        package: &'static str,
        session: &Session,
        _revision: LockRevision,
        _ticket: Ticket,
        reload: bool,
    ) -> Result<(), Refusal> {
        self.step(format!(
            "register:{window:?}:{package}:{}:{reload}",
            session.id
        ));
        self.register
    }
}

fn run(fake: &Fake, entry: Entry) -> Outcome {
    block_on(run_open(fake, entry, ID))
}

#[test]
fn an_open_with_no_lock_runs_every_step_in_order_and_keeps_its_session() {
    let fake = Fake::new(read(LockRevision::Off));
    assert_eq!(run(&fake, Entry::Dashboard), Outcome::Opened);
    assert_eq!(
        fake.log(),
        [
            "runtime",
            "ticket",
            "status",
            "hello",
            "close_open_tile:false",
            "package",
            "session_open",
            "register:None:bafyman:s1:false",
        ]
    );
    // Registration ends the open; nothing waits on the tile's own ready.
}

#[test]
fn f3_an_old_or_unreadable_webview2_refuses_before_any_read_window_or_route() {
    for runtime in [
        Some("151.0.0.0"),
        Some("151.0.9999.0"),
        Some(""),
        Some("nope"),
        None,
    ] {
        for entry in [Entry::Dashboard, Entry::Card, Entry::Reload, Entry::Link] {
            let mut fake = Fake::new(read(LockRevision::Off));
            fake.runtime = runtime;
            assert_eq!(
                run(&fake, entry),
                Outcome::Refused(Refusal::PlatformGate),
                "{entry:?} {runtime:?}"
            );
            let expected: &[&str] = if entry == Entry::Link {
                &["last_known", "runtime"]
            } else {
                &["runtime"]
            };
            assert_eq!(fake.log(), expected, "{entry:?} {runtime:?}");
        }
    }
    assert_eq!(Refusal::PlatformGate.status(), "unsupported");
    assert_eq!(Refusal::PlatformGate.reason(), Some("platform_gate"));
}

#[test]
fn dark_a_link_while_tiles_are_not_known_on_does_what_the_app_did_before() {
    for runtime in [Some("151.0.0.0"), Some("152.0.0.0")] {
        let mut fake = Fake::new(StatusRead::Unreachable);
        fake.last_known_on = false;
        fake.runtime = runtime;
        assert_eq!(run(&fake, Entry::Link), Outcome::Base);
        assert_eq!(fake.log(), ["last_known"]);
    }
}

#[test]
fn an_invalid_id_is_not_available_before_anything_else() {
    let fake = Fake::new(read(LockRevision::Off));
    assert_eq!(
        block_on(run_open(&fake, Entry::Dashboard, "tl_0123")),
        Outcome::Refused(Refusal::NotAvailable)
    );
    assert_eq!(fake.log(), ["runtime"]);
}

#[test]
fn offline_or_tiles_off_refuse_before_hello_is_probed() {
    for (status, refusal) in [
        (StatusRead::NotConnected, Refusal::JournalOffline),
        (StatusRead::Unreachable, Refusal::JournalOffline),
        (
            StatusRead::Read {
                tiles_on: false,
                lock: LockRevision::Off,
            },
            Refusal::TilesOff,
        ),
    ] {
        for entry in [Entry::Dashboard, Entry::Card, Entry::Link, Entry::Reload] {
            let fake = Fake::new(status.clone());
            assert_eq!(run(&fake, entry), Outcome::Refused(refusal));
            assert!(!fake.logged("hello"), "{entry:?}");
            assert!(!fake.logged("package"));
        }
    }
    assert_eq!(Refusal::JournalOffline.reason(), Some("journal_offline"));
    assert_eq!(Refusal::TilesOff.status(), "unsupported");
    assert_eq!(Refusal::TilesOff.reason(), None);
}

#[test]
fn e5_a_lock_at_any_step_voids_the_open_and_closes_any_session() {
    // Positive control: no bump opens.
    let fake = Fake::new(read(rev("r1")));
    assert_eq!(run(&fake, Entry::Dashboard), Outcome::Opened);
    // A bump while reading or fetching is caught at the recheck before
    // registration; by then the session exists, so it is closed.
    for (step, closes_session) in [
        ("status", true),
        ("hello", true),
        ("close_open_tile", true),
        ("package", true),
        ("session_open", true),
    ] {
        let mut fake = Fake::new(read(rev("r1")));
        fake.bump_at = Some(step);
        assert_eq!(
            run(&fake, Entry::Dashboard),
            Outcome::Refused(Refusal::Locked),
            "{step}"
        );
        assert!(
            !fake.log().iter().any(|e| e.starts_with("register")),
            "{step}"
        );
        assert_eq!(fake.logged("session_close:s1"), closes_session, "{step}");
    }
    // During the Hello prompt: the window goes, nothing is fetched.
    let mut fake = Fake::new(read(rev("r1")));
    fake.hello = Hello {
        protected: true,
        journal_admitted: false,
    };
    fake.bump_at = Some("hello_prompt");
    assert_eq!(run(&fake, Entry::Card), Outcome::Refused(Refusal::Locked));
    assert!(fake.logged("drop_window:7"));
    assert!(!fake.logged("package"));
}

#[test]
fn e5_a_revision_the_app_saw_change_before_registration_voids_the_open() {
    let mut fake = Fake::new(read(rev("r1")));
    fake.current_revision = Some(rev("r2"));
    assert_eq!(
        run(&fake, Entry::Dashboard),
        Outcome::Refused(Refusal::Locked)
    );
    assert!(fake.logged("session_close:s1"));
    let mut fake = Fake::new(read(LockRevision::Off));
    fake.current_revision = Some(LockRevision::Unknown);
    assert_eq!(run(&fake, Entry::Card), Outcome::Refused(Refusal::Locked));
}

#[test]
fn a_card_or_link_under_hello_prompts_in_the_tile_window_and_opens_in_it() {
    for entry in [Entry::Card, Entry::Link] {
        let mut fake = Fake::new(read(LockRevision::Off));
        fake.hello = Hello {
            protected: true,
            journal_admitted: false,
        };
        assert_eq!(run(&fake, entry), Outcome::Opened);
        let log = fake.log();
        let prompt = log.iter().position(|e| e == "hello_prompt").unwrap();
        let package = log.iter().position(|e| e == "package").unwrap();
        assert!(prompt < package);
        assert!(fake.logged("register:Some(7):bafyman:s1:false"));

        fake.prompt_ok = false;
        fake.log.borrow_mut().clear();
        assert_eq!(run(&fake, entry), Outcome::Refused(Refusal::Locked));
        assert!(fake.logged("drop_window:7"));
        assert!(!fake.logged("package"));
    }
}

#[test]
fn a_card_or_link_under_the_journal_pin_goes_to_the_journal_instead() {
    for lock in [rev("r1"), LockRevision::Unknown] {
        for entry in [Entry::Card, Entry::Link] {
            let fake = Fake::new(read(lock.clone()));
            assert_eq!(run(&fake, entry), Outcome::Refused(Refusal::Locked));
            assert!(fake.logged("journal_pin"));
            assert!(!fake.logged("hello_window"));
            assert!(!fake.logged("package"));
        }
    }
}

#[test]
fn reload_keeps_its_window_while_its_unlock_holds_and_closes_otherwise() {
    let fake = Fake::new(read(rev("r1")));
    assert_eq!(run(&fake, Entry::Reload), Outcome::Opened);
    assert!(fake.logged("close_open_tile:true"));
    assert!(fake.logged("register:None:bafyman:s1:true"));
    assert!(!fake.logged("hello_window") && !fake.logged("journal_pin"));

    let mut fake = Fake::new(read(rev("r1")));
    fake.reload_holds = false;
    assert_eq!(run(&fake, Entry::Reload), Outcome::Refused(Refusal::Locked));
    assert!(fake.logged("close_open_tile:false"));
    assert!(!fake.logged("package"));

    // No lock at all: a reload just reloads.
    let mut fake = Fake::new(read(LockRevision::Off));
    fake.reload_holds = false;
    assert_eq!(run(&fake, Entry::Reload), Outcome::Opened);
}

#[test]
fn a_tile_updated_mid_open_is_fetched_again_once_and_every_session_closes() {
    let fake = Fake::new(read(LockRevision::Off));
    *fake.packages.borrow_mut() = VecDeque::from([Ok("bafyold"), Ok("bafynew")]);
    *fake.sessions.borrow_mut() = VecDeque::from([Ok("bafynew"), Ok("bafynew")]);
    assert_eq!(run(&fake, Entry::Card), Outcome::Opened);
    assert!(fake.logged("session_close:s1"));
    assert!(fake.logged("register:None:bafynew:s2:false"));

    let fake = Fake::new(read(LockRevision::Off));
    *fake.packages.borrow_mut() = VecDeque::from([Ok("bafya"), Ok("bafyb")]);
    *fake.sessions.borrow_mut() = VecDeque::from([Ok("bafyb2"), Ok("bafyc")]);
    assert_eq!(
        run(&fake, Entry::Card),
        Outcome::Refused(Refusal::NotAvailable)
    );
    assert!(fake.logged("session_close:s1") && fake.logged("session_close:s2"));
}

#[test]
fn a_failure_after_the_session_opened_closes_it_and_drops_the_window() {
    let mut fake = Fake::new(read(LockRevision::Off));
    fake.register = Err(Refusal::NotAvailable);
    assert_eq!(
        run(&fake, Entry::Card),
        Outcome::Refused(Refusal::NotAvailable)
    );
    assert!(fake.logged("session_close:s1"));

    let mut fake = Fake::new(read(LockRevision::Off));
    fake.hello = Hello {
        protected: true,
        journal_admitted: false,
    };
    *fake.sessions.borrow_mut() = VecDeque::from([Err(Refusal::Busy)]);
    assert_eq!(run(&fake, Entry::Card), Outcome::Refused(Refusal::Busy));
    assert!(fake.logged("drop_window:7"));
    assert!(!fake.log().iter().any(|e| e.starts_with("session_close")));

    let fake = Fake::new(read(LockRevision::Off));
    *fake.packages.borrow_mut() = VecDeque::from([Err(Refusal::JournalOffline)]);
    assert_eq!(
        run(&fake, Entry::Card),
        Outcome::Refused(Refusal::JournalOffline)
    );
}

#[test]
fn only_the_exact_string_off_reads_as_no_lock() {
    assert_eq!(
        LockRevision::from_status(Some(&json!("off"))),
        LockRevision::Off
    );
    assert_eq!(LockRevision::from_status(Some(&json!("r1"))), rev("r1"));
    assert_eq!(LockRevision::from_status(Some(&json!("OFF"))), rev("OFF"));
    for unknown in [Some(json!(null)), Some(json!(1)), Some(json!({})), None] {
        assert_eq!(
            LockRevision::from_status(unknown.as_ref()),
            LockRevision::Unknown,
            "{unknown:?}"
        );
    }
}

#[test]
fn the_lock_decision_table() {
    let hello = |protected, journal_admitted| Hello {
        protected,
        journal_admitted,
    };
    let all = [Entry::Dashboard, Entry::Card, Entry::Link, Entry::Reload];
    // No lock anywhere.
    for entry in all {
        assert_eq!(
            decide(entry, read(LockRevision::Off), hello(false, false)),
            Decision::Open {
                revision: LockRevision::Off
            }
        );
    }
    // Journal lock off, Hello protecting the dashboard: the lock is on.
    let off = LockRevision::Off;
    for entry in [Entry::Card, Entry::Link] {
        assert_eq!(
            decide(entry, read(off.clone()), hello(true, false)),
            Decision::Unlock {
                how: Unlock::Hello,
                revision: off.clone()
            }
        );
    }
    assert_eq!(
        decide(Entry::Dashboard, read(off.clone()), hello(true, false)),
        Decision::Refuse(Refusal::Locked)
    );
    assert_eq!(
        decide(Entry::Dashboard, read(off.clone()), hello(true, true)),
        Decision::Open {
            revision: off.clone()
        }
    );
    assert_eq!(
        decide(Entry::Reload, read(off.clone()), hello(true, false)),
        Decision::Reload {
            revision: off.clone()
        }
    );
    // A revision, null or absent: locked. Hello enabled but unavailable is
    // not protected (the journal's own rule), so the journal's PIN applies.
    for lock in [rev("r1"), LockRevision::Unknown] {
        for entry in [Entry::Card, Entry::Link] {
            assert_eq!(
                decide(entry, read(lock.clone()), hello(false, false)),
                Decision::Unlock {
                    how: Unlock::JournalPin,
                    revision: lock.clone()
                }
            );
            assert_eq!(
                decide(entry, read(lock.clone()), hello(true, false)),
                Decision::Unlock {
                    how: Unlock::Hello,
                    revision: lock.clone()
                }
            );
        }
        assert_eq!(
            decide(Entry::Dashboard, read(lock.clone()), hello(false, false)),
            Decision::Open {
                revision: lock.clone()
            }
        );
        assert_eq!(
            decide(Entry::Dashboard, read(lock.clone()), hello(true, false)),
            Decision::Refuse(Refusal::Locked)
        );
        assert_eq!(
            decide(Entry::Reload, read(lock.clone()), hello(false, false)),
            Decision::Reload {
                revision: lock.clone()
            }
        );
    }
}

#[test]
fn any_revision_change_closes_an_open_tile_and_the_same_value_keeps_it() {
    let a = rev("a");
    let b = rev("b");
    for (before, after) in [
        (a.clone(), b.clone()),
        (LockRevision::Off, a.clone()),
        (a.clone(), LockRevision::Unknown),
        (a.clone(), LockRevision::Off),
        (LockRevision::Unknown, a.clone()),
    ] {
        assert!(revision_closes(&before, &after), "{before:?} -> {after:?}");
    }
    for same in [a, LockRevision::Off, LockRevision::Unknown] {
        assert!(!revision_closes(&same, &same.clone()));
    }
}

#[test]
fn a_lapsed_session_reopens_only_when_nothing_else_changed() {
    let a = rev("a");
    let gone = |under: &LockRevision, status: StatusRead, now: ManifestNow<'_>| {
        session_gone(under, "m1", &status, now)
    };
    let m1 = ManifestNow::Is("m1");
    assert_eq!(gone(&a, read(a.clone()), m1), SessionGone::Reopen);
    assert_eq!(
        gone(&LockRevision::Off, read(LockRevision::Off), m1),
        SessionGone::Reopen
    );
    for now in [
        m1,
        ManifestNow::Is("m2"),
        ManifestNow::Gone,
        ManifestNow::Unreachable,
    ] {
        assert_eq!(gone(&a, read(rev("b")), now), SessionGone::Close);
        assert_eq!(
            gone(
                &a,
                StatusRead::Read {
                    tiles_on: false,
                    lock: a.clone()
                },
                now
            ),
            SessionGone::Close
        );
        // The journal out of reach is its own cause, with its own line.
        assert_eq!(gone(&a, StatusRead::Unreachable, now), SessionGone::Offline);
        assert_eq!(
            gone(&a, StatusRead::NotConnected, now),
            SessionGone::Offline
        );
    }
    assert_eq!(
        gone(&LockRevision::Unknown, read(LockRevision::Unknown), m1),
        SessionGone::Close
    );
    assert_eq!(
        gone(&a, read(a.clone()), ManifestNow::Is("m2")),
        SessionGone::CloseUpdated
    );
    assert_eq!(
        gone(&a, read(a.clone()), ManifestNow::Gone),
        SessionGone::CloseUpdated
    );
    assert_eq!(
        gone(&a, read(a.clone()), ManifestNow::Unreachable),
        SessionGone::Offline
    );
}

#[test]
fn eight_reads_that_lose_the_session_reopen_it_once_and_all_retry_on_it() {
    let slot = Arc::new(SessionSlot::new("s1".into()));
    let reopens = Arc::new(AtomicU64::new(0));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let slot = slot.clone();
            let reopens = reopens.clone();
            std::thread::spawn(move || {
                slot.after_gone("s1", || {
                    reopens.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(30));
                    Ok::<_, ()>("s2".to_owned())
                })
            })
        })
        .collect();
    for thread in threads {
        assert_eq!(thread.join().unwrap(), Ok("s2".to_owned()));
    }
    assert_eq!(reopens.load(Ordering::SeqCst), 1);
    assert_eq!(slot.current().as_deref(), Some("s2"));
    // A read that lost the new session too reopens at most once more per read;
    // the caller allows one retry, so it ends here.
    assert_eq!(slot.close().as_deref(), Some("s2"));
    assert_eq!(slot.close(), None);
    assert_eq!(
        slot.after_gone("s2", || Ok::<_, ()>("s3".into())),
        Err(SlotEnd::Closed)
    );
}

#[test]
fn a_failed_reopen_ends_every_read_and_a_close_waits_for_a_reopen_in_flight() {
    let slot = SessionSlot::new("s1".into());
    assert_eq!(
        slot.after_gone("s1", || Err::<String, _>("busy")),
        Err(SlotEnd::Failed("busy"))
    );
    assert_eq!(
        slot.after_gone("s1", || Ok::<_, &str>("s9".into())),
        Err(SlotEnd::Closed)
    );
    assert_eq!(slot.current(), None);
    assert_eq!(slot.close(), None);

    let slot = Arc::new(SessionSlot::new("s1".into()));
    let reading = {
        let slot = slot.clone();
        std::thread::spawn(move || {
            slot.after_gone("s1", || {
                std::thread::sleep(Duration::from_millis(60));
                Ok::<_, ()>("s2".to_owned())
            })
        })
    };
    std::thread::sleep(Duration::from_millis(15));
    // The close lands mid-reopen and gets the session the reopen made.
    assert_eq!(slot.close().as_deref(), Some("s2"));
    assert_eq!(reading.join().unwrap(), Ok("s2".to_owned()));
}

/// An injected clock, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Clock(u64);

impl std::ops::Sub for Clock {
    type Output = Duration;
    fn sub(self, earlier: Self) -> Duration {
        Duration::from_millis(self.0 - earlier.0)
    }
}

const ACTIVE: Duration = Duration::ZERO;

#[test]
fn a_tile_away_at_least_the_interval_closes_on_the_timer_and_not_before() {
    let limits = Limits::from_policy(Some(60));
    let mut away = Away::default();
    assert!(!away.expired(Clock(0), limits, ACTIVE));
    away.focus(false, Clock(1_000));
    assert!(!away.expired(Clock(60_999), limits, ACTIVE));
    assert!(away.expired(Clock(61_000), limits, ACTIVE));
    // Coming back resets it; a second blur counts from then.
    away.focus(true, Clock(30_000));
    assert!(!away.expired(Clock(90_000), limits, ACTIVE));
    away.focus(false, Clock(40_000));
    away.focus(false, Clock(50_000));
    assert!(away.expired(Clock(100_000), limits, ACTIVE));
    // Interval 0: any absence closes at the next tick.
    let strict = Limits::from_policy(Some(0));
    let mut away = Away::default();
    away.focus(false, Clock(5));
    assert!(away.expired(Clock(5), strict, ACTIVE));
}

#[test]
fn absence_must_be_continuous_and_a_focused_tile_nobody_touches_closes_too() {
    let limits = Limits::from_policy(Some(60));
    // 40 s away, back, 40 s away again: never 60 s continuous, stays open.
    let mut away = Away::default();
    away.focus(false, Clock(0));
    assert!(!away.expired(Clock(40_000), limits, ACTIVE));
    away.focus(true, Clock(40_000));
    away.focus(false, Clock(41_000));
    assert!(!away.expired(Clock(81_000), limits, ACTIVE));
    assert!(away.expired(Clock(101_000), limits, ACTIVE));
    // Focused the whole time, no input anywhere for the interval: closed,
    // as the journal page locks itself on input idleness.
    let mut away = Away::default();
    away.focus(true, Clock(0));
    assert!(!away.expired(Clock(70_000), limits, Duration::from_secs(59)));
    assert!(away.expired(Clock(70_000), limits, Duration::from_secs(60)));
    // Interval 0 keeps the page's 60 s input idleness for a focused tile.
    let strict = Limits::from_policy(Some(0));
    assert!(!away.expired(Clock(70_000), strict, Duration::from_secs(59)));
    assert!(away.expired(Clock(70_000), strict, Duration::from_secs(60)));
    // Idleness during a Hello prompt's grace doesn't count.
    let mut away = Away::default();
    away.grace(Clock(15_000));
    assert!(!away.expired(Clock(10_000), limits, Duration::from_secs(90)));
    assert!(away.expired(Clock(15_000), limits, Duration::from_secs(90)));
}

#[test]
fn the_interval_comes_from_the_last_policy_seen_else_sixty_seconds() {
    let secs = Duration::from_secs;
    assert_eq!(
        Limits::from_policy(None),
        Limits {
            away: secs(60),
            idle: secs(60)
        }
    );
    assert_eq!(
        Limits::from_policy(Some(0)),
        Limits {
            away: secs(0),
            idle: secs(60)
        }
    );
    assert_eq!(
        Limits::from_policy(Some(300)),
        Limits {
            away: secs(300),
            idle: secs(300)
        }
    );
}

#[test]
fn a_hello_prompt_and_its_hand_back_do_not_count_as_away() {
    let limits = Limits::from_policy(Some(60));
    let mut away = Away::default();
    // Prompt from 0 to 10 s, plus 5 s hand-back grace.
    away.grace(Clock(15_000));
    away.focus(false, Clock(2_000));
    assert!(!away.expired(Clock(74_999), limits, ACTIVE));
    assert!(away.expired(Clock(75_000), limits, ACTIVE));
    // A blur already running when the grace starts moves to its end.
    let mut away = Away::default();
    away.focus(false, Clock(0));
    away.grace(Clock(20_000));
    assert!(!away.expired(Clock(79_999), limits, ACTIVE));
    assert!(away.expired(Clock(80_000), limits, ACTIVE));
}

#[test]
fn a_link_waits_only_while_paired_and_unanswered_without_stored_pins() {
    use LinkKnown::*;
    for (paired, synced, on, pins, want) in [
        (false, false, false, false, Off),
        (false, true, true, true, Off),
        (true, true, true, false, On),
        (true, true, false, true, Off),
        (true, false, false, true, On),
        (true, false, false, false, Wait),
        (true, false, true, false, Wait),
    ] {
        assert_eq!(
            link_known(paired, synced, on, pins),
            want,
            "{paired} {synced} {on} {pins}"
        );
    }
}

#[test]
fn tile_open_is_offered_only_on_a_decoded_status_for_this_pairing() {
    assert_eq!(offer(false, true, true), Some(false));
    assert_eq!(offer(true, false, true), None);
    assert_eq!(offer(true, false, false), None);
    assert_eq!(offer(true, true, true), Some(true));
    assert_eq!(offer(true, true, false), Some(false));
}

#[test]
fn the_cache_purges_on_a_new_pairing_or_tiles_off_only() {
    assert!(purge_cache("a", "b", true, true));
    assert!(purge_cache("a", "b", false, false));
    assert!(purge_cache("a", "a", true, false));
    assert!(!purge_cache("", "b", false, false));
    assert!(!purge_cache("a", "a", false, false));
    assert!(!purge_cache("a", "a", true, true));
}

#[test]
fn status_reads_are_numbered_in_the_order_they_are_sent() {
    let order = ReadOrder::new();
    let first = order.issue();
    let second = order.issue();
    assert!(first > 0 && second > first);
}

fn reply(n: u64) -> Sent {
    Sent::Reply {
        tile_reply: json!({"n": n}),
        open_record: None,
    }
}

#[test]
fn a_read_that_loses_its_session_reopens_once_and_retries_on_the_new_one() {
    let slot = SessionSlot::new("s1".into());
    let sent = RefCell::new(Vec::new());
    let end = relay_read(
        &slot,
        &|| true,
        |session| {
            sent.borrow_mut().push(session.to_owned());
            if session == "s1" {
                Sent::Gone
            } else {
                reply(2)
            }
        },
        || Ok("s2".into()),
    );
    assert_eq!(
        end,
        ReadEnd::Reply {
            tile_reply: json!({"n": 2}),
            open_record: None
        }
    );
    assert_eq!(*sent.borrow(), ["s1", "s2"]);
    // Lost again on the new session: closed, with the closed line.
    let slot = SessionSlot::new("s1".into());
    let end = relay_read(&slot, &|| true, |_| Sent::Gone, || Ok("s2".into()));
    assert_eq!(end, ReadEnd::Close(SessionGone::CloseUpdated));
    // The reopen's own verdict closes.
    let slot = SessionSlot::new("s1".into());
    let end = relay_read(
        &slot,
        &|| true,
        |_| Sent::Gone,
        || Err(SessionGone::Offline),
    );
    assert_eq!(end, ReadEnd::Close(SessionGone::Offline));
    assert_eq!(slot.current(), None);
}

#[test]
fn a_read_that_saw_an_old_session_retries_on_the_current_one_without_reopening() {
    let slot = SessionSlot::new("s1".into());
    let sent = RefCell::new(Vec::new());
    let end = relay_read(
        &slot,
        &|| true,
        |session| {
            sent.borrow_mut().push(session.to_owned());
            if session == "s1" {
                // Another read lost s1 first and already reopened as s2.
                assert_eq!(
                    slot.after_gone("s1", || Ok::<_, SessionGone>("s2".into())),
                    Ok("s2".into())
                );
                Sent::Gone
            } else {
                reply(3)
            }
        },
        || panic!("no second reopen: the slot already moved"),
    );
    assert_eq!(
        end,
        ReadEnd::Reply {
            tile_reply: json!({"n": 3}),
            open_record: None
        }
    );
    assert_eq!(*sent.borrow(), ["s1", "s2"]);
}

#[test]
fn a_closed_tile_gets_no_reply_no_record_and_no_retry() {
    // Cancelled in flight: nothing reaches the tile.
    let slot = SessionSlot::new("s1".into());
    let end = relay_read(&slot, &|| true, |_| Sent::Cancelled, || Ok("s2".into()));
    assert_eq!(end, ReadEnd::Error("closed".into()));
    // The tile closed while the reply was coming back: the reply and its
    // record are dropped.
    let alive = Cell::new(true);
    let end = relay_read(
        &slot,
        &|| alive.get(),
        |_| {
            alive.set(false);
            Sent::Reply {
                tile_reply: json!({}),
                open_record: Some("/app/entities/#x".into()),
            }
        },
        || Ok("s2".into()),
    );
    assert_eq!(end, ReadEnd::Error("closed".into()));
    // A slot already closed sends nothing at all.
    let slot = SessionSlot::new("s1".into());
    slot.close();
    let sends = Cell::new(0);
    let end = relay_read(
        &slot,
        &|| true,
        |_| {
            sends.set(sends.get() + 1);
            reply(1)
        },
        || Ok("s2".into()),
    );
    assert_eq!(end, ReadEnd::Error("closed".into()));
    assert_eq!(sends.get(), 0);
    // Lost, and the tile closes while the reopen is pending: no retry POST.
    let slot = SessionSlot::new("s1".into());
    let sends = Cell::new(0);
    let end = relay_read(
        &slot,
        &|| true,
        |_| {
            sends.set(sends.get() + 1);
            slot.close();
            Sent::Gone
        },
        || Ok("s2".into()),
    );
    assert_eq!(end, ReadEnd::Error("closed".into()));
    assert_eq!(sends.get(), 1);
    // A transport failure is the tile's error token.
    let slot = SessionSlot::new("s1".into());
    let end = relay_read(
        &slot,
        &|| true,
        |_| Sent::Failed("journal_offline".into()),
        || Ok("s2".into()),
    );
    assert_eq!(end, ReadEnd::Error("journal_offline".into()));
}

#[test]
fn the_same_tile_already_open_under_the_same_lock_is_brought_up_not_reopened() {
    let mut fake = Fake::new(read(rev("r1")));
    fake.open_tile = Some((ID, rev("r1")));
    fake.hello = Hello {
        protected: true,
        journal_admitted: false,
    };
    for entry in [Entry::Dashboard, Entry::Card, Entry::Link] {
        fake.log.borrow_mut().clear();
        assert_eq!(run(&fake, entry), Outcome::Opened, "{entry:?}");
        assert!(fake.logged("focus"));
        assert!(
            !fake.logged("hello") && !fake.logged("package"),
            "{entry:?}"
        );
    }
    // A reload never just focuses.
    fake.log.borrow_mut().clear();
    fake.hello = OPEN;
    assert_eq!(run(&fake, Entry::Reload), Outcome::Opened);
    assert!(!fake.logged("focus") && fake.logged("package"));
    // Under another revision, or another tile: the full open (with unlock).
    let mut fake = Fake::new(read(rev("r2")));
    fake.open_tile = Some((ID, rev("r1")));
    assert_eq!(run(&fake, Entry::Dashboard), Outcome::Opened);
    assert!(!fake.logged("focus") && fake.logged("package"));
}

#[test]
fn e5_a_lock_while_the_view_was_being_built_closes_what_registered() {
    let mut fake = Fake::new(read(rev("r1")));
    fake.bump_at = Some("register");
    assert_eq!(
        run(&fake, Entry::Dashboard),
        Outcome::Refused(Refusal::Locked)
    );
    let log = fake.log();
    assert_eq!(
        log.last().map(String::as_str),
        Some("close_open_tile:false")
    );
    // The kept session is the open tile's now; closing the tile closes it.
    assert!(!fake.logged("session_close:s1"));

    let fake = Fake::new(read(rev("r1")));
    *fake.revision_after_register.borrow_mut() = Some(rev("r2"));
    assert_eq!(
        run(&fake, Entry::Dashboard),
        Outcome::Refused(Refusal::Locked)
    );
    assert_eq!(
        fake.log().last().map(String::as_str),
        Some("close_open_tile:false")
    );
}

#[test]
fn a_session_held_by_an_open_closes_unless_kept() {
    let closed = Cell::new(0);
    {
        let _held = OpenSession::new(|| closed.set(closed.get() + 1));
    }
    assert_eq!(closed.get(), 1);
    OpenSession::new(|| closed.set(closed.get() + 1)).keep();
    assert_eq!(closed.get(), 1);
}
