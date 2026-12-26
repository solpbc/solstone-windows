// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The top of a window without a system bar: a clear strip that moves the
//! window, the three buttons, and in full screen the two that stay in view.
//!
//! They are child windows of the app's own, drawn over the web view, so they
//! answer while the page loads, hangs, has crashed or is covered. The frame
//! keeps its system style: shadow, round corners, snapping and the system
//! menu stay Windows' own.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::LazyLock;

use journal_window::dashboard_lock::scale_px;
use journal_window::placement::{Display, Placement};
use journal_window::window_strip::{
    full_buttons, full_height, shortcut, Modifiers, Part, Shortcut, Span, Strip,
};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2ContentLoadingEventArgs,
    ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Controller, ICoreWebView2Controller3,
    ICoreWebView2WebResourceResponseReceivedEventArgs, ICoreWebView2_11, ICoreWebView2_2,
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CoTaskMemPWSTR, ContentLoadingEventHandler, ContextMenuRequestedEventHandler,
    ExecuteScriptCompletedHandler, NavigationStartingEventHandler,
    RasterizationScaleChangedEventHandler, WebResourceResponseReceivedEventHandler,
    ZoomFactorChangedEventHandler,
};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetMonitorInfoW,
    GetSysColor, GetTextFaceW, MonitorFromWindow, ScreenToClient, SelectObject, SetBkColor,
    SetTextColor, TextOutW, ValidateRect, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, COLOR_HIGHLIGHT,
    COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_CHARSET, DIB_RGB_COLORS,
    FW_NORMAL, HBITMAP, HDC, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
    SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{
    SetWinEventHook, UnhookWinEvent, HCF_HIGHCONTRASTON, HIGHCONTRASTW, HWINEVENTHOOK,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TME_NONCLIENT,
    TRACKMOUSEEVENT, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
    ABM_GETAUTOHIDEBAREX, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sent to a window to have it answer what waits in `asked`.
static ANSWER: LazyLock<u32> =
    LazyLock::new(|| unsafe { RegisterWindowMessageW(w!("SolstoneWindowStripAnswer")) });
const FRAME_ID: usize = 0x5357;
const BUTTON_ID: usize = 0x5358;
const KEYS_ID: usize = 0x5359;
const SETTLED_TIMER: usize = 0x535A;
const CAPTION_ID: usize = 0x535B;
/// Minimize, maximize and close, in the order they stand.
const CAPTION: [usize; 3] = [0x5352, 0x5353, 0x5354];
const BACK: usize = 0x5350;
const CLOSE: usize = 0x5351;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The button with the two inward arrows.
    LeaveFullScreen,
    Key(Shortcut),
    /// Escape went to the page, which has the first use of it.
    EscapeInPage,
    /// The strip's height in the page's own pixels.
    Height(f64),
    /// The window has stopped moving or changing size.
    Settled,
}

/// One of Windows' own words for its window buttons, in the owner's language.
unsafe fn system_name(id: u32, otherwise: &str) -> HSTRING {
    let mut text = [0u16; 64];
    let length = GetModuleHandleW(w!("user32.dll"))
        .map(|user32| LoadStringW(user32, id, PWSTR(text.as_mut_ptr()), text.len() as i32))
        .unwrap_or(0);
    match usize::try_from(length) {
        Ok(length) if length > 0 => HSTRING::from_wide(&text[..length.min(text.len())])
            .unwrap_or_else(|_| HSTRING::from(otherwise)),
        _ => HSTRING::from(otherwise),
    }
}
const NAME_MINIMIZE: u32 = 900;
const NAME_MAXIMIZE: u32 = 901;
const NAME_RESTORE: u32 = 903;
const NAME_CLOSE: u32 = 905;

type Rgb = (u8, u8, u8);

struct Frame {
    window: HWND,
    strip: HWND,
    caption: [HWND; 3],
    back: HWND,
    close: HWND,
    view: ICoreWebView2Controller,
    find_bar: HWINEVENTHOOK,
    /// Which window button has the pointer, and which is held.
    hot: Cell<Part>,
    pressed: Cell<Part>,
    zoomed: Cell<bool>,
    /// Which full screen button has the pointer, and which is held.
    full_hot: Cell<HWND>,
    full_pressed: Cell<HWND>,
    active: Cell<bool>,
    dark: Cell<bool>,
    ground: Cell<Option<Rgb>>,
    /// The page doesn't know the strip: it starts below, on a plain ground.
    below: Cell<bool>,
    /// Whether the web view stands there now.
    lowered: Cell<bool>,
    told: Cell<f64>,
    script: RefCell<String>,
    script_id: Rc<RefCell<Option<String>>>,
    masks: RefCell<Vec<(char, i32, Rc<Mask>)>>,
    dispatch: Rc<dyn Fn(Event)>,
    /// What the owner asked for, until the window's own turn to answer it.
    asked: RefCell<VecDeque<Event>>,
}

struct Mask {
    size: i32,
    cover: Vec<u8>,
}

struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl Dib {
    unsafe fn new(width: i32, height: i32) -> Option<Self> {
        let (width, height) = (width.max(1), height.max(1));
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) if !bits.is_null() => bitmap,
            _ => {
                let _ = DeleteDC(dc);
                return None;
            }
        };
        let old = SelectObject(dc, bitmap);
        Some(Self {
            dc,
            bitmap,
            old,
            bits: bits.cast(),
            width,
            height,
        })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // The section holds exactly this many pixels until `Drop`.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize) }
    }

    /// Draw a color over one premultiplied pixel.
    fn over(&mut self, x: i32, y: i32, (red, green, blue): Rgb, alpha: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || alpha <= 0.0 {
            return;
        }
        let at = (y * self.width + x) as usize;
        let under = self.pixels()[at];
        let mix = |shift: u32, value: f32| {
            let below = ((under >> shift) & 0xff) as f32;
            ((value * alpha + below * (1.0 - alpha)).round() as u32).min(255) << shift
        };
        self.pixels()[at] = mix(24, 255.0)
            | mix(16, f32::from(red))
            | mix(8, f32::from(green))
            | mix(0, f32::from(blue));
    }

    fn fill(&mut self, span: Span, color: Rgb, alpha: f32) {
        for y in span.top..span.bottom {
            for x in span.left..span.right {
                self.over(x, y, color, alpha);
            }
        }
    }

    fn stamp(&mut self, mask: &Mask, span: Span, color: Rgb, alpha: f32) {
        let left = span.left + (span.right - span.left - mask.size) / 2;
        let top = span.top + (span.bottom - span.top - mask.size) / 2;
        for y in 0..mask.size {
            for x in 0..mask.size {
                let cover = f32::from(mask.cover[(y * mask.size + x) as usize]) / 255.0;
                self.over(left + x, top + y, color, cover * alpha);
            }
        }
    }

    unsafe fn present(&self, window: HWND) {
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            window,
            None,
            None,
            Some(&size),
            self.dc,
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

/// One of Windows' own window glyphs as coverage. Windows 11 has the Fluent
/// face, Windows 10 the older one with the same code points.
unsafe fn glyph(code: char, size: i32) -> Mask {
    let mut mask = Mask {
        size,
        cover: vec![0; (size * size) as usize],
    };
    let Some(mut dib) = Dib::new(size, size) else {
        return mask;
    };
    for face in [w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")] {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            0,
            face,
        );
        if font.is_invalid() {
            continue;
        }
        let old = SelectObject(dib.dc, font);
        let mut actual = [0u16; 64];
        let length = GetTextFaceW(dib.dc, Some(&mut actual)).max(1) as usize - 1;
        let found = &actual[..length.min(actual.len())] == face.as_wide();
        if found {
            SetTextColor(dib.dc, COLORREF(0x00ff_ffff));
            SetBkColor(dib.dc, COLORREF(0));
            let _ = TextOutW(dib.dc, 0, 0, &[code as u16]);
            let _ = windows::Win32::Graphics::Gdi::GdiFlush();
        }
        SelectObject(dib.dc, old);
        let _ = DeleteObject(font);
        if found {
            for (cover, pixel) in mask.cover.iter_mut().zip(dib.pixels()) {
                *cover = ((*pixel >> 8) & 0xff) as u8;
            }
            break;
        }
    }
    mask
}

