// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Click-to-open notification tap lifecycle, host-document injection, lock-cover
//! coordination, and focus-resilient selection retirement.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
use journal_notices::visible_notice_sample;
use journal_notices::{
    deliver, finish_retire, group_digest, host_document, host_update, note_open_failed,
    pending_remove, registered_host, resume_target, selection_step, selection_text, Arrival,
    HostUpdate, OpenRecord, PendingRemove, RegisteredHost, Resume, RetireFinish, SelectionClock,
    SelectionStep, TapFile,
};
use tauri::Manager;

use crate::app::AppState;

use super::{binding, data_dir, set_locally_covered, storage, HISTORY_PATH};

/// Upper bound on an in-flight navigation before `navigating` auto-expires
/// (matches `JOURNAL_READY_TIMEOUT` + margin so aborted loads never wedge).
const NAVIGATING_TIMEOUT: Duration = Duration::from_secs(20);

static TAP_STATE: Mutex<TapRuntime> = Mutex::new(TapRuntime::new());
static OPEN_GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static FALLBACK_NONCES: AtomicU64 = AtomicU64::new(1);

struct TapRuntime {
    record: Option<OpenRecord>,
    navigating: Option<(String, Instant)>,
    handed_off: Option<(String, String)>,
    active_watch: Option<(String, String)>,
}

impl TapRuntime {
    const fn new() -> Self {
        Self {
            record: None,
            navigating: None,
            handed_off: None,
            active_watch: None,
        }
    }

    fn clear_expired_navigation(&mut self, now: Instant) {
        if self
            .navigating
            .as_ref()
            .is_some_and(|(_, deadline)| now >= *deadline)
        {
            self.navigating = None;
        }
    }

    fn is_navigating(&mut self, now: Instant) -> bool {
        self.clear_expired_navigation(now);
        self.navigating.is_some()
    }

    fn already_handed_off_to(&self, label: Option<&str>, intent: &str) -> bool {
        matches!(
            (&self.handed_off, label),
            (Some((handed_label, handed_intent)), Some(cur))
                if handed_label == cur && handed_intent == intent
        )
    }

    fn clear_all(&mut self) {
        self.record = None;
        self.navigating = None;
        self.handed_off = None;
        self.active_watch = None;
    }
}

fn lock_tap() -> std::sync::MutexGuard<'static, TapRuntime> {
    TAP_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct NavigatingGuard {
    intent: Option<String>,
}

impl NavigatingGuard {
    fn arm(intent: &str) -> Self {
        let mut rt = lock_tap();
        rt.navigating = Some((intent.to_owned(), Instant::now() + NAVIGATING_TIMEOUT));
        Self {
            intent: Some(intent.to_owned()),
        }
    }

    fn disarm(&mut self) {
        self.intent = None;
    }
}

impl Drop for NavigatingGuard {
    fn drop(&mut self) {
        if let Some(intent) = self.intent.take() {
            let mut rt = lock_tap();
            if rt
                .navigating
                .as_ref()
                .is_some_and(|(cur, _)| cur == &intent)
            {
                rt.navigating = None;
            }
        }
    }
}

/// Generate a 32-hex nonce backed by the OS CSPRNG (`new_event_id`).
fn nonce() -> String {
    if let Ok(id) = pl_transport_win::device_notices::new_event_id() {
        return id;
    }
    let n = FALLBACK_NONCES.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let mut salt = Vec::with_capacity(24);
    salt.extend_from_slice(&n.to_le_bytes());
    salt.extend_from_slice(&std::process::id().to_le_bytes());
    salt.extend_from_slice(&nanos.to_le_bytes());
    journal_notices::intent_from(&salt)
}

pub(crate) fn current_tap() -> Option<OpenRecord> {
    lock_tap().record.clone()
}

pub(crate) fn clear_all() {
    lock_tap().clear_all();
}

fn pending_matches_binding(
    memory: Option<&OpenRecord>,
    stored: Option<(&str, &str)>,
    binding: &str,
    scope_generation: Option<&str>,
) -> bool {
    let digest = match resume_target(
        memory,
        stored.map(|(id, _)| id),
        stored.map(|(_, digest)| digest),
        false,
        false,
    ) {
        Resume::Open { digest, .. } => digest,
        Resume::Leave => return false,
    };
    scope_generation.is_some_and(|scope_gen| group_digest(binding, scope_gen) == digest)
}

