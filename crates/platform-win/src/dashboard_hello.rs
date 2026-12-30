// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows Hello for desktop HWNDs. Verification runs on a worker so the
//! owning UI thread can dispatch the system consent dialog.

pub use journal_window::dashboard_lock::HelloAvailability as Availability;
use journal_window::dashboard_lock::{scale_px, VerifierAvailability};
pub type WebViewController = webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
use windows::core::{factory, w, HSTRING, PCWSTR};
use windows::Foundation::IAsyncOperation;
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_DISALLOW_PEEK, DWMWA_FORCE_ICONIC_REPRESENTATION,
};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, FillRect, GetDC, GetDeviceCaps, InvalidateRect,
    ReleaseDC, SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, HGDIOBJ,
    LOGPIXELSY, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::System::WinRT::{
    IUserConsentVerifierInterop, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
};
use windows::Win32::UI::Controls::SetWindowTheme;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Apartment;
impl Apartment {
    fn enter() -> windows::core::Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

pub fn availability() -> Availability {
    use UserConsentVerifierAvailability as A;
    let build = crate::about_observation::windows_about_observation()
        .build_number
        .and_then(|v| v.parse::<u32>().ok());
    let Some(build_num) = build else {
        return Availability::Busy;
    };
    if build_num < 22000 {
        return Availability::Unsupported;
    }
    let Ok(_apartment) = Apartment::enter() else {
        return Availability::Busy;
    };
    let interop_ready = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().is_ok();
    let verifier = if interop_ready {
        match UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.get()) {
            Ok(A::Available) => Some(VerifierAvailability::Available),
            Ok(A::NotConfiguredForUser) => Some(VerifierAvailability::NotConfiguredForUser),
            Ok(A::DeviceNotPresent) => Some(VerifierAvailability::DeviceNotPresent),
            Ok(A::DisabledByPolicy) => Some(VerifierAvailability::DisabledByPolicy),
            Ok(_) => Some(VerifierAvailability::Other),
            Err(_) => None,
        }
    } else {
        None
    };
    Availability::classify(build, interop_ready, verifier)
}

pub fn verify(owner: isize, reason: &str) -> bool {
    let Ok(_apartment) = Apartment::enter() else {
        return false;
    };
    let Ok(verifier) = factory::<UserConsentVerifier, IUserConsentVerifierInterop>() else {
        return false;
    };
    let operation: windows::core::Result<IAsyncOperation<UserConsentVerificationResult>> = unsafe {
        verifier.RequestVerificationForWindowAsync(HWND(owner as _), &HSTRING::from(reason))
    };
    operation
        .and_then(|op| op.get())
        .is_ok_and(|result| result == UserConsentVerificationResult::Verified)
}

#[derive(Clone, Copy)]
pub enum WindowAction {
    Unlock,
    Details,
    FrameFailed,
    Restored,
    Activated(bool),
}

// Win32 COLORREF is 0x00BBGGRR, matching the app's warm day (#FEFCF8) and night (#392E26) grounds.
fn palette(dark: bool) -> (COLORREF, COLORREF) {
    if dark {
        (COLORREF(0x0026_2E39), COLORREF(0x00EC_F2F6))
    } else {
        (COLORREF(0x00F8_FCFE), COLORREF(0x001B_222A))
    }
}

unsafe fn query_dpi(hwnd: HWND) -> u32 {
    let hdc = GetDC(hwnd);
    if hdc.is_invalid() {
        return 96;
    }
    let dpi = GetDeviceCaps(hdc, LOGPIXELSY);
    let _ = ReleaseDC(hwnd, hdc);
    if dpi >= 96 {
        dpi as u32
    } else {
        96
    }
}

unsafe fn make_font(pt_px_96: i32, weight: i32, dpi: u32) -> HFONT {
    CreateFontW(
        -scale_px(pt_px_96, dpi),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
        w!("Segoe UI"),
    )
}

