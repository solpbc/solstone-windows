// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure geometry, focus-cycle, degraded-pill timer, caret-blink, and two-pass
//! editor pixel-compositing logic for the native Glow window. Lives outside
//! `#[cfg(windows)]` so cross-platform CI compiles and tests every invariant.

use serde_json::{json, Value};

/// DirectWrite normally allows a line break between Hangul syllables and at
/// a shortcut's plus signs. Join them only in the drawing buffer. The original
/// string still names the accessible control. WRAP can split an overlong word.
#[cfg(any(windows, test))]
pub(crate) fn display_text(text: &str, locale: &str) -> Vec<u16> {
    if locale != "ko" {
        return text.encode_utf16().collect();
    }
    let mut wide = Vec::with_capacity(text.len());
    let mut previous = ' ';
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if !previous.is_whitespace()
            && !ch.is_whitespace()
            && (matches!(ch, '가'..='힣' | '+') || previous == '+')
        {
            wide.push(0x2060); // WORD JOINER
        }
        if ch == ' ' && chars.peek() == Some(&'×') {
            wide.push(0x00a0);
        } else {
            wide.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
        }
        previous = ch;
    }
    wide
}

/// Resolved initial scene mode before the Glow window becomes visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialMode {
    Pending,
    Voice,
    Typing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width.max(0),
            bottom: y + height.max(0),
        }
    }

    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

pub fn scale_px(dp: i32, scale: f32) -> i32 {
    (dp as f32 * scale.max(0.5)).round() as i32
}

/// Edge-band inset used for typing→voice clicks and safe editor margins.
pub fn edge_band(window_w: i32, window_h: i32, scale: f32) -> i32 {
    let raw = (window_w.min(window_h) as f32 * 0.16).round() as i32;
    raw.clamp(scale_px(48, scale), scale_px(96, scale))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorAnchor {
    #[default]
    Centered,
    Point {
        x: i32,
        y: i32,
    },
}

/// Tracks the typing editor anchor across voice/typing transitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorAnchorState {
    anchor: EditorAnchor,
}

impl EditorAnchorState {
    pub fn anchor(self) -> EditorAnchor {
        self.anchor
    }

    /// Record a left-click point in the middle region when the editor is empty.
    pub fn on_middle_click(&mut self, x: i32, y: i32, has_text: bool) {
        if !has_text {
            self.anchor = EditorAnchor::Point { x, y };
        }
    }

    /// Clear any click anchor when returning to voice mode so the next
    /// printable-key entry centers the editor cleanly.
    pub fn on_leave_typing(&mut self) {
        self.anchor = EditorAnchor::Centered;
    }
}

/// Compute tight, centered-or-anchored native editor bounds for the shared Glow
/// editor layout: `56..=540` dp width, `>= 54` dp height, clamped inside the
/// edge band so `corridorFade` clears only the active text block.
pub fn layout_editor(
    window_w: i32,
    window_h: i32,
    scale: f32,
    measured_w: i32,
    measured_h: i32,
    has_text: bool,
    anchor: EditorAnchor,
) -> RectI {
    let edge = edge_band(window_w, window_h, scale);
    let inset = (edge + scale_px(8, scale))
        .min((window_w / 4).max(0))
        .min((window_h / 4).max(0));
    let avail_w = (window_w - 2 * inset).max(scale_px(56, scale));
    let avail_h = (window_h - 2 * inset).max(scale_px(54, scale));
    let max_w = avail_w.min(scale_px(540, scale));
    let min_w = scale_px(56, scale).min(max_w);
    let min_h = scale_px(54, scale).min(avail_h);
    let pad_x = scale_px(16, scale);
    let pad_y = scale_px(10, scale);

    let (w, h) = if has_text {
        (
            (measured_w.max(0) + 2 * pad_x).clamp(min_w, max_w),
            (measured_h.max(0) + 2 * pad_y).clamp(min_h, avail_h),
        )
    } else {
        (min_w, min_h)
    };

    let (cx, cy) = match anchor {
        EditorAnchor::Centered => (window_w / 2, window_h / 2),
        EditorAnchor::Point { x, y } => (x, y),
    };
    let max_left = (window_w - inset - w).max(inset);
    let max_top = (window_h - inset - h).max(inset);
    let left = (cx - w / 2).clamp(inset, max_left);
    let top = (cy - h / 2).clamp(inset, max_top);
    RectI::from_xywh(left, top, w, h)
}

