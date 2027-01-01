// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The Obsidian vault source, wired into the app: the paired upload path as the
//! source's journal seam, and the commands the Settings window drives it with.
//!
//! Everything scheduled, scanned or held lives in `obsidian-source`. What is
//! here carries no journal identity into anything it holds.

use observer_model::i18n::message;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use observer_model::{LocalOffset, LocalZone, PauseReason};
use obsidian_source::{
    Answer, BoxFuture, Capability, Delivery, DeliveryResult, FolderJournal, FoundVault, Journal,
    ListedVault, ObsidianDocument, ObsidianHandle, VaultList, CAPABILITY, SOURCE,
};
use pl_transport_win::source_upload::{upload_source_file_for_reply, SourceFile, SourceFileReply};
use pl_transport_win::{ObserverClient, TransportError};
use tauri::Manager;
use tokio::sync::Notify;

type AgentSessionsSnapshot = ([(&'static str, u64); 2], Vec<(&'static str, &'static str)>);

static HANDLE: OnceLock<ObsidianHandle> = OnceLock::new();
static SESSIONS_WAKE: OnceLock<Arc<Notify>> = OnceLock::new();
static SESSIONS_CHANGES: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();
static LAST_SESSIONS_SNAPSHOT: OnceLock<Mutex<Option<AgentSessionsSnapshot>>> = OnceLock::new();

fn sessions_wake_handle() -> Arc<Notify> {
    Arc::clone(SESSIONS_WAKE.get_or_init(|| Arc::new(Notify::new())))
}

fn sessions_changes_tx() -> &'static tokio::sync::watch::Sender<u64> {
    SESSIONS_CHANGES.get_or_init(|| tokio::sync::watch::channel(0u64).0)
}

/// Monotonic revision counter ticking whenever coding-agent waiting counts or
/// declarations change across a session dispatch.
pub fn sessions_changes() -> tokio::sync::watch::Receiver<u64> {
    sessions_changes_tx().subscribe()
}

fn publish_sessions_snapshot(
    slot: &Mutex<Option<AgentSessionsSnapshot>>,
    tx: &tokio::sync::watch::Sender<u64>,
    snapshot: AgentSessionsSnapshot,
) -> bool {
    let mut last = slot.lock().unwrap_or_else(|p| p.into_inner());
    if last.as_ref() == Some(&snapshot) {
        return false;
    }
    *last = Some(snapshot);
    drop(last);
    tx.send_modify(|n| *n = n.wrapping_add(1));
    true
}

fn notify_sessions_if_changed() {
    let slot = LAST_SESSIONS_SNAPSHOT.get_or_init(|| Mutex::new(None));
    let snapshot = (
        solstone_agent_sessions::waiting(),
        solstone_agent_sessions::declarations(false),
    );
    publish_sessions_snapshot(slot, sessions_changes_tx(), snapshot);
}

/// Wake the coding-sessions background worker immediately (permit-retaining so
/// a wake arriving mid-pass is never lost).
pub(crate) fn wake_sessions() {
    sessions_wake_handle().notify_one();
}

const FILE_CONTENT_TYPE: &str = "application/jsonl";

type LoadClient = Arc<
    dyn Fn() -> Pin<Box<dyn Future<Output = Option<Arc<ObserverClient>>> + Send>> + Send + Sync,
>;
type LoadZone = Arc<dyn Fn() -> Option<LocalZone> + Send + Sync>;
type Heard = Arc<dyn Fn() + Send + Sync>;

/// The journal, over the app's paired upload path.
pub(crate) struct ClientJournal {
    load_client: LoadClient,
    load_zone: LoadZone,
    heard: Heard,
    asked: Mutex<Option<Arc<ObserverClient>>>,
}

impl ClientJournal {
    /// `heard` runs whenever the journal answers, a delivery or the capability
    /// check, so a PC sending only notes still shows when it last reached it.
    pub(crate) fn new(load_client: LoadClient, load_zone: LoadZone, heard: Heard) -> Self {
        Self {
            load_client,
            load_zone,
            heard,
            asked: Mutex::new(None),
        }
    }
}

impl FolderJournal for ClientJournal {
    type Upload = Delivery;
    type Reply = DeliveryResult;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            let Some(client) = (self.load_client)().await else {
                *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = None;
                return Capability::Unknown;
            };
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::clone(&client));
            let answer = client.system_capabilities().await;
            if matches!(answer, Ok(_) | Err(TransportError::Rejected { .. })) {
                (self.heard)();
            }
            match answer {
                Ok(listed) if listed.iter().any(|name| name == CAPABILITY) => Capability::Supported,
                Ok(_) => Capability::NotListed,
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn deliver<'a>(&'a self, delivery: &'a Delivery) -> BoxFuture<'a, DeliveryResult> {
        Box::pin(async move {
            let Some(client) = (self.load_client)().await else {
                return DeliveryResult::NoAnswer;
            };
            if !self
                .asked
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|asked| Arc::ptr_eq(asked, &client))
            {
                return DeliveryResult::NoAnswer;
            }
            let Some(zone) = (self.load_zone)() else {
                return DeliveryResult::NoAnswer;
            };
            let path = delivery.path.clone();
            let bytes = match tokio::task::spawn_blocking(move || std::fs::read(path)).await {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                    return DeliveryResult::FileMissing;
                }
                _ => return DeliveryResult::NoAnswer,
            };
            let reply = upload_source_file_for_reply(
                &client,
                SourceFile {
                    source: SOURCE,
                    day: &delivery.window.day,
                    segment: &delivery.window.segment,
                    zone: &zone,
                    filename: &delivery.name,
                    content_type: FILE_CONTENT_TYPE,
                    bytes,
                },
            )
            .await;
            if matches!(reply, SourceFileReply::Answered { .. }) {
                (self.heard)();
            }
            answer_for(reply)
        })
    }

    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            let asked = self.asked.lock().unwrap_or_else(|p| p.into_inner()).clone();
            match (asked, (self.load_client)().await) {
                (Some(asked), Some(current)) => Arc::ptr_eq(&asked, &current),
                (None, None) => true,
                _ => false,
            }
        })
    }
}

impl Journal for ClientJournal {
    fn vault_list(&self) -> BoxFuture<'_, VaultList> {
        Box::pin(async move {
            let Some(client) = (self.load_client)().await else {
                return VaultList::Unavailable;
            };
            match client.obsidian_vaults().await {
                Ok(response) if response.status == 200 => parse_vault_list(&response.body)
                    .map_or(VaultList::Unavailable, VaultList::Listed),
                // An older journal without the route: no vault is known from elsewhere.
                Ok(response) if response.status == 404 => VaultList::Listed(Vec::new()),
                _ => VaultList::Unavailable,
            }
        })
    }
}

/// How the app takes what the upload path got back. No answer means the owner
/// hasn't confirmed the journal's mark.
fn answer_for(reply: SourceFileReply) -> DeliveryResult {
    match reply {
        SourceFileReply::Answered {
            status,
            reason_code,
        } => DeliveryResult::Answer(Answer::from_reply(
            status.as_deref(),
            reason_code.as_deref(),
        )),
        SourceFileReply::Held => DeliveryResult::NoAnswer,
        SourceFileReply::Unreachable => DeliveryResult::Answer(Answer::Retry),
    }
}

