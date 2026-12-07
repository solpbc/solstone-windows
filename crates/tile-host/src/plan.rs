// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Opening a tile, and the rules that end an open one. [`run_open`] is the
//! one coordinator every entry runs: the dashboard's `tile.open`, a home card,
//! a `solstone://tile/` link and a reload. It owns the order of the steps, the
//! lock ticket and the session guard; the app supplies the effects (reads,
//! prompts, windows) through [`OpenEffects`]. Everything here is pure, and is
//! tested with a recording fake of the effects.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

/// Where an open came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The journal's own tiles page.
    Dashboard,
    /// A card on the app's home.
    Card,
    /// A `solstone://tile/<id>` link, cold launch or second instance.
    Link,
    /// The open tile's own `reload`, `reload tile` or F5.
    Reload,
}

/// Why an open did not happen. Each maps to one bridge status and reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not a tile id, or the journal can't open this tile now.
    NotAvailable,
    /// The WebView2 runtime is older than the floor, or unreadable.
    PlatformGate,
    /// The paired journal has tiles off.
    TilesOff,
    /// No connection to the journal, or it did not answer.
    JournalOffline,
    /// The journal's session limit.
    Busy,
    /// The lock is on and this open did not get past it.
    Locked,
}

impl Refusal {
    /// The bridge's `status`.
    pub fn status(self) -> &'static str {
        match self {
            Self::PlatformGate | Self::TilesOff => "unsupported",
            _ => "unavailable",
        }
    }

    /// The bridge's `reason`, where it has one.
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Self::NotAvailable => Some("not_available"),
            Self::PlatformGate => Some("platform_gate"),
            Self::TilesOff => None,
            Self::JournalOffline => Some("journal_offline"),
            Self::Busy => Some("busy"),
            Self::Locked => Some("locked"),
        }
    }
}

/// How an open ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The tile is showing and registered.
    Opened,
    Refused(Refusal),
    /// A link while tiles aren't on: the app does what it did before tiles.
    Base,
}

/// The dashboard lock as status reports it. Only the exact string `"off"`
/// means no lock: `null`, absent, or anything not a string is unknown, and
/// unknown is locked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockRevision {
    Off,
    Revision(String),
    Unknown,
}

impl LockRevision {
    /// From status's `dashboard_lock_revision`; `None` is an absent field.
    pub fn from_status(value: Option<&Value>) -> Self {
        match value {
            Some(Value::String(text)) if text == "off" => Self::Off,
            Some(Value::String(text)) => Self::Revision(text.clone()),
            _ => Self::Unknown,
        }
    }
}

/// What one fresh status read said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusRead {
    /// Not paired, or not connected.
    NotConnected,
    /// Connected, and the read failed.
    Unreachable,
    Read {
        tiles_on: bool,
        lock: LockRevision,
    },
}

/// The Windows Hello side of the dashboard lock, as the app holds it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hello {
    /// Hello guards the dashboard on this PC: the owner turned it on and
    /// Windows hasn't said it's unavailable (the journal view's own rule).
    pub protected: bool,
    /// The journal view is admitted now. Only the dashboard entry uses it.
    pub journal_admitted: bool,
}

/// How a locked open gets past the lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    /// A Hello prompt owned by the tile's window, before the tile loads.
    Hello,
    /// The journal's own PIN: open the journal at its tiles page instead.
    JournalPin,
}

/// What an open does after its status read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Refuse(Refusal),
    Unlock {
        how: Unlock,
        revision: LockRevision,
    },
    /// A reload under the lock: allowed only while the open tile's own
    /// unlock still holds.
    Reload {
        revision: LockRevision,
    },
    Open {
        revision: LockRevision,
    },
}

