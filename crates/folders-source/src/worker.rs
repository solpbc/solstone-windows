// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Background worker and handle for the folder source on Windows.
//! Follows the shared `solstone_folder_sync::worker` shape with pairing-change
//! generation guards, immediate snapshots, and change notifications for the
//! tray and shared-sources publisher.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use screenshots_source::{QUIT_CALL_TIMEOUT, Quit, before_quit};
use solstone_folder_sync::photo_contract::{FolderPhotoConfigureRequest, WantedNonCopyStatus};
use solstone_folder_sync::photo_sync::{
    PhotoEdge, PhotoIoCounters, PhotoMetadataProbeResult, WantedPreparationOutcome,
};
use solstone_folder_sync::worker::{
    self as folder_worker, Capability, CapabilityCache, CheckSchedule, Event, Wake,
};
use source_counters::SharedCounters;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::engine::{
    CLOUD_RELEASE_MAX_PER_PASS, DeliveryOutcome, Engine, ExistingFiles, OverlapContext,
    record_photo_cloud_hydrated_sidecar, walk_existing_files_for_opt_in_with_options,
};
use crate::platform::{FolderPlatform, OnCloudHydrated, PlatformPhotoEdge};
use crate::types::{
    CloudDownloadPauseReason, CloudReleaseOutcome, FacetOption, FacetsAvailability,
    FolderActionRequest, FolderDeclaration, FolderMode, FoldersDocument, PathCheckResult,
};
use crate::wire::{FolderTransport, PhotoRouteOutcome, PhotoUploadOutcome};

const LOOK_EVERY: Duration = Duration::from_secs(5);
const IDLE_WAIT: Duration = Duration::from_secs(3600);
const CAPABILITY_RETRY: Duration = Duration::from_secs(60);
const CLOUD_RELEASE_PASS_BUDGET: Duration = Duration::from_secs(10);

/// Callback returning whether whole-computer capture pause is currently active.
pub type Paused = Arc<dyn Fn() -> bool + Send + Sync>;

/// Callback returning the current Obsidian vault & screenshots paths for
/// overlap detection.
pub type OverlapProvider = Arc<dyn Fn() -> OverlapContext + Send + Sync>;

enum Command {
    CheckPath {
        path: String,
        reply: oneshot::Sender<PathCheckResult>,
    },
    Action {
        req: FolderActionRequest,
        reply: oneshot::Sender<FoldersDocument>,
    },
}

#[derive(Clone, Default)]
struct Published {
    doc: FoldersDocument,
    declarations: Vec<FolderDeclaration>,
    sealed_waiting: u64,
    holds_back: bool,
    has_refused: bool,
}

/// Handle to the running folder source worker. Default is an unavailable handle.
#[derive(Clone, Default)]
pub struct FoldersHandle {
    inner: Option<Arc<HandleInner>>,
}

struct HandleInner {
    /// Gone once the app is quitting.
    commands: Mutex<Option<mpsc::Sender<Command>>>,
    /// When calls to the journal are cut short, once the app is quitting.
    quit: watch::Sender<Option<Instant>>,
    published: Arc<Mutex<Published>>,
    changes: watch::Receiver<u64>,
    generation: Arc<AtomicU64>,
    wake: Arc<Wake>,
    stop_cloud: Arc<AtomicBool>,
    photo_counters: Arc<PhotoIoCounters>,
}

impl HandleInner {
    /// Hand the worker a command. `false` once the app is quitting.
    async fn send(&self, command: Command) -> bool {
        let commands = self
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        match commands {
            Some(commands) => commands.send(command).await.is_ok(),
            None => false,
        }
    }
}

impl FoldersHandle {
    #[must_use]
    pub fn photo_counters(&self) -> Option<Arc<PhotoIoCounters>> {
        self.inner
            .as_ref()
            .map(|inner| Arc::clone(&inner.photo_counters))
    }

    #[must_use]
    pub fn document(&self) -> FoldersDocument {
        let Some(ref inner) = self.inner else {
            return FoldersDocument {
                v: 1,
                ..FoldersDocument::default()
            };
        };
        inner
            .published
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .doc
            .clone()
    }

    /// Current per-folder declarations (`needs_attention` -> `paused` -> `on`)
    /// for `PUT /app/network/api/clients/self/sources`.
    #[must_use]
    pub fn declared_folders(&self) -> Vec<FolderDeclaration> {
        let Some(ref inner) = self.inner else {
            return Vec::new();
        };
        inner
            .published
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .declarations
            .clone()
    }

    /// Whether any configured folder currently needs attention.
    #[must_use]
    pub fn needs_attention(&self) -> bool {
        self.document()
            .folders
            .iter()
            .any(|f| f.attention.is_some())
    }

    /// Whether any configured folder is currently active (`On`) or paused.
    #[must_use]
    pub fn any_active(&self) -> bool {
        self.document()
            .folders
            .iter()
            .any(|f| matches!(f.mode, FolderMode::On | FolderMode::Paused))
    }

    /// Count of sealed closed-window folder events and eligible folder photos
    /// genuinely queued to sync.
    #[must_use]
    pub fn sealed_waiting(&self) -> u64 {
        let Some(ref inner) = self.inner else {
            return 0;
        };
        inner
            .published
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .sealed_waiting
    }

    /// Something is kept here that [`Self::sealed_waiting`] leaves out.
    #[must_use]
    pub fn holds_back(&self) -> bool {
        self.inner.as_ref().is_some_and(|inner| {
            inner
                .published
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .holds_back
        })
    }

    /// Any active folder holds a refused file or unreadable entry.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        self.inner.as_ref().is_some_and(|inner| {
            inner
                .published
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .has_refused
        })
    }

    /// Monotonic revision counter that ticks whenever the snapshot or
    /// declarations change (for tray refresh and `shared_sources::observe`).
    #[must_use]
    pub fn state_changes(&self) -> watch::Receiver<u64> {
        self.inner
            .as_ref()
            .map_or_else(|| watch::channel(0).1, |inner| inner.changes.clone())
    }

    pub async fn check_path(&self, path: String) -> PathCheckResult {
        let Some(ref inner) = self.inner else {
            return PathCheckResult::Refused { path };
        };
        let (tx, rx) = oneshot::channel();
        let command = Command::CheckPath {
            path: path.clone(),
            reply: tx,
        };
        if !inner.send(command).await {
            return PathCheckResult::Refused { path };
        }
        rx.await.unwrap_or(PathCheckResult::Refused { path })
    }

    pub async fn action(&self, req: FolderActionRequest) -> FoldersDocument {
        let Some(ref inner) = self.inner else {
            return self.document();
        };
        // Yield any in-progress look or cloud download batch so owner actions feel immediate.
        inner.stop_cloud.store(true, Ordering::Release);
        let (tx, rx) = oneshot::channel();
        if !inner.send(Command::Action { req, reply: tx }).await {
            return self.document();
        }
        rx.await.unwrap_or_else(|_| self.document())
    }

    /// The owner confirmed a newly paired journal: restart first setup on
    /// active/paused folders and ignore any in-flight delivery reply.
    pub fn restart_setup(&self) {
        let Some(ref inner) = self.inner else {
            return;
        };
        inner.stop_cloud.store(true, Ordering::Release);
        inner.generation.fetch_add(1, Ordering::AcqRel);
        inner.wake.restart();
    }

    /// The app is quitting: save the last choices, which waits a few seconds at most.
    pub async fn shutdown(&self) {
        let Some(ref inner) = self.inner else {
            return;
        };
        // The worker does what is already asked for, then stops.
        inner
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        inner
            .quit
            .send_replace(Some(Instant::now() + QUIT_CALL_TIMEOUT));
        inner.stop_cloud.store(true, Ordering::Release);
        screenshots_source::stopped(inner.changes.clone()).await;
    }

    /// Nudge the worker immediately (e.g. when whole-computer pause toggles).
    pub fn wake(&self) {
        if let Some(ref inner) = self.inner {
            inner.wake.nudge();
        }
    }

    /// Cooperatively stop any in-progress look or cloud download batch (e.g. system sleep).
    pub fn cancel_cloud_downloads(&self) {
        if let Some(ref inner) = self.inner {
            inner.stop_cloud.store(true, Ordering::Release);
            inner.wake.nudge();
        }
    }
}