pub(crate) fn parse_vault_list(body: &[u8]) -> Option<Vec<ListedVault>> {
    #[derive(serde::Deserialize)]
    struct Listing {
        vaults: Vec<ListedVault>,
    }
    serde_json::from_slice::<Listing>(body)
        .ok()
        .map(|listing| listing.vaults)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn local_zone() -> Option<LocalZone> {
    platform_win::WindowsLocalOffset.local_zone(now_secs()).ok()
}

/// The vault engine's clock: the system time, and Windows' own zone and
/// daylight-saving setting at each instant, read afresh on every call, as the
/// segment keys read them. A failed lookup reads as UTC.
struct DeviceClock;

impl obsidian_source::Clock for DeviceClock {
    fn now_ms(&self) -> i64 {
        i64::try_from(now_millis()).unwrap_or(i64::MAX)
    }

    fn offset_s_at(&self, ms: i64) -> i32 {
        u64::try_from(ms.div_euclid(1000))
            .ok()
            .and_then(|secs| platform_win::WindowsLocalOffset.local_zone(secs).ok())
            .and_then(|zone| i32::try_from(zone.utc_offset_seconds).ok())
            .unwrap_or(0)
    }
}

pub(crate) async fn sessions(
    action: &str,
    agent: String,
    token: String,
) -> Result<serde_json::Value, String> {
    let action = action.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let result = solstone_agent_sessions::dispatch(
            &platform_win::local_data_root(),
            &action,
            &agent,
            &token,
        );
        notify_sessions_if_changed();
        result
    })
    .await
    .ok()
    .and_then(Result::ok)
    .ok_or_else(|| "agent_sessions_unavailable".to_owned())
}

/// How often to ask a journal that has not yet listed final replies.
const FINALS_RETRY: std::time::Duration = std::time::Duration::from_secs(600);
/// Base poll cadence while at least one coding-session source is active.
const SESSION_BASE_POLL: std::time::Duration = std::time::Duration::from_secs(5);
/// Maximum exponential backoff cap on capability/delivery/local errors.
const SESSION_MAX_BACKOFF: std::time::Duration = std::time::Duration::from_secs(300);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PassOutcome {
    /// Unpaired, awaiting confirmation, or operator-paused: park until woken.
    ParkedNotReady,
    /// Current pairing settled with both agents off, not busy, no pending, no error.
    ParkedIdle,
    /// Pairing changed mid-pass to a new gate-open client: re-run immediately.
    RunAgain,
    /// Active pass completed cleanly: keep normal 5 s cadence.
    ActiveOk,
    /// Missing capability, trouble write, offline capability check, errored off/once, or local error.
    BackedOff,
}

fn agents_fully_idle(val: &serde_json::Value) -> bool {
    ["codex", "claude_code"].iter().all(|a| {
        val[*a]["enabled"] != true
            && val[*a]["busy"] != true
            && val[*a]["pending"].as_u64().unwrap_or_default() == 0
            && val[*a]["error"] != true
    })
}

trait SessionsClient: Send + Sync + 'static {
    fn gate_open(&self) -> bool;
    fn pairing_id(&self) -> String;
    fn same_client(&self, other: &Self) -> bool;
    fn system_capabilities(&self) -> BoxFuture<'_, Result<Vec<String>, ()>>;
    fn upload_file<'a>(
        &'a self,
        source: &'a str,
        day: &'a str,
        segment: &'a str,
        zone: &'a LocalZone,
        filename: &'a str,
        bytes: Vec<u8>,
    ) -> BoxFuture<'a, SourceFileReply>;
}

trait SessionsEnv: Send + Sync + 'static {
    type Client: SessionsClient;

    fn paused(&self) -> bool;
    fn heard(&self);
    fn load_client(&self) -> BoxFuture<'_, Option<Self::Client>>;
    fn sessions_op(
        &self,
        action: &str,
        agent: String,
        token: String,
    ) -> BoxFuture<'_, Result<serde_json::Value, String>>;
    fn read_file(&self, path: std::path::PathBuf) -> BoxFuture<'_, Result<Vec<u8>, ()>>;
    fn local_zone(&self) -> Option<LocalZone>;
}

struct ProdClient(Arc<ObserverClient>);

impl SessionsClient for ProdClient {
    fn gate_open(&self) -> bool {
        self.0.gate_open()
    }

    fn pairing_id(&self) -> String {
        self.0.journal_identity().client_cert_sha256
    }

    fn same_client(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn system_capabilities(&self) -> BoxFuture<'_, Result<Vec<String>, ()>> {
        Box::pin(async move { self.0.system_capabilities().await.map_err(|_| ()) })
    }

    fn upload_file<'a>(
        &'a self,
        source: &'a str,
        day: &'a str,
        segment: &'a str,
        zone: &'a LocalZone,
        filename: &'a str,
        bytes: Vec<u8>,
    ) -> BoxFuture<'a, SourceFileReply> {
        Box::pin(async move {
            upload_source_file_for_reply(
                &self.0,
                SourceFile {
                    source,
                    day,
                    segment,
                    zone,
                    filename,
                    content_type: "application/json",
                    bytes,
                },
            )
            .await
        })
    }
}

struct ProdSessionsEnv {
    load: LoadClient,
    paused: Arc<dyn Fn() -> bool + Send + Sync>,
    heard: Heard,
}

impl SessionsEnv for ProdSessionsEnv {
    type Client = ProdClient;

    fn paused(&self) -> bool {
        (self.paused)()
    }

    fn heard(&self) {
        (self.heard)();
    }

    fn load_client(&self) -> BoxFuture<'_, Option<Self::Client>> {
        Box::pin(async move { (self.load)().await.map(ProdClient) })
    }

    fn sessions_op(
        &self,
        action: &str,
        agent: String,
        token: String,
    ) -> BoxFuture<'_, Result<serde_json::Value, String>> {
        let action = action.to_owned();
        Box::pin(async move { sessions(&action, agent, token).await })
    }

    fn read_file(&self, path: std::path::PathBuf) -> BoxFuture<'_, Result<Vec<u8>, ()>> {
        Box::pin(async move {
            tokio::task::spawn_blocking(move || std::fs::read(path))
                .await
                .ok()
                .and_then(Result::ok)
                .ok_or(())
        })
    }

    fn local_zone(&self) -> Option<LocalZone> {
        local_zone()
    }
}

async fn sessions_worker(
    load: LoadClient,
    paused: Arc<dyn Fn() -> bool + Send + Sync>,
    heard: Heard,
) {
    let env = ProdSessionsEnv {
        load,
        paused,
        heard,
    };
    sessions_worker_loop(&env, sessions_wake_handle()).await;
}

async fn sessions_worker_loop<E: SessionsEnv>(env: &E, wake: Arc<Notify>) {
    let mut asked_finals: Option<tokio::time::Instant> = None;
    let mut settled_pairing: Option<String> = None;
    let mut backoff = SESSION_BASE_POLL;

    loop {
        let outcome = send_sessions_pass(env, &mut asked_finals, &mut settled_pairing).await;
        match outcome {
            PassOutcome::ParkedNotReady | PassOutcome::ParkedIdle => {
                backoff = SESSION_BASE_POLL;
                wake.notified().await;
            }
            PassOutcome::RunAgain => {
                backoff = SESSION_BASE_POLL;
            }
            PassOutcome::ActiveOk => {
                backoff = SESSION_BASE_POLL;
                tokio::select! {
                    () = wake.notified() => {}
                    () = tokio::time::sleep(SESSION_BASE_POLL) => {}
                }
            }
            PassOutcome::BackedOff => {
                let wait = backoff;
                backoff = backoff.saturating_mul(2).min(SESSION_MAX_BACKOFF);
                tokio::select! {
                    () = wake.notified() => {
                        backoff = SESSION_BASE_POLL;
                    }
                    () = tokio::time::sleep(wait) => {}
                }
            }
        }
    }
}

