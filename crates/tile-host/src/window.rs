// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The tile's own top-level window: an ordinary, unowned Windows window with
//! the app's icon, the tile's name as its caption and a native menu bar drawn
//! by this process, outside the tile. The tile's view fills the client area.
//! Everything here runs on the UI thread that created the window, except
//! [`Waker::wake`], which only posts a message to it.

pub mod glow;
mod glow_guide_draw;

use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateMenu, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DrawMenuBar, EnableMenuItem, GetForegroundWindow, GetMenu, GetWindowLongPtrW, LoadCursorW,
    LoadIconW, PostMessageW, RegisterClassExW, SetForegroundWindow, SetMenu, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA,
    HMENU, IDC_ARROW, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, MF_POPUP, MF_STRING, MINMAXINFO,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNORMAL, WINDOW_EX_STYLE, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_DPICHANGED, WM_GETMINMAXINFO, WM_MOVE, WM_NCDESTROY, WM_SIZE, WNDCLASSEXW,
    WS_OVERLAPPEDWINDOW,
};

const CLASS_NAME: &str = "SolstoneTileWindow";
const WM_TILE_WAKE: u32 = WM_APP + 0x51;
/// The icon resource id tauri-build gives the app's own icon.
const APP_ICON_ID: usize = 32512;

const ID_RELOAD: u16 = 0x101;
const ID_RELOAD_TILE: u16 = 0x102;
const ID_MANAGE: u16 = 0x103;
const ID_REMOVE: u16 = 0x104;

/// Default size and minimum, in device-independent pixels.
const DEFAULT_DIP: (i32, i32) = (900, 700);
const MIN_DIP: (i32, i32) = (360, 280);

/// One item on the window's menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Reload,
    ReloadTile,
    ManageInTiles,
    RemoveFromHome,
}

/// What the window tells the app. Delivered on the UI thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowEvent {
    Menu(MenuItem),
    /// The owner asked to close it (caption button, Alt+F4).
    CloseRequested,
    /// Gained (`true`) or lost foreground activation.
    Activated(bool),
    /// The client area changed size: fit the view.
    Resized,
    /// The window moved: tell the view.
    Moved,
    /// A [`Waker`] fired: flush the view's queued replies.
    Wake,
    /// The window is gone.
    Destroyed,
}

/// The menu's labels, already localized by the app. `remove` is `None` for a
/// tile that isn't on home.
pub struct MenuLabels {
    pub reload: String,
    pub more_options: String,
    pub reload_tile: String,
    pub manage: String,
    pub remove: Option<String>,
}

type Handler = Rc<dyn Fn(WindowEvent)>;

/// Wakes the window's UI thread from any thread.
#[derive(Clone, Copy, Debug)]
pub struct Waker {
    hwnd: isize,
}

impl Waker {
    pub fn wake(&self) {
        // SAFETY: posting to a window handle from any thread is allowed; a
        // destroyed handle makes the post fail and nothing else.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as _)),
                WM_TILE_WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

/// The tile's window. Not `Send`: it lives on the thread that made it.
pub struct TileWindow {
    hwnd: HWND,
}

/// How long since the last keyboard, mouse or touch input anywhere in this
/// Windows session: the input idleness the journal page's own lock counts.
/// Zero if Windows won't say, so an unreadable value never closes a tile.
pub fn input_idle() -> Duration {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is a valid, writable LASTINPUTINFO with its size set.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return Duration::ZERO;
    }
    // SAFETY: no arguments; reads the system tick count.
    let now = unsafe { GetTickCount() };
    // Both are 32-bit tick counts; the difference survives their wrap.
    Duration::from_millis(u64::from(now.wrapping_sub(info.dwTime)))
}

fn instance() -> HINSTANCE {
    // SAFETY: the running module's own handle.
    unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(|module| HINSTANCE(module.0))
        .unwrap_or_default()
}

fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let ok = *REGISTERED.get_or_init(|| {
        let class = HSTRING::from(CLASS_NAME);
        let hinstance = instance();
        // SAFETY: a static class description; the name lives for the process.
        unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: hinstance,
                hIcon: LoadIconW(Some(hinstance), PCWSTR(APP_ICON_ID as *const u16))
                    .unwrap_or_default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            let atom = RegisterClassExW(&wc);
            // The class name must outlive every window of the class.
            std::mem::forget(class);
            atom != 0
        }
    });
    if ok {
        Ok(())
    } else {
        Err("register_class".to_owned())
    }
}

