// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One private input window on its own STA. A disabled child contains the
//! scene. Native interactive controls (`WS_EX_LAYERED` at `LWA_ALPHA = 1`)
//! receive all keys, composition, clipboard, mouse hits, and UIA queries, while
//! click-through `WS_EX_TRANSPARENT` layered siblings present crisp Direct2D /
//! DirectWrite visuals and two-pass composited editor glyphs over the scene.

use super::glow_guide_draw::{self, to_color_f, DrawCtx};
pub use crate::glow_guide::GuideTileCopy;
use crate::glow_guide::{
    compute_guide_layout, guide_inner_and_tile_widths, next_guide_focus, GuideFocusTarget,
    GuideLayout, GuideMeasureInput, GuideMotionState, GuidePalette, RectF, CARD_RADIUS_DP,
    GUIDE_SCENES, TILE_COUNT, TILE_PAD_H_DP, TILE_RADIUS_DP,
};
pub use crate::glow_layout::InitialMode;
use crate::glow_layout::{
    self, caret_visible, close_hover_zone, composite_editor_pixels, edge_band, layout_close,
    layout_editor, layout_mode_pill, layout_pill, next_focus, scale_px, voice_payload,
    EditorAnchorState, EditorPalette, FocusTarget, PillState, RectI,
};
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
    Foundation::{
        COLORREF, D2DERR_RECREATE_TARGET, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, RECT, SIZE,
        WPARAM,
    },
    Graphics::{
        Direct2D::{
            Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F},
            D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1StrokeStyle,
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_NONE,
            D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
            D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
            D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
            D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
        },
        DirectWrite::{
            DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_WRAP,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::*,
    },
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        LibraryLoader::GetModuleHandleW,
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_LBUTTON, VK_SHIFT},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

macro_rules! v2 {
    ($x:expr, $y:expr) => {{
        let mut p = D2D1_ELLIPSE::default().point;
        p.X = $x;
        p.Y = $y;
        p
    }};
}

pub struct Copy {
    pub locale: &'static str,
    pub title: String,
    pub guide_title: String,
    pub guide_body: String,
    /// Read once with the body, so the words and the drawings agree.
    pub guide_mic_refused: bool,
    pub guide_tiles: [GuideTileCopy; TILE_COUNT],
    pub guide_footer_shortcuts: String,
    pub guide_footer: String,
    pub guide_pause_a11y: String,
    pub guide_play_a11y: String,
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
    fn prepare(&mut self) -> InitialMode;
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
}

thread_local! {
    static INPUT: RefCell<Option<Box<dyn Input>>> = const { RefCell::new(None) };
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static END: Cell<bool> = const { Cell::new(false) };
    static EDITED: Cell<bool> = const { Cell::new(false) };
    static EDIT_VISUAL_DIRTY: Cell<bool> = const { Cell::new(false) };
    static CARET_RESET: Cell<bool> = const { Cell::new(false) };
    static THEME_DIRTY: Cell<bool> = const { Cell::new(false) };
    /// `0` = normal, `1` = WM_PRINTCLIENT pass 1 (white on black),
    /// `2` = WM_PRINTCLIENT pass 2 (blue on green for lossless selection detection).
    static PRINT_MODE: Cell<u8> = const { Cell::new(0) };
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
const GUIDE_PAUSE: usize = 5;
const GUIDE_TILE_0: usize = 6;
const GUIDE_TILE_LAST: usize = GUIDE_TILE_0 + TILE_COUNT - 1;
const MAIN_TIMER: usize = 1;
const GUIDE_ANIM_TIMER: usize = 2;
const GUIDE_ANIM_INTERVAL_MS: u32 = 33;
const BM_SETCHECK: u32 = 0x00f1;
const BST_UNCHECKED: usize = 0;
const BST_CHECKED: usize = 1;
const WAKE: u32 = WM_APP + 1;
const EM_GETSEL: u32 = 0x00b0;
const EM_SETSEL: u32 = 0x00b1;
const EM_SETRECTNP: u32 = 0x00b4;
const EM_GETLINECOUNT: u32 = 0x00ba;
const EM_REPLACESEL: u32 = 0x00c2;
const EM_SETLIMITTEXT: u32 = 0x00c5;
const EM_UNDO: u32 = 0x00c7;
const EM_SETMARGINS: u32 = 0x00d3;
const EC_LEFTMARGIN: usize = 1;
const EC_RIGHTMARGIN: usize = 2;
const MK_LBUTTON_FLAG: usize = 0x0001;

const NIGHT_INK_RGB: [u8; 3] = [232, 248, 243]; // #E8F8F3
const NIGHT_CARET_RGB: [u8; 3] = [104, 246, 174]; // #68F6AE
const NIGHT_SEL_ALPHA: f32 = 0.28;

fn color_rgb(hex: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: alpha,
    }
}

fn colorref_rgb(c: u32) -> [u8; 3] {
    [
        (c & 0xff) as u8,
        ((c >> 8) & 0xff) as u8,
        ((c >> 16) & 0xff) as u8,
    ]
}

fn system_dark_theme() -> bool {
    let mut val: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: reads a DWORD registry value into stack storage.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS && val == 0
}

fn system_reduced_motion() -> bool {
    let mut motion = 1i32;
    // SAFETY: reads the OS client-area animation BOOL flag into stack storage.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut motion as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    motion == 0
}

// SAFETY: All windows and their callbacks live on this STA thread. No pointer
// to an editor string, input, or callback object is handed to the webview.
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
    let visual_only = matches!(
        msg,
        WM_KEYDOWN
            | WM_KEYUP
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_LBUTTONDBLCLK
            | WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_VSCROLL
            | WM_MOUSEWHEEL
            | EM_SETSEL
    ) || (msg == WM_MOUSEMOVE && (w.0 & MK_LBUTTON_FLAG) != 0);

    thread_local! { static NESTED: Cell<bool> = const { Cell::new(false) }; }
    if !change || NESTED.get() {
        let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };
        if visual_only {
            EDIT_VISUAL_DIRTY.set(true);
            CARET_RESET.set(true);
        }
        return result;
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
        EDIT_VISUAL_DIRTY.set(true);
        CARET_RESET.set(true);
    }
    result
}

/// Click-through layered visual child window proc.
unsafe extern "system" fn layer_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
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
            WM_DISPLAYCHANGE if SHOWN.get() => end(),
            WM_SETTINGCHANGE => THEME_DIRTY.set(true),
            WM_COMMAND
                if matches!(
                    w.0,
                    ACCEPT | CLOSE | MODE | SETTINGS | GUIDE_PAUSE | GUIDE_TILE_0..=GUIDE_TILE_LAST
                ) =>
            {
                let _ = PostMessageW(Some(hwnd), WAKE, w, LPARAM(0));
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w.0 as _);
                let (bg, fg) = match PRINT_MODE.get() {
                    2 => (COLORREF(0x00ff00), COLORREF(0xff0000)), // bg=green, fg=blue (0xBBGGRR)
                    _ => (COLORREF(0x000000), COLORREF(0xffffff)), // bg=black, fg=white
                };
                let _ = SetTextColor(dc, fg);
                let _ = SetBkColor(dc, bg);
                let _ = SetDCBrushColor(dc, bg);
                return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
            }
            _ => (),
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

/// Top-down 32-bit BGRA DIB section bound to a memory DC for `UpdateLayeredWindow`
/// and `WM_PRINTCLIENT` captures.
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        let width = width.max(1);
        let height = height.max(1);
        // SAFETY: allocates a top-down 32-bit DIB section owned by `Self`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err("dib_dc".into());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut ptr, None, 0) {
                Ok(b) if !b.is_invalid() && !ptr.is_null() => b,
                _ => {
                    let _ = DeleteDC(dc);
                    return Err("dib_alloc".into());
                }
            };
            let old = SelectObject(dc, bmp.into());
            let mut dib = Self {
                dc,
                bmp,
                old,
                bits: ptr.cast(),
                width,
                height,
            };
            dib.clear_rgba(0, 0, 0, 0);
            Ok(dib)
        }
    }

    fn byte_len(&self) -> usize {
        (self.width as usize) * (self.height as usize) * 4
    }

    fn pixels(&self) -> &[u8] {
        // SAFETY: `bits` points to `width * height * 4` valid bytes for `self`'s lifetime.
        unsafe { std::slice::from_raw_parts(self.bits, self.byte_len()) }
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        // SAFETY: exclusive borrow of `self` guarantees unique access to `bits`.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.byte_len()) }
    }

    fn clear_rgba(&mut self, r: u8, g: u8, b: u8, a: u8) {
        for px in self.pixels_mut().chunks_exact_mut(4) {
            px[0] = b;
            px[1] = g;
            px[2] = r;
            px[3] = a;
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: restores the original bitmap before deleting owned GDI objects.
        unsafe {
            let _ = SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Reusable Direct2D + DirectWrite graphics context on the STA thread.
struct D2d {
    locale: &'static str,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    round_stroke: ID2D1StrokeStyle,
    round_join_stroke: ID2D1StrokeStyle,
}

impl D2d {
    fn new(locale: &'static str) -> Result<Self, String> {
        // SAFETY: STA COM apartment is already initialized by caller.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|_| "d2d_factory")?;
            let dwrite: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(|_| "dwrite_factory")?;
            let rt = Self::create_target(&factory)?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let round_stroke = factory
                .CreateStrokeStyle(&stroke_props, None)
                .map_err(|_| "d2d_stroke")?;
            let join_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let round_join_stroke = factory
                .CreateStrokeStyle(&join_props, None)
                .map_err(|_| "d2d_stroke")?;
            Ok(Self {
                locale,
                factory,
                dwrite,
                rt,
                round_stroke,
                round_join_stroke,
            })
        }
    }

    fn create_target(factory: &ID2D1Factory) -> Result<ID2D1DCRenderTarget, String> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        unsafe {
            factory
                .CreateDCRenderTarget(&props)
                .map_err(|_| "d2d_rt".into())
        }
    }

    fn text_format(
        &self,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        center: bool,
    ) -> Result<IDWriteTextFormat, String> {
        self.text_format_aligned(size, weight, center, center)
    }

    fn text_format_aligned(
        &self,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        center_h: bool,
        center_v: bool,
    ) -> Result<IDWriteTextFormat, String> {
        unsafe {
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size.max(8.0),
                    match self.locale {
                        "ja" => w!("ja"),
                        "ko" => w!("ko"),
                        _ => w!(""),
                    },
                )
                .map_err(|_| "dwrite_format")?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)
                .map_err(|_| "dwrite_wrap")?;
            fmt.SetTextAlignment(if center_h {
                DWRITE_TEXT_ALIGNMENT_CENTER
            } else {
                DWRITE_TEXT_ALIGNMENT_LEADING
            })
            .map_err(|_| "dwrite_align")?;
            fmt.SetParagraphAlignment(if center_v {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            })
            .map_err(|_| "dwrite_palign")?;
            Ok(fmt)
        }
    }

    fn text_layout(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        max_w: f32,
        max_h: f32,
    ) -> Result<(IDWriteTextLayout, DWRITE_TEXT_METRICS), String> {
        let wide = glow_layout::display_text(text, self.locale);
        unsafe {
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, fmt, max_w.max(1.0), max_h.max(1.0))
                .map_err(|_| "dwrite_layout")?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout
                .GetMetrics(&mut metrics)
                .map_err(|_| "dwrite_metrics")?;
            Ok((layout, metrics))
        }
    }

    /// Render onto `dib` and present onto layered child `hwnd` at `rect`
    /// without altering sibling z-order. Fails closed if `D2DERR_RECREATE_TARGET`
    /// recovery or `UpdateLayeredWindow` fails.
    fn render_and_present(
        &mut self,
        hwnd: HWND,
        rect: RectI,
        mut draw: impl FnMut(&ID2D1DCRenderTarget, &ID2D1StrokeStyle) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut scratch = None;
        self.render_and_present_cached(&mut scratch, hwnd, rect, |ctx| draw(ctx.rt, ctx.round_cap))
    }

    /// Render onto a reusable DIB (reallocating only when dimensions change;
    /// `rt.Clear` resets pixels to transparent without a redundant CPU pass)
    /// and present onto layered child `hwnd` at `rect` preserving z-order.
    fn render_and_present_cached(
        &mut self,
        cache: &mut Option<Dib>,
        hwnd: HWND,
        rect: RectI,
        mut draw: impl FnMut(&DrawCtx<'_>) -> Result<(), String>,
    ) -> Result<(), String> {
        let w = rect.width().max(1);
        let h = rect.height().max(1);
        let needs_alloc = cache.as_ref().is_none_or(|d| d.width != w || d.height != h);
        if needs_alloc {
            *cache = Some(Dib::new(w, h)?);
        }
        let dib = cache.as_ref().unwrap();
        let bounds = RECT {
            left: 0,
            top: 0,
            right: dib.width,
            bottom: dib.height,
        };
        for attempt in 0..2 {
            unsafe {
                self.rt.BindDC(dib.dc, &bounds).map_err(|_| "d2d_bind")?;
                self.rt.BeginDraw();
                self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                self.rt
                    .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                let clear = D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                };
                self.rt.Clear(Some(&clear));
                let ctx = DrawCtx {
                    factory: &self.factory,
                    dwrite: &self.dwrite,
                    rt: &self.rt,
                    round_cap: &self.round_stroke,
                    round_join: &self.round_join_stroke,
                };
                let draw_res = draw(&ctx);
                let end_res = self.rt.EndDraw(None, None);
                draw_res?;
                match end_res {
                    Ok(()) => break,
                    Err(e) if e.code() == D2DERR_RECREATE_TARGET && attempt == 0 => {
                        self.rt = Self::create_target(&self.factory)?;
                    }
                    Err(_) => return Err("d2d_end".into()),
                }
            }
        }
        present_layered(hwnd, rect, dib.dc)
    }
}

