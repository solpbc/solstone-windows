// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Tray icon and menu.
//!
//! The tray icon and tooltip are derived by
//! [`classify_tray`](observer_model::classify_tray) from the honest
//! [`HealthDump`](observer_model::HealthDump): app state plus sync state and
//! pause detail. Menu items carry ids from the contract SoT
//! (`observer_contract::tray::*`) so the FlaUI harness can find them on the native
//! UIA surface.
//!
//! Pause is a **submenu of durations** (15m / 30m / 1h / until I resume) to
//! macOS parity. A bounded pause auto-resumes when it elapses (the engine owns
//! the timer); the tray tooltip shows the live time remaining while paused.

use observer_model::i18n::{message, Value};
use std::sync::{Arc, Mutex};

use capture_engine::EngineCommand;
use observer_model::{
    attention_source, classify_tray, menu_status_line, no_journal_yet, owner_fault_detail,
    permission_blocked, AppPhase, HealthDump, JournalLink, PairingPhase, PauseReason, SourceKind,
    SyncSnapshot, TrayVisual,
};
use observer_update::UpdateNotice;
use tauri::image::Image;
use tauri::menu::{
    IsMenuItem, Menu, MenuBuilder, MenuItem, MenuItemBuilder, Submenu, SubmenuBuilder,
};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{App, Wry};
use tokio::sync::mpsc;

const PAUSE_15M_SECS: u64 = 15 * 60;
const PAUSE_30M_SECS: u64 = 30 * 60;
const PAUSE_1H_SECS: u64 = 60 * 60;

