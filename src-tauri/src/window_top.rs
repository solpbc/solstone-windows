// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The top of Home and of the journal window: the strip that moves them, their
//! buttons, full screen, the keys that belong to the window, and the place the
//! journal window was left. None of it waits for the page.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use journal_window::placement::Placement;
use journal_window::window_host::{self, Message, Page};
use journal_window::window_strip::{Shortcut, Span};
use observer_model::i18n::message as copy;
use platform_win::window_strip::{self, Document, Event};
use tauri::{Manager, WebviewWindow};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Home,
    Journal,
}

/// There is one journal window at a time.
#[derive(Default)]
struct Journal {
    /// The window all of this is about.
    owner: isize,
    page: Page,
    /// The place last written to disk.
    placement: Option<Placement>,
    /// The page doesn't know the strip and starts below it.
    below: bool,
    /// The page shows, with nothing of the app's over it.
    shows: bool,
}

static JOURNAL: LazyLock<Mutex<Journal>> = LazyLock::new(Mutex::default);

fn journal() -> MutexGuard<'static, Journal> {
    JOURNAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn owner(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|hwnd| hwnd.0 as isize)
}

/// On the window thread, before the window shows and before the journal's
/// first document.
pub fn install(window: &WebviewWindow, kind: Kind) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as isize;
    let failed = |what: String| tauri::Error::Io(std::io::Error::other(what));
    let controller = crate::dashboard_lock::take_controller(window)
        .ok_or_else(|| failed("window view".into()))?;
    if kind == Kind::Journal {
        let mut journal = journal();
        journal.owner = hwnd;
        journal.page.renew();
        journal.below = true;
        journal.shows = false;
        drop(journal);
        let target = window.clone();
        window_strip::on_document(&controller, move |document| on_document(&target, &document));
    }
    let target = window.clone();
    window_strip::install(
        hwnd,
        controller,
        &copy("windows.window.exitfullscreen", &[]),
        matches!(window.theme(), Ok(tauri::Theme::Dark)),
        // Until a document says it draws under the strip.
        kind == Kind::Journal,
        move |event| on_event(&target, kind, event),
    )
    .map_err(|error| failed(error.to_string()))?;
    let seen = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::ThemeChanged(theme) => {
            window_strip::set_dark(hwnd, *theme == tauri::Theme::Dark);
            if kind == Kind::Journal {
                follow_ground(&seen);
            }
        }
        tauri::WindowEvent::CloseRequested { .. } if kind == Kind::Journal => remember(&seen),
        tauri::WindowEvent::Destroyed if kind == Kind::Journal => {
            let mut journal = journal();
            if journal.owner == hwnd {
                journal.page = Page::default();
                journal.shows = false;
            }
        }
        _ => {}
    });
    Ok(())
}

fn on_event(window: &WebviewWindow, kind: Kind, event: Event) {
    let is_journal = kind == Kind::Journal;
    match event {
        Event::Height(height) => {
            if let Some(owner) = owner(window) {
                let script = if is_journal {
                    window_host::script(&window_host::room(height))
                } else {
                    format!(
                        "document.documentElement?.style.setProperty('--window-top','{height}px');"
                    )
                };
                window_strip::set_page_script(owner, &script);
            }
        }
        Event::Settled if is_journal => remember(window),
        Event::Settled => {}
        Event::LeaveFullScreen => leave_full_screen(window),
        Event::EscapeInPage if is_journal && is_full(window) => {
            if crate::dashboard_lock::journal_covered(window.label()) {
                leave_full_screen(window);
            } else {
                leave_if_page_is_gone(window);
            }
        }
        Event::EscapeInPage => {}
        Event::Key(Shortcut::Escape) if is_journal => leave_full_screen(window),
        Event::Key(Shortcut::FullScreen) if is_journal && is_open(window) => {
            let _ = window.set_fullscreen(!is_full(window));
        }
        Event::Key(Shortcut::Close) if is_open(window) => {
            let _ = window.close();
        }
        Event::Key(Shortcut::Home) => {
            let app = window.app_handle().clone();
            std::thread::spawn(move || {
                if let Err(error) = crate::windows::show_home(&app) {
                    tracing::warn!(target: "window", label = "settings", %error, "home key");
                }
            });
        }
        Event::Key(Shortcut::View(view)) if is_journal => {
            if is_open(window) && journal().page.ask(view) {
                send_view(window);
            }
        }
        Event::Key(Shortcut::View(view)) => open_view(window.app_handle(), view),
        Event::Key(
            Shortcut::Escape | Shortcut::FullScreen | Shortcut::Close | Shortcut::Nothing,
        ) => {}
    }
}