/// Position a layered child preserving sibling z-order and present its
/// premultiplied BGRA DIB via `UpdateLayeredWindow`.
fn present_layered(hwnd: HWND, rect: RectI, src_dc: HDC) -> Result<(), String> {
    let w = rect.width().max(1);
    let h = rect.height().max(1);
    // SAFETY: `hwnd` and `src_dc` live on this STA; `pptDst = None` updates
    // bitmap+size at the child's `SetWindowPos` parent-client coordinates.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            rect.left,
            rect.top,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|_| "layer_pos")?;
        let size = SIZE { cx: w, cy: h };
        let src_pt = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            None,
            None,
            Some(&size),
            Some(src_dc),
            Some(&src_pt),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
        .map_err(|_| "ulw")?;
    }
    Ok(())
}

fn place_preserve_z(hwnd: HWND, rect: RectI) {
    // SAFETY: repositions a child on this STA without disturbing sibling z-order.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GuideVisualKey {
    dark: bool,
    reduced_motion: bool,
    active_idx: usize,
    user_paused: bool,
    hovered_tile: Option<usize>,
    focused_tile: Option<usize>,
    pause_hovered: bool,
    pause_focused: bool,
    cta_hovered: bool,
    cta_pressed: bool,
    cta_focused: bool,
    scroll_y: i32,
}

struct GuideControls {
    visual: HWND,
    pause_btn: HWND,
    tile_btns: [HWND; TILE_COUNT],
    accept_btn: HWND,
}

struct GuideDraw<'a> {
    window_w: i32,
    window_h: i32,
    scale: f32,
    copy: &'a Copy,
    motion: &'a GuideMotionState,
    dark_theme: bool,
    hovered_tile: Option<usize>,
    focused_tile: Option<usize>,
    pause_hovered: bool,
    pause_focused: bool,
    cta_hovered: bool,
    cta_pressed: bool,
    cta_focused: bool,
    scroll_y: i32,
}

fn shift_rect_f(r: RectF, ox: f32, oy: f32) -> RectF {
    RectF {
        left: r.left + ox,
        top: r.top + oy,
        right: r.right + ox,
        bottom: r.bottom + oy,
    }
}

fn render_guide(
    d2d: &mut D2d,
    dib_cache: &mut Option<Dib>,
    ctrls: &GuideControls,
    spec: GuideDraw<'_>,
) -> Result<GuideLayout, String> {
    let GuideDraw {
        window_w,
        window_h,
        scale,
        copy,
        motion,
        dark_theme,
        hovered_tile,
        mut focused_tile,
        pause_hovered,
        mut pause_focused,
        cta_hovered,
        cta_pressed,
        mut cta_focused,
        scroll_y,
    } = spec;
    let s = scale.max(0.5);
    let shadow_margin = scale_px(16, s);
    let (inner_w, tile_w, title_max_w) = guide_inner_and_tile_widths(window_w, s);
    let tile_text_w = (tile_w - 2.0 * TILE_PAD_H_DP * s).max(40.0);

    let title_fmt = d2d.text_format_aligned(20.0 * s, DWRITE_FONT_WEIGHT_BOLD, false, false)?;
    let lead_fmt = d2d.text_format_aligned(13.5 * s, DWRITE_FONT_WEIGHT_NORMAL, false, false)?;
    let t_title_fmt =
        d2d.text_format_aligned(13.0 * s, DWRITE_FONT_WEIGHT_SEMI_BOLD, true, false)?;
    let t_cap_fmt = d2d.text_format_aligned(12.0 * s, DWRITE_FONT_WEIGHT_NORMAL, true, false)?;
    let foot_fmt = d2d.text_format_aligned(12.0 * s, DWRITE_FONT_WEIGHT_NORMAL, false, false)?;
    let cta_fmt = d2d.text_format(15.5 * s, DWRITE_FONT_WEIGHT_SEMI_BOLD, true)?;

    let (title_l, title_m) = d2d.text_layout(&copy.guide_title, &title_fmt, title_max_w, 200.0)?;
    let (lead_l, lead_m) = d2d.text_layout(&copy.guide_body, &lead_fmt, inner_w, 400.0)?;
    let mut tile_title_layouts = Vec::with_capacity(TILE_COUNT);
    let mut tile_cap_layouts = Vec::with_capacity(TILE_COUNT);
    let mut tile_title_h = [0.0f32; TILE_COUNT];
    let mut tile_caption_h = [0.0f32; TILE_COUNT];
    for i in 0..TILE_COUNT {
        let (tl, tm) =
            d2d.text_layout(&copy.guide_tiles[i].title, &t_title_fmt, tile_text_w, 120.0)?;
        let (cl, cm) =
            d2d.text_layout(&copy.guide_tiles[i].caption, &t_cap_fmt, tile_text_w, 160.0)?;
        tile_title_h[i] = tm.height;
        tile_caption_h[i] = cm.height;
        tile_title_layouts.push(tl);
        tile_cap_layouts.push(cl);
    }
    let (foot1_l, foot1_m) =
        d2d.text_layout(&copy.guide_footer_shortcuts, &foot_fmt, inner_w, 200.0)?;
    let (foot2_l, foot2_m) = d2d.text_layout(&copy.guide_footer, &foot_fmt, inner_w, 200.0)?;
    let (_, cta_m) = d2d.text_layout(&copy.accept, &cta_fmt, inner_w, 80.0)?;

    let layout = compute_guide_layout(GuideMeasureInput {
        window_w,
        window_h,
        scale: s,
        title_h: title_m.height,
        lead_h: lead_m.height,
        tile_title_h,
        tile_caption_h,
        footer1_h: foot1_m.height,
        footer2_h: foot2_m.height,
        cta_text_w: cta_m.widthIncludingTrailingWhitespace,
        scroll_y,
    });

    let surface_rect = RectI::from_xywh(
        layout.card_rect.left - shadow_margin,
        layout.card_rect.top - shadow_margin,
        layout.card_rect.width() + 2 * shadow_margin,
        layout.card_rect.height() + 2 * shadow_margin,
    );
    let ox = shadow_margin as f32;
    let oy = shadow_margin as f32;
    let cw = layout.card_rect.width() as f32;
    let ch = layout.card_rect.height() as f32;
    let (cta_l, _) = d2d.text_layout(
        &copy.accept,
        &cta_fmt,
        layout.cta_f.width(),
        layout.cta_f.height(),
    )?;

    // Position ghost buttons preserving sibling z-order and scroll viewport clip.
    place_preserve_z(ctrls.accept_btn, layout.cta_hit_client);
    // SAFETY: `pause_btn` and `tile_btns` are STA child windows of `hwnd`.
    unsafe {
        if motion.reduced_motion() {
            if focus_handle() == ctrls.pause_btn {
                let _ = SetFocus(Some(ctrls.accept_btn));
                pause_focused = false;
                cta_focused = true;
            }
            let _ = ShowWindow(ctrls.pause_btn, SW_HIDE);
        } else {
            place_preserve_z(ctrls.pause_btn, layout.pause_hit_client);
            let _ = ShowWindow(ctrls.pause_btn, SW_SHOWNA);
        }
        for i in 0..TILE_COUNT {
            let hit = layout.tile_hits_client[i];
            if hit.width() > 0 && hit.height() > 0 {
                place_preserve_z(ctrls.tile_btns[i], hit);
                let _ = ShowWindow(ctrls.tile_btns[i], SW_SHOWNA);
            } else {
                if focus_handle() == ctrls.tile_btns[i] {
                    let _ = SetFocus(Some(ctrls.accept_btn));
                    if focused_tile == Some(i) {
                        focused_tile = None;
                    }
                    cta_focused = true;
                }
                let _ = ShowWindow(ctrls.tile_btns[i], SW_HIDE);
            }
        }
    }

    let pal = GuidePalette::for_theme(dark_theme);
    let radius = CARD_RADIUS_DP * s;
    let tile_radius = TILE_RADIUS_DP * s;

    d2d.render_and_present_cached(dib_cache, ctrls.visual, surface_rect, |ctx| unsafe {
        let rt = ctx.rt;
        // Soft multi-ring outer elevation shadow matching the settings replay dialog.
        for ring in (1..=4).rev() {
            let expand = ring as f32 * 2.5 * s;
            let drop_y = ring as f32 * 1.4 * s;
            let s_brush = rt
                .CreateSolidColorBrush(&color_rgb(0x000000, pal.shadow_alpha), None)
                .map_err(|_| "d2d_brush")?;
            let sr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: ox - expand,
                    top: oy - expand * 0.5 + drop_y,
                    right: ox + cw + expand,
                    bottom: oy + ch + expand + drop_y,
                },
                radiusX: radius + expand * 0.5,
                radiusY: radius + expand * 0.5,
            };
            rt.FillRoundedRectangle(&sr, &s_brush);
        }

        let card_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.bg), None)
            .map_err(|_| "d2d_brush")?;
        let border_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.line_2), None)
            .map_err(|_| "d2d_brush")?;
        let ink_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.ink), None)
            .map_err(|_| "d2d_brush")?;
        let soft_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.soft), None)
            .map_err(|_| "d2d_brush")?;
        let faint_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.faint), None)
            .map_err(|_| "d2d_brush")?;
        let stage_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.stage), None)
            .map_err(|_| "d2d_brush")?;
        let line_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.line), None)
            .map_err(|_| "d2d_brush")?;
        let accent_line_brush = rt
            .CreateSolidColorBrush(&to_color_f(pal.accent_line), None)
            .map_err(|_| "d2d_brush")?;

        let card = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: ox + 0.5,
                top: oy + 0.5,
                right: ox + cw - 0.5,
                bottom: oy + ch - 0.5,
            },
            radiusX: radius,
            radiusY: radius,
        };
        rt.FillRoundedRectangle(&card, &card_brush);
        rt.DrawRoundedRectangle(&card, &border_brush, 1.0, None);

        // Header row (pinned): title + trailing pause/play toggle.
        rt.DrawTextLayout(
            v2!(ox + layout.inner_x, oy + layout.title_y),
            &title_l,
            &ink_brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
        );
        if !motion.reduced_motion() {
            let disc = shift_rect_f(layout.pause_disc_f, ox, oy);
            let ell = D2D1_ELLIPSE {
                point: v2!(
                    (disc.left + disc.right) * 0.5,
                    (disc.top + disc.bottom) * 0.5
                ),
                radiusX: disc.width() * 0.5,
                radiusY: disc.height() * 0.5,
            };
            rt.FillEllipse(&ell, &stage_brush);
            let disc_border = if pause_hovered || pause_focused {
                &accent_line_brush
            } else {
                &border_brush
            };
            rt.DrawEllipse(&ell, disc_border, 1.0 * s, None);
            let glyph_col = if pause_hovered { pal.ink } else { pal.soft };
            glow_guide_draw::draw_pause_glyph(
                ctx.factory,
                rt,
                disc,
                motion.user_paused(),
                glyph_col,
            )?;
            if pause_focused {
                let mut ring = ell;
                ring.radiusX += 3.0 * s;
                ring.radiusY += 3.0 * s;
                rt.DrawEllipse(&ring, &accent_line_brush, 2.0 * s, None);
            }
        }

        // Scrollable middle body (lead + 2x2 tile grid + stacked footer lines).
        let clipped = layout.max_scroll > 0;
        if clipped {
            let clip = D2D_RECT_F {
                left: ox + layout.body_clip_f.left,
                top: oy + layout.body_clip_f.top,
                right: ox + layout.body_clip_f.right,
                bottom: oy + layout.body_clip_f.bottom,
            };
            rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        let body_res = (|| -> Result<(), String> {
            rt.DrawTextLayout(
                v2!(ox + layout.inner_x, oy + layout.lead_y),
                &lead_l,
                &soft_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            for i in 0..TILE_COUNT {
                let tg = layout.tiles[i];
                let tb = shift_rect_f(tg.box_f, ox, oy);
                if clipped
                    && (tb.bottom < oy + layout.body_clip_f.top
                        || tb.top > oy + layout.body_clip_f.bottom)
                {
                    continue;
                }
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: tb.left,
                        top: tb.top,
                        right: tb.right,
                        bottom: tb.bottom,
                    },
                    radiusX: tile_radius,
                    radiusY: tile_radius,
                };
                rt.FillRoundedRectangle(&rr, &stage_brush);
                let active_or_hover = motion.is_tile_active(i) || hovered_tile == Some(i);
                rt.DrawRoundedRectangle(
                    &rr,
                    if active_or_hover {
                        &accent_line_brush
                    } else {
                        &line_brush
                    },
                    1.5 * s,
                    None,
                );
                let stage = shift_rect_f(tg.stage_f, ox, oy);
                glow_guide_draw::draw_scene(
                    ctx,
                    GUIDE_SCENES[i],
                    stage,
                    motion.normalized_t(i),
                    motion.tile_is_static(i),
                    copy.guide_mic_refused,
                    &pal,
                )?;
                let tx = tb.left + TILE_PAD_H_DP * s;
                rt.DrawTextLayout(
                    v2!(tx, oy + tg.title_y),
                    &tile_title_layouts[i],
                    &ink_brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                rt.DrawTextLayout(
                    v2!(tx, oy + tg.caption_y),
                    &tile_cap_layouts[i],
                    &soft_brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                if focused_tile == Some(i) {
                    let gap = 2.0 * s;
                    let focus_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: tb.left - gap,
                            top: tb.top - gap,
                            right: tb.right + gap,
                            bottom: tb.bottom + gap,
                        },
                        radiusX: tile_radius + gap,
                        radiusY: tile_radius + gap,
                    };
                    rt.DrawRoundedRectangle(&focus_rr, &accent_line_brush, 2.0 * s, None);
                }
            }
            rt.DrawTextLayout(
                v2!(ox + layout.inner_x, oy + layout.footer1_y),
                &foot1_l,
                &faint_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            rt.DrawTextLayout(
                v2!(ox + layout.inner_x, oy + layout.footer2_y),
                &foot2_l,
                &faint_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            Ok(())
        })();
        if clipped {
            rt.PopAxisAlignedClip();
        }
        body_res?;

        // Primary CTA (pinned).
        let cta = shift_rect_f(layout.cta_f, ox, oy);
        let cta_col = if cta_hovered || cta_pressed {
            pal.accent_hover
        } else {
            pal.accent
        };
        let cta_brush = rt
            .CreateSolidColorBrush(&to_color_f(cta_col), None)
            .map_err(|_| "d2d_brush")?;
        let cta_ink = rt
            .CreateSolidColorBrush(&to_color_f(pal.cta_ink), None)
            .map_err(|_| "d2d_brush")?;
        let cta_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: cta.left,
                top: cta.top,
                right: cta.right,
                bottom: cta.bottom,
            },
            radiusX: cta.height() * 0.5,
            radiusY: cta.height() * 0.5,
        };
        rt.FillRoundedRectangle(&cta_rr, &cta_brush);
        rt.DrawTextLayout(
            v2!(cta.left, cta.top),
            &cta_l,
            &cta_ink,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
        );
        if cta_focused {
            let ring_gap = 2.0 * s;
            let focus_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cta.left - ring_gap,
                    top: cta.top - ring_gap,
                    right: cta.right + ring_gap,
                    bottom: cta.bottom + ring_gap,
                },
                radiusX: cta.height() * 0.5 + ring_gap,
                radiusY: cta.height() * 0.5 + ring_gap,
            };
            rt.DrawRoundedRectangle(&focus_rr, &accent_line_brush, 2.0 * s, None);
        }
        Ok(())
    })?;
    Ok(layout)
}