/// True when an unopened notification tap in memory or on disk matches
/// `binding` under the saved scope generation.
pub fn has_pending_for_binding(binding: &str) -> bool {
    let dir = platform_win::local_data_root();
    let memory = current_tap();
    let stored = storage::read_pending(&dir);
    let scope_generation = storage::read_generation(&dir, binding);
    pending_matches_binding(
        memory.as_ref(),
        stored.as_ref().map(|(id, d)| (id.as_str(), d.as_str())),
        binding,
        scope_generation.as_deref(),
    )
}

fn store_if_current(dir: &std::path::Path, intent: &str, id: &str, digest: &str) -> bool {
    let rt = lock_tap();
    if rt.record.as_ref().is_some_and(|open| open.intent == intent) {
        storage::store_pending(dir, id, digest).is_ok()
    } else {
        false
    }
}

fn clear_unopened(intent: &str) {
    let mut rt = lock_tap();
    let mut file = TapFile {
        memory: rt.record.clone(),
        stored_id: None,
    };
    note_open_failed(&mut file, intent);
    rt.record = file.memory;
    if rt
        .handed_off
        .as_ref()
        .is_some_and(|(_, handed)| handed == intent)
    {
        rt.handed_off = None;
    }
}

/// The owner closed this notice's window, so nothing opens it again by itself.
fn forget_stored(dir: &std::path::Path, record: &OpenRecord) {
    let _tap = lock_tap();
    if storage::read_pending(dir)
        .is_some_and(|(id, digest)| id == record.id && digest == record.digest)
    {
        storage::remove_pending_file(dir);
    }
}

/// Store a validated notice and open it when the scope digest matches.
pub async fn accept(app: &tauri::AppHandle, id: &str, digest: &str) {
    let _gate = OPEN_GATE.lock().await;
    let dir = data_dir(app);
    let current_binding = binding(app);
    let scope_gen = match current_binding.as_deref() {
        Some(bound) => {
            let dir_c = dir.clone();
            let bound_c = bound.to_owned();
            tauri::async_runtime::spawn_blocking(move || storage::read_generation(&dir_c, &bound_c))
                .await
                .ok()
                .flatten()
        }
        None => None,
    };

    // Reject foreign/stale clicks before touching any active in-memory tap record.
    if let (Some(bound), Some(gen_str)) = (current_binding.as_deref(), scope_gen.as_deref()) {
        if group_digest(bound, gen_str) != digest {
            return;
        }
    }

    let fresh = nonce();
    let arrival = {
        let mut rt = lock_tap();
        let arrival = deliver(rt.record.as_ref(), id, digest, &fresh);
        if let Arrival::Navigate(record) = &arrival {
            rt.record = Some(record.clone());
            rt.handed_off = None;
        }
        arrival
    };
    let Arrival::Navigate(record) = arrival else {
        return;
    };

    match (current_binding, scope_gen) {
        (Some(bound), Some(gen_str)) if group_digest(&bound, &gen_str) == digest => {
            let dir_c = dir.clone();
            let intent_c = record.intent.clone();
            let id_c = id.to_owned();
            let digest_c = digest.to_owned();
            let stored = tauri::async_runtime::spawn_blocking(move || {
                store_if_current(&dir_c, &intent_c, &id_c, &digest_c)
            })
            .await
            .unwrap_or(false);
            if !stored {
                clear_unopened(&record.intent);
                return;
            }
            if presentation_covered(app) {
                if !session_covered() {
                    crate::windows::surface_existing_journal(app);
                }
                return;
            }
            open_tap_locked(app, &bound, &record).await;
        }
        _ => {
            let dir_c = dir.clone();
            let intent_c = record.intent.clone();
            let id_c = id.to_owned();
            let digest_c = digest.to_owned();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let _ = store_if_current(&dir_c, &intent_c, &id_c, &digest_c);
            })
            .await;
        }
    }
}

