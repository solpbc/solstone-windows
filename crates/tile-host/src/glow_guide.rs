// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure layout, motion state machine, focus cycle, easing, and theme palette
//! for the first-use `how glow works` visual guide. Compiled and unit-tested
//! on every host platform without Win32 or `unsafe` code.

use crate::glow_layout::{guide_card_width, layout_guide, scale_px, RectI};

pub const TILE_COUNT: usize = 4;
pub const GUIDE_VIEWBOX_W: f32 = 240.0;
pub const GUIDE_VIEWBOX_H: f32 = 176.0;
pub const INITIAL_MOUNT_OFFSET: f32 = 0.12;
pub const MAX_FRAME_DT_MS: f32 = 80.0;

pub const CARD_RADIUS_DP: f32 = 18.0;
pub const CARD_PAD_TOP_DP: f32 = 22.0;
pub const CARD_PAD_H_DP: f32 = 24.0;
pub const CARD_PAD_BOTTOM_DP: f32 = 20.0;
pub const HEADER_GAP_BELOW_DP: f32 = 6.0;
pub const HEADER_ROW_MIN_DP: f32 = 28.0;
pub const PAUSE_HIT_DP: f32 = 44.0;
pub const PAUSE_DISC_DP: f32 = 28.0;
pub const LEAD_GAP_BELOW_DP: f32 = 11.0;
pub const GRID_GAP_DP: f32 = 10.0;
pub const TILE_RADIUS_DP: f32 = 14.0;
pub const TILE_PAD_TOP_DP: f32 = 6.0;
pub const TILE_PAD_H_DP: f32 = 8.0;
pub const TILE_PAD_BOTTOM_DP: f32 = 9.0;
pub const TILE_GAP_DP: f32 = 4.0;
pub const STAGE_HEIGHT_DP: f32 = 118.0;
pub const STAGE_HEIGHT_MIN_DP: f32 = 56.0;
pub const FOOTER_GAP_ABOVE_DP: f32 = 10.0;
pub const FOOTER_LINE_GAP_DP: f32 = 5.0;
pub const CTA_GAP_ABOVE_DP: f32 = 16.0;
pub const CTA_MIN_HEIGHT_DP: f32 = 44.0;
pub const CTA_MIN_WIDTH_DP: f32 = 120.0;

/// Localized heading and caption for one tile in the 2x2 guide grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideTileCopy {
    pub title: String,
    pub caption: String,
}

/// Ordered Windows desktop scenes rendered inside the 2x2 visual grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideScene {
    OpenWindows,
    ModeType,
    ModeVoice,
    CloseDesktop,
}

pub const GUIDE_SCENES: [GuideScene; TILE_COUNT] = [
    GuideScene::OpenWindows,
    GuideScene::ModeType,
    GuideScene::ModeVoice,
    GuideScene::CloseDesktop,
];

impl GuideScene {
    pub const fn duration_ms(self) -> u32 {
        match self {
            Self::OpenWindows => 3_800,
            Self::ModeType => 3_600,
            Self::ModeVoice => 3_600,
            Self::CloseDesktop => 3_500,
        }
    }
}

/// Single-active-tile motion state for the first-use guide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideMotionState {
    active_idx: usize,
    elapsed_ms: f32,
    user_paused: bool,
    reduced_motion: bool,
}

impl GuideMotionState {
    /// First-use starts with tile `1` (`type instead`) active because the owner
    /// just opened a glow, offset by `0.12 * dur` so motion starts promptly.
    pub fn new_first_use(reduced_motion: bool) -> Self {
        let active_idx = if 1 < TILE_COUNT { 1 } else { 0 };
        let dur = GUIDE_SCENES[active_idx].duration_ms() as f32;
        Self {
            active_idx,
            elapsed_ms: if reduced_motion {
                0.0
            } else {
                INITIAL_MOUNT_OFFSET * dur
            },
            user_paused: false,
            reduced_motion,
        }
    }

    pub fn active_idx(&self) -> usize {
        self.active_idx
    }

    pub fn user_paused(&self) -> bool {
        self.user_paused
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn is_animating(&self) -> bool {
        !self.reduced_motion && !self.user_paused
    }

    pub fn is_tile_active(&self, idx: usize) -> bool {
        !self.reduced_motion && self.active_idx == idx
    }

    pub fn tile_is_static(&self, idx: usize) -> bool {
        self.reduced_motion || self.active_idx != idx
    }

    pub fn normalized_t(&self, idx: usize) -> f32 {
        if idx != self.active_idx || idx >= TILE_COUNT {
            return 0.0;
        }
        let dur = GUIDE_SCENES[idx].duration_ms() as f32;
        if dur <= 0.0 {
            return 0.0;
        }
        (self.elapsed_ms.rem_euclid(dur) / dur).clamp(0.0, 1.0)
    }

    /// Click or keyboard activation: select `idx`, reset to start, and unpause
    /// unless OS reduced motion is active.
    pub fn activate_tile(&mut self, idx: usize) {
        if idx >= TILE_COUNT {
            return;
        }
        self.active_idx = idx;
        self.elapsed_ms = 0.0;
        if !self.reduced_motion {
            self.user_paused = false;
        }
    }

    /// Pointer hover: select `idx` and reset to start while preserving pause.
    pub fn hover_tile(&mut self, idx: usize) {
        if idx >= TILE_COUNT {
            return;
        }
        self.active_idx = idx;
        self.elapsed_ms = 0.0;
    }

    pub fn toggle_pause(&mut self) {
        if self.reduced_motion {
            return;
        }
        self.user_paused = !self.user_paused;
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// Advance the active tile's timeline, clamping `dt_ms <= MAX_FRAME_DT_MS`.
    /// Returns `true` when elapsed time changed and a repaint is needed.
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.is_animating() || !dt_ms.is_finite() || dt_ms <= 0.0 {
            return false;
        }
        let dt = dt_ms.min(MAX_FRAME_DT_MS);
        let dur = GUIDE_SCENES[self.active_idx].duration_ms() as f32;
        self.elapsed_ms = (self.elapsed_ms + dt).rem_euclid(dur);
        true
    }
}

/// A day sky means the microphone is taking in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideSky {
    Day,
    Night,
}