struct PillDraw<'a> {
    window_w: i32,
    scale: f32,
    message: &'a str,
    link_label: Option<&'a str>,
    link_hovered: bool,
    link_focused: bool,
}

fn render_pill(
    d2d: &mut D2d,
    pill_visual: HWND,
    settings_btn: HWND,
    spec: PillDraw<'_>,
) -> Result<Option<RectI>, String> {
    let PillDraw {
        window_w,
        scale,
        message,
        link_label,
        link_hovered,
        link_focused,
    } = spec;
    let pad_x = 18.0 * scale;
    let pad_y = 9.0 * scale;
    let gap = 12.0 * scale;
    let link_pad_x = 8.0 * scale;
    let link_pad_y = 3.0 * scale;
    let side_reserve = scale_px(56 + 12, scale);
    let max_pill_w = ((window_w - 2 * side_reserve).max(scale_px(160, scale))) as f32;

    let msg_fmt = d2d.text_format(13.5 * scale, DWRITE_FONT_WEIGHT_NORMAL, false)?;
    let link_fmt = d2d.text_format(13.5 * scale, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?;

    let link_measured = if let Some(lbl) = link_label {
        let (l, m) = d2d.text_layout(lbl, &link_fmt, max_pill_w, 80.0)?;
        Some((l, m))
    } else {
        None
    };

    let link_box_w = link_measured
        .as_ref()
        .map(|(_, m)| m.widthIncludingTrailingWhitespace + 2.0 * link_pad_x)
        .unwrap_or(0.0);
    let msg_max_w = (max_pill_w
        - 2.0 * pad_x
        - if link_measured.is_some() {
            gap + link_box_w
        } else {
            0.0
        })
    .max(80.0);
    let (msg_l, msg_m) = d2d.text_layout(message, &msg_fmt, msg_max_w, 120.0)?;

    let content_w = (2.0 * pad_x
        + msg_m.widthIncludingTrailingWhitespace
        + if link_measured.is_some() {
            gap + link_box_w
        } else {
            0.0
        })
    .ceil() as i32;
    let link_h = link_measured
        .as_ref()
        .map(|(_, m)| m.height + 2.0 * link_pad_y)
        .unwrap_or(0.0);
    let content_h = (2.0 * pad_y + msg_m.height.max(link_h)).ceil() as i32;

    let pill_rect = layout_pill(window_w, scale, content_w, content_h);
    let pw = pill_rect.width() as f32;
    let ph = pill_rect.height() as f32;
    let radius = (16.0 * scale).min(ph * 0.5);

    let msg_x = pad_x;
    let msg_y = (ph - msg_m.height) * 0.5;
    let mut settings_rect = None;
    let link_geom = if let Some((_, ref lm)) = link_measured {
        let bx =
            (msg_x + msg_m.widthIncludingTrailingWhitespace + gap).min(pw - pad_x - link_box_w);
        let bh = lm.height + 2.0 * link_pad_y;
        let by = (ph - bh) * 0.5;
        let sr = RectI::from_xywh(
            pill_rect.left + bx.round() as i32,
            pill_rect.top + by.round() as i32,
            link_box_w.round() as i32,
            bh.round() as i32,
        );
        place_preserve_z(settings_btn, sr);
        settings_rect = Some(sr);
        Some((bx, by, link_box_w, bh, lm.height))
    } else {
        None
    };

    d2d.render_and_present(pill_visual, pill_rect, |rt, _| unsafe {
        let bg = rt
            .CreateSolidColorBrush(&color_rgb(0x1e1916, 0.96), None)
            .map_err(|_| "d2d_brush")?;
        let border = rt
            .CreateSolidColorBrush(&color_rgb(0x484038, 1.0), None)
            .map_err(|_| "d2d_brush")?;
        let ink = rt
            .CreateSolidColorBrush(&color_rgb(0xfcf3e4, 1.0), None)
            .map_err(|_| "d2d_brush")?;

        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 0.5,
                top: 0.5,
                right: pw - 0.5,
                bottom: ph - 0.5,
            },
            radiusX: radius,
            radiusY: radius,
        };
        rt.FillRoundedRectangle(&rr, &bg);
        rt.DrawRoundedRectangle(&rr, &border, 1.0, None);
        rt.DrawTextLayout(v2!(msg_x, msg_y), &msg_l, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);

        if let (Some((ref ll, _)), Some((bx, by, bw, bh, lh))) = (&link_measured, link_geom) {
            let link_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: bx,
                    top: by,
                    right: bx + bw,
                    bottom: by + bh,
                },
                radiusX: 8.0 * scale,
                radiusY: 8.0 * scale,
            };
            if link_hovered || link_focused {
                let hover_bg = rt
                    .CreateSolidColorBrush(&color_rgb(0xf2a451, 0.16), None)
                    .map_err(|_| "d2d_brush")?;
                rt.FillRoundedRectangle(&link_rr, &hover_bg);
            }
            let link_ink = rt
                .CreateSolidColorBrush(&color_rgb(0xf2a451, 1.0), None)
                .map_err(|_| "d2d_brush")?;
            rt.DrawTextLayout(
                v2!(bx + link_pad_x, by + (bh - lh) * 0.5),
                ll,
                &link_ink,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            if link_focused {
                rt.DrawRoundedRectangle(&link_rr, &link_ink, 1.75 * scale, None);
            }
        }
        Ok(())
    })?;

    Ok(settings_rect)
}

