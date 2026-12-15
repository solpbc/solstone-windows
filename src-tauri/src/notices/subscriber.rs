// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Long-poll notification feed subscriber built directly over
//! `solstone_notice_presentation::{book::NoticeBook, protocol, backoff}`.

use std::sync::atomic::Ordering;
use std::time::Duration;

use journal_notices::backoff::backoff_with_jitter_ms;
use journal_notices::book::{Lens, NoticeBook};
use journal_notices::protocol::{
    classify_list_probe, classify_ready_probe, parse_changes, parse_collection, parse_detail,
    ListProbeResult, NoticeDetail, ProbeResult,
};
use journal_notices::{
    group_digest, host_update, launch_uri, tag_for, Effect, HostUpdate, PresentationArrival,
};
use observer_model::PairingPhase;
use pl_transport_win::credential::{read_active_pairing_state, ActivePairingState};
use pl_transport_win::ObserverClient;
use tauri::Manager;
use tokio::sync::watch;

use crate::app::AppState;

use super::{
    apply_door_device_view, clear_notice_artifacts, data_dir, device, publish_probed_door,
    set_active_os_ids, storage, tap, DoorState, Hub, Input,
};

const BACKOFF_MIN_MS: u64 = 2_000;
const BACKOFF_MAX_MS: u64 = 60_000;
const BACKOFF_JITTER_PCT: u8 = 25;
const MAX_SNAPSHOT_DETAIL_CHECKS: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
struct StoppedFor {
    binding: String,
    connection: u64,
    state: DoorState,
}

fn held_stopped_state(
    stopped: Option<&StoppedFor>,
    binding: &str,
    connection: u64,
    retry: bool,
) -> Option<DoorState> {
    if retry {
        return None;
    }
    let stopped = stopped?;
    (stopped.binding == binding && stopped.connection == connection).then_some(stopped.state)
}

fn next_error_backoff(consecutive_errors: &mut u32, seed: u64) -> Duration {
    *consecutive_errors = consecutive_errors.saturating_add(1).max(1);
    let ms = backoff_with_jitter_ms(
        *consecutive_errors,
        BACKOFF_MIN_MS,
        BACKOFF_MAX_MS,
        seed,
        BACKOFF_JITTER_PCT,
    );
    Duration::from_millis(ms.max(BACKOFF_MIN_MS))
}

fn active_os_ids_of(book: &NoticeBook) -> Vec<String> {
    book.entries
        .values()
        .filter(|entry| entry.outstanding)
        .filter_map(|entry| entry.os_id.clone())
        .collect()
}

pub(crate) async fn remove_os_ids_async(os_ids: Vec<String>) {
    if os_ids.is_empty() {
        return;
    }
    let Some(aumid) = crate::notify::identity_async().await else {
        return;
    };
    let _ = tauri::async_runtime::spawn_blocking(move || {
        for os_id in os_ids {
            if let Some((group, tag)) = storage::decode_os_id(&os_id) {
                let _ = platform_win::toast::remove_journal(&aumid, tag, group);
            }
        }
    })
    .await;
}

async fn post_notice_async(
    title: String,
    body: String,
    tag: String,
    group: String,
    launch: String,
) -> bool {
    if title.trim().is_empty() && body.trim().is_empty() {
        return false;
    }
    let Some(aumid) = crate::notify::identity_async().await else {
        return false;
    };
    tauri::async_runtime::spawn_blocking(move || {
        platform_win::toast::show_journal(&aumid, &title, &body, &tag, &group, &launch).is_ok()
    })
    .await
    .unwrap_or(false)
}

async fn read_alerts_allowed_async(app: &tauri::AppHandle, binding: &str) -> bool {
    let dir = data_dir(app);
    let binding = binding.to_owned();
    tauri::async_runtime::spawn_blocking(move || storage::read_alerts_allowed(&dir, &binding))
        .await
        .unwrap_or(false)
}

async fn catch_up_lens(app: &tauri::AppHandle, binding: &str) -> Lens {
    let preference = read_alerts_allowed_async(app, binding).await;
    let permission = crate::notify::presentation_allowed_async().await;
    Lens {
        permission,
        preference,
        foreground_notice_id: None,
        history_visible: false,
    }
}