pub(crate) async fn resume_notice(app: &tauri::AppHandle) {
    let _gate = OPEN_GATE.lock().await;
    let dir = data_dir(app);
    let (pending, navigating) = {
        let mut rt = lock_tap();
        let nav = rt.is_navigating(Instant::now());
        (rt.record.clone(), nav)
    };
    let dir_c = dir.clone();
    let stored = tauri::async_runtime::spawn_blocking(move || storage::read_pending(&dir_c))
        .await
        .ok()
        .flatten();
    let (id, digest) = match resume_target(
        pending.as_ref(),
        stored.as_ref().map(|(id, _)| id.as_str()),
        stored.as_ref().map(|(_, digest)| digest.as_str()),
        navigating,
        presentation_covered(app),
    ) {
        Resume::Leave => return,
        Resume::Open { id, digest } => (id, digest),
    };
    let Some(bound) = binding(app) else {
        return;
    };
    let dir_c = dir.clone();
    let bound_c = bound.clone();
    let Some(gen_str) =
        tauri::async_runtime::spawn_blocking(move || storage::read_generation(&dir_c, &bound_c))
            .await
            .ok()
            .flatten()
    else {
        return;
    };
    if group_digest(&bound, &gen_str) != digest {
        let dir_c = dir.clone();
        let digest_c = digest.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let mut rt = lock_tap();
            let file_matches = storage::read_pending(&dir_c)
                .as_ref()
                .is_some_and(|(_, stored)| stored == &digest_c);
            if file_matches && storage::remove_pending_file(&dir_c) {
                if rt
                    .record
                    .as_ref()
                    .is_some_and(|open| open.digest == digest_c)
                {
                    rt.record = None;
                }
            } else if !file_matches
                && rt
                    .record
                    .as_ref()
                    .is_some_and(|open| open.digest == digest_c)
            {
                rt.record = None;
            }
        })
        .await;
        return;
    }

    let record = {
        let mut rt = lock_tap();
        if let Some(existing) = rt.record.clone() {
            existing
        } else {
            let rec = OpenRecord {
                id: id.clone(),
                digest: digest.clone(),
                intent: nonce(),
                opened: false,
            };
            rt.record = Some(rec.clone());
            rec
        }
    };
    open_tap_locked(app, &bound, &record).await;
}

/// Caller must hold `OPEN_GATE`. Skips re-navigation if this exact tap was
/// already handed off to the currently registered journal window on its detail path.
async fn open_tap_locked(app: &tauri::AppHandle, expected_binding: &str, record: &OpenRecord) {
    let path = format!("/app/notifications/{}", record.id);
    let view = view_of(app);
    let current_label = journal_label(app);
    let already_on_path = view.path.as_deref() == Some(path.as_str());
    {
        let mut rt = lock_tap();
        if rt.is_navigating(Instant::now()) {
            return;
        }
        if already_on_path && rt.already_handed_off_to(current_label.as_deref(), &record.intent) {
            drop(rt);
            publish_open_page(app, &path);
            return;
        }
    }

    let mut guard = NavigatingGuard::arm(&record.intent);
    let state = app.state::<AppState>();
    let outcome =
        crate::windows::open_notice_page(&state, app, Some(app), expected_binding, &path).await;
    match outcome {
        Ok(crate::windows::OpenOutcome::Created) => {
            // `publish_registered_window` already ran during window creation and
            // recorded `handed_off`; drop guard to ensure `navigating` is cleared.
        }
        Ok(crate::windows::OpenOutcome::FocusedExisting) => {
            if already_on_path {
                if let Some(label) = journal_label(app) {
                    lock_tap().handed_off = Some((label, record.intent.clone()));
                }
                drop(guard);
                publish_open_page(app, &path);
            } else {
                // Navigation is in flight to `/app/notifications/{id}`; keep
                // `navigating` armed until `on_document_finished` / off-origin
                // finish / window destroy / bounded `NAVIGATING_TIMEOUT`.
                guard.disarm();
            }
        }
        Ok(crate::windows::OpenOutcome::OpenedSettings)
        | Err(crate::windows::OpenJournalError::OpenFailed) => {
            drop(guard);
            clear_unopened(&record.intent);
            show_notice_recovery().await;
        }
        Ok(crate::windows::OpenOutcome::Closed) => {
            drop(guard);
            clear_unopened(&record.intent);
            let (dir, closed) = (data_dir(app), record.clone());
            let _ =
                tauri::async_runtime::spawn_blocking(move || forget_stored(&dir, &closed)).await;
        }
        Err(
            crate::windows::OpenJournalError::ConnectionChanged
            | crate::windows::OpenJournalError::Unpaired,
        ) => {
            drop(guard);
            clear_unopened(&record.intent);
        }
    }
}