/// Top-right circular `40dp × 40dp` close control bounds.
pub fn layout_close(window_w: i32, scale: f32) -> RectI {
    let diameter = scale_px(40, scale);
    RectI::from_xywh(
        window_w - scale_px(56, scale),
        scale_px(16, scale),
        diameter,
        diameter,
    )
}

/// Top-right hover hit zone that reveals the close button.
pub fn close_hover_zone(window_w: i32, scale: f32) -> RectI {
    let size = scale_px(76, scale);
    RectI::from_xywh(window_w - size, 0, size, size)
}

/// Centered top degraded-status pill bounds, guaranteed clear of the top-right
/// `40dp` close control at desktop widths.
pub fn layout_pill(window_w: i32, scale: f32, content_w: i32, content_h: i32) -> RectI {
    let side_reserve = scale_px(56 + 12, scale);
    let max_w = (window_w - 2 * side_reserve).max(scale_px(160, scale));
    let w = content_w.clamp(scale_px(120, scale), max_w);
    let h = content_h.max(scale_px(34, scale));
    RectI::from_xywh((window_w - w) / 2, scale_px(20, scale), w, h)
}

pub const GUIDE_MAX_WIDTH_DP: i32 = 680;
pub const GUIDE_MARGIN_DP: i32 = 48;

/// Centered first-use guide card width: `min(680dp, w - 48dp)`.
pub fn guide_card_width(window_w: i32, scale: f32) -> i32 {
    (window_w - scale_px(GUIDE_MARGIN_DP, scale))
        .min(scale_px(GUIDE_MAX_WIDTH_DP, scale))
        .max(scale_px(240, scale))
}

/// Centered first-use guide card bounds: `max-width: min(680dp, w - 48dp)`.
pub fn layout_guide(window_w: i32, window_h: i32, scale: f32, content_h: i32) -> RectI {
    let w = guide_card_width(window_w, scale);
    let max_h = (window_h - scale_px(GUIDE_MARGIN_DP, scale)).max(scale_px(180, scale));
    let h = content_h.clamp(scale_px(180, scale), max_h);
    RectI::from_xywh((window_w - w) / 2, (window_h - h) / 2, w, h)
}

/// Bottom-center focus-only mode pill bounds.
pub fn layout_mode_pill(window_w: i32, window_h: i32, scale: f32, content_w: i32) -> RectI {
    let max_w = (window_w - scale_px(48, scale)).max(scale_px(120, scale));
    let w = content_w.clamp(scale_px(120, scale), max_w);
    let h = scale_px(34, scale);
    RectI::from_xywh((window_w - w) / 2, window_h - scale_px(50, scale), w, h)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusTarget {
    Edit,
    Settings,
    Mode,
    Close,
}

/// Compute the next keyboard focus target for `Tab` (`backward = false`) or
/// `Shift+Tab` (`backward = true`). Includes `Settings` iff the degraded pill
/// link is currently visible, and `Edit` iff typing mode is active.
pub fn next_focus(
    current: Option<FocusTarget>,
    backward: bool,
    typing: bool,
    pill_link: bool,
) -> FocusTarget {
    let mut ring = Vec::with_capacity(4);
    if typing {
        ring.push(FocusTarget::Edit);
    }
    if pill_link {
        ring.push(FocusTarget::Settings);
    }
    ring.push(FocusTarget::Mode);
    ring.push(FocusTarget::Close);

    match current.and_then(|c| ring.iter().position(|&item| item == c)) {
        Some(idx) if backward => ring[(idx + ring.len() - 1) % ring.len()],
        Some(idx) => ring[(idx + 1) % ring.len()],
        None if backward => *ring.last().unwrap(),
        None => ring[0],
    }
}

pub const PILL_AUTO_HIDE_MS: u64 = 6_000;

/// Pure state machine for the degraded status pill auto-hide and focus hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PillState {
    text: String,
    link: bool,
    shown: bool,
    deadline_ms: Option<u64>,
    focused_hold: bool,
}