async fn save_book_async(app: &tauri::AppHandle, book: &NoticeBook) {
    let dir = data_dir(app);
    let snapshot = book.clone();
    set_active_os_ids(app, active_os_ids_of(&snapshot));
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let _ = storage::save_book(&dir, &snapshot);
    })
    .await;
}

async fn reconcile_disk_for_unpaired(
    app: &tauri::AppHandle,
    last_active_binding: &mut Option<String>,
    reconciled_startup: &mut bool,
) {
    let Some(state_path) = app.try_state::<Hub>().map(|hub| hub.state_path.clone()) else {
        return;
    };
    let disk = tauri::async_runtime::spawn_blocking(move || read_active_pairing_state(&state_path))
        .await
        .ok();
    match disk {
        Some(Ok(ActivePairingState::Unpaired)) => {
            *last_active_binding = None;
            *reconciled_startup = true;
            clear_notice_artifacts(app, false).await;
        }
        Some(Ok(ActivePairingState::Paired(disk_binding))) => {
            if last_active_binding
                .as_deref()
                .is_some_and(|prev| prev != disk_binding)
            {
                clear_notice_artifacts(app, false).await;
                *last_active_binding = Some(disk_binding);
                *reconciled_startup = true;
            } else if !*reconciled_startup {
                let dir = data_dir(app);
                let b = disk_binding.clone();
                let retire = tauri::async_runtime::spawn_blocking(move || {
                    storage::reconcile_startup_for_binding(&dir, &b)
                })
                .await
                .unwrap_or_default();
                remove_os_ids_async(retire).await;
                *last_active_binding = Some(disk_binding);
                *reconciled_startup = true;
            }
        }
        Some(Err(_)) | None => {}
    }
}

