// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One private input window on its own STA. A disabled child contains the
//! scene. Only the native siblings receive keys, composition and clipboard.

use crate::{HardeningProfile, OpenOptions, OriginScheme, SolstoneTileHost, TilePackage};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::core::{w, HSTRING};
use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        LibraryLoader::GetModuleHandleW,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub struct Copy {
    pub title: String,
    pub guide: String,
    pub accept: String,
    pub editor: String,
    pub close: String,
    pub voice: String,
    pub typing: String,
    pub settings: String,
}

/// Application side of the private boundary. Called only on this STA.
pub trait Input {
    fn live(&self) -> bool;
    fn guide(&self) -> bool;
    fn start(&mut self) -> bool;
    fn typing(&self) -> bool;
    fn listening(&self) -> bool;
    fn switch(&mut self, typing: bool);
    fn begin_edit(&mut self) -> bool;
    fn replace(&mut self, text: String);
    fn meter(&mut self) -> f32;
    fn notice(&mut self) -> Option<(String, bool)>;
    fn settings(&self);
    fn stop(&mut self);
    fn placement(&self) -> Option<[i32; 4]>;
    fn remember(&self, placement: [i32; 4]);
}

thread_local! {
    static INPUT:RefCell<Option<Box<dyn Input>>>=const{RefCell::new(None)};
    static SHOWN:Cell<bool>=const{Cell::new(false)};
    static END:Cell<bool>=const{Cell::new(false)};
    static EDITED:Cell<bool>=const{Cell::new(false)};
}

fn input<R>(f: impl FnOnce(&mut dyn Input) -> R) -> R {
    INPUT.with_borrow_mut(|i| f(i.as_mut().unwrap().as_mut()))
}

fn end() {
    if !END.replace(true) {
        INPUT.with(|cell| {
            if let Ok(mut slot) = cell.try_borrow_mut() {
                if let Some(input) = slot.as_mut() {
                    input.stop();
                }
            }
        });
    }
}

const ACCEPT: usize = 1;
const CLOSE: usize = 2;
const MODE: usize = 3;
const SETTINGS: usize = 4;
const WAKE: u32 = WM_APP + 1;
const EDIT_KEY: COLORREF = COLORREF(0x0e0602);
const EM_SETLIMITTEXT: u32 = 0x00c5;
const EM_REPLACESEL: u32 = 0x00c2;
const EM_UNDO: u32 = 0x00c7;