pub(crate) async fn open_history(app: &tauri::AppHandle, expected_binding: &str) {
    let _gate = OPEN_GATE.lock().await;
    let state = app.state::<AppState>();
    let _ =
        crate::windows::open_notice_page(&state, app, Some(app), expected_binding, HISTORY_PATH)
            .await;
    let view = view_of(app);
    let pending = current_tap();
    if host_update(pending.as_ref(), view.path.as_deref()) == HostUpdate::Quiet {
        publish_quiet_host(app);
    }
}

async fn show_notice_recovery() {
    let Some(aumid) = crate::notify::identity_async().await else {
        return;
    };
    let title = observer_model::i18n::message("windows.notices.section", &[]);
    let body = observer_model::i18n::message("windows.notices.recovery", &[]);
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let _ = platform_win::toast::show_notice_recovery(&aumid, &title, &body);
    })
    .await;
}

pub fn release_held(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        release_held_inner(&app).await;
    });
}

async fn release_held_inner(app: &tauri::AppHandle) {
    let covered = presentation_covered(app);
    set_locally_covered(app, covered);
    if covered {
        return;
    }
    if let Some(bound) = binding(app) {
        let dir = data_dir(app);
        let bound_c = bound.clone();
        let held = tauri::async_runtime::spawn_blocking(move || storage::take_hold(&dir, &bound_c))
            .await
            .unwrap_or(false);
        if held {
            open_history(app, &bound).await;
        }
    }
    resume_notice(app).await;
}

pub fn on_document_finished(app: &tauri::AppHandle, label: &str, url: &str) {
    let path = url_path(url);
    apply_registered_host(app, label, path.as_deref(), true, |document| {
        eval_host(app, label, document);
    });
}

/// Clear `navigating` if the registered journal window finished navigating off-origin.
pub fn on_journal_page_finished_off_origin(app: &tauri::AppHandle, label: &str) {
    if journal_label(app).as_deref() == Some(label) {
        lock_tap().navigating = None;
    }
}

/// Publish onto the window that just became the registered journal.
pub fn publish_registered_window(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    let path = window.url().ok().map(|url| url.path().to_owned());
    let label = window.label().to_owned();
    apply_registered_host(app, &label, path.as_deref(), true, |document| {
        let _ = window.eval(host_script(document));
    });
}

pub fn note_cover(app: &tauri::AppHandle, covered: bool) {
    let now_covered = covered || session_covered();
    let was_covered = set_locally_covered(app, now_covered);
    // Do not clear `navigating` or inject host state onto a departing page while
    // a warm journal navigation is still in flight; `on_document_finished` owns it.
    if !lock_tap().is_navigating(Instant::now()) {
        if let Some(label) = journal_label(app) {
            let path = view_of(app).path;
            // Path-checked host update: never inject `{intent, id}` onto unrelated pages.
            apply_registered_host(app, &label, path.as_deref(), false, |document| {
                eval_host(app, &label, document);
            });
        }
    }
    if was_covered && !now_covered {
        release_held(app);
    }
}

/// Clear stale local-cover, navigation, and watch state when the registered
/// journal window closes. Ignores destruction of superseded window labels.
pub fn on_journal_window_destroyed(app: &tauri::AppHandle, destroyed_label: &str) {
    let current = journal_label(app);
    if current
        .as_deref()
        .is_some_and(|active| active != destroyed_label)
    {
        return;
    }
    {
        let mut rt = lock_tap();
        rt.navigating = None;
        if rt
            .handed_off
            .as_ref()
            .is_some_and(|(label, _)| label == destroyed_label)
        {
            rt.handed_off = None;
        }
        if rt
            .active_watch
            .as_ref()
            .is_some_and(|(label, _)| label == destroyed_label)
        {
            rt.active_watch = None;
        }
    }
    set_locally_covered(app, session_covered());
}

/// Re-arm selection polling (deduplicated per `(label, intent)`) when the
/// journal window regains focus after a transient minimize or cover.
pub fn on_journal_window_focused(app: &tauri::AppHandle, focused_label: &str) {
    if journal_label(app).as_deref() != Some(focused_label) {
        return;
    }
    if lock_tap().is_navigating(Instant::now()) {
        return;
    }
    let view = view_of(app);
    if view.visible != Some(true) {
        return;
    }
    apply_registered_host(
        app,
        focused_label,
        view.path.as_deref(),
        false,
        |document| {
            eval_host(app, focused_label, document);
        },
    );
}