pub(crate) async fn run(app: tauri::AppHandle, mut rx: watch::Receiver<Input>) {
    let mut stopped_for: Option<StoppedFor> = None;
    let mut last_active_binding: Option<String> = None;
    let mut reconciled_startup = false;
    let mut consecutive_errors: u32 = 0;

    loop {
        let input = rx.borrow().clone();
        if input.binding.is_empty() {
            stopped_for = None;
            consecutive_errors = 0;
            reconcile_disk_for_unpaired(&app, &mut last_active_binding, &mut reconciled_startup)
                .await;
            publish_probed_door(
                &app,
                DoorState::Unpaired,
                Some(false),
                Some((Vec::new(), false)),
            );
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }

        if last_active_binding
            .as_deref()
            .is_some_and(|prev| prev != input.binding)
        {
            stopped_for = None;
            consecutive_errors = 0;
            clear_notice_artifacts(&app, false).await;
            reconciled_startup = true;
        } else if !reconciled_startup {
            let dir = data_dir(&app);
            let b = input.binding.clone();
            let retire = tauri::async_runtime::spawn_blocking(move || {
                storage::reconcile_startup_for_binding(&dir, &b)
            })
            .await
            .unwrap_or_default();
            remove_os_ids_async(retire).await;
            reconciled_startup = true;
        }
        last_active_binding = Some(input.binding.clone());

        let alerts_on = read_alerts_allowed_async(&app, &input.binding).await;
        let os_allowed = crate::notify::presentation_allowed_async().await;
        if !alerts_on || !os_allowed {
            enforce_offline_consent(&app, &input.binding, alerts_on, os_allowed).await;
        }
        let app_c = app.clone();
        let b_c = input.binding.clone();
        let conn = input.connection;
        let device_view = tauri::async_runtime::spawn_blocking(move || {
            app_c.try_state::<Hub>().and_then(|hub| {
                hub.device.lock().ok().map(|mut rt| {
                    rt.ensure_binding(&b_c, Some(conn));
                    rt.projection(&b_c)
                })
            })
        })
        .await
        .ok()
        .flatten();
        if let Some((pending, older)) = device_view.clone() {
            apply_door_device_view(&app, pending, older);
        }

        if !input.online {
            consecutive_errors = 0;
            publish_probed_door(&app, DoorState::Offline, Some(alerts_on), device_view);
            wait_for(&app, &mut rx, Duration::from_secs(15)).await;
            continue;
        }

        let maybe_client = if device::has_ready_device_work(&app, &input) {
            let client = current(&app, &input.binding).await;
            if let Some(client) = client.as_ref() {
                let summary = device::flush_device_pending(&app, client, &input, || {
                    !rx_binding_changed(&app, &input)
                })
                .await;
                if summary.journal_accepted_v1 {
                    stopped_for = None;
                }
            }
            if rx_binding_changed(&app, &input) {
                continue;
            }
            client
        } else {
            None
        };

        let retry = app
            .try_state::<Hub>()
            .is_some_and(|hub| hub.retry.swap(false, Ordering::Relaxed));
        if let Some(parked) = held_stopped_state(
            stopped_for.as_ref(),
            &input.binding,
            input.connection,
            retry,
        ) {
            publish_probed_door(&app, parked, Some(alerts_on), None);
            let wait = device::next_device_retry_delay(&app, &input)
                .unwrap_or(Duration::from_secs(3600))
                .min(Duration::from_secs(3600));
            wait_for(&app, &mut rx, wait).await;
            continue;
        }

        let client = match maybe_client {
            Some(client) => client,
            None => match current(&app, &input.binding).await {
                Some(client) => client,
                None => {
                    publish_probed_door(&app, DoorState::Offline, Some(alerts_on), device_view);
                    let delay = next_error_backoff(&mut consecutive_errors, input.connection);
                    wait_for(&app, &mut rx, delay).await;
                    continue;
                }
            },
        };

        match probe(&client).await {
            ProbeOutcome::Older => {
                consecutive_errors = 0;
                stopped_for = Some(StoppedFor {
                    binding: input.binding.clone(),
                    connection: input.connection,
                    state: DoorState::Older,
                });
                publish_probed_door(&app, DoorState::Older, Some(alerts_on), None);
            }
            ProbeOutcome::ApiOnly => {
                consecutive_errors = 0;
                stopped_for = Some(StoppedFor {
                    binding: input.binding.clone(),
                    connection: input.connection,
                    state: DoorState::ApiOnly,
                });
                publish_probed_door(&app, DoorState::ApiOnly, Some(alerts_on), None);
            }
            ProbeOutcome::Locked => {
                publish_probed_door(&app, DoorState::Locked, Some(alerts_on), None);
                let delay = next_error_backoff(&mut consecutive_errors, input.connection);
                wait_for(&app, &mut rx, delay).await;
            }
            ProbeOutcome::Offline => {
                publish_probed_door(&app, DoorState::Offline, Some(alerts_on), None);
                let delay = next_error_backoff(&mut consecutive_errors, input.connection);
                wait_for(&app, &mut rx, delay).await;
            }
            ProbeOutcome::Ready { generation } => {
                stopped_for = None;
                match follow(&app, &client, &input, &generation, &mut consecutive_errors).await {
                    Follow::Continue => {}
                    Follow::Partial => {
                        let delay = next_error_backoff(&mut consecutive_errors, input.connection);
                        wait_for(&app, &mut rx, delay).await;
                    }
                    Follow::Offline => {
                        let now_input = rx.borrow().clone();
                        if now_input.binding != input.binding || !now_input.online {
                            continue;
                        }
                        publish_probed_door(&app, DoorState::Offline, None, None);
                        let delay = next_error_backoff(&mut consecutive_errors, input.connection);
                        wait_for(&app, &mut rx, delay).await;
                    }
                }
            }
        }
    }
}

async fn enforce_offline_consent(
    app: &tauri::AppHandle,
    binding: &str,
    alerts_on: bool,
    os_allowed: bool,
) {
    let dir = data_dir(app);
    let b = binding.to_owned();
    let lens = Lens {
        permission: os_allowed,
        preference: alerts_on,
        foreground_notice_id: None,
        history_visible: false,
    };
    let cleared = tauri::async_runtime::spawn_blocking(move || {
        let (mut book, mut to_clear) = storage::load_or_retire_book(&dir, &b);
        let step = book.apply_lens(&lens);
        to_clear.extend(step.clear_os_ids);
        if step.dirty {
            let _ = storage::save_book(&dir, &book);
        }
        (to_clear, active_os_ids_of(&book))
    })
    .await
    .ok();
    if let Some((to_clear, remaining)) = cleared {
        set_active_os_ids(app, remaining);
        remove_os_ids_async(to_clear).await;
    }
}

enum ProbeOutcome {
    Ready { generation: String },
    Older,
    ApiOnly,
    Locked,
    Offline,
}