/// An operator pause command for the given duration (`None` = until I resume).
fn pause_for(duration_secs: Option<u64>) -> EngineCommand {
    EngineCommand::Pause {
        reason: PauseReason::Operator,
        duration_secs,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DynamicSlot {
    Attention,
    Update,
    Glow,
    Pause,
    Resume,
    Journal,
    CreateJournal,
    CheckUpdates,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrayVisibility {
    attention: bool,
    update: bool,
    glow: bool,
    paused: bool,
    paired: bool,
    /// No journal and none on the way.
    unclaimed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TraySlots {
    attention: bool,
    update: bool,
    glow_supported: bool,
    glow: bool,
    pause: bool,
    resume: bool,
    journal: bool,
    create_journal: bool,
    check_updates: bool,
}

impl TraySlots {
    fn initial(glow_supported: bool) -> Self {
        Self {
            attention: false,
            update: false,
            glow_supported,
            glow: false,
            pause: true,
            resume: false,
            journal: false,
            create_journal: false,
            check_updates: true,
        }
    }

    fn place_slot(
        shown: &mut bool,
        slot: DynamicSlot,
        want: bool,
        at: usize,
        apply: &mut impl FnMut(DynamicSlot, bool, usize) -> bool,
    ) {
        if *shown == want {
            return;
        }
        if apply(slot, want, at) {
            *shown = want;
        }
    }

    /// Reconcile dynamic tray items from the `init()` baseline:
    /// `[attention?], [update?], status, [glow?], pause|resume, open_settings, [journal? | create_journal?], about, [check_updates?], quit`.
    fn reconcile(
        &mut self,
        want: TrayVisibility,
        mut apply: impl FnMut(DynamicSlot, bool, usize) -> bool,
    ) {
        Self::place_slot(
            &mut self.attention,
            DynamicSlot::Attention,
            want.attention,
            0,
            &mut apply,
        );

        let update_at = usize::from(self.attention);
        Self::place_slot(
            &mut self.update,
            DynamicSlot::Update,
            want.update,
            update_at,
            &mut apply,
        );

        let above_status = usize::from(self.attention) + usize::from(self.update);
        if self.glow_supported {
            Self::place_slot(
                &mut self.glow,
                DynamicSlot::Glow,
                want.paired && want.glow,
                above_status + 1,
                &mut apply,
            );
        }

        let pause_at = above_status + 1 + usize::from(self.glow);
        if want.paused {
            Self::place_slot(
                &mut self.pause,
                DynamicSlot::Pause,
                false,
                pause_at,
                &mut apply,
            );
            Self::place_slot(
                &mut self.resume,
                DynamicSlot::Resume,
                true,
                pause_at,
                &mut apply,
            );
        } else {
            Self::place_slot(
                &mut self.resume,
                DynamicSlot::Resume,
                false,
                pause_at,
                &mut apply,
            );
            Self::place_slot(
                &mut self.pause,
                DynamicSlot::Pause,
                true,
                pause_at,
                &mut apply,
            );
        }

        let pause_count = usize::from(self.pause) + usize::from(self.resume);
        let journal_at = pause_at + pause_count + 1;
        Self::place_slot(
            &mut self.journal,
            DynamicSlot::Journal,
            want.paired,
            journal_at,
            &mut apply,
        );

        let create_at = journal_at + usize::from(self.journal);
        Self::place_slot(
            &mut self.create_journal,
            DynamicSlot::CreateJournal,
            want.unclaimed,
            create_at,
            &mut apply,
        );

        // Under about, while no update line shows.
        let check_at = create_at + usize::from(self.create_journal) + 1;
        Self::place_slot(
            &mut self.check_updates,
            DynamicSlot::CheckUpdates,
            !want.update,
            check_at,
            &mut apply,
        );
    }
}

pub struct TrayMenu {
    tray: TrayIcon,
    menu: Menu<Wry>,
    attention: MenuItem<Wry>,
    update: MenuItem<Wry>,
    status: MenuItem<Wry>,
    pause: Submenu<Wry>,
    resume: MenuItem<Wry>,
    glow: Option<MenuItem<Wry>>,
    journal: MenuItem<Wry>,
    create_journal: MenuItem<Wry>,
    check_updates: MenuItem<Wry>,
    attention_target: Arc<Mutex<&'static str>>,
    slots: TraySlots,
    /// The icon's visual, and whether it carries the attention dot.
    icon_shown: Option<(TrayVisual, bool)>,
    tooltip_shown: Option<String>,
    status_shown: Option<String>,
    attention_text_shown: Option<String>,
    update_text_shown: Option<String>,
    journal_enabled_shown: Option<bool>,
}

/// Install the tray icon and its native menu.
pub fn init(
    app: &mut App,
    cmd_tx: mpsc::UnboundedSender<EngineCommand>,
) -> tauri::Result<TrayMenu> {
    let mi_pause_15 = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_PAUSE_15M,
        &message("windows.ui.value15minutes", &[]),
    )
    .build(app)?;
    let mi_pause_30 = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_PAUSE_30M,
        &message("windows.ui.value30minutes", &[]),
    )
    .build(app)?;
    let mi_pause_1h = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_PAUSE_1H,
        &message("windows.ui.value1hour", &[]),
    )
    .build(app)?;
    let mi_pause_indef = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_PAUSE_INDEFINITE,
        &message("windows.ui.untiliresume", &[]),
    )
    .build(app)?;

    let pause = SubmenuBuilder::with_id(
        app,
        observer_contract::tray::MENU_PAUSE,
        &message("windows.desktop.shared.setup.wizardpausefailure", &[]),
    )
    .item(&mi_pause_15)
    .item(&mi_pause_30)
    .item(&mi_pause_1h)
    .item(&mi_pause_indef)
    .build()?;

    let resume = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_RESUME,
        &message("windows.desktop.shared.setup.wizardpausefailure2", &[]),
    )
    .build(app)?;
    let attention = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_ATTENTION,
        &message("windows.desktop.shared.copy.settingstabattentiona11y", &[]),
    )
    .build(app)?;
    let update = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_UPDATE,
        &message("windows.tray.updateavailable", &[]),
    )
    .build(app)?;
    let check_updates = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_CHECK_UPDATES,
        &message("windows.tray.checkforupdates", &[]),
    )
    .build(app)?;
    let status = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_STATUS,
        &message("windows.ui.connecting", &[]),
    )
    .enabled(false)
    .build(app)?;
    let journal = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_OPEN_JOURNAL,
        &message("windows.desktop.shared.copy.settingsjournalopen", &[]),
    )
    .build(app)?;
    let create_journal = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_CREATE_JOURNAL,
        &message("windows.local.create", &[]),
    )
    .build(app)?;
    let glow = if crate::glow::ENABLED {
        Some(MenuItemBuilder::with_id("glow", &message("windows.glow.menu.item", &[])).build(app)?)
    } else {
        None
    };
    let open_settings = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_OPEN_SETTINGS,
        &message("windows.ui.opensettings", &[]),
    )
    .build(app)?;
    let about = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_ABOUT,
        &message("windows.desktop.shared.app.aboutsolstone", &[]),
    )
    .build(app)?;
    let quit = MenuItemBuilder::with_id(
        observer_contract::tray::MENU_QUIT,
        &message("windows.ui.quitsolstone", &[]),
    )
    .build(app)?;

    // Status, pause, settings, about, check for updates, quit. Attention, the
    // update line, glow (directly below status), resume, and the journal are
    // inserted when the state calls for them. Pause and resume are never both
    // here, nor the update line and the check.
    let menu = MenuBuilder::new(app)
        .item(&status)
        .item(&pause)
        .item(&open_settings)
        .item(&about)
        .item(&check_updates)
        .item(&quit)
        .build()?;

    let (visual, _starting) = classify_tray(
        AppPhase::Starting,
        &SyncSnapshot::default(),
        None,
        None,
        None,
        false,
    );

    let attention_target = Arc::new(Mutex::new("sources"));
    let attention_for_event = Arc::clone(&attention_target);
    let tray = TrayIconBuilder::with_id(observer_contract::tray::ROOT)
        .menu(&menu)
        .icon(icon_for(visual, false))
        // Windows keeps the first tooltip as the icon's name in the taskbar and
        // its settings, ahead of every later one, so it is the app's name.
        .tooltip("solstone")
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            observer_contract::tray::MENU_ATTENTION => {
                let source = attention_for_event
                    .lock()
                    .map(|slot| *slot)
                    .unwrap_or("sources");
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_settings_internal(&app, source);
                });
            }
            observer_contract::tray::MENU_UPDATE => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_settings_updates(&app);
                });
            }
            observer_contract::tray::MENU_CHECK_UPDATES => {
                use tauri::Manager;
                app.state::<crate::update::UpdateController>().check();
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_settings_updates(&app);
                });
            }
            observer_contract::tray::MENU_PAUSE_15M => {
                let _ = cmd_tx.send(pause_for(Some(PAUSE_15M_SECS)));
            }
            observer_contract::tray::MENU_PAUSE_30M => {
                let _ = cmd_tx.send(pause_for(Some(PAUSE_30M_SECS)));
            }
            observer_contract::tray::MENU_PAUSE_1H => {
                let _ = cmd_tx.send(pause_for(Some(PAUSE_1H_SECS)));
            }
            observer_contract::tray::MENU_PAUSE_INDEFINITE => {
                let _ = cmd_tx.send(pause_for(None));
            }
            observer_contract::tray::MENU_RESUME => {
                let _ = cmd_tx.send(EngineCommand::Resume);
            }
            observer_contract::tray::MENU_RESTART_OBSERVING => {
                let _ = cmd_tx.send(EngineCommand::Resume);
            }
            observer_contract::tray::MENU_BROWSERS => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_settings(&app);
                });
            }
            observer_contract::tray::MENU_OPEN_JOURNAL => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    use tauri::Manager;
                    let state = app.state::<crate::app::AppState>();
                    open_journal_from_menu(&state, &app, Some(&app)).await;
                });
            }
            observer_contract::tray::MENU_CREATE_JOURNAL => {
                let app = app.clone();
                std::thread::spawn(move || {
                    // The window has the same button, and the link to copy.
                    if crate::ipc::open_journal_setup(app.clone()).is_err() {
                        let _ = crate::windows::open_settings(&app);
                    }
                });
            }
            observer_contract::tray::MENU_OPEN_SETTINGS => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_settings(&app);
                });
            }
            observer_contract::tray::MENU_GET_HELP => {
                use tauri_plugin_opener::OpenerExt;
                let _ = app
                    .opener()
                    .open_url(crate::support::HELP_URL, None::<&str>);
            }
            observer_contract::tray::MENU_REPORT_PROBLEM => {
                use tauri::Manager;
                use tauri_plugin_opener::OpenerExt;
                let state = app.state::<crate::app::AppState>();
                if let Ok(dump) = state.health.lock().map(|health| health.clone()) {
                    let _ = app
                        .opener()
                        .open_url(crate::support::report_url(&dump), None::<&str>);
                };
            }
            observer_contract::tray::MENU_ABOUT => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::windows::open_about(&app);
                });
            }
            "glow" => crate::glow::open(),
            observer_contract::tray::MENU_QUIT => crate::lifecycle::quit(app),
            _ => {}
        })
        .build(app)?;

    let glow_supported = glow.is_some();
    Ok(TrayMenu {
        tray,
        menu,
        attention,
        update,
        status,
        pause,
        resume,
        glow,
        journal,
        create_journal,
        check_updates,
        attention_target,
        slots: TraySlots::initial(glow_supported),
        icon_shown: None,
        tooltip_shown: None,
        status_shown: None,
        attention_text_shown: None,
        update_text_shown: None,
        journal_enabled_shown: None,
    })
}