struct Controls {
    shield: HWND,
    pending: usize,
    button: HWND,
    details: HWND,
    body: HWND,
    has_help: bool,
    title: HWND,
    title_font: HFONT,
    button_font: HFONT,
    bg_brush: HBRUSH,
    bg_color: COLORREF,
    fg_color: COLORREF,
    dpi: u32,
    dark: bool,
    covered: bool,
    dispatch: std::rc::Rc<dyn Fn(WindowAction)>,
}

impl Drop for Controls {
    fn drop(&mut self) {
        unsafe {
            if !self.title_font.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.title_font.0));
            }
            if !self.button_font.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.button_font.0));
            }
            if !self.bg_brush.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.bg_brush.0));
            }
        }
    }
}

impl Controls {
    unsafe fn apply_fonts(&self) {
        if !self.title_font.is_invalid() {
            SendMessageW(
                self.title,
                WM_SETFONT,
                WPARAM(self.title_font.0 as usize),
                LPARAM(1),
            );
        }
        if !self.button_font.is_invalid() {
            for control in [self.button, self.body, self.details] {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    WPARAM(self.button_font.0 as usize),
                    LPARAM(1),
                );
            }
        }
    }

    unsafe fn set_dpi(&mut self, parent: HWND, dpi: u32) {
        let dpi = dpi.max(96);
        if self.dpi == dpi {
            return;
        }
        let new_title = make_font(19, FW_SEMIBOLD.0 as i32, dpi);
        let new_button = make_font(14, FW_NORMAL.0 as i32, dpi);
        let old_title = self.title_font;
        let old_button = self.button_font;
        if !new_title.is_invalid() {
            self.title_font = new_title;
        }
        if !new_button.is_invalid() {
            self.button_font = new_button;
        }
        self.dpi = dpi;
        // Bind replacement fonts before deleting the previous HFONT handles.
        self.apply_fonts();
        if !new_title.is_invalid() && !old_title.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(old_title.0));
        }
        if !new_button.is_invalid() && !old_button.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(old_button.0));
        }
        self.layout(parent);
        let _ = InvalidateRect(parent, None, true);
    }

    /// The system's own button, light or dark like the cover behind it.
    unsafe fn theme_button(&self) {
        let theme = if self.dark {
            w!("DarkMode_Explorer")
        } else {
            PCWSTR::null()
        };
        let _ = SetWindowTheme(self.button, theme, PCWSTR::null());
        let _ = SetWindowTheme(self.details, theme, PCWSTR::null());
    }

    unsafe fn set_theme(&mut self, parent: HWND, dark: bool) {
        if self.dark == dark {
            return;
        }
        self.dark = dark;
        let (bg, fg) = palette(dark);
        self.bg_color = bg;
        self.fg_color = fg;
        let new_brush = CreateSolidBrush(bg);
        if !new_brush.is_invalid() {
            let old = self.bg_brush;
            self.bg_brush = new_brush;
            if !old.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(old.0));
            }
        }
        self.theme_button();
        let _ = InvalidateRect(parent, None, true);
        let _ = InvalidateRect(self.title, None, true);
        let _ = InvalidateRect(self.button, None, true);
    }

    unsafe fn layout(&self, parent: HWND) {
        let mut area = RECT::default();
        if GetClientRect(parent, &mut area).is_err() {
            return;
        }
        let _ = SetWindowPos(
            self.shield,
            None,
            0,
            0,
            area.right,
            area.bottom,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        let margin = scale_px(24, self.dpi);
        let max_width = scale_px(480, self.dpi);
        let width = (area.right - margin * 2).clamp(1, max_width);
        let title_h = scale_px(if self.has_help { 48 } else { 76 }, self.dpi);
        let gap = scale_px(16, self.dpi);
        let button_h = scale_px(40, self.dpi);
        let body_h = if self.has_help {
            scale_px(136, self.dpi)
        } else {
            0
        };
        let total_h =
            title_h + body_h + gap + button_h + if self.has_help { button_h + gap } else { 0 };
        let left = (area.right - width) / 2;
        let top = ((area.bottom - total_h) / 2).max(margin);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        let _ = SetWindowPos(self.title, None, left, top, width, title_h, flags);
        let button_y = top + title_h + body_h + gap;
        let _ = SetWindowPos(self.button, None, left, button_y, width, button_h, flags);
        if self.has_help {
            let _ = SetWindowPos(self.body, None, left, top + title_h, width, body_h, flags);
            let _ = SetWindowPos(
                self.details,
                None,
                left,
                button_y + button_h + gap,
                width,
                button_h,
                flags,
            );
        }
    }
}