pub(crate) fn spawn_worker<T: FolderTransport>(
    state_dir: PathBuf,
    platform: Arc<dyn FolderPlatform>,
    transport: Arc<T>,
    paused: Paused,
    overlap_provider: OverlapProvider,
    counters: Option<SharedCounters>,
) -> (
    FoldersHandle,
    impl std::future::Future<Output = ()> + Send + 'static,
) {
    let initial = Published {
        doc: FoldersDocument {
            v: 1,
            paired: transport.is_paired(),
            offline: transport.is_offline(),
            ..FoldersDocument::default()
        },
        declarations: Vec::new(),
        sealed_waiting: 0,
        holds_back: false,
        has_refused: false,
    };
    let published = Arc::new(Mutex::new(initial));
    let (cmd_tx, cmd_rx) = mpsc::channel(32);
    let (changes_tx, changes_rx) = watch::channel(0u64);
    let (quit_tx, quit) = watch::channel(None);
    let generation = Arc::new(AtomicU64::new(0));
    let wake = Arc::new(Wake::default());
    let stop_cloud = Arc::new(AtomicBool::new(false));
    let photo_counters = Arc::new(PhotoIoCounters::default());

    let handle = FoldersHandle {
        inner: Some(Arc::new(HandleInner {
            commands: Mutex::new(Some(cmd_tx)),
            quit: quit_tx,
            published: Arc::clone(&published),
            changes: changes_rx,
            generation: Arc::clone(&generation),
            wake: Arc::clone(&wake),
            stop_cloud: Arc::clone(&stop_cloud),
            photo_counters: Arc::clone(&photo_counters),
        })),
    };

    let fut = async move {
        let release_platform = Arc::clone(&platform);
        let state_dir_for_loop = state_dir.clone();
        let counters_for_engine = Arc::clone(&photo_counters);
        let opened = tokio::task::spawn_blocking(move || {
            let mut engine = Engine::open_with_counters(state_dir, platform, counters_for_engine);
            if let Some(c) = counters {
                engine.set_intake_hook(Arc::new(move |ids, at_secs| {
                    let _ = c.add_folder_items(ids, at_secs);
                }));
            }
            engine
        })
        .await;
        let Ok(engine) = opened else {
            tracing::warn!(target: "folders", "folder source failed to open");
            return;
        };
        run_loop(
            engine,
            state_dir_for_loop,
            release_platform,
            photo_counters,
            transport,
            published,
            changes_tx,
            cmd_rx,
            quit,
            generation,
            wake,
            stop_cloud,
            paused,
            overlap_provider,
        )
        .await;
    };

    (handle, fut)
}

