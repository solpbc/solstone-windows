// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows Hello for desktop HWNDs. Verification runs on a worker so the
//! owning UI thread can dispatch the system consent dialog.

use windows::core::{factory, w, HSTRING};
use windows::Foundation::IAsyncOperation;
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_DISALLOW_PEEK, DWMWA_FORCE_ICONIC_REPRESENTATION,
};
use windows::Win32::System::WinRT::{
    IUserConsentVerifierInterop, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Available,
    NotEnrolled,
    Unsupported,
    Busy,
}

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
    if !crate::about_observation::windows_about_observation()
        .build_number
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|v| v >= 22000)
    {
        return Availability::Unsupported;
    }
    let Ok(_apartment) = Apartment::enter() else {
        return Availability::Busy;
    };
    if factory::<UserConsentVerifier, IUserConsentVerifierInterop>().is_err() {
        return Availability::Unsupported;
    }
    match UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.get()) {
        Ok(A::Available) => Availability::Available,
        Ok(A::NotConfiguredForUser) => Availability::NotEnrolled,
        Ok(A::DeviceNotPresent | A::DisabledByPolicy) => Availability::Unsupported,
        _ => Availability::Busy,
    }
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
    Activated(bool),
}

struct Controls {
    button: HWND,
    title: HWND,
    dispatch: std::rc::Rc<dyn Fn(WindowAction)>,
}

impl Controls {
    unsafe fn layout(&self, parent: HWND) {
        let mut area = RECT::default();
        if GetClientRect(parent, &mut area).is_err() {
            return;
        }
        let width = (area.right - 24).clamp(1, 480);
        let left = (area.right - width) / 2;
        let top = (area.bottom / 2 - 48).max(0);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        let _ = SetWindowPos(self.title, None, left, top, width, 36, flags);
        let _ = SetWindowPos(self.button, None, left, top + 40, width, 44, flags);
    }
}

const BUTTON: i32 = 0x5344;
const TITLE: i32 = 0x5345;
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
        let controls = &*(data as *const Controls);
        match msg {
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
            WM_SIZE => controls.layout(hwnd),
            _ => {}
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Install initially hidden controls before navigation. Windows owns the
/// child HWNDs and the subclass drops its callback when the parent is destroyed.
pub fn install_controls(
    owner: isize,
    title: &str,
    action: &str,
    dispatch: impl Fn(WindowAction) + 'static,
) -> windows::core::Result<()> {
    unsafe {
        let parent = HWND(owner as _);
        let title = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            &HSTRING::from(title),
            WS_CHILD | WINDOW_STYLE(1),
            0,
            0,
            1,
            1,
            parent,
            HMENU(TITLE as _),
            None,
            None,
        )?;
        let button = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            &HSTRING::from(action),
            WS_CHILD | WS_TABSTOP,
            0,
            0,
            1,
            1,
            parent,
            HMENU(BUTTON as _),
            None,
            None,
        )?;
        let controls = Box::new(Controls {
            title,
            button,
            dispatch: std::rc::Rc::new(dispatch),
        });
        controls.layout(parent);
        let raw = Box::into_raw(controls);
        if !SetWindowSubclass(parent, Some(proc), BUTTON as usize, raw as usize).as_bool() {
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

pub fn show_cover(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    owner: isize,
    covered: bool,
    title: &str,
    action: &str,
) -> bool {
    unsafe {
        let parent = HWND(owner as _);
        let (Ok(button), Ok(heading)) = (GetDlgItem(parent, BUTTON), GetDlgItem(parent, TITLE))
        else {
            return false;
        };
        let was_covered = IsWindowVisible(button).as_bool();
        if controller.SetIsVisible(!covered).is_err() {
            return false;
        }
        let command = if covered { SW_SHOWNA } else { SW_HIDE };
        if covered {
            let _ = SetWindowTextW(heading, &HSTRING::from(title));
            let _ = SetWindowTextW(button, &HSTRING::from(action));
        }
        let _ = ShowWindow(heading, command);
        let _ = ShowWindow(button, command);
        if covered && GetForegroundWindow() == parent {
            let _ = SetFocus(button);
        } else if was_covered && !covered && GetForegroundWindow() == parent {
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
            let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
        true
    }
}