/// Two-step support probe over `solstone_notice_presentation::protocol`:
/// step 1 short-circuits older (`2.0.109`) journals in a single HTTP round trip.
async fn probe(client: &ObserverClient) -> ProbeOutcome {
    let list_step = match client.notices_list(1, None).await {
        Ok(resp) => classify_list_probe(Some(resp.status), Some(&resp.body), false),
        Err(_) => ListProbeResult::Retry,
    };
    let meta = match list_step {
        ListProbeResult::Older => return ProbeOutcome::Older,
        ListProbeResult::Locked => return ProbeOutcome::Locked,
        ListProbeResult::Denied | ListProbeResult::Retry => return ProbeOutcome::Offline,
        other => match other.list_meta() {
            Some(meta) => meta,
            None => return ProbeOutcome::Offline,
        },
    };
    let ready_step = match client.notices_ready().await {
        Ok(resp) => classify_ready_probe(meta, Some(resp.status), Some(&resp.body), false),
        Err(_) => ProbeResult::Retry,
    };
    match ready_step {
        ProbeResult::Ready { generation, .. } => ProbeOutcome::Ready { generation },
        ProbeResult::ApiOnly => ProbeOutcome::ApiOnly,
        ProbeResult::Locked => ProbeOutcome::Locked,
        ProbeResult::Denied | ProbeResult::Retry => ProbeOutcome::Offline,
    }
}

async fn wait_for(app: &tauri::AppHandle, rx: &mut watch::Receiver<Input>, delay: Duration) {
    let hub = app.try_state::<Hub>();
    tokio::select! {
        changed = rx.changed() => { let _ = changed; }
        () = async {
            if let Some(hub) = &hub {
                hub.wake.notified().await;
            } else {
                std::future::pending::<()>().await;
            }
        } => {}
        () = tokio::time::sleep(delay) => {}
    }
}

async fn current(app: &tauri::AppHandle, binding: &str) -> Option<std::sync::Arc<ObserverClient>> {
    let state = app.state::<AppState>();
    let client = pl_transport_win::access::load_current_client(&state.credential_access).await?;
    let sync = state.sync.lock().ok()?;
    (client.gate_open()
        && client.refusal_stop().is_none()
        && client.journal_identity().client_cert_sha256 == binding
        && sync.pairing.phase == PairingPhase::Paired
        && sync.pairing.binding == binding)
        .then_some(client)
}

fn rx_binding_changed(app: &tauri::AppHandle, input: &Input) -> bool {
    app.try_state::<Hub>()
        .is_some_and(|hub| hub.input.borrow().binding != input.binding)
}

async fn hub_notified(app: &tauri::AppHandle) {
    match app.try_state::<Hub>() {
        Some(hub) => hub.wake.notified().await,
        None => std::future::pending().await,
    }
}