#[allow(clippy::too_many_arguments)]
async fn run_loop<T: FolderTransport>(
    engine: Engine,
    state_dir: PathBuf,
    platform: Arc<dyn FolderPlatform>,
    photo_counters: Arc<PhotoIoCounters>,
    transport: Arc<T>,
    published: Arc<Mutex<Published>>,
    changes_tx: watch::Sender<u64>,
    mut commands: mpsc::Receiver<Command>,
    quit: Quit,
    generation: Arc<AtomicU64>,
    wake: Arc<Wake>,
    stop_cloud: Arc<AtomicBool>,
    paused: Paused,
    overlap_provider: OverlapProvider,
) {
    let mut state = Some(engine);
    let mut cap_cache = CapabilityCache::default();
    let mut photo_cap: Option<(Capability, Instant)> = None;
    let mut schedule = CheckSchedule::default();
    let mut facets: Vec<FacetOption> = Vec::new();
    let mut facets_state = FacetsAvailability::Unpaired;
    let mut supported_check = CheckSchedule::default();
    let mut rev: u64 = 0;

    // Publish initial disk state immediately before first network check.
    let computer_paused = paused();
    let _ = publish_snapshot(
        &mut state,
        &published,
        &changes_tx,
        &mut rev,
        &facets,
        facets_state,
        computer_paused,
        &*transport,
        cap_cache.listed(),
    )
    .await;
    // If paired on boot with zero active folders, hydrate journal capabilities
    // once so `journal_lists` / `journal_lists_folder_photos` are honest before
    // parking at IDLE_WAIT (no filesystem scans or repeated polls).
    if transport.is_paired() && !state.as_ref().is_some_and(|eng| eng.has_active_work(true)) {
        let _ = hydrate_journal_metadata(
            &mut state,
            &transport,
            &generation,
            &quit,
            &mut cap_cache,
            &mut photo_cap,
            &mut supported_check,
        )
        .await;
        let computer_paused = paused();
        let _ = publish_snapshot(
            &mut state,
            &published,
            &changes_tx,
            &mut rev,
            &facets,
            facets_state,
            computer_paused,
            &*transport,
            cap_cache.listed(),
        )
        .await;
    }
    let mut last_idle_net = (transport.is_paired(), transport.is_offline());
    let mut asked_last: Option<Command> = None;

    loop {
        let mut restarted = false;
        let mut did_retry = false;
        if wake.take_restart() {
            restarted = true;
            cap_cache.clear();
            photo_cap = None;
            supported_check.defer(Duration::ZERO);
            facets.clear();
            facets_state = if transport.is_paired() {
                FacetsAvailability::Offline
            } else {
                FacetsAvailability::Unpaired
            };
            let _ = folder_worker::with_state(&mut state, |eng| {
                eng.set_journal_lists_folder_photos(None);
                eng.restart_setup();
            })
            .await;
        }
        if commands.is_closed() {
            break;
        }

        // Whatever is off, what couldn't be saved or read is tried again.
        if schedule.due() && state.as_ref().is_some_and(Engine::owes_a_retry) {
            let is_back = folder_worker::with_state(&mut state, |eng| {
                eng.save_what_is_owed();
                eng.read_list_again()
            })
            .await;
            if matches!(is_back, Ok(Some(true))) {
                cap_cache.clear();
                photo_cap = None;
                supported_check.defer(Duration::ZERO);
            }
            did_retry = true;
        }

        let paired_now = transport.is_paired();
        let can_drain_photo_turn_offs =
            paired_now && !matches!(photo_cap, Some((Capability::NotListed, _)));
        let active_work = state
            .as_ref()
            .is_some_and(|eng| eng.has_active_work(can_drain_photo_turn_offs));

        if active_work {
            if schedule.due() {
                let (listed, photo_listed) = hydrate_journal_metadata(
                    &mut state,
                    &transport,
                    &generation,
                    &quit,
                    &mut cap_cache,
                    &mut photo_cap,
                    &mut supported_check,
                )
                .await;
                let paused_now = paused();
                let offline_now = transport.is_offline();
                let has_pending_cmd = !commands.is_empty();
                let allow_cloud_fetch = !paused_now && listed && !offline_now && !has_pending_cmd;
                let extra_pause = if offline_now {
                    CloudDownloadPauseReason::Offline
                } else {
                    CloudDownloadPauseReason::None
                };
                if !has_pending_cmd && !commands.is_closed() {
                    stop_cloud.store(false, Ordering::Release);
                }
                let stop_flag = Arc::clone(&stop_cloud);
                let _ = folder_worker::with_state(&mut state, move |eng| {
                    eng.scan_all_with_options(allow_cloud_fetch, extra_pause, Some(&stop_flag));
                })
                .await;
                let interrupted_probes = drain_pending_photo_probes(
                    &mut state,
                    &platform,
                    &photo_counters,
                    &stop_cloud,
                    &wake,
                    &commands,
                )
                .await;
                drain_due_cloud_releases(&mut state, &platform, &stop_cloud, &commands).await;
                // Keep looking locally, but don't send a chat as a note before
                // this journal has told us which files can be chats.
                if listed
                    && state
                        .as_ref()
                        .is_some_and(|e| e.supported_list().from_journal)
                {
                    // Offer queued owner actions a turn between uploads, including commands
                    // arriving while the previous receipt is being published.
                    while !wake.restart_pending() && !commands.is_closed() && commands.is_empty() {
                        let paused_now = paused();
                        let gen_before = generation.load(Ordering::Acquire);
                        let next = folder_worker::with_state(&mut state, move |eng| {
                            eng.next_delivery(paused_now)
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let Some(delivery) = next else {
                            break;
                        };
                        if generation.load(Ordering::Acquire) != gen_before
                            || paused()
                            || !commands.is_empty()
                            || commands.is_closed()
                        {
                            break;
                        }
                        let send = folder_worker::deliver(&*transport, &delivery, None);
                        let Some(reply) = before_quit(&quit, send).await else {
                            break;
                        };
                        // Discard late outcome if pairing restarted while upload was in flight.
                        if generation.load(Ordering::Acquire) != gen_before {
                            break;
                        }
                        let outcome = reply.flatten().unwrap_or(DeliveryOutcome::Hold);
                        let held = matches!(outcome, DeliveryOutcome::Hold);
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            eng.record_outcome(&delivery, outcome);
                        })
                        .await;
                        if held {
                            break;
                        }
                        drain_due_cloud_releases(&mut state, &platform, &stop_cloud, &commands)
                            .await;
                        let _ = publish_snapshot(
                            &mut state,
                            &published,
                            &changes_tx,
                            &mut rev,
                            &facets,
                            facets_state,
                            paused_now,
                            &*transport,
                            cap_cache.listed(),
                        )
                        .await;
                    }
                }
                if photo_listed
                    && !wake.restart_pending()
                    && !commands.is_closed()
                    && commands.is_empty()
                {
                    sync_folder_photos(
                        &mut state,
                        &state_dir,
                        &platform,
                        &photo_counters,
                        &transport,
                        &published,
                        &changes_tx,
                        &mut rev,
                        &facets,
                        facets_state,
                        &generation,
                        &wake,
                        &stop_cloud,
                        &commands,
                        &quit,
                        &paused,
                        cap_cache.listed(),
                        &mut photo_cap,
                    )
                    .await;
                }
                if interrupted_probes {
                    schedule.defer(Duration::ZERO);
                } else {
                    schedule.defer(LOOK_EVERY);
                }
            }

            let computer_paused = paused();
            let _ = publish_snapshot(
                &mut state,
                &published,
                &changes_tx,
                &mut rev,
                &facets,
                facets_state,
                computer_paused,
                &*transport,
                cap_cache.listed(),
            )
            .await;
            last_idle_net = (transport.is_paired(), transport.is_offline());
        } else {
            let current_net = (transport.is_paired(), transport.is_offline());
            let should_hydrate_idle =
                current_net == (true, false) && (restarted || !last_idle_net.0 || last_idle_net.1);
            if should_hydrate_idle {
                let _ = hydrate_journal_metadata(
                    &mut state,
                    &transport,
                    &generation,
                    &quit,
                    &mut cap_cache,
                    &mut photo_cap,
                    &mut supported_check,
                )
                .await;
            }
            if did_retry {
                schedule.defer(LOOK_EVERY);
            }
            if restarted || did_retry || current_net != last_idle_net {
                let computer_paused = paused();
                let _ = publish_snapshot(
                    &mut state,
                    &published,
                    &changes_tx,
                    &mut rev,
                    &facets,
                    facets_state,
                    computer_paused,
                    &*transport,
                    cap_cache.listed(),
                )
                .await;
                last_idle_net = current_net;
            }
        }

        let still_active = state.as_ref().is_some_and(|eng| {
            let can_drain =
                transport.is_paired() && !matches!(photo_cap, Some((Capability::NotListed, _)));
            eng.has_active_work(can_drain) || eng.owes_a_retry()
        });
        let delay = if still_active {
            schedule.remaining().min(LOOK_EVERY)
        } else {
            IDLE_WAIT
        };
        match folder_worker::wait(&mut commands, &wake, delay).await {
            Event::Closed | Event::Wake => continue,
            Event::Command(command) if commands.is_closed() => {
                asked_last = Some(command);
            }
            Event::Command(Command::CheckPath { path, reply }) => {
                let ctx = overlap_provider();
                let p = PathBuf::from(path);
                let result =
                    folder_worker::with_state(&mut state, move |eng| eng.check_path(&p, &ctx))
                        .await
                        .ok()
                        .flatten()
                        .unwrap_or(PathCheckResult::Refused {
                            path: String::new(),
                        });
                let _ = reply.send(result);
            }
            Event::Command(Command::Action { req, reply }) => {
                match req {
                    FolderActionRequest::RefreshFacets => {
                        let _ = hydrate_journal_metadata(
                            &mut state,
                            &transport,
                            &generation,
                            &quit,
                            &mut cap_cache,
                            &mut photo_cap,
                            &mut supported_check,
                        )
                        .await;
                        if let Some((st, list)) = before_quit(&quit, transport.fetch_facets()).await
                        {
                            facets_state = st;
                            facets = list;
                        }
                    }
                    FolderActionRequest::BeginSetup { path, overlap } => {
                        let _ = hydrate_journal_metadata(
                            &mut state,
                            &transport,
                            &generation,
                            &quit,
                            &mut cap_cache,
                            &mut photo_cap,
                            &mut supported_check,
                        )
                        .await;
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            let _ = eng.begin_setup(PathBuf::from(path).as_path(), overlap);
                        })
                        .await;
                        schedule.defer(Duration::ZERO);
                    }
                    FolderActionRequest::Preview { id, span } => {
                        let _ = hydrate_journal_metadata(
                            &mut state,
                            &transport,
                            &generation,
                            &quit,
                            &mut cap_cache,
                            &mut photo_cap,
                            &mut supported_check,
                        )
                        .await;
                        let id_clone = id.clone();
                        let preview = folder_worker::with_state(&mut state, move |eng| {
                            eng.preview_folder_with_items(&id_clone, span)
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        if let Some((summary, items)) = preview
                            && transport.is_paired()
                            && !items.is_empty()
                            && items.len() as u64 == summary.total_items
                            && let Some(Some(journal_est)) =
                                before_quit(&quit, transport.fetch_estimate(id.clone(), items))
                                    .await
                        {
                            let id_set = id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.set_journal_estimate(&id_set, journal_est);
                            })
                            .await;
                        }
                        if matches!(
                            facets_state,
                            FacetsAvailability::Unpaired | FacetsAvailability::Offline
                        ) && transport.is_paired()
                            && let Some((st, list)) =
                                before_quit(&quit, transport.fetch_facets()).await
                        {
                            facets_state = st;
                            facets = list;
                        }
                    }
                    FolderActionRequest::SetPhotoPath {
                        id, enabled: true, ..
                    } => {
                        let id_lookup = id.clone();
                        let root_opt = folder_worker::with_state(&mut state, move |eng| {
                            if eng.is_photo_path_opted_in(&id_lookup) {
                                None
                            } else {
                                eng.folder_path(&id_lookup)
                                    .map(|root| (root, eng.includes_software_packages(&id_lookup)))
                            }
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let listing = if let Some((root, include_sw)) = root_opt {
                            let plat = Arc::clone(&platform);
                            tokio::task::spawn_blocking(move || {
                                walk_existing_files_for_opt_in_with_options(
                                    &root, &*plat, include_sw,
                                )
                            })
                            .await
                            .unwrap_or_default()
                        } else {
                            ExistingFiles::default()
                        };
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            eng.set_photo_path_with_listing(&id, true, false, listing);
                        })
                        .await;
                        schedule.defer(Duration::ZERO);
                    }
                    other => {
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            apply_action(eng, other);
                        })
                        .await;
                        schedule.defer(Duration::ZERO);
                    }
                }
                let paused_now = paused();
                let snap = publish_snapshot(
                    &mut state,
                    &published,
                    &changes_tx,
                    &mut rev,
                    &facets,
                    facets_state,
                    paused_now,
                    &*transport,
                    cap_cache.listed(),
                )
                .await;
                last_idle_net = (transport.is_paired(), transport.is_offline());
                let _ = reply.send(snap);
            }
        }
    }

    // A choice made while a send or a look was running still counts.
    while let Some(command) = asked_last.take().or_else(|| commands.try_recv().ok()) {
        if let Command::Action { req, .. } = command {
            let _ = folder_worker::with_state(&mut state, move |eng| apply_action(eng, req)).await;
        }
    }
    let _ = folder_worker::with_state(&mut state, |eng| {
        eng.save_what_is_owed();
        eng.flush_deferred_writes();
    })
    .await;
}