/// The attention row is named for the owner. The page route is the source id.
pub(crate) fn attention_route(name: &str) -> &str {
    match name {
        "Obsidian" => "obsidian",
        other => other,
    }
}

fn apply_slot(menu: &Menu<Wry>, item: &impl IsMenuItem<Wry>, want: bool, at: usize) -> bool {
    let result = if want {
        menu.insert(item, at)
    } else {
        menu.remove(item)
    };
    result.is_ok()
}

/// Hand `value` to the tray only when it differs from what the tray already
/// shows. A value the tray refused is offered again on the next render.
fn show<T: PartialEq>(shown: &mut Option<T>, value: T, apply: impl FnOnce(&T) -> bool) {
    if shown.as_ref() == Some(&value) {
        return;
    }
    if apply(&value) {
        *shown = Some(value);
    }
}

/// The tray menu's update line for `notice`.
fn update_line(notice: UpdateNotice) -> String {
    match notice {
        UpdateNotice::Ready => message("windows.tray.updateready", &[]),
        UpdateNotice::Available => message("windows.tray.updateavailable", &[]),
        UpdateNotice::CheckFailed => message("windows.tray.updatecheckfailed", &[]),
        UpdateNotice::InstallFailed => message("windows.ui.couldntinstallupdate", &[]),
    }
}

