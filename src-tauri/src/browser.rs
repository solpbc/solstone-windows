// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The browser extension's native host, wired into the app.
//!
//! [`dispatch`] runs first in `main`, before Velopack's hooks or any other
//! init: a browser's native-messaging launch either becomes the host relay
//! (an allowlisted extension, in a build with `browser-host`) or exits at once,
//! and never starts the tray app.
//!
//! In the running app, [`start`] binds the same-user pipe, writes the browsers'
//! registration for the installed copy, feeds the capture gate from pairing and
//! pause, and delivers finalized periods as the journal's `browser` source.
//! Everything here is compiled out unless the `browser-host` feature is on.
//! Owner builds enable it by default and admit only the production extension ids.

use std::process::ExitCode;

/// Handle a native-messaging launch. `None` for every other launch.
pub fn dispatch(args: &[String]) -> Option<ExitCode> {
    if !observer_model::is_native_messaging_launch(args) {
        return None;
    }
    #[cfg(feature = "browser-host")]
    {
        Some(imp::host_main(args))
    }
    #[cfg(not(feature = "browser-host"))]
    {
        // Host mode is not in this build: refuse, open nothing.
        Some(ExitCode::from(2))
    }
}

#[cfg(feature = "browser-host")]
pub use imp::*;

#[cfg(not(feature = "browser-host"))]
pub fn on_changes() -> Option<tokio::sync::watch::Receiver<u64>> {
    None
}

#[cfg(not(feature = "browser-host"))]
pub fn sealed_waiting() -> u64 {
    0
}

#[cfg(not(feature = "browser-host"))]
pub fn has_refused() -> bool {
    false
}

#[cfg(feature = "browser-host")]
mod imp {
    use std::path::PathBuf;
    use std::process::ExitCode;
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use browser_host::argv::{classify, Classified};
    use browser_host::custody::{OutboxEntry, Policy, Removal, Store};
    use browser_host::hub::{BrowserStatus, Gates, Hub, HubConfig, Pairing};
    use browser_host::relay::{self, RelayEnd};
    use browser_host::upload::{deliver_pending, Journal, PassSummary, RetryDelay, UploadOutcome};
    use observer_model::{AppPhase, LocalOffset, PairingPhase, PauseReason};
    use pl_transport_win::source_upload::{upload_source_file, SourceFile, SourceUploadOutcome};
    use pl_transport_win::ObserverClient;
    use tauri::Manager;

    /// The development ids are admitted only in a build that asks for them.
    pub const DEVELOPMENT: bool = cfg!(feature = "browser-dev-host");

    static HUB: OnceLock<Arc<Hub>> = OnceLock::new();
    static CHANGES: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn intake_root() -> PathBuf {
        platform_win::local_data_root().join("browser-intake")
    }

    fn status_path() -> PathBuf {
        intake_root().join("status.json")
    }

    // --- host mode ---------------------------------------------------------