impl GuideScene {
    /// The sky of the drawn glow screen. The renderer paints through this, so a
    /// refused microphone never reaches the day sky.
    pub fn sky(self, t: f32, is_static: bool, mic_refused: bool) -> GuideSky {
        let night = mic_refused
            || match self {
                GuideScene::OpenWindows | GuideScene::CloseDesktop => false,
                GuideScene::ModeType => is_static || is_typing(t),
                GuideScene::ModeVoice => is_static || !has_asked_for_voice(t),
            };
        if night {
            GuideSky::Night
        } else {
            GuideSky::Day
        }
    }

    /// With the microphone refused, asking for voice shows a notice and stays in
    /// typing. It rests in the still frame, and in motion it follows the click.
    pub fn shows_access_notice(self, t: f32, is_static: bool, mic_refused: bool) -> bool {
        mic_refused && self == GuideScene::ModeVoice && (is_static || (0.38..0.80).contains(&t))
    }
}

/// Scene clock: after the click into typing, until the loop resets.
pub fn is_typing(t: f32) -> bool {
    t >= 0.28 && ease_in_out(inv(t, 0.80, 0.92)) < 0.5
}

/// Scene clock: after the click back towards voice, until the loop resets.
pub fn has_asked_for_voice(t: f32) -> bool {
    t >= 0.34 && ease_in_out(inv(t, 0.80, 0.92)) < 0.5
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn inv(t: f32, a: f32, b: f32) -> f32 {
    if (b - a).abs() < f32::EPSILON {
        return 0.0;
    }
    clamp01((t - a) / (b - a))
}

pub fn ease_out(x: f32) -> f32 {
    let u = 1.0 - clamp01(x);
    1.0 - u * u * u
}

pub fn ease_in_out(x: f32) -> f32 {
    let t = clamp01(x);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = -2.0 * t + 2.0;
        1.0 - (u * u * u) * 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub hex: u32,
    pub alpha: f32,
}

impl Rgba {
    pub const fn new(hex: u32, alpha: f32) -> Self {
        Self { hex, alpha }
    }

    pub const fn solid(hex: u32) -> Self {
        Self { hex, alpha: 1.0 }
    }

    pub fn with_alpha(self, factor: f32) -> Self {
        Self {
            hex: self.hex,
            alpha: (self.alpha * factor).clamp(0.0, 1.0),
        }
    }
}

/// Card and schematic colors keyed strictly to light/dark design tokens.
/// Glow day (`#FEFCF7`) and night (`#02060E`) grounds stay locked in both themes.
#[derive(Clone, Copy, Debug)]
pub struct GuidePalette {
    pub bg: Rgba,
    pub stage: Rgba,
    pub ink: Rgba,
    pub soft: Rgba,
    pub faint: Rgba,
    pub line: Rgba,
    pub line_2: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_line: Rgba,
    pub cta_ink: Rgba,
    pub shadow_alpha: f32,
    pub bezel: Rgba,
    pub bezel_stroke: Rgba,
    pub home_tile: Rgba,
    pub home_tile_2: Rgba,
    pub bar_bg: Rgba,
    pub bar_stroke: Rgba,
    pub day_bg: Rgba,
    pub day_wash_a: Rgba,
    pub day_wash_b: Rgba,
    pub day_star: Rgba,
    pub day_ripple: Rgba,
    pub night_bg: Rgba,
    pub night_star: Rgba,
    pub night_text: Rgba,
    pub night_ripple: Rgba,
    pub edge_glow: Rgba,
    pub touch_stroke_day: Rgba,
    pub touch_stroke_night: Rgba,
    pub cursor_fill: Rgba,
    pub cursor_stroke: Rgba,
    pub key_bg: Rgba,
    pub key_bevel: Rgba,
    pub key_stroke: Rgba,
    pub key_ink: Rgba,
    pub key_hit_bg: Rgba,
    pub key_hit_stroke: Rgba,
    pub key_hit_ink: Rgba,
    pub pip_bg: Rgba,
    pub pip_stroke: Rgba,
    pub pip_on_bg: Rgba,
    pub pip_on_stroke: Rgba,
    pub pip_on_ink: Rgba,
    pub pip_off_ink: Rgba,
    pub desk_bg: Rgba,
    pub desk_win: Rgba,
    pub desk_win_stroke: Rgba,
    pub menu_bg: Rgba,
    pub menu_stroke: Rgba,
    pub menu_hit: Rgba,
    pub menu_hit_bar: Rgba,
    pub menu_bar: Rgba,
}

impl GuidePalette {
    pub const fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: Rgba::solid(0x2B231C),
                stage: Rgba::solid(0x221C19),
                ink: Rgba::solid(0xFCF3E4),
                soft: Rgba::solid(0xD0C6B8),
                faint: Rgba::solid(0xB0A699),
                line: Rgba::solid(0x403830),
                line_2: Rgba::solid(0x514840),
                accent: Rgba::solid(0xE8913A),
                accent_hover: Rgba::solid(0xDB8330),
                accent_line: Rgba::solid(0xF2A451),
                cta_ink: Rgba::solid(0x1A1A1A),
                shadow_alpha: 0.11,
                bezel: Rgba::solid(0x17120F),
                bezel_stroke: Rgba::solid(0x6E6453),
                home_tile: Rgba::solid(0x3D3229),
                home_tile_2: Rgba::solid(0x352B23),
                bar_bg: Rgba::solid(0x221C19),
                bar_stroke: Rgba::solid(0x484038),
                day_bg: Rgba::solid(0xFEFCF7),
                day_wash_a: Rgba::new(0xFFCC33, 0.34),
                day_wash_b: Rgba::new(0xE8913A, 0.14),
                day_star: Rgba::solid(0xD47616),
                day_ripple: Rgba::solid(0xE8913A),
                night_bg: Rgba::solid(0x02060E),
                night_star: Rgba::solid(0xFCF3E4),
                night_text: Rgba::solid(0xFCF3E4),
                night_ripple: Rgba::new(0xFCF3E4, 0.32),
                edge_glow: Rgba::new(0xE8913A, 0.36),
                touch_stroke_day: Rgba::solid(0xA15F17),
                touch_stroke_night: Rgba::solid(0xFCF3E4),
                cursor_fill: Rgba::solid(0x1A1A1A),
                cursor_stroke: Rgba::solid(0xFEFCF8),
                key_bg: Rgba::solid(0x332820),
                key_bevel: Rgba::solid(0x15100C),
                key_stroke: Rgba::solid(0x5C5147),
                key_ink: Rgba::solid(0xFCF3E4),
                key_hit_bg: Rgba::solid(0x493524),
                key_hit_stroke: Rgba::solid(0xF2A451),
                key_hit_ink: Rgba::solid(0xFCF3E4),
                pip_bg: Rgba::solid(0x2B231C),
                pip_stroke: Rgba::solid(0x514840),
                pip_on_bg: Rgba::solid(0x493524),
                pip_on_stroke: Rgba::solid(0xF2A451),
                pip_on_ink: Rgba::solid(0xF2A451),
                pip_off_ink: Rgba::solid(0xB0A699),
                desk_bg: Rgba::solid(0x1D1713),
                desk_win: Rgba::solid(0x2E251E),
                desk_win_stroke: Rgba::solid(0x514840),
                menu_bg: Rgba::solid(0x2B231C),
                menu_stroke: Rgba::solid(0x5C5147),
                menu_hit: Rgba::solid(0x493524),
                menu_hit_bar: Rgba::solid(0xF2A451),
                menu_bar: Rgba::solid(0x7A6F62),
            }
        } else {
            Self {
                bg: Rgba::solid(0xFEFCF8),
                stage: Rgba::solid(0xF4EBD9),
                ink: Rgba::solid(0x1A1A1A),
                soft: Rgba::solid(0x5B5246),
                faint: Rgba::solid(0x6E6453),
                line: Rgba::solid(0xECE3D0),
                line_2: Rgba::solid(0xDFD2B8),
                accent: Rgba::solid(0xE8913A),
                accent_hover: Rgba::solid(0xDB8330),
                accent_line: Rgba::solid(0xB06A1A),
                cta_ink: Rgba::solid(0x1A1A1A),
                shadow_alpha: 0.06,
                bezel: Rgba::solid(0xFEFCF8),
                bezel_stroke: Rgba::solid(0x4A4239),
                home_tile: Rgba::solid(0xE5D8BF),
                home_tile_2: Rgba::solid(0xECDFC8),
                bar_bg: Rgba::solid(0xEFE4CF),
                bar_stroke: Rgba::solid(0xD5C6AA),
                day_bg: Rgba::solid(0xFEFCF7),
                day_wash_a: Rgba::new(0xFFCC33, 0.34),
                day_wash_b: Rgba::new(0xE8913A, 0.14),
                day_star: Rgba::solid(0xD47616),
                day_ripple: Rgba::solid(0xE8913A),
                night_bg: Rgba::solid(0x02060E),
                night_star: Rgba::solid(0xFCF3E4),
                night_text: Rgba::solid(0xFCF3E4),
                night_ripple: Rgba::new(0xFCF3E4, 0.32),
                edge_glow: Rgba::new(0xE8913A, 0.36),
                touch_stroke_day: Rgba::solid(0xA15F17),
                touch_stroke_night: Rgba::solid(0xFCF3E4),
                cursor_fill: Rgba::solid(0x1A1A1A),
                cursor_stroke: Rgba::solid(0xFEFCF8),
                key_bg: Rgba::solid(0xFEFCF8),
                key_bevel: Rgba::solid(0xD5C7AC),
                key_stroke: Rgba::solid(0xCFC0A4),
                key_ink: Rgba::solid(0x1A1A1A),
                key_hit_bg: Rgba::solid(0xFBEFDD),
                key_hit_stroke: Rgba::solid(0xB06A1A),
                key_hit_ink: Rgba::solid(0x1A1A1A),
                pip_bg: Rgba::solid(0xFEFCF8),
                pip_stroke: Rgba::solid(0xDFD2B8),
                pip_on_bg: Rgba::solid(0xFBEFDD),
                pip_on_stroke: Rgba::solid(0xB06A1A),
                pip_on_ink: Rgba::solid(0xA15F17),
                pip_off_ink: Rgba::solid(0x6E6453),
                desk_bg: Rgba::solid(0xE6DAC2),
                desk_win: Rgba::solid(0xFEFCF8),
                desk_win_stroke: Rgba::solid(0xC9B99B),
                menu_bg: Rgba::solid(0xFEFCF8),
                menu_stroke: Rgba::solid(0xC9B99B),
                menu_hit: Rgba::solid(0xFBEFDD),
                menu_hit_bar: Rgba::solid(0xB06A1A),
                menu_bar: Rgba::solid(0x9B8F7E),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideFocusTarget {
    Pause,
    Tile(usize),
    Accept,
}

/// Cycle keyboard focus across the guide's interactive controls.
/// Omits `Pause` while OS reduced motion is active.
pub fn next_guide_focus(
    current: Option<GuideFocusTarget>,
    backward: bool,
    reduced_motion: bool,
) -> GuideFocusTarget {
    let mut ring = Vec::with_capacity(TILE_COUNT + 2);
    if !reduced_motion {
        ring.push(GuideFocusTarget::Pause);
    }
    for i in 0..TILE_COUNT {
        ring.push(GuideFocusTarget::Tile(i));
    }
    ring.push(GuideFocusTarget::Accept);

    match current.and_then(|c| ring.iter().position(|&item| item == c)) {
        Some(idx) if backward => ring[(idx + ring.len() - 1) % ring.len()],
        Some(idx) => ring[(idx + 1) % ring.len()],
        None if backward => *ring.last().unwrap(),
        None => ring[0],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideHit {
    Pause,
    Tile(usize),
    Accept,
}

#[derive(Clone, Copy, Debug)]
pub struct GuideMeasureInput {
    pub window_w: i32,
    pub window_h: i32,
    pub scale: f32,
    pub title_h: f32,
    pub lead_h: f32,
    pub tile_title_h: [f32; TILE_COUNT],
    pub tile_caption_h: [f32; TILE_COUNT],
    pub footer1_h: f32,
    pub footer2_h: f32,
    pub cta_text_w: f32,
    pub scroll_y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + w.max(0.0),
            bottom: y + h.max(0.0),
        }
    }

    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TileGeom {
    /// Tile box in card-local pixels (already offset by `-scroll_y`).
    pub box_f: RectF,
    /// Stage rect in card-local pixels (already offset by `-scroll_y`).
    pub stage_f: RectF,
    /// Unscrolled tile top/bottom relative to `body_clip.top` for scroll-into-view.
    pub content_top: i32,
    pub content_bottom: i32,
    pub title_y: f32,
    pub caption_y: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GuideLayout {
    pub card_rect: RectI,
    pub inner_x: f32,
    pub inner_w: f32,
    pub tile_w: f32,
    pub stage_h: f32,
    pub title_y: f32,
    pub pause_disc_f: RectF,
    pub pause_hit_client: RectI,
    /// Scrollable middle viewport (lead + grid + footer) in card-local pixels.
    pub body_clip_f: RectF,
    pub body_clip_client: RectI,
    pub lead_y: f32,
    pub tiles: [TileGeom; TILE_COUNT],
    /// Each tile's ghost-button rect in parent client coordinates, clipped to
    /// `body_clip_client`. Empty (`height() == 0`) when scrolled off-screen.
    pub tile_hits_client: [RectI; TILE_COUNT],
    pub footer1_y: f32,
    pub footer2_y: f32,
    pub cta_f: RectF,
    pub cta_hit_client: RectI,
    pub scroll_y: i32,
    pub max_scroll: i32,
}

pub fn guide_inner_and_tile_widths(window_w: i32, scale: f32) -> (f32, f32, f32) {
    let s = scale.max(0.5);
    let card_w = guide_card_width(window_w, s) as f32;
    let pad_h = CARD_PAD_H_DP * s;
    let inner_w = (card_w - 2.0 * pad_h).max(160.0);
    let gap = GRID_GAP_DP * s;
    let tile_w = ((inner_w - gap) * 0.5).max(70.0);
    let title_max_w = (inner_w - PAUSE_HIT_DP * s - 8.0 * s).max(100.0);
    (inner_w, tile_w, title_max_w)
}

fn intersect_rect(a: RectI, b: RectI) -> RectI {
    let left = a.left.max(b.left);
    let top = a.top.max(b.top);
    let right = a.right.min(b.right);
    let bottom = a.bottom.min(b.bottom);
    if right <= left || bottom <= top {
        RectI::default()
    } else {
        RectI {
            left,
            top,
            right,
            bottom,
        }
    }
}

pub fn compute_guide_layout(input: GuideMeasureInput) -> GuideLayout {
    let s = input.scale.max(0.5);
    let card_w = guide_card_width(input.window_w, s) as f32;
    let pad_t = CARD_PAD_TOP_DP * s;
    let pad_h = CARD_PAD_H_DP * s;
    let pad_b = CARD_PAD_BOTTOM_DP * s;
    let inner_w = (card_w - 2.0 * pad_h).max(160.0);
    let gap = GRID_GAP_DP * s;
    let tile_w = ((inner_w - gap) * 0.5).max(70.0);

    let header_h = input.title_h.max(HEADER_ROW_MIN_DP * s);
    let header_gap = HEADER_GAP_BELOW_DP * s;
    let lead_gap = LEAD_GAP_BELOW_DP * s;
    let t_pad_t = TILE_PAD_TOP_DP * s;
    let t_pad_h = TILE_PAD_H_DP * s;
    let t_pad_b = TILE_PAD_BOTTOM_DP * s;
    let t_gap = TILE_GAP_DP * s;
    let foot_gap_above = FOOTER_GAP_ABOVE_DP * s;
    let foot_line_gap = FOOTER_LINE_GAP_DP * s;
    let cta_gap_above = CTA_GAP_ABOVE_DP * s;
    let cta_h = CTA_MIN_HEIGHT_DP * s;
    let cta_w = (input.cta_text_w + 48.0 * s)
        .max(CTA_MIN_WIDTH_DP * s)
        .min(inner_w);

    let row0_text = (input.tile_title_h[0] + input.tile_caption_h[0])
        .max(input.tile_title_h[1] + input.tile_caption_h[1]);
    let row1_text = (input.tile_title_h[2] + input.tile_caption_h[2])
        .max(input.tile_title_h[3] + input.tile_caption_h[3]);
    let tile_chrome = t_pad_t + t_gap + t_gap + t_pad_b;

    let disc = PAUSE_DISC_DP * s;
    let hit = PAUSE_HIT_DP * s;
    let disc_cy = pad_t + header_h * 0.5;
    let body_top = (pad_t + header_h + header_gap).max((disc_cy + hit * 0.5).ceil());

    let fixed_h = body_top + cta_gap_above + cta_h + pad_b;
    let non_stage_body = input.lead_h
        + lead_gap
        + (tile_chrome + row0_text)
        + gap
        + (tile_chrome + row1_text)
        + foot_gap_above
        + input.footer1_h
        + foot_line_gap
        + input.footer2_h;

    let max_card_h = (input.window_h - scale_px(48, s)).max(scale_px(180, s)) as f32;
    let full_stage = STAGE_HEIGHT_DP * s;
    let min_stage = STAGE_HEIGHT_MIN_DP * s;
    let avail_for_stages = max_card_h - fixed_h - non_stage_body;
    let stage_h = (avail_for_stages * 0.5).clamp(min_stage, full_stage);

    let body_content_h = non_stage_body + 2.0 * stage_h;
    let desired_card_h = (fixed_h + body_content_h).ceil() as i32;
    let card_rect = layout_guide(input.window_w, input.window_h, s, desired_card_h);
    let ch = card_rect.height() as f32;

    let body_bottom = (ch - pad_b - cta_h - cta_gap_above).max(body_top);
    let viewport_h = (body_bottom - body_top).max(0.0);
    let max_scroll = (body_content_h - viewport_h).ceil().max(0.0) as i32;
    let scroll_y = input.scroll_y.clamp(0, max_scroll);
    let scroll_f = scroll_y as f32;

    // Pause button: 44x44 dp hit target centered on the 28x28 dp disc, aligned
    // to the trailing inner edge of the header row (matches -10px CSS inset).
    let disc_cx = pad_h + inner_w - disc * 0.5;
    let pause_disc_f = RectF::from_xywh(disc_cx - disc * 0.5, disc_cy - disc * 0.5, disc, disc);
    let pause_hit_client = RectI::from_xywh(
        card_rect.left + (disc_cx - hit * 0.5).round() as i32,
        card_rect.top + (disc_cy - hit * 0.5).round() as i32,
        hit.round() as i32,
        hit.round() as i32,
    );

    let title_y = pad_t + (header_h - input.title_h) * 0.5;
    let body_clip_f = RectF {
        left: 0.0,
        top: body_top,
        right: card_w,
        bottom: body_bottom,
    };
    let body_clip_client = RectI::from_xywh(
        card_rect.left + pad_h.floor() as i32,
        card_rect.top + body_top.ceil() as i32,
        inner_w.ceil() as i32,
        viewport_h.floor() as i32,
    );

    let lead_y = body_top - scroll_f;
    let grid_top_rel = input.lead_h + lead_gap;
    let row0_h = tile_chrome + stage_h + row0_text;
    let row1_h = tile_chrome + stage_h + row1_text;

    let mut tiles = [TileGeom::default(); TILE_COUNT];
    let mut tile_hits_client = [RectI::default(); TILE_COUNT];
    for i in 0..TILE_COUNT {
        let col = i % 2;
        let row = i / 2;
        let tx = pad_h + col as f32 * (tile_w + gap);
        let rel_top = grid_top_rel + if row == 0 { 0.0 } else { row0_h + gap };
        let th = if row == 0 { row0_h } else { row1_h };
        let ty = body_top + rel_top - scroll_f;
        let stage_f = RectF::from_xywh(tx + t_pad_h, ty + t_pad_t, tile_w - 2.0 * t_pad_h, stage_h);
        let title_y_t = stage_f.bottom + t_gap;
        let caption_y_t = title_y_t + input.tile_title_h[i] + t_gap;
        tiles[i] = TileGeom {
            box_f: RectF::from_xywh(tx, ty, tile_w, th),
            stage_f,
            content_top: rel_top.floor() as i32,
            content_bottom: (rel_top + th).ceil() as i32,
            title_y: title_y_t,
            caption_y: caption_y_t,
        };
        let raw_client = RectI::from_xywh(
            card_rect.left + tx.round() as i32,
            card_rect.top + ty.round() as i32,
            tile_w.round() as i32,
            th.round() as i32,
        );
        tile_hits_client[i] = intersect_rect(raw_client, body_clip_client);
    }

    let footer1_y = body_top + grid_top_rel + row0_h + gap + row1_h + foot_gap_above - scroll_f;
    let footer2_y = footer1_y + input.footer1_h + foot_line_gap;

    let cta_x = pad_h + inner_w - cta_w;
    let cta_y = ch - pad_b - cta_h;
    let cta_f = RectF::from_xywh(cta_x, cta_y, cta_w, cta_h);
    let cta_hit_client = RectI::from_xywh(
        card_rect.left + cta_x.round() as i32,
        card_rect.top + cta_y.round() as i32,
        cta_w.round() as i32,
        cta_h.round() as i32,
    );

    GuideLayout {
        card_rect,
        inner_x: pad_h,
        inner_w,
        tile_w,
        stage_h,
        title_y,
        pause_disc_f,
        pause_hit_client,
        body_clip_f,
        body_clip_client,
        lead_y,
        tiles,
        tile_hits_client,
        footer1_y,
        footer2_y,
        cta_f,
        cta_hit_client,
        scroll_y,
        max_scroll,
    }
}

impl GuideLayout {
    pub fn hit_test(&self, x: i32, y: i32, reduced_motion: bool) -> Option<GuideHit> {
        if !reduced_motion && self.pause_hit_client.contains(x, y) {
            return Some(GuideHit::Pause);
        }
        if self.cta_hit_client.contains(x, y) {
            return Some(GuideHit::Accept);
        }
        if !self.body_clip_client.contains(x, y) {
            return None;
        }
        for (i, rect) in self.tile_hits_client.iter().enumerate() {
            if rect.contains(x, y) {
                return Some(GuideHit::Tile(i));
            }
        }
        None
    }

    pub fn tile_hit_at(&self, x: i32, y: i32) -> Option<usize> {
        if !self.body_clip_client.contains(x, y) {
            return None;
        }
        self.tile_hits_client.iter().position(|r| r.contains(x, y))
    }

    /// Return an adjusted `scroll_y` keeping `tile_idx` inside the viewport.
    pub fn scroll_for_tile(&self, tile_idx: usize) -> i32 {
        if tile_idx >= TILE_COUNT || self.max_scroll == 0 {
            return self.scroll_y;
        }
        let tile = self.tiles[tile_idx];
        let view_h = self.body_clip_f.height().floor() as i32;
        if tile.content_top < self.scroll_y {
            tile.content_top.clamp(0, self.max_scroll)
        } else if tile.content_bottom > self.scroll_y + view_h {
            (tile.content_bottom - view_h).clamp(0, self.max_scroll)
        } else {
            self.scroll_y
        }
    }
}

/// Uniform aspect-fit of a `(vb_w, vb_h)` viewBox centered inside `stage`.
/// Returns `(origin_x, origin_y, uniform_scale)`.
pub fn aspect_fit(vb_w: f32, vb_h: f32, stage: RectF) -> (f32, f32, f32) {
    if vb_w <= 0.0 || vb_h <= 0.0 || stage.width() <= 0.0 || stage.height() <= 0.0 {
        return (stage.left, stage.top, 0.0);
    }
    let scale = (stage.width() / vb_w).min(stage.height() / vb_h);
    let ox = stage.left + (stage.width() - vb_w * scale) * 0.5;
    let oy = stage.top + (stage.height() - vb_h * scale) * 0.5;
    (ox, oy, scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glow_layout::{GUIDE_MARGIN_DP, GUIDE_MAX_WIDTH_DP};

    fn sample_measure(window_w: i32, window_h: i32, scale: f32, scroll_y: i32) -> GuideLayout {
        compute_guide_layout(GuideMeasureInput {
            window_w,
            window_h,
            scale,
            title_h: 24.0 * scale,
            lead_h: 38.0 * scale,
            tile_title_h: [16.0 * scale; TILE_COUNT],
            tile_caption_h: [16.0 * scale; TILE_COUNT],
            footer1_h: 17.0 * scale,
            footer2_h: 17.0 * scale,
            cta_text_w: 44.0 * scale,
            scroll_y,
        })
    }

    #[test]
    fn scenes_match_desktop_order_and_durations() {
        assert_eq!(GUIDE_SCENES.len(), TILE_COUNT);
        assert_eq!(
            GUIDE_SCENES,
            [
                GuideScene::OpenWindows,
                GuideScene::ModeType,
                GuideScene::ModeVoice,
                GuideScene::CloseDesktop,
            ]
        );
        for scene in GUIDE_SCENES {
            assert!(scene.duration_ms() > 0);
        }
    }

    #[test]
    fn first_use_motion_starts_on_second_tile_with_offset() {
        let mut state = GuideMotionState::new_first_use(false);
        assert_eq!(state.active_idx(), 1);
        assert!(state.is_animating());
        assert!(state.is_tile_active(1));
        assert!(!state.tile_is_static(1));
        for other in [0, 2, 3] {
            assert!(!state.is_tile_active(other));
            assert!(state.tile_is_static(other));
        }
        assert!((state.normalized_t(1) - INITIAL_MOUNT_OFFSET).abs() < 1e-4);

        // Large dt is clamped to MAX_FRAME_DT_MS and wraps cleanly.
        let before = state.normalized_t(1);
        assert!(state.tick(500.0));
        let dur = GUIDE_SCENES[1].duration_ms() as f32;
        let expected = ((before * dur + MAX_FRAME_DT_MS) % dur) / dur;
        assert!((state.normalized_t(1) - expected).abs() < 1e-4);
        assert!(!state.tick(0.0));
        assert!(!state.tick(-10.0));
        assert!(!state.tick(f32::NAN));

        // Tick repeatedly past one full cycle and verify normalized_t wraps cleanly.
        let before_wrap = state.normalized_t(1) * dur;
        let ticks = 50usize;
        for _ in 0..ticks {
            assert!(state.tick(MAX_FRAME_DT_MS));
        }
        assert!(ticks as f32 * MAX_FRAME_DT_MS > dur);
        let wrapped = state.normalized_t(1);
        assert!((0.0..1.0).contains(&wrapped));
        let expected_wrap = (before_wrap + ticks as f32 * MAX_FRAME_DT_MS).rem_euclid(dur) / dur;
        assert!((wrapped - expected_wrap).abs() < 1e-4);
    }

    #[test]
    fn click_unpauses_while_hover_respects_pause() {
        let mut state = GuideMotionState::new_first_use(false);
        state.toggle_pause();
        assert!(state.user_paused());
        assert!(!state.is_animating());
        assert!(!state.tick(33.0));

        // Hover switches active tile and resets timeline without unpausing.
        state.hover_tile(2);
        assert_eq!(state.active_idx(), 2);
        assert_eq!(state.normalized_t(2), 0.0);
        assert!(state.user_paused());
        assert!(!state.is_animating());

        // Click/activate switches tile, resets timeline, and unpauses.
        state.activate_tile(3);
        assert_eq!(state.active_idx(), 3);
        assert_eq!(state.normalized_t(3), 0.0);
        assert!(!state.user_paused());
        assert!(state.is_animating());

        // Out-of-range indices are ignored.
        state.activate_tile(TILE_COUNT);
        state.hover_tile(TILE_COUNT + 2);
        assert_eq!(state.active_idx(), 3);
    }

    #[test]
    fn reduced_motion_forces_all_tiles_static_and_blocks_ticks() {
        let mut state = GuideMotionState::new_first_use(true);
        assert!(!state.is_animating());
        assert!(!state.tick(33.0));
        for i in 0..TILE_COUNT {
            assert!(state.tile_is_static(i));
            assert!(!state.is_tile_active(i));
        }

        state.toggle_pause();
        assert!(!state.user_paused());
        state.activate_tile(0);
        assert_eq!(state.active_idx(), 0);
        assert!(!state.is_animating());
        assert!(state.tile_is_static(0));
    }

    #[test]
    fn focus_cycle_skips_pause_under_reduced_motion() {
        assert_eq!(
            next_guide_focus(None, false, false),
            GuideFocusTarget::Pause
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Pause), false, false),
            GuideFocusTarget::Tile(0)
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Tile(3)), false, false),
            GuideFocusTarget::Accept
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Accept), false, false),
            GuideFocusTarget::Pause
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Pause), true, false),
            GuideFocusTarget::Accept
        );

        assert_eq!(
            next_guide_focus(None, false, true),
            GuideFocusTarget::Tile(0)
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Accept), false, true),
            GuideFocusTarget::Tile(0)
        );
        assert_eq!(
            next_guide_focus(Some(GuideFocusTarget::Tile(0)), true, true),
            GuideFocusTarget::Accept
        );
    }

    #[test]
    fn layout_caps_width_clips_scroll_hits_and_never_overlaps_pinned_chrome() {
        let wide = sample_measure(1920, 1080, 1.0, 0);
        assert_eq!(wide.card_rect.width(), scale_px(GUIDE_MAX_WIDTH_DP, 1.0));
        assert_eq!(wide.max_scroll, 0);
        assert!(wide.pause_hit_client.width() >= scale_px(PAUSE_HIT_DP as i32, 1.0));
        assert!(wide.pause_hit_client.height() >= scale_px(PAUSE_HIT_DP as i32, 1.0));
        assert!(wide.cta_hit_client.height() >= scale_px(CTA_MIN_HEIGHT_DP as i32, 1.0));

        // 2x2 grid ordering without overlap.
        assert!(wide.tile_hits_client[0].right <= wide.tile_hits_client[1].left);
        assert!(wide.tile_hits_client[2].right <= wide.tile_hits_client[3].left);
        assert!(wide.tile_hits_client[0].bottom <= wide.tile_hits_client[2].top);

        // Pause hit disappears when reduced motion is enabled.
        let px = (wide.pause_hit_client.left + wide.pause_hit_client.right) / 2;
        let py = (wide.pause_hit_client.top + wide.pause_hit_client.bottom) / 2;
        assert_eq!(wide.hit_test(px, py, false), Some(GuideHit::Pause));
        assert_eq!(wide.hit_test(px, py, true), None);

        // Narrow viewport clamps to window_w - GUIDE_MARGIN_DP.
        let narrow_w = 500;
        let narrow = sample_measure(narrow_w, 900, 1.0, 0);
        assert_eq!(
            narrow.card_rect.width(),
            narrow_w - scale_px(GUIDE_MARGIN_DP, 1.0)
        );

        // Short viewport shrinks stage and enables scrolling; clipped tiles never
        // overlap the CTA or header region.
        let tight = sample_measure(1280, 320, 1.0, 0);
        assert!(tight.max_scroll > 0);
        let scrolled = sample_measure(1280, 320, 1.0, tight.max_scroll);
        assert_eq!(scrolled.scroll_y, tight.max_scroll);
        for hit in scrolled.tile_hits_client {
            if hit.height() > 0 {
                assert!(hit.top >= scrolled.body_clip_client.top);
                assert!(hit.bottom <= scrolled.body_clip_client.bottom);
                assert!(!hit.intersects(scrolled.cta_hit_client));
                assert!(!hit.intersects(scrolled.pause_hit_client));
            }
        }

        // Hit-testing on the CTA always resolves to Accept, never a tile behind it.
        let cx = (scrolled.cta_hit_client.left + scrolled.cta_hit_client.right) / 2;
        let cy = (scrolled.cta_hit_client.top + scrolled.cta_hit_client.bottom) / 2;
        assert_eq!(scrolled.hit_test(cx, cy, false), Some(GuideHit::Accept));
        assert_eq!(scrolled.tile_hit_at(cx, cy), None);

        // Scroll-for-tile brings a scrolled-off first tile back into view.
        assert_eq!(scrolled.scroll_for_tile(0), scrolled.tiles[0].content_top);
    }

    #[test]
    fn aspect_fit_preserves_ratio_and_centers() {
        let stage = RectF::from_xywh(10.0, 20.0, 300.0, 118.0);
        let (ox, oy, s) = aspect_fit(GUIDE_VIEWBOX_W, GUIDE_VIEWBOX_H, stage);
        let fitted_w = GUIDE_VIEWBOX_W * s;
        let fitted_h = GUIDE_VIEWBOX_H * s;
        assert!(fitted_w <= stage.width() + 1e-4);
        assert!(fitted_h <= stage.height() + 1e-4);
        assert!(((ox - stage.left) - (stage.right - (ox + fitted_w))).abs() < 1e-3);
        assert!(((oy - stage.top) - (stage.bottom - (oy + fitted_h))).abs() < 1e-3);
    }

    #[test]
    fn a_refused_microphone_never_paints_a_day_sky() {
        for scene in GUIDE_SCENES {
            for is_static in [true, false] {
                for step in 0..=100 {
                    let t = step as f32 / 100.0;
                    assert_eq!(scene.sky(t, is_static, true), GuideSky::Night);
                }
            }
        }
        assert_eq!(
            GuideScene::OpenWindows.sky(0.5, false, false),
            GuideSky::Day
        );
        assert_eq!(
            GuideScene::CloseDesktop.sky(0.0, true, false),
            GuideSky::Day
        );
        assert_eq!(GuideScene::ModeType.sky(0.1, false, false), GuideSky::Day);
        assert_eq!(GuideScene::ModeType.sky(0.5, false, false), GuideSky::Night);
        assert_eq!(
            GuideScene::ModeVoice.sky(0.1, false, false),
            GuideSky::Night
        );
        assert_eq!(GuideScene::ModeVoice.sky(0.5, false, false), GuideSky::Day);
    }

    #[test]
    fn a_refused_voice_click_shows_the_notice_after_it_and_in_the_still_frame() {
        let voice = GuideScene::ModeVoice;
        assert!(voice.shows_access_notice(0.0, true, true));
        assert!(!voice.shows_access_notice(0.2, false, true));
        assert!(voice.shows_access_notice(0.5, false, true));
        for scene in GUIDE_SCENES {
            assert!(!scene.shows_access_notice(0.5, false, false));
            assert!(!scene.shows_access_notice(0.0, true, false));
        }
    }
}
