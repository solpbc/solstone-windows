// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::sync::Arc;
use std::time::Duration;

use observer_contract::CONTROL_PIPE_PREFIX;
use observer_model::{
    control_ack_after_dispatch, send_control_over, ControlActions, OPEN_SOCIAL_JOIN_VERB,
    RELOAD_SETUP_VERB, SURFACE_ABOUT_VERB, SURFACE_SETTINGS_VERB,
};
use platform_win::browser_pipe::{
    client_is_current_session, connect_sync, session_pipe_name, PipeListener, PipeScope,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAX_CONCURRENT_CONTROL_CONNECTIONS: usize = 16;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

pub fn signal_share_ready() -> bool {
    signal(observer_model::SHARE_READY_VERB)
}

pub fn signal_surface() -> bool {
    signal(SURFACE_SETTINGS_VERB)
}

pub fn signal_open_journal(verb: &[u8]) -> bool {
    signal(verb)
}

pub fn signal_social_join() -> bool {
    signal(OPEN_SOCIAL_JOIN_VERB)
}

// A protocol launch can request the pairing pane, never send the invitation
// through the control pipe or store it in a plaintext draft.
static PAIRING_PROMPT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn request_pairing_prompt() {
    PAIRING_PROMPT.store(true, std::sync::atomic::Ordering::Release);
}

#[tauri::command]
pub fn take_pairing_prompt() -> bool {
    PAIRING_PROMPT.swap(false, std::sync::atomic::Ordering::AcqRel)
}

pub fn signal_reload_setup() -> bool {
    if take_pairing_prompt() {
        signal(observer_model::PAIRING_PROMPT_VERB)
    } else {
        signal(RELOAD_SETUP_VERB)
    }
}

/// Ask the running app to open a tile (`solstone://tile/<id>`).
pub fn signal_web_tile(tile_id: &str) -> bool {
    observer_model::open_web_tile_verb(tile_id).is_some_and(|verb| signal(&verb))
}

pub fn signal_notice(id: &str, digest: &str) -> bool {
    observer_model::open_notice_verb(id, digest).is_some_and(|verb| signal(&verb))
}

/// Surface About on an already-running instance. Without this, `--open-view
/// about` against a live app fell through to the surface verb and opened
/// Settings, so the flag silently did the wrong thing rather than failing.
pub fn signal_surface_about() -> bool {
    signal(SURFACE_ABOUT_VERB)
}

fn signal(verb: &[u8]) -> bool {
    let Ok(name) = session_pipe_name(CONTROL_PIPE_PREFIX) else {
        return false;
    };
    let Ok(Some(mut stream)) =
        connect_sync(&name, PipeScope::UserSession, Duration::from_millis(500))
    else {
        return false;
    };
    stream.set_io_timeout(Some(Duration::from_secs(2)));
    send_control_over(stream, verb).is_ok()
}

struct TauriControlActions {
    app: tauri::AppHandle,
}

impl ControlActions for TauriControlActions {
    fn share_ready(&self) {
        crate::import::trigger_reconcile();
    }
    fn open_settings(&self) {
        let app = self.app.clone();
        std::thread::spawn(move || {
            let _ = crate::windows::open_settings(&app);
        });
    }

    fn open_about(&self) {
        let app = self.app.clone();
        std::thread::spawn(move || {
            let _ = crate::windows::open_about(&app);
        });
    }

    fn open_journal(&self, explicit_link: bool) {
        let app = self.app.clone();
        tokio::spawn(async move {
            crate::journal_links::open(app, explicit_link).await;
        });
    }

    fn open_social_join(&self) {
        let app = self.app.clone();
        tokio::spawn(async move {
            crate::journal_links::open_social_join(app).await;
        });
    }

    fn open_web_tile(&self, tile_id: &str) {
        crate::web_tile::open_link(&self.app, tile_id.to_owned());
    }

    fn open_notice(&self, id: &str, digest: &str) {
        let app = self.app.clone();
        let id = id.to_owned();
        let digest = digest.to_owned();
        tokio::spawn(async move {
            crate::notices::accept(&app, &id, &digest).await;
        });
    }

    fn setup_sequence_enabled(&self) -> bool {
        observer_model::setup::SETUP_SEQUENCE_ENABLED
    }

    fn pairing_prompt(&self) {
        request_pairing_prompt();
        self.open_settings();
    }

    fn reload_setup(&self) {
        if !observer_model::setup::SETUP_SEQUENCE_ENABLED {
            return;
        }
        let app = self.app.clone();
        std::thread::spawn(move || {
            use tauri::Manager;
            let state = app.state::<crate::app::AppState>();
            crate::app::reload_setup(&state);
            let _ = crate::windows::open_settings(&app);
        });
    }
}

pub async fn serve(app: tauri::AppHandle, mut listener: PipeListener) {
    let slots = Arc::new(tokio::sync::Semaphore::new(
        MAX_CONCURRENT_CONTROL_CONNECTIONS,
    ));
    loop {
        let stream = match listener.accept().await {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!(target: "control", error = %error, "control pipe accept failed");
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        if !client_is_current_session(&stream) {
            tracing::warn!(target: "control", "refused control client from another logon session");
            continue;
        }
        let Ok(permit) = Arc::clone(&slots).try_acquire_owned() else {
            tracing::warn!(target: "control", "control connection limit reached");
            continue;
        };
        let app = app.clone();
        tokio::spawn(async move {
            let _permit = permit;
            handle_connection(app, stream).await;
        });
    }
}

pub(crate) async fn open_journal_from_control<S: crate::windows::JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) {
    match crate::windows::open_journal(state, surface, app).await {
        Ok(()) => {}
        Err(
            crate::windows::OpenJournalError::Unpaired
            | crate::windows::OpenJournalError::ConnectionChanged,
        ) => {
            if let Err(error) = surface.open_settings() {
                tracing::warn!(
                    target: "window",
                    label = "settings",
                    error = %error,
                    "open-journal fallback to settings failed"
                );
            }
        }
        Err(error) => {
            tracing::warn!(
                target: "window",
                label = "journal",
                error = error.token(),
                "open-journal failed"
            );
        }
    }
}

pub(crate) async fn open_social_join_from_control<S: crate::windows::JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) {
    if let Err(error) = crate::windows::open_social_join(state, surface, app).await {
        tracing::warn!(
            target: "window",
            label = "journal",
            error = error.token(),
            "open-social-join failed"
        );
    }
}