async fn until_pairing_changes(app: &tauri::AppHandle, binding: &str) {
    let Some(mut rx) = app.try_state::<Hub>().map(|hub| hub.input.subscribe()) else {
        return;
    };
    loop {
        {
            let input = rx.borrow();
            if input.binding != binding || !input.online {
                return;
            }
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

enum Follow {
    Continue,
    Partial,
    Offline,
}

async fn follow(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    probed_generation: &str,
    consecutive_errors: &mut u32,
) -> Follow {
    let Some((mut book, fully_reconciled)) = open_book(app, client, input, probed_generation).await
    else {
        return Follow::Offline;
    };
    let alerts_on = read_alerts_allowed_async(app, &input.binding).await;
    publish_probed_door(app, DoorState::Ready, Some(alerts_on), None);

    if !tap::presentation_covered(app) {
        let dir = data_dir(app);
        let b = input.binding.clone();
        let held = tauri::async_runtime::spawn_blocking(move || storage::take_hold(&dir, &b))
            .await
            .unwrap_or(false);
        if held {
            tap::open_history(app, &input.binding).await;
        }
    }
    if !fully_reconciled {
        return Follow::Partial;
    }

    loop {
        if rx_binding_changed(app, input) {
            return Follow::Continue;
        }
        if device::has_ready_device_work(app, input) {
            let _ = device::flush_device_pending(app, client, input, || {
                !rx_binding_changed(app, input)
            })
            .await;
            if rx_binding_changed(app, input) {
                return Follow::Continue;
            }
        }
        let device_delay = device::next_device_retry_delay(app, input);
        let response = tokio::select! {
            response = client.notices_changes(&book.generation, book.feed_revision, 25) => Some(response),
            () = until_pairing_changes(app, &input.binding) => return Follow::Offline,
            () = hub_notified(app) => None,
            () = async {
                match device_delay {
                    Some(delay) => tokio::time::sleep(delay).await,
                    None => std::future::pending::<()>().await,
                }
            } => None,
        };
        let Some(response) = response else {
            let lens = catch_up_lens(app, &input.binding).await;
            let step = book.apply_lens(&lens);
            remove_os_ids_async(step.clear_os_ids).await;
            if step.dirty {
                save_book_async(app, &book).await;
            }
            continue;
        };
        let Ok(response) = response else {
            return Follow::Offline;
        };
        if response.status != 200 {
            return Follow::Offline;
        }
        let Ok(batch) = parse_changes(&response.body) else {
            return Follow::Offline;
        };
        if rx_binding_changed(app, input) {
            return Follow::Continue;
        }

        let lens = catch_up_lens(app, &input.binding).await;
        let step = book.apply_changes(&batch, &lens);
        remove_os_ids_async(step.clear_os_ids).await;
        let mut dirty = step.dirty;

        if step.need_resnapshot {
            if dirty {
                save_book_async(app, &book).await;
            }
            match reconcile(app, client, input, &mut book).await {
                ReconcileOutcome::Complete => {
                    *consecutive_errors = 0;
                    continue;
                }
                ReconcileOutcome::Partial => return Follow::Partial,
                ReconcileOutcome::Failed => return Follow::Offline,
            }
        }

        let mut all_ok = true;
        let mut need_resnapshot = false;
        for fetch in &step.fetch_details {
            if rx_binding_changed(app, input) {
                if dirty {
                    save_book_async(app, &book).await;
                }
                return Follow::Continue;
            }
            match handle_live_fetch(app, client, input, &mut book, fetch, &lens).await {
                DetailOutcome::Ok(item_dirty) => {
                    dirty |= item_dirty;
                }
                DetailOutcome::TransientError => {
                    all_ok = false;
                }
                DetailOutcome::GenerationMismatch => {
                    need_resnapshot = true;
                    break;
                }
            }
        }

        if need_resnapshot {
            if dirty {
                save_book_async(app, &book).await;
            }
            match reconcile(app, client, input, &mut book).await {
                ReconcileOutcome::Complete => {
                    *consecutive_errors = 0;
                    continue;
                }
                ReconcileOutcome::Partial => return Follow::Partial,
                ReconcileOutcome::Failed => return Follow::Offline,
            }
        }

        if all_ok {
            if let Some(next_rev) = step.advance_cursor {
                dirty |= book.advance_cursor(next_rev);
            }
            *consecutive_errors = 0;
        }
        if dirty {
            save_book_async(app, &book).await;
        }
        if !all_ok {
            if rx_binding_changed(app, input) {
                return Follow::Continue;
            }
            return Follow::Partial;
        }
    }
}

fn should_resume_book(book: &NoticeBook, probed_generation: &str) -> bool {
    !book.generation.is_empty()
        && book.feed_revision > 0
        && !probed_generation.is_empty()
        && book.generation == probed_generation
}

async fn open_book(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    probed_generation: &str,
) -> Option<(NoticeBook, bool)> {
    let dir = data_dir(app);
    let b = input.binding.clone();
    let (mut book, stale_os_ids) =
        tauri::async_runtime::spawn_blocking(move || storage::load_or_retire_book(&dir, &b))
            .await
            .ok()?;
    remove_os_ids_async(stale_os_ids).await;
    set_active_os_ids(app, active_os_ids_of(&book));

    if should_resume_book(&book, probed_generation) {
        let dir = data_dir(app);
        let b = input.binding.clone();
        let gen_str = book.generation.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = storage::remember_generation(&dir, &b, &gen_str);
        })
        .await;
        match confirm_outstanding(app, client, input, &mut book).await {
            ConfirmOutcome::Complete(dirty) => {
                if dirty {
                    save_book_async(app, &book).await;
                }
                return Some((book, true));
            }
            ConfirmOutcome::Partial(dirty) => {
                if dirty {
                    save_book_async(app, &book).await;
                }
                return Some((book, false));
            }
            ConfirmOutcome::GenerationMismatch(dirty) => {
                if dirty {
                    save_book_async(app, &book).await;
                }
                // Fall through to full `reconcile` for the rotated generation.
            }
        }
    }

    match reconcile(app, client, input, &mut book).await {
        ReconcileOutcome::Complete => Some((book, true)),
        ReconcileOutcome::Partial => Some((book, false)),
        ReconcileOutcome::Failed => None,
    }
}

enum ReconcileOutcome {
    Complete,
    Partial,
    Failed,
}

enum ConfirmOutcome {
    Complete(bool),
    Partial(bool),
    GenerationMismatch(bool),
}

enum DetailOutcome {
    Ok(bool),
    TransientError,
    GenerationMismatch,
}

async fn reconcile(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut NoticeBook,
) -> ReconcileOutcome {
    let Ok(response) = client.notices_list(50, None).await else {
        return ReconcileOutcome::Failed;
    };
    if response.status != 200 {
        return ReconcileOutcome::Failed;
    }
    let Ok(page) = parse_collection(&response.body) else {
        return ReconcileOutcome::Failed;
    };
    if rx_binding_changed(app, input) {
        return ReconcileOutcome::Failed;
    }

    let lens = catch_up_lens(app, &input.binding).await;
    let step = book.apply_snapshot(&page, &lens, MAX_SNAPSHOT_DETAIL_CHECKS);
    remove_os_ids_async(step.clear_os_ids).await;
    let mut dirty = step.dirty;

    let dir = data_dir(app);
    let b = input.binding.clone();
    let gen_str = book.generation.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let _ = storage::remember_generation(&dir, &b, &gen_str);
    })
    .await;

    let mut all_checked = true;
    for id in &step.need_detail_ids {
        if rx_binding_changed(app, input) {
            if dirty {
                save_book_async(app, book).await;
            }
            return ReconcileOutcome::Failed;
        }
        match confirm_one(app, client, input, book, id, Some(page.revision), &lens).await {
            DetailOutcome::Ok(item_dirty) => {
                dirty |= item_dirty;
            }
            DetailOutcome::TransientError | DetailOutcome::GenerationMismatch => {
                all_checked = false;
            }
        }
    }

    if all_checked && !step.more_detail_checks_pending {
        if let Some(next_rev) = step.advance_cursor {
            dirty |= book.advance_cursor(next_rev);
        }
    }
    if dirty {
        save_book_async(app, book).await;
    }

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tap::resume_notice(&app_clone).await;
    });

    if all_checked && !step.more_detail_checks_pending {
        ReconcileOutcome::Complete
    } else {
        ReconcileOutcome::Partial
    }
}