async fn send_sessions_pass<E: SessionsEnv>(
    env: &E,
    asked_finals: &mut Option<tokio::time::Instant>,
    settled_pairing: &mut Option<String>,
) -> PassOutcome {
    if env.paused() {
        return PassOutcome::ParkedNotReady;
    }
    let Some(client) = env.load_client().await else {
        *settled_pairing = None;
        *asked_finals = None;
        return PassOutcome::ParkedNotReady;
    };
    if !client.gate_open() {
        return PassOutcome::ParkedNotReady;
    }
    let pairing = client.pairing_id();
    let pairing_changed = settled_pairing.as_deref() != Some(pairing.as_str());
    if pairing_changed {
        *asked_finals = None;
    }

    let mut fetched = None;
    if asked_finals.is_none_or(|at| at.elapsed() >= FINALS_RETRY) {
        let Ok(before) = env
            .sessions_op("status", String::new(), String::new())
            .await
        else {
            return PassOutcome::BackedOff;
        };
        if !pairing_changed && agents_fully_idle(&before) {
            return PassOutcome::ParkedIdle;
        }
        if solstone_agent_sessions::needs_scan_answer(&before, pairing_changed) {
            let listed = client.system_capabilities().await;
            if listed.is_ok() {
                *asked_finals = Some(tokio::time::Instant::now());
            }
            fetched = Some(listed);
        }
    }

    if fetched.is_some() {
        match env.load_client().await {
            Some(cur) if cur.gate_open() && client.same_client(&cur) => {}
            Some(cur) if cur.gate_open() => return PassOutcome::RunAgain,
            _ => return PassOutcome::ParkedNotReady,
        }
    }
    if env.paused() {
        return PassOutcome::ParkedNotReady;
    }
    let mode = solstone_agent_sessions::scan_mode(fetched.as_ref().and_then(|r| r.as_deref().ok()));
    let Ok(state) = env
        .sessions_op("scan", mode.to_owned(), pairing.clone())
        .await
    else {
        return PassOutcome::BackedOff;
    };
    *settled_pairing = Some(pairing.clone());
    if state["once"] == true {
        *asked_finals = None;
    } else if state["finals"] == true {
        *asked_finals = Some(tokio::time::Instant::now());
    }
    let any_pending = ["codex", "claude_code"]
        .iter()
        .any(|a| state[*a]["pending"].as_u64().unwrap_or_default() > 0);
    if !any_pending {
        if matches!(fetched, Some(Err(()))) {
            return PassOutcome::BackedOff;
        }
        if agents_fully_idle(&state) {
            return PassOutcome::ParkedIdle;
        }
        let any_on = ["codex", "claude_code"]
            .iter()
            .any(|a| state[*a]["enabled"] == true || state[*a]["busy"] == true);
        let any_error = ["codex", "claude_code"]
            .iter()
            .any(|a| state[*a]["error"] == true);
        if !any_on && any_error {
            return PassOutcome::BackedOff;
        }
        return PassOutcome::ActiveOk;
    }

    let fetched = match fetched {
        Some(listed) => listed,
        None => client.system_capabilities().await,
    };
    if let Ok(listed) = &fetched {
        let takes = listed
            .iter()
            .any(|c| c == solstone_agent_sessions::FINALS_CAPABILITY);
        if takes != (state["finals"] == true)
            && env
                .sessions_op(
                    "finals",
                    String::new(),
                    if takes { pairing } else { String::new() },
                )
                .await
                .is_err()
        {
            return PassOutcome::BackedOff;
        }
    }
    if !fetched
        .unwrap_or_default()
        .iter()
        .any(|c| c == solstone_agent_sessions::CAPABILITY)
    {
        for source in ["claude_code", "codex"] {
            if state[source]["pending"].as_u64().unwrap_or_default() > 0
                && env
                    .sessions_op("trouble", source.to_owned(), String::new())
                    .await
                    .is_err()
            {
                return PassOutcome::BackedOff;
            }
        }
        return PassOutcome::BackedOff;
    }

    let mut had_trouble = false;
    loop {
        let Ok(next_val) = env.sessions_op("next", String::new(), String::new()).await else {
            return PassOutcome::BackedOff;
        };
        if next_val.is_null() {
            return if had_trouble {
                PassOutcome::BackedOff
            } else {
                PassOutcome::ActiveOk
            };
        }
        let Ok(d) = serde_json::from_value::<solstone_agent_sessions::Delivery>(next_val) else {
            return PassOutcome::BackedOff;
        };
        let Ok(bytes) = env.read_file(d.path.clone()).await else {
            return PassOutcome::BackedOff;
        };
        let Some(zone) = env.local_zone() else {
            return PassOutcome::BackedOff;
        };
        match env.load_client().await {
            Some(cur) if client.same_client(&cur) => {}
            Some(cur) if cur.gate_open() => return PassOutcome::RunAgain,
            _ => return PassOutcome::ParkedNotReady,
        }
        // Final admission and Off use the same reader lock. Do not await
        // another client lookup between admission and starting the upload.
        let Ok(ready) = env
            .sessions_op("ready", d.source.clone(), String::new())
            .await
        else {
            return PassOutcome::BackedOff;
        };
        if ready != true {
            continue;
        }
        if env.paused() || !client.gate_open() {
            return PassOutcome::ParkedNotReady;
        }
        let Some(filename) = d.path.file_name().and_then(|n| n.to_str()) else {
            return PassOutcome::BackedOff;
        };
        let reply = client
            .upload_file(&d.source, &d.day, &d.segment, &zone, filename, bytes)
            .await;
        match env.load_client().await {
            Some(cur) if client.same_client(&cur) => {}
            Some(cur) if cur.gate_open() => return PassOutcome::RunAgain,
            _ => return PassOutcome::ParkedNotReady,
        }
        if !matches!(reply, SourceFileReply::Answered { status: Some(ref s), .. } if matches!(s.as_str(), "ok" | "duplicate" | "collision"))
        {
            had_trouble = true;
            if env
                .sessions_op("trouble", d.source, String::new())
                .await
                .is_err()
            {
                return PassOutcome::BackedOff;
            }
            continue;
        }
        env.heard();
        if env.sessions_op("ack", d.source, d.token).await.is_err() {
            return PassOutcome::BackedOff;
        }
    }
}

/// Open the source and start its work, off the setup path.
pub fn start(app: tauri::AppHandle, counters: Option<source_counters::SharedCounters>) {
    let client_app = app.clone();
    let load_client: LoadClient = Arc::new(move || {
        let app = client_app.clone();
        Box::pin(async move {
            let state = app.state::<crate::app::AppState>();
            pl_transport_win::access::load_current_client(&state.credential_access).await
        })
    });
    let heard_app = app.clone();
    let paused_app = app;
    // Only the owner's pause holds delivery. A locked screen or a suspending PC
    // pauses capture, and has no bearing on notes already written.
    let paused = Arc::new(move || {
        let state = paused_app.state::<crate::app::AppState>();
        state
            .health
            .lock()
            .map(|h| matches!(h.pause, Some(p) if p.reason == PauseReason::Operator))
            .unwrap_or(false)
    });
    let dir_ids: Arc<obsidian_source::ReadDirFileIds> =
        Arc::new(|dir: &Path| platform_win::dir_file_ids::file_ids_in_dir(dir));
    let heard: Heard = Arc::new(move || {
        let state = heard_app.state::<crate::app::AppState>();
        if let Ok(mut sync) = state.sync.lock() {
            sync.upload.record_answer(now_millis());
        };
    });
    tauri::async_runtime::spawn(sessions_worker(
        Arc::clone(&load_client),
        paused.clone(),
        Arc::clone(&heard),
    ));
    let journal = ClientJournal::new(load_client, Arc::new(local_zone), heard);
    let root = platform_win::local_data_root().join("obsidian");
    let (handle, work) = obsidian_source::start(
        root,
        Arc::new(DeviceClock),
        Some(dir_ids),
        journal,
        paused,
        counters,
    );
    let _ = HANDLE.set(handle);
    tauri::async_runtime::spawn(work);
}