    /// The host relay process. Never logs page content; writes only frames to
    /// stdout.
    pub fn host_main(args: &[String]) -> ExitCode {
        let Classified::Host(invocation) = classify(args, DEVELOPMENT) else {
            return ExitCode::from(2);
        };
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return ExitCode::from(1);
        };
        let end = runtime.block_on(async {
            let pipe = match platform_win::browser_pipe::pipe_name() {
                Ok(name) => platform_win::browser_pipe::connect(&name)
                    .await
                    .ok()
                    .flatten(),
                Err(_) => None,
            };
            relay::run(invocation, tokio::io::stdin(), tokio::io::stdout(), pipe).await
        });
        // stdin is read on a blocking thread the runtime would wait for.
        std::process::exit(match end {
            RelayEnd::AppAbsent
            | RelayEnd::BrowserClosed
            | RelayEnd::AppClosed
            | RelayEnd::Finished => 0,
            RelayEnd::HandshakeTimeout | RelayEnd::Fault => 1,
        })
    }

    // --- registration ------------------------------------------------------

    /// Write (or repair) the browsers' registration for `exe`, and remove the
    /// development rows a build without the development host must not leave.
    pub fn ensure_registration(exe: &std::path::Path) {
        let exe = exe.to_string_lossy();
        let dir = platform_win::browser_registration::manifests_dir();
        let wanted = browser_host::registration::wanted(&exe, DEVELOPMENT);
        let rows: Vec<_> = wanted
            .iter()
            .map(|r| platform_win::browser_registration::Row {
                registry_key: &r.registry_key,
                manifest_file: &r.manifest_file,
                json: &r.json,
            })
            .collect();
        match platform_win::browser_registration::ensure(&dir, &rows) {
            Ok(outcome) => tracing::info!(
                target: "browser",
                component = "registration",
                written = outcome.written,
                already_current = outcome.already_current,
                "browser registration ensure"
            ),
            Err(error) => tracing::warn!(
                target: "browser",
                component = "registration",
                outcome = "failed",
                error = %error,
                "browser registration ensure"
            ),
        }
        let unwanted = browser_host::registration::unwanted(&exe, DEVELOPMENT);
        let rows: Vec<_> = unwanted
            .iter()
            .map(|r| platform_win::browser_registration::Row {
                registry_key: &r.registry_key,
                manifest_file: &r.manifest_file,
                json: &r.json,
            })
            .collect();
        let _ = platform_win::browser_registration::remove(&dir, &rows);
    }

    /// Remove every registration row this app wrote (the uninstall callback).
    pub fn remove_registration(exe: &std::path::Path) {
        let exe = exe.to_string_lossy();
        let dir = platform_win::browser_registration::manifests_dir();
        let mut all = browser_host::registration::wanted(&exe, true);
        all.extend(browser_host::registration::unwanted(&exe, false));
        let rows: Vec<_> = all
            .iter()
            .map(|r| platform_win::browser_registration::Row {
                registry_key: &r.registry_key,
                manifest_file: &r.manifest_file,
                json: &r.json,
            })
            .collect();
        let _ = platform_win::browser_registration::remove(&dir, &rows);
    }

    // --- the running app ---------------------------------------------------

    fn local_zone(epoch_secs: u64) -> Option<observer_model::LocalZone> {
        platform_win::WindowsLocalOffset.local_zone(epoch_secs).ok()
    }

    fn period_keys(start_secs: u64, len_secs: u64, offset: i64) -> (String, String) {
        (
            observer_pl_civil::day(start_secs, offset),
            observer_pl_civil::segment(start_secs, offset, len_secs),
        )
    }

    fn native_about_snapshot(app: &tauri::AppHandle) -> observer_model::about::NativeAboutSnapshot {
        let state = app.state::<crate::app::AppState>();
        let sync = state
            .sync
            .lock()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_default();
        observer_model::about::native_windows_snapshot(
            &state.about_observation,
            &sync.journal_base_line,
            sync.journal_version_fresh,
            sync.journal_seen_at_epoch_secs,
        )
    }

    /// Bind the endpoint, open custody and start the gate, clock and delivery
    /// tasks. Called once from setup, after the single-instance gate.
    pub fn start(
        app: tauri::AppHandle,
        installed_exe: Option<PathBuf>,
        counters: Option<source_counters::SharedCounters>,
    ) {
        if let Some(exe) = installed_exe {
            ensure_registration(&exe);
        }
        let namer: browser_host::custody::Namer = Box::new(|start, len| {
            let offset = local_zone(start).map_or(0, |z| z.utc_offset_seconds);
            period_keys(start, len, offset)
        });
        let pending =
            platform_win::setup_over::browser_restore_pending(&platform_win::local_data_root());
        let store =
            Store::open_after_setup(intake_root(), Policy::default(), namer, now_ms(), pending);
        let hub = Hub::new(
            HubConfig {
                development: DEVELOPMENT,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                about: native_about_snapshot(&app),
            },
            store,
            Box::new(now_ms),
        );
        if let Some(counters) = counters {
            hub.set_counters(counters);
        }
        let _ = CHANGES.set(tokio::sync::watch::channel(0).0);
        let _ = HUB.set(Arc::clone(&hub));

        // The endpoint: first instance only; a name someone else holds is a
        // collision we refuse, not a pipe we share.
        let server_hub = Arc::clone(&hub);
        tauri::async_runtime::spawn(async move {
            let name = match platform_win::browser_pipe::pipe_name() {
                Ok(name) => name,
                Err(error) => {
                    tracing::warn!(target: "browser", component = "endpoint", outcome = "name_failed", error = %error, "browser endpoint");
                    return;
                }
            };
            let mut listener = match platform_win::browser_pipe::PipeListener::bind(name) {
                Ok(listener) => listener,
                Err(error) => {
                    let outcome = if platform_win::browser_pipe::is_collision(&error) {
                        "collision"
                    } else {
                        "bind_failed"
                    };
                    tracing::warn!(target: "browser", component = "endpoint", outcome, error = %error, "browser endpoint");
                    return;
                }
            };
            tracing::info!(target: "browser", component = "endpoint", outcome = "listening", "browser endpoint");
            loop {
                let connected = match listener.accept().await {
                    Ok(connected) => connected,
                    Err(error) => {
                        tracing::warn!(target: "browser", component = "endpoint", outcome = "accept_failed", error = %error, "browser endpoint");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                if !platform_win::browser_pipe::client_is_current_session(&connected) {
                    tracing::warn!(target: "browser", component = "endpoint", outcome = "other_session_refused", "browser endpoint");
                    continue;
                }
                tokio::spawn(Arc::clone(&server_hub).serve(connected));
            }
        });

        let initial_connection = journal_connection(&app);

        // Gates and the period clock, once a second.
        let gate_app = app.clone();
        let gate_hub = Arc::clone(&hub);
        let gate_wake = gate_hub.uploader_wake();
        tauri::async_runtime::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            let mut publisher = StatusPublisher::default();
            let mut identity_cache: Option<(std::sync::Weak<ObserverClient>, Option<String>)> =
                None;
            let mut last_connection = initial_connection;
            let path = status_path();
            loop {
                tick.tick().await;
                let gates = read_gates(&gate_app, &mut identity_cache).await;
                gate_hub.update_gates(gates);
                gate_hub.update_about_snapshot(native_about_snapshot(&gate_app));
                gate_hub.tick();
                notify_on_connection_change(
                    &mut last_connection,
                    journal_connection(&gate_app),
                    &gate_wake,
                );
                if publisher.poll(&gate_hub, &path) {
                    if let Some(changes) = CHANGES.get() {
                        changes.send_modify(|n| *n = n.wrapping_add(1));
                    }
                }
            }
        });

        // Delivery, every few seconds while anything is held. When the outbox
        // is empty we park on `upload_wake` instead of polling disk every 5s.
        // A pass that stalls waits longer each time, up to five minutes; a
        // change in the pairing or the journal connection wakes it at once.
        let upload_app = app;
        let upload_hub = hub;
        let upload_wake = upload_hub.uploader_wake();
        tauri::async_runtime::spawn(async move {
            run_delivery_loop(
                upload_wake,
                initial_connection,
                || upload_hub.outbox().is_empty(),
                || journal_connection(&upload_app),
                || async {
                    deliver_pending(&upload_hub, || async {
                        current_client(&upload_app).await.map(ClientJournal::new)
                    })
                    .await
                },
            )
            .await;
        });
    }

    type JournalConnection = (PairingPhase, Option<observer_model::JournalLink>);

    fn notify_on_connection_change(
        last: &mut JournalConnection,
        current: JournalConnection,
        wake: &tokio::sync::Notify,
    ) -> bool {
        if *last != current {
            *last = current;
            wake.notify_one();
            true
        } else {
            false
        }
    }

    async fn run_delivery_loop<O, C, D, DFut>(
        upload_wake: Arc<tokio::sync::Notify>,
        initial_connection: JournalConnection,
        mut outbox_empty: O,
        mut read_connection: C,
        mut deliver: D,
    ) where
        O: FnMut() -> bool,
        C: FnMut() -> JournalConnection,
        D: FnMut() -> DFut,
        DFut: std::future::Future<Output = PassSummary>,
    {
        let mut delay = RetryDelay::new();
        let mut next_pass = tokio::time::Instant::now();
        let mut connection = Some(initial_connection);
        loop {
            if outbox_empty() {
                delay.reset();
                upload_wake.notified().await;
                delay.reset();
                next_pass = tokio::time::Instant::now();
                continue;
            }
            let now_connection = read_connection();
            if connection != Some(now_connection) {
                connection = Some(now_connection);
                delay.reset();
                next_pass = tokio::time::Instant::now();
            }
            if tokio::time::Instant::now() >= next_pass {
                let pass = deliver().await;
                next_pass = tokio::time::Instant::now() + delay.after(&pass);
                if pass.delivered > 0 {
                    tracing::info!(
                        target: "browser",
                        component = "delivery",
                        delivered = pass.delivered,
                        remaining = pass.remaining,
                        "browser delivery"
                    );
                }
                if pass.remaining == 0 {
                    continue;
                }
            }
            let woken = tokio::select! {
                biased;
                _ = upload_wake.notified() => true,
                _ = tokio::time::sleep_until(next_pass) => false,
            };
            if woken {
                delay.reset();
                next_pass = tokio::time::Instant::now();
            }
        }
    }

    /// The pairing and journal connection as the app shows them.
    fn journal_connection(app: &tauri::AppHandle) -> JournalConnection {
        let state = app.state::<crate::app::AppState>();
        state
            .sync
            .lock()
            .map(|s| (s.pairing.phase, s.journal_link))
            .unwrap_or((PairingPhase::NotPaired, None))
    }

    async fn current_client(app: &tauri::AppHandle) -> Option<Arc<ObserverClient>> {
        let state = app.state::<crate::app::AppState>();
        pl_transport_win::access::load_current_client(&state.credential_access).await
    }

    async fn read_gates(
        app: &tauri::AppHandle,
        identity_cache: &mut Option<(std::sync::Weak<ObserverClient>, Option<String>)>,
    ) -> Gates {
        let state = app.state::<crate::app::AppState>();
        // Only the owner's own pause leaves someone at the computer; a lock or
        // suspend pause, or one whose reason isn't known, is away.
        let (paused, away) = state
            .health
            .lock()
            .map(|h| {
                let paused = h.app_state == AppPhase::Paused;
                let away = paused
                    && h.pause
                        .as_ref()
                        .map_or(true, |p| p.away || p.reason != PauseReason::Operator);
                (paused, away)
            })
            .unwrap_or((false, false));
        let phase = state
            .sync
            .lock()
            .map(|s| s.pairing.phase)
            .unwrap_or(PairingPhase::NotPaired);
        let pairing = match phase {
            PairingPhase::Paired | PairingPhase::AwaitingConfirmation => {
                let identity = match current_client(app).await {
                    Some(c) => {
                        let weak = Arc::downgrade(&c);
                        let cached = identity_cache
                            .as_ref()
                            .filter(|(cached_weak, _)| cached_weak.ptr_eq(&weak))
                            .map(|(_, cached_id)| cached_id.clone());
                        if let Some(cached_id) = cached {
                            cached_id
                        } else {
                            let credential = c.credential();
                            let computed = browser_host::identity::journal_identity_from_pem(
                                &credential.instance_id,
                                &credential.ca_chain_pem,
                            );
                            *identity_cache = Some((weak, computed.clone()));
                            computed
                        }
                    }
                    None => {
                        *identity_cache = None;
                        None
                    }
                };
                Pairing::Paired { identity }
            }
            PairingPhase::NotPaired | PairingPhase::Pairing | PairingPhase::Failed => {
                *identity_cache = None;
                Pairing::NotPaired
            }
        };
        Gates {
            pairing,
            paused,
            away,
        }
    }

    /// One view of the client that will carry an upload.
    struct ClientJournal {
        client: Arc<ObserverClient>,
    }

    impl ClientJournal {
        fn new(client: Arc<ObserverClient>) -> Self {
            Self { client }
        }
    }

    impl Journal for ClientJournal {
        fn same_connection(&self, current: &Self) -> bool {
            Arc::ptr_eq(&self.client, &current.client)
        }

        async fn upload(&self, entry: &OutboxEntry, body: Vec<u8>) -> UploadOutcome {
            let Some(zone) = local_zone(entry.start_secs) else {
                return UploadOutcome::Failed("local_io");
            };
            let (day, segment) =
                period_keys(entry.start_secs, entry.len_secs, zone.utc_offset_seconds);
            let outcome = upload_source_file(
                &self.client,
                SourceFile {
                    source: browser_host::SOURCE,
                    day: &day,
                    segment: &segment,
                    zone: &zone,
                    filename: browser_host::PAGES_FILE,
                    content_type: browser_host::PAGES_CONTENT_TYPE,
                    bytes: body,
                },
            )
            .await;
            match outcome {
                SourceUploadOutcome::Stored => UploadOutcome::Delivered,
                SourceUploadOutcome::Removed => UploadOutcome::Removed,
                SourceUploadOutcome::Held => UploadOutcome::Held,
                SourceUploadOutcome::Unreachable => UploadOutcome::Failed("relay_unavailable"),
                SourceUploadOutcome::Refused => UploadOutcome::Refused,
                SourceUploadOutcome::Rejected => UploadOutcome::Failed("journal_rejected"),
            }
        }
    }

    // --- status, owner actions, update -------------------------------------

    /// Velopack's startup step (`VelopackApp::run`) applies a downloaded update
    /// before it returns, and the apply kills every process under `current\`,
    /// browser hosts included. Every launch of this exe passes through it
    /// (`--apply-update`, a relaunch, a second launch), so `main` calls this
    /// first when an apply is pending: the running app is asked to send its
    /// hosts away (see [`request_quiesce_from_running_app`]), as the in-app
    /// install does. Prints what happened; the apply goes ahead either way.
    pub fn quiesce_before_apply() {
        let line = match request_quiesce_from_running_app() {
            Ok(closed) => format!("browser hosts quiesced (all closed: {closed})"),
            Err(reason) => format!("browser hosts not quiesced: {reason}"),
        };
        println!("update: {line}");
        // No file log exists this early, and a GUI-subsystem console can drop
        // stdout: leave the outcome where an operator can read it afterwards.
        let _ = std::fs::write(
            intake_root().join("update-quiesce.txt"),
            format!("{} {line}\n", now_ms()),
        );
    }

    // Only the polling task writes the CLI snapshot. Settings reads the
    // live status even if the disk write needs another attempt.
    #[derive(Default)]
    struct StatusPublisher {
        epoch: Option<u64>,
        held: bool,
        last_status: Option<BrowserStatus>,
        live: Vec<u8>,
        dirty: bool,
    }

    impl StatusPublisher {
        // True only for a live change, independently of disk retries.
        fn poll(&mut self, hub: &Hub, path: &std::path::Path) -> bool {
            // Read the epoch first so a concurrent mutation is seen next tick.
            // Held periods must keep aging even without an epoch change.
            let epoch = hub.status_epoch();
            if self.epoch == Some(epoch) && !self.held && !self.dirty {
                return false;
            }
            let status = hub.status();
            let changed = self.last_status.as_ref() != Some(&status);
            if changed {
                let Ok(bytes) = serde_json::to_vec_pretty(&status) else {
                    self.dirty = true;
                    return false;
                };
                self.live = bytes;
                self.last_status = Some(status);
            }
            self.epoch = Some(epoch);
            self.held = self
                .last_status
                .as_ref()
                .is_some_and(|s| s.custody.held_periods > 0);
            if changed || self.dirty {
                let tmp = path.with_extension("json.partial");
                let result =
                    std::fs::write(&tmp, &self.live).and_then(|()| std::fs::rename(&tmp, path));
                if let Err(error) = &result {
                    if !self.dirty {
                        tracing::warn!(target: "browser", %error, "status publication deferred");
                    }
                }
                self.dirty = result.is_err();
            }
            changed
        }
    }

    pub fn sealed_waiting() -> u64 {
        HUB.get().map_or(0, |hub| hub.sealed_waiting())
    }

    pub fn has_refused() -> bool {
        HUB.get().is_some_and(|hub| hub.has_refused())
    }

    pub fn on_changes() -> Option<tokio::sync::watch::Receiver<u64>> {
        CHANGES.get().map(tokio::sync::watch::Sender::subscribe)
    }

    pub fn status() -> Option<BrowserStatus> {
        HUB.get().map(|hub| hub.status())
    }

    /// Store full or local browser storage failed. Retryable delivery backlogs stay calm.
    pub fn needs_attention() -> bool {
        status().is_some_and(|status| {
            status.capture == "intake_off"
                || status.custody.full
                || status.custody.failed
                || status.local_io_failed
        })
    }

    /// Re-open a failed local browser custody store and immediately retry delivery.
    pub fn reopen_custody() -> Option<BrowserStatus> {
        HUB.get().map(|hub| hub.reopen_custody())
    }

    /// `--browser-status`: print what the running app last published.
    pub fn status_cli() -> ExitCode {
        match std::fs::read_to_string(status_path()) {
            Ok(text) => {
                println!("{}", text.trim_end());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("--browser-status: no status published ({error})");
                ExitCode::FAILURE
            }
        }
    }

    /// The owner discards browser pages that won't go into the journal.
    pub fn discard_refused() -> Option<Removal> {
        HUB.get().map(|hub| hub.discard_refused())
    }

    /// Before the in-app updater applies: say `bye(update)` to every connected
    /// host and wait for them to leave. Returns whether they all did.
    pub fn quiesce_for_update() -> bool {
        match HUB.get() {
            Some(hub) => {
                let hub = Arc::clone(hub);
                let closed = tauri::async_runtime::block_on(async move {
                    hub.quiesce(browser_host::hub::QUIESCE_WAIT).await
                });
                tracing::info!(target: "update", component = "browser", closed, "browser host quiescence");
                closed
            }
            None => true,
        }
    }

    /// The update did not apply after all.
    pub fn resume_after_update() {
        if let Some(hub) = HUB.get() {
            hub.resume();
        }
    }

    /// `--apply-update` runs as its own process: ask the running app, over its
    /// own pipe, to quiesce first. `Err` names why it could not be asked.
    pub fn request_quiesce_from_running_app() -> Result<bool, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("runtime: {e}"))?;
        runtime.block_on(async {
            let name =
                platform_win::browser_pipe::pipe_name().map_err(|e| format!("pipe name: {e}"))?;
            let pipe = match platform_win::browser_pipe::connect(&name).await {
                Ok(Some(pipe)) => pipe,
                Ok(None) => return Err("no running app endpoint".to_string()),
                Err(e) => return Err(format!("connect: {e}")),
            };
            relay::request_quiesce(pipe)
                .await
                .ok_or_else(|| "no reply from the running app".to_string())
        })
    }

    /// Civil day and segment keys, the same functions the capture uploader uses.
    mod observer_pl_civil {
        pub fn day(start_secs: u64, offset: i64) -> String {
            pl_transport_win::civil::day_string_local(start_secs, offset)
        }

        pub fn segment(start_secs: u64, offset: i64, len_secs: u64) -> String {
            pl_transport_win::civil::segment_key_string_local(start_secs, offset, len_secs)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn idle_status_retries_write_and_rename_without_repeating_changes() {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("store");
            std::fs::write(&root, b"blocked").unwrap();
            let store = Store::open(&root, Policy::default(), Box::new(|_, _| unreachable!()), 0);
            let hub = Hub::new(
                HubConfig {
                    development: false,
                    app_version: env!("CARGO_PKG_VERSION").into(),
                    about: observer_model::about::NativeAboutSnapshot::unknown(
                        "windows", "11", "x86_64",
                    ),
                },
                store,
                Box::new(|| 0),
            );
            let path = dir.path().join("status.json");
            let tmp = path.with_extension("json.partial");
            std::fs::create_dir(&tmp).unwrap();
            let mut publisher = StatusPublisher::default();
            assert!(publisher.poll(&hub, &path));
            assert!(!publisher.poll(&hub, &path));
            let before = hub.status_epoch();
            assert!(hub.reopen_custody().custody.failed);
            assert_ne!(before, hub.status_epoch());
            assert!(!publisher.poll(&hub, &path));
            std::fs::remove_dir(&tmp).unwrap();
            assert!(!publisher.poll(&hub, &path));
            assert_eq!(
                std::fs::read(&path).unwrap(),
                serde_json::to_vec_pretty(&hub.status()).unwrap()
            );

            std::fs::remove_file(&path).unwrap();
            std::fs::create_dir(&path).unwrap();
            std::fs::remove_file(&root).unwrap();
            assert!(!hub.reopen_custody().custody.failed);
            assert!(publisher.poll(&hub, &path));
            assert!(tmp.is_file());
            hub.update_gates(Gates {
                pairing: Pairing::Paired {
                    identity: Some("other".into()),
                },
                paused: false,
                away: false,
            });
            assert!(publisher.poll(&hub, &path));
            assert!(!publisher.poll(&hub, &path));
            std::fs::remove_dir(&path).unwrap();
            assert!(!publisher.poll(&hub, &path));
            assert_eq!(
                std::fs::read(&path).unwrap(),
                serde_json::to_vec_pretty(&hub.status()).unwrap()
            );
            assert!(!tmp.exists());
        }

        #[test]
        fn development_host_flag_matches_feature_and_registration_split() {
            assert_eq!(DEVELOPMENT, cfg!(feature = "browser-dev-host"));
            let exe = r"C:\test\solstone-windows-app.exe";
            let wanted = browser_host::registration::wanted(exe, DEVELOPMENT);
            let unwanted = browser_host::registration::unwanted(exe, DEVELOPMENT);
            if DEVELOPMENT {
                assert_eq!(wanted.len(), 6);
                assert!(unwanted.is_empty());
            } else {
                assert_eq!(wanted.len(), 3);
                assert_eq!(unwanted.len(), 3);
            }
        }

        #[test]
        fn held_status_publisher_skips_unchanged_writes_retries_dirty_and_tracks_stale() {
            use std::sync::atomic::{AtomicU64, Ordering};

            let dir = tempfile::tempdir().unwrap();
            let t0 = 1_790_000_100_000u64;
            let now = Arc::new(AtomicU64::new(t0));
            let policy = Policy::default();
            let spool_age_ms = policy.spool_age_ms;
            let mut store = Store::open(
                dir.path().join("store"),
                policy,
                Box::new(|start, len| (format!("d{start}"), format!("s{start}_{len}"))),
                t0,
            );
            let record = serde_json::json!({
                "t": "segment_start",
                "ts": t0,
                "ctx": "c1",
                "site": "example.com",
                "blocks": [{"id": "b1", "text": "held"}]
            });
            let _ = store.offer(
                &browser_host::custody::BatchInput {
                    generation: "gen",
                    inst: "inst-1",
                    batch_id: "00000000000000000000000000000001",
                    queued_at_ms: t0,
                    records: &[record],
                },
                t0,
            );
            assert!(store.finalize_now(t0 + 1));

            let now_clock = Arc::clone(&now);
            let hub = Hub::new(
                HubConfig {
                    development: false,
                    app_version: env!("CARGO_PKG_VERSION").into(),
                    about: observer_model::about::NativeAboutSnapshot::unknown(
                        "windows", "11", "x86_64",
                    ),
                },
                store,
                Box::new(move || now_clock.load(Ordering::SeqCst)),
            );

            let path = dir.path().join("status.json");
            let mut publisher = StatusPublisher::default();

            // Poll 1: writes status.json and reports changed = true.
            assert!(publisher.poll(&hub, &path));
            assert!(path.is_file());

            // Poll 2 while held and not yet stale: delete status.json first;
            // poll must return false and MUST NOT recreate status.json.
            std::fs::remove_file(&path).unwrap();
            assert!(!publisher.poll(&hub, &path));
            assert!(!path.exists());

            // Dirty retry while status == last_status reuses existing `live` bytes
            // verbatim without re-running serde_json::to_vec_pretty, and returns false.
            let tmp = path.with_extension("json.partial");
            std::fs::create_dir(&tmp).unwrap();
            now.store(t0 + spool_age_ms + 1, Ordering::SeqCst);
            assert!(publisher.poll(&hub, &path));
            assert!(!path.exists());
            assert!(publisher.dirty);
            // Append a benign trailing newline to `publisher.live`: if poll 4
            // re-serialized `status`, `self.live` would be overwritten without it
            // and poll would report `true`.
            publisher.live.push(b'\n');
            let expected_live = publisher.live.clone();
            std::fs::remove_dir(&tmp).unwrap();
            assert!(!publisher.poll(&hub, &path));
            assert!(!publisher.dirty);
            assert!(path.is_file());
            let written_bytes = std::fs::read(&path).unwrap();
            assert_eq!(written_bytes, expected_live);
            let written: serde_json::Value = serde_json::from_slice(&written_bytes).unwrap();
            assert_eq!(written["custody"]["stale"], true);
        }

        #[tokio::test(start_paused = true)]
        async fn delivery_backoff_avoids_polling_and_wakes_immediately_on_connection_change() {
            use std::sync::atomic::{AtomicUsize, Ordering};

            let wake = Arc::new(tokio::sync::Notify::new());
            let outbox_calls = Arc::new(AtomicUsize::new(0));
            let deliver_calls = Arc::new(AtomicUsize::new(0));
            let conn = Arc::new(std::sync::Mutex::new((PairingPhase::Paired, None)));

            let initial = *conn.lock().unwrap();
            let wake_task = Arc::clone(&wake);
            let outbox_task = Arc::clone(&outbox_calls);
            let deliver_task = Arc::clone(&deliver_calls);
            let conn_task = Arc::clone(&conn);

            let driver = tokio::spawn(async move {
                run_delivery_loop(
                    wake_task,
                    initial,
                    move || {
                        outbox_task.fetch_add(1, Ordering::SeqCst);
                        false
                    },
                    move || *conn_task.lock().unwrap(),
                    move || {
                        let calls = Arc::clone(&deliver_task);
                        async move {
                            calls.fetch_add(1, Ordering::SeqCst);
                            PassSummary {
                                delivered: 0,
                                remaining: 1,
                                stalled: true,
                            }
                        }
                    },
                )
                .await;
            });

            // Reach the 300 s backoff ceiling: initial + 5 + 10 + 20 + 40 + 80 + 160 = 7 calls.
            tokio::task::yield_now().await;
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 1);
            for secs in [5u64, 10, 20, 40, 80, 160] {
                tokio::time::advance(Duration::from_secs(secs)).await;
                tokio::task::yield_now().await;
            }
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 7);
            let outbox_before_backoff = outbox_calls.load(Ordering::SeqCst);

            // Unchanged connection must not notify or wake during the 300 s backoff window.
            let mut last = initial;
            assert!(!notify_on_connection_change(&mut last, initial, &wake));
            tokio::time::advance(Duration::from_secs(299)).await;
            tokio::task::yield_now().await;
            assert_eq!(
                outbox_calls.load(Ordering::SeqCst),
                outbox_before_backoff,
                "zero outbox() polls during 300 s backoff sleep"
            );
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 7);

            // Connection flip wakes immediately and resets RetryDelay back to FIRST (5 s).
            let flipped = (
                PairingPhase::Paired,
                Some(observer_model::JournalLink::Connected),
            );
            *conn.lock().unwrap() = flipped;
            assert!(notify_on_connection_change(&mut last, flipped, &wake));
            tokio::task::yield_now().await;
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 8);

            // Verify RetryDelay reset to FIRST (5 s), and verify waking right at next_pass
            // consumes the stored permit via `biased;` and resets RetryDelay again.
            tokio::time::advance(RetryDelay::FIRST).await;
            wake.notify_one();
            tokio::task::yield_now().await;
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 9);
            // If biased select consumed the wake permit and reset delay to FIRST (5 s),
            // advancing 5 s triggers the 10th pass (rather than waiting 10 s).
            tokio::time::advance(RetryDelay::FIRST).await;
            tokio::task::yield_now().await;
            assert_eq!(deliver_calls.load(Ordering::SeqCst), 10);

            driver.abort();
        }
    }
}