fn render_close(
    d2d: &mut D2d,
    close_visual: HWND,
    rect: RectI,
    scale: f32,
    dark: bool,
    hovered: bool,
    focused: bool,
) -> Result<(), String> {
    let d = rect.width() as f32;
    let r = d * 0.5;
    let fill_hex = match (dark, hovered) {
        (true, false) => 0x181e2a,
        (true, true) => 0x242c3c,
        (false, false) => 0xfefcf7,
        (false, true) => 0xf5efe2,
    };
    let border_hex = if dark { 0xfcf3e4 } else { 0xe2d7bf };
    let border_alpha = if dark { 0.16 } else { 1.0 };
    let glyph_hex = if dark { 0xfcf3e4 } else { 0x1a1a1a };
    let focus_hex = if dark { 0xf2a451 } else { 0xb06a1a };

    d2d.render_and_present(close_visual, rect, |rt, round_stroke| unsafe {
        let fill = rt
            .CreateSolidColorBrush(&color_rgb(fill_hex, 0.96), None)
            .map_err(|_| "d2d_brush")?;
        let border = rt
            .CreateSolidColorBrush(&color_rgb(border_hex, border_alpha), None)
            .map_err(|_| "d2d_brush")?;
        let glyph = rt
            .CreateSolidColorBrush(&color_rgb(glyph_hex, 1.0), None)
            .map_err(|_| "d2d_brush")?;

        let mut circle = D2D1_ELLIPSE::default();
        circle.point = v2!(r, r);
        circle.radiusX = r - 0.75;
        circle.radiusY = r - 0.75;
        rt.FillEllipse(&circle, &fill);
        rt.DrawEllipse(&circle, &border, 1.0, None);

        let arm = 5.5 * scale;
        let stroke = 1.75 * scale;
        rt.DrawLine(
            v2!(r - arm, r - arm),
            v2!(r + arm, r + arm),
            &glyph,
            stroke,
            round_stroke,
        );
        rt.DrawLine(
            v2!(r + arm, r - arm),
            v2!(r - arm, r + arm),
            &glyph,
            stroke,
            round_stroke,
        );

        if focused {
            let focus = rt
                .CreateSolidColorBrush(&color_rgb(focus_hex, 1.0), None)
                .map_err(|_| "d2d_brush")?;
            let mut ring = D2D1_ELLIPSE::default();
            ring.point = v2!(r, r);
            ring.radiusX = r - 2.25 * scale;
            ring.radiusY = r - 2.25 * scale;
            rt.DrawEllipse(&ring, &focus, 2.0 * scale, None);
        }
        Ok(())
    })
}

struct ModeDraw<'a> {
    window_w: i32,
    window_h: i32,
    scale: f32,
    text: &'a str,
    dark: bool,
}

fn render_mode(
    d2d: &mut D2d,
    mode_visual: HWND,
    mode_btn: HWND,
    spec: ModeDraw<'_>,
) -> Result<RectI, String> {
    let ModeDraw {
        window_w,
        window_h,
        scale,
        text,
        dark,
    } = spec;
    let fmt = d2d.text_format(13.0 * scale, DWRITE_FONT_WEIGHT_SEMI_BOLD, true)?;
    let (_, m) = d2d.text_layout(text, &fmt, (window_w as f32).max(160.0), 80.0)?;
    let content_w = (m.widthIncludingTrailingWhitespace + 32.0 * scale).ceil() as i32;
    let rect = layout_mode_pill(window_w, window_h, scale, content_w);
    place_preserve_z(mode_btn, rect);

    let pw = rect.width() as f32;
    let ph = rect.height() as f32;
    let (layout, _) = d2d.text_layout(text, &fmt, pw, ph)?;
    let (bg_hex, border_hex, ink_hex, focus_hex) = if dark {
        (0x1e1916, 0x484038, 0xfcf3e4, 0xf2a451)
    } else {
        (0xfefcf8, 0xe2d7bf, 0x1a1a1a, 0xb06a1a)
    };

    d2d.render_and_present(mode_visual, rect, |rt, _| unsafe {
        let bg = rt
            .CreateSolidColorBrush(&color_rgb(bg_hex, 0.96), None)
            .map_err(|_| "d2d_brush")?;
        let border = rt
            .CreateSolidColorBrush(&color_rgb(border_hex, 1.0), None)
            .map_err(|_| "d2d_brush")?;
        let ink = rt
            .CreateSolidColorBrush(&color_rgb(ink_hex, 1.0), None)
            .map_err(|_| "d2d_brush")?;
        let focus = rt
            .CreateSolidColorBrush(&color_rgb(focus_hex, 1.0), None)
            .map_err(|_| "d2d_brush")?;

        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 1.5 * scale,
                top: 1.5 * scale,
                right: pw - 1.5 * scale,
                bottom: ph - 1.5 * scale,
            },
            radiusX: ph * 0.5,
            radiusY: ph * 0.5,
        };
        rt.FillRoundedRectangle(&rr, &bg);
        rt.DrawRoundedRectangle(&rr, &border, 1.0, None);
        rt.DrawRoundedRectangle(&rr, &focus, 2.0 * scale, None);
        rt.DrawTextLayout(v2!(0.0, 0.0), &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(())
    })?;
    Ok(rect)
}

fn edit_selection(edit: HWND) -> (u32, u32) {
    let mut start: u32 = 0;
    let mut end: u32 = 0;
    // SAFETY: `EM_GETSEL` writes two `u32` selection offsets on this STA.
    unsafe {
        let _ = SendMessageW(
            edit,
            EM_GETSEL,
            Some(WPARAM((&mut start as *mut u32) as usize)),
            Some(LPARAM((&mut end as *mut u32) as isize)),
        );
    }
    (start, end)
}

struct EditorView {
    window_w: i32,
    window_h: i32,
    scale: f32,
    anchor: glow_layout::EditorAnchor,
}

fn sync_editor_layout(
    edit: HWND,
    label: HWND,
    edit_font: HFONT,
    view: EditorView,
    current_rect: RectI,
) -> (RectI, i32, bool) {
    let EditorView {
        window_w,
        window_h,
        scale,
        anchor,
    } = view;
    // SAFETY: reads `edit` text and measures with the exact GDI `edit_font`.
    unsafe {
        let len = GetWindowTextLengthW(edit) as usize;
        let has_text = len > 0;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, edit_font.into());
        let mut tm = TEXTMETRICW::default();
        let line_h = if GetTextMetricsW(dc, &mut tm).as_bool() && tm.tmHeight > 0 {
            tm.tmHeight + tm.tmExternalLeading
        } else {
            scale_px(36, scale)
        };

        let (measured_w, calc_h) = if has_text {
            let mut buf = vec![0u16; len + 1];
            let got = GetWindowTextW(edit, &mut buf) as usize;
            buf.truncate(got);

            let edge = edge_band(window_w, window_h, scale);
            let inset = (edge + scale_px(8, scale))
                .min((window_w / 4).max(0))
                .min((window_h / 4).max(0));
            let avail_w = (window_w - 2 * inset).max(scale_px(56, scale));
            let max_w = avail_w.min(scale_px(540, scale));
            let pad_x = scale_px(16, scale);
            let max_inner_w = (max_w - 2 * pad_x).max(scale_px(24, scale));

            let mut calc = RECT {
                left: 0,
                top: 0,
                right: max_inner_w,
                bottom: 0,
            };
            let _ = DrawTextW(
                dc,
                &mut buf,
                &mut calc,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL,
            );
            let trailing_nl = buf.ends_with(&[b'\n' as u16]) || buf.ends_with(&[b'\r' as u16]);
            let ch = (calc.bottom - calc.top) + if trailing_nl { line_h } else { 0 };
            let mw = (calc.right - calc.left).min(max_inner_w);
            (mw, ch.max(line_h))
        } else {
            (0, line_h)
        };

        let _ = SelectObject(dc, old);
        let _ = DeleteDC(dc);

        // Apply the DrawTextW-measured width FIRST so `EM_SETRECTNP` reflows
        // the EDIT control at its target width before reading `EM_GETLINECOUNT`.
        let mut rect = layout_editor(
            window_w, window_h, scale, measured_w, calc_h, has_text, anchor,
        );
        if rect != current_rect {
            apply_editor_rect(edit, label, rect, scale);
        }
        if has_text {
            let lines = (SendMessageW(edit, EM_GETLINECOUNT, None, None).0 as i32).max(1);
            let reflowed_h = lines * line_h;
            if reflowed_h > calc_h {
                let taller = layout_editor(
                    window_w, window_h, scale, measured_w, reflowed_h, true, anchor,
                );
                if taller != rect {
                    rect = taller;
                    apply_editor_rect(edit, label, rect, scale);
                }
            }
        }
        (rect, line_h, has_text)
    }
}

fn apply_editor_rect(edit: HWND, label: HWND, rect: RectI, scale: f32) {
    place_preserve_z(label, RectI::from_xywh(rect.left, rect.top, 0, 0));
    place_preserve_z(edit, rect);
    let pad_x = scale_px(12, scale).min(rect.width() / 4);
    let pad_y = scale_px(8, scale).min(rect.height() / 4);
    let fmt = RECT {
        left: pad_x,
        top: pad_y,
        right: (rect.width() - pad_x).max(pad_x + 1),
        bottom: (rect.height() - pad_y).max(pad_y + 1),
    };
    // SAFETY: updates the multiline EDIT formatting rect without immediate repaint.
    unsafe {
        let _ = SendMessageW(
            edit,
            EM_SETRECTNP,
            None,
            Some(LPARAM((&fmt as *const RECT) as isize)),
        );
    }
}

fn render_editor(
    edit: HWND,
    edit_visual: HWND,
    rect: RectI,
    line_h: i32,
    scale: f32,
    show_caret: bool,
) -> Result<(), String> {
    let w = rect.width().max(1);
    let h = rect.height().max(1);
    let (sel_start, sel_end) = edit_selection(edit);
    let has_sel = sel_start != sel_end;

    let mut dib1 = Dib::new(w, h)?;
    dib1.clear_rgba(0, 0, 0, 255);
    PRINT_MODE.set(1);
    // SAFETY: `WM_PRINTCLIENT` renders `edit` into our STA DIB memory DC.
    unsafe {
        let _ = SendMessageW(
            edit,
            WM_PRINTCLIENT,
            Some(WPARAM(dib1.dc.0 as usize)),
            Some(LPARAM(PRF_CLIENT as isize)),
        );
    }

    let dib2 = if has_sel {
        let mut d2 = Dib::new(w, h)?;
        d2.clear_rgba(0, 255, 0, 255);
        PRINT_MODE.set(2);
        unsafe {
            let _ = SendMessageW(
                edit,
                WM_PRINTCLIENT,
                Some(WPARAM(d2.dc.0 as usize)),
                Some(LPARAM(PRF_CLIENT as isize)),
            );
        }
        Some(d2)
    } else {
        None
    };
    PRINT_MODE.set(0);

    let (hl_bg, hl_fg) = unsafe {
        (
            colorref_rgb(GetSysColor(COLOR_HIGHLIGHT)),
            colorref_rgb(GetSysColor(COLOR_HIGHLIGHTTEXT)),
        )
    };
    let mut out = Dib::new(w, h)?;
    composite_editor_pixels(
        dib1.pixels(),
        dib2.as_ref().map(|d| d.pixels()),
        EditorPalette {
            hl_bg_rgb: hl_bg,
            hl_fg_rgb: hl_fg,
            ink_rgb: NIGHT_INK_RGB,
            sel_rgb: NIGHT_CARET_RGB,
            sel_alpha: NIGHT_SEL_ALPHA,
        },
        out.pixels_mut(),
    );

    if show_caret && !has_sel {
        let mut pt = POINT::default();
        // SAFETY: reads the native EDIT caret position relative to `edit` client area.
        if unsafe { GetCaretPos(&mut pt) }.is_ok() {
            let cw = scale_px(2, scale).max(2);
            let ch = line_h.clamp(scale_px(18, scale), h);
            let x0 = pt.x.clamp(0, (w - cw).max(0));
            let y0 = pt.y.clamp(0, (h - ch).max(0));
            let x1 = (x0 + cw).min(w);
            let y1 = (y0 + ch).min(h);
            let pixels = out.pixels_mut();
            let stride = w as usize * 4;
            for py in y0..y1 {
                let row = py as usize * stride;
                for px in x0..x1 {
                    let off = row + px as usize * 4;
                    pixels[off] = NIGHT_CARET_RGB[2];
                    pixels[off + 1] = NIGHT_CARET_RGB[1];
                    pixels[off + 2] = NIGHT_CARET_RGB[0];
                    pixels[off + 3] = 255;
                }
            }
        }
    }

    present_layered(edit_visual, rect, out.dc)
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
    END.set(false);
    SHOWN.set(false);
    EDITED.set(false);
    EDIT_VISUAL_DIRTY.set(false);
    CARET_RESET.set(false);
    THEME_DIRTY.set(false);
    PRINT_MODE.set(0);
    INPUT.set(Some(session));
    let result = show(opening);
    end();
    INPUT.set(None);
    result
}