async fn confirm_outstanding(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut NoticeBook,
) -> ConfirmOutcome {
    let lens = catch_up_lens(app, &input.binding).await;
    let lens_step = book.apply_lens(&lens);
    remove_os_ids_async(lens_step.clear_os_ids).await;
    let mut dirty = lens_step.dirty;

    let ids: Vec<String> = book
        .entries
        .iter()
        .filter(|(_, entry)| entry.outstanding)
        .map(|(id, _)| id.clone())
        .collect();
    let mut all_ok = true;
    for id in ids {
        if rx_binding_changed(app, input) {
            return ConfirmOutcome::Partial(dirty);
        }
        match confirm_one(app, client, input, book, &id, None, &lens).await {
            DetailOutcome::Ok(item_dirty) => {
                dirty |= item_dirty;
            }
            DetailOutcome::TransientError => {
                all_ok = false;
            }
            DetailOutcome::GenerationMismatch => {
                return ConfirmOutcome::GenerationMismatch(dirty);
            }
        }
    }
    if all_ok {
        ConfirmOutcome::Complete(dirty)
    } else {
        ConfirmOutcome::Partial(dirty)
    }
}

async fn confirm_one(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut NoticeBook,
    id: &str,
    floor_revision: Option<u64>,
    lens: &Lens,
) -> DetailOutcome {
    let Ok(response) = client.notices_item(id).await else {
        return DetailOutcome::TransientError;
    };
    if rx_binding_changed(app, input) {
        return DetailOutcome::TransientError;
    }
    let stored_rev = book
        .entries
        .get(id)
        .and_then(|e| e.revision)
        .unwrap_or(0)
        .max(book.feed_revision)
        .max(floor_revision.unwrap_or(0));

    if response.status == 404 {
        let gen_str = book.generation.clone();
        let step = book.apply_missing(id, &gen_str, stored_rev, lens);
        if let Some(os_id) = step.clear_os_id {
            remove_os_ids_async(vec![os_id]).await;
        }
        return DetailOutcome::Ok(step.dirty);
    }
    if response.status != 200 {
        return DetailOutcome::TransientError;
    }
    let Ok(detail) = parse_detail(&response.body, id) else {
        return DetailOutcome::TransientError;
    };
    if detail.generation != book.generation {
        return DetailOutcome::GenerationMismatch;
    }
    let effective_rev = stored_rev.max(detail.collection_revision.unwrap_or(0));
    let step = book.apply_detail(
        &detail,
        PresentationArrival::CatchUp,
        false,
        effective_rev,
        lens,
    );
    if let Some(os_id) = step.clear_os_id {
        remove_os_ids_async(vec![os_id]).await;
    }
    DetailOutcome::Ok(step.dirty)
}