impl PillState {
    pub fn show(&mut self, text: String, link: bool, now_ms: u64) {
        self.text = text;
        self.link = link;
        self.shown = true;
        self.focused_hold = false;
        self.deadline_ms = Some(now_ms.saturating_add(PILL_AUTO_HIDE_MS));
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn has_link(&self) -> bool {
        self.shown && self.link
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Advance the pill timer. Returns `true` if visibility changed (dismissed).
    pub fn tick(&mut self, now_ms: u64, settings_focused: bool, edited: bool) -> bool {
        if !self.shown {
            return false;
        }
        if edited {
            self.dismiss();
            return true;
        }
        if self.link && settings_focused {
            self.focused_hold = true;
            self.deadline_ms = None;
            return false;
        }
        if self.focused_hold && !settings_focused {
            self.focused_hold = false;
            self.deadline_ms = Some(now_ms.saturating_add(PILL_AUTO_HIDE_MS));
            return false;
        }
        if self.deadline_ms.is_some_and(|d| now_ms >= d) {
            self.dismiss();
            return true;
        }
        false
    }

    pub fn dismiss(&mut self) {
        self.shown = false;
        self.deadline_ms = None;
        self.focused_hold = false;
    }
}

/// Normalize Windows `GetCaretBlinkTime()` into caret visibility.
/// Both `0` and `u32::MAX` (`INFINITE`, Windows "Cursor blink rate = None")
/// keep the caret steadily visible without entering a timer or modulo.
pub fn caret_visible(blink_ms: u32, elapsed_ms: u64, focused: bool, has_selection: bool) -> bool {
    if !focused || has_selection {
        return false;
    }
    if blink_ms == 0 || blink_ms == u32::MAX {
        return true;
    }
    (elapsed_ms / u64::from(blink_ms)).is_multiple_of(2)
}

/// Build the `glow.voice` scene payload. Omits `onset` so quiet-room noise
/// under the logarithmic meter curve never triggers false ripples.
pub fn voice_payload(level: f32) -> Value {
    let clamped = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    json!({"type": "glow.voice", "level": clamped})
}

/// System selection colors and night-mode ink/selection overlay palette for
/// two-pass `WM_PRINTCLIENT` compositing.
#[derive(Clone, Copy, Debug)]
pub struct EditorPalette {
    pub hl_bg_rgb: [u8; 3],
    pub hl_fg_rgb: [u8; 3],
    pub ink_rgb: [u8; 3],
    pub sel_rgb: [u8; 3],
    pub sel_alpha: f32,
}

/// Composite 32-bit BGRA `WM_PRINTCLIENT` capture buffer(s) into premultiplied
/// BGRA pixels for `UpdateLayeredWindow` (`AC_SRC_ALPHA`).
///
/// - `pass1`: captured with `WM_CTLCOLOREDIT` set to black background `(0,0,0)`
///   and white foreground `(255,255,255)`.
/// - `pass2`: `Some(...)` when `EM_GETSEL` has `start != end`, captured with
///   pure green background `(0,255,0)` and pure blue foreground `(0,0,255)`.
///   Because Win32 `EDIT` ignores `WM_CTLCOLOREDIT` for selected runs and paints
///   `COLOR_HIGHLIGHT`/`COLOR_HIGHLIGHTTEXT` identically in both passes, pixels
///   where `pass1 == pass2` losslessly identify the selection in every theme
///   (including grayscale and High Contrast).
pub fn composite_editor_pixels(
    pass1_bgra: &[u8],
    pass2_bgra: Option<&[u8]>,
    palette: EditorPalette,
    out_bgra: &mut [u8],
) {
    debug_assert_eq!(pass1_bgra.len(), out_bgra.len());
    if let Some(p2) = pass2_bgra {
        debug_assert_eq!(p2.len(), pass1_bgra.len());
    }

    let dr = f32::from(palette.hl_fg_rgb[0]) - f32::from(palette.hl_bg_rgb[0]);
    let dg = f32::from(palette.hl_fg_rgb[1]) - f32::from(palette.hl_bg_rgb[1]);
    let db = f32::from(palette.hl_fg_rgb[2]) - f32::from(palette.hl_bg_rgb[2]);
    let len2 = dr * dr + dg * dg + db * db;
    let ink = [
        f32::from(palette.ink_rgb[0]),
        f32::from(palette.ink_rgb[1]),
        f32::from(palette.ink_rgb[2]),
    ];
    let sel = [
        f32::from(palette.sel_rgb[0]),
        f32::from(palette.sel_rgb[1]),
        f32::from(palette.sel_rgb[2]),
    ];
    let sa = palette.sel_alpha.clamp(0.0, 1.0);

    for (i, dst) in out_bgra.chunks_exact_mut(4).enumerate() {
        let off = i * 4;
        let b1 = pass1_bgra[off];
        let g1 = pass1_bgra[off + 1];
        let r1 = pass1_bgra[off + 2];

        let selected = match pass2_bgra {
            Some(p2) => {
                let l1 = (i32::from(b1) - i32::from(p2[off])).abs()
                    + (i32::from(g1) - i32::from(p2[off + 1])).abs()
                    + (i32::from(r1) - i32::from(p2[off + 2])).abs();
                l1 <= 2
            }
            None => false,
        };

        if selected {
            let t = if len2 > 0.0 {
                (((f32::from(r1) - f32::from(palette.hl_bg_rgb[0])) * dr
                    + (f32::from(g1) - f32::from(palette.hl_bg_rgb[1])) * dg
                    + (f32::from(b1) - f32::from(palette.hl_bg_rgb[2])) * db)
                    / len2)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let inv = 1.0 - t;
            let a = (t + sa * inv).clamp(0.0, 1.0);
            let r = (ink[0] * t + sel[0] * sa * inv).round().clamp(0.0, 255.0) as u8;
            let g = (ink[1] * t + sel[1] * sa * inv).round().clamp(0.0, 255.0) as u8;
            let b = (ink[2] * t + sel[2] * sa * inv).round().clamp(0.0, 255.0) as u8;
            let alpha = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[0] = b.min(alpha);
            dst[1] = g.min(alpha);
            dst[2] = r.min(alpha);
            dst[3] = alpha;
        } else {
            let cov = r1.max(g1).max(b1);
            if cov == 0 {
                dst.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                let a = f32::from(cov) / 255.0;
                dst[0] = (ink[2] * a).round().clamp(0.0, f32::from(cov)) as u8;
                dst[1] = (ink[1] * a).round().clamp(0.0, f32::from(cov)) as u8;
                dst[2] = (ink[0] * a).round().clamp(0.0, f32::from(cov)) as u8;
                dst[3] = cov;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_korean_drawing_buffer_joins_words_and_shortcuts() {
        let text = "두 달 \u{2068}5\u{2069}개월 Ctrl+M 👩‍💻 각 ×";
        let drawn = String::from_utf16(&display_text(text, "ko")).unwrap();
        assert_eq!(
            drawn,
            "두 달 \u{2068}5\u{2069}\u{2060}개\u{2060}월 Ctrl\u{2060}+\u{2060}M 👩‍💻 각\u{a0}×"
        );
        for locale in ["ja", "zh-Hans", "en-US"] {
            assert_eq!(
                display_text(text, locale),
                text.encode_utf16().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn editor_layout_sizes_tightly_and_clears_anchor_on_voice_return() {
        // Empty state centers at minimum size (56x54 dp).
        let empty = layout_editor(1920, 1080, 1.0, 0, 0, false, EditorAnchor::Centered);
        assert_eq!(empty.width(), 56);
        assert_eq!(empty.height(), 54);
        assert_eq!((empty.left + empty.right) / 2, 960);
        assert_eq!((empty.top + empty.bottom) / 2, 540);

        // Short text grows tightly beyond 56 dp without filling the viewport.
        let short = layout_editor(1920, 1080, 1.0, 140, 36, true, EditorAnchor::Centered);
        assert_eq!(short.width(), 172);
        assert_eq!(short.height(), 56);

        // Long text caps at 540 dp width.
        let long = layout_editor(1920, 1080, 1.0, 900, 180, true, EditorAnchor::Centered);
        assert_eq!(long.width(), 540);
        assert_eq!(long.height(), 200);

        // Empty-state left click in middle anchors the editor; leaving typing clears it.
        let mut anchor_state = EditorAnchorState::default();
        anchor_state.on_middle_click(700, 420, false);
        let anchored = layout_editor(1920, 1080, 1.0, 100, 36, true, anchor_state.anchor());
        assert_eq!((anchored.left + anchored.right) / 2, 700);
        assert_eq!((anchored.top + anchored.bottom) / 2, 420);

        // Click near edge clamps safely inside the edge-band inset.
        let edge_click = layout_editor(
            1920,
            1080,
            1.0,
            200,
            36,
            true,
            EditorAnchor::Point { x: 10, y: 10 },
        );
        let min_inset = edge_band(1920, 1080, 1.0) + 8;
        assert!(edge_click.left >= min_inset);
        assert!(edge_click.top >= min_inset);

        // Leaving typing resets anchor to centered so the next printable key centers.
        anchor_state.on_leave_typing();
        assert_eq!(anchor_state.anchor(), EditorAnchor::Centered);
    }

    #[test]
    fn focus_cycle_includes_settings_only_when_degraded_pill_link_is_visible() {
        // Typing + link: Edit -> Settings -> Mode -> Close -> Edit.
        assert_eq!(
            next_focus(Some(FocusTarget::Edit), false, true, true),
            FocusTarget::Settings
        );
        assert_eq!(
            next_focus(Some(FocusTarget::Settings), false, true, true),
            FocusTarget::Mode
        );
        assert_eq!(
            next_focus(Some(FocusTarget::Mode), false, true, true),
            FocusTarget::Close
        );
        assert_eq!(
            next_focus(Some(FocusTarget::Close), false, true, true),
            FocusTarget::Edit
        );

        // Shift+Tab reverses cleanly.
        assert_eq!(
            next_focus(Some(FocusTarget::Edit), true, true, true),
            FocusTarget::Close
        );
        assert_eq!(
            next_focus(Some(FocusTarget::Mode), true, true, true),
            FocusTarget::Settings
        );

        // Without pill link: Edit -> Mode -> Close.
        assert_eq!(
            next_focus(Some(FocusTarget::Edit), false, true, false),
            FocusTarget::Mode
        );

        // Voice mode without link: Mode <-> Close.
        assert_eq!(
            next_focus(Some(FocusTarget::Mode), false, false, false),
            FocusTarget::Close
        );
        assert_eq!(
            next_focus(Some(FocusTarget::Close), false, false, false),
            FocusTarget::Mode
        );
    }

    #[test]
    fn degraded_pill_holds_while_focused_rearms_on_blur_and_clears_close_control() {
        let mut pill = PillState::default();
        pill.show("microphone access is off".into(), true, 1_000);
        assert!(pill.is_shown());
        assert!(pill.has_link());

        // Stays visible past 6 s while `settings` has keyboard focus.
        assert!(!pill.tick(10_000, true, false));
        assert!(pill.is_shown());

        // Losing focus re-arms a fresh 6 s deadline (10_000 + 6_000 = 16_000).
        assert!(!pill.tick(10_000, false, false));
        assert!(pill.is_shown());
        assert!(!pill.tick(15_999, false, false));
        assert!(pill.is_shown());
        assert!(pill.tick(16_000, false, false));
        assert!(!pill.is_shown());

        // Editing immediately dismisses even before deadline or while focused.
        pill.show("no microphone found".into(), false, 20_000);
        assert!(pill.tick(20_100, false, true));
        assert!(!pill.is_shown());

        // Geometry: pill never intersects the top-right 40dp close hit area at desktop widths.
        for &(w, scale) in &[(1024, 1.0f32), (1280, 1.0), (1920, 1.25), (2560, 1.5)] {
            let close = layout_close(w, scale);
            let pill_rect = layout_pill(w, scale, w, scale_px(38, scale));
            assert!(
                !pill_rect.intersects(close),
                "pill {pill_rect:?} overlapped close {close:?} at {w}@{scale}"
            );
            let guide = layout_guide(w, 1080, scale, scale_px(300, scale));
            let expected_w = (w - scale_px(GUIDE_MARGIN_DP, scale))
                .min(scale_px(GUIDE_MAX_WIDTH_DP, scale))
                .max(scale_px(240, scale));
            assert_eq!(guide.width(), expected_w);
        }
    }

    #[test]
    fn caret_blink_keeps_steady_caret_for_zero_and_infinite() {
        for &elapsed in &[0u64, 500, 1_000, 12_345] {
            assert!(caret_visible(0, elapsed, true, false));
            assert!(caret_visible(u32::MAX, elapsed, true, false));
        }
        assert!(!caret_visible(0, 0, false, false));
        assert!(!caret_visible(0, 0, true, true));
        assert!(caret_visible(500, 0, true, false));
        assert!(!caret_visible(500, 500, true, false));
        assert!(caret_visible(500, 1_000, true, false));
    }

    #[test]
    fn voice_payload_omits_onset_key() {
        let p = voice_payload(0.12);
        assert_eq!(p["type"], "glow.voice");
        assert!(p.get("onset").is_none());
    }

    #[test]
    fn two_pass_compositor_separates_selected_and_unselected_even_in_grayscale_theme() {
        // Grayscale High-Contrast highlight: hl_bg = (128,128,128), hl_fg = (255,255,255).
        // Notice hl_fg is byte-identical to unselected solid white text in pass 1!
        let hl_bg = [128u8, 128, 128];
        let hl_fg = [255u8, 255, 255];
        let ink = [232u8, 248, 243];
        let sel = [104u8, 246, 174];

        // 4 pixels (BGRA):
        // 0: unselected empty bg -> pass1=(0,0,0), pass2=(0,255,0) [B=0,G=255,R=0]
        // 1: unselected solid glyph (a=255) -> pass1=(255,255,255), pass2=[B=255,G=0,R=0]
        // 2: selected bg (t=0) -> both passes = (128,128,128)
        // 3: selected solid glyph (t=1) -> both passes = (255,255,255)
        let pass1 = [
            0, 0, 0, 255, //
            255, 255, 255, 255, //
            128, 128, 128, 255, //
            255, 255, 255, 255,
        ];
        let pass2 = [
            0, 255, 0, 255, //
            255, 0, 0, 255, //
            128, 128, 128, 255, //
            255, 255, 255, 255,
        ];
        let mut out = [0u8; 16];
        composite_editor_pixels(
            &pass1,
            Some(&pass2),
            EditorPalette {
                hl_bg_rgb: hl_bg,
                hl_fg_rgb: hl_fg,
                ink_rgb: ink,
                sel_rgb: sel,
                sel_alpha: 0.28,
            },
            &mut out,
        );

        // Pixel 0: fully transparent background.
        assert_eq!(&out[0..4], &[0, 0, 0, 0]);
        // Pixel 1: full night ink #E8F8F3 with alpha 255 (BGRA = 243, 248, 232, 255).
        assert_eq!(&out[4..8], &[243, 248, 232, 255]);
        // Pixel 2: translucent green selection fill (alpha ~ 71 = round(0.28 * 255)).
        assert!(out[11] >= 68 && out[11] <= 74, "got alpha {}", out[11]);
        assert!(out[9] > out[10], "selection fill should have green tint");
        // Pixel 3: selected solid glyph -> full night ink #E8F8F3, alpha 255 (no white cutout).
        assert_eq!(&out[12..16], &[243, 248, 232, 255]);
    }
}