fn contrast() -> bool {
    let mut value = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            value.cbSize,
            Some((&mut value as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && value.dwFlags.contains(HCF_HIGHCONTRASTON)
    }
}

fn system(color: SYS_COLOR_INDEX) -> Rgb {
    let value = unsafe { GetSysColor(color) };
    (value as u8, (value >> 8) as u8, (value >> 16) as u8)
}

unsafe fn place(window: HWND, span: Span) {
    let _ = SetWindowPos(
        window,
        None,
        span.left,
        span.top,
        span.right - span.left,
        span.bottom - span.top,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
}

fn point(lparam: LPARAM) -> POINT {
    POINT {
        x: i32::from(lparam.0 as i16),
        y: i32::from((lparam.0 >> 16) as i16),
    }
}

impl Frame {
    /// A key can arrive inside a call from the web view, where changing the
    /// window or opening another one can hang. So it waits for its own turn.
    unsafe fn ask(&self, event: Event) {
        self.asked.borrow_mut().push_back(event);
        let _ = PostMessageW(self.window, *ANSWER, WPARAM(0), LPARAM(0));
    }

    /// Lay the window out on its own turn, for the same reason.
    unsafe fn ask_layout(&self) {
        let _ = PostMessageW(self.window, *ANSWER, WPARAM(1), LPARAM(0));
    }

    unsafe fn dpi(&self) -> u32 {
        GetDpiForWindow(self.window).max(96)
    }

    /// Full screen takes the whole system frame away, caption included.
    unsafe fn full(&self) -> bool {
        GetWindowLongW(self.window, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0
    }

    unsafe fn edge(&self, dpi: u32) -> i32 {
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }

    unsafe fn geometry(&self) -> Strip {
        let mut area = RECT::default();
        let _ = GetClientRect(self.window, &mut area);
        let dpi = self.dpi();
        Strip {
            width: area.right,
            dpi,
            edge: if IsZoomed(self.window).as_bool() {
                0
            } else {
                self.edge(dpi)
            },
        }
    }

    fn mask(&self, code: char, size: i32) -> Rc<Mask> {
        let mut masks = self.masks.borrow_mut();
        if let Some((_, _, mask)) = masks.iter().find(|(c, s, _)| *c == code && *s == size) {
            return mask.clone();
        }
        let mask = Rc::new(unsafe { glyph(code, size) });
        if masks.len() > 16 {
            masks.clear();
        }
        masks.push((code, size, mask.clone()));
        mask
    }

    unsafe fn layout(&self) {
        let mut area = RECT::default();
        if IsIconic(self.window).as_bool() || GetClientRect(self.window, &mut area).is_err() {
            return;
        }
        let dpi = self.dpi();
        let full = self.full();
        let height = if full {
            full_height(dpi)
        } else {
            self.geometry().height()
        };
        let below = self.below.get();
        if self.lowered.replace(below) || below {
            // The web view's library has just given it the whole window.
            let _ = self
                .view
                .SetBounds(windows_webview::Win32::Foundation::RECT {
                    left: 0,
                    top: if below { height } else { 0 },
                    right: area.right,
                    bottom: area.bottom.max(height),
                });
        }
        place(
            self.strip,
            Span {
                left: 0,
                top: 0,
                right: area.right,
                bottom: height,
            },
        );
        for (button, (_, span)) in self.caption.into_iter().zip(self.geometry().buttons()) {
            if !full {
                place(button, span);
            }
            let _ = ShowWindow(button, if full { SW_HIDE } else { SW_SHOWNA });
        }
        let zoomed = IsZoomed(self.window).as_bool();
        if self.zoomed.replace(zoomed) != zoomed {
            let name = if zoomed {
                system_name(NAME_RESTORE, "restore")
            } else {
                system_name(NAME_MAXIMIZE, "maximize")
            };
            let _ = SetWindowTextW(self.caption[1], &name);
        }
        self.paint();
        for (button, span) in [self.back, self.close]
            .into_iter()
            .zip(full_buttons(area.right, dpi))
        {
            if full {
                place(button, span);
                self.paint_full(button);
            }
            let _ = ShowWindow(button, if full { SW_SHOWNA } else { SW_HIDE });
        }
        self.raise();
        self.tell(height);
    }

    /// The page's pixel is the display's scale times the owner's text size.
    unsafe fn tell(&self, height: i32) {
        let mut scale = 0.0;
        let mut zoom = 0.0;
        use windows_core::Interface;
        let known = self
            .view
            .cast::<ICoreWebView2Controller3>()
            .and_then(|view| view.RasterizationScale(&mut scale))
            .and_then(|()| self.view.ZoomFactor(&mut zoom))
            .is_ok();
        let pixels = if known && scale * zoom > 0.0 {
            f64::from(height) / (scale * zoom)
        } else {
            f64::from(height) * 96.0 / f64::from(self.dpi())
        };
        let pixels = (pixels * 100.0).round() / 100.0;
        if self.told.replace(pixels) != pixels {
            (self.dispatch.clone())(Event::Height(pixels));
        }
    }

    /// What lies under the buttons: nothing, or the page's ground where the
    /// page starts below. A pixel with no alpha at all would let the pointer
    /// through.
    unsafe fn under(&self) -> (Rgb, u32) {
        let ground = if contrast() {
            system(COLOR_WINDOW)
        } else {
            self.ground.get().unwrap_or(if self.dark.get() {
                (0x39, 0x2E, 0x26)
            } else {
                (0xFE, 0xFC, 0xF8)
            })
        };
        let fill = if self.below.get() {
            0xff00_0000 | u32::from(ground.0) << 16 | u32::from(ground.1) << 8 | u32::from(ground.2)
        } else {
            0x0100_0000
        };
        (ground, fill)
    }

    unsafe fn paint(&self) {
        let strip = self.geometry();
        let full = self.full();
        let height = if full {
            full_height(strip.dpi)
        } else {
            strip.height()
        };
        if let Some(mut dib) = Dib::new(strip.width, height) {
            dib.pixels().fill(self.under().1);
            dib.present(self.strip);
        }
        if !full {
            for (button, (part, span)) in self.caption.into_iter().zip(strip.buttons()) {
                self.paint_caption(button, part, span, strip.dpi);
            }
        }
    }

    unsafe fn paint_caption(&self, button: HWND, part: Part, span: Span, dpi: u32) {
        let area = Span {
            left: 0,
            top: 0,
            right: span.right - span.left,
            bottom: span.bottom - span.top,
        };
        let Some(mut dib) = Dib::new(area.right, area.bottom) else {
            return;
        };
        let (ground, under) = self.under();
        dib.pixels().fill(under);
        let hot = self.hot.get() == part;
        let held = hot && self.pressed.get() == part;
        let code = match part {
            Part::Minimize => '\u{E921}',
            Part::Maximize if IsZoomed(self.window).as_bool() => '\u{E923}',
            Part::Maximize => '\u{E922}',
            _ => '\u{E8BB}',
        };
        // Black reads on the sky of every light hour and on the panels that can
        // lie there instead, white on every dark one.
        let dark = self.dark.get();
        let ink = if dark { (255, 255, 255) } else { (0, 0, 0) };
        let (fill, fill_alpha, ink, ink_alpha) = if contrast() {
            if hot {
                (
                    system(COLOR_HIGHLIGHT),
                    1.0,
                    system(COLOR_HIGHLIGHTTEXT),
                    1.0,
                )
            } else {
                (ground, 1.0, system(COLOR_WINDOWTEXT), 1.0)
            }
        } else if hot && part == Part::Close {
            let red = (0xC4, 0x2B, 0x1C);
            if held {
                (red, 0.9, (255, 255, 255), 0.7)
            } else {
                (red, 1.0, (255, 255, 255), 1.0)
            }
        } else if held {
            (ink, 0.04, ink, if dark { 0.77 } else { 0.62 })
        } else if hot {
            (ink, 0.06, ink, 0.9)
        } else {
            (ink, 0.0, ink, if self.active.get() { 0.9 } else { 0.4 })
        };
        dib.fill(area, fill, fill_alpha);
        dib.stamp(&self.mask(code, scale_px(10, dpi)), area, ink, ink_alpha);
        dib.present(button);
    }

    unsafe fn paint_full(&self, button: HWND) {
        let mut area = RECT::default();
        if GetClientRect(button, &mut area).is_err() {
            return;
        }
        let Some(mut dib) = Dib::new(area.right, area.bottom) else {
            return;
        };
        let dpi = self.dpi();
        let hot = self.full_hot.get() == button;
        let held = hot && self.full_pressed.get() == button;
        let dark = self.dark.get();
        // Home's card, hairline and ink.
        let (card, line, ink) = if contrast() {
            if hot {
                (
                    system(COLOR_HIGHLIGHT),
                    system(COLOR_HIGHLIGHTTEXT),
                    system(COLOR_HIGHLIGHTTEXT),
                )
            } else {
                (
                    system(COLOR_WINDOW),
                    system(COLOR_WINDOWTEXT),
                    system(COLOR_WINDOWTEXT),
                )
            }
        } else if dark {
            ((0x2B, 0x23, 0x1C), (0x48, 0x40, 0x38), (0xFC, 0xF3, 0xE4))
        } else {
            ((0xFE, 0xFC, 0xF8), (0xEC, 0xE3, 0xD0), (0x1A, 0x1A, 0x1A))
        };
        dib.pixels().fill(0);
        let scale = dpi as f32 / 96.0;
        let (width, height) = (area.right as f32, area.bottom as f32);
        let radius = 9.0 * scale;
        let shade = if held {
            0.10
        } else if hot && !contrast() {
            0.06
        } else {
            0.0
        };
        for y in 0..area.bottom {
            for x in 0..area.right {
                // Distance to a round rectangle, negative inside.
                let dx = (x as f32 + 0.5 - width / 2.0).abs() - (width / 2.0 - radius);
                let dy = (y as f32 + 0.5 - height / 2.0).abs() - (height / 2.0 - radius);
                let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
                let inside = (0.5 - outside).clamp(0.0, 1.0);
                dib.over(x, y, line, inside);
                let inner = (0.5 - outside - scale.max(1.0)).clamp(0.0, 1.0);
                dib.over(x, y, card, inner);
                dib.over(x, y, ink, inner * shade);
            }
        }
        let code = if button == self.close {
            '\u{E8BB}'
        } else {
            '\u{E73F}'
        };
        let size = scale_px(if button == self.close { 12 } else { 14 }, dpi);
        dib.stamp(
            &self.mask(code, size),
            Span {
                left: 0,
                top: 0,
                right: area.right,
                bottom: area.bottom,
            },
            ink,
            1.0,
        );
        dib.present(button);
    }

    unsafe fn raise(&self) {
        let [minimize, maximize, close] = self.caption;
        // The last one raised is the first one read out.
        for window in [self.strip, close, maximize, minimize, self.close, self.back] {
            let _ = SetWindowPos(
                window,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    unsafe fn set_hot(&self, part: Part) {
        let part = if part.is_button() { part } else { Part::Empty };
        if self.hot.replace(part) != part {
            self.paint();
        }
    }

    /// The window's own menu, as a right-click on any title bar shows it.
    unsafe fn system_menu(&self, at: POINT) {
        let menu = GetSystemMenu(self.window, false);
        if menu.is_invalid() {
            return;
        }
        let zoomed = IsZoomed(self.window).as_bool();
        for (command, on) in [
            (SC_RESTORE, zoomed),
            (SC_MOVE, !zoomed),
            (SC_SIZE, !zoomed),
            (SC_MINIMIZE, true),
            (SC_MAXIMIZE, !zoomed),
            (SC_CLOSE, true),
        ] {
            let _ = EnableMenuItem(
                menu,
                command,
                MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED },
            );
        }
        let _ = SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let _ = SetForegroundWindow(self.window);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            0,
            self.window,
            None,
        );
        if picked.0 != 0 {
            let _ = PostMessageW(
                self.window,
                WM_SYSCOMMAND,
                WPARAM(picked.0 as usize),
                LPARAM(0),
            );
        }
    }

    unsafe fn command(&self, part: Part) {
        let command = match part {
            Part::Minimize => SC_MINIMIZE,
            Part::Maximize if IsZoomed(self.window).as_bool() => SC_RESTORE,
            Part::Maximize => SC_MAXIMIZE,
            Part::Close => SC_CLOSE,
            _ => return,
        };
        let _ = PostMessageW(
            self.window,
            WM_SYSCOMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        );
    }
}

/// A maximized window that fills a display would keep a hidden taskbar from
/// coming back, so leave its edge free.
unsafe fn leave_taskbar_edge(window: HWND, area: &mut RECT) {
    let mut data = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    if SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE == 0 {
        return;
    }
    let Some(monitor) = monitor(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST)) else {
        return;
    };
    // The sides are numbered left, top, right, bottom.
    for side in 0..4 {
        data.uEdge = side;
        data.rc = monitor.rcMonitor;
        if SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) == 0 {
            continue;
        }
        match side {
            0 => area.left += 2,
            1 => area.top += 2,
            2 => area.right -= 2,
            _ => area.bottom -= 2,
        }
    }
}

fn held() -> Modifiers {
    let down = |key: i32| unsafe { GetKeyState(key) } < 0;
    Modifiers {
        control: down(i32::from(VK_CONTROL.0)),
        alt: down(i32::from(VK_MENU.0)),
        shift: down(i32::from(VK_SHIFT.0)),
    }
}

unsafe extern "system" fn frame_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(window, Some(frame_proc), id);
        let frame = Rc::from_raw(data as *const Frame);
        let _ = UnhookWinEvent(frame.find_bar);
        drop(frame);
        return DefSubclassProc(window, message, wparam, lparam);
    }
    // Any call below can come back in here, or end the window.
    Rc::increment_strong_count(data as *const Frame);
    let frame = Rc::from_raw(data as *const Frame);
    if message == *ANSWER {
        if wparam.0 == 1 {
            frame.layout();
            return LRESULT(0);
        }
        let next = frame.asked.borrow_mut().pop_front();
        if let Some(event) = next {
            (frame.dispatch.clone())(event);
        }
        return LRESULT(0);
    }
    match message {
        WM_NCCALCSIZE if wparam.0 != 0 && !frame.full() => {
            let area = std::ptr::addr_of_mut!((*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0]);
            let top = (*area).top;
            let result = DefSubclassProc(window, message, wparam, lparam);
            (*area).top = top;
            if IsZoomed(window).as_bool() {
                (*area).top += frame.edge(frame.dpi());
                leave_taskbar_edge(window, &mut *area);
            }
            return result;
        }
        WM_WINDOWPOSCHANGED => {
            let result = DefSubclassProc(window, message, wparam, lparam);
            let moved = &*(lparam.0 as *const WINDOWPOS);
            if !moved.flags.contains(SWP_NOSIZE) || moved.flags.contains(SWP_FRAMECHANGED) {
                frame.layout();
            }
            if !moved.flags.contains(SWP_NOSIZE | SWP_NOMOVE) && IsWindowVisible(window).as_bool() {
                SetTimer(window, SETTLED_TIMER, 400, None);
            }
            return result;
        }
        WM_TIMER if wparam.0 == SETTLED_TIMER => {
            let _ = KillTimer(window, SETTLED_TIMER);
            (frame.dispatch.clone())(Event::Settled);
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let area = *(lparam.0 as *const RECT);
            let result = DefSubclassProc(window, message, wparam, lparam);
            if !frame.full() && !IsZoomed(window).as_bool() {
                // On Windows 10 the window library adds a caption to its size.
                let _ = SetWindowPos(
                    window,
                    None,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            frame.layout();
            return result;
        }
        WM_NCACTIVATE => {
            frame.active.set(wparam.0 != 0);
            frame.paint();
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            let result = DefSubclassProc(window, message, wparam, lparam);
            frame.layout();
            return result;
        }
        WM_COMMAND
            if frame
                .caption
                .iter()
                .any(|button| lparam.0 == button.0 as isize) =>
        {
            frame.command(caption_part(wparam.0 & 0xffff));
            return LRESULT(0);
        }
        WM_COMMAND if lparam.0 == frame.close.0 as isize && wparam.0 >> 16 == 0 => {
            let _ = PostMessageW(window, WM_CLOSE, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        WM_COMMAND if lparam.0 == frame.back.0 as isize && wparam.0 >> 16 == 0 => {
            frame.ask(Event::LeaveFullScreen);
            return LRESULT(0);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(key) = shortcut(wparam.0 as u16, held()) {
                if lparam.0 & (1 << 30) == 0 {
                    frame.ask(Event::Key(key));
                }
                return LRESULT(0);
            }
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

unsafe extern "system" fn strip_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let data = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Frame;
    if data.is_null() || message == WM_NCDESTROY {
        return DefWindowProcW(window, message, wparam, lparam);
    }
    Rc::increment_strong_count(data);
    let frame = Rc::from_raw(data);
    match message {
        WM_NCHITTEST => {
            if frame.full() {
                return LRESULT(HTCLIENT as isize);
            }
            let mut at = point(lparam);
            let _ = ScreenToClient(window, &mut at);
            let code = match frame.geometry().hit(at.x, at.y) {
                Part::Top => HTTOP,
                Part::TopLeft => HTTOPLEFT,
                Part::TopRight => HTTOPRIGHT,
                _ => HTCAPTION,
            };
            return LRESULT(code as isize);
        }
        // The window itself moves, resizes and shows its menu.
        WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP => {
            return SendMessageW(frame.window, message, wparam, lparam);
        }
        WM_NCRBUTTONUP => {
            frame.system_menu(point(lparam));
            return LRESULT(0);
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK => return LRESULT(0),
        _ => {}
    }
    DefWindowProcW(window, message, wparam, lparam)
}

fn caption_part(id: usize) -> Part {
    match CAPTION.iter().position(|caption| *caption == id) {
        Some(0) => Part::Minimize,
        Some(1) => Part::Maximize,
        Some(2) => Part::Close,
        _ => Part::Empty,
    }
}

/// Minimize, maximize and close. Windows knows each one by its hit test, which
/// is what shows the layout choices over maximize.
unsafe extern "system" fn caption_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(window, Some(caption_proc), id);
        return DefSubclassProc(window, message, wparam, lparam);
    }
    Rc::increment_strong_count(data as *const Frame);
    let frame = Rc::from_raw(data as *const Frame);
    let part = caption_part(GetDlgCtrlID(window) as usize);
    let press = |on: bool| {
        frame.pressed.set(if on { part } else { Part::Empty });
        frame.hot.set(if on { part } else { Part::Empty });
        frame.paint();
    };
    match message {
        WM_NCHITTEST => {
            return LRESULT(match part {
                Part::Minimize => HTMINBUTTON,
                Part::Maximize => HTMAXBUTTON,
                _ => HTCLOSE,
            } as isize);
        }
        WM_PAINT => {
            let _ = ValidateRect(window, None);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCMOUSEMOVE => {
            frame.set_hot(part);
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
            return LRESULT(0);
        }
        WM_NCMOUSELEAVE => {
            // The pointer may be on the next button already.
            if frame.hot.get() == part {
                press(false);
            }
            return LRESULT(0);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            press(true);
            return LRESULT(0);
        }
        WM_NCLBUTTONUP => {
            let pressed = frame.pressed.get() == part;
            press(false);
            if pressed {
                frame.command(part);
            }
            return LRESULT(0);
        }
        WM_NCRBUTTONUP => {
            frame.system_menu(point(lparam));
            return LRESULT(0);
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK => return LRESULT(0),
        // From a screen reader. It must not take the focus from the page.
        BM_CLICK => {
            frame.command(part);
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

/// A press here never takes the focus from the page.
unsafe extern "system" fn button_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(window, Some(button_proc), id);
        return DefSubclassProc(window, message, wparam, lparam);
    }
    Rc::increment_strong_count(data as *const Frame);
    let frame = Rc::from_raw(data as *const Frame);
    let inside = || {
        let at = point(lparam);
        let mut area = RECT::default();
        GetClientRect(window, &mut area).is_ok()
            && (0..area.right).contains(&at.x)
            && (0..area.bottom).contains(&at.y)
    };
    let hot = |on: bool| {
        let next = if on { window } else { HWND::default() };
        if frame.full_hot.replace(next) != next {
            frame.paint_full(window);
        }
    };
    let click = || {
        let _ = PostMessageW(
            frame.window,
            WM_COMMAND,
            WPARAM(GetDlgCtrlID(window) as usize),
            LPARAM(window.0 as isize),
        );
    };
    match message {
        BM_CLICK => {
            click();
            return LRESULT(0);
        }
        WM_PAINT => {
            let _ = ValidateRect(window, None);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            hot(inside());
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            hot(false);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            frame.full_pressed.set(window);
            frame.full_hot.set(window);
            frame.paint_full(window);
            SetCapture(window);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let pressed = frame.full_pressed.replace(HWND::default()) == window;
            let _ = ReleaseCapture();
            hot(false);
            if pressed && inside() {
                click();
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

/// A focused control over the page hands the window's keys to the window.
unsafe extern "system" fn keys_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(window, Some(keys_proc), id);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if shortcut(wparam.0 as u16, held()).is_some() => {
            if let Ok(parent) = GetParent(window) {
                return SendMessageW(parent, message, wparam, lparam);
            }
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

pub(crate) unsafe fn forward_keys(control: HWND) {
    let _ = SetWindowSubclass(control, Some(keys_proc), KEYS_ID, 0);
}

fn class() -> PCWSTR {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let name = w!("SolstoneWindowStrip");
    ONCE.call_once(|| unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(strip_proc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class);
    });
    name
}

/// Give a window its strip. Call on the window's own thread, before it shows.
pub fn install(
    owner: isize,
    view: ICoreWebView2Controller,
    exit_full_screen: &str,
    dark: bool,
    below: bool,
    dispatch: impl Fn(Event) + 'static,
) -> windows::core::Result<()> {
    unsafe {
        let window = HWND(owner as _);
        let instance = GetModuleHandleW(None)?;
        let child = |class: PCWSTR, name: &HSTRING, style: WINDOW_STYLE, id: usize| {
            CreateWindowExW(
                WS_EX_LAYERED,
                class,
                name,
                WS_CHILD | WS_CLIPSIBLINGS | style,
                0,
                0,
                1,
                1,
                window,
                HMENU(id as _),
                instance,
                None,
            )
        };
        // They paint themselves, but a screen reader only calls a plain one a button.
        let push = WINDOW_STYLE(BS_PUSHBUTTON as u32);
        let button = |name: &HSTRING, id: usize| child(w!("BUTTON"), name, push, id);
        let strip = child(class(), &HSTRING::new(), WS_VISIBLE, FRAME_ID)?;
        let close_name = system_name(NAME_CLOSE, "close");
        let caption = [
            button(&system_name(NAME_MINIMIZE, "minimize"), CAPTION[0])?,
            button(&system_name(NAME_MAXIMIZE, "maximize"), CAPTION[1])?,
            button(&close_name, CAPTION[2])?,
        ];
        let back = button(&HSTRING::from(exit_full_screen), BACK)?;
        let close = button(&close_name, CLOSE)?;
        let frame = Rc::new(Frame {
            window,
            strip,
            caption,
            back,
            close,
            view: view.clone(),
            find_bar: watch_find_bar(&view),
            hot: Cell::default(),
            pressed: Cell::default(),
            zoomed: Cell::default(),
            full_hot: Cell::default(),
            full_pressed: Cell::default(),
            active: Cell::new(GetForegroundWindow() == window),
            dark: Cell::new(dark),
            ground: Cell::default(),
            below: Cell::new(below),
            lowered: Cell::default(),
            told: Cell::new(0.0),
            script: RefCell::default(),
            script_id: Rc::default(),
            masks: RefCell::default(),
            dispatch: Rc::new(dispatch),
            asked: RefCell::default(),
        });
        // The window owns this until WM_NCDESTROY, after its children's.
        let data = Rc::into_raw(frame.clone());
        if !SetWindowSubclass(window, Some(frame_proc), FRAME_ID, data as usize).as_bool() {
            drop(Rc::from_raw(data));
            return Err(windows::core::Error::from_win32());
        }
        SetWindowLongPtrW(strip, GWLP_USERDATA, data as isize);
        for button in [back, close] {
            let _ = SetWindowSubclass(button, Some(button_proc), BUTTON_ID, data as usize);
        }
        for button in caption {
            let _ = SetWindowSubclass(button, Some(caption_proc), CAPTION_ID, data as usize);
        }
        keys(&view, owner);
        menu(&view);
        follow_scale(&view, owner);
        // Have the frame measured again without the caption.
        SetWindowPos(
            window,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )?;
    }
    Ok(())
}

/// Keys pressed in the page reach the app before the page, also a hung one.
unsafe fn keys(view: &ICoreWebView2Controller, owner: isize) {
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(
        move |_, args: Option<ICoreWebView2AcceleratorKeyPressedEventArgs>| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = Default::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut key = 0;
            args.VirtualKey(&mut key)?;
            let Some(key) = shortcut(key as u16, held()) else {
                return Ok(());
            };
            let event = if key == Shortcut::Escape {
                Event::EscapeInPage
            } else {
                args.SetHandled(true)?;
                Event::Key(key)
            };
            let mut status = Default::default();
            args.PhysicalKeyStatus(&mut status)?;
            if !status.WasKeyDown.as_bool() {
                with(owner, |frame| frame.ask(event));
            }
            Ok(())
        },
    ));
    let mut token = 0;
    let _ = view.add_AcceleratorKeyPressed(&handler, &mut token);
}

/// The browser's find bar is a window in the browser's own process. Closed, it
/// stays the foreground window, hidden, and every key goes to it.
unsafe fn watch_find_bar(view: &ICoreWebView2Controller) -> HWINEVENTHOOK {
    let mut browser = 0;
    let _ = view
        .CoreWebView2()
        .and_then(|view| view.BrowserProcessId(&mut browser));
    if browser == 0 {
        return HWINEVENTHOOK::default();
    }
    SetWinEventHook(
        EVENT_OBJECT_HIDE,
        EVENT_OBJECT_HIDE,
        None,
        Some(find_bar_hidden),
        browser,
        0,
        WINEVENT_OUTOFCONTEXT,
    )
}

unsafe extern "system" fn find_bar_hidden(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW.0 || window != GetForegroundWindow() {
        return;
    }
    let owner = GetAncestor(window, GA_ROOTOWNER);
    with(owner.0 as isize, |_| {
        let _ = SetFocus(crate::dashboard_hello::takes_keys(owner));
    });
}

/// The page's own menu keeps copy, paste, look up and spelling.
unsafe fn menu(view: &ICoreWebView2Controller) {
    use windows_core::Interface;
    let handler = ContextMenuRequestedEventHandler::create(Box::new(
        |_, args: Option<ICoreWebView2ContextMenuRequestedEventArgs>| {
            let Some(args) = args else { return Ok(()) };
            let items = args.MenuItems()?;
            let mut count = 0;
            items.Count(&mut count)?;
            for index in (0..count).rev() {
                let mut name = windows_core::PWSTR::null();
                items.GetValueAtIndex(index)?.Name(&mut name)?;
                let name = CoTaskMemPWSTR::from(name).to_string();
                if matches!(name.as_str(), "back" | "forward" | "reload") {
                    items.RemoveValueAtIndex(index)?;
                }
            }
            Ok(())
        },
    ));
    let mut token = 0;
    let _ = view
        .CoreWebView2()
        .and_then(|view| view.cast::<ICoreWebView2_11>())
        .and_then(|view| view.add_ContextMenuRequested(&handler, &mut token));
}

/// What the network said about a document of the page's own window. A status
/// of 0 is a document that came without an answer.
#[derive(Default)]
pub struct Document {
    pub url: String,
    pub status: i32,
    pub content_type: Option<String>,
}

/// `said` hears of each document as it starts, not of an answer that never
/// becomes one, such as a download.
pub fn on_document(view: &ICoreWebView2Controller, said: impl Fn(Document) + 'static) -> bool {
    use windows_core::Interface;
    #[derive(Default)]
    struct Load {
        answer: Option<Document>,
        started: bool,
    }
    let load = Rc::new(RefCell::new(Load::default()));
    let said = Rc::new(said);
    let next = load.clone();
    let starting = NavigationStartingEventHandler::create(Box::new(move |_, _| {
        *next.borrow_mut() = Load::default();
        Ok(())
    }));
    let (begun, tell) = (load.clone(), said.clone());
    let loading = ContentLoadingEventHandler::create(Box::new(
        move |_, args: Option<ICoreWebView2ContentLoadingEventArgs>| {
            let mut failed = Default::default();
            if let Some(args) = args {
                unsafe { args.IsErrorPage(&mut failed)? };
            }
            let answer = {
                let mut load = begun.borrow_mut();
                load.started = true;
                load.answer.take()
            };
            match answer {
                Some(answer) if !failed.as_bool() => tell(answer),
                // The answer can also come a moment after its document.
                None if !failed.as_bool() => {}
                _ => tell(Document::default()),
            }
            Ok(())
        },
    ));
    let handler = WebResourceResponseReceivedEventHandler::create(Box::new(
        move |_, args: Option<ICoreWebView2WebResourceResponseReceivedEventArgs>| unsafe {
            let Some(args) = args else { return Ok(()) };
            let request = args.Request()?;
            let mut value = windows_core::PWSTR::null();
            // A frame inside the page asks for an "iframe".
            let top = request
                .Headers()?
                .GetHeader(windows_core::w!("Sec-Fetch-Dest"), &mut value)
                .is_ok()
                && CoTaskMemPWSTR::from(value).to_string() == "document";
            if !top {
                return Ok(());
            }
            let mut url = windows_core::PWSTR::null();
            request.Uri(&mut url)?;
            let url = CoTaskMemPWSTR::from(url).to_string();
            let response = args.Response()?;
            let mut status = 0;
            response.StatusCode(&mut status)?;
            let mut value = windows_core::PWSTR::null();
            let content_type = response
                .Headers()?
                .GetHeader(windows_core::w!("Content-Type"), &mut value)
                .ok()
                .map(|()| CoTaskMemPWSTR::from(value).to_string());
            let answer = Document {
                url,
                status,
                content_type,
            };
            if load.borrow().started {
                said(answer);
            } else {
                load.borrow_mut().answer = Some(answer);
            }
            Ok(())
        },
    ));
    let mut token = 0;
    unsafe {
        view.CoreWebView2()
            .and_then(|view| {
                view.add_NavigationStarting(&starting, &mut token)?;
                view.add_ContentLoading(&loading, &mut token)?;
                view.cast::<ICoreWebView2_2>()
            })
            .and_then(|view| view.add_WebResourceResponseReceived(&handler, &mut token))
            .is_ok()
    }
}

unsafe fn follow_scale(view: &ICoreWebView2Controller, owner: isize) {
    use windows_core::Interface;
    let mut token = 0;
    let _ = view.add_ZoomFactorChanged(
        &ZoomFactorChangedEventHandler::create(Box::new(move |_, _| {
            with(owner, |frame| unsafe { frame.ask_layout() });
            Ok(())
        })),
        &mut token,
    );
    if let Ok(view) = view.cast::<ICoreWebView2Controller3>() {
        let _ = view.add_RasterizationScaleChanged(
            &RasterizationScaleChangedEventHandler::create(Box::new(move |_, _| {
                with(owner, |frame| unsafe { frame.ask_layout() });
                Ok(())
            })),
            &mut token,
        );
    }
}

fn with(owner: isize, action: impl FnOnce(&Frame)) {
    unsafe {
        let mut data = 0;
        let window = HWND(owner as _);
        if windows::Win32::UI::Shell::GetWindowSubclass(
            window,
            Some(frame_proc),
            FRAME_ID,
            Some(&mut data),
        )
        .as_bool()
        {
            Rc::increment_strong_count(data as *const Frame);
            action(&Rc::from_raw(data as *const Frame));
        }
    }
}

/// What the strip is filled with above a page that starts below it. `None` is
/// the app's own plain ground.
pub fn set_ground(owner: isize, ground: Option<(u8, u8, u8)>) {
    with(owner, |frame| unsafe {
        if frame.ground.replace(ground) != ground {
            frame.paint();
        }
    });
}

pub fn set_dark(owner: isize, dark: bool) {
    with(owner, |frame| unsafe {
        frame.dark.set(dark);
        frame.layout();
    });
}

/// Whether the page starts below the strip because it doesn't know of one.
pub fn set_below(owner: isize, below: bool) {
    with(owner, |frame| unsafe {
        if frame.below.replace(below) != below {
            frame.ask_layout();
        }
    });
}

/// Answer this on the window's own turn, after what is waiting there already.
pub fn ask(owner: isize, event: Event) {
    with(owner, |frame| unsafe { frame.ask(event) });
}

/// Keep the strip above anything newly put on top of the page.
pub fn raise(owner: isize) {
    with(owner, |frame| unsafe { frame.raise() });
}

/// Run a script in this document and at the start of each one after it, in
/// place of the last script given here.
pub fn set_page_script(owner: isize, script: &str) {
    with(owner, |frame| unsafe {
        if frame.script.replace(script.to_owned()) == script {
            return;
        }
        let Ok(view) = frame.view.CoreWebView2() else {
            return;
        };
        let script = windows_core::HSTRING::from(script);
        let slot = frame.script_id.clone();
        let remover = view.clone();
        let _ = view.AddScriptToExecuteOnDocumentCreated(
            &script,
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                move |result, id| {
                    if result.is_ok() {
                        // The last one ends only now, so that a document
                        // starting in between has one of the two.
                        if let Some(older) = slot.borrow_mut().replace(id) {
                            let _ = remover.RemoveScriptToExecuteOnDocumentCreated(
                                &windows_core::HSTRING::from(older),
                            );
                        }
                    }
                    Ok(())
                },
            )),
        );
        let _ = view.ExecuteScript(
            &script,
            &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    });
}

/// A kept window can wait while its display goes away. Bring it back to one
/// that is there before it shows.
pub fn keep_on_screen(owner: isize) {
    let window = HWND(owner as _);
    unsafe {
        let mut area = RECT::default();
        if IsZoomed(window).as_bool()
            || IsIconic(window).as_bool()
            || GetWindowRect(window, &mut area).is_err()
        {
            return;
        }
        let now = Placement {
            span: span(area),
            maximized: false,
            dpi: GetDpiForWindow(window).max(96),
        };
        if let Some(next) = now.fit(&displays()).filter(|next| *next != now) {
            put(owner, &next);
        }
    }
}

/// Run the script again in a document that began before it was registered.
pub fn repeat_page_script(owner: isize) {
    with(owner, |frame| unsafe {
        if let Ok(view) = frame.view.CoreWebView2() {
            let _ = view.ExecuteScript(
                &windows_core::HSTRING::from(frame.script.borrow().as_str()),
                &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
    });
}

/// Where the window is now. `None` while it is minimized, hidden or fills the
/// screen: the last place it had as a window is the one to keep.
pub fn placement(owner: isize) -> Option<Placement> {
    let window = HWND(owner as _);
    unsafe {
        let mut state = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
            || GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0
            || GetWindowPlacement(window, &mut state).is_err()
        {
            return None;
        }
        let maximized = IsZoomed(window).as_bool();
        let mut area = RECT::default();
        if maximized {
            // Its place as a window is relative to the work area.
            let monitor = monitor(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST))?;
            area = state.rcNormalPosition;
            let (x, y) = (
                monitor.rcWork.left - monitor.rcMonitor.left,
                monitor.rcWork.top - monitor.rcMonitor.top,
            );
            area.left += x;
            area.right += x;
            area.top += y;
            area.bottom += y;
        } else {
            // Snapped to a half counts as the place it was left.
            GetWindowRect(window, &mut area).ok()?;
        }
        Some(Placement {
            span: span(area),
            maximized,
            dpi: GetDpiForWindow(window).max(96),
        })
    }
}

/// Put a hidden window there. Moving it to another display can change its
/// scale and with it the size, so the size is set again.
pub fn put(owner: isize, place: &Placement) {
    let Span {
        left,
        top,
        right,
        bottom,
    } = place.span;
    for _ in 0..2 {
        let _ = unsafe {
            SetWindowPos(
                HWND(owner as _),
                None,
                left,
                top,
                right - left,
                bottom - top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
}

/// The displays there are now, the main one first.
pub fn displays() -> Vec<Display> {
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HMONITOR};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe extern "system" fn each(handle: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let out = &mut *(out.0 as *mut Vec<(bool, Display)>);
        if let Some(info) = monitor(handle) {
            let (mut dpi, mut other) = (96, 96);
            let _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
            let main = info.dwFlags & 1 != 0;
            out.push((
                main,
                Display {
                    work: span(info.rcWork),
                    dpi: dpi.max(96),
                },
            ));
        }
        true.into()
    }
    let mut found: Vec<(bool, Display)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(each),
            LPARAM(std::ptr::addr_of_mut!(found) as isize),
        );
    }
    found.sort_by_key(|(main, _)| !main);
    found.into_iter().map(|(_, display)| display).collect()
}

fn span(area: RECT) -> Span {
    Span {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

unsafe fn monitor(handle: windows::Win32::Graphics::Gdi::HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(handle, &mut info).as_bool().then_some(info)
}