fn scale(dip: i32, dpi: u32) -> i32 {
    dip.saturating_mul(dpi as i32) / 96
}

fn build_menu(labels: &MenuLabels) -> windows::core::Result<HMENU> {
    // SAFETY: menu handles created here are handed to the window, which
    // destroys them with itself.
    unsafe {
        let bar = CreateMenu()?;
        let more = CreatePopupMenu()?;
        AppendMenuW(
            more,
            MF_STRING,
            usize::from(ID_RELOAD_TILE),
            &HSTRING::from(&labels.reload_tile),
        )?;
        AppendMenuW(
            more,
            MF_STRING,
            usize::from(ID_MANAGE),
            &HSTRING::from(&labels.manage),
        )?;
        if let Some(remove) = &labels.remove {
            AppendMenuW(
                more,
                MF_STRING,
                usize::from(ID_REMOVE),
                &HSTRING::from(remove),
            )?;
        }
        AppendMenuW(
            bar,
            MF_STRING,
            usize::from(ID_RELOAD),
            &HSTRING::from(&labels.reload),
        )?;
        AppendMenuW(
            bar,
            MF_POPUP,
            more.0 as usize,
            &HSTRING::from(&labels.more_options),
        )?;
        Ok(bar)
    }
}

impl TileWindow {
    /// A new window, shown and in front, `title` as its caption. `on_event`
    /// runs on this thread for as long as the window lives.
    pub fn create(
        title: &str,
        labels: &MenuLabels,
        on_event: impl Fn(WindowEvent) + 'static,
    ) -> Result<Self, String> {
        register_class()?;
        let handler: Box<Handler> = Box::new(Rc::new(on_event));
        // SAFETY: UI-thread window creation. The handler box is owned by the
        // window from here and freed at WM_NCDESTROY.
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                &HSTRING::from(CLASS_NAME),
                &HSTRING::from(title),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                Some(instance()),
                None,
            )
            .map_err(|e| format!("create_window: {e:?}"))?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(handler) as isize);
            let window = Self { hwnd };
            let menu = build_menu(labels).map_err(|e| format!("menu: {e:?}"));
            match menu {
                Ok(menu) => {
                    let _ = SetMenu(hwnd, Some(menu));
                }
                Err(error) => {
                    window.destroy();
                    return Err(error);
                }
            }
            window.place_default();
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
            Ok(window)
        }
    }

    /// 900×700 DIP, kept inside the monitor's work area, centred on it.
    fn place_default(&self) {
        // SAFETY: UI-thread calls on this window.
        unsafe {
            let dpi = GetDpiForWindow(self.hwnd).max(96);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return;
            }
            let work = info.rcWork;
            let (work_w, work_h) = (work.right - work.left, work.bottom - work.top);
            let width = scale(DEFAULT_DIP.0, dpi).min(work_w);
            let height = scale(DEFAULT_DIP.1, dpi).min(work_h);
            let _ = SetWindowPos(
                self.hwnd,
                None,
                work.left + (work_w - width) / 2,
                work.top + (work_h - height) / 2,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn waker(&self) -> Waker {
        Waker {
            hwnd: self.hwnd.0 as isize,
        }
    }

    pub fn set_title(&self, title: &str) {
        // SAFETY: UI-thread call on this window.
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title));
        }
    }

    /// Replace the menu bar (for example once the app knows the tile is on
    /// home).
    pub fn set_menu(&self, labels: &MenuLabels) {
        // SAFETY: UI-thread calls; the old bar is destroyed with SetMenu's
        // replacement taking over.
        unsafe {
            let old = GetMenu(self.hwnd);
            if let Ok(menu) = build_menu(labels) {
                let _ = SetMenu(self.hwnd, Some(menu));
                if !old.is_invalid() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(old);
                }
                let _ = DrawMenuBar(self.hwnd);
            }
        }
    }

    /// Grey out (or restore) `remove from home`.
    pub fn set_remove_enabled(&self, enabled: bool) {
        // SAFETY: UI-thread calls on this window's own menu.
        unsafe {
            let menu = GetMenu(self.hwnd);
            if menu.is_invalid() {
                return;
            }
            let flag = if enabled { MF_ENABLED } else { MF_GRAYED };
            let _ = EnableMenuItem(menu, u32::from(ID_REMOVE), MF_BYCOMMAND | flag);
            let _ = DrawMenuBar(self.hwnd);
        }
    }

    pub fn focus(&self) {
        focus_window(self.hwnd);
    }

    /// Whether this window has the keyboard focus now (Windows may refuse to
    /// bring a new window forward, so it can open in the background).
    pub fn is_foreground(&self) -> bool {
        // SAFETY: reads the foreground window handle; no arguments.
        unsafe { GetForegroundWindow() == self.hwnd }
    }

    /// Destroy the window. `Destroyed` is delivered before this returns.
    pub fn destroy(&self) {
        // SAFETY: UI-thread call on this window; a second call fails quietly.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Show and bring forward a window by handle, outside any borrow of the
/// window's owner (its activation events are delivered synchronously).
pub fn focus_window(hwnd: HWND) {
    // SAFETY: UI-thread call; a handle that is no longer a window fails quietly.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// The window's handler, cloned out so it can run while the window changes.
unsafe fn handler(hwnd: HWND) -> Option<Handler> {
    // SAFETY: GWLP_USERDATA holds the Box<Handler> set at creation, or 0.
    unsafe {
        let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Handler;
        raw.as_ref().cloned()
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let emit = |event| {
        // SAFETY: called on the window's own thread.
        if let Some(handler) = unsafe { handler(hwnd) } {
            handler(event);
        }
    };
    match msg {
        WM_COMMAND => {
            let item = match (wparam.0 & 0xffff) as u16 {
                ID_RELOAD => Some(MenuItem::Reload),
                ID_RELOAD_TILE => Some(MenuItem::ReloadTile),
                ID_MANAGE => Some(MenuItem::ManageInTiles),
                ID_REMOVE => Some(MenuItem::RemoveFromHome),
                _ => None,
            };
            if let Some(item) = item {
                emit(WindowEvent::Menu(item));
                return LRESULT(0);
            }
        }
        WM_CLOSE => {
            emit(WindowEvent::CloseRequested);
            return LRESULT(0);
        }
        WM_ACTIVATE => emit(WindowEvent::Activated((wparam.0 & 0xffff) != 0)),
        WM_SIZE => emit(WindowEvent::Resized),
        WM_MOVE => emit(WindowEvent::Moved),
        WM_TILE_WAKE => {
            emit(WindowEvent::Wake);
            return LRESULT(0);
        }
        WM_GETMINMAXINFO => {
            // SAFETY: lparam is the MINMAXINFO Windows passes with this message.
            unsafe {
                if let Some(info) = (lparam.0 as *mut MINMAXINFO).as_mut() {
                    let dpi = GetDpiForWindow(hwnd).max(96);
                    info.ptMinTrackSize.x = scale(MIN_DIP.0, dpi);
                    info.ptMinTrackSize.y = scale(MIN_DIP.1, dpi);
                }
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            // SAFETY: lparam is the suggested RECT Windows passes with this message.
            unsafe {
                if let Some(rect) = (lparam.0 as *const RECT).as_ref() {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            emit(WindowEvent::Resized);
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            emit(WindowEvent::Destroyed);
            // SAFETY: reclaim the handler box set at creation, exactly once.
            unsafe {
                let raw = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut Handler;
                if !raw.is_null() {
                    drop(Box::from_raw(raw));
                }
            }
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