/// The owner confirmed a newly paired journal: the source sends the vault's
/// current notes to it once. Returns at once.
pub fn restart_send() {
    if let Some(handle) = handle() {
        handle.restart_send();
    }
}

/// Whether the source is on, and when that changes.
pub fn on_changes() -> Option<tokio::sync::watch::Receiver<bool>> {
    handle().map(ObsidianHandle::on_changes)
}

/// Monotonic change receiver ticking whenever state, attention, or `sealed_waiting` changes.
pub fn status_changes() -> Option<tokio::sync::watch::Receiver<u64>> {
    handle().map(ObsidianHandle::status_changes)
}

/// Sealed Obsidian outbox files genuinely queued to sync. Returns 0 when off,
/// checking/confirming, waiting for journal update, or unreadable/storage-faulted.
pub fn sealed_waiting() -> u64 {
    handle()
        .and_then(ObsidianHandle::status)
        .map_or(0, |status| status.sealed_waiting)
}

/// Notes are kept here that the waiting count leaves out.
pub fn holds_back() -> bool {
    handle().is_some_and(ObsidianHandle::holds_back)
}

/// Refused or oversized vault notes stay on this PC while the source is on.
pub fn has_refused() -> bool {
    handle().is_some_and(ObsidianHandle::has_refused)
}

fn handle() -> Option<&'static ObsidianHandle> {
    HANDLE.get()
}

/// The app is quitting: save the owner's last choices first.
pub async fn shutdown() {
    if let Some(handle) = handle() {
        handle.shutdown().await;
    }
}

fn app_data() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(std::path::PathBuf::from)
}

fn found_vaults() -> Vec<FoundVault> {
    app_data().map_or_else(Vec::new, |path| obsidian_source::found_vaults(&path))
}

pub(crate) fn source_status() -> Option<obsidian_source::Status> {
    handle()?.status()
}

pub fn status() -> Option<serde_json::Value> {
    handle().and_then(|h| serde_json::to_value(h.document()).ok())
}

/// The vault source's own needs-attention state, for the one tray row.
pub fn needs_attention() -> bool {
    source_status().is_some_and(|status| status.state == obsidian_source::State::NeedsAttention)
}

pub fn found() -> Vec<FoundVault> {
    found_vaults()
}

fn to_value(document: ObsidianDocument) -> Option<serde_json::Value> {
    serde_json::to_value(document).ok()
}

/// Turn the source on for a vault Obsidian lists on this computer. The chosen
/// path must be one of those, so no path the owner typed or a page supplied can
/// reach the source this way.
pub async fn use_found_vault(path: String) -> Result<Option<serde_json::Value>, String> {
    let found = tauri::async_runtime::spawn_blocking(found_vaults)
        .await
        .map_err(|_| "obsidian_found_vaults_failed")?;
    let known = found.iter().any(|vault| vault.path == path);
    if !known {
        return Err("not_a_found_vault".into());
    }
    let Some(handle) = handle() else {
        return Ok(None);
    };
    Ok(to_value(handle.turn_on(path).await))
}

/// Ask the owner for a folder with the native dialog and turn the source on for
/// it. `Ok(None)` when the owner cancels the dialog.
pub async fn choose_folder(
    window: tauri::WebviewWindow,
) -> Result<Option<serde_json::Value>, String> {
    crate::logs::require_settings(&window)?;
    let owner = window.hwnd().map_err(|_| "obsidian_window_unavailable")?.0 as isize;
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        platform_win::folder_picker::choose_folder(
            owner,
            &message("windows.obsidian.chooseobsidianvault", &[]),
        )
    })
    .await
    .map_err(|_| "obsidian_dialog_failed")?
    .map_err(|_| "obsidian_dialog_failed")?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let Some(path) = path.to_str().map(str::to_owned) else {
        // A chosen folder whose path can't be represented for the engine.
        return Err("obsidian_unusable_path".into());
    };
    let Some(handle) = handle() else {
        return Ok(None);
    };
    Ok(to_value(handle.turn_on(path).await))
}

pub async fn turn_off() -> Option<serde_json::Value> {
    match handle() {
        Some(handle) => to_value(handle.turn_off().await),
        None => None,
    }
}

pub async fn continue_warning() -> Option<serde_json::Value> {
    match handle() {
        Some(handle) => to_value(handle.continue_warning().await),
        None => None,
    }
}

pub async fn cancel_warning() -> Option<serde_json::Value> {
    match handle() {
        Some(handle) => to_value(handle.cancel_warning().await),
        None => None,
    }
}