async fn handle_connection<S: AsyncRead + AsyncWrite + Unpin>(
    app: tauri::AppHandle,
    mut stream: S,
) {
    let mut buf = [0_u8; 64];
    let read = tokio::time::timeout(Duration::from_secs(1), stream.read(&mut buf)).await;
    let n = match read {
        Ok(Ok(n)) => n,
        _ => return,
    };
    let actions = TauriControlActions { app };
    if let Some(ack) = control_ack_after_dispatch(&buf[..n], &actions) {
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            stream.write_all(ack).await?;
            stream.flush().await
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    use rcgen::{
        BasicConstraints, CertificateParams, CertificateSigningRequestParams, IsCa, KeyPair,
        KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
    };
    use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA};

    // Hang bound for the real-TLS loopback pairing tests. They detect a deadlock,
    // not a speed: in a debug build each runs about 4.1 s isolated on the Windows
    // build box, and CI's Azure workers run the suite two to three times slower,
    // so a 5 s bound failed there.
    const PAIRING_TEST_BOUND: Duration = Duration::from_secs(20);

    struct FakeJournalSurface {
        settings_opened: AtomicUsize,
        journal_focused: AtomicUsize,
        journal_closed: AtomicUsize,
        focus_returns: AtomicBool,
        navigation_fails: AtomicBool,
        paths: std::sync::Mutex<Vec<String>>,
    }

    impl FakeJournalSurface {
        fn new() -> Self {
            Self {
                settings_opened: AtomicUsize::new(0),
                journal_focused: AtomicUsize::new(0),
                journal_closed: AtomicUsize::new(0),
                focus_returns: AtomicBool::new(false),
                navigation_fails: AtomicBool::new(false),
                paths: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    impl crate::windows::JournalSurface for FakeJournalSurface {
        fn open_settings(&self) -> tauri::Result<()> {
            self.settings_opened.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        async fn focus_journal_if_present(&self, path: Option<&str>) -> tauri::Result<bool> {
            self.journal_focused.fetch_add(1, Ordering::SeqCst);
            if let Some(path) = path {
                self.paths.lock().unwrap().push(path.to_owned());
            }
            if self.navigation_fails.load(Ordering::SeqCst) {
                return Err(tauri::Error::InvalidWebviewUrl(
                    "controlled navigation refusal",
                ));
            }
            Ok(self.focus_returns.load(Ordering::SeqCst))
        }

        async fn close_journal(&self) {
            self.journal_closed.fetch_add(1, Ordering::SeqCst);
        }
    }

    static TEST_ID: AtomicU64 = AtomicU64::new(0);

    #[cfg(all(windows, feature = "spl2"))]
    #[tokio::test]
    async fn queued_legacy_paste_does_not_displace_a_staged_comparison() {
        let probe = Arc::new(crate::windows::OpenPairProbe::new());
        let state = Arc::new(test_app_state(Some(probe.clone())));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let link = direct_pair_link(listener.local_addr().unwrap().port(), &[9; 16]);
        let guard = state.journal_open_lock.lock().await;
        let submitted = state.clone();
        let task = tokio::spawn(async move {
            crate::ipc::pair_session(&FakeJournalSurface::new(), &submitted, link).await
        });
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            probe.pair_at_lock.notified(),
        )
        .await
        .unwrap();
        let path = &state.sync_config.state_path;
        let answer = pl_transport_win::answer::answer_path(path);
        std::fs::write(&answer, b"untouched").unwrap();
        std::fs::write(path, b"SPL2-WIN-1\0opaque").unwrap();
        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.phase = observer_model::PairingPhase::AwaitingConfirmation;
            sync.pairing.binding = "keyed-held".to_owned();
        }
        probe.release_pair.notify_one();
        drop(guard);
        tokio::select! {
            result = task => assert!(result.unwrap().is_err()),
            _ = listener.accept() => panic!("unexpected legacy dial"),
            _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => panic!("queued submit hung"),
        }
        assert_eq!(std::fs::read(&answer).unwrap(), b"untouched");
        assert_eq!(state.sync.lock().unwrap().pairing.binding, "keyed-held");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    fn test_app_state(probe: Option<Arc<crate::windows::OpenPairProbe>>) -> crate::app::AppState {
        let (cmd_tx, _cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let dir = std::env::temp_dir().join(format!(
            "solstone-test-control-{}-{}",
            std::process::id(),
            TEST_ID.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::create_dir_all(&dir);
        let state_path = dir.join("pairing.json");
        let journal_version_path = dir.join("journal-version.json");
        let exclusions_path = dir.join("exclusions.json");

        let sync_config = pl_transport_win::service::SyncConfig {
            device_label: "test-device".to_string(),
            period_secs: 300,
            state_path,
            segments_root: dir.join("segments"),
            local_offset: Arc::new(platform_win::WindowsLocalOffset),
            journal_version: Arc::new(pl_transport_win::JournalVersionController::new(
                journal_version_path,
            )),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(|| pl_transport_win::RawDeviceFacts {
                name: Some("test-device".to_string()),
                platform: Some("windows".to_string()),
                device_type: None,
                app_id: Some("app.solstone.windows".to_string()),
                app_version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
            confirmation: Arc::new(std::sync::Mutex::new(String::new())),
            tombstone: Arc::new(std::sync::Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        };

        crate::app::AppState {
            commands: cmd_tx,
            health: Arc::new(std::sync::Mutex::new(crate::health::not_running_snapshot())),
            sync: Arc::new(std::sync::Mutex::new(
                observer_model::SyncSnapshot::default(),
            )),
            setup: Arc::new(std::sync::Mutex::new(
                observer_model::setup::SetupAuthority::new(),
            )),
            proof: Arc::new(std::sync::Mutex::new(capture_engine::ProofGate::new())),
            about_observation: observer_model::about::WindowsObservation::default(),
            sync_config,
            sync_wake: Arc::new(tokio::sync::Notify::new()),
            _shutdown: std::sync::Mutex::new(None),
            shutdown_complete: tokio::sync::watch::channel(true).1,
            uploader_slot: tokio::sync::Mutex::new(pl_transport_win::UploaderSlot::new()),
            credential_access: tokio::sync::Mutex::new(None),
            journal_open_lock: Arc::new(tokio::sync::Mutex::new(())),
            journal_loads_closed: AtomicU64::new(0),
            journal_window: std::sync::Mutex::new(Default::default()),
            journal_import_host: std::sync::Mutex::new(None),
            journal_bridge: Arc::new(std::sync::Mutex::new(None)),
            export_manager: Arc::new(
                pl_transport_win::export_download::ExportTransferManager::new(
                    Arc::new(
                        pl_transport_win::export_download::BridgeExportOpener::from_loader(
                            Arc::new(|| Box::pin(async { None })),
                        ),
                    ),
                    Arc::new(|_| None),
                    Arc::new(|from, to| std::fs::rename(from, to)),
                    Arc::new(|| None),
                ),
            ),
            #[cfg(all(windows, feature = "spl2"))]
            link_setup: Default::default(),
            #[cfg(all(windows, feature = "spl2"))]
            keyed_dirty: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            pairing_admission: std::sync::atomic::AtomicBool::new(false),
            exclusions: crate::exclusions::ExclusionController::new(exclusions_path),
            probe,
        }
    }

    #[test]
    fn publishing_setup_sends_each_source_change_once() {
        use observer_model::setup::{atomic_write_setup, SetupConfig, WizardStep};
        use observer_model::SourceKind;

        let mut state = test_app_state(None);
        let (tx, mut sent) = tokio::sync::mpsc::unbounded_channel();
        state.commands = tx;
        let mut published = || {
            crate::ipc::publish_setup(&state);
            let mut changes = Vec::new();
            while let Ok(command) = sent.try_recv() {
                match command {
                    capture_engine::EngineCommand::SetSourceEnabled { kind, enabled } => {
                        changes.push((kind, enabled))
                    }
                    other => panic!("unexpected command {other:?}"),
                }
            }
            changes
        };
        let root = std::env::temp_dir().join(format!(
            "solstone-test-publish-setup-{}-{}",
            std::process::id(),
            TEST_ID.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut saved = SetupConfig::fresh();
        (saved.mic, saved.system_audio) = (true, true);
        atomic_write_setup(&root, &saved).unwrap();
        {
            let mut auth = state.setup.lock().unwrap();
            auth.set_root(root.clone());
            auth.seed(&saved.to_snapshot());
        }
        assert!(published().is_empty());

        let blocked = root.join("setup.json.tmp");
        std::fs::create_dir(&blocked).unwrap();
        assert!(!state.setup.lock().unwrap().set_audio_tile(false));
        assert!(published().is_empty(), "nothing saved, nothing changes");
        assert!(state.health.lock().unwrap().setup.mic);
        std::fs::remove_dir(&blocked).unwrap();

        // A save about something else carries the failed off to the engine.
        assert!(state
            .setup
            .lock()
            .unwrap()
            .set_wizard_step(WizardStep::Done));
        assert_eq!(
            published(),
            [(SourceKind::Mic, false), (SourceKind::SystemAudio, false)]
        );
        {
            let health = state.health.lock().unwrap();
            assert!(!health.setup.mic && !health.setup.system_audio);
        }
        assert!(published().is_empty(), "sent once");

        assert!(state.setup.lock().unwrap().set_audio_tile(true));
        assert_eq!(
            published(),
            [(SourceKind::Mic, true), (SourceKind::SystemAudio, true)]
        );
        assert!(state.health.lock().unwrap().setup.mic);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(all(windows, feature = "spl2"))]
    #[tokio::test]
    async fn settle_skips_credential_access_lock_when_clean_and_clears_when_dirty() {
        let state = test_app_state(None);
        let surface = FakeJournalSurface::new();
        {
            let _held = state.credential_access.lock().await;
            tokio::time::timeout(
                std::time::Duration::from_secs(1),
                crate::link_setup::settle(&surface, &state),
            )
            .await
            .expect("clean settle must not wait on credential_access");
        }
        state.keyed_dirty.store(true, Ordering::Release);
        crate::link_setup::settle(&surface, &state).await;
        assert!(!state.keyed_dirty.load(Ordering::Acquire));
    }

    #[cfg(all(windows, feature = "spl2"))]
    #[tokio::test]
    async fn resume_confirmed_guards_missing_handoff_non_connected_and_live_owner() {
        use observer_model::PairingPhase;

        // 1. Non-keyed_connected phases are no-ops.
        let state = test_app_state(None);
        assert!(crate::link_setup::resume_confirmed(&state).await.is_none());
        assert_eq!(
            state.sync.lock().unwrap().pairing.phase,
            PairingPhase::NotPaired
        );

        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.phase = PairingPhase::AwaitingConfirmation;
            sync.pairing.detail = Some("keyed_unfinished".into());
            sync.pairing.binding = "keyed-abc".into();
        }
        assert!(crate::link_setup::resume_confirmed(&state).await.is_none());
        assert_eq!(
            state.sync.lock().unwrap().pairing.detail.as_deref(),
            Some("keyed_unfinished")
        );

        // 2. keyed_connected with no live credential_access and no admitted handoff fails closed.
        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.phase = PairingPhase::Paired;
            sync.pairing.detail = Some("keyed_connected".into());
            sync.pairing.binding = "keyed-missing".into();
        }
        assert!(crate::link_setup::resume_confirmed(&state).await.is_none());
        {
            let pairing = &state.sync.lock().unwrap().pairing;
            assert_eq!(pairing.phase, PairingPhase::Failed);
            assert_eq!(pairing.detail.as_deref(), Some("keyed_unavailable"));
            assert!(pairing.binding.starts_with("keyed-"));
            assert_ne!(pairing.binding, "keyed-missing");
        }

        // A stale disconnect with no matching setup presentation must not
        // close the journal or manufacture a failed-write retry.
        let surface = FakeJournalSurface::new();
        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.detail = Some("keyed_retained".into());
            sync.pairing.binding = "keyed-stale".into();
        }
        crate::link_setup::disconnect(&surface, &state, "keyed-stale")
            .await
            .unwrap();
        assert_eq!(
            state.sync.lock().unwrap().pairing.detail.as_deref(),
            Some("keyed_retained")
        );
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 0);

        // 3. Already-installed credential_access is preserved (no clobber on empty handoff).
        let (live_state, _binding) = native_browser_fixture().await;
        {
            let mut sync = live_state.sync.lock().unwrap();
            sync.pairing.detail = Some("keyed_connected".into());
        }
        assert!(crate::link_setup::resume_confirmed(&live_state)
            .await
            .is_none());
        assert_eq!(
            live_state.sync.lock().unwrap().pairing.phase,
            PairingPhase::Paired
        );
        assert_eq!(
            live_state.sync.lock().unwrap().pairing.detail.as_deref(),
            Some("keyed_connected")
        );
        assert!(live_state.credential_access.lock().await.is_some());
    }

    #[tokio::test]
    async fn open_journal_from_menu_while_awaiting_opens_settings() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase =
            observer_model::PairingPhase::AwaitingConfirmation;
        let surface = FakeJournalSurface::new();

        crate::tray::open_journal_from_menu(&state, &surface, None).await;
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_focused.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn open_journal_from_launch_while_awaiting_opens_settings() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase =
            observer_model::PairingPhase::AwaitingConfirmation;
        let surface = FakeJournalSurface::new();

        crate::app::open_journal_from_launch(&state, &surface, None).await;
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_focused.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn open_journal_from_control_while_awaiting_opens_settings() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase =
            observer_model::PairingPhase::AwaitingConfirmation;
        let surface = FakeJournalSurface::new();

        open_journal_from_control(&state, &surface, None).await;
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_focused.load(Ordering::SeqCst), 0);
    }

    fn refuse(state: &crate::app::AppState) {
        let mut sync = state.sync.lock().unwrap();
        sync.pairing.phase = observer_model::PairingPhase::Failed;
        sync.pairing.detail = Some("journal_refused".to_owned());
    }

    #[tokio::test]
    async fn open_journal_after_a_refusal_ends_the_kept_page_and_opens_settings() {
        let state = test_app_state(None);
        refuse(&state);
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);

        let result = crate::windows::open_journal(&state, &surface, None).await;
        assert!(result.is_ok());
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_focused.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_refusal_while_the_journal_opens_leads_to_settings_and_not_to_an_error() {
        let (state, _binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let guard = state.journal_open_lock.lock().await;
        for refused in [false, true] {
            let result = crate::windows::open_journal_locked(
                &guard,
                &state,
                &surface,
                crate::windows::OpenIntent::Normal(None),
                None,
                || async { pl_transport_win::SocialJoinCapability::Unreachable },
                |_, _| async {
                    if refused {
                        refuse(&state);
                    }
                    Err(crate::windows::OpenJournalError::OpenFailed)
                },
            )
            .await;
            assert_eq!(result.is_ok(), refused);
            assert_eq!(
                surface.settings_opened.load(Ordering::SeqCst),
                usize::from(refused)
            );
            assert!(state.journal_bridge.lock().unwrap().is_none());
        }
        drop(guard);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn open_journal_while_not_paired_reports_unpaired() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::NotPaired;
        let surface = FakeJournalSurface::new();

        let result = crate::windows::open_journal(&state, &surface, None).await;
        assert!(matches!(
            result,
            Err(crate::windows::OpenJournalError::Unpaired)
        ));
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn open_journal_from_launch_and_control_while_not_paired_opens_settings() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::NotPaired;

        let launch_surface = FakeJournalSurface::new();
        crate::app::open_journal_from_launch(&state, &launch_surface, None).await;
        assert_eq!(launch_surface.settings_opened.load(Ordering::SeqCst), 1);
        assert!(launch_surface.paths.lock().unwrap().is_empty());

        let control_surface = FakeJournalSurface::new();
        open_journal_from_control(&state, &control_surface, None).await;
        assert_eq!(control_surface.settings_opened.load(Ordering::SeqCst), 1);
        assert!(control_surface.paths.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn open_journal_while_paired_focuses_existing() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);

        let result = crate::windows::open_journal(&state, &surface, None).await;
        assert!(result.is_ok());
        assert_eq!(surface.journal_focused.load(Ordering::SeqCst), 1);
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
        assert!(surface.paths.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn journal_target_waits_for_pairing_and_confirmation_then_navigates_existing_window() {
        let state = test_app_state(None);
        let root = state.sync_config.state_path.parent().unwrap();
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);
        pl_transport_win::journal_target::store(root, Some("Aa-_~090020")).unwrap();
        for phase in [
            observer_model::PairingPhase::NotPaired,
            observer_model::PairingPhase::AwaitingConfirmation,
        ] {
            state.sync.lock().unwrap().pairing.phase = phase;
            assert!(crate::windows::open_journal(&state, &surface, None)
                .await
                .is_ok());
            assert_eq!(
                pl_transport_win::journal_target::read(root)
                    .unwrap()
                    .target
                    .as_deref(),
                Some("Aa-_~090020")
            );
            assert!(surface.paths.lock().unwrap().is_empty());
        }
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_ok());
        assert_eq!(*surface.paths.lock().unwrap(), ["/app/open/Aa-_~090020"]);
        assert!(pl_transport_win::journal_target::read(root)
            .unwrap()
            .target
            .is_none());
    }

    async fn unexpected_probe() -> pl_transport_win::SocialJoinCapability {
        panic!("unexpected social status probe")
    }

    #[tokio::test]
    async fn space_invite_waits_for_pairing_then_navigates_to_the_join_screen() {
        let state = test_app_state(None);
        let root = state.sync_config.state_path.parent().unwrap();
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);
        let encoded = "at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2F3lbtb5mvqxk2c";
        let observer_model::journal_target::Ingress::Join(join) =
            observer_model::journal_target::classify(&format!(
                "solstone://social/join?space={encoded}"
            ))
        else {
            panic!("valid invite refused");
        };
        let space_ref = observer_model::journal_target::space_from_join_path(&join).unwrap();
        pl_transport_win::journal_target::store_social_join(root, &space_ref).unwrap();

        for phase in [
            observer_model::PairingPhase::NotPaired,
            observer_model::PairingPhase::AwaitingConfirmation,
        ] {
            state.sync.lock().unwrap().pairing.phase = phase;
            assert!(crate::windows::open_journal_inner_with_probe(
                &state,
                &surface,
                None,
                crate::windows::OpenIntent::SocialJoin,
                unexpected_probe,
            )
            .await
            .is_ok());
            assert!(surface.paths.lock().unwrap().is_empty());
            let held = pl_transport_win::journal_target::read_social_join(root).unwrap();
            assert_eq!(held.space_ref.as_deref(), Some(space_ref.as_str()));
            assert!(held.pending_on_pair);
        }

        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::SocialJoin,
            || async { pl_transport_win::SocialJoinCapability::Supported },
        )
        .await
        .is_ok());
        assert_eq!(
            *surface.paths.lock().unwrap(),
            [format!("/app/experiences/?join={encoded}")]
        );
        assert!(pl_transport_win::journal_target::read_social_join(root)
            .unwrap()
            .space_ref
            .is_none());
    }

    #[tokio::test]
    async fn social_join_probe_outcomes_hold_or_replay_without_blocking_normal_open() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        let root = state.sync_config.state_path.parent().unwrap();
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);
        let space_ref =
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
        let expected_join = observer_model::journal_target::join_path(space_ref);

        pl_transport_win::journal_target::store_social_join(root, space_ref).unwrap();

        // Explicit social join + NeedsUpdate (404/501): opens State A held page, keeps space_ref,
        // clears pending_on_pair so background restarts never auto-pop.
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::SocialJoin,
            || async { pl_transport_win::SocialJoinCapability::NeedsUpdate },
        )
        .await
        .is_ok());
        assert_eq!(
            *surface.paths.lock().unwrap(),
            ["/_solstone/social-join?state=needs_update"]
        );
        let held = pl_transport_win::journal_target::read_social_join(root).unwrap();
        assert_eq!(held.space_ref.as_deref(), Some(space_ref));
        assert!(!held.pending_on_pair);

        // Explicit social join + NotReady (302): opens State B held page, keeps space_ref.
        surface.paths.lock().unwrap().clear();
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::SocialJoin,
            || async { pl_transport_win::SocialJoinCapability::NotReady },
        )
        .await
        .is_ok());
        assert_eq!(
            *surface.paths.lock().unwrap(),
            ["/_solstone/social-join?state=not_ready"]
        );
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        // Explicit social join + Unreachable: opens offline page, never /app/experiences/?join=, keeps space_ref.
        surface.paths.lock().unwrap().clear();
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::SocialJoin,
            || async { pl_transport_win::SocialJoinCapability::Unreachable },
        )
        .await
        .is_ok());
        assert_eq!(
            *surface.paths.lock().unwrap(),
            ["/_solstone/offline?next=%2F"]
        );
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        // Normal `open journal` while held invite exists: 404/302/Unreachable NEVER block normal use
        // and keep the held invite on disk.
        for cap in [
            pl_transport_win::SocialJoinCapability::NeedsUpdate,
            pl_transport_win::SocialJoinCapability::NotReady,
            pl_transport_win::SocialJoinCapability::Unreachable,
        ] {
            surface.paths.lock().unwrap().clear();
            assert!(crate::windows::open_journal_inner_with_probe(
                &state,
                &surface,
                None,
                crate::windows::OpenIntent::Normal(None),
                || async move { cap },
            )
            .await
            .is_ok());
            assert!(
                surface.paths.lock().unwrap().is_empty(),
                "normal open must not block or divert for {cap:?}"
            );
            assert_eq!(
                pl_transport_win::journal_target::read_social_join(root)
                    .unwrap()
                    .space_ref
                    .as_deref(),
                Some(space_ref)
            );
        }

        // Opening a normal /app/open/... target or explicit page (/app/import/) leaves the held
        // social invite completely untouched without probing.
        pl_transport_win::journal_target::store(root, Some("Aa-_~090020")).unwrap();
        surface.paths.lock().unwrap().clear();
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::Normal(None),
            unexpected_probe,
        )
        .await
        .is_ok());
        assert_eq!(*surface.paths.lock().unwrap(), ["/app/open/Aa-_~090020"]);
        assert!(pl_transport_win::journal_target::read(root)
            .unwrap()
            .target
            .is_none());
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        surface.paths.lock().unwrap().clear();
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::Normal(Some("/app/import/")),
            unexpected_probe,
        )
        .await
        .is_ok());
        assert_eq!(*surface.paths.lock().unwrap(), ["/app/import/"]);
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        // If navigation fails on Supported, the held invite stays on disk.
        surface.paths.lock().unwrap().clear();
        surface.navigation_fails.store(true, Ordering::SeqCst);
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::Normal(None),
            || async { pl_transport_win::SocialJoinCapability::Supported },
        )
        .await
        .is_err());
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        // Normal `open journal` once probe returns Supported auto-replays the held invite and clears it.
        surface.navigation_fails.store(false, Ordering::SeqCst);
        surface.paths.lock().unwrap().clear();
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::Normal(None),
            || async { pl_transport_win::SocialJoinCapability::Supported },
        )
        .await
        .is_ok());
        assert_eq!(*surface.paths.lock().unwrap(), [expected_join]);
        assert!(pl_transport_win::journal_target::read_social_join(root)
            .unwrap()
            .space_ref
            .is_none());
    }

    #[tokio::test]
    async fn social_join_retry_discard_legacy_migration_and_page_catalog() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        let root = state.sync_config.state_path.parent().unwrap();
        let space_ref =
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
        let expected_join = observer_model::journal_target::join_path(space_ref);

        // Legacy join path stored in journal-target.json migrates through the probe rather than opening blindly.
        pl_transport_win::journal_target::store(root, Some(&expected_join)).unwrap();
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);
        assert!(crate::windows::open_journal_inner_with_probe(
            &state,
            &surface,
            None,
            crate::windows::OpenIntent::Normal(None),
            || async { pl_transport_win::SocialJoinCapability::NeedsUpdate },
        )
        .await
        .is_ok());
        assert_eq!(
            *surface.paths.lock().unwrap(),
            ["/_solstone/social-join?state=needs_update"]
        );
        assert!(pl_transport_win::journal_target::read(root)
            .unwrap()
            .target
            .is_none());
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );

        // Retry action across all probe outcomes.
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(
                root,
                || async { pl_transport_win::SocialJoinCapability::NeedsUpdate },
                |_| -> bool { panic!("must not navigate on NeedsUpdate") },
            )
            .await["outcome"],
            "needs_update"
        );
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(
                root,
                || async { pl_transport_win::SocialJoinCapability::NotReady },
                |_| -> bool { panic!("must not navigate on NotReady") },
            )
            .await["outcome"],
            "not_ready"
        );
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(
                root,
                || async { pl_transport_win::SocialJoinCapability::Unreachable },
                |_| -> bool { panic!("must not navigate on Unreachable") },
            )
            .await["outcome"],
            "unreachable"
        );
        // Failed navigation on Supported keeps held invite on disk.
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(
                root,
                || async { pl_transport_win::SocialJoinCapability::Supported },
                |_| false,
            )
            .await["outcome"],
            "unreachable"
        );
        assert_eq!(
            pl_transport_win::journal_target::read_social_join(root)
                .unwrap()
                .space_ref
                .as_deref(),
            Some(space_ref)
        );
        // Successful navigation on Supported clears held invite.
        let mut navigated = Vec::new();
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(
                root,
                || async { pl_transport_win::SocialJoinCapability::Supported },
                |path| {
                    navigated.push(path.to_owned());
                    true
                },
            )
            .await["outcome"],
            "supported"
        );
        assert_eq!(navigated, [expected_join]);
        assert!(pl_transport_win::journal_target::read_social_join(root)
            .unwrap()
            .space_ref
            .is_none());

        // Retry with no held invite reports missing.
        assert_eq!(
            crate::journal_import::retry_social_join_outcome(root, unexpected_probe, |_| -> bool {
                panic!("must not navigate when nothing is held")
            },)
            .await["outcome"],
            "missing"
        );

        // Discard clears held invite from disk.
        pl_transport_win::journal_target::store_social_join(root, space_ref).unwrap();
        assert_eq!(
            crate::journal_import::discard_social_join_outcome(root)["outcome"],
            "discarded"
        );
        assert!(pl_transport_win::journal_target::read_social_join(root)
            .unwrap()
            .space_ref
            .is_none());

        // Localized held-invite page resolves every catalog key without panicking.
        let html_a = crate::windows::social_join_page_for_target(
            "/_solstone/social-join?state=needs_update",
        );
        let html_b =
            crate::windows::social_join_page_for_target("/_solstone/social-join?state=not_ready");
        assert!(html_a.contains(r#"data-state="needs_update""#));
        assert!(html_b.contains(r#"data-state="not_ready""#));
        let body_a = html_a.split("<body>").nth(1).unwrap();
        let body_b = html_b.split("<body>").nth(1).unwrap();
        assert!(!body_a.contains("404"));
        assert!(!body_a.contains("501"));
        assert!(!body_b.contains("302"));
    }

    #[tokio::test]
    async fn open_journal_retry_uses_the_target_retained_after_navigation_failure() {
        let state = test_app_state(None);
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        let root = state.sync_config.state_path.parent().unwrap();
        let surface = FakeJournalSurface::new();
        surface.focus_returns.store(true, Ordering::SeqCst);
        surface.navigation_fails.store(true, Ordering::SeqCst);
        pl_transport_win::journal_target::store(root, Some("retry~123456")).unwrap();
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_err());
        assert_eq!(
            pl_transport_win::journal_target::read(root)
                .unwrap()
                .target
                .as_deref(),
            Some("retry~123456")
        );
        surface.navigation_fails.store(false, Ordering::SeqCst);
        crate::tray::open_journal_from_menu(&state, &surface, None).await;
        assert_eq!(
            *surface.paths.lock().unwrap(),
            ["/app/open/retry~123456", "/app/open/retry~123456"]
        );
        assert!(pl_transport_win::journal_target::read(root)
            .unwrap()
            .target
            .is_none());
    }

    #[tokio::test]
    async fn answer_pairing_reject_and_cancel_close_journal_surface() {
        let surface = FakeJournalSurface::new();
        for (index, action) in ["reject", "cancel"].into_iter().enumerate() {
            let (state, binding, stop, server) = native_rejection_fixture().await;
            crate::ipc::answer_pairing_surface(&surface, &state, binding, action.into())
                .await
                .unwrap();
            let _ = stop.send(());
            assert!(
                server.await.unwrap() > 0,
                "controlled retirement refusal did not run"
            );
            assert_eq!(surface.journal_closed.load(Ordering::SeqCst), index + 1);
            assert!(
                pl_transport_win::PairedState::load(&state.sync_config.state_path)
                    .unwrap()
                    .credential
                    .is_none()
            );
            assert!(state.credential_access.lock().await.is_none());
        }
    }

    #[tokio::test]
    async fn answer_pairing_without_durable_authority_does_not_close_surface() {
        let state = test_app_state(None);
        let binding = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.phase = observer_model::PairingPhase::AwaitingConfirmation;
            sync.pairing.binding = binding.into();
        }
        let surface = FakeJournalSurface::new();
        crate::ipc::answer_pairing_surface(&surface, &state, binding.into(), "reject".into())
            .await
            .unwrap();
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 0);
    }

    fn signing_ca() -> (rcgen::Certificate, KeyPair) {
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages.push(KeyUsagePurpose::DigitalSignature);
        params.key_usages.push(KeyUsagePurpose::KeyCertSign);
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = params.self_signed(&key).unwrap();
        (cert, key)
    }

    /// The certificate the fake journal presents on the pairing connection. The
    /// pairing link pins it, so it is self-signed, and it is a server leaf: the
    /// pin verifier checks it as an end-entity certificate, which a CA is not.
    fn journal_tls_leaf() -> (rcgen::Certificate, KeyPair) {
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = params.self_signed(&key).unwrap();
        (cert, key)
    }

    fn server_config(
        cert: &rcgen::Certificate,
        key: &rcgen::KeyPair,
        client_ca: Option<&rcgen::Certificate>,
    ) -> rustls::ServerConfig {
        let cert_der = rustls::pki_types::CertificateDer::from(cert.der().to_vec());
        let key_der = rustls::pki_types::PrivateKeyDer::Pkcs8(
            rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()),
        );
        let provider = Arc::new({
            #[allow(deprecated)]
            {
                rustls::crypto::ring::default_provider()
            }
        });
        let builder = rustls::ServerConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap();
        let builder = if let Some(ca) = client_ca {
            let mut roots = rustls::RootCertStore::empty();
            roots
                .add(rustls::pki_types::CertificateDer::from(ca.der().to_vec()))
                .unwrap();
            let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
                Arc::new(roots),
                provider,
            )
            .build()
            .unwrap();
            builder.with_client_cert_verifier(verifier)
        } else {
            builder.with_no_client_auth()
        };
        builder.with_single_cert(vec![cert_der], key_der).unwrap()
    }

    #[cfg(all(windows, feature = "spl2"))]
    #[tokio::test]
    async fn new_invitation_over_legacy_pairing_returns_already_paired_without_changes() {
        let (state, binding) = native_browser_fixture().await;
        let before = std::fs::read(&state.sync_config.state_path).unwrap();
        let route = spl_core::pairlink::v2::Route::Direct {
            addresses: vec![std::net::Ipv4Addr::LOCALHOST],
            port: 5015,
        };
        let invitation = spl_core::pairlink::v2::encode(&route, [3; 16], &[4; 32]).unwrap();
        let link = format!("https://go.solstone.app/p#{}", invitation.expose());
        let surface = FakeJournalSurface::new();
        let result = Box::pin(crate::ipc::pair_session(&surface, &state, link)).await;
        assert_eq!(result.unwrap_err(), "already_paired");
        assert_eq!(
            before,
            std::fs::read(&state.sync_config.state_path).unwrap()
        );
        assert_eq!(state.sync.lock().unwrap().pairing.binding, binding);
        assert!(state.credential_access.lock().await.is_some());
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn non_https_06_refuses_before_routing_or_changing_existing_pairing() {
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let before = std::fs::read(&state.sync_config.state_path).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let mut blob = vec![0x06];
        blob.extend_from_slice(&[0xa1; 8]);
        blob.push(1);
        blob.extend_from_slice(&[0xb2; 16]);
        blob.push(u8::try_from(origin.len()).unwrap());
        blob.extend_from_slice(origin.as_bytes());
        let fragment = spl_core::crockford::encode(&blob);
        let desktop = pl_transport_win::pairing::normalize_desktop_link(&format!(
            "solstone://pair#{fragment}"
        ))
        .unwrap();
        for link in [desktop, fragment] {
            tokio::select! {
                result = Box::pin(crate::ipc::pair_session(&surface, &state, link)) => {
                    assert_eq!(result.unwrap_err(), "insecure_relay");
                }
                _ = listener.accept() => panic!("unexpected dial"),
            }
        }
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        assert_eq!(
            before,
            std::fs::read(&state.sync_config.state_path).unwrap()
        );
        assert_eq!(state.sync.lock().unwrap().pairing.binding, binding);
        assert!(state.credential_access.lock().await.is_some());
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 0);
    }

    fn direct_pair_link(port: u16, ca_fp_prefix: &[u8]) -> String {
        let mut blob = vec![0x04, 0x01, 127, 0, 0, 1];
        blob.extend_from_slice(&port.to_be_bytes());
        blob.extend(0u8..16);
        blob.extend_from_slice(ca_fp_prefix);
        format!(
            "https://go.solstone.app/p#{}",
            spl_core::crockford::encode(&blob)
        )
    }

    async fn read_framed_request(
        tls: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    ) -> (u32, Vec<u8>) {
        let mut decoder = FrameDecoder::new();
        let mut request = Vec::new();
        let mut stream_id = 1u32;
        let mut closed = false;
        let mut buf = [0u8; 4096];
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
        (stream_id, request)
    }

    fn request_body(request: &[u8]) -> serde_json::Value {
        let text = String::from_utf8_lossy(request);
        let body = text.split("\r\n\r\n").nth(1).unwrap_or("");
        serde_json::from_str(body).unwrap()
    }

    /// The chain entry and journal id a pair response owes the certificate the
    /// link pinned.
    fn pinned_identity(pinned: &rcgen::Certificate) -> (String, String) {
        let spki = spl_core::ca::extract_spki_der(pinned.der()).unwrap();
        (
            pinned.pem(),
            spl_core::relay_window::jid_from_spki(&spki).unwrap(),
        )
    }

    async fn serve_pair_and_unavailable_identity(
        listener: TcpListener,
        acceptors: (TlsAcceptor, TlsAcceptor),
        signing_cert: rcgen::Certificate,
        signing_key: KeyPair,
        pinned: (String, String),
    ) {
        let (acceptor, identity_acceptor) = acceptors;
        let (tcp, _) = listener.accept().await.unwrap();
        let mut tls = acceptor.accept(tcp).await.unwrap();
        let (stream_id, request) = read_framed_request(&mut tls).await;
        let body_json = request_body(&request);
        let body_obj = body_json.as_object().unwrap();
        let csr = body_obj.get("csr").unwrap().as_str().unwrap();
        let client_cert = CertificateSigningRequestParams::from_pem(csr)
            .unwrap()
            .signed_by(&signing_cert, &signing_key)
            .unwrap();

        let response_body = serde_json::to_vec(&serde_json::json!({
            "client_cert": client_cert.pem(),
            "ca_chain": [pinned.0, signing_cert.pem()],
            "instance_id": pinned.1,
            "home_label": "fixture home",
            "fingerprint": format!("sha256:{}", spl_core::ca::sha256_hex(client_cert.der())),
            "home_attestation": "fixture-attestation",
            "local_endpoints": [{"ip": "192.0.2.10", "port": 7657, "scope": "lan"}],
        }))
        .unwrap();

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            response_body.len(),
            String::from_utf8_lossy(&response_body)
        );
        let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
        tls.write_all(&frame.encode().unwrap()).await.unwrap();
        tls.flush().await.unwrap();
        let _ = tls.shutdown().await;
        drop(tls);

        // These lifecycle tests retain the real all-loopback session::pair path.
        // Serve an authenticated identity miss instead of depending on the OS's
        // connect-refusal/retry budget to finish inside their five-second bound.
        let (tcp, _) = listener.accept().await.unwrap();
        let mut tls = identity_acceptor.accept(tcp).await.unwrap();
        let presented = tls
            .get_ref()
            .1
            .peer_certificates()
            .expect("client certificate required");
        assert_eq!(presented[0].as_ref(), client_cert.der().as_ref());
        let (stream_id, request) = read_framed_request(&mut tls).await;
        assert!(String::from_utf8_lossy(&request)
            .starts_with(&format!("GET {} ", observer_contract::IDENTITY_PATH,)));
        let response = b"HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";
        let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.to_vec());
        tls.write_all(&frame.encode().unwrap()).await.unwrap();
        tls.flush().await.unwrap();
        let _ = tls.shutdown().await;
    }

    #[tokio::test]
    async fn pairing_and_open_journal_interleaving_is_bounded() {
        let probe = Arc::new(crate::windows::OpenPairProbe::new());
        let state = Arc::new(test_app_state(Some(probe.clone())));
        state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        let surface = Arc::new(FakeJournalSurface::new());

        let (signing_cert, signing_key) = signing_ca();
        let (server_cert, server_key) = journal_tls_leaf();
        let server_pin = spl_core::ca::sha256(server_cert.der())[..16].to_vec();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(&server_cert, &server_key, None)));
        let identity_acceptor = TlsAcceptor::from(Arc::new(server_config(
            &server_cert,
            &server_key,
            Some(&signing_cert),
        )));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let pair_server = tokio::spawn(serve_pair_and_unavailable_identity(
            listener,
            (acceptor, identity_acceptor),
            signing_cert,
            signing_key,
            pinned_identity(&server_cert),
        ));
        let link = direct_pair_link(port, &server_pin);

        let state_open = state.clone();
        let surface_open = surface.clone();
        let open_task = tokio::spawn(async move {
            crate::windows::open_journal(&state_open, &*surface_open, None).await
        });

        probe.open_holds.notified().await;

        let state_pair = state.clone();
        let surface_pair = surface.clone();
        let link_clone = link.clone();
        let pair_task = tokio::spawn(async move {
            crate::ipc::pair_session(&*surface_pair, &state_pair, link_clone).await
        });

        probe.pair_at_lock.notified().await;
        probe.release_pair.notify_one();
        while !probe.pair_entered_lock.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
        probe.release_open.notify_one();

        let joined = tokio::time::timeout(PAIRING_TEST_BOUND, async {
            let (pair_res, open_res, server_res) = tokio::join!(pair_task, open_task, pair_server);
            (pair_res.unwrap(), open_res.unwrap(), server_res.unwrap())
        })
        .await;

        assert!(
            joined.is_ok(),
            "interleaving did not finish within the pairing test bound"
        );
        let (pair_res, open_res, _) = joined.unwrap();
        assert!(pair_res.is_ok());
        match open_res {
            Err(crate::windows::OpenJournalError::Unpaired) => {}
            _ => panic!("expected OpenJournalError::Unpaired"),
        }
    }

    #[tokio::test]
    async fn pairing_success_closes_journal_surface_twin() {
        let state = Arc::new(test_app_state(None));
        let surface = Arc::new(FakeJournalSurface::new());

        let (signing_cert, signing_key) = signing_ca();
        let (server_cert, server_key) = journal_tls_leaf();
        let server_pin = spl_core::ca::sha256(server_cert.der())[..16].to_vec();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(&server_cert, &server_key, None)));
        let identity_acceptor = TlsAcceptor::from(Arc::new(server_config(
            &server_cert,
            &server_key,
            Some(&signing_cert),
        )));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let pair_server = tokio::spawn(serve_pair_and_unavailable_identity(
            listener,
            (acceptor, identity_acceptor),
            signing_cert,
            signing_key,
            pinned_identity(&server_cert),
        ));
        let link = direct_pair_link(port, &server_pin);

        let state_pair = state.clone();
        let surface_pair = surface.clone();
        let pair_task = tokio::spawn(async move {
            crate::ipc::pair_session(&*surface_pair, &state_pair, link).await
        });

        let joined = tokio::time::timeout(PAIRING_TEST_BOUND, async {
            let (pair_res, server_res) = tokio::join!(pair_task, pair_server);
            (pair_res.unwrap(), server_res.unwrap())
        })
        .await;

        assert!(
            joined.is_ok(),
            "pairing did not finish within the pairing test bound"
        );
        let (pair_res, _) = joined.unwrap();
        assert!(pair_res.is_ok());
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn pairing_success_clears_the_link_it_used() {
        let state = Arc::new(test_app_state(None));
        let surface = Arc::new(FakeJournalSurface::new());

        let (signing_cert, signing_key) = signing_ca();
        let (server_cert, server_key) = journal_tls_leaf();
        let server_pin = spl_core::ca::sha256(server_cert.der())[..16].to_vec();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(&server_cert, &server_key, None)));
        let identity_acceptor = TlsAcceptor::from(Arc::new(server_config(
            &server_cert,
            &server_key,
            Some(&signing_cert),
        )));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let pair_server = tokio::spawn(serve_pair_and_unavailable_identity(
            listener,
            (acceptor, identity_acceptor),
            signing_cert,
            signing_key,
            pinned_identity(&server_cert),
        ));
        let link = direct_pair_link(port, &server_pin);
        let data_root = state.sync_config.state_path.parent().unwrap().to_path_buf();
        pl_transport_win::draft::write_draft_if_allowed(&data_root, &link, false, false).unwrap();

        let state_pair = state.clone();
        let surface_pair = surface.clone();
        let link_pair = link.clone();
        let pair_task = tokio::spawn(async move {
            crate::ipc::pair_session(&*surface_pair, &state_pair, link_pair).await
        });

        let joined = tokio::time::timeout(PAIRING_TEST_BOUND, async {
            let (pair_res, server_res) = tokio::join!(pair_task, pair_server);
            (pair_res.unwrap(), server_res.unwrap())
        })
        .await;

        assert!(
            joined.is_ok(),
            "pairing did not finish within the pairing test bound"
        );
        let (pair_res, _) = joined.unwrap();
        assert!(pair_res.is_ok());
        assert_eq!(pl_transport_win::draft::read_draft(&data_root), None);
    }
    async fn native_browser_fixture() -> (crate::app::AppState, String) {
        native_browser_fixture_at(pl_transport_win::credential::EndpointAddr {
            host: "127.0.0.1".into(),
            port: 1,
        })
        .await
    }

    async fn native_browser_fixture_at(
        endpoint: pl_transport_win::credential::EndpointAddr,
    ) -> (crate::app::AppState, String) {
        let state = test_app_state(None);
        let generated = rcgen::generate_simple_self_signed(vec!["spl.local".into()]).unwrap();
        let credential = pl_transport_win::credential::Credential {
            client_key_pem: generated.key_pair.serialize_pem(),
            client_cert_pem: generated.cert.pem(),
            ca_chain_pem: vec![generated.cert.pem()],
            ca_fp_prefix: spl_core::ca::sha256(generated.cert.der())[..16].to_vec(),
            instance_id: "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into(),
            home_label: "journal".into(),
            endpoints: vec![endpoint],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let binding =
            pl_transport_win::ack::JournalIdentity::from_credential(&credential).client_cert_sha256;
        let paired = pl_transport_win::credential::PairedState {
            credential: Some(credential),
            setup_activation: Some(pl_transport_win::credential::SetupActivation {
                handoff_id: "11111111-1111-4111-8111-111111111111".into(),
                binding: binding.clone(),
            }),
            ..Default::default()
        };
        paired.save(&state.sync_config.state_path).unwrap();
        *state.sync_config.confirmation.lock().unwrap() = binding.clone();
        let access = pl_transport_win::CredentialAccess::bind(
            &paired,
            &state.sync_config,
            state.sync.clone(),
            None,
        )
        .unwrap();
        *state.credential_access.lock().await = Some(access);
        {
            let mut sync = state.sync.lock().unwrap();
            sync.pairing.phase = observer_model::PairingPhase::Paired;
            sync.pairing.binding = binding.clone();
            sync.pairing.setup_browser_ready = true;
        }
        {
            let mut setup = state.setup.lock().unwrap();
            setup.set_root(state.sync_config.state_path.parent().unwrap().to_owned());
            assert!(setup.set_wizard_step(observer_model::setup::WizardStep::Connection));
        }
        (state, binding)
    }

    async fn native_rejection_fixture() -> (
        crate::app::AppState,
        String,
        tokio::sync::oneshot::Sender<()>,
        tokio::task::JoinHandle<usize>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (stop, mut stopped) = tokio::sync::oneshot::channel();
        let port = listener.local_addr().unwrap().port();
        // Keep the listener alive across the transport's retry backoff. Every
        // attempt reaches this controlled refusal, never a Windows port race.
        let server = tokio::spawn(async move {
            let mut accepted = 0;
            loop {
                tokio::select! {
                    _ = &mut stopped => break,
                    connection = listener.accept() => {
                        let (stream, _) = connection.unwrap();
                        accepted += 1;
                        drop(stream);
                    }
                }
            }
            accepted
        });
        let (state, binding) =
            native_browser_fixture_at(pl_transport_win::credential::EndpointAddr {
                host: "127.0.0.1".into(),
                port,
            })
            .await;
        state.sync.lock().unwrap().pairing.phase =
            observer_model::PairingPhase::AwaitingConfirmation;
        state.sync_config.confirmation.lock().unwrap().clear();
        (state, binding, stop, server)
    }

    #[tokio::test]
    async fn handoff_overlay_keeps_completed_h1_retired_and_offers_fresh_h2_without_pairing() {
        let (state, binding) = native_browser_fixture().await;
        let root = state.sync_config.state_path.parent().unwrap();
        let h1 = "11111111-1111-4111-8111-111111111111";
        let h2 = "22222222-2222-4222-8222-222222222222";
        let mailbox = |id: &str| pl_transport_win::handoff::SetupHandoffMailbox {
            expires_at_unix_ms: u64::MAX,
            schema: observer_contract::MAILBOX_SCHEMA.into(),
            handoff_id: id.into(),
            step: observer_contract::HANDOFF_REQUIRED_STEP,
            expected_instance_id: "journal-h2".into(),
            expected_ca_fingerprint: "ab".repeat(32),
            pairing_link: direct_pair_link(1, &[0xab; 16]),
        };
        let write = |id: &str| {
            std::fs::write(
                root.join(observer_contract::MAILBOX_FILE_NAME),
                serde_json::to_vec(&mailbox(id)).unwrap(),
            )
            .unwrap();
        };
        let refresh = || {
            crate::app::update_handoff_overlay_enabled(
                root,
                &state.sync,
                &state.setup,
                &state.pairing_admission,
            );
            state.setup.lock().unwrap().projection()
        };
        write(h1);
        let current = refresh();
        assert_eq!(current.handoff_id.as_deref(), Some(h1));
        assert!(!current.handoff_new_connection);

        pl_transport_win::PairedState::mark_setup_browser_opened(
            &state.sync_config.state_path,
            &binding,
        )
        .unwrap();
        state.sync.lock().unwrap().pairing.setup_browser_ready = false;
        let finished = refresh();
        assert!(finished.handoff_id.is_none());
        assert!(!finished.handoff_new_connection);
        write(h1);
        let replay = refresh();
        assert!(replay.handoff_id.is_none());
        assert!(!replay.handoff_new_connection);
        write(h2);
        let next = refresh();
        assert_eq!(next.handoff_id.as_deref(), Some(h2));
        assert!(next.handoff_new_connection);
        assert!(!next.handoff_expired);
        {
            let sync = state.sync.lock().unwrap();
            assert_eq!(sync.pairing.phase, observer_model::PairingPhase::Paired);
            assert_eq!(sync.pairing.binding, binding);
        }
        let saved = pl_transport_win::PairedState::load(&state.sync_config.state_path).unwrap();
        assert_eq!(saved.setup_activation.unwrap().handoff_id, h1);
        assert!(saved.setup_browser_opened);

        std::fs::write(&state.sync_config.state_path, b"unreadable authority").unwrap();
        let unavailable = refresh();
        assert!(!unavailable.handoff_new_connection);
        assert!(unavailable.handoff_persist_failed);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn handoff_overlay_requires_consistent_activation_but_allows_ordinary_incumbent() {
        let (state, _) = native_browser_fixture().await;
        let root = state.sync_config.state_path.parent().unwrap();
        let progress = pl_transport_win::handoff::SetupHandoffProgress {
            expires_at_unix_ms: u64::MAX,
            schema: observer_contract::PROGRESS_SCHEMA.into(),
            handoff_id: "22222222-2222-4222-8222-222222222222".into(),
            expected_instance_id: "journal-h2".into(),
            expected_ca_fingerprint: "ab".repeat(32),
            pairing_link: direct_pair_link(1, &[0xab; 16]),
            accepted_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
        };
        std::fs::write(
            root.join(observer_contract::PROGRESS_FILE_NAME),
            serde_json::to_vec(&progress).unwrap(),
        )
        .unwrap();
        let saved_bytes = std::fs::read(&state.sync_config.state_path).unwrap();
        let mut raw: serde_json::Value = serde_json::from_slice(&saved_bytes).unwrap();
        raw["setup_activation"]["binding"] = "another-binding".into();
        std::fs::write(
            &state.sync_config.state_path,
            serde_json::to_vec(&raw).unwrap(),
        )
        .unwrap();
        crate::app::update_handoff_overlay_enabled(
            root,
            &state.sync,
            &state.setup,
            &state.pairing_admission,
        );
        let inconsistent = state.setup.lock().unwrap().projection();
        assert!(!inconsistent.handoff_new_connection);
        assert!(inconsistent.handoff_persist_failed);

        raw["setup_activation"] = serde_json::Value::Null;
        std::fs::write(
            &state.sync_config.state_path,
            serde_json::to_vec(&raw).unwrap(),
        )
        .unwrap();
        crate::app::update_handoff_overlay_enabled(
            root,
            &state.sync,
            &state.setup,
            &state.pairing_admission,
        );
        let ordinary = state.setup.lock().unwrap().projection();
        assert!(ordinary.handoff_new_connection);
        assert!(!ordinary.handoff_persist_failed);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn a_connect_attempt_publishes_what_the_handed_over_link_is_now() {
        let (state, _) = native_browser_fixture().await;
        let root = state.sync_config.state_path.parent().unwrap();
        let h1 = "11111111-1111-4111-8111-111111111111";
        let progress = pl_transport_win::handoff::SetupHandoffProgress {
            expires_at_unix_ms: u64::MAX,
            schema: observer_contract::PROGRESS_SCHEMA.into(),
            handoff_id: h1.into(),
            expected_instance_id: "journal-h1".into(),
            expected_ca_fingerprint: "ab".repeat(32),
            pairing_link: direct_pair_link(1, &[0xab; 16]),
            accepted_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
        };
        std::fs::write(
            root.join(observer_contract::PROGRESS_FILE_NAME),
            serde_json::to_vec(&progress).unwrap(),
        )
        .unwrap();
        // What was published before this link connected, when it was still for a new one.
        state
            .setup
            .lock()
            .unwrap()
            .set_handoff_overlay(observer_model::HandoffOverlay {
                handoff_id: Some(h1.into()),
                handoff_new_connection: true,
                ..Default::default()
            });

        // A press made from that stale page is refused before it dials anything.
        assert!(crate::ipc::connect_native_handoff_surface(
            &FakeJournalSurface::new(),
            &state,
            h1.into(),
            progress.accepted_unix_ms + 1,
        )
        .await
        .is_err());

        let published = state.health.lock().unwrap().setup.clone();
        assert_eq!(published.handoff_id.as_deref(), Some(h1));
        assert!(!published.handoff_new_connection);
        stop_native_browser(&state).await;
    }

    async fn stop_native_browser(state: &crate::app::AppState) {
        let bridge = state.journal_bridge.lock().unwrap().take();
        if let Some(bridge) = bridge {
            bridge.shutdown_and_wait().await;
        }
        let _ = std::fs::remove_dir_all(state.sync_config.state_path.parent().unwrap());
    }

    fn url_port_and_target(url: &str) -> (u16, String) {
        let rest = url
            .strip_prefix("http://127.0.0.1:")
            .expect("loopback bridge URL");
        let (port, path) = rest.split_once('/').expect("bridge URL path");
        (port.parse().expect("bridge port"), format!("/{path}"))
    }

    async fn loopback_http_get_no_cookie(port: u16, target: &str) -> String {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect to loopback bridge");
        let req =
            format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        tokio::time::timeout(
            Duration::from_secs(5),
            tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut buf),
        )
        .await
        .expect("bridge HTTP response before timeout")
        .unwrap();
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn setup_first_open_mints_single_use_one_time_token_and_rejects_cap_and_replay() {
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let root = state.sync_config.state_path.parent().unwrap();
        let h1 = "11111111-1111-4111-8111-111111111111";
        let mailbox = pl_transport_win::handoff::SetupHandoffMailbox {
            expires_at_unix_ms: u64::MAX,
            schema: observer_contract::MAILBOX_SCHEMA.into(),
            handoff_id: h1.into(),
            step: observer_contract::HANDOFF_REQUIRED_STEP,
            expected_instance_id: "journal-h1".into(),
            expected_ca_fingerprint: "ab".repeat(32),
            pairing_link: direct_pair_link(1, &[0xab; 16]),
        };
        std::fs::write(
            root.join(observer_contract::MAILBOX_FILE_NAME),
            serde_json::to_vec(&mailbox).unwrap(),
        )
        .unwrap();

        let captured_url = std::sync::Mutex::new(None::<String>);
        crate::ipc::open_setup_journal_with(&surface, &state, &binding, |url| {
            *captured_url.lock().unwrap() = Some(url.to_string());
            Ok(())
        })
        .await
        .unwrap();

        let url = captured_url.lock().unwrap().clone().expect("window opened");
        assert!(url.starts_with("http://127.0.0.1:"), "url={url}");
        assert!(
            url.contains("/_bridge/bootstrap?token="),
            "expected one-time token URL, got {url}"
        );
        assert!(
            !url.contains("cap="),
            "must never emit static cap query: {url}"
        );

        let (port, target) = url_port_and_target(&url);
        let bridge_port = state
            .journal_bridge
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .port();
        assert_eq!(port, bridge_port);

        // First cookie-free GET consumes the one-time token and sets the capability cookie.
        let first = loopback_http_get_no_cookie(port, &target).await;
        let first_lower = first.to_ascii_lowercase();
        assert!(first.starts_with("HTTP/1.1 302 "), "first={first:?}");
        assert!(
            first_lower.contains("\r\nset-cookie:"),
            "missing Set-Cookie: {first:?}"
        );

        // Cookie-free replay of the exact same one-time token URL must be rejected.
        let replay = loopback_http_get_no_cookie(port, &target).await;
        let replay_lower = replay.to_ascii_lowercase();
        assert!(replay.starts_with("HTTP/1.1 403 "), "replay={replay:?}");
        assert!(
            !replay_lower.contains("\r\nset-cookie:"),
            "replay set cookie: {replay:?}"
        );

        // Cookie-free static capability probe must also be rejected.
        let static_probe = loopback_http_get_no_cookie(port, "/_bridge/bootstrap?cap=probe").await;
        let probe_lower = static_probe.to_ascii_lowercase();
        assert!(
            static_probe.starts_with("HTTP/1.1 403 "),
            "probe={static_probe:?}"
        );
        assert!(
            !probe_lower.contains("\r\nset-cookie:"),
            "probe set cookie: {static_probe:?}"
        );

        assert!(
            pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        assert!(!state.sync.lock().unwrap().pairing.setup_browser_ready);
        let proj = state.setup.lock().unwrap().projection();
        assert_eq!(proj.wizard, observer_model::setup::WizardStep::Done);
        assert!(proj.handoff_id.is_none());
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn native_browser_open_failure_and_stale_binding_leave_completion_pending() {
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let opens = AtomicUsize::new(0);
        let failed_port = std::sync::Mutex::new(None::<u16>);
        assert!(
            crate::ipc::open_setup_journal_with(&surface, &state, "", |_| {
                opens.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await
            .is_err()
        );
        assert!(
            crate::ipc::open_setup_journal_with(&surface, &state, "stale", |_| {
                opens.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await
            .is_err()
        );
        let err = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |url| {
            let (port, _) = url_port_and_target(url);
            *failed_port.lock().unwrap() = Some(port);
            opens.fetch_add(1, Ordering::SeqCst);
            Err("window refused".into())
        })
        .await
        .unwrap_err();
        assert_eq!(
            crate::ipc::setup_journal_error_token(&err),
            "setup_browser_failed"
        );
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
        let port = failed_port.lock().unwrap().expect("captured port");
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_err(),
            "bridge port {port} stayed open after window launch failure"
        );
        assert!(
            !pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        assert!(state.sync.lock().unwrap().pairing.setup_browser_ready);
        assert!(state.journal_bridge.lock().unwrap().is_none());
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Connection
        );
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn setup_first_open_pre_launch_guards_refuse_without_side_effects() {
        // 1. Unfinished wizard step (Mic).
        {
            let (state, binding) = native_browser_fixture().await;
            let surface = FakeJournalSurface::new();
            state
                .setup
                .lock()
                .unwrap()
                .set_wizard_step(observer_model::setup::WizardStep::Mic);
            let opens = AtomicUsize::new(0);
            assert!(
                crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .await
                .is_err()
            );
            assert_eq!(opens.load(Ordering::SeqCst), 0);
            assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
            assert!(state.journal_bridge.lock().unwrap().is_none());
            assert_eq!(
                state.setup.lock().unwrap().projection().wizard,
                observer_model::setup::WizardStep::Mic
            );
            stop_native_browser(&state).await;
        }

        // 2. Closed confirmation gate (!gate_open()), both at ipc guard and inside open_journal_locked.
        {
            let (state, binding) = native_browser_fixture().await;
            let surface = FakeJournalSurface::new();
            state.sync_config.confirmation.lock().unwrap().clear();
            let paired =
                pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                    .unwrap();
            let unconfirmed_access = pl_transport_win::CredentialAccess::bind(
                &paired,
                &state.sync_config,
                state.sync.clone(),
                None,
            )
            .unwrap();
            assert!(!unconfirmed_access.client_slot().load().gate_open());
            *state.credential_access.lock().await = Some(unconfirmed_access);
            let opens = AtomicUsize::new(0);
            assert!(
                crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .await
                .is_err()
            );
            assert_eq!(opens.load(Ordering::SeqCst), 0);
            assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
            assert!(state.journal_bridge.lock().unwrap().is_none());

            // Also confirm open_journal_locked itself suppresses open_settings on expected_binding.
            let guard = state.journal_open_lock.lock().await;
            let locked = crate::windows::open_journal_locked(
                &guard,
                &state,
                &surface,
                crate::windows::OpenIntent::Normal(None),
                Some(&binding),
                || async { pl_transport_win::SocialJoinCapability::Unreachable },
                |_, _| async {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(crate::windows::LaunchOutcome::Opened)
                },
            )
            .await;
            drop(guard);
            assert!(matches!(
                locked,
                Err(crate::windows::OpenJournalError::ConnectionChanged)
            ));
            assert_eq!(opens.load(Ordering::SeqCst), 0);
            assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
            assert!(state.journal_bridge.lock().unwrap().is_none());
            stop_native_browser(&state).await;
        }

        // 3. Missing setup_activation, mismatched setup_activation, and active retirement_intent.
        for case in [
            "missing_activation",
            "mismatched_activation",
            "retirement_intent",
        ] {
            let (state, binding) = native_browser_fixture().await;
            let surface = FakeJournalSurface::new();
            let mut paired =
                pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                    .unwrap();
            match case {
                "missing_activation" => paired.setup_activation = None,
                "mismatched_activation" => {
                    paired.setup_activation.as_mut().unwrap().binding = "other-binding".into();
                }
                "retirement_intent" => {
                    paired.retirement_intent =
                        Some(pl_transport_win::credential::RetirementIntent {
                            schema: 1,
                            operation_id: "op-1".into(),
                            phase: pl_transport_win::credential::RetirementPhase::Prepared,
                            owner_generation: [0u8; 32],
                            access_mutation_generation: 1,
                            client_id: "client-1".into(),
                            credential: paired.credential.clone().unwrap(),
                        });
                }
                _ => unreachable!(),
            }
            paired.save(&state.sync_config.state_path).unwrap();
            let opens = AtomicUsize::new(0);
            let res = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                opens.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await;
            assert!(res.is_err(), "case {case} must refuse");
            assert_eq!(opens.load(Ordering::SeqCst), 0, "case {case}");
            assert_eq!(
                surface.settings_opened.load(Ordering::SeqCst),
                0,
                "case {case}"
            );
            assert!(
                state.journal_bridge.lock().unwrap().is_none(),
                "case {case}"
            );
            assert!(
                !pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                    .unwrap()
                    .setup_browser_opened,
                "case {case}"
            );
            assert_eq!(
                state.setup.lock().unwrap().projection().wizard,
                observer_model::setup::WizardStep::Connection,
                "case {case}"
            );
            stop_native_browser(&state).await;
        }

        // 4. Active refusal_stop() from TLS client-cert rejection refuses with 0 launches.
        {
            #[derive(Debug)]
            struct AccessDeniedVerifier;
            impl rustls::server::danger::ClientCertVerifier for AccessDeniedVerifier {
                fn root_hint_subjects(&self) -> &[rustls::DistinguishedName] {
                    &[]
                }
                fn verify_client_cert(
                    &self,
                    _end_entity: &rustls::pki_types::CertificateDer<'_>,
                    _intermediates: &[rustls::pki_types::CertificateDer<'_>],
                    _now: rustls::pki_types::UnixTime,
                ) -> Result<rustls::server::danger::ClientCertVerified, rustls::Error>
                {
                    Err(rustls::Error::InvalidCertificate(
                        rustls::CertificateError::ApplicationVerificationFailure,
                    ))
                }
                fn verify_tls12_signature(
                    &self,
                    _message: &[u8],
                    _cert: &rustls::pki_types::CertificateDer<'_>,
                    _dss: &rustls::DigitallySignedStruct,
                ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error>
                {
                    Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
                }
                fn verify_tls13_signature(
                    &self,
                    _message: &[u8],
                    _cert: &rustls::pki_types::CertificateDer<'_>,
                    _dss: &rustls::DigitallySignedStruct,
                ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error>
                {
                    Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
                }
                fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
                    #[allow(deprecated)]
                    rustls::crypto::ring::default_provider()
                        .signature_verification_algorithms
                        .supported_schemes()
                }
            }

            let (server_cert, server_key) = journal_tls_leaf();
            let cert_der = rustls::pki_types::CertificateDer::from(server_cert.der().to_vec());
            let key_der = rustls::pki_types::PrivateKeyDer::Pkcs8(
                rustls::pki_types::PrivatePkcs8KeyDer::from(server_key.serialize_der()),
            );
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let cfg = rustls::ServerConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_client_cert_verifier(Arc::new(AccessDeniedVerifier))
                .with_single_cert(vec![cert_der], key_der)
                .unwrap();
            let acceptor = TlsAcceptor::from(Arc::new(cfg));
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
            let server = tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = &mut stop_rx => break,
                        accepted = listener.accept() => {
                            if let Ok((tcp, _)) = accepted {
                                let acceptor = acceptor.clone();
                                tokio::spawn(async move {
                                    if let Err((_, mut io)) =
                                        acceptor.accept(tcp).into_fallible().await
                                    {
                                        let _ = io.shutdown().await;
                                        let mut discard = [0_u8; 4096];
                                        let _ = tokio::time::timeout(
                                            Duration::from_secs(2),
                                            async {
                                                while matches!(
                                                    tokio::io::AsyncReadExt::read(
                                                        &mut io,
                                                        &mut discard
                                                    )
                                                    .await,
                                                    Ok(count) if count > 0
                                                ) {}
                                            },
                                        )
                                        .await;
                                    }
                                });
                            }
                        }
                    }
                }
            });
            let state = test_app_state(None);
            let client_generated =
                rcgen::generate_simple_self_signed(vec!["observer".to_string()]).unwrap();
            let credential = pl_transport_win::credential::Credential {
                client_key_pem: client_generated.key_pair.serialize_pem(),
                client_cert_pem: client_generated.cert.pem(),
                ca_chain_pem: vec![server_cert.pem()],
                ca_fp_prefix: spl_core::ca::sha256(server_cert.der())[..16].to_vec(),
                instance_id: "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into(),
                home_label: "journal".into(),
                endpoints: vec![pl_transport_win::credential::EndpointAddr {
                    host: "127.0.0.1".into(),
                    port,
                }],
                relay_origin: None,
                device_token: None,
                device_token_expires_at: None,
            };
            let binding = pl_transport_win::ack::JournalIdentity::from_credential(&credential)
                .client_cert_sha256;
            let paired = pl_transport_win::credential::PairedState {
                credential: Some(credential),
                setup_activation: Some(pl_transport_win::credential::SetupActivation {
                    handoff_id: "11111111-1111-4111-8111-111111111111".into(),
                    binding: binding.clone(),
                }),
                ..Default::default()
            };
            paired.save(&state.sync_config.state_path).unwrap();
            *state.sync_config.confirmation.lock().unwrap() = binding.clone();
            let access = pl_transport_win::CredentialAccess::bind(
                &paired,
                &state.sync_config,
                state.sync.clone(),
                None,
            )
            .unwrap();
            assert!(access.client_slot().load().ingest_manifest().await.is_err());
            let _ = stop_tx.send(());
            let _ = server.await;
            assert!(
                access.client_slot().refusal_stop().is_some(),
                "expected TLS client-cert refusal to latch refusal_stop"
            );
            *state.credential_access.lock().await = Some(access);
            {
                let mut sync = state.sync.lock().unwrap();
                sync.pairing.phase = observer_model::PairingPhase::Paired;
                sync.pairing.binding = binding.clone();
                sync.pairing.setup_browser_ready = true;
            }
            {
                let mut setup = state.setup.lock().unwrap();
                setup.set_root(state.sync_config.state_path.parent().unwrap().to_owned());
                assert!(setup.set_wizard_step(observer_model::setup::WizardStep::Connection));
            }
            let surface = FakeJournalSurface::new();
            let opens = AtomicUsize::new(0);
            assert!(
                crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .await
                .is_err()
            );
            assert_eq!(opens.load(Ordering::SeqCst), 0);
            assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
            assert!(state.journal_bridge.lock().unwrap().is_none());
            stop_native_browser(&state).await;
        }
    }

    #[tokio::test]
    async fn setup_first_open_mid_launch_refusal_closes_window_and_preserves_held_target() {
        let (state, binding) = native_browser_fixture().await;
        let root = state.sync_config.state_path.parent().unwrap();
        pl_transport_win::journal_target::store(root, Some("entry-123")).unwrap();
        let surface = FakeJournalSurface::new();
        let launched_port = std::sync::Mutex::new(None::<u16>);
        let opens = AtomicUsize::new(0);
        let result = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |url| {
            let (port, _) = url_port_and_target(url);
            *launched_port.lock().unwrap() = Some(port);
            opens.fetch_add(1, Ordering::SeqCst);
            state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Failed;
            Ok(())
        })
        .await;
        assert_eq!(result.unwrap_err(), "setup connection changed");
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 1);
        assert!(state.journal_bridge.lock().unwrap().is_none());
        let port = launched_port.lock().unwrap().expect("captured port");
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_err(),
            "bridge port {port} stayed open after mid-launch refusal"
        );
        assert_eq!(
            pl_transport_win::journal_target::read(root)
                .unwrap()
                .target
                .as_deref(),
            Some("entry-123"),
            "mid-launch refusal must not consume a held target"
        );
        assert!(
            !pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Connection
        );
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn native_browser_save_failure_retains_bridge_and_retry_does_not_reopen() {
        let (state, binding) = native_browser_fixture().await;
        // Non-self-certifying surface: focus starts false and only flips true inside the real launch.
        let surface = FakeJournalSurface::new();
        assert!(!surface.focus_returns.load(Ordering::SeqCst));
        let staging = state.sync_config.state_path.with_extension("json.tmp");
        std::fs::create_dir(&staging).unwrap();
        let opens = AtomicUsize::new(0);
        let first_port = std::sync::Mutex::new(None::<u16>);
        let err = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |url| {
            assert!(url.starts_with("http://127.0.0.1:"));
            assert!(url.contains("/_bridge/bootstrap?token="));
            assert!(!url.contains("cap="));
            let (port, _) = url_port_and_target(url);
            *first_port.lock().unwrap() = Some(port);
            opens.fetch_add(1, Ordering::SeqCst);
            surface.focus_returns.store(true, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap_err();
        assert_eq!(
            crate::ipc::setup_journal_error_token(&err),
            "setup_browser_completion_failed"
        );
        let first_port = first_port.lock().unwrap().expect("captured first port");
        assert_eq!(
            state
                .journal_bridge
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .port(),
            first_port
        );
        assert!(
            !pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        std::fs::remove_dir(staging).unwrap();
        crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
            opens.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        assert_eq!(
            state
                .journal_bridge
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .port(),
            first_port
        );
        assert!(
            pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        assert!(!state.sync.lock().unwrap().pairing.setup_browser_ready);
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Done
        );
        stop_native_browser(&state).await;

        // Binding mismatch inside mark_setup_browser_opened maps to setup_browser_failed.
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let err = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
            let mut on_disk =
                pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                    .unwrap();
            on_disk.setup_activation.as_mut().unwrap().binding = "changed-on-disk".into();
            on_disk.save(&state.sync_config.state_path).unwrap();
            Ok(())
        })
        .await
        .unwrap_err();
        assert_eq!(
            crate::ipc::setup_journal_error_token(&err),
            "setup_browser_failed"
        );
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn closing_the_window_before_its_page_came_is_no_failure() {
        let (state, _) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let guard = state.journal_open_lock.lock().await;
        let outcome = crate::windows::open_journal_locked(
            &guard,
            &state,
            &surface,
            crate::windows::OpenIntent::Normal(None),
            None,
            || async { pl_transport_win::SocialJoinCapability::Unreachable },
            |_, _| async { Ok(crate::windows::LaunchOutcome::Closed) },
        )
        .await;
        drop(guard);
        assert!(matches!(outcome, Ok(crate::windows::OpenOutcome::Closed)));
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 0);
        assert!(state.journal_bridge.lock().unwrap().is_none());

        // A press that waited behind the closed window ends with it.
        let guard = state.journal_open_lock.lock().await;
        let press = || {
            crate::windows::open_journal_inner_with_probe(
                &state,
                &surface,
                None,
                crate::windows::OpenIntent::Normal(None),
                || async { pl_transport_win::SocialJoinCapability::Unreachable },
            )
        };
        let (waited, ()) = tokio::join!(biased; press(), async {
            state.journal_loads_closed.fetch_add(1, Ordering::SeqCst);
            drop(guard);
        });
        assert!(matches!(waited, Ok(crate::windows::OpenOutcome::Closed)));
        assert!(state.journal_bridge.lock().unwrap().is_none());

        // The next one opens it.
        assert!(matches!(
            press().await,
            Ok(crate::windows::OpenOutcome::Created)
        ));
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn native_browser_duplicate_calls_open_once_and_crash_completion_recovers() {
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let opens = AtomicUsize::new(0);
        let (first, second) = tokio::join!(
            crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                opens.fetch_add(1, Ordering::SeqCst);
                surface.focus_returns.store(true, Ordering::SeqCst);
                Ok(())
            }),
            crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
                opens.fetch_add(1, Ordering::SeqCst);
                surface.focus_returns.store(true, Ordering::SeqCst);
                Ok(())
            }),
        );
        first.unwrap();
        second.unwrap();
        assert_eq!(opens.load(Ordering::SeqCst), 1);

        // Repeat call after setup_browser_opened is already true is an idempotent no-op.
        crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
            opens.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(opens.load(Ordering::SeqCst), 1);

        // Reproduce the durable between-file crash state, with no bridge running.
        assert!(state
            .setup
            .lock()
            .unwrap()
            .set_wizard_step(observer_model::setup::WizardStep::Connection));
        let bridge = state.journal_bridge.lock().unwrap().take().unwrap();
        bridge.shutdown_and_wait().await;
        crate::ipc::recover_setup_browser_completion(&state);
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Done
        );
        assert!(!state.sync.lock().unwrap().pairing.setup_browser_ready);
        assert!(state.journal_bridge.lock().unwrap().is_none());
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn legacy_setup_browser_opened_json_recovers_without_opening_window() {
        let (state, binding) = native_browser_fixture().await;
        let raw = std::fs::read_to_string(&state.sync_config.state_path).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .insert("setup_browser_opened".into(), serde_json::Value::Bool(true));
        std::fs::write(
            &state.sync_config.state_path,
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();

        let loaded =
            pl_transport_win::credential::PairedState::load(&state.sync_config.state_path).unwrap();
        assert!(loaded.setup_browser_opened);

        let surface = FakeJournalSurface::new();
        let opens = AtomicUsize::new(0);
        crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
            opens.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(opens.load(Ordering::SeqCst), 0);
        assert!(state.journal_bridge.lock().unwrap().is_none());

        assert!(state
            .setup
            .lock()
            .unwrap()
            .set_wizard_step(observer_model::setup::WizardStep::Connection));
        state.sync.lock().unwrap().pairing.setup_browser_ready = true;
        crate::ipc::recover_setup_browser_completion(&state);
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Done
        );
        assert!(!state.sync.lock().unwrap().pairing.setup_browser_ready);
        assert!(state.journal_bridge.lock().unwrap().is_none());
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn native_browser_refusal_after_bridge_start_never_opens_or_completes() {
        let (mut state, binding) = native_browser_fixture().await;
        let probe = Arc::new(crate::windows::OpenPairProbe::new());
        state.probe = Some(probe.clone());
        let surface = FakeJournalSurface::new();
        let opens = AtomicUsize::new(0);
        // Deliberately never notifies probe.release_open so expected_binding skips open_holds.
        let open = crate::ipc::open_setup_journal_with(&surface, &state, &binding, |_| {
            opens.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        let refuse = async {
            probe.setup_bridge_started.notified().await;
            state.sync.lock().unwrap().pairing.phase = observer_model::PairingPhase::Failed;
            probe.release_setup_browser.notify_one();
        };
        let (result, _) =
            tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(open, refuse) })
                .await
                .unwrap();
        assert!(result.is_err());
        assert_eq!(opens.load(Ordering::SeqCst), 0);
        assert!(state.journal_bridge.lock().unwrap().is_none());
        assert!(
            !pl_transport_win::credential::PairedState::load(&state.sync_config.state_path)
                .unwrap()
                .setup_browser_opened
        );
        assert_eq!(
            state.setup.lock().unwrap().projection().wizard,
            observer_model::setup::WizardStep::Connection
        );
        stop_native_browser(&state).await;
    }
    #[tokio::test]
    async fn native_rejection_cleanup_precedes_a_queued_pair_replacement() {
        use std::future::Future;
        let (mut state, binding, stop_retirement, retirement_server) =
            native_rejection_fixture().await;
        let probe = Arc::new(crate::windows::OpenPairProbe::new());
        state.probe = Some(probe.clone());
        state.sync.lock().unwrap().pairing.phase =
            observer_model::PairingPhase::AwaitingConfirmation;
        state.sync_config.confirmation.lock().unwrap().clear();
        let surface = FakeJournalSurface::new();
        let (signing_cert, signing_key) = signing_ca();
        let (server_cert, server_key) = journal_tls_leaf();
        let pin = spl_core::ca::sha256(server_cert.der())[..16].to_vec();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(&server_cert, &server_key, None)));
        let identity_acceptor = TlsAcceptor::from(Arc::new(server_config(
            &server_cert,
            &server_key,
            Some(&signing_cert),
        )));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let link = direct_pair_link(listener.local_addr().unwrap().port(), &pin);
        let server = tokio::spawn(serve_pair_and_unavailable_identity(
            listener,
            (acceptor, identity_acceptor),
            signing_cert,
            signing_key,
            pinned_identity(&server_cert),
        ));
        let answer = crate::ipc::answer_pairing_surface(&surface, &state, binding, "reject".into());
        let contender = async {
            probe.answer_closed.notified().await;
            let retired =
                pl_transport_win::PairedState::load(&state.sync_config.state_path).unwrap();
            assert!(retired.credential.is_none() && retired.retirement_intent.is_none());
            assert!(state.credential_access.lock().await.is_none());
            assert!(
                state.journal_open_lock.try_lock().is_err(),
                "rejection must own journal-open through cleanup"
            );
            probe.release_pair.notify_one();
            let mut pair = Box::pin(crate::ipc::pair_session(&surface, &state, link));
            std::future::poll_fn(|cx| {
                assert!(pair.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
            assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 0);
            probe.release_answer_cleanup.notify_one();
            pair.await
        };
        let (answer, pair, server) = tokio::time::timeout(PAIRING_TEST_BOUND, async {
            tokio::join!(answer, contender, server)
        })
        .await
        .unwrap();
        answer.unwrap();
        pair.unwrap();
        server.unwrap();
        let _ = stop_retirement.send(());
        assert!(
            retirement_server.await.unwrap() > 0,
            "controlled retirement refusal did not run"
        );
        assert_eq!(surface.journal_closed.load(Ordering::SeqCst), 2);
        assert!(state.credential_access.lock().await.is_some());
        state.uploader_slot.lock().await.stop().await;
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn open_journal_persists_reuses_drains_bridge_and_fences_unconfirmed_and_stale_pairing() {
        let (state, binding) = native_browser_fixture().await;
        let surface = FakeJournalSurface::new();
        let state_path = state.sync_config.state_path.clone();
        let sidecar = pl_transport_win::journal_origin::sidecar_path(&state_path);

        // Pre-confirmation (!gate_open) routes to Settings without touching journal-origin.json.
        let paired_for_bind = pl_transport_win::credential::PairedState::load(&state_path).unwrap();
        state.sync_config.confirmation.lock().unwrap().clear();
        let unconfirmed_access = pl_transport_win::CredentialAccess::bind(
            &paired_for_bind,
            &state.sync_config,
            state.sync.clone(),
            None,
        )
        .unwrap();
        *state.credential_access.lock().await = Some(unconfirmed_access);
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_ok());
        assert_eq!(surface.settings_opened.load(Ordering::SeqCst), 1);
        assert!(!sidecar.exists());
        assert!(state.journal_bridge.lock().unwrap().is_none());

        // Confirmed open creates the sidecar and records the bound loopback port.
        *state.sync_config.confirmation.lock().unwrap() = binding.clone();
        let confirmed_access = pl_transport_win::CredentialAccess::bind(
            &paired_for_bind,
            &state.sync_config,
            state.sync.clone(),
            None,
        )
        .unwrap();
        *state.credential_access.lock().await = Some(confirmed_access);
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_ok());
        let first_port = state
            .journal_bridge
            .lock()
            .unwrap()
            .as_ref()
            .expect("bridge running")
            .port();
        assert_ne!(first_port, 0);
        let prepared = pl_transport_win::journal_origin::prepare_for_open(
            &state_path,
            &binding,
            "f30ed159-ef46-8e9c-913f-e49f0fe7d201",
        )
        .unwrap()
        .expect("origin persisted");
        assert_eq!(prepared.preferred_port, Some(first_port));

        // Simulate WindowEvent::Destroyed async teardown and immediately reopen:
        // open_journal drains the in-flight bridge shutdown and reuses `first_port`.
        let old = state.journal_bridge.lock().unwrap().take().unwrap();
        crate::windows::enqueue_draining_journal_bridge(state_path.clone(), old);
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_ok());
        let second_port = state
            .journal_bridge
            .lock()
            .unwrap()
            .as_ref()
            .expect("reopened bridge")
            .port();
        assert_eq!(second_port, first_port);
        if let Some(bridge) = state.journal_bridge.lock().unwrap().take() {
            bridge.shutdown_and_wait().await;
        }

        // Unpaired pairing.json -> prepare_for_open returns Ok(None) -> ConnectionChanged.
        let saved_pairing = std::fs::read(&state_path).unwrap();
        pl_transport_win::credential::PairedState::default()
            .save(&state_path)
            .unwrap();
        let stale = crate::windows::open_journal(&state, &surface, None).await;
        assert!(matches!(
            stale,
            Err(crate::windows::OpenJournalError::ConnectionChanged)
        ));
        assert!(state.journal_bridge.lock().unwrap().is_none());
        assert!(pl_transport_win::journal_origin::is_pending_removal(
            &state_path,
            &prepared.profile_name
        ));

        // Interactive launch/control open surfaces Settings on ConnectionChanged instead of silent tray no-op.
        let revoked_launch = FakeJournalSurface::new();
        crate::app::open_journal_from_launch(&state, &revoked_launch, None).await;
        assert_eq!(revoked_launch.settings_opened.load(Ordering::SeqCst), 1);
        let revoked_control = FakeJournalSurface::new();
        open_journal_from_control(&state, &revoked_control, None).await;
        assert_eq!(revoked_control.settings_opened.load(Ordering::SeqCst), 1);

        // Corrupt pairing.json -> prepare_for_open returns Err(_) -> OpenFailed (no Default fallback).
        std::fs::write(&state_path, b"{corrupt").unwrap();
        let corrupt = crate::windows::open_journal(&state, &surface, None).await;
        assert!(matches!(
            corrupt,
            Err(crate::windows::OpenJournalError::OpenFailed)
        ));
        assert!(state.journal_bridge.lock().unwrap().is_none());

        // Restore pairing.json, verify fresh open mints a new profile after unpair.
        std::fs::write(&state_path, saved_pairing).unwrap();
        assert!(crate::windows::open_journal(&state, &surface, None)
            .await
            .is_ok());
        let next_prepared = pl_transport_win::journal_origin::prepare_for_open(
            &state_path,
            &binding,
            "f30ed159-ef46-8e9c-913f-e49f0fe7d201",
        )
        .unwrap()
        .expect("re-created origin");
        assert_ne!(next_prepared.profile_name, prepared.profile_name);
        stop_native_browser(&state).await;
    }

    #[tokio::test]
    async fn open_notice_page_pins_binding_before_focus_and_ignores_corrupt_journal_target() {
        let (state, binding) = native_browser_fixture().await;
        let root = state.sync_config.state_path.parent().unwrap().to_path_buf();
        let target_path = root.join("journal-target.json");
        let notice_path = "/app/notifications/0123456789abcdef0123456789abcdef";

        // Corrupt journal-target.json must not fail OpenIntent::Notice.
        std::fs::write(&target_path, b"{not-valid-json").unwrap();
        let matching = FakeJournalSurface::new();
        matching.focus_returns.store(true, Ordering::SeqCst);
        let outcome =
            crate::windows::open_notice_page(&state, &matching, None, &binding, notice_path).await;
        assert!(matches!(
            outcome,
            Ok(crate::windows::OpenOutcome::FocusedExisting)
        ));
        assert_eq!(matching.journal_focused.load(Ordering::SeqCst), 1);
        assert_eq!(
            matching.paths.lock().unwrap().as_slice(),
            &[notice_path.to_owned()]
        );
        // Corrupt file left untouched (never read or rewritten).
        assert_eq!(std::fs::read(&target_path).unwrap(), b"{not-valid-json");

        // Legacy social join in journal-target.json is neither migrated nor cleared.
        let legacy = br#"{"target":"/app/social/join?space=sp_123"}"#;
        std::fs::write(&target_path, legacy).unwrap();
        let outcome = crate::windows::open_notice_page(
            &state,
            &matching,
            None,
            &binding,
            "/app/notifications/",
        )
        .await;
        assert!(matches!(
            outcome,
            Ok(crate::windows::OpenOutcome::FocusedExisting)
        ));
        assert_eq!(std::fs::read(&target_path).unwrap(), legacy);

        // Stale expected_binding rejects BEFORE focus_journal_if_present — leaving a
        // live window for the active pairing neither navigated nor closed.
        let stale = FakeJournalSurface::new();
        stale.focus_returns.store(true, Ordering::SeqCst);
        let err = crate::windows::open_notice_page(
            &state,
            &stale,
            None,
            "stale-other-binding",
            notice_path,
        )
        .await;
        assert!(matches!(
            err,
            Err(crate::windows::OpenJournalError::ConnectionChanged)
        ));
        assert_eq!(stale.journal_focused.load(Ordering::SeqCst), 0);
        assert_eq!(stale.journal_closed.load(Ordering::SeqCst), 0);
        assert!(stale.paths.lock().unwrap().is_empty());

        stop_native_browser(&state).await;
    }
}