fn is_full(window: &WebviewWindow) -> bool {
    window.is_fullscreen().unwrap_or(false)
}

fn is_open(window: &WebviewWindow) -> bool {
    window.is_visible().unwrap_or(false)
}

/// Leaving full screen shows a window that was put away, so only an open one
/// leaves it. On the window thread, where it can't be put away in between.
fn leave_full_screen(window: &WebviewWindow) {
    if is_open(window) && is_full(window) {
        let _ = window.set_fullscreen(false);
    }
}

/// The page has the first use of Escape and says when it had none. One that
/// can't answer at all has no use for it either.
fn leave_if_page_is_gone(window: &WebviewWindow) {
    let answered = Arc::new(AtomicBool::new(false));
    let answer = answered.clone();
    let asked = window.eval_with_callback("1", move |_| answer.store(true, Ordering::Release));
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        if asked.is_ok() {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        if !answered.load(Ordering::Acquire) {
            let target = window.clone();
            let _ = window.run_on_main_thread(move || leave_full_screen(&target));
        }
    });
}

/// Home's own page. It can begin before the app has said how much room there is.
pub fn home_loaded(window: &WebviewWindow) {
    if let Some(owner) = owner(window) {
        window_strip::repeat_page_script(owner);
    }
}

/// From the page, on the window thread and inside a call from the web view,
/// where the window itself must not change.
pub fn message(window: &WebviewWindow, message: Message) {
    match message {
        Message::Escape => {
            if let Some(owner) = owner(window) {
                window_strip::ask(owner, Event::LeaveFullScreen);
            }
        }
        Message::Menu => {
            let view = {
                let mut journal = journal();
                journal.below = false;
                journal.page.menu()
            };
            // An older page's color ends here.
            follow_ground(window);
            if let Some(owner) = owner(window) {
                window_strip::set_below(owner, false);
                // In case this document began before the last change of it.
                window_strip::repeat_page_script(owner);
            }
            if let Some(view) = view {
                let _ = window.eval(window_host::script(&view));
            }
        }
    }
}

fn on_document(window: &WebviewWindow, document: &Document) {
    let url = tauri::Url::parse(&document.url).ok();
    let path = url.as_ref().map_or("", |url| url.path());
    let under = {
        let mut journal = journal();
        let under = journal
            .page
            .document(path, document.status, document.content_type.as_deref());
        if let Some(under) = under {
            journal.below = !under;
        }
        under
    };
    if let (Some(under), Some(owner)) = (under, owner(window)) {
        window_strip::set_below(owner, !under);
        follow_ground(window);
    }
}

/// Whether the page shows now, or the app's own cover does.
pub fn page_shows(window: &WebviewWindow, shows: bool) {
    if std::mem::replace(&mut journal().shows, shows) != shows {
        follow_ground(window);
    }
}

/// The strip above an older page has that page's color for the hour, which
/// moves on through the day. Above the cover it has the cover's.
fn follow_ground(window: &WebviewWindow) {
    static TURN: AtomicU64 = AtomicU64::new(0);
    let turn = TURN.fetch_add(1, Ordering::AcqRel) + 1;
    let follows = move || {
        let journal = journal();
        TURN.load(Ordering::Acquire) == turn && journal.below && journal.shows
    };
    if !follows() {
        set_ground(window, None);
        return;
    }
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        // The page paints soon after it starts, then once a minute.
        for wait in [0, 100, 300, 600, 2_000]
            .into_iter()
            .chain(std::iter::repeat(15_000))
        {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            if !follows() {
                return;
            }
            let target = window.clone();
            let asked = window.eval_with_callback(window_host::GROUND, move |answer| {
                if follows() {
                    set_ground(&target, window_host::ground(&answer));
                }
            });
            if asked.is_err() {
                return;
            }
        }
    });
}

/// Another document starts in the journal window, or the page's process ended.
pub fn navigation() {
    journal().page.navigation();
}

/// Closed or kept out of sight: a number still waiting ends here.
pub fn put_away() {
    journal().page.put_away();
}