pub async fn try_again() -> Option<serde_json::Value> {
    match handle() {
        Some(handle) => to_value(handle.try_again().await),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    use pl_transport_win::credential::{Credential, EndpointAddr};
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use rustls::ServerConfig;
    use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    fn self_signed() -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        let cert_der = CertificateDer::from(cert.der().to_vec());
        let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        (cert_der, key_der)
    }

    fn credential(pin: Vec<u8>, port: u16) -> Credential {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: pin,
            instance_id: "test-instance".into(),
            home_label: "Home".into(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    /// Answer each dial with the next `(status, body)` and keep what was sent.
    async fn start_journal(
        answers: Vec<(u16, String)>,
    ) -> (Arc<ObserverClient>, Arc<StdMutex<Vec<Vec<u8>>>>) {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(StdMutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let config = ServerConfig::builder_with_provider(Arc::new({
            #[allow(deprecated)]
            {
                rustls::crypto::ring::default_provider()
            }
        }))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        tokio::spawn(async move {
            for (status, body) in answers {
                let (tcp, _) = listener.accept().await.unwrap();
                let mut tls = acceptor.accept(tcp).await.unwrap();
                let mut decoder = FrameDecoder::new();
                let mut request = Vec::new();
                let mut stream_id = 1u32;
                let mut closed = false;
                let mut buf = [0u8; 8192];
                while !closed {
                    let n = tls.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    decoder.feed(&buf[..n]);
                    for frame in decoder.drain().unwrap() {
                        stream_id = frame.stream_id;
                        if frame.flags & FLAG_DATA != 0 {
                            request.extend_from_slice(&frame.payload);
                        }
                        if frame.flags & FLAG_CLOSE != 0 {
                            closed = true;
                        }
                    }
                }
                seen.lock().unwrap().push(request);
                let reason = if status == 200 { "OK" } else { "Refused" };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
                tls.write_all(&frame.encode().unwrap()).await.unwrap();
                tls.flush().await.unwrap();
                let _ = tls.shutdown().await;
            }
        });
        let client = Arc::new(
            ObserverClient::new(
                credential(pin, port),
                Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
            .unwrap(),
        );
        (client, requests)
    }

    fn journal_for(client: Arc<ObserverClient>) -> ClientJournal {
        journal_counting_answers(client).0
    }

    /// The journal seam, and how many times it has heard the journal answer.
    fn journal_counting_answers(
        client: Arc<ObserverClient>,
    ) -> (ClientJournal, Arc<std::sync::atomic::AtomicUsize>) {
        let load: LoadClient = Arc::new(move || {
            let client = Arc::clone(&client);
            Box::pin(async move { Some(client) })
        });
        let heard = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = Arc::clone(&heard);
        let journal = ClientJournal::new(
            load,
            Arc::new(|| {
                Some(LocalZone {
                    utc_offset_seconds: -7 * 3600,
                    tz: None,
                })
            }),
            Arc::new(move || {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        (journal, heard)
    }

    fn delivery_file(dir: &Path) -> Delivery {
        let name = format!("obsidian_{}.jsonl", "a".repeat(64));
        let path = dir.join(&name);
        std::fs::write(&path, b"{\"v\":1}\n").unwrap();
        Delivery {
            window: obsidian_source::Window {
                day: "20261108".into(),
                segment: "094000_300".into(),
            },
            name,
            path,
            lines: 1,
            first_sight: 1,
        }
    }

    const CAPABILITY_BODY: &str = r#"{"capabilities":["obsidian_notes"]}"#;
    const OK_BODY: &str = r#"{"status":"ok","segment":"094000_300","files":["note_transcript.md"],"bytes":60,"file_descriptors":[{"submitted":"note_transcript.md","written":"note_transcript.md","size":60,"sha256":"0000000000000000000000000000000000000000000000000000000000000000","disposition":"written"}],"meta":{}}"#;
    const DUPLICATE_BODY: &str = r#"{"status":"duplicate","existing_segment":"094000_300","message":"Nothing new in this file","file_descriptors":[],"meta":{}}"#;

    #[tokio::test]
    async fn the_answers_table_holds_over_the_real_upload_path() {
        let dir = tempfile::tempdir().unwrap();
        let delivery = delivery_file(dir.path());
        // Each pairing of the journal's literal bodies with what the app must do.
        let cases: Vec<(u16, String, Answer)> = vec![
            (200, OK_BODY.into(), Answer::Delivered),
            (200, DUPLICATE_BODY.into(), Answer::Delivered),
            (
                200,
                r#"{"status":"collision","segment":"094000_300","file_descriptors":[],"meta":{}}"#.into(),
                Answer::Delivered,
            ),
            (
                500,
                r#"{"status":"failed","error":"Ingest request failed","reason_code":"segment_removed","detail":"the owner removed this segment"}"#.into(),
                Answer::Delivered,
            ),
            (
                409,
                r#"{"error":"Ingest request failed","reason_code":"obsidian_note_ahead","detail":"this window is later than the journal's today; send it again later"}"#.into(),
                Answer::Ahead,
            ),
            (
                400,
                r#"{"error":"Ingest request failed","reason_code":"obsidian_note_invalid","detail":"bad"}"#.into(),
                Answer::Invalid,
            ),
            (
                500,
                r#"{"status":"failed","error":"Ingest request failed","reason_code":"journal_write_failed","detail":"x"}"#.into(),
                Answer::Retry,
            ),
            (503, "busy".into(), Answer::Retry),
        ];
        let mut answers = vec![(200, CAPABILITY_BODY.into())];
        answers.extend(
            cases
                .iter()
                .map(|(status, body, _)| (*status, body.clone())),
        );
        let (client, requests) = start_journal(answers).await;
        let journal = journal_for(client);
        assert_eq!(journal.capability().await, Capability::Supported);
        for (index, (_, _, expected)) in cases.iter().enumerate() {
            assert_eq!(
                journal.deliver(&delivery).await,
                DeliveryResult::Answer(*expected),
                "case {index}: {:?}",
                cases[index].1
            );
        }
        // The envelope carries the source and the window; the part is named by its hash.
        let requests = requests.lock().unwrap();
        let body = String::from_utf8_lossy(&requests[1]);
        assert!(body.contains(r#""source":"obsidian""#), "{body}");
        assert!(body.contains(r#""day":"20261108""#), "{body}");
        assert!(body.contains(r#""segment":"094000_300""#), "{body}");
        assert!(
            body.contains(&format!("obsidian_{}.jsonl", "a".repeat(64))),
            "{body}"
        );
    }

    #[tokio::test]
    async fn a_delivery_the_journal_answers_counts_as_reaching_it() {
        use std::sync::atomic::Ordering;
        let dir = tempfile::tempdir().unwrap();
        let delivery = delivery_file(dir.path());

        let (client, _requests) =
            start_journal(vec![(200, CAPABILITY_BODY.into()), (200, OK_BODY.into())]).await;
        let (journal, heard) = journal_counting_answers(client);
        assert_eq!(journal.capability().await, Capability::Supported);
        assert_eq!(
            journal.deliver(&delivery).await,
            DeliveryResult::Answer(Answer::Delivered)
        );
        assert_eq!(
            heard.load(Ordering::SeqCst),
            2,
            "capability and delivery both answered"
        );

        // The journal answers the capability check and closes its listener.
        let (client, _requests) = start_journal(vec![(200, CAPABILITY_BODY.into())]).await;
        let (journal, heard) = journal_counting_answers(client);
        assert_eq!(journal.capability().await, Capability::Supported);
        assert_eq!(
            journal.deliver(&delivery).await,
            DeliveryResult::Answer(Answer::Retry)
        );
        assert_eq!(
            heard.load(Ordering::SeqCst),
            1,
            "only the capability check answered"
        );
    }

    #[tokio::test]
    async fn capability_and_vault_list_read_the_journal() {
        let (client, _requests) = start_journal(vec![
            (
                200,
                r#"{"version":{"current":"x"},"capabilities":["calendar_notes","obsidian_notes"]}"#
                    .into(),
            ),
            (200, r#"{"version":{"current":"x"}}"#.into()),
            (
                200,
                r#"{"vaults":[{"vault":"Notes","device":"studio","last_synced_at":"2026-11-08T09:44:33-07:00"}]}"#
                    .into(),
            ),
            (404, "".into()),
            (200, "not json".into()),
        ])
        .await;
        let (journal, heard) = journal_counting_answers(client);
        assert_eq!(journal.capability().await, Capability::Supported);
        assert_eq!(journal.capability().await, Capability::NotListed);
        assert_eq!(
            heard.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "a capability answer is reaching the journal"
        );
        match journal.vault_list().await {
            VaultList::Listed(list) => {
                assert_eq!(list.len(), 1);
                assert_eq!(list[0].device.as_deref(), Some("studio"));
            }
            VaultList::Unavailable => panic!("expected a list"),
        }
        assert!(
            matches!(journal.vault_list().await, VaultList::Listed(list) if list.is_empty()),
            "a journal without the route has no vaults"
        );
        assert!(matches!(journal.vault_list().await, VaultList::Unavailable));
    }

    #[tokio::test]
    async fn shared_sources_use_the_confirmed_pairing_and_replace_the_whole_list() {
        let (client, requests) = start_journal(vec![
            (200, r#"{"version":{"current":"2"},"capabilities":["shared_sources"],"sources_rev":"abc"}"#.into()),
            (204, String::new()), (204, String::new()),
            (200, r#"{"sources_rev":"abc","self_cid":"self","devices":[]}"#.into()),
            (403, String::new()),
        ]).await;
        let (version, capabilities) =
            tokio::join!(client.system_status(), client.system_capabilities());
        assert_eq!(version.unwrap(), "2");
        assert_eq!(capabilities.unwrap(), ["shared_sources"]);
        assert_eq!(
            client.source_advert(),
            Some(pl_transport_win::client::SourceAdvert::Available(Some(
                "abc".into()
            )))
        );
        let declaration = br#"[{"source":"obsidian","state":"on","detail":"Notes"}]"#;
        for body in [declaration.as_slice(), b"[]"] {
            assert_eq!(client.shared_sources(Some(body)).await.unwrap().status, 204);
        }
        let reply = client.shared_sources(None).await.unwrap();
        assert!(
            pl_transport_win::shared_sources::Snapshot::from_reply(&reply.body, 0)
                .unwrap()
                .devices
                .is_empty()
        );
        assert_eq!(client.shared_sources(None).await.unwrap().status, 403);
        assert!(client.shared_sources(Some(b"[]")).await.is_err());
        let seen = requests.lock().unwrap();
        assert_eq!(seen.len(), 5);
        assert!(seen[1].starts_with(b"PUT /app/network/api/clients/self/sources "));
        assert!(seen[1].ends_with(declaration));
        assert!(seen[2].ends_with(b"[]"));
        assert!(seen[3].starts_with(b"GET /app/network/api/sources "));
    }

    #[tokio::test]
    async fn an_unconfirmed_pairing_gets_no_answer_and_no_request() {
        let dir = tempfile::tempdir().unwrap();
        let delivery = delivery_file(dir.path());
        let (cert, _) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let client = Arc::new(
            ObserverClient::new(
                credential(pin, 1),
                Arc::new(std::sync::atomic::AtomicBool::new(false)),
            )
            .unwrap(),
        );
        assert!(client.shared_sources(Some(b"[]")).await.is_err());
        assert!(client.shared_sources(None).await.is_err());
        let journal = journal_for(client);
        assert_eq!(journal.capability().await, Capability::Unknown);
        assert_eq!(journal.deliver(&delivery).await, DeliveryResult::NoAnswer);
    }

    #[tokio::test]
    async fn a_file_gone_from_disk_is_its_own_outcome() {
        let dir = tempfile::tempdir().unwrap();
        let delivery = delivery_file(dir.path());
        let (client, requests) = start_journal(vec![(200, CAPABILITY_BODY.into())]).await;
        let journal = journal_for(client);
        assert_eq!(journal.capability().await, Capability::Supported);
        std::fs::remove_file(&delivery.path).unwrap();
        assert_eq!(
            journal.deliver(&delivery).await,
            DeliveryResult::FileMissing
        );
        assert_eq!(
            requests.lock().unwrap().len(),
            1,
            "only the capability check"
        );
    }

    type UploadHook = Box<dyn Fn() + Send + Sync>;
    type ScanGate = (
        tokio::sync::oneshot::Sender<()>,
        tokio::sync::oneshot::Receiver<()>,
    );

    #[derive(Clone)]
    struct MockSessionClient {
        id: usize,
        pairing: String,
        gate: Arc<std::sync::atomic::AtomicBool>,
        caps: Arc<Mutex<Result<Vec<String>, ()>>>,
        upload_replies: Arc<Mutex<std::collections::VecDeque<SourceFileReply>>>,
        on_upload: Arc<Mutex<Option<UploadHook>>>,
        on_lookup: Arc<Mutex<Option<UploadHook>>>,
    }

    impl MockSessionClient {
        fn new(id: usize, pairing: &str, gate_open: bool) -> Self {
            Self {
                id,
                pairing: pairing.to_owned(),
                gate: Arc::new(std::sync::atomic::AtomicBool::new(gate_open)),
                caps: Arc::new(Mutex::new(Ok(vec![
                    solstone_agent_sessions::CAPABILITY.to_owned(),
                    solstone_agent_sessions::FINALS_CAPABILITY.to_owned(),
                ]))),
                upload_replies: Arc::new(Mutex::new(std::collections::VecDeque::new())),
                on_upload: Arc::new(Mutex::new(None)),
                on_lookup: Arc::new(Mutex::new(None)),
            }
        }
    }

    impl SessionsClient for MockSessionClient {
        fn gate_open(&self) -> bool {
            self.gate.load(std::sync::atomic::Ordering::Acquire)
        }

        fn pairing_id(&self) -> String {
            self.pairing.clone()
        }

        fn same_client(&self, other: &Self) -> bool {
            self.id == other.id
        }

        fn system_capabilities(&self) -> BoxFuture<'_, Result<Vec<String>, ()>> {
            Box::pin(async move {
                if let Some(cb) = self.on_lookup.lock().unwrap().take() {
                    cb();
                }
                self.caps.lock().unwrap().clone()
            })
        }

        fn upload_file<'a>(
            &'a self,
            _source: &'a str,
            _day: &'a str,
            _segment: &'a str,
            _zone: &'a LocalZone,
            _filename: &'a str,
            _bytes: Vec<u8>,
        ) -> BoxFuture<'a, SourceFileReply> {
            Box::pin(async move {
                if let Some(cb) = self.on_upload.lock().unwrap().take() {
                    cb();
                }
                self.upload_replies.lock().unwrap().pop_front().unwrap_or(
                    SourceFileReply::Answered {
                        status: Some("ok".to_owned()),
                        reason_code: None,
                    },
                )
            })
        }
    }

    struct MockSessionsEnv {
        pause_on_load: std::sync::atomic::AtomicBool,
        paused: std::sync::atomic::AtomicBool,
        client: Mutex<Option<MockSessionClient>>,
        ops_log: Mutex<Vec<(String, String, String)>>,
        status_json: Mutex<serde_json::Value>,
        scan_json: Mutex<serde_json::Value>,
        next_queue: Mutex<std::collections::VecDeque<serde_json::Value>>,
        fail_op: Mutex<Option<String>>,
        heard_count: std::sync::atomic::AtomicUsize,
        scan_gate: Mutex<Option<ScanGate>>,
    }

    impl MockSessionsEnv {
        fn idle_json() -> serde_json::Value {
            serde_json::json!({
                "finals": false,
                "claude_code": { "enabled": false, "busy": false, "pending": 0, "error": false },
                "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
            })
        }

        fn new(client: Option<MockSessionClient>) -> Arc<Self> {
            Arc::new(Self {
                pause_on_load: std::sync::atomic::AtomicBool::new(false),
                paused: std::sync::atomic::AtomicBool::new(false),
                client: Mutex::new(client),
                ops_log: Mutex::new(Vec::new()),
                status_json: Mutex::new(Self::idle_json()),
                scan_json: Mutex::new(Self::idle_json()),
                next_queue: Mutex::new(std::collections::VecDeque::new()),
                fail_op: Mutex::new(None),
                heard_count: std::sync::atomic::AtomicUsize::new(0),
                scan_gate: Mutex::new(None),
            })
        }

        fn op_count(&self, action: &str) -> usize {
            self.ops_log
                .lock()
                .unwrap()
                .iter()
                .filter(|(a, _, _)| a == action)
                .count()
        }
    }

    impl SessionsEnv for Arc<MockSessionsEnv> {
        type Client = MockSessionClient;

        fn paused(&self) -> bool {
            self.paused.load(std::sync::atomic::Ordering::Acquire)
        }

        fn heard(&self) {
            self.heard_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }

        fn load_client(&self) -> BoxFuture<'_, Option<Self::Client>> {
            Box::pin(async move {
                if self
                    .pause_on_load
                    .load(std::sync::atomic::Ordering::Acquire)
                {
                    self.paused
                        .store(true, std::sync::atomic::Ordering::Release);
                }
                self.client.lock().unwrap().clone()
            })
        }

        fn sessions_op(
            &self,
            action: &str,
            agent: String,
            token: String,
        ) -> BoxFuture<'_, Result<serde_json::Value, String>> {
            let action = action.to_owned();
            Box::pin(async move {
                self.ops_log
                    .lock()
                    .unwrap()
                    .push((action.clone(), agent.clone(), token.clone()));
                if self.fail_op.lock().unwrap().as_deref() == Some(action.as_str()) {
                    return Err("simulated_local_error".to_owned());
                }
                match action.as_str() {
                    "status" => Ok(self.status_json.lock().unwrap().clone()),
                    "scan" => {
                        let gate = self.scan_gate.lock().unwrap().take();
                        if let Some((entered_tx, release_rx)) = gate {
                            let _ = entered_tx.send(());
                            let _ = release_rx.await;
                        }
                        Ok(self.scan_json.lock().unwrap().clone())
                    }
                    "next" => Ok(self
                        .next_queue
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or(serde_json::Value::Null)),
                    "ready" => Ok(serde_json::Value::Bool(true)),
                    "finals" | "ack" | "trouble" => Ok(serde_json::json!({ "ok": true })),
                    _ => Ok(serde_json::Value::Null),
                }
            })
        }

        fn read_file(&self, _path: std::path::PathBuf) -> BoxFuture<'_, Result<Vec<u8>, ()>> {
            Box::pin(async move { Ok(b"{}".to_vec()) })
        }

        fn local_zone(&self) -> Option<LocalZone> {
            Some(LocalZone {
                utc_offset_seconds: 0,
                tz: Some("UTC".to_owned()),
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn once_rechecks_on_new_pairing_and_after_a_failed_lookup() {
        let client = MockSessionClient::new(2, "new", true);
        let env = MockSessionsEnv::new(Some(client.clone()));
        let mut state = MockSessionsEnv::idle_json();
        state["finals"] = serde_json::json!(true);
        state["once"] = serde_json::json!(true);
        state["codex"]["error"] = serde_json::json!(true);
        *env.status_json.lock().unwrap() = state.clone();
        *env.scan_json.lock().unwrap() = state;
        let mut asked = Some(tokio::time::Instant::now());
        let mut settled = Some("old".to_owned());
        use solstone_agent_sessions::{CAPABILITY, FINALS_CAPABILITY};
        for (caps, expected) in [
            (Ok(vec![CAPABILITY, FINALS_CAPABILITY]), FINALS_CAPABILITY),
            (Err(()), ""),
            (Ok(vec![CAPABILITY]), CAPABILITY),
        ] {
            *client.caps.lock().unwrap() = caps.map(|v| v.into_iter().map(str::to_owned).collect());
            let result = send_sessions_pass(&env, &mut asked, &mut settled).await;
            assert_eq!(result, PassOutcome::BackedOff);
            let ops = env.ops_log.lock().unwrap();
            let scan = ops.iter().rev().find(|(op, _, _)| op == "scan").unwrap();
            assert_eq!(scan.1, expected);
            assert_eq!(scan.2, "new");
        }

        let pause = Arc::clone(&env);
        *client.on_lookup.lock().unwrap() = Some(Box::new(move || {
            pause
                .pause_on_load
                .store(true, std::sync::atomic::Ordering::Release);
        }));
        assert_eq!(
            send_sessions_pass(&env, &mut asked, &mut settled).await,
            PassOutcome::ParkedNotReady
        );
        assert_eq!(env.op_count("scan"), 3);
        env.pause_on_load
            .store(false, std::sync::atomic::Ordering::Release);
        env.paused
            .store(false, std::sync::atomic::Ordering::Release);
        asked = None;

        let replacement = Arc::clone(&env);
        *client.on_lookup.lock().unwrap() = Some(Box::new(move || {
            *replacement.client.lock().unwrap() = Some(MockSessionClient::new(3, "third", true));
        }));
        assert_eq!(
            send_sessions_pass(&env, &mut asked, &mut settled).await,
            PassOutcome::RunAgain
        );
        assert_eq!(env.op_count("scan"), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn sessions_worker_parks_when_unpaired_gated_paused_or_idle_and_wakes_immediately() {
        let env = MockSessionsEnv::new(None);
        let wake = Arc::new(Notify::new());
        let task = tokio::spawn({
            let env = Arc::clone(&env);
            let wake = Arc::clone(&wake);
            async move { sessions_worker_loop(&env, wake).await }
        });

        // Unpaired: 0 status/scan calls over 60 s.
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(env.op_count("status"), 0);
        assert_eq!(env.op_count("scan"), 0);

        // Paired but !gate_open: still 0 calls over 60 s.
        let c1 = MockSessionClient::new(1, "pair-1", false);
        *env.client.lock().unwrap() = Some(c1.clone());
        wake.notify_one();
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(env.op_count("status"), 0);
        assert_eq!(env.op_count("scan"), 0);

        // Operator-paused with gate open: still 0 calls over 60 s.
        env.paused.store(true, std::sync::atomic::Ordering::Release);
        c1.gate.store(true, std::sync::atomic::Ordering::Release);
        wake.notify_one();
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(env.op_count("status"), 0);

        // Unpause + wake: runs 1 initial sync pass for pair-1, then parks idle for 60 s.
        env.paused
            .store(false, std::sync::atomic::Ordering::Release);
        wake.notify_one();
        tokio::task::yield_now().await;
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(env.op_count("status"), 1);
        assert_eq!(env.op_count("scan"), 1);

        // Switching to pair-2 resets asked_finals and runs a sync pass for pair-2.
        let c2 = MockSessionClient::new(2, "pair-2", true);
        *env.client.lock().unwrap() = Some(c2);
        wake.notify_one();
        tokio::task::yield_now().await;
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(env.op_count("scan"), 2);
        let last_scan_token = env
            .ops_log
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(a, _, _)| a == "scan")
            .unwrap()
            .2
            .clone();
        assert_eq!(last_scan_token, "pair-2");

        // Negative twin: enabling an agent resumes 5 s passes (>= 10 over 60 s).
        let active = serde_json::json!({
            "finals": true,
            "claude_code": { "enabled": true, "busy": false, "pending": 0, "error": false },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = active.clone();
        *env.scan_json.lock().unwrap() = active;
        let before_active = env.op_count("scan");
        wake.notify_one();
        for _ in 0..12 {
            tokio::time::advance(std::time::Duration::from_secs(5)).await;
            tokio::task::yield_now().await;
        }
        assert!(env.op_count("scan") - before_active >= 10);

        // Mid-pass wake (permit-retaining notify_one): a wake arriving while an idle
        // scan is in flight is not dropped when that scan finishes with ParkedIdle.
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        *env.status_json.lock().unwrap() = MockSessionsEnv::idle_json();
        *env.scan_json.lock().unwrap() = MockSessionsEnv::idle_json();
        *env.scan_gate.lock().unwrap() = Some((entered_tx, release_rx));
        let c3 = MockSessionClient::new(3, "pair-3", true);
        *env.client.lock().unwrap() = Some(c3);
        wake.notify_one();
        entered_rx.await.unwrap();
        let scans_at_mid = env.op_count("scan");
        let reenabled = serde_json::json!({
            "finals": false,
            "claude_code": { "enabled": true, "busy": false, "pending": 0, "error": false },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = reenabled.clone();
        *env.scan_json.lock().unwrap() = reenabled;
        wake.notify_one();
        let _ = release_tx.send(());
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(
            env.op_count("scan") > scans_at_mid,
            "mid-pass notify_one must trigger an immediate follow-up pass instead of parking"
        );

        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn sessions_worker_backoff_clean_delivery_once_error_and_mid_upload_switch() {
        let c1 = MockSessionClient::new(1, "pair-1", true);
        let env = MockSessionsEnv::new(Some(c1.clone()));
        let mut asked_finals = None;
        let mut settled = None;

        // Clean delivery (ack then next -> Null) returns ActiveOk (no spurious backoff).
        let with_pending = serde_json::json!({
            "finals": true,
            "claude_code": { "enabled": true, "busy": false, "pending": 1, "error": false },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = with_pending.clone();
        *env.scan_json.lock().unwrap() = with_pending.clone();
        env.next_queue.lock().unwrap().push_back(serde_json::json!({
            "source": "claude_code",
            "day": "20261222",
            "segment": "100000_300",
            "path": "/tmp/a.json",
            "token": "tok-1"
        }));
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::ActiveOk
        );
        assert_eq!(env.op_count("ack"), 1);
        assert_eq!(
            env.heard_count.load(std::sync::atomic::Ordering::Relaxed),
            1
        );

        // Enabled agent with finals=false, pending=0, and offline system_capabilities()
        // must back off rather than re-dialing every 5 s.
        let active_no_pending = serde_json::json!({
            "finals": false,
            "claude_code": { "enabled": true, "busy": false, "pending": 0, "error": false },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = active_no_pending.clone();
        *env.scan_json.lock().unwrap() = active_no_pending;
        *c1.caps.lock().unwrap() = Err(());
        asked_finals = None;
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );
        *c1.caps.lock().unwrap() = Ok(vec![
            solstone_agent_sessions::CAPABILITY.to_owned(),
            solstone_agent_sessions::FINALS_CAPABILITY.to_owned(),
        ]);
        *env.status_json.lock().unwrap() = with_pending.clone();
        *env.scan_json.lock().unwrap() = with_pending;

        // Mixed-agent (ack + trouble) returns BackedOff.
        env.next_queue.lock().unwrap().push_back(serde_json::json!({
            "source": "claude_code",
            "day": "20261222",
            "segment": "100000_300",
            "path": "/tmp/a.json",
            "token": "tok-2"
        }));
        env.next_queue.lock().unwrap().push_back(serde_json::json!({
            "source": "codex",
            "day": "20261222",
            "segment": "100000_300",
            "path": "/tmp/b.json",
            "token": "tok-3"
        }));
        c1.upload_replies
            .lock()
            .unwrap()
            .push_back(SourceFileReply::Answered {
                status: Some("ok".to_owned()),
                reason_code: None,
            });
        c1.upload_replies
            .lock()
            .unwrap()
            .push_back(SourceFileReply::Answered {
                status: None,
                reason_code: Some("server_error".to_owned()),
            });
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );

        // Missing capability returns BackedOff and writes trouble.
        *c1.caps.lock().unwrap() = Ok(vec![]);
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );
        // Offline system_capabilities() returns BackedOff.
        *c1.caps.lock().unwrap() = Err(());
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );
        *c1.caps.lock().unwrap() = Ok(vec![
            solstone_agent_sessions::CAPABILITY.to_owned(),
            solstone_agent_sessions::FINALS_CAPABILITY.to_owned(),
        ]);

        // Local error returns BackedOff rather than parking.
        *env.fail_op.lock().unwrap() = Some("scan".to_owned());
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );
        *env.fail_op.lock().unwrap() = None;

        // Settled pairing + errored `once` (enabled=false, busy=false, pending=0, error=true)
        // STILL executes `scan` (clearing dir/retry) and returns BackedOff, not ParkedIdle.
        let once_err = serde_json::json!({
            "finals": false,
            "claude_code": { "enabled": false, "busy": false, "pending": 0, "error": true },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = once_err.clone();
        *env.scan_json.lock().unwrap() = once_err;
        asked_finals = None;
        let scans_before = env.op_count("scan");
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::BackedOff
        );
        assert_eq!(env.op_count("scan"), scans_before + 1);

        // Settled pairing + post-trouble `once` (enabled=false, busy=false, pending=1, error=true)
        // STILL executes `scan` and delivers the queued file.
        let once_post_trouble = serde_json::json!({
            "finals": false,
            "claude_code": { "enabled": false, "busy": false, "pending": 1, "error": true },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        });
        *env.status_json.lock().unwrap() = once_post_trouble.clone();
        *env.scan_json.lock().unwrap() = once_post_trouble;
        env.next_queue.lock().unwrap().push_back(serde_json::json!({
            "source": "claude_code",
            "day": "20261222",
            "segment": "100000_300",
            "path": "/tmp/c.json",
            "token": "tok-4"
        }));
        asked_finals = None;
        let scans_before2 = env.op_count("scan");
        let acks_before = env.op_count("ack");
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::ActiveOk
        );
        assert_eq!(env.op_count("scan"), scans_before2 + 1);
        assert_eq!(env.op_count("ack"), acks_before + 1);

        // Mid-upload switch to a new gate-open client P2 returns RunAgain rather than ParkedNotReady.
        let env_clone = Arc::clone(&env);
        *c1.on_upload.lock().unwrap() = Some(Box::new(move || {
            *env_clone.client.lock().unwrap() = Some(MockSessionClient::new(2, "pair-2", true));
        }));
        env.next_queue.lock().unwrap().push_back(serde_json::json!({
            "source": "claude_code",
            "day": "20261222",
            "segment": "100000_300",
            "path": "/tmp/d.json",
            "token": "tok-5"
        }));
        assert_eq!(
            send_sessions_pass(&env, &mut asked_finals, &mut settled).await,
            PassOutcome::RunAgain
        );

        // Verify exponential backoff progression (5 -> 10 -> 20 -> ...) and wake reset in worker loop.
        let c3 = MockSessionClient::new(3, "pair-3", true);
        *c3.caps.lock().unwrap() = Err(());
        let bo_env = MockSessionsEnv::new(Some(c3));
        *bo_env.status_json.lock().unwrap() = once_err_backoff();
        *bo_env.scan_json.lock().unwrap() = once_err_backoff();
        let wake = Arc::new(Notify::new());
        let task = tokio::spawn({
            let bo_env = Arc::clone(&bo_env);
            let wake = Arc::clone(&wake);
            async move { sessions_worker_loop(&bo_env, wake).await }
        });
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 1);
        // After 5 s: 2nd scan; after +5 s (t=10): still 2 (backed off to 10 s); at t=15: 3rd scan.
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 2);
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 2);
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 3);
        // Waking resets backoff back to 5 s.
        wake.notify_one();
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 4);
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert_eq!(bo_env.op_count("scan"), 5);
        task.abort();
    }

    fn once_err_backoff() -> serde_json::Value {
        serde_json::json!({
            "finals": false,
            "claude_code": { "enabled": false, "busy": false, "pending": 0, "error": true },
            "codex": { "enabled": false, "busy": false, "pending": 0, "error": false },
        })
    }

    #[test]
    fn sessions_snapshot_notifies_only_when_waiting_or_declarations_change() {
        let slot = Mutex::new(None);
        let (tx, mut rx) = tokio::sync::watch::channel(0u64);
        rx.borrow_and_update();

        let idle = ([("claude_code", 0), ("codex", 0)], vec![]);
        assert!(publish_sessions_snapshot(&slot, &tx, idle.clone()));
        assert!(rx.has_changed().unwrap());
        rx.borrow_and_update();

        // Identical snapshot does not tick the watch channel.
        assert!(!publish_sessions_snapshot(&slot, &tx, idle));
        assert!(!rx.has_changed().unwrap());

        // Waiting count change ticks.
        let waiting = (
            [("claude_code", 2), ("codex", 0)],
            vec![("claude_code", "on")],
        );
        assert!(publish_sessions_snapshot(&slot, &tx, waiting));
        assert!(rx.has_changed().unwrap());
        rx.borrow_and_update();

        // Declaration flipping to needs_attention with waiting == 0 ticks.
        let refused = (
            [("claude_code", 0), ("codex", 0)],
            vec![("claude_code", "needs_attention")],
        );
        assert!(publish_sessions_snapshot(&slot, &tx, refused.clone()));
        assert!(rx.has_changed().unwrap());
        rx.borrow_and_update();

        // Repeating the same needs_attention snapshot does not tick.
        assert!(!publish_sessions_snapshot(&slot, &tx, refused));
        assert!(!rx.has_changed().unwrap());

        // Clearing needs_attention ticks again.
        let cleared = (
            [("claude_code", 0), ("codex", 0)],
            vec![("claude_code", "on")],
        );
        assert!(publish_sessions_snapshot(&slot, &tx, cleared));
        assert!(rx.has_changed().unwrap());
    }
}