/// A tile id: `tl_` and 24 lowercase hex digits.
pub fn is_tile_id(id: &str) -> bool {
    id.len() == 27
        && id.starts_with("tl_")
        && id.as_bytes()[3..]
            .iter()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The checks before anything is read or built: the id, then the runtime
/// floor. `runtime` is the installed WebView2 version, `None` if unreadable.
pub fn precheck(tile_id: &str, runtime: Option<&str>) -> Result<(), Refusal> {
    if !is_tile_id(tile_id) {
        return Err(Refusal::NotAvailable);
    }
    match runtime {
        Some(version) if crate::is_webview2_version_supported(version) => Ok(()),
        _ => Err(Refusal::PlatformGate),
    }
}

/// The lock is on for a tile: the journal's lock is anything but `"off"`, or
/// Hello guards the dashboard on this PC.
pub fn lock_on(lock: &LockRevision, hello: Hello) -> bool {
    *lock != LockRevision::Off || hello.protected
}

/// The decision after the fresh status read.
pub fn decide(entry: Entry, status: StatusRead, hello: Hello) -> Decision {
    let lock = match status {
        StatusRead::NotConnected | StatusRead::Unreachable => {
            return Decision::Refuse(Refusal::JournalOffline)
        }
        StatusRead::Read {
            tiles_on: false, ..
        } => return Decision::Refuse(Refusal::TilesOff),
        StatusRead::Read {
            tiles_on: true,
            lock,
        } => lock,
    };
    if !lock_on(&lock, hello) {
        return Decision::Open { revision: lock };
    }
    match entry {
        // The page's own PIN cover gates the document that sent this; native
        // has no unlock signal from it and needs none. Under Hello the journal
        // view itself must be admitted.
        Entry::Dashboard if !hello.protected || hello.journal_admitted => {
            Decision::Open { revision: lock }
        }
        Entry::Dashboard => Decision::Refuse(Refusal::Locked),
        Entry::Reload => Decision::Reload { revision: lock },
        Entry::Card | Entry::Link if hello.protected => Decision::Unlock {
            how: Unlock::Hello,
            revision: lock,
        },
        Entry::Card | Entry::Link => Decision::Unlock {
            how: Unlock::JournalPin,
            revision: lock,
        },
    }
}

/// Whether an open tile closes when status now reports `now`: any change
/// from the revision it opened under. The same value keeps it.
pub fn revision_closes(opened_under: &LockRevision, now: &LockRevision) -> bool {
    opened_under != now
}

/// What a tile does after a read got `session_not_found` (report § 2.2a),
/// given one fresh status read and one fresh descriptor read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionGone {
    /// The session's idle timeout: tiles on, the same known revision, the same
    /// package. Open one new session; reads retry once on it.
    Reopen,
    /// The tile changed or went away: close, with the closed-tile line.
    CloseUpdated,
    /// The lock changed or tiles went off: close quietly.
    Close,
    /// The journal didn't answer: close, with the offline line.
    Offline,
}

/// What the descriptor read said, for [`session_gone`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestNow<'a> {
    Is(&'a str),
    /// The journal answered: no such tile now.
    Gone,
    /// No answer.
    Unreachable,
}

pub fn session_gone(
    opened_under: &LockRevision,
    opened_manifest: &str,
    status: &StatusRead,
    manifest_now: ManifestNow<'_>,
) -> SessionGone {
    let lock = match status {
        StatusRead::NotConnected | StatusRead::Unreachable => return SessionGone::Offline,
        StatusRead::Read {
            tiles_on: false, ..
        } => return SessionGone::Close,
        StatusRead::Read {
            tiles_on: true,
            lock,
        } => lock,
    };
    if lock != opened_under || *lock == LockRevision::Unknown {
        return SessionGone::Close;
    }
    match manifest_now {
        ManifestNow::Unreachable => SessionGone::Offline,
        ManifestNow::Is(cid) if cid == opened_manifest => SessionGone::Reopen,
        ManifestNow::Is(_) | ManifestNow::Gone => SessionGone::CloseUpdated,
    }
}

/// A counter every lock event bumps. An open captures it before its status
/// read and checks it again at each step that waits, and just before the
/// tile registers.
#[derive(Debug, Default)]
pub struct Generation(AtomicU64);

/// One captured value of a [`Generation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u64);