// SAFETY: All windows and their callbacks live on this thread. No pointer to
// an editor string, input or callback object is handed to the webview.
unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let change = matches!(
        msg,
        WM_CUT
            | WM_CLEAR
            | WM_UNDO
            | EM_UNDO
            | WM_PASTE
            | WM_CHAR
            | WM_IME_CHAR
            | WM_IME_COMPOSITION
            | EM_REPLACESEL
            | WM_SETTEXT
    ) || (msg == WM_KEYDOWN && w.0 == 46);
    thread_local! {static NESTED:Cell<bool>=const{Cell::new(false)};}
    if !change || NESTED.get() {
        return unsafe { DefSubclassProc(hwnd, msg, w, l) };
    }
    if END.get() || !input(|i| i.typing() && i.begin_edit()) {
        return LRESULT(0);
    }
    NESTED.set(true);
    let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };
    NESTED.set(false);
    let mut text = vec![0u16; unsafe { GetWindowTextLengthW(hwnd) } as usize + 1];
    let len = unsafe { GetWindowTextW(hwnd, &mut text) };
    if let Ok(text) = String::from_utf16(&text[..len as usize]) {
        input(|i| i.replace(text.replace("\r\n", "\n")));
        EDITED.set(true);
    }
    result
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: message contracts supply the client DC or structure named here.
    unsafe {
        match msg {
            WM_CLOSE | WM_ENDSESSION => {
                end();
                return LRESULT(0);
            }
            WM_ACTIVATE if SHOWN.get() && (w.0 & 0xffff) == 0 => end(),
            WM_SIZE if SHOWN.get() && w.0 == SIZE_MINIMIZED as usize => end(),
            WM_SHOWWINDOW if SHOWN.get() && w.0 == 0 => end(),
            WM_NCHITTEST if SHOWN.get() => {
                let hit = DefWindowProcW(hwnd, msg, w, l);
                let mut p = POINT {
                    x: l.0 as i16 as i32,
                    y: (l.0 >> 16) as i16 as i32,
                };
                let mut bounds = RECT::default();
                let _ = ScreenToClient(hwnd, &mut p);
                let _ = GetClientRect(hwnd, &mut bounds);
                let dpi = GetDpiForWindow(hwnd) as i32;
                if hit.0 == HTCLIENT as isize
                    && p.y < 24 * dpi / 96
                    && p.x < bounds.right - 132 * dpi / 96
                {
                    return LRESULT(HTCAPTION as isize);
                }
                return hit;
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                    x: 420 * dpi / 96,
                    y: 340 * dpi / 96,
                };
            }
            WM_COMMAND if matches!(w.0, ACCEPT | CLOSE | MODE | SETTINGS) => {
                let _ = PostMessageW(Some(hwnd), WAKE, w, LPARAM(0));
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let dc = HDC(w.0 as _);
                let dark = msg == WM_CTLCOLOREDIT;
                let bg = if dark { EDIT_KEY } else { COLORREF(0xf7fcfe) };
                let _ = SetTextColor(
                    dc,
                    if dark {
                        COLORREF(0xe7efe9)
                    } else {
                        COLORREF(0x252833)
                    },
                );
                let _ = SetBkColor(dc, bg);
                let _ = SetDCBrushColor(dc, bg);
                return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
            }
            _ => (),
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the STA owns the window through this scope.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub struct Opening {
    pub package: TilePackage,
    pub words: Vec<String>,
    pub profile: PathBuf,
    pub allowed: Arc<AtomicBool>,
    pub copy: Copy,
}

pub fn run(opening: Opening, session: Box<dyn Input>) -> Result<(), String> {
    INPUT.set(Some(session));
    let result = show(opening);
    end();
    INPUT.set(None);
    result
}

fn show(opening: Opening) -> Result<(), String> {
    let Opening {
        package,
        words,
        profile,
        allowed,
        copy,
    } = opening;
    // SAFETY: this function runs once on a dedicated new STA, owns all its
    // handles and dispatches messages only for this thread.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "sta")?;
        let _apartment = Apartment;
        let instance = GetModuleHandleW(None).map_err(|_| "instance")?.into();
        let class = w!("SolstonePrivateInput");
        static REGISTERED: OnceLock<bool> = OnceLock::new();
        if !*REGISTERED.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            }) != 0
        }) {
            return Err("class".into());
        }
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &HSTRING::from(&copy.title),
            WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX,
            0,
            0,
            760,
            540,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|_| "window")?;
        let _window = Window(hwnd);
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).map_err(|_| "shield")?;
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
        {
            return Err("monitor".into());
        }
        let area = info.rcWork;
        let scale = GetDpiForWindow(hwnd) as f32 / 96.;
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let [x, y, width, height] = input(|i| i.placement()).unwrap_or([
            (area.left + area.right - px(760)) / 2,
            (area.top + area.bottom - px(540)) / 2,
            px(760),
            px(540),
        ]);
        let width = width.max(px(420)).min(area.right - area.left);
        let height = height.max(px(340)).min(area.bottom - area.top);
        SetWindowPos(
            hwnd,
            None,
            x.clamp(area.left, area.right - width),
            y.clamp(area.top, area.bottom - height),
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .map_err(|_| "bounds")?;
        let child =
            |name: &str, text: &str, id: usize, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE| {
                CreateWindowExW(
                    ex,
                    &HSTRING::from(name),
                    &HSTRING::from(text),
                    WS_CHILD | style,
                    0,
                    0,
                    width,
                    height,
                    Some(hwnd),
                    Some(HMENU(id as _)),
                    Some(instance),
                    None,
                )
                .map_err(|_| "control")
            };
        let container = child(
            "STATIC",
            "",
            0,
            WS_VISIBLE | WS_DISABLED,
            WINDOW_EX_STYLE(0),
        )?;
        let edit = child(
            "EDIT",
            "",
            10,
            WS_TABSTOP | WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32),
            WS_EX_LAYERED,
        )?;
        SetLayeredWindowAttributes(edit, EDIT_KEY, 255, LWA_COLORKEY).map_err(|_| "editor")?;
        let _ = SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(0x7fff_fffe)), None);
        if !SetWindowSubclass(edit, Some(edit_proc), 1, 0).as_bool() {
            return Err("editor".into());
        }
        let label = child(
            "STATIC",
            &copy.editor,
            11,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
        )?;
        let guide = child(
            "STATIC",
            &copy.guide,
            12,
            WINDOW_STYLE(1),
            WINDOW_EX_STYLE(0),
        )?;
        let notice = child("STATIC", "", 13, WINDOW_STYLE(1), WINDOW_EX_STYLE(0))?;
        let button = |text: &str, id| child("BUTTON", text, id, WS_TABSTOP, WINDOW_EX_STYLE(0));
        let accept = button(&copy.accept, ACCEPT)?;
        let close = button(&copy.close, CLOSE)?;
        let mode = button(&copy.typing, MODE)?;
        let settings = button(&copy.settings, SETTINGS)?;
        let font = CreateFontW(
            -px(16),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        for control in [label, edit, guide, notice, accept, close, mode, settings] {
            let _ = SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
        }
        let failed = allowed.clone();
        let host = SolstoneTileHost::open_scene(
            container,
            package,
            Arc::new(move |_| allowed.load(Ordering::Acquire)),
            OpenOptions {
                profile: HardeningProfile::Hardened,
                scheme: OriginScheme::VirtualHttps,
                udf_dir: profile,
                fixed_opening_id_for_testing: None,
                on_ready: None,
                on_reply_queued: None,
                on_key: None,
                on_process_failed: Some(Box::new(move || failed.store(false, Ordering::Release))),
            },
        )?;
        let mut motion = 1i32;
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut motion as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let mut intro = input(|i| i.guide());
        let mut last_size = (0, 0);
        let mut night = None;
        let mut rect = RECT::default();
        let mut deadline = Instant::now() + Duration::from_secs(12);
        let mut pill = None;
        let mut edge = 0;
        let mut last_level = 0.;
        let mut activated = false;
        let mut sent = false;
        let mut msg = MSG::default();
        if SetTimer(Some(hwnd), 1, 40, None) == 0 {
            return Err("timer".into());
        }
        let result = (|| -> Result<(), String> {
            while !END.get() && input(|i| i.live()) && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if END.get() || !input(|i| i.live()) {
                    break;
                }
                let key = msg.wParam.0;
                let ctrl = GetKeyState(17) < 0;
                if msg.message == WM_KEYDOWN && (key == 27 || (ctrl && key == 87)) {
                    break;
                }
                if msg.message == WM_TIMER && msg.hwnd == hwnd {
                    GetClientRect(hwnd, &mut rect).map_err(|_| "client")?;
                    let (w, h) = (rect.right, rect.bottom);
                    if last_size != (w, h) {
                        last_size = (w, h);
                        edge = ((w.min(h) as f32 * 0.16).round() as i32).clamp(px(48), px(96));
                        let place = |wnd, x, y, width, height| {
                            let _ = SetWindowPos(
                                wnd,
                                Some(HWND_TOP),
                                x,
                                y,
                                width,
                                height,
                                SWP_NOACTIVATE,
                            );
                        };
                        let _ =
                            SetWindowPos(container, Some(HWND_BOTTOM), 0, 0, w, h, SWP_NOACTIVATE);
                        host.fit_to_client();
                        place(label, edge, edge, 0, 0);
                        place(edit, edge, edge, w - 2 * edge, h - 2 * edge);
                        let cw = (w - px(24)).min(px(480));
                        let ch = (h - px(38)).min(px(330));
                        place(guide, (w - cw) / 2, (h - ch) / 2, cw, ch);
                        place(
                            accept,
                            (w - px(110)) / 2,
                            (h + ch) / 2 - px(54),
                            px(110),
                            px(38),
                        );
                        place(notice, px(12), px(10), w - px(135), px(32));
                        place(settings, (w - px(148)) / 2, px(46), px(148), px(30));
                        place(close, w - px(115), px(8), px(106), px(32));
                        place(mode, (w - px(160)) / 2, h - px(43), px(160), px(34));
                    }
                    if !activated {
                        if Instant::now() > deadline {
                            return Err("timeout".into());
                        }
                        if !host.is_ready() {
                            continue;
                        }
                        if !sent {
                            host.send(json!({"type":"glow.dictionary","words":words}))?;
                            host.send(json!({"type":"glow.lifecycle","phase":"active"}))?;
                            host.send(json!({"type":"glow.state","mode":"typing","voiceBrightness":1,"keyboardBrightness":0.35,"reducedMotion":motion==0}))?;
                            sent = true;
                            continue;
                        }
                        if host.eval_raw("(()=>{const c=document.getElementById('stage');return !!c&&c.width>1&&c.height>1&&c.getContext('2d').getImageData(0,0,1,1).data.slice(0,3).some(x=>x>0)})()")? != "true" {continue;}
                        if !input(|i| i.live()) || END.get() {
                            break;
                        }
                        if intro {
                            let _ = ShowWindow(guide, SW_SHOW);
                            let _ = ShowWindow(accept, SW_SHOW);
                        }
                        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                        let _ = SetForegroundWindow(hwnd);
                        if GetForegroundWindow() != hwnd {
                            return Err("foreground".into());
                        }
                        SHOWN.set(true);
                        activated = true;
                        if intro {
                            let _ = SetFocus(Some(accept));
                        } else if !input(|i| i.start()) {
                            break;
                        }
                    }
                    if GetForegroundWindow() != hwnd || IsIconic(hwnd).as_bool() {
                        break;
                    }
                    let dpi = GetDpiForWindow(hwnd) as f32 / 96.;
                    let css = |v: i32| v as f32 / dpi;
                    let _ = GetCursorPos(&mut mouse);
                    let _ = ScreenToClient(hwnd, &mut mouse);
                    let (x, y) = (mouse.x, mouse.y);
                    let _ = ShowWindow(
                        close,
                        if (x > w - px(132) && y < px(54)) || focus_handle() == close {
                            SW_SHOWNA
                        } else {
                            SW_HIDE
                        },
                    );
                    if intro {
                        continue;
                    }
                    let level = input(|i| i.meter());
                    let typing = input(|i| i.typing());
                    if !typing && !input(|i| i.listening()) {
                        // The device is still opening. Keep the sky dark and
                        // prevent edits until the selected device answers.
                        let _ = ShowWindow(edit, SW_HIDE);
                        let _ = SetFocus(Some(hwnd));
                        night = None;
                        continue;
                    }
                    if night != Some(typing) {
                        host.send(json!({"type":"glow.state","mode":if typing{"typing"}else{"voice"},"voiceBrightness":1,"keyboardBrightness":0.35,"reducedMotion":motion==0}))?;
                        let _ = SetWindowTextW(
                            mode,
                            &HSTRING::from(if typing { &copy.voice } else { &copy.typing }),
                        );
                        let _ = ShowWindow(edit, if typing { SW_SHOW } else { SW_HIDE });
                        let _ = SetFocus(Some(if typing { edit } else { hwnd }));
                        night = Some(typing);
                    }
                    let _ = ShowWindow(
                        mode,
                        if y > h - px(48) || focus_handle() == mode {
                            SW_SHOWNA
                        } else {
                            SW_HIDE
                        },
                    );
                    if let Some((text, link)) = input(|i| i.notice()) {
                        let _ = SetWindowTextW(notice, &HSTRING::from(text));
                        let _ = ShowWindow(notice, SW_SHOWNA);
                        let _ = ShowWindow(settings, if link { SW_SHOWNA } else { SW_HIDE });
                        deadline = Instant::now() + Duration::from_secs(6);
                        pill = Some(());
                    }
                    if pill.is_some() && (Instant::now() > deadline || EDITED.get()) {
                        pill = None;
                        let _ = ShowWindow(notice, SW_HIDE);
                        let _ = ShowWindow(settings, SW_HIDE);
                    }
                    if !typing {
                        host.send(json!({"type":"glow.voice","level":level,"onset":last_level<0.1&&level>=0.1}))?;
                        last_level = level;
                    } else {
                        let mut p = POINT::default();
                        let valid = GetCaretPos(&mut p).is_ok();
                        host.send(json!({"type":"glow.typing","event":if EDITED.replace(false){"key"}else{"move"},
                            "caret":{"x":css(p.x+edge),"y":css(p.y+edge),"valid":valid},
                            "zone":{"left":css(edge),"right":css(w-edge),"top":css(edge),"bottom":css(h-edge),"hasText":GetWindowTextLengthW(edit)>0}}))?;
                    }
                    host.send(json!({"type":"glow.pointer","x":css(x),"y":css(y),"active":x>=0&&x<w&&y>=0&&y<h,"isTouch":false}))?;
                    continue;
                }
                if activated {
                    if msg.message == WM_KEYDOWN && key == 122 {
                        let _ = ShowWindow(
                            hwnd,
                            if IsZoomed(hwnd).as_bool() {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            },
                        );
                        continue;
                    }
                    if intro
                        && ((msg.message == WAKE && key == ACCEPT)
                            || (msg.message == WM_KEYDOWN && key == 13))
                    {
                        let _ = ShowWindow(accept, SW_HIDE);
                        let _ = ShowWindow(guide, SW_HIDE);
                        intro = false;
                        if !input(|i| i.start()) {
                            break;
                        }
                        continue;
                    }
                    if msg.message == WAKE && key == CLOSE {
                        break;
                    }
                    if !intro {
                        if msg.message == WAKE && key == SETTINGS {
                            input(|i| i.settings());
                            break;
                        }
                        if msg.message == WM_KEYDOWN && key == 9 {
                            let next = if focus_handle() == mode {
                                close
                            } else if focus_handle() == close && input(|i| i.typing()) {
                                edit
                            } else {
                                mode
                            };
                            let _ = ShowWindow(next, SW_SHOWNA);
                            let _ = SetFocus(Some(next));
                            continue;
                        }
                        let typing = input(|i| i.typing());
                        let printable = (msg.message == WM_CHAR && key >= 32)
                            || msg.message == WM_IME_STARTCOMPOSITION
                            || (msg.message == WM_KEYDOWN && ctrl && key == 86);
                        let switch = if msg.message == WAKE && key == MODE {
                            Some(!typing)
                        } else if msg.message == WM_KEYDOWN
                            && GetKeyState(VK_CONTROL.0.into()) < 0
                            && GetKeyState(VK_SHIFT.0.into()) < 0
                            && key == 77
                        {
                            Some(false)
                        } else if msg.message == WM_LBUTTONDOWN && msg.hwnd == hwnd {
                            let x = msg.lParam.0 as i16 as i32;
                            let y = (msg.lParam.0 >> 16) as i16 as i32;
                            Some(
                                x >= edge
                                    && y >= edge
                                    && x < rect.right - edge
                                    && y < rect.bottom - edge,
                            )
                        } else if printable
                            && !typing
                            && ![close, mode, settings].contains(&msg.hwnd)
                        {
                            Some(true)
                        } else {
                            None
                        };
                        if let Some(target) = switch {
                            input(|i| i.switch(target));
                            if input(|i| i.typing()) {
                                let _ = ShowWindow(edit, SW_SHOW);
                                let _ = SetFocus(Some(edit));
                                if printable {
                                    msg.hwnd = edit;
                                } else {
                                    continue;
                                }
                            } else {
                                continue;
                            }
                        }
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            Ok(())
        })();
        end();
        if activated && !IsIconic(hwnd).as_bool() && !IsZoomed(hwnd).as_bool() {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() {
                input(|i| i.remember([r.left, r.top, r.right - r.left, r.bottom - r.top]));
            }
        }
        let _ = ShowWindow(hwnd, SW_HIDE);
        host.close(false);
        drop(_window);
        let _ = DeleteObject(font.into());
        result
    }
}

fn focus_handle() -> HWND {
    // SAFETY: reads this STA's current keyboard target.
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() }
}