/// Classify the tray visual and permission-blocked source from `dump` without
/// mutating tray widgets. Called on the live pre-frame dump so screenshot
/// frames never drive `TransitionNotifier` or device-history recording.
pub fn classify_for_notice(dump: &HealthDump) -> (TrayVisual, Option<SourceKind>) {
    let fault_detail = owner_fault_detail(&dump.sources, dump.storage.as_ref(), |kind| {
        dump.setup.is_enabled(kind)
    });
    let blocked = permission_blocked(&dump.sources, |kind| dump.setup.is_enabled(kind));
    let deliberate_off = dump.setup.deliberate_off();
    let (visual, _tooltip) = classify_tray(
        dump.app_state,
        &dump.sync,
        dump.pause.as_ref(),
        fault_detail.as_deref(),
        blocked,
        deliberate_off,
    );
    (visual, blocked)
}

/// Re-render the tray from `dump` and the update `notice`; returns what it
/// shows, for the notifier. The icon carries its dot whenever the menu names
/// an update or a source needing attention, so the dot always has words.
pub fn apply_state(
    menu: &mut TrayMenu,
    dump: &HealthDump,
    notice: Option<UpdateNotice>,
    mic_all_disabled: bool,
) -> (TrayVisual, Option<SourceKind>) {
    let fault_detail = owner_fault_detail(&dump.sources, dump.storage.as_ref(), |kind| {
        dump.setup.is_enabled(kind)
    });
    let blocked = permission_blocked(&dump.sources, |kind| dump.setup.is_enabled(kind));
    let deliberate_off = dump.setup.deliberate_off();
    let (visual, tooltip) = classify_tray(
        dump.app_state,
        &dump.sync,
        dump.pause.as_ref(),
        fault_detail.as_deref(),
        blocked,
        deliberate_off,
    );

    #[cfg(feature = "browser-host")]
    let browsers = crate::browser::needs_attention();
    #[cfg(not(feature = "browser-host"))]
    let browsers = false;
    let imports_attention =
        dump.sync.imports_need_owner || crate::import_discovery::takeout_photos_needs_attention();
    let source = attention_source(
        &dump.sources,
        |kind| dump.setup.is_enabled(kind),
        browsers,
        crate::obsidian::needs_attention(),
        crate::screenshots::needs_attention(),
        crate::folders::needs_attention(),
        imports_attention,
        dump.app_state == AppPhase::Paused,
        mic_all_disabled,
    );

    let tray = &menu.tray;
    let dot = notice.is_some() || source.is_some();
    show(&mut menu.icon_shown, (visual, dot), |(visual, dot)| {
        tray.set_icon(Some(icon_for(*visual, *dot))).is_ok()
    });
    show(&mut menu.tooltip_shown, tooltip, |tooltip| {
        tray.set_tooltip(Some(tooltip.as_str())).is_ok()
    });
    let status = &menu.status;
    show(&mut menu.status_shown, menu_status_line(dump), |line| {
        status.set_text(line).is_ok()
    });
    if let Some(name) = source {
        let attention = &menu.attention;
        show(
            &mut menu.attention_text_shown,
            message(
                "windows.ui.arg0needsattention",
                &[(
                    "arg0",
                    Value::String(&(owner_attention_name(name)).to_string()),
                )],
            ),
            |text| attention.set_text(text).is_ok(),
        );
        if let Ok(mut slot) = menu.attention_target.lock() {
            *slot = attention_route(name);
        }
    }
    if let Some(notice) = notice {
        let update = &menu.update;
        show(&mut menu.update_text_shown, update_line(notice), |text| {
            update.set_text(text).is_ok()
        });
    }

    let paused = dump.app_state == AppPhase::Paused;
    let paired = dump.sync.pairing.phase == PairingPhase::Paired;
    let want = TrayVisibility {
        attention: source.is_some(),
        update: notice.is_some(),
        glow: crate::glow::ready(),
        paused,
        paired,
        unclaimed: no_journal_yet(dump),
    };
    let native_menu = &menu.menu;
    let attention = &menu.attention;
    let update = &menu.update;
    let glow = menu.glow.as_ref();
    let pause = &menu.pause;
    let resume = &menu.resume;
    let journal = &menu.journal;
    let create_journal = &menu.create_journal;
    let check_updates = &menu.check_updates;
    menu.slots.reconcile(want, |slot, insert, at| match slot {
        DynamicSlot::Attention => apply_slot(native_menu, attention, insert, at),
        DynamicSlot::Update => apply_slot(native_menu, update, insert, at),
        DynamicSlot::Glow => glow.is_some_and(|item| apply_slot(native_menu, item, insert, at)),
        DynamicSlot::Pause => apply_slot(native_menu, pause, insert, at),
        DynamicSlot::Resume => apply_slot(native_menu, resume, insert, at),
        DynamicSlot::Journal => apply_slot(native_menu, journal, insert, at),
        DynamicSlot::CreateJournal => apply_slot(native_menu, create_journal, insert, at),
        DynamicSlot::CheckUpdates => apply_slot(native_menu, check_updates, insert, at),
    });

    let reachable = matches!(dump.sync.journal_link, Some(JournalLink::Connected));
    let journal = &menu.journal;
    sync_journal_enabled(
        &mut menu.journal_enabled_shown,
        paired && menu.slots.journal,
        reachable,
        |enabled| journal.set_enabled(enabled).is_ok(),
    );
    (visual, blocked)
}