/// Hydrate folder capability, photo capability, and supported-extension list
/// from the paired journal. Skips `folder_photos_capability` and
/// `fetch_supported` when the initial capability probe returned `Unknown`
/// (`cap_cache.listed().is_none()`), avoiding double offline dials. The app's own
/// offline reading can be behind an answer that just came, so it isn't asked.
async fn hydrate_journal_metadata<T: FolderTransport>(
    state: &mut Option<Engine>,
    transport: &Arc<T>,
    generation: &Arc<AtomicU64>,
    quit: &Quit,
    cap_cache: &mut CapabilityCache,
    photo_cap: &mut Option<(Capability, Instant)>,
    supported_check: &mut CheckSchedule,
) -> (bool, bool) {
    let paired = transport.is_paired();
    if !paired {
        return (false, false);
    }
    let started = generation.load(Ordering::Acquire);
    let Some(listed) = before_quit(quit, cap_cache.check(&**transport, CAPABILITY_RETRY)).await
    else {
        return (false, false);
    };
    if cap_cache.listed().is_none() {
        return (
            listed,
            matches!(photo_cap, Some((Capability::Supported, _))),
        );
    }
    let now_inst = Instant::now();
    let need_photo_cap = match photo_cap {
        Some((Capability::Supported, _)) => false,
        Some((_, until)) => now_inst >= *until,
        None => true,
    };
    if need_photo_cap {
        let gen_cap = generation.load(Ordering::Acquire);
        let Some(cap) = before_quit(quit, transport.folder_photos_capability()).await else {
            return (false, false);
        };
        if generation.load(Ordering::Acquire) == gen_cap {
            let listed_photos = match cap {
                Capability::Supported => Some(true),
                Capability::NotListed => Some(false),
                Capability::Unknown => None,
            };
            *photo_cap = Some((cap, now_inst + CAPABILITY_RETRY));
            let _ = folder_worker::with_state(state, move |eng| {
                eng.set_journal_lists_folder_photos(listed_photos);
            })
            .await;
        }
    }
    let photo_listed = matches!(photo_cap, Some((Capability::Supported, _)));
    if listed && supported_check.due() {
        if let Some(mut sup) = before_quit(quit, transport.fetch_supported())
            .await
            .flatten()
            && before_quit(quit, transport.pairing_unchanged()).await == Some(true)
            && generation.load(Ordering::Acquire) == started
        {
            sup.from_journal = true;
            let _ = folder_worker::with_state(state, move |eng| {
                eng.set_supported_list(sup);
            })
            .await;
            supported_check.defer(Duration::from_secs(300));
        } else {
            supported_check.defer(CAPABILITY_RETRY);
        }
    }
    (listed, photo_listed)
}

#[cfg(test)]
pub(crate) async fn drain_for_test(state: &mut Option<Engine>) {
    let (_tx, rx) = mpsc::channel(1);
    let platform = state.as_ref().unwrap().platform().clone();
    drain_due_cloud_releases(state, &platform, &Arc::new(AtomicBool::new(false)), &rx).await;
}

/// Execute due cloud-file releases OFF the engine lock, bounded by item count
/// and wall-clock budget, yielding immediately if an owner command arrives or
/// cloud work is cooperatively stopped.
async fn drain_due_cloud_releases(
    state: &mut Option<Engine>,
    platform: &Arc<dyn FolderPlatform>,
    stop_cloud: &Arc<AtomicBool>,
    commands: &mpsc::Receiver<Command>,
) {
    let started = Instant::now();
    let mut allow_photos = true;
    for _ in 0..CLOUD_RELEASE_MAX_PER_PASS {
        if started.elapsed() >= CLOUD_RELEASE_PASS_BUDGET
            || stop_cloud.load(Ordering::Acquire)
            || commands.is_closed()
            || !commands.is_empty()
        {
            break;
        }
        let next = folder_worker::with_state(state, move |eng| {
            let job = eng.due_cloud_releases(1, allow_photos).pop()?;
            Some((eng.claim_cloud_release(&job), job))
        })
        .await
        .ok()
        .flatten()
        .flatten();
        let Some((claimed, job)) = next else {
            break;
        };
        if !claimed {
            // All photo claims need the same ledger. Continue ordinary work this pass.
            allow_photos = false;
            continue;
        }
        let plat = Arc::clone(platform);
        let attempt = job.clone();
        let outcome = tokio::task::spawn_blocking(move || plat.release_cloud_job(&attempt))
            .await
            .unwrap_or(if job.photo_inode.is_some() {
                CloudReleaseOutcome::KeepLocal
            } else {
                CloudReleaseOutcome::Busy
            });
        let _ = folder_worker::with_state(state, move |eng| {
            eng.finish_cloud_release(&job, outcome);
        })
        .await;
    }
}

fn apply_action(engine: &mut Engine, req: FolderActionRequest) {
    match req {
        FolderActionRequest::BeginSetup { path, overlap } => {
            let _ = engine.begin_setup(PathBuf::from(path).as_path(), overlap);
        }
        FolderActionRequest::Repoint { id, path } => {
            let _ = engine.repoint_folder(&id, PathBuf::from(path).as_path());
        }
        FolderActionRequest::SetKinds { id, kinds } => {
            engine.set_kinds(&id, kinds);
        }
        FolderActionRequest::SetFacet { id, facet } => {
            engine.set_facet(&id, facet);
        }
        FolderActionRequest::SetDownloadsFromCloud { id, enabled } => {
            engine.set_downloads_from_cloud(&id, enabled);
        }
        FolderActionRequest::SetIncludeSoftwarePackages { id, enabled } => {
            engine.set_include_software_packages(&id, enabled);
        }
        FolderActionRequest::Confirm { id, span } => {
            let _ = engine.confirm_folder(&id, span);
        }
        FolderActionRequest::Pause { id } => {
            engine.pause_folder(&id);
        }
        FolderActionRequest::Resume { id } => {
            engine.resume_folder(&id);
        }
        FolderActionRequest::TurnOff { id } => {
            engine.turn_off_folder(&id);
        }
        FolderActionRequest::TurnOn { id } => {
            engine.turn_on_folder(&id);
        }
        FolderActionRequest::Remove { id } => {
            engine.remove_folder(&id);
        }
        FolderActionRequest::Retry { id } => {
            engine.clear_photo_retry_backoff(&id);
            engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        }
        FolderActionRequest::SetPhotoPath {
            id,
            enabled,
            include_history,
        } => {
            engine.set_photo_path(&id, enabled, include_history);
        }
        FolderActionRequest::SetPhotoInterpretation { id, interpretation } => {
            engine.set_photo_interpretation(&id, interpretation);
        }
        FolderActionRequest::SetKeepOriginals { id, enabled } => {
            engine.set_keep_originals(&id, enabled);
        }
        FolderActionRequest::ScanOlderPhotoHistory { id } => {
            engine.scan_older_photo_history(&id);
        }
        FolderActionRequest::Preview { .. } | FolderActionRequest::RefreshFacets => {}
    }
}