pub(crate) struct SeenView {
    pub path: Option<String>,
    pub covered: bool,
    pub locked: bool,
    pub visible: Option<bool>,
}

pub(crate) fn journal_label(app: &tauri::AppHandle) -> Option<String> {
    app.try_state::<AppState>().and_then(|state| {
        state
            .journal_window
            .lock()
            .ok()
            .and_then(|l| l.current().map(str::to_owned))
    })
}

pub(crate) fn session_covered() -> bool {
    !platform_win::is_session_eligible()
}

pub(crate) fn presentation_covered(app: &tauri::AppHandle) -> bool {
    session_covered()
        || journal_label(app).is_some_and(|label| crate::dashboard_lock::journal_covered(&label))
}

pub(crate) fn view_of(app: &tauri::AppHandle) -> SeenView {
    let locked = session_covered();
    let label = journal_label(app);
    let hello = label
        .as_deref()
        .is_some_and(|label| crate::dashboard_lock::journal_covered(label));
    let window = label.and_then(|label| app.get_webview_window(&label));
    let Some(window) = window else {
        let covered = locked || hello;
        return SeenView {
            path: None,
            covered,
            locked,
            visible: if covered { Some(false) } else { None },
        };
    };
    let path = window.url().ok().map(|url| url.path().to_owned());
    let shown = window.is_visible().ok();
    let minimized = window.is_minimized().unwrap_or(false);
    let covered = locked || hello || minimized || shown == Some(false);
    SeenView {
        path,
        covered,
        locked,
        visible: if covered { Some(false) } else { shown },
    }
}

pub(crate) async fn sample_visible_notice_if_uncovered(app: &tauri::AppHandle) -> Option<String> {
    let view = view_of(app);
    if view.covered || view.locked {
        return None;
    }
    let label = journal_label(app)?;
    let window = app.get_webview_window(&label)?;
    read_visible_sample(&window).await
}

#[cfg(windows)]
async fn read_visible_sample(window: &tauri::WebviewWindow) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    crate::windows::read_visible_notice(window, move |text| {
        let _ = tx.send(text);
    });
    match tokio::time::timeout(Duration::from_millis(1_000), rx).await {
        Ok(Ok(text)) => visible_notice_sample(text.as_deref()),
        _ => None,
    }
}

#[cfg(not(windows))]
async fn read_visible_sample(_window: &tauri::WebviewWindow) -> Option<String> {
    None
}

pub(crate) fn publish_quiet_host(app: &tauri::AppHandle) {
    let view = view_of(app);
    let Some(label) = journal_label(app) else {
        return;
    };
    eval_host(app, &label, &host_document(view.visible, None));
}

fn host_script(document: &str) -> String {
    format!(
        "window.__solstoneNoticeHost={document};window.dispatchEvent(new Event('solstone:notice-host'));"
    )
}

fn eval_host(app: &tauri::AppHandle, label: &str, document: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.eval(host_script(document));
    }
}

fn publish_open_page(app: &tauri::AppHandle, path: &str) {
    let Some(label) = journal_label(app) else {
        return;
    };
    let eval_label = label.clone();
    apply_registered_host(app, &label, Some(path), false, |document| {
        eval_host(app, &eval_label, document);
    });
}

fn apply_registered_host(
    app: &tauri::AppHandle,
    label: &str,
    path: Option<&str>,
    clear_navigation: bool,
    eval: impl FnOnce(&str),
) {
    let current = journal_label(app);
    let pending = current_tap();
    let visible = view_of(app).visible.or(Some(false));
    match registered_host(current.as_deref(), label, visible, pending.as_ref(), path) {
        RegisteredHost::Hold => {}
        RegisteredHost::Quiet { document } => {
            eval(&document);
            if clear_navigation {
                lock_tap().navigating = None;
            }
        }
        RegisteredHost::Selection { document, intent } => {
            eval(&document);
            {
                let mut rt = lock_tap();
                if clear_navigation {
                    rt.navigating = None;
                }
                rt.handed_off = Some((label.to_owned(), intent.clone()));
            }
            if visible == Some(true) {
                begin_selection(app, label, &intent);
            }
        }
    }
}

struct SelectionWatch {
    label: String,
    intent: String,
    reads: u8,
    started: Instant,
}