const SHIELD: i32 = 0x5346;
const WM_START_FRAME: u32 = WM_APP + 0x54;
const WM_FINISH_FRAME: u32 = WM_APP + 0x55;
const FRAME_TIMER: usize = 0x5347;
const BUTTON: i32 = 0x5344;
const TITLE: i32 = 0x5345;
const BODY: i32 = 0x5348;
const DETAILS: i32 = 0x5349;
const WM_SOLSTONE_COVER_THEME: u32 = WM_APP + 0x53;

unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(proc), id);
        drop(Box::from_raw(data as *mut Controls));
    } else {
        let controls = &mut *(data as *mut Controls);
        match msg {
            WM_COMMAND
                if lp.0 == controls.details.0 as isize && wp.0 >> 16 == 0 && controls.has_help =>
            {
                (controls.dispatch.clone())(WindowAction::Details);
                return LRESULT(0);
            }
            WM_COMMAND if lp.0 == controls.button.0 as isize && wp.0 >> 16 == 0 => {
                (controls.dispatch.clone())(WindowAction::Unlock);
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                let dispatch = controls.dispatch.clone();
                let result = DefSubclassProc(hwnd, msg, wp, lp);
                dispatch(WindowAction::Activated(
                    wp.0 & 0xffff != WA_INACTIVE as usize,
                ));
                return result;
            }
            WM_SIZE => {
                controls.layout(hwnd);
                if wp.0 == SIZE_RESTORED as usize || wp.0 == SIZE_MAXIMIZED as usize {
                    (controls.dispatch.clone())(WindowAction::Restored);
                }
            }
            WM_DPICHANGED => {
                let new_dpi = ((wp.0 >> 16) & 0xffff) as u32;
                controls.set_dpi(hwnd, new_dpi);
            }
            WM_SOLSTONE_COVER_THEME => {
                controls.set_theme(hwnd, wp.0 & 1 != 0);
                let has_help = wp.0 & 2 != 0;
                if has_help != controls.has_help {
                    controls.has_help = has_help;
                    controls.layout(hwnd);
                }
                let was_covered = std::mem::replace(&mut controls.covered, lp.0 != 0);
                return LRESULT(isize::from(was_covered));
            }
            WM_START_FRAME => {
                controls.pending = wp.0;
                let _ = KillTimer(hwnd, FRAME_TIMER);
                if wp.0 != 0 && SetTimer(hwnd, FRAME_TIMER, 5000, None) == 0 {
                    controls.pending = 0;
                    (controls.dispatch.clone())(WindowAction::FrameFailed);
                    return LRESULT(0);
                }
                return LRESULT(1);
            }
            WM_TIMER if wp.0 == FRAME_TIMER => {
                let _ = KillTimer(hwnd, FRAME_TIMER);
                if controls.pending != 0 {
                    controls.pending = 0;
                    (controls.dispatch.clone())(WindowAction::FrameFailed);
                }
                return LRESULT(0);
            }
            WM_FINISH_FRAME => {
                if controls.pending == wp.0 && wp.0 != 0 {
                    controls.pending = 0;
                    let _ = KillTimer(hwnd, FRAME_TIMER);
                    if lp.0 == 1 && windows::Win32::Graphics::Dwm::DwmFlush().is_ok() {
                        let _ = ShowWindow(controls.shield, SW_HIDE);
                    } else {
                        (controls.dispatch.clone())(WindowAction::FrameFailed);
                    }
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND if !controls.bg_brush.is_invalid() => {
                let mut rect = RECT::default();
                if GetClientRect(hwnd, &mut rect).is_ok() {
                    let _ = FillRect(HDC(wp.0 as _), &rect, controls.bg_brush);
                    return LRESULT(1);
                }
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN if !controls.bg_brush.is_invalid() => {
                let hdc = HDC(wp.0 as _);
                let _ = SetBkMode(hdc, TRANSPARENT);
                let _ = SetBkColor(hdc, controls.bg_color);
                let _ = SetTextColor(hdc, controls.fg_color);
                return LRESULT(controls.bg_brush.0 as isize);
            }
            _ => {}
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

unsafe extern "system" fn cover_key(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    other: usize,
) -> LRESULT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB};
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(cover_key), id);
    } else if msg == WM_KEYDOWN {
        let sibling = HWND(other as _);
        if wp.0 == VK_TAB.0 as usize && IsWindowVisible(sibling).as_bool() {
            let _ = SetFocus(sibling);
            return LRESULT(0);
        }
        if wp.0 == VK_RETURN.0 as usize {
            if lp.0 & (1 << 30) == 0 {
                SendMessageW(hwnd, BM_CLICK, WPARAM(0), LPARAM(0));
            }
            return LRESULT(0);
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Install initially hidden controls before navigation. Windows owns the
/// child HWNDs and the subclass drops its callback and GDI handles when the parent is destroyed.
pub fn install_controls(
    owner: isize,
    title: &str,
    action: &str,
    dark: bool,
    dispatch: impl Fn(WindowAction) + 'static,
) -> windows::core::Result<()> {
    unsafe {
        let parent = HWND(owner as _);
        let dpi = query_dpi(parent);
        let (bg_color, fg_color) = palette(dark);
        let title_hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            &HSTRING::from(title),
            WS_CHILD | WS_CLIPSIBLINGS | WINDOW_STYLE(1),
            0,
            0,
            1,
            1,
            parent,
            HMENU(TITLE as _),
            None,
            None,
        )?;
        let button_hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            &HSTRING::from(action),
            WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            0,
            0,
            1,
            1,
            parent,
            HMENU(BUTTON as _),
            None,
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(err) => {
                let _ = DestroyWindow(title_hwnd);
                return Err(err);
            }
        };
        let shield = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            1,
            1,
            parent,
            HMENU(SHIELD as _),
            None,
            None,
        )?;
        let body = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS | WINDOW_STYLE(1),
            0,
            0,
            1,
            1,
            parent,
            HMENU(BODY as _),
            None,
            None,
        )?;
        let details = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP,
            0,
            0,
            1,
            1,
            parent,
            HMENU(DETAILS as _),
            None,
            None,
        )?;
        let controls = Box::new(Controls {
            body,
            details,
            has_help: false,
            shield,
            pending: 0,
            title: title_hwnd,
            button: button_hwnd,
            title_font: make_font(19, FW_SEMIBOLD.0 as i32, dpi),
            button_font: make_font(14, FW_NORMAL.0 as i32, dpi),
            bg_brush: CreateSolidBrush(bg_color),
            bg_color,
            fg_color,
            dpi,
            dark,
            covered: false,
            dispatch: std::rc::Rc::new(dispatch),
        });
        controls.apply_fonts();
        controls.theme_button();
        controls.layout(parent);
        for (button, other) in [(button_hwnd, details), (details, button_hwnd)] {
            crate::window_strip::forward_keys(button);
            if !SetWindowSubclass(button, Some(cover_key), BUTTON as usize, other.0 as usize)
                .as_bool()
            {
                return Err(windows::core::Error::from_win32());
            }
        }
        crate::window_strip::forward_keys(shield);
        let raw = Box::into_raw(controls);
        if !SetWindowSubclass(parent, Some(proc), BUTTON as usize, raw as usize).as_bool() {
            let _ = DestroyWindow(button_hwnd);
            let _ = DestroyWindow(title_hwnd);
            drop(Box::from_raw(raw));
            return Err(windows::core::Error::from_win32());
        }
        Ok(())
    }
}