impl Generation {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub fn capture(&self) -> Ticket {
        Ticket(self.0.load(Ordering::Acquire))
    }

    pub fn bump(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    pub fn holds(&self, ticket: Ticket) -> bool {
        self.0.load(Ordering::Acquire) == ticket.0
    }
}

/// A journal session an open holds until the tile registers. Dropped without
/// [`OpenSession::keep`], it runs `close`.
pub struct OpenSession<F: FnOnce()> {
    close: Option<F>,
}

impl<F: FnOnce()> OpenSession<F> {
    pub fn new(close: F) -> Self {
        Self { close: Some(close) }
    }

    /// The tile registered; the session now belongs to it.
    pub fn keep(mut self) {
        self.close = None;
    }
}

impl<F: FnOnce()> Drop for OpenSession<F> {
    fn drop(&mut self) {
        if let Some(close) = self.close.take() {
            close();
        }
    }
}

/// The journal's answer to `sessions/open`, as the coordinator needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub id: String,
    pub manifest_cid: String,
    pub ready: Value,
}

/// What the app does for the coordinator. `Window` is a tile window made
/// before registration (for a Hello prompt); `Package` a built package.
#[allow(async_fn_in_trait)] // Used with concrete types only.
pub trait OpenEffects {
    type Window;
    type Package;

    /// Links only: the last-known availability is on (waits, bounded, for the
    /// app's first sync of this pairing; no network read of its own).
    async fn last_known_on(&self) -> bool;
    /// The installed WebView2 version, `None` when unreadable.
    async fn runtime_version(&self) -> Option<String>;
    fn lock_ticket(&self) -> Ticket;
    fn lock_holds(&self, ticket: Ticket) -> bool;
    /// One fresh status read (a link may wait, bounded, for a connection).
    async fn status(&self, entry: Entry) -> StatusRead;
    /// Hello's state, probed first when it isn't known yet.
    async fn hello(&self) -> Hello;
    /// Reload only: the open tile was opened under `revision` and its own
    /// lock ticket still holds.
    fn reload_holds(&self, revision: &LockRevision) -> bool;
    /// `tile_id` is the open tile, opened under `revision`, its lock ticket
    /// holding: bring its window up instead of opening it again.
    async fn focus_if_open(&self, tile_id: &str, revision: &LockRevision) -> bool;
    /// A tile window with the neutral caption, for a Hello prompt.
    async fn hello_window(&self) -> Option<Self::Window>;
    /// Prompt; `true` only when verified and the session is eligible.
    async fn hello_prompt(&self, window: &Self::Window) -> bool;
    fn drop_window(&self, window: Self::Window);
    /// Open the journal at its tiles page, where its own PIN applies.
    async fn journal_pin(&self);
    /// Close any open tile. `keep_window` on a reload.
    async fn close_open_tile(&self, keep_window: bool);
    /// The descriptor (fresh) and package (through the cache): the manifest
    /// CID it names, and the built package.
    async fn package(&self, tile_id: &str) -> Result<(String, Self::Package), Refusal>;
    async fn session_open(&self, tile_id: &str) -> Result<Session, Refusal>;
    /// Best effort, never waited on.
    fn session_close(&self, session_id: &str);
    /// The revision the app holds now (its last status publish).
    fn current_revision(&self) -> LockRevision;
    /// Build the view and register the tile, on the UI thread. `Err` leaves
    /// nothing registered; the coordinator closes the session.
    async fn register(
        &self,
        window: Option<Self::Window>,
        package: Self::Package,
        session: &Session,
        revision: LockRevision,
        ticket: Ticket,
        reload: bool,
    ) -> Result<(), Refusal>;
}