async fn finish_non_post_step(
    app: &tauri::AppHandle,
    step: journal_notices::book::ItemStep,
) -> DetailOutcome {
    if let Some(os_id) = step.clear_os_id {
        remove_os_ids_async(vec![os_id]).await;
    }
    if step.effect == Effect::Inline {
        maybe_quiet_host(app);
    }
    DetailOutcome::Ok(step.dirty)
}

async fn handle_live_fetch(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut NoticeBook,
    fetch: &journal_notices::book::ChangeFetch,
    base_lens: &Lens,
) -> DetailOutcome {
    let Ok(response) = client.notices_item(&fetch.id).await else {
        return DetailOutcome::TransientError;
    };
    if rx_binding_changed(app, input) {
        return DetailOutcome::TransientError;
    }
    if response.status == 404 {
        let gen_str = book.generation.clone();
        let step = book.apply_missing(&fetch.id, &gen_str, fetch.revision, base_lens);
        if let Some(os_id) = step.clear_os_id {
            remove_os_ids_async(vec![os_id]).await;
        }
        return DetailOutcome::Ok(step.dirty);
    }
    if response.status != 200 {
        return DetailOutcome::TransientError;
    }
    let Ok(detail) = parse_detail(&response.body, &fetch.id) else {
        return DetailOutcome::TransientError;
    };
    if detail.generation != book.generation {
        return DetailOutcome::GenerationMismatch;
    }

    // Two-phase `apply_detail` leaves `book` unmodified when `should_post == true`,
    // so we only query the uncovered WebView2 detail getter when an alert would fire.
    let first = book.apply_detail(
        &detail,
        PresentationArrival::Live,
        fetch.alert,
        fetch.revision,
        base_lens,
    );
    if !first.should_post {
        return finish_non_post_step(app, first).await;
    }

    let visible = tap::sample_visible_notice_if_uncovered(app).await;
    if rx_binding_changed(app, input) {
        return DetailOutcome::TransientError;
    }
    let foreground_lens = Lens {
        permission: base_lens.permission,
        preference: base_lens.preference,
        foreground_notice_id: visible,
        history_visible: false,
    };
    let final_step = book.apply_detail(
        &detail,
        PresentationArrival::Live,
        fetch.alert,
        fetch.revision,
        &foreground_lens,
    );
    if !final_step.should_post {
        return finish_non_post_step(app, final_step).await;
    }

    let posted = post_detail_toast(&input.binding, &book.generation, &detail).await;
    if !posted {
        return DetailOutcome::TransientError;
    }
    let group = group_digest(&input.binding, &book.generation);
    let tag = tag_for(&detail.id);
    let os_id = storage::encode_os_id(&group, &tag);
    let dirty = book.mark_posted(&detail.id, &os_id, Some(fetch.revision));
    maybe_quiet_host(app);
    DetailOutcome::Ok(dirty)
}

async fn post_detail_toast(binding: &str, generation: &str, detail: &NoticeDetail) -> bool {
    let group = group_digest(binding, generation);
    let tag = tag_for(&detail.id);
    let launch = launch_uri(&detail.id, &group);
    post_notice_async(
        detail.title.clone(),
        detail.body.clone(),
        tag,
        group,
        launch,
    )
    .await
}