pub fn protect_preview(owner: isize, protected: bool) -> bool {
    let enabled = BOOL::from(protected);
    [DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_DISALLOW_PEEK]
        .into_iter()
        .all(|attribute| unsafe {
            DwmSetWindowAttribute(
                HWND(owner as _),
                attribute,
                (&enabled as *const BOOL).cast(),
                std::mem::size_of::<BOOL>() as u32,
            )
            .is_ok()
        })
}

pub fn set_window_title(owner: isize, title: &str) -> bool {
    unsafe { SetWindowTextW(HWND(owner as _), &HSTRING::from(title)).is_ok() }
}

/// Match the WebView's audio to its native cover. Hidden documents may
/// continue to run scripts and play audio even when the HWND is hidden.
pub fn mute(controller: &WebViewController, muted: bool) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;
    unsafe {
        controller
            .CoreWebView2()
            .and_then(|v| v.cast::<ICoreWebView2_8>())
            .and_then(|v| v.SetIsMuted(muted))
            .is_ok()
    }
}

pub fn low_memory() -> bool {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status).is_ok() && status.dwMemoryLoad >= 95 }
}

pub fn on_renderer_loss(controller: &WebViewController, lost: impl Fn() + 'static) -> bool {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            ICoreWebView2ProcessFailedEventArgs,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        },
        ProcessFailedEventHandler,
    };
    let handler = ProcessFailedEventHandler::create(Box::new(
        move |_, args: Option<ICoreWebView2ProcessFailedEventArgs>| {
            if let Some(args) = args {
                let mut kind = Default::default();
                unsafe {
                    args.ProcessFailedKind(&mut kind)?;
                }
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    lost();
                }
            }
            Ok(())
        },
    ));
    let mut token = 0;
    unsafe {
        controller
            .CoreWebView2()
            .and_then(|v| v.add_ProcessFailed(&handler, &mut token))
            .is_ok()
    }
}