fn claim_watch(rt: &mut TapRuntime, label: &str, intent: &str) -> bool {
    if rt
        .active_watch
        .as_ref()
        .is_some_and(|(l, i)| l == label && i == intent)
    {
        return false;
    }
    rt.active_watch = Some((label.to_owned(), intent.to_owned()));
    true
}

fn release_watch(label: &str, intent: &str) {
    let mut rt = lock_tap();
    if rt
        .active_watch
        .as_ref()
        .is_some_and(|(l, i)| l == label && i == intent)
    {
        rt.active_watch = None;
    }
}

fn begin_selection(app: &tauri::AppHandle, label: &str, intent: &str) {
    if !claim_watch(&mut lock_tap(), label, intent) {
        return;
    }
    read_selection(
        app,
        SelectionWatch {
            label: label.to_owned(),
            intent: intent.to_owned(),
            reads: 0,
            started: Instant::now(),
        },
    );
}

fn read_selection(app: &tauri::AppHandle, watch: SelectionWatch) {
    if journal_label(app).as_deref() != Some(watch.label.as_str()) {
        release_watch(&watch.label, &watch.intent);
        return;
    }
    let same_tap = lock_tap()
        .record
        .as_ref()
        .is_some_and(|open| open.intent == watch.intent && !open.opened);
    if !same_tap || view_of(app).visible != Some(true) {
        // Release watch slot without retiring `record` so `on_journal_window_focused`
        // or `note_cover(false)` cleanly re-arms one watch when visible again.
        release_watch(&watch.label, &watch.intent);
        return;
    }
    let Some(window) = app.get_webview_window(&watch.label) else {
        release_watch(&watch.label, &watch.intent);
        return;
    };
    let app = app.clone();
    #[cfg(windows)]
    crate::windows::read_notice_selection(&window, move |text| {
        tauri::async_runtime::spawn_blocking(move || on_selection(&app, text, watch));
    });
    #[cfg(not(windows))]
    {
        let _ = (window, app);
        release_watch(&watch.label, &watch.intent);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn on_selection(app: &tauri::AppHandle, raw: Option<String>, watch: SelectionWatch) {
    let text = selection_text(raw.as_deref());
    let memory = current_tap();
    let dir = data_dir(app);
    let stored_id = storage::read_pending(&dir).map(|(id, _)| id);
    let same_tap = memory
        .as_ref()
        .is_some_and(|open| open.intent == watch.intent && !open.opened);
    let same_window = journal_label(app).as_deref() == Some(watch.label.as_str());
    let elapsed_ms = u64::try_from(watch.started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let file = TapFile { memory, stored_id };
    match selection_step(
        &file,
        view_of(app).visible,
        text.as_deref(),
        SelectionClock {
            reads_already: watch.reads,
            elapsed_ms,
            same_window,
            same_tap,
        },
    ) {
        SelectionStep::Again { after_ms } => {
            let app = app.clone();
            let next = SelectionWatch {
                label: watch.label,
                intent: watch.intent,
                reads: watch.reads.saturating_add(1),
                started: watch.started,
            };
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(after_ms)).await;
                read_selection(&app, next);
            });
        }
        SelectionStep::Retire { .. } => {
            release_watch(&watch.label, &watch.intent);
            if let Some(body) = text {
                retire_matched(app, &body);
            }
        }
        SelectionStep::Pending | SelectionStep::Ignore => {
            release_watch(&watch.label, &watch.intent);
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn retire_matched(app: &tauri::AppHandle, body: &str) {
    let dir = data_dir(app);
    let cleared = {
        let mut rt = lock_tap();
        let mut file = TapFile {
            memory: rt.record.clone(),
            stored_id: storage::read_pending(&dir).map(|(id, _)| id),
        };
        let removed = match pending_remove(&file, body) {
            PendingRemove::ThisFile => storage::remove_pending_file(&dir),
            PendingRemove::LeaveFile | PendingRemove::None => false,
        };
        let finish = finish_retire(&mut file, body, removed);
        rt.record = file.memory;
        if finish == RetireFinish::Retired {
            rt.handed_off = None;
            true
        } else {
            false
        }
    };
    if cleared {
        if let Some(label) = journal_label(app) {
            let path = view_of(app).path;
            apply_registered_host(app, &label, path.as_deref(), false, |document| {
                eval_host(app, &label, document);
            });
        }
    }
}

fn url_path(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let path = rest.find('/').map(|index| &rest[index..]).unwrap_or("/");
    Some(path.split(['?', '#']).next().unwrap_or(path).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn closing_the_window_forgets_only_its_own_notice() {
        const ID_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let dir = tempfile::tempdir().unwrap();
        let digest = group_digest("binding", "gen-1");
        storage::store_pending(dir.path(), ID_A, &digest).unwrap();
        let notice = |id: &str| OpenRecord {
            id: id.into(),
            digest: digest.clone(),
            intent: "intent".into(),
            opened: false,
        };
        forget_stored(dir.path(), &notice(ID_B));
        assert!(storage::read_pending(dir.path()).is_some());
        forget_stored(dir.path(), &notice(ID_A));
        assert!(storage::read_pending(dir.path()).is_none());
    }

    #[test]
    fn pending_matches_binding_respects_opened_memory_and_scope_digest() {
        let binding = "binding-current";
        let scope_gen = "gen-1";
        let matching = group_digest(binding, scope_gen);
        let foreign = group_digest("binding-other", scope_gen);

        assert!(pending_matches_binding(
            None,
            Some((ID_A, &matching)),
            binding,
            Some(scope_gen)
        ));
        assert!(!pending_matches_binding(
            None,
            Some((ID_A, &foreign)),
            binding,
            Some(scope_gen)
        ));
        assert!(!pending_matches_binding(
            None,
            Some((ID_A, &matching)),
            binding,
            None
        ));
        let opened = OpenRecord {
            id: ID_A.to_owned(),
            digest: matching.clone(),
            intent: "intent-1".to_owned(),
            opened: true,
        };
        assert!(!pending_matches_binding(
            Some(&opened),
            Some((ID_A, &matching)),
            binding,
            Some(scope_gen)
        ));
    }

    #[test]
    fn tap_runtime_prevents_double_open_expires_navigation_and_deduplicates_watches() {
        let mut rt = TapRuntime::new();
        let now = Instant::now();

        // Expired navigation deadline automatically unwedges.
        rt.navigating = Some(("intent-1".to_owned(), now - Duration::from_secs(1)));
        assert!(!rt.is_navigating(now));
        assert!(rt.navigating.is_none());

        // Active navigation holds until deadline.
        rt.navigating = Some(("intent-1".to_owned(), now + Duration::from_secs(5)));
        assert!(rt.is_navigating(now));

        // Handed-off tap prevents re-navigation on the same registered window.
        rt.handed_off = Some(("journal-1".to_owned(), "intent-1".to_owned()));
        assert!(rt.already_handed_off_to(Some("journal-1"), "intent-1"));
        assert!(!rt.already_handed_off_to(Some("journal-2"), "intent-1"));
        assert!(!rt.already_handed_off_to(Some("journal-1"), "intent-2"));

        // Repeated focus events deduplicate watches per (label, intent).
        assert!(claim_watch(&mut rt, "journal-1", "intent-1"));
        assert!(!claim_watch(&mut rt, "journal-1", "intent-1"));
        assert!(claim_watch(&mut rt, "journal-1", "intent-2"));
    }

    #[test]
    fn csprng_nonce_is_32_lowercase_hex_and_distinct() {
        let a = nonce();
        let b = nonce();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert_ne!(a, b);
        assert!(a
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    }

    #[test]
    fn registered_host_never_injects_tap_onto_unrelated_page_on_unlock() {
        let tap = OpenRecord {
            id: ID_A.to_owned(),
            digest: "0123456789abcdef".to_owned(),
            intent: "abcdefabcdefabcdefabcdefabcdefab".to_owned(),
            opened: false,
        };
        // Unrelated page on unlock gets Quiet host without intent/id.
        match registered_host(
            Some("j1"),
            "j1",
            Some(true),
            Some(&tap),
            Some("/app/settings"),
        ) {
            RegisteredHost::Quiet { document } => {
                assert!(document.contains("\"intent\":null"));
                assert!(document.contains("\"id\":null"));
            }
            other => panic!("expected Quiet on unrelated page, got {other:?}"),
        }
        // Matching detail page gets Selection.
        let detail_path = format!("/app/notifications/{ID_A}");
        assert!(matches!(
            registered_host(Some("j1"), "j1", Some(true), Some(&tap), Some(&detail_path)),
            RegisteredHost::Selection { .. }
        ));
    }
}