const FRAME_GATE_INSTALL_JS: &str = r#"(()=>{if(!window.__solGate){window.__solPainted=false;window.__solGate=ev=>{let m;try{m=typeof ev.data==='string'?JSON.parse(ev.data):ev.data;}catch(_){return;}if(m&&m.type==='push'&&m.payload&&m.payload.type==='glow.state'){window.__solPainted=false;requestAnimationFrame(()=>requestAnimationFrame(()=>{window.__solPainted=true;}));}};window.chrome.webview.addEventListener('message',window.__solGate);}return true;})()"#;

fn frame_ready_js(expect_night: bool) -> &'static str {
    if expect_night {
        "(()=>{if(!window.__solPainted)return false;const c=document.getElementById('stage');if(!c||c.width<=1||c.height<=1)return false;const d=c.getContext('2d').getImageData(0,0,1,1).data;const s=d[0]+d[1]+d[2];return s>0&&s<384;})()"
    } else {
        "(()=>{if(!window.__solPainted)return false;const c=document.getElementById('stage');if(!c||c.width<=1||c.height<=1)return false;const d=c.getContext('2d').getImageData(0,0,1,1).data;const s=d[0]+d[1]+d[2];return s>=384;})()"
    }
}

fn send_typing_clear(host: &SolstoneTileHost) -> Result<(), String> {
    host.send(json!({
        "type": "glow.typing",
        "event": "clear",
        "caret": {"x": 0, "y": 0, "valid": false},
        "zone": {"left": 0, "right": 0, "top": 0, "bottom": 0, "hasText": false}
    }))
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
    // handles, and dispatches messages only for this thread.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "sta")?;
        let _apartment = Apartment;
        let instance = GetModuleHandleW(None).map_err(|_| "instance")?.into();
        let class = w!("SolstonePrivateInput");
        let layer_class = w!("SolstoneGlowLayer");
        static REGISTERED: OnceLock<bool> = OnceLock::new();
        if !*REGISTERED.get_or_init(|| {
            let main_ok = RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            }) != 0;
            let layer_ok = RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: layer_class,
                lpfnWndProc: Some(layer_proc),
                ..Default::default()
            }) != 0;
            main_ok && layer_ok
        }) {
            return Err("class".into());
        }
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &HSTRING::from(&copy.title),
            WS_POPUP,
            0,
            0,
            1,
            1,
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
        let area = info.rcMonitor;
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            area.left,
            area.top,
            width,
            height,
            SWP_NOACTIVATE,
        )
        .map_err(|_| "bounds")?;

        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let mut d2d = D2d::new(copy.locale)?;

        let make_child =
            |name: &str, text: &str, id: usize, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE| {
                CreateWindowExW(
                    ex,
                    &HSTRING::from(name),
                    &HSTRING::from(text),
                    WS_CHILD | style,
                    0,
                    0,
                    1,
                    1,
                    Some(hwnd),
                    Some(HMENU(id as _)),
                    Some(instance),
                    None,
                )
                .map_err(|_| "control")
            };
        let make_layer = |id: usize| {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT,
                layer_class,
                w!(""),
                WS_CHILD,
                0,
                0,
                1,
                1,
                Some(hwnd),
                Some(HMENU(id as _)),
                Some(instance),
                None,
            )
            .map_err(|_| "layer")
        };
        let make_ghost_button = |text: &str, id: usize| -> Result<HWND, String> {
            let b = make_child("BUTTON", text, id, WS_TABSTOP, WS_EX_LAYERED)?;
            SetLayeredWindowAttributes(b, COLORREF(0), 1, LWA_ALPHA).map_err(|_| "button_alpha")?;
            Ok(b)
        };
        let make_ghost_tile_button =
            |title: &str, caption: &str, id: usize| -> Result<HWND, String> {
                let label = format!("{title}. {caption}");
                let b = make_child(
                    "BUTTON",
                    &label,
                    id,
                    WS_TABSTOP | WINDOW_STYLE(BS_CHECKBOX as u32),
                    WS_EX_LAYERED,
                )?;
                SetLayeredWindowAttributes(b, COLORREF(0), 1, LWA_ALPHA)
                    .map_err(|_| "button_alpha")?;
                Ok(b)
            };

        // Explicit top-to-bottom sibling z-order (preserved via SWP_NOZORDER on
        // every relayout so static-precedes-control UIA labeling never breaks):
        //   guide_visual -> guide_a11y -> accept -> pause_btn -> tile_btns[0..4]
        //   pill_visual  -> notice_a11y -> settings
        //   close_visual -> close
        //   mode_visual  -> mode
        //   edit_visual  -> label -> edit
        //   container (bottommost WebView2 scene)
        let guide_visual = make_layer(101)?;
        let guide_a11y_text = format!(
            "{}. {} {} {}",
            copy.guide_title, copy.guide_body, copy.guide_footer_shortcuts, copy.guide_footer
        );
        let guide_a11y = make_child(
            "STATIC",
            &guide_a11y_text,
            12,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
        )?;
        let accept = make_ghost_button(&copy.accept, ACCEPT)?;
        let pause_btn = make_ghost_button(&copy.guide_pause_a11y, GUIDE_PAUSE)?;
        let tile_btns = [
            make_ghost_tile_button(
                &copy.guide_tiles[0].title,
                &copy.guide_tiles[0].caption,
                GUIDE_TILE_0,
            )?,
            make_ghost_tile_button(
                &copy.guide_tiles[1].title,
                &copy.guide_tiles[1].caption,
                GUIDE_TILE_0 + 1,
            )?,
            make_ghost_tile_button(
                &copy.guide_tiles[2].title,
                &copy.guide_tiles[2].caption,
                GUIDE_TILE_0 + 2,
            )?,
            make_ghost_tile_button(
                &copy.guide_tiles[3].title,
                &copy.guide_tiles[3].caption,
                GUIDE_TILE_0 + 3,
            )?,
        ];
        let guide_ctrls = GuideControls {
            visual: guide_visual,
            pause_btn,
            tile_btns,
            accept_btn: accept,
        };

        let pill_visual = make_layer(102)?;
        let notice_a11y = make_child("STATIC", "", 13, WINDOW_STYLE(0), WINDOW_EX_STYLE(0))?;
        let settings = make_ghost_button(&copy.settings, SETTINGS)?;

        let close_visual = make_layer(103)?;
        let close = make_ghost_button(&copy.close, CLOSE)?;
        let close_diameter = scale_px(40, scale);
        let region = CreateEllipticRgn(0, 0, close_diameter, close_diameter);
        if SetWindowRgn(close, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
            return Err("close".into());
        }

        let mode_visual = make_layer(104)?;
        let mode = make_ghost_button(&copy.typing, MODE)?;

        let edit_visual = make_layer(105)?;
        let label = make_child(
            "STATIC",
            &copy.editor,
            11,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
        )?;
        let edit = make_child(
            "EDIT",
            "",
            10,
            WS_TABSTOP
                | WINDOW_STYLE((ES_MULTILINE | ES_CENTER | ES_WANTRETURN | ES_AUTOVSCROLL) as u32),
            WS_EX_LAYERED,
        )?;
        SetLayeredWindowAttributes(edit, COLORREF(0), 1, LWA_ALPHA).map_err(|_| "editor_alpha")?;
        let _ = SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(0x7fff_fffe)), None);
        let _ = SendMessageW(
            edit,
            EM_SETMARGINS,
            Some(WPARAM(EC_LEFTMARGIN | EC_RIGHTMARGIN)),
            Some(LPARAM(0)),
        );
        if !SetWindowSubclass(edit, Some(edit_proc), 1, 0).as_bool() {
            return Err("editor".into());
        }

        let container = make_child(
            "STATIC",
            "",
            0,
            WS_VISIBLE | WS_DISABLED,
            WINDOW_EX_STYLE(0),
        )?;

        // 27 DIP Segoe UI with grayscale antialiasing (zero ClearType fringes).
        let edit_font = CreateFontW(
            -scale_px(27, scale),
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
        let _ = SendMessageW(edit, WM_SETFONT, Some(WPARAM(edit_font.0 as usize)), None);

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

        let mut reduced_motion = system_reduced_motion();
        let mut guide_motion = GuideMotionState::new_first_use(reduced_motion);
        let mut guide_layout = GuideLayout::default();
        let mut guide_dib: Option<Dib> = None;
        let mut guide_scroll_y: i32 = 0;
        let mut last_hovered_tile: Option<usize> = None;
        let mut hover_seeded = false;
        let mut guide_anim_running = false;
        let mut last_guide_tick = Instant::now();
        let mut guide_dirty = false;

        let sync_tile_checks = |m: &GuideMotionState| {
            for (i, &btn) in tile_btns.iter().enumerate() {
                let state = if m.is_tile_active(i) {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                };
                let _ = SendMessageW(btn, BM_SETCHECK, Some(WPARAM(state)), None);
            }
        };
        let sync_pause_label = |m: &GuideMotionState| {
            let lbl = if m.user_paused() {
                &copy.guide_play_a11y
            } else {
                &copy.guide_pause_a11y
            };
            let _ = SetWindowTextW(pause_btn, &HSTRING::from(lbl));
        };
        let sync_guide_timer = |running: &mut bool, last_tick: &mut Instant, want: bool| {
            if want && !*running {
                if SetTimer(Some(hwnd), GUIDE_ANIM_TIMER, GUIDE_ANIM_INTERVAL_MS, None) != 0 {
                    *running = true;
                    *last_tick = Instant::now();
                }
            } else if !want && *running {
                let _ = KillTimer(Some(hwnd), GUIDE_ANIM_TIMER);
                *running = false;
            }
        };
        sync_tile_checks(&guide_motion);
        sync_pause_label(&guide_motion);

        let mut intro = input(|i| i.guide());
        let mut initial_mode = if intro {
            InitialMode::Typing
        } else {
            InitialMode::Pending
        };
        let mut last_size = (0, 0);
        // Track WebView scene polarity independently from mounted native controls
        // so first-use guide dismissal or failed typing→voice fallback always
        // mounts, shows, and focuses native typing chrome even when the sky was
        // already night.
        let mut scene_night: Option<bool> = None;
        let mut ui_typing: Option<bool> = None;
        let mut rect = RECT::default();
        let started_at = Instant::now();
        let deadline = started_at + Duration::from_secs(12);
        let mut pill = PillState::default();
        let mut edge = 0;
        let mut activated = false;
        let mut sent = false;
        let mut expected_initial_night = true;
        let mut sys_dark = system_dark_theme();
        let mut anchor_state = EditorAnchorState::default();
        let mut edit_rect = RectI::default();
        let mut edit_line_h = scale_px(36, scale);
        let mut edit_has_text = false;
        let mut close_rect = layout_close(width, scale);
        let mut settings_rect: Option<RectI> = None;
        let mut last_close_state: Option<(bool, bool, bool, bool)> = None;
        let mut last_mode_state: Option<(bool, bool, bool)> = None;
        let mut last_guide_state: Option<GuideVisualKey> = None;
        let mut last_pill_state: Option<(bool, bool, bool)> = None;
        let mut last_caret_shown = false;
        let mut caret_reset_ms: u64 = 0;
        let blink_ms = GetCaretBlinkTime();
        let mut msg = MSG::default();

        if SetTimer(Some(hwnd), MAIN_TIMER, 40, None) == 0 {
            let _ = DeleteObject(edit_font.into());
            return Err("timer".into());
        }

        let now_ms = || started_at.elapsed().as_millis() as u64;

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

                if msg.message == WM_TIMER && msg.hwnd == hwnd && msg.wParam.0 == GUIDE_ANIM_TIMER {
                    if intro && activated && guide_motion.is_animating() {
                        let now = Instant::now();
                        let dt_ms = now.duration_since(last_guide_tick).as_secs_f32() * 1000.0;
                        last_guide_tick = now;
                        if guide_motion.tick(dt_ms) {
                            let (w, h) = last_size;
                            if w > 0 && h > 0 {
                                let focused = focus_handle();
                                let focused_tile = tile_btns.iter().position(|&b| b == focused);
                                let _ = GetCursorPos(&mut mouse);
                                let _ = ScreenToClient(hwnd, &mut mouse);
                                let (mx, my) = (mouse.x, mouse.y);
                                let pause_hovered = !reduced_motion
                                    && guide_layout.pause_hit_client.contains(mx, my);
                                let cta_hovered = guide_layout.cta_hit_client.contains(mx, my);
                                let cta_pressed =
                                    cta_hovered && GetKeyState(VK_LBUTTON.0.into()) < 0;
                                let hovered_tile = guide_layout.tile_hit_at(mx, my);
                                guide_layout = render_guide(
                                    &mut d2d,
                                    &mut guide_dib,
                                    &guide_ctrls,
                                    GuideDraw {
                                        window_w: w,
                                        window_h: h,
                                        scale,
                                        copy: &copy,
                                        motion: &guide_motion,
                                        dark_theme: sys_dark,
                                        hovered_tile,
                                        focused_tile,
                                        pause_hovered,
                                        pause_focused: focused == pause_btn,
                                        cta_hovered,
                                        cta_pressed,
                                        cta_focused: focused == accept,
                                        scroll_y: guide_scroll_y,
                                    },
                                )?;
                                guide_scroll_y = guide_layout.scroll_y;
                            }
                        }
                    } else {
                        sync_guide_timer(&mut guide_anim_running, &mut last_guide_tick, false);
                    }
                    continue;
                }

                if msg.message == WM_TIMER && msg.hwnd == hwnd && msg.wParam.0 == MAIN_TIMER {
                    GetClientRect(hwnd, &mut rect).map_err(|_| "client")?;
                    let (w, h) = (rect.right, rect.bottom);
                    let size_changed = last_size != (w, h);
                    if size_changed {
                        last_size = (w, h);
                        edge = edge_band(w, h, scale);
                        place_preserve_z(container, RectI::from_xywh(0, 0, w, h));
                        host.fit_to_client();
                        close_rect = layout_close(w, scale);
                        place_preserve_z(close, close_rect);
                        last_close_state = None;
                        last_mode_state = None;
                        last_guide_state = None;
                        last_pill_state = None;
                        EDIT_VISUAL_DIRTY.set(true);
                    }
                    if THEME_DIRTY.replace(false) {
                        let next_dark = system_dark_theme();
                        if next_dark != sys_dark {
                            sys_dark = next_dark;
                            last_guide_state = None;
                        }
                        let next_reduced = system_reduced_motion();
                        if next_reduced != reduced_motion {
                            reduced_motion = next_reduced;
                            guide_motion.set_reduced_motion(reduced_motion);
                            if intro && reduced_motion && focus_handle() == pause_btn {
                                let _ = SetFocus(Some(accept));
                            }
                            sync_tile_checks(&guide_motion);
                            sync_guide_timer(
                                &mut guide_anim_running,
                                &mut last_guide_tick,
                                intro && activated && guide_motion.is_animating(),
                            );
                            last_guide_state = None;
                            if sent {
                                let night = scene_night.unwrap_or(expected_initial_night);
                                host.send(json!({
                                    "type": "glow.state",
                                    "mode": if night { "typing" } else { "voice" },
                                    "voiceBrightness": 1,
                                    "keyboardBrightness": 0.35,
                                    "reducedMotion": reduced_motion
                                }))?;
                            }
                        }
                    }

                    if !activated {
                        if Instant::now() > deadline {
                            return Err("timeout".into());
                        }
                        if !intro && initial_mode == InitialMode::Pending {
                            initial_mode = input(|i| i.prepare());
                        }
                        if !host.is_ready() || initial_mode == InitialMode::Pending {
                            continue;
                        }
                        if !sent {
                            if host.eval_raw(FRAME_GATE_INSTALL_JS)? != "true" {
                                return Err("frame_gate".into());
                            }
                            expected_initial_night = intro || initial_mode == InitialMode::Typing;
                            host.send(json!({"type":"glow.dictionary","words":words}))?;
                            host.send(json!({"type":"glow.lifecycle","phase":"active"}))?;
                            host.send(json!({
                                "type": "glow.state",
                                "mode": if expected_initial_night { "typing" } else { "voice" },
                                "voiceBrightness": 1,
                                "keyboardBrightness": 0.35,
                                "reducedMotion": reduced_motion
                            }))?;
                            scene_night = Some(expected_initial_night);
                            sent = true;
                            continue;
                        }
                        if host.eval_raw(frame_ready_js(expected_initial_night))? != "true" {
                            continue;
                        }
                        if !input(|i| i.live()) || END.get() {
                            break;
                        }
                        // Pre-render initial visuals before revealing the window so
                        // any Direct2D/ULW error fails closed prior to ShowWindow.
                        render_close(
                            &mut d2d,
                            close_visual,
                            close_rect,
                            scale,
                            expected_initial_night,
                            false,
                            false,
                        )?;
                        if intro {
                            guide_layout = render_guide(
                                &mut d2d,
                                &mut guide_dib,
                                &guide_ctrls,
                                GuideDraw {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    copy: &copy,
                                    motion: &guide_motion,
                                    dark_theme: sys_dark,
                                    hovered_tile: None,
                                    focused_tile: None,
                                    pause_hovered: false,
                                    pause_focused: false,
                                    cta_hovered: false,
                                    cta_pressed: false,
                                    cta_focused: true,
                                    scroll_y: guide_scroll_y,
                                },
                            )?;
                            guide_scroll_y = guide_layout.scroll_y;
                            place_preserve_z(guide_a11y, RectI::from_xywh(0, 0, 0, 0));
                            let _ = ShowWindow(guide_a11y, SW_SHOWNA);
                            let _ = ShowWindow(accept, SW_SHOWNA);
                            let _ = ShowWindow(guide_visual, SW_SHOWNA);
                            last_guide_state = Some(GuideVisualKey {
                                dark: sys_dark,
                                reduced_motion,
                                active_idx: guide_motion.active_idx(),
                                user_paused: guide_motion.user_paused(),
                                hovered_tile: None,
                                focused_tile: None,
                                pause_hovered: false,
                                pause_focused: false,
                                cta_hovered: false,
                                cta_pressed: false,
                                cta_focused: true,
                                scroll_y: guide_scroll_y,
                            });
                            hover_seeded = false;
                            ui_typing = None;
                        } else if expected_initial_night {
                            let _ = SetWindowTextW(mode, &HSTRING::from(&copy.voice));
                            let (er, lh, ht) = sync_editor_layout(
                                edit,
                                label,
                                edit_font,
                                EditorView {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    anchor: anchor_state.anchor(),
                                },
                                edit_rect,
                            );
                            edit_rect = er;
                            edit_line_h = lh;
                            edit_has_text = ht;
                            let _ = ShowWindow(label, SW_SHOWNA);
                            let _ = ShowWindow(edit, SW_SHOWNA);
                            // Focus is not set until after ShowWindow; omit caret
                            // on the pre-reveal frame so (0, 0) never flashes.
                            render_editor(edit, edit_visual, edit_rect, edit_line_h, scale, false)?;
                            let _ = ShowWindow(edit_visual, SW_SHOWNA);
                            ui_typing = Some(true);
                        } else {
                            let _ = SetWindowTextW(mode, &HSTRING::from(&copy.typing));
                            ui_typing = Some(false);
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
                            let _ = GetCursorPos(&mut mouse);
                            let _ = ScreenToClient(hwnd, &mut mouse);
                            last_hovered_tile = guide_layout.tile_hit_at(mouse.x, mouse.y);
                            hover_seeded = true;
                            sync_guide_timer(
                                &mut guide_anim_running,
                                &mut last_guide_tick,
                                guide_motion.is_animating(),
                            );
                        } else {
                            if !input(|i| i.start()) {
                                break;
                            }
                            if input(|i| i.typing()) {
                                let _ = SetFocus(Some(edit));
                                caret_reset_ms = now_ms();
                                EDIT_VISUAL_DIRTY.set(true);
                            }
                        }
                    }

                    if GetForegroundWindow() != hwnd || IsIconic(hwnd).as_bool() {
                        break;
                    }

                    let dpi = GetDpiForWindow(hwnd) as f32 / 96.0;
                    let css = |v: i32| v as f32 / dpi;
                    let _ = GetCursorPos(&mut mouse);
                    let _ = ScreenToClient(hwnd, &mut mouse);
                    let (mx, my) = (mouse.x, mouse.y);
                    let focused = focus_handle();

                    let close_hover = close_hover_zone(w, scale).contains(mx, my);
                    let close_focused = focused == close;
                    let close_shown = close_hover || close_focused;
                    let dark_now = scene_night.unwrap_or(true);
                    let close_state = (
                        close_shown,
                        dark_now,
                        close_rect.contains(mx, my),
                        close_focused,
                    );
                    if last_close_state != Some(close_state) {
                        if close_shown {
                            render_close(
                                &mut d2d,
                                close_visual,
                                close_rect,
                                scale,
                                dark_now,
                                close_state.2,
                                close_focused,
                            )?;
                            let _ = ShowWindow(close, SW_SHOWNA);
                            let _ = ShowWindow(close_visual, SW_SHOWNA);
                        } else {
                            let _ = ShowWindow(close, SW_HIDE);
                            let _ = ShowWindow(close_visual, SW_HIDE);
                        }
                        last_close_state = Some(close_state);
                    }

                    if intro {
                        let hovered_tile = guide_layout.tile_hit_at(mx, my);
                        if !hover_seeded {
                            last_hovered_tile = hovered_tile;
                            hover_seeded = true;
                        } else if hovered_tile != last_hovered_tile {
                            last_hovered_tile = hovered_tile;
                            if let Some(idx) = hovered_tile {
                                guide_motion.hover_tile(idx);
                                sync_tile_checks(&guide_motion);
                                last_guide_tick = Instant::now();
                            }
                        }
                        let pause_hovered =
                            !reduced_motion && guide_layout.pause_hit_client.contains(mx, my);
                        let cta_hovered = guide_layout.cta_hit_client.contains(mx, my);
                        let cta_pressed = cta_hovered && GetKeyState(VK_LBUTTON.0.into()) < 0;
                        let focused_tile = tile_btns.iter().position(|&b| b == focused);
                        let g_state = GuideVisualKey {
                            dark: sys_dark,
                            reduced_motion,
                            active_idx: guide_motion.active_idx(),
                            user_paused: guide_motion.user_paused(),
                            hovered_tile,
                            focused_tile,
                            pause_hovered,
                            pause_focused: focused == pause_btn,
                            cta_hovered,
                            cta_pressed,
                            cta_focused: focused == accept,
                            scroll_y: guide_scroll_y,
                        };
                        if last_guide_state != Some(g_state) {
                            guide_layout = render_guide(
                                &mut d2d,
                                &mut guide_dib,
                                &guide_ctrls,
                                GuideDraw {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    copy: &copy,
                                    motion: &guide_motion,
                                    dark_theme: g_state.dark,
                                    hovered_tile: g_state.hovered_tile,
                                    focused_tile: g_state.focused_tile,
                                    pause_hovered: g_state.pause_hovered,
                                    pause_focused: g_state.pause_focused,
                                    cta_hovered: g_state.cta_hovered,
                                    cta_pressed: g_state.cta_pressed,
                                    cta_focused: g_state.cta_focused,
                                    scroll_y: guide_scroll_y,
                                },
                            )?;
                            guide_scroll_y = guide_layout.scroll_y;
                            last_guide_state = Some(GuideVisualKey {
                                scroll_y: guide_scroll_y,
                                ..g_state
                            });
                        }
                        continue;
                    }

                    let level = input(|i| i.meter());
                    let typing = input(|i| i.typing());
                    if !typing && !input(|i| i.listening()) {
                        // Microphone is opening after guide dismissal or a
                        // typing→voice request. Keep night sky calm and unmount
                        // native editor/mode chrome until the mic resolves,
                        // without stealing keyboard focus away from `close`.
                        EDITED.set(false);
                        let _ = ShowWindow(edit, SW_HIDE);
                        let _ = ShowWindow(edit_visual, SW_HIDE);
                        let _ = ShowWindow(label, SW_HIDE);
                        let _ = ShowWindow(mode, SW_HIDE);
                        let _ = ShowWindow(mode_visual, SW_HIDE);
                        if focus_handle() != close {
                            let _ = SetFocus(Some(hwnd));
                        }
                        ui_typing = None;
                        last_mode_state = None;
                        if scene_night != Some(true) {
                            host.send(json!({
                                "type": "glow.state",
                                "mode": "typing",
                                "voiceBrightness": 1,
                                "keyboardBrightness": 0.35,
                                "reducedMotion": reduced_motion
                            }))?;
                            scene_night = Some(true);
                            last_close_state = None;
                        }
                        continue;
                    }

                    if scene_night != Some(typing) || ui_typing != Some(typing) {
                        if !typing {
                            // Typing → voice: clear typing zone, stale edit flag,
                            // and click anchor first.
                            EDITED.set(false);
                            send_typing_clear(&host)?;
                            anchor_state.on_leave_typing();
                            let _ = ShowWindow(edit, SW_HIDE);
                            let _ = ShowWindow(edit_visual, SW_HIDE);
                            let _ = ShowWindow(label, SW_HIDE);
                            if scene_night != Some(false) {
                                host.send(json!({
                                    "type": "glow.state",
                                    "mode": "voice",
                                    "voiceBrightness": 1,
                                    "keyboardBrightness": 0.35,
                                    "reducedMotion": reduced_motion
                                }))?;
                                scene_night = Some(false);
                            }
                            let _ = SetWindowTextW(mode, &HSTRING::from(&copy.typing));
                            let _ = SetFocus(Some(hwnd));
                            ui_typing = Some(false);
                        } else {
                            // Voice / pending → typing: ensure night scene BEFORE
                            // showing native editor chrome.
                            if scene_night != Some(true) {
                                host.send(json!({
                                    "type": "glow.state",
                                    "mode": "typing",
                                    "voiceBrightness": 1,
                                    "keyboardBrightness": 0.35,
                                    "reducedMotion": reduced_motion
                                }))?;
                                scene_night = Some(true);
                            }
                            let _ = SetWindowTextW(mode, &HSTRING::from(&copy.voice));
                            let (er, lh, ht) = sync_editor_layout(
                                edit,
                                label,
                                edit_font,
                                EditorView {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    anchor: anchor_state.anchor(),
                                },
                                edit_rect,
                            );
                            edit_rect = er;
                            edit_line_h = lh;
                            edit_has_text = ht;
                            let _ = ShowWindow(label, SW_SHOWNA);
                            let _ = ShowWindow(edit, SW_SHOWNA);
                            let _ = SetFocus(Some(edit));
                            caret_reset_ms = now_ms();
                            render_editor(edit, edit_visual, edit_rect, edit_line_h, scale, true)?;
                            let _ = ShowWindow(edit_visual, SW_SHOWNA);
                            last_caret_shown = true;
                            ui_typing = Some(true);
                        }
                        last_close_state = None;
                        last_mode_state = None;
                    }

                    let mode_focused = focus_handle() == mode;
                    let m_state = (mode_focused, typing, scene_night.unwrap_or(true));
                    if last_mode_state != Some(m_state) {
                        if mode_focused {
                            let label_text = if typing { &copy.voice } else { &copy.typing };
                            render_mode(
                                &mut d2d,
                                mode_visual,
                                mode,
                                ModeDraw {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    text: label_text,
                                    dark: dark_now,
                                },
                            )?;
                            let _ = ShowWindow(mode, SW_SHOWNA);
                            let _ = ShowWindow(mode_visual, SW_SHOWNA);
                        } else {
                            let _ = ShowWindow(mode, SW_HIDE);
                            let _ = ShowWindow(mode_visual, SW_HIDE);
                        }
                        last_mode_state = Some(m_state);
                    }

                    let t_ms = now_ms();
                    let mut notice_arrived = false;
                    if let Some((text, link)) = input(|i| i.notice()) {
                        EDITED.set(false);
                        notice_arrived = true;
                        pill.show(text, link, t_ms);
                        let _ = SetWindowTextW(notice_a11y, &HSTRING::from(pill.text()));
                        place_preserve_z(notice_a11y, RectI::from_xywh(0, 0, 0, 0));
                        let _ = ShowWindow(notice_a11y, SW_SHOWNA);
                        last_pill_state = None;
                    }
                    let settings_focused = focus_handle() == settings;
                    let edited_now = !notice_arrived && EDITED.get();
                    if pill.tick(t_ms, settings_focused, edited_now) {
                        let _ = ShowWindow(notice_a11y, SW_HIDE);
                        let _ = ShowWindow(settings, SW_HIDE);
                        let _ = ShowWindow(pill_visual, SW_HIDE);
                        settings_rect = None;
                        last_pill_state = None;
                        if settings_focused {
                            let _ = SetFocus(Some(if typing { edit } else { hwnd }));
                        }
                    } else if pill.is_shown() {
                        let link_hovered = settings_rect.is_some_and(|r| r.contains(mx, my));
                        let p_state = (pill.has_link(), link_hovered, settings_focused);
                        if last_pill_state != Some(p_state) {
                            settings_rect = render_pill(
                                &mut d2d,
                                pill_visual,
                                settings,
                                PillDraw {
                                    window_w: w,
                                    scale,
                                    message: pill.text(),
                                    link_label: pill.has_link().then_some(copy.settings.as_str()),
                                    link_hovered,
                                    link_focused: settings_focused,
                                },
                            )?;
                            let _ = ShowWindow(
                                settings,
                                if pill.has_link() { SW_SHOWNA } else { SW_HIDE },
                            );
                            let _ = ShowWindow(pill_visual, SW_SHOWNA);
                            last_pill_state = Some(p_state);
                        }
                    }

                    if !typing {
                        host.send(voice_payload(level))?;
                    } else {
                        if CARET_RESET.replace(false) {
                            caret_reset_ms = t_ms;
                        }
                        let (sel_start, sel_end) = edit_selection(edit);
                        let has_sel = sel_start != sel_end;
                        let show_caret = caret_visible(
                            blink_ms,
                            t_ms.saturating_sub(caret_reset_ms),
                            focus_handle() == edit,
                            has_sel,
                        );
                        let visual_dirty = EDIT_VISUAL_DIRTY.replace(false);
                        if visual_dirty || show_caret != last_caret_shown {
                            let (next_rect, lh, ht) = sync_editor_layout(
                                edit,
                                label,
                                edit_font,
                                EditorView {
                                    window_w: w,
                                    window_h: h,
                                    scale,
                                    anchor: anchor_state.anchor(),
                                },
                                edit_rect,
                            );
                            edit_rect = next_rect;
                            edit_line_h = lh;
                            edit_has_text = ht;
                            render_editor(
                                edit,
                                edit_visual,
                                edit_rect,
                                edit_line_h,
                                scale,
                                show_caret,
                            )?;
                            let _ = ShowWindow(edit_visual, SW_SHOWNA);
                            last_caret_shown = show_caret;
                        }

                        let mut p = POINT::default();
                        let valid = GetCaretPos(&mut p).is_ok();
                        let event = if EDITED.replace(false) { "key" } else { "move" };
                        host.send(json!({
                            "type": "glow.typing",
                            "event": event,
                            "caret": {
                                "x": css(edit_rect.left + p.x),
                                "y": css(edit_rect.top + p.y + edit_line_h / 2),
                                "valid": valid
                            },
                            "zone": {
                                "left": css(edit_rect.left),
                                "right": css(edit_rect.right),
                                "top": css(edit_rect.top),
                                "bottom": css(edit_rect.bottom),
                                "hasText": edit_has_text
                            }
                        }))?;
                    }

                    host.send(json!({
                        "type": "glow.pointer",
                        "x": css(mx),
                        "y": css(my),
                        "active": mx >= 0 && mx < w && my >= 0 && my < h,
                        "isTouch": false
                    }))?;
                    continue;
                }

                let mut skip_dispatch = false;
                if activated {
                    if intro {
                        if msg.message == WM_MOUSEWHEEL && guide_layout.max_scroll > 0 {
                            let delta = ((msg.wParam.0 >> 16) as u16) as i16 as i32;
                            let step = -delta * scale_px(32, scale) / 120;
                            let next = (guide_scroll_y + step).clamp(0, guide_layout.max_scroll);
                            if next != guide_scroll_y {
                                guide_scroll_y = next;
                                guide_dirty = true;
                            }
                            skip_dispatch = true;
                        } else if msg.message == WAKE && key == GUIDE_PAUSE {
                            guide_motion.toggle_pause();
                            sync_pause_label(&guide_motion);
                            sync_guide_timer(
                                &mut guide_anim_running,
                                &mut last_guide_tick,
                                guide_motion.is_animating(),
                            );
                            guide_dirty = true;
                            skip_dispatch = true;
                        } else if msg.message == WAKE
                            && (GUIDE_TILE_0..=GUIDE_TILE_LAST).contains(&key)
                        {
                            let idx = key - GUIDE_TILE_0;
                            guide_motion.activate_tile(idx);
                            sync_tile_checks(&guide_motion);
                            sync_pause_label(&guide_motion);
                            sync_guide_timer(
                                &mut guide_anim_running,
                                &mut last_guide_tick,
                                guide_motion.is_animating(),
                            );
                            guide_dirty = true;
                            skip_dispatch = true;
                        } else if msg.message == WM_KEYDOWN && key == 9 {
                            let backward = GetKeyState(VK_SHIFT.0.into()) < 0;
                            let focused = focus_handle();
                            let current = if focused == pause_btn {
                                Some(GuideFocusTarget::Pause)
                            } else if focused == accept {
                                Some(GuideFocusTarget::Accept)
                            } else {
                                tile_btns
                                    .iter()
                                    .position(|&b| b == focused)
                                    .map(GuideFocusTarget::Tile)
                            };
                            let target = next_guide_focus(current, backward, reduced_motion);
                            let next_hwnd = match target {
                                GuideFocusTarget::Pause => pause_btn,
                                GuideFocusTarget::Tile(i) => {
                                    guide_scroll_y = guide_layout.scroll_for_tile(i);
                                    tile_btns[i]
                                }
                                GuideFocusTarget::Accept => accept,
                            };
                            let (w, h) = last_size;
                            if w > 0 && h > 0 {
                                let focused_tile = match target {
                                    GuideFocusTarget::Tile(i) => Some(i),
                                    _ => None,
                                };
                                guide_layout = render_guide(
                                    &mut d2d,
                                    &mut guide_dib,
                                    &guide_ctrls,
                                    GuideDraw {
                                        window_w: w,
                                        window_h: h,
                                        scale,
                                        copy: &copy,
                                        motion: &guide_motion,
                                        dark_theme: sys_dark,
                                        hovered_tile: last_hovered_tile,
                                        focused_tile,
                                        pause_hovered: false,
                                        pause_focused: target == GuideFocusTarget::Pause,
                                        cta_hovered: false,
                                        cta_pressed: false,
                                        cta_focused: target == GuideFocusTarget::Accept,
                                        scroll_y: guide_scroll_y,
                                    },
                                )?;
                                guide_scroll_y = guide_layout.scroll_y;
                                last_guide_state = None;
                            }
                            let _ = SetFocus(Some(next_hwnd));
                            continue;
                        } else if msg.message == WM_KEYDOWN && key == 13 {
                            let focused = focus_handle();
                            if focused == close {
                                break;
                            }
                            if focused == pause_btn && !reduced_motion {
                                guide_motion.toggle_pause();
                                sync_pause_label(&guide_motion);
                                sync_guide_timer(
                                    &mut guide_anim_running,
                                    &mut last_guide_tick,
                                    guide_motion.is_animating(),
                                );
                                guide_dirty = true;
                                skip_dispatch = true;
                            } else if let Some(idx) = tile_btns.iter().position(|&b| b == focused) {
                                guide_motion.activate_tile(idx);
                                sync_tile_checks(&guide_motion);
                                sync_pause_label(&guide_motion);
                                sync_guide_timer(
                                    &mut guide_anim_running,
                                    &mut last_guide_tick,
                                    guide_motion.is_animating(),
                                );
                                guide_dirty = true;
                                skip_dispatch = true;
                            } else {
                                sync_guide_timer(
                                    &mut guide_anim_running,
                                    &mut last_guide_tick,
                                    false,
                                );
                                let _ = ShowWindow(accept, SW_HIDE);
                                let _ = ShowWindow(pause_btn, SW_HIDE);
                                for &btn in &tile_btns {
                                    let _ = ShowWindow(btn, SW_HIDE);
                                }
                                let _ = ShowWindow(guide_a11y, SW_HIDE);
                                let _ = ShowWindow(guide_visual, SW_HIDE);
                                guide_dib = None;
                                intro = false;
                                last_guide_state = None;
                                if !input(|i| i.start()) {
                                    break;
                                }
                                continue;
                            }
                        } else if msg.message == WAKE && key == ACCEPT {
                            sync_guide_timer(&mut guide_anim_running, &mut last_guide_tick, false);
                            let _ = ShowWindow(accept, SW_HIDE);
                            let _ = ShowWindow(pause_btn, SW_HIDE);
                            for &btn in &tile_btns {
                                let _ = ShowWindow(btn, SW_HIDE);
                            }
                            let _ = ShowWindow(guide_a11y, SW_HIDE);
                            let _ = ShowWindow(guide_visual, SW_HIDE);
                            guide_dib = None;
                            intro = false;
                            last_guide_state = None;
                            if !input(|i| i.start()) {
                                break;
                            }
                            continue;
                        }
                    }
                    if msg.message == WAKE && key == CLOSE {
                        break;
                    }
                    if !intro {
                        if msg.message == WAKE && key == SETTINGS {
                            input(|i| i.settings());
                            break;
                        }
                        // Raw WS_POPUP loop has no IsDialogMessageW: translate Enter
                        // on keyboard-focused buttons explicitly.
                        let mode_enter =
                            msg.message == WM_KEYDOWN && key == 13 && focus_handle() == mode;
                        if msg.message == WM_KEYDOWN && key == 13 && !mode_enter {
                            let focused = focus_handle();
                            if focused == close {
                                break;
                            }
                            if focused == settings && pill.has_link() {
                                input(|i| i.settings());
                                break;
                            }
                        }
                        if msg.message == WM_KEYDOWN && key == 9 {
                            let typing = input(|i| i.typing());
                            let mic_pending = !typing && !input(|i| i.listening());
                            let backward = GetKeyState(VK_SHIFT.0.into()) < 0;
                            let current = match focus_handle() {
                                h if h == edit => Some(FocusTarget::Edit),
                                h if h == settings => Some(FocusTarget::Settings),
                                h if h == mode => Some(FocusTarget::Mode),
                                h if h == close => Some(FocusTarget::Close),
                                _ => None,
                            };
                            let target = if mic_pending {
                                FocusTarget::Close
                            } else {
                                next_focus(current, backward, typing, pill.has_link())
                            };
                            let (w, h) = last_size;
                            let dark_now = scene_night.unwrap_or(true);
                            let next_hwnd = match target {
                                FocusTarget::Edit => edit,
                                FocusTarget::Settings => settings,
                                FocusTarget::Mode => {
                                    // Position and paint `mode` BEFORE ShowWindow/SetFocus
                                    // so synchronous UIA focus events read its real rect
                                    // and `mode_visual` appears without timer lag.
                                    let label_text =
                                        if typing { &copy.voice } else { &copy.typing };
                                    render_mode(
                                        &mut d2d,
                                        mode_visual,
                                        mode,
                                        ModeDraw {
                                            window_w: w.max(1),
                                            window_h: h.max(1),
                                            scale,
                                            text: label_text,
                                            dark: dark_now,
                                        },
                                    )?;
                                    let _ = ShowWindow(mode_visual, SW_SHOWNA);
                                    last_mode_state = Some((true, typing, dark_now));
                                    mode
                                }
                                FocusTarget::Close => {
                                    render_close(
                                        &mut d2d,
                                        close_visual,
                                        close_rect,
                                        scale,
                                        dark_now,
                                        false,
                                        true,
                                    )?;
                                    let _ = ShowWindow(close_visual, SW_SHOWNA);
                                    last_close_state = Some((true, dark_now, false, true));
                                    close
                                }
                            };
                            let _ = ShowWindow(next_hwnd, SW_SHOWNA);
                            let _ = SetFocus(Some(next_hwnd));
                            continue;
                        }
                        let typing = input(|i| i.typing());
                        let printable = (msg.message == WM_CHAR && key >= 32)
                            || msg.message == WM_IME_STARTCOMPOSITION
                            || (msg.message == WM_KEYDOWN && ctrl && key == 86);
                        let mut click_anchor = None;
                        let switch = if (msg.message == WAKE && key == MODE) || mode_enter {
                            Some(!typing)
                        } else if msg.message == WM_KEYDOWN
                            && GetKeyState(VK_CONTROL.0.into()) < 0
                            && GetKeyState(VK_SHIFT.0.into()) < 0
                            && key == 77
                        {
                            Some(false)
                        } else if msg.message == WM_LBUTTONDOWN && msg.hwnd == hwnd {
                            let cx = msg.lParam.0 as i16 as i32;
                            let cy = (msg.lParam.0 >> 16) as i16 as i32;
                            let in_middle = cx >= edge
                                && cy >= edge
                                && cx < rect.right - edge
                                && cy < rect.bottom - edge;
                            if in_middle {
                                click_anchor = Some((cx, cy));
                            }
                            Some(in_middle)
                        } else if printable
                            && !typing
                            && ![close, mode, settings].contains(&msg.hwnd)
                        {
                            Some(true)
                        } else {
                            None
                        };
                        if let Some(target) = switch {
                            if target {
                                if let Some((cx, cy)) = click_anchor {
                                    anchor_state.on_middle_click(
                                        cx,
                                        cy,
                                        GetWindowTextLengthW(edit) > 0,
                                    );
                                }
                            }
                            if target != typing {
                                input(|i| i.switch(target));
                            }
                            if input(|i| i.typing()) {
                                let (w, h) = last_size;
                                if scene_night != Some(true) {
                                    // Send glow.state typing BEFORE showing editor.
                                    host.send(json!({
                                        "type": "glow.state",
                                        "mode": "typing",
                                        "voiceBrightness": 1,
                                        "keyboardBrightness": 0.35,
                                        "reducedMotion": reduced_motion
                                    }))?;
                                    scene_night = Some(true);
                                    last_close_state = None;
                                    last_mode_state = None;
                                }
                                let _ = SetWindowTextW(mode, &HSTRING::from(&copy.voice));
                                let (er, lh, ht) = sync_editor_layout(
                                    edit,
                                    label,
                                    edit_font,
                                    EditorView {
                                        window_w: w.max(1),
                                        window_h: h.max(1),
                                        scale,
                                        anchor: anchor_state.anchor(),
                                    },
                                    edit_rect,
                                );
                                edit_rect = er;
                                edit_line_h = lh;
                                edit_has_text = ht;
                                let _ = ShowWindow(label, SW_SHOWNA);
                                let _ = ShowWindow(edit, SW_SHOWNA);
                                let _ = SetFocus(Some(edit));
                                caret_reset_ms = now_ms();
                                render_editor(
                                    edit,
                                    edit_visual,
                                    edit_rect,
                                    edit_line_h,
                                    scale,
                                    true,
                                )?;
                                let _ = ShowWindow(edit_visual, SW_SHOWNA);
                                last_caret_shown = true;
                                ui_typing = Some(true);
                                if printable {
                                    msg.hwnd = edit;
                                } else {
                                    continue;
                                }
                            } else {
                                // Switching typing → voice: clear typing zone, click
                                // anchor, and native editor/mode chrome immediately.
                                EDITED.set(false);
                                anchor_state.on_leave_typing();
                                send_typing_clear(&host)?;
                                let _ = ShowWindow(edit, SW_HIDE);
                                let _ = ShowWindow(edit_visual, SW_HIDE);
                                let _ = ShowWindow(label, SW_HIDE);
                                let _ = ShowWindow(mode, SW_HIDE);
                                let _ = ShowWindow(mode_visual, SW_HIDE);
                                let _ = SetFocus(Some(hwnd));
                                ui_typing = None;
                                last_mode_state = None;
                                continue;
                            }
                        }
                    }
                }
                if !skip_dispatch {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if activated && intro && guide_dirty {
                    guide_dirty = false;
                    let (w, h) = last_size;
                    if w > 0 && h > 0 {
                        let focused = focus_handle();
                        let focused_tile = tile_btns.iter().position(|&b| b == focused);
                        let _ = GetCursorPos(&mut mouse);
                        let _ = ScreenToClient(hwnd, &mut mouse);
                        let (mx, my) = (mouse.x, mouse.y);
                        let hovered_tile = guide_layout.tile_hit_at(mx, my);
                        let pause_hovered =
                            !reduced_motion && guide_layout.pause_hit_client.contains(mx, my);
                        let cta_hovered = guide_layout.cta_hit_client.contains(mx, my);
                        let cta_pressed = cta_hovered && GetKeyState(VK_LBUTTON.0.into()) < 0;
                        guide_layout = render_guide(
                            &mut d2d,
                            &mut guide_dib,
                            &guide_ctrls,
                            GuideDraw {
                                window_w: w,
                                window_h: h,
                                scale,
                                copy: &copy,
                                motion: &guide_motion,
                                dark_theme: sys_dark,
                                hovered_tile,
                                focused_tile,
                                pause_hovered,
                                pause_focused: focused == pause_btn,
                                cta_hovered,
                                cta_pressed,
                                cta_focused: focused == accept,
                                scroll_y: guide_scroll_y,
                            },
                        )?;
                        guide_scroll_y = guide_layout.scroll_y;
                        last_guide_state = None;
                    }
                }

                // Immediate visual sync after typing/selection/scroll events so
                // keystrokes never wait for the 40 ms timer tick.
                if activated
                    && !intro
                    && ui_typing == Some(true)
                    && EDIT_VISUAL_DIRTY.replace(false)
                {
                    let (w, h) = last_size;
                    let (er, lh, ht) = sync_editor_layout(
                        edit,
                        label,
                        edit_font,
                        EditorView {
                            window_w: w.max(1),
                            window_h: h.max(1),
                            scale,
                            anchor: anchor_state.anchor(),
                        },
                        edit_rect,
                    );
                    edit_rect = er;
                    edit_line_h = lh;
                    edit_has_text = ht;
                    let (s, e) = edit_selection(edit);
                    if CARET_RESET.replace(false) {
                        caret_reset_ms = now_ms();
                    }
                    let show_caret = caret_visible(
                        blink_ms,
                        now_ms().saturating_sub(caret_reset_ms),
                        focus_handle() == edit,
                        s != e,
                    );
                    render_editor(edit, edit_visual, edit_rect, edit_line_h, scale, show_caret)?;
                    let _ = ShowWindow(edit_visual, SW_SHOWNA);
                    last_caret_shown = show_caret;
                }
            }
            Ok(())
        })();

        if guide_anim_running {
            let _ = KillTimer(Some(hwnd), GUIDE_ANIM_TIMER);
        }
        if scene_night == Some(true) && host.is_ready() {
            let _ = send_typing_clear(&host);
        }
        end();
        let _ = ShowWindow(hwnd, SW_HIDE);
        host.close(false);
        drop(_window);
        let _ = DeleteObject(edit_font.into());
        result
    }
}

fn focus_handle() -> HWND {
    // SAFETY: reads this STA's current keyboard target.
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() }
}