fn sync_journal_enabled(
    shown: &mut Option<bool>,
    visible: bool,
    reachable: bool,
    mut apply: impl FnMut(bool) -> bool,
) {
    if visible {
        show(shown, reachable, |enabled| apply(*enabled));
    } else {
        *shown = None;
    }
}

fn icon_for(visual: TrayVisual, dot: bool) -> Image<'static> {
    let bytes = match (visual, dot) {
        (TrayVisual::Healthy, false) => include_bytes!("../icons/tray/healthy.ico").as_slice(),
        (TrayVisual::Healthy, true) => include_bytes!("../icons/tray/healthy-dot.ico").as_slice(),
        (TrayVisual::Connecting, false) => {
            include_bytes!("../icons/tray/connecting.ico").as_slice()
        }
        (TrayVisual::Connecting, true) => {
            include_bytes!("../icons/tray/connecting-dot.ico").as_slice()
        }
        (TrayVisual::Paused | TrayVisual::Off, false) => {
            include_bytes!("../icons/tray/paused.ico").as_slice()
        }
        (TrayVisual::Paused | TrayVisual::Off, true) => {
            include_bytes!("../icons/tray/paused-dot.ico").as_slice()
        }
        (TrayVisual::Offline, false) => include_bytes!("../icons/tray/offline.ico").as_slice(),
        (TrayVisual::Offline, true) => include_bytes!("../icons/tray/offline-dot.ico").as_slice(),
        (TrayVisual::Error | TrayVisual::NeedsPermission, false) => {
            include_bytes!("../icons/tray/error.ico").as_slice()
        }
        (TrayVisual::Error | TrayVisual::NeedsPermission, true) => {
            include_bytes!("../icons/tray/error-dot.ico").as_slice()
        }
    };
    Image::from_bytes(bytes).expect("bundled tray icon is a valid ICO")
}