/// Execute bounded local photo header probes OFF the engine lock, yielding
/// immediately if an owner command arrives or cloud/worker cancellation fires.
/// Returns `true` if any plan yielded early so the caller re-arms promptly.
async fn drain_pending_photo_probes(
    state: &mut Option<Engine>,
    platform: &Arc<dyn FolderPlatform>,
    photo_counters: &Arc<PhotoIoCounters>,
    stop_cloud: &Arc<AtomicBool>,
    wake: &Arc<Wake>,
    commands: &mpsc::Receiver<Command>,
) -> bool {
    let plans = folder_worker::with_state(state, |eng| eng.take_pending_photo_probes())
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut interrupted = false;
    for plan in plans {
        if wake.restart_pending() || commands.is_closed() || !commands.is_empty() {
            interrupted = true;
            break;
        }
        if plan.probes.is_empty() {
            let _ = folder_worker::with_state(state, move |eng| {
                eng.apply_photo_probe_results(plan, Vec::new());
            })
            .await;
            continue;
        }
        let plat = Arc::clone(platform);
        let counters = Arc::clone(photo_counters);
        let stop_flag = Arc::clone(stop_cloud);
        let root = plan.root.clone();
        let probes = plan.probes.clone();
        let expected_len = probes.len();
        let results = tokio::task::spawn_blocking(move || {
            let edge = PlatformPhotoEdge::new(plat, counters, None);
            let mut out = Vec::with_capacity(probes.len());
            for req in probes {
                if stop_flag.load(Ordering::Acquire) {
                    break;
                }
                let outcome = edge.inspect_metadata(
                    &root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    false,
                );
                out.push(PhotoMetadataProbeResult {
                    request: req,
                    outcome,
                });
            }
            out
        })
        .await
        .unwrap_or_default();
        if results.len() < expected_len {
            interrupted = true;
        }
        let _ = folder_worker::with_state(state, move |eng| {
            eng.apply_photo_probe_results(plan, results);
        })
        .await;
    }
    interrupted
}