/// WM_DESTROY starts destruction. The HWND is valid through WM_NCDESTROY.
pub async fn wait_for_destruction(owner: isize) {
    while unsafe { IsWindow(HWND(owner as _)).as_bool() } {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// The renderer can report a new lock while Windows still has its old
/// surface. Keep an opaque sibling in front through the native paint. The
/// in-memory preview lives only for this call and is never read or saved.
unsafe fn after_frame(controller: &WebViewController, parent: HWND) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use webview2_com::{
        CapturePreviewCompletedHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
    };
    use windows_webview::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let ticket = WPARAM(NEXT.fetch_add(1, Ordering::Relaxed));
    if SendMessageW(parent, WM_START_FRAME, ticket, LPARAM(0)).0 == 0 {
        return;
    }
    let failed = || SendMessageW(parent, WM_FINISH_FRAME, ticket, LPARAM(0));
    let Ok(view) = controller.CoreWebView2() else {
        failed();
        return;
    };
    let Ok(stream) = CreateStreamOnHGlobal(Default::default(), true) else {
        failed();
        return;
    };
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        let _ = PostMessageW(
            parent,
            WM_FINISH_FRAME,
            ticket,
            LPARAM(isize::from(result.is_ok())),
        );
        Ok(())
    }));
    if view
        .CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
        .is_err()
    {
        failed();
    }
}

pub fn flush_cover() -> bool {
    unsafe { windows::Win32::Graphics::Dwm::DwmFlush().is_ok() }
}