fn maybe_quiet_host(app: &tauri::AppHandle) {
    let view = tap::view_of(app);
    let pending = tap::current_tap();
    if host_update(pending.as_ref(), view.path.as_deref()) == HostUpdate::Quiet {
        tap::publish_quiet_host(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use journal_notices::protocol::{CollectionItem, CollectionPage};
    use journal_notices::Disposition;

    const ID_A: &str = "0123456789abcdef0123456789abcdef";
    const ID_B: &str = "fedcba9876543210fedcba9876543210";

    #[test]
    fn stopped_for_unparks_on_reconnect_retry_or_binding_change() {
        let stopped = StoppedFor {
            binding: "binding-a".to_owned(),
            connection: 1,
            state: DoorState::Older,
        };
        assert_eq!(
            held_stopped_state(Some(&stopped), "binding-a", 1, false),
            Some(DoorState::Older)
        );
        // Reconnect increments connection -> unparks so 2.0.109 -> 2.0.110 upgrades recover.
        assert_eq!(
            held_stopped_state(Some(&stopped), "binding-a", 2, false),
            None
        );
        // Explicit retry unparks on same connection.
        assert_eq!(
            held_stopped_state(Some(&stopped), "binding-a", 1, true),
            None
        );
        // Binding change unparks.
        assert_eq!(
            held_stopped_state(Some(&stopped), "binding-b", 1, false),
            None
        );
    }

    #[test]
    fn error_backoff_stays_bounded_and_never_zero() {
        let mut errs = 0;
        let first = next_error_backoff(&mut errs, 7);
        assert!(first >= Duration::from_millis(BACKOFF_MIN_MS));
        assert!(first <= Duration::from_millis(BACKOFF_MAX_MS));
        for _ in 0..10 {
            let d = next_error_backoff(&mut errs, 7);
            assert!(d >= Duration::from_millis(BACKOFF_MIN_MS));
            assert!(d <= Duration::from_millis(BACKOFF_MAX_MS));
        }
    }

    #[test]
    fn notice_book_holds_cursor_on_off_page_detail_failure_and_reflects_os_denial() {
        let mut book = NoticeBook::new();
        book.pairing_scope = journal_notices::binding_hash("binding-a");
        book.generation = "gen-1".to_owned();
        assert!(book.mark_posted(
            ID_A,
            &storage::encode_os_id("grp1", &tag_for(ID_A)),
            Some(5)
        ));
        book.feed_revision = 5;

        // Snapshot page at revision 10 omits ID_A -> holds cursor until detail check finishes.
        let page = CollectionPage {
            generation: "gen-1".to_owned(),
            revision: 10,
            unread_total: 1,
            cursor: None,
            items: vec![CollectionItem {
                id: ID_B.to_owned(),
                kind: "k".to_owned(),
                title: "t".to_owned(),
                body: "b".to_owned(),
                created_at: "2026-12-14T00:00:00Z".to_owned(),
                target: None,
                state: Disposition::Event,
                read: false,
                viewed_at: None,
                alert: false,
                feed_revision: 10,
                content_revision: None,
                attention_revision: None,
            }],
        };
        let allowed = Lens {
            permission: true,
            preference: true,
            foreground_notice_id: None,
            history_visible: false,
        };
        let step = book.apply_snapshot(&page, &allowed, MAX_SNAPSHOT_DETAIL_CHECKS);
        assert_eq!(step.need_detail_ids, vec![ID_A.to_owned()]);
        assert_eq!(step.advance_cursor, Some(10));
        // Cursor stays held at 5 if detail fetch fails!
        assert_eq!(book.feed_revision, 5);

        // OS denial clears outstanding toast immediately under catch-up lens.
        let denied = Lens {
            permission: false,
            preference: true,
            foreground_notice_id: None,
            history_visible: false,
        };
        let lens_step = book.apply_lens(&denied);
        assert_eq!(
            lens_step.clear_os_ids,
            vec![storage::encode_os_id("grp1", &tag_for(ID_A))]
        );
        assert!(lens_step.dirty);

        // Generation rotation forces full reconcile rather than resuming stale book.
        assert!(should_resume_book(&book, "gen-1"));
        assert!(!should_resume_book(&book, "gen-2"));
        assert!(!should_resume_book(&book, ""));
    }
}