/// Open one tile. The caller serializes opens and releases its lock when this
/// returns: at registration, never waiting on the tile itself.
pub async fn run_open<E: OpenEffects>(effects: &E, entry: Entry, tile_id: &str) -> Outcome {
    if entry == Entry::Link && !effects.last_known_on().await {
        return Outcome::Base;
    }
    let runtime = effects.runtime_version().await;
    if let Err(refusal) = precheck(tile_id, runtime.as_deref()) {
        return Outcome::Refused(refusal);
    }
    let ticket = effects.lock_ticket();
    let status = effects.status(entry).await;
    // Offline or tiles off refuse before Hello is even probed.
    match status {
        StatusRead::NotConnected | StatusRead::Unreachable => {
            return Outcome::Refused(Refusal::JournalOffline)
        }
        StatusRead::Read {
            tiles_on: false, ..
        } => return Outcome::Refused(Refusal::TilesOff),
        StatusRead::Read { .. } => {}
    }
    if entry != Entry::Reload {
        if let StatusRead::Read { lock, .. } = &status {
            if effects.focus_if_open(tile_id, lock).await {
                return Outcome::Opened;
            }
        }
    }
    let hello = effects.hello().await;
    let mut window = None;
    let revision = match decide(entry, status, hello) {
        Decision::Refuse(refusal) => return Outcome::Refused(refusal),
        Decision::Open { revision } => revision,
        Decision::Reload { revision } => {
            if !effects.reload_holds(&revision) {
                effects.close_open_tile(false).await;
                return Outcome::Refused(Refusal::Locked);
            }
            revision
        }
        Decision::Unlock {
            how: Unlock::JournalPin,
            ..
        } => {
            effects.journal_pin().await;
            return Outcome::Refused(Refusal::Locked);
        }
        Decision::Unlock {
            how: Unlock::Hello,
            revision,
        } => {
            let Some(pending) = effects.hello_window().await else {
                return Outcome::Refused(Refusal::Locked);
            };
            if !effects.hello_prompt(&pending).await || !effects.lock_holds(ticket) {
                effects.drop_window(pending);
                return Outcome::Refused(Refusal::Locked);
            }
            window = Some(pending);
            revision
        }
    };
    let fail = |window: Option<E::Window>, refusal| {
        if let Some(window) = window {
            effects.drop_window(window);
        }
        Outcome::Refused(refusal)
    };
    let reload = entry == Entry::Reload;
    effects.close_open_tile(reload).await;
    let (mut manifest_cid, mut package) = match effects.package(tile_id).await {
        Ok(found) => found,
        Err(refusal) => return fail(window, refusal),
    };
    let mut attempt = 0;
    let (session, guard) = loop {
        let session = match effects.session_open(tile_id).await {
            Ok(session) => session,
            Err(refusal) => return fail(window, refusal),
        };
        let id = session.id.clone();
        let guard = OpenSession::new(move || effects.session_close(&id));
        if session.manifest_cid == manifest_cid {
            break (session, guard);
        }
        // Updated mid-open: this session closes as `guard` drops.
        drop(guard);
        attempt += 1;
        if attempt > 1 {
            return fail(window, Refusal::NotAvailable);
        }
        match effects.package(tile_id).await {
            Ok((cid, built)) => {
                manifest_cid = cid;
                package = built;
            }
            Err(refusal) => return fail(window, refusal),
        }
    };
    if !effects.lock_holds(ticket) || effects.current_revision() != revision {
        return fail(window, Refusal::Locked);
    }
    let revision_check = revision.clone();
    match effects
        .register(window, package, &session, revision, ticket, reload)
        .await
    {
        Ok(()) => {
            guard.keep();
            // A lock that landed while the view was built (its open pumps
            // messages) closes what just registered.
            if !effects.lock_holds(ticket) || effects.current_revision() != revision_check {
                effects.close_open_tile(false).await;
                return Outcome::Refused(Refusal::Locked);
            }
            Outcome::Opened
        }
        Err(refusal) => Outcome::Refused(refusal),
    }
}

/// The open tile's journal session, shared by its reads. When the journal
/// forgets it (`session_not_found`), exactly one read reopens it and the
/// others retry on the new one (report § 2.2a). Blocking: reads run on worker
/// threads; never call it from the UI thread.
pub struct SessionSlot {
    state: Mutex<SlotState>,
}

struct SlotState {
    id: String,
    closed: bool,
}

