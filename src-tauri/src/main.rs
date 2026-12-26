// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The observer binary entry point.
//!
//! Tray-first: no window is shown at launch. Before booting the Tauri runtime,
//! `main` dispatches on the agent-native CLI surface — `--dump-state` prints the
//! honest [`HealthDump`](observer_model::HealthDump) JSON and exits; `--healthz`
//! is the same payload for liveness; `--log-path` prints the persistent file-log
//! path without opening the writer. Everything else initializes the rotating file
//! log and falls through to the tray-resident app.

#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(all(feature = "update-test-origin", not(debug_assertions)))]
compile_error!("update-test-origin is for qualification rigs and never builds optimized");

mod app;
mod browser;
mod control;
mod dashboard_lock;
mod exclusions;
mod folders;
mod glow;
mod health;
mod hotkey;
mod import;
mod import_discovery;
mod integration;
mod ipc;
mod journal_import;
mod journal_links;
mod lifecycle;
#[cfg(all(windows, feature = "spl2"))]
mod link_setup;
mod logs;
mod mic;
mod notices;
mod notify;
mod obsidian;
mod screenshots;
mod share_target;
mod shared_sources;
mod support;
mod tiles;
mod tray;
mod update;
mod update_feed;
mod web_tile;
#[cfg(windows)]
mod window_top;
mod windows;

use std::process::ExitCode;

use velopack::VelopackApp;

/// Setup replaced the data root and has not yet deleted the old one: bring the
/// owner's state back. Whatever can't be moved now waits for the next launch.
fn keep_state_through_setup() {
    let root = platform_win::local_data_root();
    let installed_here = std::env::current_exe()
        .is_ok_and(|exe| platform_win::setup_over::is_installed_in(&exe, &root));
    if !installed_here {
        return;
    }
    let restored = platform_win::setup_over::restore_state_from_rollback(&root);
    if restored == platform_win::setup_over::Restored::default() {
        return;
    }
    observer_log::init(&platform_win::logs_dir(), None);
    log_restore(&restored);
}

fn log_restore(restored: &platform_win::setup_over::Restored) {
    if restored.moved > 0 {
        tracing::info!(target: "setup", moved = restored.moved, "owner state restored after setup");
    }
    if restored.waiting > 0 {
        tracing::info!(target: "setup", waiting = restored.waiting, "older items left in the kept folder, their place is in use");
    }
    for (entry, error) in &restored.failed {
        tracing::warn!(target: "setup", %entry, %error, "owner state still to restore, retrying on next launch");
    }
}

/// Setup stopped the app to replace it, and a silent run never starts it again.
/// If it was running in this sign-in, start it once Setup has exited. Runs after
/// the state restore, which brings the running mark back with everything else.
fn start_again_after_setup() {
    let root = platform_win::local_data_root();
    if !platform_win::setup_restart::was_running_in_this_sign_in(&root) {
        return;
    }
    observer_log::init(&platform_win::logs_dir(), None);
    let started = std::env::current_exe().and_then(|exe| {
        platform_win::setup_restart::start_after_setup(&exe, &[observer_model::FROM_AUTOSTART_ARG])
    });
    match started {
        Ok(()) => tracing::info!(target: "setup", "app starts again once setup exits"),
        Err(error) => tracing::error!(target: "setup", %error, "app not started again after setup"),
    }
}