fn send_view(window: &WebviewWindow) {
    let view = journal().page.take();
    if let Some(view) = view {
        let _ = window.eval(window_host::script(&view));
    }
}

/// A number pressed on Home. The journal opens or comes forward first.
fn open_view(app: &tauri::AppHandle, view: u8) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<crate::app::AppState>();
        let paired = state
            .sync
            .lock()
            .is_ok_and(|sync| sync.pairing.phase == observer_model::PairingPhase::Paired);
        if !paired {
            return;
        }
        if !journal().page.ask(view) {
            return;
        }
        if crate::windows::open_journal(&state, &app, Some(&app))
            .await
            .is_err()
        {
            put_away();
            return;
        }
        if let Some(window) = crate::windows::opened_journal_window(&app) {
            send_view(&window);
        }
    });
}

fn set_ground(window: &WebviewWindow, ground: Option<(u8, u8, u8)>) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Some(owner) = owner(&target) {
            window_strip::set_ground(owner, ground);
        }
    });
}

/// Both the monitor and the frame are measured after the strip is installed,
/// before showing the window. All coordinates include the native border.
pub fn fit_new(window: &WebviewWindow, kind: Kind) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let rect = |pos: tauri::PhysicalPosition<i32>, size: tauri::PhysicalSize<u32>| Span {
        left: pos.x,
        top: pos.y,
        right: pos.x + size.width as i32,
        bottom: pos.y + size.height as i32,
    };
    let area = monitor.work_area();
    let work = rect(area.position, area.size);
    let outer = rect(window.outer_position()?, window.outer_size()?);
    let span = outer.fit_new(work, kind == Kind::Journal);
    if span != outer {
        window_strip::put(
            window.hwnd()?.0 as isize,
            &Placement {
                span,
                maximized: false,
                dpi: (monitor.scale_factor() * 96.0).round() as u32,
            },
        );
    }
    Ok(())
}

fn place_file() -> std::path::PathBuf {
    platform_win::local_data_root().join("journal-window.json")
}

/// Keep where the journal window is, on the window thread, while it shows.
pub fn remember(window: &WebviewWindow) {
    let Some(place) = owner(window).and_then(window_strip::placement) else {
        return;
    };
    if let Err(error) = save_place(&place_file(), &mut journal().placement, place) {
        tracing::warn!(target: "window", label = "journal", %error, "window place not saved");
    }
}

fn save_place(
    path: &std::path::Path,
    last: &mut Option<Placement>,
    place: Placement,
) -> std::io::Result<()> {
    if *last == Some(place) {
        return Ok(());
    }
    let next = path.with_extension("json.new");
    // A half-written file must not cost the owner the last good one.
    std::fs::write(&next, place.write().to_string())?;
    std::fs::rename(next, path)?;
    *last = Some(place);
    Ok(())
}

/// Put a new journal window where the last one was left. `false` when there
/// is no such place.
pub fn restore(window: &WebviewWindow) -> bool {
    let place = std::fs::read(place_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|value| Placement::read(&value))
        .and_then(|place| place.fit(&window_strip::displays()));
    let (Some(place), Some(owner)) = (place, owner(window)) else {
        return false;
    };
    window_strip::put(owner, &place);
    if place.maximized {
        let _ = window.maximize();
    }
    true
}

/// A window that was put away opens again as a window, on a display that is
/// there. One that is still open stays as it is.
pub fn before_show(window: &WebviewWindow) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if is_open(&target) {
            return;
        }
        if is_full(&target) {
            let _ = target.set_fullscreen(false);
        }
        if let Some(owner) = owner(&target) {
            window_strip::keep_on_screen(owner);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_retries_the_same_place_after_a_failed_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("journal-window.json");
        let stage = path.with_extension("json.new");
        let mut last = None;
        let mut place = Placement {
            span: Span {
                left: 50,
                top: 40,
                right: 750,
                bottom: 600,
            },
            maximized: false,
            dpi: 96,
        };
        save_place(&path, &mut last, place).unwrap();
        let good = std::fs::read(&path).unwrap();
        std::fs::create_dir(&stage).unwrap();
        place.span.left = 120;
        assert!(save_place(&path, &mut last, place).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), good);
        std::fs::remove_dir(stage).unwrap();
        save_place(&path, &mut last, place).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            Placement::read(&serde_json::from_slice(&bytes).unwrap()),
            Some(place)
        );
    }
}