#[allow(clippy::too_many_arguments)]
async fn sync_folder_photos<T: FolderTransport>(
    state: &mut Option<Engine>,
    state_dir: &Path,
    platform: &Arc<dyn FolderPlatform>,
    photo_counters: &Arc<PhotoIoCounters>,
    transport: &Arc<T>,
    published: &Arc<Mutex<Published>>,
    changes_tx: &watch::Sender<u64>,
    rev: &mut u64,
    facets: &[FacetOption],
    facets_state: FacetsAvailability,
    generation: &Arc<AtomicU64>,
    wake: &Arc<Wake>,
    stop_cloud: &Arc<AtomicBool>,
    commands: &mpsc::Receiver<Command>,
    quit: &Quit,
    paused: &Paused,
    folder_listed: Option<bool>,
    photo_cap: &mut Option<(Capability, Instant)>,
) {
    let disable_feature = |photo_cap: &mut Option<(Capability, Instant)>| {
        *photo_cap = Some((Capability::NotListed, Instant::now() + CAPABILITY_RETRY));
    };
    let device_name = platform.device_name();

    // 1. Flush pending turn-offs strictly scoped to each turned-off/removed folder.
    let turn_offs = folder_worker::with_state(state, |eng| eng.pending_photo_turn_offs())
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    for folder_id in turn_offs {
        if wake.restart_pending() || commands.is_closed() {
            return;
        }
        let gen_before = generation.load(Ordering::Acquire);
        let req = FolderPhotoConfigureRequest {
            folder_id: folder_id.clone(),
            turn_off: true,
            ..FolderPhotoConfigureRequest::default()
        };
        let Some(res) = before_quit(quit, transport.photo_configure(req)).await else {
            return;
        };
        if generation.load(Ordering::Acquire) != gen_before {
            return;
        }
        match res {
            PhotoRouteOutcome::Ok(_)
            | PhotoRouteOutcome::Rejected {
                status: 400 | 404, ..
            } => {
                let id_done = folder_id.clone();
                let _ = folder_worker::with_state(state, move |eng| {
                    eng.mark_photo_turn_off_completed(&id_done);
                })
                .await;
            }
            PhotoRouteOutcome::Disabled => {
                disable_feature(photo_cap);
                let _ = folder_worker::with_state(state, |eng| {
                    eng.set_journal_lists_folder_photos(Some(false));
                })
                .await;
                return;
            }
            PhotoRouteOutcome::Forbidden => return,
            PhotoRouteOutcome::ScanBusy
            | PhotoRouteOutcome::ScanRestart
            | PhotoRouteOutcome::Transient
            | PhotoRouteOutcome::Rejected { .. } => {}
        }
    }

    let folder_ids = folder_worker::with_state(state, |eng| eng.photo_sync_folder_ids())
        .await
        .ok()
        .flatten()
        .unwrap_or_default();

    for folder_id in folder_ids {
        if wake.restart_pending() || !commands.is_empty() || commands.is_closed() {
            break;
        }
        let paused_now = paused();
        let dev_name = device_name.clone();

        // 2. Status report (missing/unreadable, recovery, or post-restart device_cid hydration).
        let id_st = folder_id.clone();
        let dev_st = dev_name.clone();
        let status_req = folder_worker::with_state(state, move |eng| {
            eng.next_photo_status_report(&id_st, &dev_st, paused_now)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some(req) = status_req {
            let gen_before = generation.load(Ordering::Acquire);
            let access_state = req.access_state.clone();
            let attention_code = req.attention_code.clone();
            let Some(res) = before_quit(quit, transport.photo_status(req)).await else {
                return;
            };
            if generation.load(Ordering::Acquire) != gen_before {
                return;
            }
            match res {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_ok = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_status_reported(
                            &id_ok,
                            access_state,
                            attention_code,
                            resp.status,
                        );
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanBusy | PhotoRouteOutcome::Transient => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                }
                PhotoRouteOutcome::Rejected { .. } => {
                    let id_rj = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_initial_seed_reconcile_existing(&id_rj);
                    })
                    .await;
                }
            }
        }

        // 3. Initial, 0-item bootstrap, or restart full scan.
        let id_scan = folder_id.clone();
        let dev_scan = dev_name.clone();
        let full_scan = folder_worker::with_state(state, move |eng| {
            eng.next_photo_full_scan(&id_scan, &dev_scan)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some((start_req, batches, finish_req)) = full_scan {
            let gen_before = generation.load(Ordering::Acquire);
            let mut scan_ok = true;
            let Some(start_res) = before_quit(quit, transport.photo_scan_start(start_req)).await
            else {
                return;
            };
            if generation.load(Ordering::Acquire) != gen_before {
                return;
            }
            match start_res {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_hy = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_started(&id_hy, resp.collection);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::ScanRestart
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    scan_ok = false;
                }
            }
            if scan_ok {
                for batch in batches {
                    if wake.restart_pending() || commands.is_closed() {
                        scan_ok = false;
                        break;
                    }
                    let Some(batch_res) =
                        before_quit(quit, transport.photo_scan_batch(batch)).await
                    else {
                        return;
                    };
                    if generation.load(Ordering::Acquire) != gen_before {
                        return;
                    }
                    match batch_res {
                        PhotoRouteOutcome::Ok(_) => {}
                        PhotoRouteOutcome::Disabled => {
                            disable_feature(photo_cap);
                            let _ = folder_worker::with_state(state, |eng| {
                                eng.set_journal_lists_folder_photos(Some(false));
                            })
                            .await;
                            return;
                        }
                        PhotoRouteOutcome::Forbidden => return,
                        PhotoRouteOutcome::ScanRestart => {
                            let id_rs = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_scan_restart(&id_rs);
                            })
                            .await;
                            scan_ok = false;
                            break;
                        }
                        PhotoRouteOutcome::ScanBusy
                        | PhotoRouteOutcome::Transient
                        | PhotoRouteOutcome::Rejected { .. } => {
                            let id_bo = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_retry_backoff(&id_bo);
                            })
                            .await;
                            scan_ok = false;
                            break;
                        }
                    }
                }
            }
            if scan_ok {
                let Some(finish_res) =
                    before_quit(quit, transport.photo_scan_finish(finish_req)).await
                else {
                    return;
                };
                if generation.load(Ordering::Acquire) != gen_before {
                    return;
                }
                match finish_res {
                    PhotoRouteOutcome::Ok(resp) => {
                        let id_fin = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_full_scan_completed(&id_fin, resp.status);
                        })
                        .await;
                    }
                    PhotoRouteOutcome::Disabled => {
                        disable_feature(photo_cap);
                        let _ = folder_worker::with_state(state, |eng| {
                            eng.set_journal_lists_folder_photos(Some(false));
                        })
                        .await;
                        return;
                    }
                    PhotoRouteOutcome::Forbidden => return,
                    PhotoRouteOutcome::ScanRestart => {
                        let id_rs = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_scan_restart(&id_rs);
                        })
                        .await;
                        continue;
                    }
                    PhotoRouteOutcome::ScanBusy
                    | PhotoRouteOutcome::Transient
                    | PhotoRouteOutcome::Rejected { .. } => {
                        let id_bo = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_retry_backoff(&id_bo);
                        })
                        .await;
                        continue;
                    }
                }
            } else {
                continue;
            }
        }

        // 4. Flush pending owner configuration (conditional initial_range, locally edited settings).
        let id_cfg = folder_id.clone();
        let cfg_req =
            folder_worker::with_state(state, move |eng| eng.next_photo_configure(&id_cfg))
                .await
                .ok()
                .flatten()
                .flatten();
        if let Some(req) = cfg_req {
            let gen_before = generation.load(Ordering::Acquire);
            let Some(res) = before_quit(quit, transport.photo_configure(req.clone())).await else {
                return;
            };
            if generation.load(Ordering::Acquire) != gen_before {
                return;
            }
            match res {
                PhotoRouteOutcome::Ok(status) => {
                    let id_ok = folder_id.clone();
                    let sent = req;
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_configure_applied(&id_ok, &sent, status);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
            }
        }

        // 5. Push chunked incremental changes (arrivals, renames, edits, removals).
        let id_chg = folder_id.clone();
        let changes = folder_worker::with_state(state, move |eng| eng.next_photo_changes(&id_chg))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut changes_ok = true;
        for chg in changes {
            if wake.restart_pending() || commands.is_closed() {
                changes_ok = false;
                break;
            }
            let gen_before = generation.load(Ordering::Acquire);
            let Some(res) = before_quit(quit, transport.photo_scan_changes(chg.clone())).await
            else {
                return;
            };
            if generation.load(Ordering::Acquire) != gen_before {
                return;
            }
            match res {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_ok = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_changes_applied(&id_ok, &chg, resp.status);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    changes_ok = false;
                    break;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    changes_ok = false;
                    break;
                }
            }
        }
        if !changes_ok {
            continue;
        }

        // 6. Poll leased wanted items when active and unpaused.
        if wake.restart_pending() || !commands.is_empty() || commands.is_closed() {
            break;
        }
        let paused_for_wanted = paused();
        let id_poll = folder_id.clone();
        let should_poll = folder_worker::with_state(state, move |eng| {
            eng.can_poll_photo_wanted(&id_poll, paused_for_wanted)
        })
        .await
        .ok()
        .flatten()
        .unwrap_or(false);
        if should_poll {
            let gen_before = generation.load(Ordering::Acquire);
            let Some(res) = before_quit(quit, transport.photo_wanted(folder_id.clone(), 20)).await
            else {
                return;
            };
            if generation.load(Ordering::Acquire) != gen_before {
                return;
            }
            match res {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_w = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.record_photo_wanted(
                            &id_w,
                            resp.collection,
                            resp.selection_revision,
                            resp.paused,
                            resp.range,
                            resp.wanted,
                        );
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
            }
        }

        // 7. Prepare and deliver leased wanted items outside Engine lock.
        if wake.restart_pending() || !commands.is_empty() || commands.is_closed() {
            break;
        }
        let paused_for_prep = paused();
        let allow_remote_globally = !paused_for_prep
            && !transport.is_offline()
            && !stop_cloud.load(Ordering::Acquire)
            && platform.cloud_download_pause_reason() == CloudDownloadPauseReason::None;
        let id_prep = folder_id.clone();
        let prep_ctx = folder_worker::with_state(state, move |eng| {
            eng.photo_wanted_prep_context(&id_prep, paused_for_prep, allow_remote_globally)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some(batch) = prep_ctx {
            let crate::engine::WantedPrepBatch {
                root,
                allow_remote,
                folder_healthy,
                items,
            } = batch;
            for (item, mut ps_prep) in items {
                if wake.restart_pending()
                    || paused()
                    || !commands.is_empty()
                    || commands.is_closed()
                {
                    break;
                }
                let gen_before = generation.load(Ordering::Acquire);
                let plat = Arc::clone(platform);
                let counters = Arc::clone(photo_counters);
                let sd_sidecar = state_dir.to_path_buf();
                let fid_sidecar = folder_id.clone();
                // Never append to a generation already committed but still awaiting unlink.
                let retired = state.as_ref().is_some_and(|eng| {
                    eng.folders()
                        .iter()
                        .any(|f| f.id == folder_id && f.absorbed_photo_downloads.is_some())
                });
                let on_hydrated: OnCloudHydrated = Arc::new(move |root, rel_path, stamp| {
                    if !retired {
                        record_photo_cloud_hydrated_sidecar(
                            &sd_sidecar,
                            &fid_sidecar,
                            root,
                            rel_path,
                            stamp,
                        );
                    }
                });
                let root_prep = root.clone();
                let item_prep = item.clone();
                let prepare = tokio::task::spawn_blocking(move || {
                    let edge = PlatformPhotoEdge::new(plat, counters, Some(on_hydrated));
                    ps_prep.prepare_wanted_upload(
                        &edge,
                        &root_prep,
                        &item_prep,
                        allow_remote,
                        folder_healthy,
                    )
                });
                // Quitting doesn't wait for a photo to download. One that still finishes is
                // recorded beside the list, for the next start.
                let Some(prepared) = before_quit(quit, prepare).await else {
                    return;
                };
                let prepared = prepared.ok();

                // Always absorb any crash-safe selected-photo Cloud Files hydration
                // sidecar into `pending_cloud_releases`, regardless of whether prep
                // produced Upload, NonCopy, or HoldOffline.
                let id_abs = folder_id.clone();
                let _ = folder_worker::with_state(state, move |eng| {
                    eng.absorb_photo_cloud_requested_sidecar(&id_abs);
                })
                .await;

                if generation.load(Ordering::Acquire) != gen_before || wake.restart_pending() {
                    return;
                }
                // Recheck whole-computer pause and queued owner actions (Pause, TurnOff,
                // SetPhotoPath(false), SetKinds(photos=false), Remove) that arrived while
                // blocking preparation was running so resuming never uploads pixels.
                if paused() || !commands.is_empty() || commands.is_closed() {
                    break;
                }
                let Some(prepared) = prepared else {
                    break;
                };
                match prepared {
                    WantedPreparationOutcome::NeedsCollectionHydration
                    | WantedPreparationOutcome::HoldOffline => {
                        break;
                    }
                    WantedPreparationOutcome::Upload {
                        filename,
                        bytes,
                        meta_photo,
                        captured_at,
                    } => {
                        let submitted = meta_photo.clone();
                        let upload = transport.upload_collection_photo(
                            filename,
                            bytes,
                            meta_photo,
                            captured_at,
                        );
                        let Some(upload_res) = before_quit(quit, upload).await else {
                            return;
                        };
                        if generation.load(Ordering::Acquire) != gen_before {
                            return;
                        }
                        match upload_res {
                            PhotoUploadOutcome::Receipt(ack) => {
                                let id_rcpt = folder_id.clone();
                                let released = folder_worker::with_state(state, move |eng| {
                                    eng.apply_photo_receipt_ack(&id_rcpt, &submitted, &ack)
                                })
                                .await
                                .ok()
                                .flatten()
                                .unwrap_or(false);
                                if !released {
                                    break;
                                }
                                drain_due_cloud_releases(state, platform, stop_cloud, commands)
                                    .await;
                                let paused_snap = paused();
                                let _ = publish_snapshot(
                                    state,
                                    published,
                                    changes_tx,
                                    rev,
                                    facets,
                                    facets_state,
                                    paused_snap,
                                    &**transport,
                                    folder_listed,
                                )
                                .await;
                            }
                            PhotoUploadOutcome::NotWanted { .. } => {
                                let id_nw = folder_id.clone();
                                let cand_id = item.candidate_id.clone();
                                let wrev = item.wanted_revision.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.release_photo_wanted_not_wanted(&id_nw, &cand_id, &wrev);
                                })
                                .await;
                                drain_due_cloud_releases(state, platform, stop_cloud, commands)
                                    .await;
                            }
                            PhotoUploadOutcome::Hold { .. }
                            | PhotoUploadOutcome::StaleCapability => {
                                break;
                            }
                            PhotoUploadOutcome::Attention { .. } => {
                                let id_bo = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_retry_backoff(&id_bo);
                                })
                                .await;
                                break;
                            }
                            PhotoUploadOutcome::Forbidden => return,
                        }
                    }
                    WantedPreparationOutcome::NonCopy(report) => {
                        let rep_status = report.status;
                        if rep_status == WantedNonCopyStatus::RevisionChanged {
                            let id_rc = folder_id.clone();
                            let cid = report.candidate_id.clone();
                            let cur_rev = report.current_revision.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_revision_changed(&id_rc, &cid, cur_rev.as_deref());
                            })
                            .await;
                        }
                        let cid = report.candidate_id.clone();
                        let wrev = report.wanted_revision.clone();
                        let Some(nc_res) =
                            before_quit(quit, transport.photo_non_copy(report)).await
                        else {
                            return;
                        };
                        if generation.load(Ordering::Acquire) != gen_before {
                            return;
                        }
                        match nc_res {
                            PhotoRouteOutcome::Ok(_) => {
                                let id_nc = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.release_photo_wanted_after_non_copy(
                                        &id_nc, &cid, &wrev, rep_status,
                                    );
                                })
                                .await;
                                drain_due_cloud_releases(state, platform, stop_cloud, commands)
                                    .await;
                            }
                            PhotoRouteOutcome::Disabled => {
                                disable_feature(photo_cap);
                                let _ = folder_worker::with_state(state, |eng| {
                                    eng.set_journal_lists_folder_photos(Some(false));
                                })
                                .await;
                                return;
                            }
                            PhotoRouteOutcome::Forbidden => return,
                            PhotoRouteOutcome::ScanRestart => {
                                let id_rs = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_scan_restart(&id_rs);
                                })
                                .await;
                                break;
                            }
                            PhotoRouteOutcome::ScanBusy
                            | PhotoRouteOutcome::Transient
                            | PhotoRouteOutcome::Rejected { .. } => {
                                let id_bo = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_retry_backoff(&id_bo);
                                })
                                .await;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // 8. Immediate trailing status refresh when wanted-poll drift or landed
        //    receipts invalidated the cached PhotoCollectionStatus.
        if !wake.restart_pending() && !commands.is_closed() && commands.is_empty() {
            let id_ref = folder_id.clone();
            let needs_refresh = folder_worker::with_state(state, move |eng| {
                eng.needs_immediate_photo_status_refresh(&id_ref)
            })
            .await
            .ok()
            .flatten()
            .unwrap_or(false);
            if needs_refresh {
                let paused_now = paused();
                let id_st = folder_id.clone();
                let dev_st = dev_name.clone();
                let status_req = folder_worker::with_state(state, move |eng| {
                    eng.next_photo_status_report(&id_st, &dev_st, paused_now)
                })
                .await
                .ok()
                .flatten()
                .flatten();
                if let Some(req) = status_req {
                    let gen_before = generation.load(Ordering::Acquire);
                    let access_state = req.access_state.clone();
                    let attention_code = req.attention_code.clone();
                    let Some(res) = before_quit(quit, transport.photo_status(req)).await else {
                        return;
                    };
                    if generation.load(Ordering::Acquire) != gen_before {
                        return;
                    }
                    match res {
                        PhotoRouteOutcome::Ok(resp) => {
                            let id_ok = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_status_reported(
                                    &id_ok,
                                    access_state,
                                    attention_code,
                                    resp.status,
                                );
                            })
                            .await;
                        }
                        PhotoRouteOutcome::Disabled => {
                            disable_feature(photo_cap);
                            let _ = folder_worker::with_state(state, |eng| {
                                eng.set_journal_lists_folder_photos(Some(false));
                            })
                            .await;
                            return;
                        }
                        PhotoRouteOutcome::Forbidden => return,
                        PhotoRouteOutcome::ScanRestart => {
                            let id_rs = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_scan_restart(&id_rs);
                            })
                            .await;
                        }
                        PhotoRouteOutcome::ScanBusy
                        | PhotoRouteOutcome::Transient
                        | PhotoRouteOutcome::Rejected { .. } => {}
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn publish_snapshot<T: FolderTransport>(
    state: &mut Option<Engine>,
    published: &Arc<Mutex<Published>>,
    changes_tx: &watch::Sender<u64>,
    rev: &mut u64,
    facets: &[FacetOption],
    facets_state: FacetsAvailability,
    computer_paused: bool,
    transport: &T,
    journal_lists: Option<bool>,
) -> FoldersDocument {
    let facets_owned = facets.to_vec();
    let paired = transport.is_paired();
    let offline = transport.is_offline();
    let next = folder_worker::with_state(state, move |eng| {
        let doc = eng.document(
            facets_owned,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
        );
        let declarations = eng.declared_folders(computer_paused);
        let now_ms = eng.platform().now_ms();
        let sealed_waiting = eng.sealed_waiting_count(now_ms, journal_lists);
        let holds_back = eng.holds_back(now_ms, journal_lists);
        let has_refused = eng.has_refused();
        Published {
            doc,
            declarations,
            sealed_waiting,
            holds_back,
            has_refused,
        }
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| Published {
        doc: FoldersDocument {
            v: 1,
            ..FoldersDocument::default()
        },
        declarations: Vec::new(),
        sealed_waiting: 0,
        holds_back: false,
        has_refused: false,
    });

    let changed = {
        let mut guard = published.lock().unwrap_or_else(|p| p.into_inner());
        let diff = docs_differ_meaningfully(&guard.doc, &next.doc)
            || guard.declarations != next.declarations
            || guard.sealed_waiting != next.sealed_waiting
            || guard.holds_back != next.holds_back
            || guard.has_refused != next.has_refused;
        *guard = next.clone();
        diff
    };
    if changed {
        *rev = rev.saturating_add(1);
        let _ = changes_tx.send(*rev);
    }
    next.doc
}

/// Compare two published folder documents while treating `Some(_) -> Some(_)`
/// advances of `FolderSummary::last_checked_ms` as non-notifying. Uses
/// exhaustive destructuring on both structs so adding a new field is a compile
/// error rather than a silent notification drop.
pub(crate) fn docs_differ_meaningfully(prev: &FoldersDocument, next: &FoldersDocument) -> bool {
    let FoldersDocument {
        v: p_v,
        folders: p_folders,
        facets: p_facets,
        facets_state: p_facets_state,
        computer_paused: p_computer_paused,
        paired: p_paired,
        offline: p_offline,
        journal_lists: p_journal_lists,
        journal_lists_folder_photos: p_journal_lists_folder_photos,
        choice_unsaved: p_choice_unsaved,
        add_refused: p_add_refused,
    } = prev;
    let FoldersDocument {
        v: n_v,
        folders: n_folders,
        facets: n_facets,
        facets_state: n_facets_state,
        computer_paused: n_computer_paused,
        paired: n_paired,
        offline: n_offline,
        journal_lists: n_journal_lists,
        journal_lists_folder_photos: n_journal_lists_folder_photos,
        choice_unsaved: n_choice_unsaved,
        add_refused: n_add_refused,
    } = next;

    if p_v != n_v
        || p_facets != n_facets
        || p_facets_state != n_facets_state
        || p_computer_paused != n_computer_paused
        || p_paired != n_paired
        || p_offline != n_offline
        || p_journal_lists != n_journal_lists
        || p_journal_lists_folder_photos != n_journal_lists_folder_photos
        || p_choice_unsaved != n_choice_unsaved
        || p_add_refused != n_add_refused
        || p_folders.len() != n_folders.len()
    {
        return true;
    }

    p_folders
        .iter()
        .zip(n_folders.iter())
        .any(|(a, b)| folder_summaries_differ_meaningfully(a, b))
}

fn folder_summaries_differ_meaningfully(
    prev: &crate::types::FolderSummary,
    next: &crate::types::FolderSummary,
) -> bool {
    let crate::types::FolderSummary {
        id: p_id,
        name: p_name,
        path: p_path,
        label: p_label,
        mode: p_mode,
        returning: p_returning,
        kinds: p_kinds,
        facet: p_facet,
        overlap: p_overlap,
        attention: p_attention,
        preview: p_preview,
        progress: p_progress,
        waiting: p_waiting,
        items_taken_in: p_items_taken_in,
        last_taken_in_ms: p_last_taken_in_ms,
        last_checked_ms: p_last_checked_ms,
        cant_read: p_cant_read,
        fallback_to_details: p_fallback_to_details,
        journal_lists: p_journal_lists,
        paused_by_computer: p_paused_by_computer,
        is_cloud_folder: p_is_cloud_folder,
        downloads_from_cloud: p_downloads_from_cloud,
        cloud_waiting: p_cloud_waiting,
        cloud_waiting_bytes: p_cloud_waiting_bytes,
        cloud_pause_reason: p_cloud_pause_reason,
        include_software_packages: p_include_software_packages,
        excluded_packages: p_excluded_packages,
        software_packages_rechecking: p_software_packages_rechecking,
        photo_path_opted_in: p_photo_path_opted_in,
        photo_interpretation: p_photo_interpretation,
        keep_originals: p_keep_originals,
        photo_history_opted_in: p_photo_history_opted_in,
        has_held_out_photo_history: p_has_held_out_photo_history,
        older_photo_history_scanned: p_older_photo_history_scanned,
        photo_status: p_photo_status,
    } = prev;
    let crate::types::FolderSummary {
        id: n_id,
        name: n_name,
        path: n_path,
        label: n_label,
        mode: n_mode,
        returning: n_returning,
        kinds: n_kinds,
        facet: n_facet,
        overlap: n_overlap,
        attention: n_attention,
        preview: n_preview,
        progress: n_progress,
        waiting: n_waiting,
        items_taken_in: n_items_taken_in,
        last_taken_in_ms: n_last_taken_in_ms,
        last_checked_ms: n_last_checked_ms,
        cant_read: n_cant_read,
        fallback_to_details: n_fallback_to_details,
        journal_lists: n_journal_lists,
        paused_by_computer: n_paused_by_computer,
        is_cloud_folder: n_is_cloud_folder,
        downloads_from_cloud: n_downloads_from_cloud,
        cloud_waiting: n_cloud_waiting,
        cloud_waiting_bytes: n_cloud_waiting_bytes,
        cloud_pause_reason: n_cloud_pause_reason,
        include_software_packages: n_include_software_packages,
        excluded_packages: n_excluded_packages,
        software_packages_rechecking: n_software_packages_rechecking,
        photo_path_opted_in: n_photo_path_opted_in,
        photo_interpretation: n_photo_interpretation,
        keep_originals: n_keep_originals,
        photo_history_opted_in: n_photo_history_opted_in,
        has_held_out_photo_history: n_has_held_out_photo_history,
        older_photo_history_scanned: n_older_photo_history_scanned,
        photo_status: n_photo_status,
    } = next;

    p_id != n_id
        || p_name != n_name
        || p_path != n_path
        || p_label != n_label
        || p_mode != n_mode
        || p_returning != n_returning
        || p_kinds != n_kinds
        || p_facet != n_facet
        || p_overlap != n_overlap
        || p_attention != n_attention
        || p_preview != n_preview
        || p_progress != n_progress
        || p_waiting != n_waiting
        || p_items_taken_in != n_items_taken_in
        || p_last_taken_in_ms != n_last_taken_in_ms
        || p_last_checked_ms.is_some() != n_last_checked_ms.is_some()
        || p_cant_read != n_cant_read
        || p_fallback_to_details != n_fallback_to_details
        || p_journal_lists != n_journal_lists
        || p_paused_by_computer != n_paused_by_computer
        || p_is_cloud_folder != n_is_cloud_folder
        || p_downloads_from_cloud != n_downloads_from_cloud
        || p_cloud_waiting != n_cloud_waiting
        || p_cloud_waiting_bytes != n_cloud_waiting_bytes
        || p_cloud_pause_reason != n_cloud_pause_reason
        || p_include_software_packages != n_include_software_packages
        || p_excluded_packages != n_excluded_packages
        || p_software_packages_rechecking != n_software_packages_rechecking
        || p_photo_path_opted_in != n_photo_path_opted_in
        || p_photo_interpretation != n_photo_interpretation
        || p_keep_originals != n_keep_originals
        || p_photo_history_opted_in != n_photo_history_opted_in
        || p_has_held_out_photo_history != n_has_held_out_photo_history
        || p_older_photo_history_scanned != n_older_photo_history_scanned
        || p_photo_status != n_photo_status
}