fn main() -> ExitCode {
    // A browser's native-messaging launch is decided before anything else —
    // before Velopack's hooks, logging, the single-instance gate or a window:
    // it is the browser host relay (when this build has it) or it exits.
    let early_args: Vec<String> = std::env::args().skip(1).collect();
    if early_args.iter().any(|a| a == "--desktop-url-helper") {
        let code = platform_win::desktop_activity::run_url_helper_cli();
        return ExitCode::from(code as u8);
    }
    if let Some(code) = browser::dispatch(&early_args) {
        return code;
    }

    observer_model::i18n::initialize(&platform_win::locale::preferred_languages());

    if let [verb, count] = early_args.as_slice() {
        if verb == "--windows-share-labels-v1" {
            return share_target::labels(count);
        }
    }
    if early_args == ["--receive-windows-share-v1"] {
        let root = platform_win::local_data_root().join("import");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        return match pl_transport_win::share_intake::receive(
            &root,
            std::io::stdin().lock(),
            now,
            |bytes| platform_win::screenshots::to_jpeg(bytes).map_err(|_| ()),
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    let is_veloapp = early_args
        .first()
        .is_some_and(|a| a.starts_with("--veloapp-"));

    // Before anything reads owner or update-auth state (including --apply-update),
    // finish any restore a Setup hook could not complete.
    let mut interrupted = if !is_veloapp {
        platform_win::setup_over::finish_interrupted_restore(&platform_win::local_data_root())
    } else {
        platform_win::setup_over::Restored::default()
    };

    if !is_veloapp
        && std::env::var_os("VELOPACK_RESTART").is_none()
        && early_args.iter().any(|a| a == "--apply-update")
    {
        return update::apply_pending_cli(&early_args);
    }

    // Velopack-aware entry — MUST run first after host mode. For the installer lifecycle args
    // (--veloapp-install / -updated / -obsolete / -uninstall) `run()` acts and
    // terminates the process. The uninstall fast-callback removes the per-user
    // autostart login item so no stale `Run` entry survives the app's removal —
    // only while the entry still names this executable, so it never deletes an
    // entry pointing at another copy (registration itself is ensured on every
    // normal launch by the copy that owns it, in the Tauri setup). For a normal
    // launch (no veloapp arg) `run()` is a no-op and falls through to the CLI
    // surface / GUI below.
    VelopackApp::build()
        // Unchecked autoapply would install the highest local full package with no signature check;
        // --apply-update is applied once above and apply_updates_and_restart restarts with empty argv;
        // VELOPACK_RESTART skips a second apply.
        .set_auto_apply_on_startup(false)
        .on_after_install_fast_callback(|_version| {
            keep_state_through_setup();
            share_target::register(share_target::Registration::Install);
            start_again_after_setup();
        })
        .on_after_update_fast_callback(|_version| {
            share_target::register(share_target::Registration::Install)
        })
        .on_before_uninstall_fast_callback(|_version| {
            share_target::register(share_target::Registration::Remove);
            if let Ok(exe) = std::env::current_exe() {
                let _ = platform_win::autostart::remove_login_item_if_matches(
                    platform_win::autostart::LOGIN_ITEM_NAME,
                    &exe,
                    &[observer_model::FROM_AUTOSTART_ARG],
                );
                if let Ok(current) = platform_win::scheme::read_scheme_command() {
                    if observer_model::scheme::scheme_uninstall_should_remove(
                        current.as_deref(),
                        &exe,
                    ) {
                        let _ = platform_win::scheme::remove_scheme_handler();
                    }
                }
                notify::remove_identity(&exe);
                #[cfg(feature = "browser-host")]
                browser::remove_registration(&exe);
                let root = platform_win::local_data_root();
                if platform_win::setup_over::is_installed_in(&exe, &root) {
                    platform_win::setup_over::remove_kept_state(&root);
                }
            }
        })
        .run();

    if is_veloapp {
        interrupted =
            platform_win::setup_over::finish_interrupted_restore(&platform_win::local_data_root());
    }

    let args: Vec<String> = std::env::args().skip(1).collect();

    // Agent-native CLI surface — handled before the GUI runtime boots.
    if args.iter().any(|a| a == "--dump-state" || a == "--healthz") {
        match health::dump_state_json() {
            Ok(json) => {
                println!("{json}");
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("failed to produce health dump: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    // The browser path's last published status (states and counts only).
    #[cfg(feature = "browser-host")]
    if args.iter().any(|a| a == "--browser-status") {
        return browser::status_cli();
    }

    // Headless check + stage of an update (readies it for --apply-update).
    if args.iter().any(|a| a == "--check-update") {
        return update::check_update_cli(&args);
    }

    // Agent-native exclusion diagnostic: the windows the enumerator sees on the
    // primary monitor, the active rules, and the resulting verdict, as JSON. Must
    // run in the interactive session to see the owner's desktop windows.
    if args.iter().any(|a| a == "--dump-windows") {
        println!("{}", exclusions::dump_windows_json());
        return ExitCode::SUCCESS;
    }

    // Operator integration mode. The selection predicate and every decision live
    // in the gated `pl-transport-win` crate; this is dispatch only.
    if let Some(code) = integration::dispatch(&args) {
        return code;
    }

    if args.iter().any(|a| a == "--log-path") {
        use std::io::Write as _;

        let path = observer_log::active_log_path(&platform_win::logs_dir());
        let absolute = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join(path)
        };
        let _ = writeln!(std::io::stdout(), "{}", absolute.display());
        return ExitCode::SUCCESS;
    }

    let mut open_view: Option<observer_model::View> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--open-view" {
            match args
                .get(i + 1)
                .and_then(|name| observer_model::View::parse(name))
            {
                Some(view) => open_view = Some(view),
                None => {
                    eprintln!(
                        "--open-view: unknown view; valid: {}",
                        observer_model::View::valid_list()
                    );
                    open_view = None;
                }
            }
            i += 1;
        }
        i += 1;
    }

    if !observer_model::setup::SETUP_SEQUENCE_ENABLED
        && args
            .iter()
            .any(|arg| observer_model::setup::is_setup_ingress(arg))
    {
        eprintln!("setup continuation is unavailable in this build");
        return ExitCode::FAILURE;
    }

    let ingress_plan = observer_model::journal_target::plan_launch_ingress(&args);
    let mut reload_setup = ingress_plan.reload_setup_handoff;
    let data_root = platform_win::local_data_root();
    let state_path = data_root.join("pairing.json");
    let answer_path = pl_transport_win::answer::answer_path(&state_path);
    let paired_load = pl_transport_win::credential::PairedState::load(&state_path).ok();
    let is_paired = paired_load.as_ref().is_some_and(|p| p.is_paired());
    let ceremony_active = paired_load.as_ref().is_some_and(|p| {
        if p.is_paired() {
            let cred = p.credential.as_ref().unwrap();
            let binding =
                pl_transport_win::ack::JournalIdentity::from_credential(cred).client_cert_sha256;
            let confirmed = pl_transport_win::answer::read_answer(&answer_path)
                .ok()
                .flatten()
                .is_some_and(|a| a.confirmed == binding);
            !confirmed
        } else {
            false
        }
    });

    for step in &ingress_plan.steps {
        match step {
            observer_model::journal_target::ArgIngressStep::Tile(_) => {}
            observer_model::journal_target::ArgIngressStep::Notice(_) => {}
            observer_model::journal_target::ArgIngressStep::JournalRoot => {
                if pl_transport_win::journal_target::clear(&data_root).is_err() {
                    journal_links::show_failure();
                    return ExitCode::FAILURE;
                }
            }
            observer_model::journal_target::ArgIngressStep::Target(target) => {
                if pl_transport_win::journal_target::store(&data_root, Some(target)).is_err() {
                    journal_links::show_failure();
                    return ExitCode::FAILURE;
                }
            }
            observer_model::journal_target::ArgIngressStep::SocialJoin(space_ref) => {
                if pl_transport_win::journal_target::store_social_join(&data_root, space_ref)
                    .is_err()
                {
                    journal_links::show_failure();
                    return ExitCode::FAILURE;
                }
            }
            observer_model::journal_target::ArgIngressStep::InvalidJournalLink => {
                if pl_transport_win::journal_target::store(&data_root, None).is_err() {
                    journal_links::show_failure();
                    return ExitCode::FAILURE;
                }
            }
            observer_model::journal_target::ArgIngressStep::SetupLinkCandidate(trimmed) => {
                #[cfg(all(windows, feature = "spl2"))]
                if pl_transport_win::enrollment::setup::desktop_invitation(trimmed) {
                    crate::control::request_pairing_prompt();
                    reload_setup = true;
                    continue;
                }
                if let Some(canonical) = pl_transport_win::pairing::normalize_desktop_link(trimmed)
                {
                    reload_setup = true;
                    #[cfg(all(windows, feature = "spl2"))]
                    if pl_transport_win::enrollment::setup::owns_profile(&state_path)
                        && !pl_transport_win::enrollment::setup::can_start(&state_path)
                    {
                        crate::control::request_pairing_prompt();
                        continue;
                    }
                    let _ = pl_transport_win::draft::write_draft_if_allowed(
                        &data_root,
                        &canonical,
                        is_paired,
                        ceremony_active,
                    );
                }
            }
            observer_model::journal_target::ArgIngressStep::SetupHandoff => {
                reload_setup = true;
            }
        }
    }

    let surface_on_launch = observer_model::launch_should_surface(&args);

    observer_log::init(
        &platform_win::logs_dir(),
        std::env::var("RUST_LOG").ok().as_deref(),
    );
    log_restore(&interrupted);
    app::run(
        open_view,
        surface_on_launch,
        ingress_plan.open_journal(),
        ingress_plan.open_journal_deep_link,
        reload_setup,
        ingress_plan.journal_link,
        ingress_plan.social_join,
        ingress_plan.web_tile,
        ingress_plan.notice,
    );
    ExitCode::SUCCESS
}