pub(crate) async fn open_journal_from_menu<S: crate::windows::JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) {
    let _ = crate::windows::open_journal(state, surface, app).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_render_hands_the_tray_nothing() {
        let mut shown = None;
        let mut sets = 0;
        for _ in 0..100 {
            show(&mut shown, "observing".to_string(), |_| {
                sets += 1;
                true
            });
        }
        assert_eq!(sets, 1);
        show(&mut shown, "paused".to_string(), |_| {
            sets += 1;
            true
        });
        assert_eq!(sets, 2);
    }

    #[test]
    fn a_value_the_tray_refused_is_offered_again() {
        let mut shown = None;
        let mut sets = 0;
        show(&mut shown, TrayVisual::Healthy, |_| {
            sets += 1;
            false
        });
        show(&mut shown, TrayVisual::Healthy, |_| {
            sets += 1;
            true
        });
        show(&mut shown, TrayVisual::Healthy, |_| {
            sets += 1;
            true
        });
        assert_eq!(sets, 2);
        assert_eq!(shown, Some(TrayVisual::Healthy));
    }

    fn slot_name(slot: DynamicSlot) -> &'static str {
        match slot {
            DynamicSlot::Attention => "attention",
            DynamicSlot::Update => "update",
            DynamicSlot::Glow => "glow",
            DynamicSlot::Pause => "pause",
            DynamicSlot::Resume => "resume",
            DynamicSlot::Journal => "journal",
            DynamicSlot::CreateJournal => "create_journal",
            DynamicSlot::CheckUpdates => "check_updates",
        }
    }

    fn expected_order(want: TrayVisibility, glow_supported: bool) -> Vec<&'static str> {
        let mut out = Vec::new();
        if want.attention {
            out.push("attention");
        }
        if want.update {
            out.push("update");
        }
        out.push("status");
        if glow_supported && want.paired && want.glow {
            out.push("glow");
        }
        out.push(if want.paused { "resume" } else { "pause" });
        out.push("open_settings");
        if want.paired {
            out.push("journal");
        }
        if want.unclaimed {
            out.push("create_journal");
        }
        out.push("about");
        if !want.update {
            out.push("check_updates");
        }
        out.push("quit");
        out
    }

    #[test]
    fn tray_reconcile_places_glow_directly_under_status_across_all_transitions() {
        let all_states: Vec<TrayVisibility> = (0u8..48)
            .map(|bits| TrayVisibility {
                attention: bits & 1 != 0,
                update: bits & 2 != 0,
                glow: bits & 4 != 0,
                paused: bits & 8 != 0,
                // Paired, no journal yet, or neither: a journal on the way.
                paired: bits >> 4 == 1,
                unclaimed: bits >> 4 == 2,
            })
            .collect();

        for glow_supported in [false, true] {
            let mut slots = TraySlots::initial(glow_supported);
            let mut items = vec![
                "status",
                "pause",
                "open_settings",
                "about",
                "check_updates",
                "quit",
            ];

            for &from in &all_states {
                for &to in &all_states {
                    for target in [from, to] {
                        slots.reconcile(target, |slot, insert, at| {
                            let name = slot_name(slot);
                            if insert {
                                assert!(
                                    !items.contains(&name),
                                    "duplicate insert of {name} into {items:?}"
                                );
                                items.insert(at, name);
                            } else {
                                let pos =
                                    items.iter().position(|&x| x == name).unwrap_or_else(|| {
                                        panic!("missing {name} to remove from {items:?}")
                                    });
                                items.remove(pos);
                            }
                            true
                        });
                        assert_eq!(
                            items,
                            expected_order(target, glow_supported),
                            "mismatch for glow_supported={glow_supported}, target={target:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn journal_enabled_guard_deduplicates_and_resets_when_unpaired() {
        let mut shown: Option<bool> = None;
        let mut applied: Vec<bool> = Vec::new();

        // Visible + unreachable applies once; repeated identical state is a no-op.
        sync_journal_enabled(&mut shown, true, false, |e| {
            applied.push(e);
            true
        });
        sync_journal_enabled(&mut shown, true, false, |e| {
            applied.push(e);
            true
        });
        assert_eq!(applied, vec![false]);

        // Hidden / unpaired clears cached state so re-insertion with `false` re-applies.
        sync_journal_enabled(&mut shown, false, false, |e| {
            applied.push(e);
            true
        });
        sync_journal_enabled(&mut shown, true, false, |e| {
            applied.push(e);
            true
        });
        assert_eq!(applied, vec![false, false]);

        // Transitioning to reachable applies once.
        sync_journal_enabled(&mut shown, true, true, |e| {
            applied.push(e);
            true
        });
        sync_journal_enabled(&mut shown, true, true, |e| {
            applied.push(e);
            true
        });
        assert_eq!(applied, vec![false, false, true]);
    }
}

fn owner_attention_name(name: &str) -> String {
    match name {
        "audio" => message("windows.ui.audio", &[]),
        "screen" => message("windows.ui.screen", &[]),
        "browsers" => message("windows.ui.browsers", &[]),
        "screenshots" => message("windows.ui.screenshots", &[]),
        "folders" => message("windows.folders.tiletitle", &[]),
        "import" => message("windows.ui.import", &[]),
        _ => name.to_string(),
    }
}