/// Why a read can't continue after `session_not_found`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotEnd<R> {
    /// The tile is closing or closed; the read just ends.
    Closed,
    /// This read's reopen failed; the caller closes the tile with `R`.
    Failed(R),
}

impl SessionSlot {
    pub fn new(id: String) -> Self {
        Self {
            state: Mutex::new(SlotState { id, closed: false }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SlotState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The session reads use now, or `None` once closed.
    pub fn current(&self) -> Option<String> {
        let state = self.lock();
        (!state.closed).then(|| state.id.clone())
    }

    /// A read on `seen` got `session_not_found`. The first such read runs
    /// `reopen` (others wait); every read then gets the session to retry on.
    pub fn after_gone<R>(
        &self,
        seen: &str,
        reopen: impl FnOnce() -> Result<String, R>,
    ) -> Result<String, SlotEnd<R>> {
        let mut state = self.lock();
        if state.closed {
            return Err(SlotEnd::Closed);
        }
        if state.id != seen {
            return Ok(state.id.clone());
        }
        match reopen() {
            Ok(id) => {
                state.id = id.clone();
                Ok(id)
            }
            Err(reason) => {
                state.closed = true;
                Err(SlotEnd::Failed(reason))
            }
        }
    }

    /// Close the slot and return the session to send `sessions/close` for.
    /// Waits for a reopen in flight, so the session it opened is the one
    /// returned. `None` when already closed.
    pub fn close(&self) -> Option<String> {
        let mut state = self.lock();
        if state.closed {
            // A failed reopen closed it; its last session is already gone.
            return None;
        }
        state.closed = true;
        Some(state.id.clone())
    }
}

/// The tile window's absence under the lock. Its clock is the caller's (`T`
/// is `Instant` in the app, anything ordered in tests). Away time starts at
/// the later of the blur and the end of any prompt grace; focus resets it.
#[derive(Debug, Clone, Copy)]
pub struct Away<T> {
    since: Option<T>,
    grace_until: Option<T>,
}

impl<T> Default for Away<T> {
    fn default() -> Self {
        Self {
            since: None,
            grace_until: None,
        }
    }
}

impl<T: Copy + Ord + std::ops::Sub<Output = Duration>> Away<T> {
    pub fn focus(&mut self, focused: bool, now: T) {
        if focused {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(match self.grace_until {
                Some(until) if until > now => until,
                _ => now,
            });
        }
    }

    /// A Hello prompt or its hand-back: absence before `until` doesn't count.
    pub fn grace(&mut self, until: T) {
        self.grace_until = Some(until);
        if let Some(since) = self.since {
            if since < until {
                self.since = Some(until);
            }
        }
    }

    /// The tile must close: unfocused for at least `limits.away`, or no input
    /// anywhere in the session for at least `limits.idle` (a focused window
    /// nobody touches locks too, as the journal page does).
    pub fn expired(&self, now: T, limits: Limits, input_idle: Duration) -> bool {
        let in_grace = self.grace_until.is_some_and(|until| now < until);
        let away = self
            .since
            .is_some_and(|since| now >= since && now - since >= limits.away);
        away || (!in_grace && input_idle >= limits.idle)
    }
}

/// The lock's time limits for an open tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Continuously unfocused.
    pub away: Duration,
    /// No input in the session.
    pub idle: Duration,
}

impl Limits {
    /// From the last `dashboardLock.policy` seconds the app saw. `0` is the
    /// owner's strictest choice: closed as soon as it is left; the page then
    /// treats input idleness as 60 s, and so does this. Nothing seen yet: the
    /// page's own default, 60 s.
    pub fn from_policy(seconds: Option<u64>) -> Self {
        let seconds = seconds.unwrap_or(60);
        Self {
            away: Duration::from_secs(seconds),
            idle: Duration::from_secs(if seconds == 0 { 60 } else { seconds }),
        }
    }
}

/// What a link may do now, from what the app last knew. Reads nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKnown {
    /// Tiles were on (or this pairing kept pins and the journal is out of
    /// reach): run the open.
    On,
    /// Unpaired, or status said off: the base behaviour, at once.
    Off,
    /// Paired, and status hasn't answered yet: wait (bounded).
    Wait,
}

pub fn link_known(paired: bool, synced: bool, on: bool, stored_pins: bool) -> LinkKnown {
    match (paired, synced, on) {
        (false, _, _) => LinkKnown::Off,
        (true, true, on) => {
            if on {
                LinkKnown::On
            } else {
                LinkKnown::Off
            }
        }
        (true, false, _) if stored_pins => LinkKnown::On,
        (true, false, _) => LinkKnown::Wait,
    }
}

/// Whether `tile.open` may be offered: only on a decoded status for this
/// pairing, never on the state a pairing starts from. `None`: not yet known.
pub fn offer(paired: bool, synced: bool, on: bool) -> Option<bool> {
    match (paired, synced) {
        (false, _) => Some(false),
        (true, true) => Some(on),
        (true, false) => None,
    }
}

/// Whether the tile cache is purged on a publish: the pairing changed from
/// one this app knew, or status said tiles are off.
pub fn purge_cache(last_binding: &str, binding: &str, synced: bool, on: bool) -> bool {
    (!last_binding.is_empty() && last_binding != binding) || (synced && !on)
}

/// Numbers status reads in the order they are sent. The app keeps the number
/// of the read its lock revision came from and never lets a lower one replace
/// it, so an older read finishing late can't overwrite a newer one.
#[derive(Debug, Default)]
pub struct ReadOrder(AtomicU64);

impl ReadOrder {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    /// Take a number before the read is sent. Never 0 (0 is "no read").
    pub fn issue(&self) -> u64 {
        self.0.fetch_add(1, Ordering::AcqRel) + 1
    }
}

/// One relay round trip, as the app reports it.
pub enum Sent {
    Reply {
        tile_reply: Value,
        open_record: Option<String>,
    },
    Failed(String),
    Gone,
    /// The tile closed while the read was in flight.
    Cancelled,
}

/// How one read ended.
#[derive(Debug, PartialEq)]
pub enum ReadEnd {
    /// Hand `tile_reply` to the tile; open `open_record` in the journal.
    Reply {
        tile_reply: Value,
        open_record: Option<String>,
    },
    /// The tile's error token.
    Error(String),
    /// The tile closes; `SessionGone` says with which line.
    Close(SessionGone),
}

/// One read from the tile: send on the current session; on
/// `session_not_found`, reopen through the slot (once per lost session) and
/// retry once. Nothing reaches the tile, and no `host_action` is acted on,
/// once `alive` says the tile closed.
pub fn relay_read(
    slot: &SessionSlot,
    alive: &dyn Fn() -> bool,
    mut send: impl FnMut(&str) -> Sent,
    reopen: impl FnOnce() -> Result<String, SessionGone>,
) -> ReadEnd {
    let mut reopen = Some(reopen);
    let mut retried = false;
    loop {
        let Some(session) = slot.current().filter(|_| alive()) else {
            return ReadEnd::Error("closed".into());
        };
        match send(&session) {
            Sent::Reply { .. } | Sent::Cancelled if !alive() => {
                return ReadEnd::Error("closed".into())
            }
            Sent::Cancelled => return ReadEnd::Error("closed".into()),
            Sent::Reply {
                tile_reply,
                open_record,
            } => {
                return ReadEnd::Reply {
                    tile_reply,
                    open_record,
                }
            }
            Sent::Failed(token) => return ReadEnd::Error(token),
            Sent::Gone if retried => return ReadEnd::Close(SessionGone::CloseUpdated),
            Sent::Gone => {
                let Some(reopen) = reopen.take() else {
                    return ReadEnd::Close(SessionGone::CloseUpdated);
                };
                match slot.after_gone(&session, reopen) {
                    Ok(_) => retried = true,
                    Err(SlotEnd::Closed) => return ReadEnd::Error("closed".into()),
                    Err(SlotEnd::Failed(gone)) => return ReadEnd::Close(gone),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