/// The cover's button while it shows, or the window itself.
pub(crate) unsafe fn takes_keys(owner: HWND) -> HWND {
    match GetDlgItem(owner, BUTTON) {
        Ok(button) if GetWindowLongW(button, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 => button,
        _ => owner,
    }
}

pub fn show_cover(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    owner: isize,
    covered: bool,
    dark: bool,
    words: Option<(&str, &str)>,
    guidance: Option<&(String, String)>,
) -> bool {
    unsafe {
        let parent = HWND(owner as _);
        let (Ok(button), Ok(heading)) = (GetDlgItem(parent, BUTTON), GetDlgItem(parent, TITLE))
        else {
            return false;
        };
        let Ok(shield) = GetDlgItem(parent, SHIELD) else {
            return false;
        };
        if covered {
            SendMessageW(parent, WM_START_FRAME, WPARAM(0), LPARAM(0));
            let mut r = RECT::default();
            if GetClientRect(parent, &mut r).is_err()
                || SetWindowPos(
                    shield,
                    HWND_TOP,
                    0,
                    0,
                    r.right,
                    r.bottom,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
                .is_err()
            {
                return false;
            }
        }
        if controller.SetIsVisible(!covered).is_err() {
            return false;
        }
        let (Ok(body), Ok(details)) = (GetDlgItem(parent, BODY), GetDlgItem(parent, DETAILS))
        else {
            return false;
        };
        let guidance = guidance.filter(|_| covered && words.is_some());
        let was_covered = SendMessageW(
            parent,
            WM_SOLSTONE_COVER_THEME,
            WPARAM(usize::from(dark) | (usize::from(guidance.is_some()) << 1)),
            LPARAM(isize::from(covered)),
        )
        .0 != 0;
        let words = words.filter(|_| covered);
        let command = if words.is_some() { SW_SHOWNA } else { SW_HIDE };
        if let Some((title, action)) = words {
            let _ = SetWindowTextW(heading, &HSTRING::from(title));
            let _ = SetWindowTextW(button, &HSTRING::from(action));
        }
        for (control, label) in [
            (body, guidance.map(|g| g.0.as_str())),
            (details, guidance.map(|g| g.1.as_str())),
        ] {
            if SetWindowTextW(control, &HSTRING::from(label.unwrap_or_default())).is_err() {
                return false;
            }
            let _ = ShowWindow(control, if label.is_some() { SW_SHOWNA } else { SW_HIDE });
        }
        let _ = ShowWindow(heading, command);
        let _ = ShowWindow(button, command);
        if covered {
            // The webview's host window stays visible over the whole client area
            // while the WebView itself is hidden, and it sits above these controls,
            // so without this a mouse click on the button lands on that host instead.
            let raise = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(heading, HWND_TOP, 0, 0, 0, 0, raise);
            let _ = SetWindowPos(button, HWND_TOP, 0, 0, 0, 0, raise);
            if guidance.is_some() {
                let _ = SetWindowPos(body, HWND_TOP, 0, 0, 0, 0, raise);
                let _ = SetWindowPos(details, HWND_TOP, 0, 0, 0, 0, raise);
            }
            crate::window_strip::raise(owner);
            // Paint the opaque background underneath both siblings before
            // the compositor can cache the window. A static without sibling
            // clipping can erase the title and the retry button.
            use windows::Win32::Graphics::Gdi::{
                RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
            };
            if !RedrawWindow(
                parent,
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            )
            .as_bool()
            {
                return false;
            }
        }
        if was_covered && !covered {
            after_frame(controller, parent);
        }
        if covered && GetForegroundWindow() == parent {
            if guidance.is_none()
                || windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() != details
            {
                let _ = SetFocus(if words.is_some() { button } else { shield });
            }
        } else if was_covered && !covered && GetForegroundWindow() == parent {
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
            let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_controls_binds_fonts_handles_theme_and_dpi_and_cleans_up() {
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("host"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                640,
                480,
                None,
                None,
                None,
                None,
            )
            .expect("host window");
            let failures = std::rc::Rc::new(std::cell::Cell::new(0));
            let events = failures.clone();
            let presses = std::rc::Rc::new(std::cell::Cell::new((0, 0)));
            let actions = presses.clone();
            install_controls(parent.0 as isize, "locked", "unlock", false, move |event| {
                let (primary, details) = actions.get();
                match event {
                    WindowAction::Unlock => actions.set((primary + 1, details)),
                    WindowAction::Details => actions.set((primary, details + 1)),
                    _ => {}
                }
                if matches!(event, WindowAction::FrameFailed) {
                    events.set(events.get() + 1);
                }
            })
            .expect("install controls");
            SendMessageW(parent, WM_START_FRAME, WPARAM(42), LPARAM(0));
            SendMessageW(parent, WM_TIMER, WPARAM(FRAME_TIMER), LPARAM(0));
            assert_eq!(failures.get(), 1);
            SendMessageW(parent, WM_START_FRAME, WPARAM(43), LPARAM(0));
            SendMessageW(parent, WM_FINISH_FRAME, WPARAM(42), LPARAM(0));
            assert_eq!(failures.get(), 1);
            SendMessageW(parent, WM_FINISH_FRAME, WPARAM(43), LPARAM(0));
            assert_eq!(failures.get(), 2);
            let title = GetDlgItem(parent, TITLE).expect("title control");
            let button = GetDlgItem(parent, BUTTON).expect("button control");
            let details = GetDlgItem(parent, DETAILS).expect("details control");
            SendMessageW(parent, WM_SOLSTONE_COVER_THEME, WPARAM(2), LPARAM(1));
            SendMessageW(details, BM_CLICK, WPARAM(0), LPARAM(0));
            assert_eq!(presses.get(), (0, 1));
            SendMessageW(button, BM_CLICK, WPARAM(0), LPARAM(0));
            assert_eq!(presses.get(), (1, 1));
            SendMessageW(parent, WM_SOLSTONE_COVER_THEME, WPARAM(0), LPARAM(1));
            SendMessageW(details, BM_CLICK, WPARAM(0), LPARAM(0));
            assert_eq!(presses.get(), (1, 1));
            for child in [
                details,
                GetDlgItem(parent, BODY).expect("guidance control"),
                title,
                button,
                GetDlgItem(parent, SHIELD).expect("opaque cover"),
            ] {
                assert_ne!(
                    GetWindowLongW(child, GWL_STYLE) as u32 & WS_CLIPSIBLINGS.0,
                    0
                );
            }
            assert_ne!(SendMessageW(title, WM_GETFONT, WPARAM(0), LPARAM(0)).0, 0);
            assert_ne!(SendMessageW(button, WM_GETFONT, WPARAM(0), LPARAM(0)).0, 0);
            SendMessageW(parent, WM_SOLSTONE_COVER_THEME, WPARAM(1), LPARAM(0));
            SendMessageW(
                parent,
                WM_DPICHANGED,
                WPARAM((144usize << 16) | 144usize),
                LPARAM(0),
            );
            assert_ne!(SendMessageW(title, WM_GETFONT, WPARAM(0), LPARAM(0)).0, 0);
            let _ = DestroyWindow(parent);
        }
    }

    #[test]
    fn set_window_title_masks_and_restores_real_hwnd_caption() {
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("your journal"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                640,
                480,
                None,
                None,
                None,
                None,
            )
            .expect("host window");
            let read_title = |hwnd: HWND| -> String {
                let mut buf = [0u16; 128];
                let len = GetWindowTextW(hwnd, &mut buf) as usize;
                String::from_utf16_lossy(&buf[..len])
            };
            assert_eq!(read_title(parent), "your journal");
            assert!(set_window_title(parent.0 as isize, "amber\u{00B7}cedar"));
            assert_eq!(read_title(parent), "amber\u{00B7}cedar");
            assert!(set_window_title(parent.0 as isize, "your journal"));
            assert_eq!(read_title(parent), "your journal");
            let _ = DestroyWindow(parent);
        }
    }
}
