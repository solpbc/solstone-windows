// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What the app draws and answers at the top of Home and of the journal
//! window, in numbers. The native half is `platform_win::window_strip`.

use crate::dashboard_lock::scale_px;

/// Sizes at 96 dots per inch. The three buttons measure like Windows 11's own.
const STRIP: i32 = 32;
const BUTTON: i32 = 46;
const FULL_STRIP: i32 = 40;
const FULL_BUTTON: i32 = 32;
const FULL_TOP: i32 = 4;
const FULL_SIDE: i32 = 10;
const FULL_GAP: i32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// Moves the window.
    #[default]
    Empty,
    Top,
    TopLeft,
    TopRight,
    Minimize,
    Maximize,
    Close,
}

impl Part {
    pub fn is_button(self) -> bool {
        matches!(self, Self::Minimize | Self::Maximize | Self::Close)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    pub width: i32,
    pub dpi: u32,
    /// How far in the window's edge can still be dragged. Zero when maximized.
    pub edge: i32,
}

impl Strip {
    pub fn height(&self) -> i32 {
        scale_px(STRIP, self.dpi)
    }

    /// Minimize, maximize, close, ending in the corner.
    pub fn buttons(&self) -> [(Part, Span); 3] {
        let width = scale_px(BUTTON, self.dpi);
        let bottom = self.height();
        [(Part::Minimize, 3), (Part::Maximize, 2), (Part::Close, 1)].map(|(part, from_end)| {
            let left = self.width - width * from_end;
            (
                part,
                Span {
                    left,
                    top: 0,
                    right: left + width,
                    bottom,
                },
            )
        })
    }

    /// The buttons win over the edge above them, as on any Windows window.
    pub fn hit(&self, x: i32, y: i32) -> Part {
        for (part, span) in self.buttons() {
            if x >= span.left && x < span.right && y >= span.top && y < span.bottom {
                return part;
            }
        }
        if y >= self.edge {
            Part::Empty
        } else if x < self.edge * 2 {
            Part::TopLeft
        } else if x >= self.width - self.edge * 2 {
            Part::TopRight
        } else {
            Part::Top
        }
    }
}

pub fn full_height(dpi: u32) -> i32 {
    scale_px(FULL_STRIP, dpi)
}

/// Back to a window, then close, which is the one in the corner.
pub fn full_buttons(width: i32, dpi: u32) -> [Span; 2] {
    let size = scale_px(FULL_BUTTON, dpi);
    let top = scale_px(FULL_TOP, dpi);
    let close = width - scale_px(FULL_SIDE, dpi) - size;
    [close - scale_px(FULL_GAP, dpi) - size, close].map(|left| Span {
        left,
        top,
        right: left + size,
        bottom: top + size,
    })
}

/// A key that belongs to the window whatever has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Close,
    FullScreen,
    Escape,
    Home,
    /// Counted from one.
    View(u8),
    /// Back, forward and reload do nothing in these windows.
    Nothing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
}

/// `key` is a Windows virtual-key code. Find, print, text size and every
/// other key stay with the page.
pub fn shortcut(key: u16, held: Modifiers) -> Option<Shortcut> {
    const BROWSER_BACK: u16 = 0xA6;
    const BROWSER_FORWARD: u16 = 0xA7;
    const BROWSER_REFRESH: u16 = 0xA8;
    const F5: u16 = 0x74;
    const F11: u16 = 0x7A;
    const ESCAPE: u16 = 0x1B;
    const LEFT: u16 = 0x25;
    const RIGHT: u16 = 0x27;
    let Modifiers {
        control,
        alt,
        shift,
    } = held;
    match key {
        BROWSER_BACK | BROWSER_FORWARD | BROWSER_REFRESH => Some(Shortcut::Nothing),
        F5 if !alt => Some(Shortcut::Nothing),
        LEFT | RIGHT if alt && !control => Some(Shortcut::Nothing),
        F11 if !control && !alt && !shift => Some(Shortcut::FullScreen),
        ESCAPE if !control && !alt && !shift => Some(Shortcut::Escape),
        // Control with Alt is AltGr, which types characters.
        _ if !control || alt => None,
        k if k == u16::from(b'R') => Some(Shortcut::Nothing),
        _ if shift => None,
        k if k == u16::from(b'W') => Some(Shortcut::Close),
        k if k == u16::from(b'0') => Some(Shortcut::Home),
        k if (u16::from(b'1')..=u16::from(b'9')).contains(&k) => {
            Some(Shortcut::View((k - u16::from(b'0')) as u8))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_is_in_the_corner_and_buttons_win_over_the_top_edge() {
        for dpi in [96, 120, 144, 192] {
            let strip = Strip {
                width: 1200,
                dpi,
                edge: scale_px(8, dpi),
            };
            assert_eq!(strip.hit(1199, 0), Part::Close);
            let [minimize, maximize, close] = strip.buttons();
            assert_eq!(strip.hit(maximize.1.left, 0), Part::Maximize);
            assert_eq!(strip.hit(minimize.1.left, 0), Part::Minimize);
            assert_eq!(minimize.1.right, maximize.1.left);
            assert_eq!(maximize.1.right, close.1.left);
            assert_eq!(close.1.right, strip.width);
        }
    }

    #[test]
    fn the_edge_resizes_and_the_rest_moves() {
        let strip = Strip {
            width: 1200,
            dpi: 96,
            edge: 8,
        };
        assert_eq!(strip.hit(0, 0), Part::TopLeft);
        assert_eq!(strip.hit(500, 7), Part::Top);
        assert_eq!(strip.hit(500, 8), Part::Empty);
        assert_eq!(strip.hit(0, 20), Part::Empty);
        let maximized = Strip { edge: 0, ..strip };
        assert_eq!(maximized.hit(0, 0), Part::Empty);
    }

    #[test]
    fn full_screen_buttons_stay_inside_their_strip() {
        for dpi in [96, 144, 240] {
            let [back, close] = full_buttons(1920, dpi);
            assert!(back.right < close.left && close.right < 1920);
            assert!(close.top > 0 && close.bottom < full_height(dpi));
        }
    }

    #[test]
    fn only_the_windows_own_keys_are_taken() {
        let plain = Modifiers::default();
        let control = Modifiers {
            control: true,
            ..plain
        };
        let alt = Modifiers { alt: true, ..plain };
        let shift = Modifiers {
            shift: true,
            ..plain
        };
        let alt_gr = Modifiers {
            control: true,
            alt: true,
            ..plain
        };
        let letter = |c: u8| u16::from(c);
        assert_eq!(shortcut(letter(b'W'), control), Some(Shortcut::Close));
        assert_eq!(shortcut(letter(b'0'), control), Some(Shortcut::Home));
        assert_eq!(shortcut(letter(b'1'), control), Some(Shortcut::View(1)));
        assert_eq!(shortcut(letter(b'9'), control), Some(Shortcut::View(9)));
        assert_eq!(shortcut(0x7A, plain), Some(Shortcut::FullScreen));
        assert_eq!(shortcut(0x1B, plain), Some(Shortcut::Escape));
        for (key, held) in [
            (0x74, plain),
            (0x74, control),
            (0x74, shift),
            (letter(b'R'), control),
            (
                letter(b'R'),
                Modifiers {
                    control: true,
                    shift: true,
                    ..plain
                },
            ),
            (0x25, alt),
            (0x27, alt),
            (0xA6, plain),
            (0xA7, plain),
            (0xA8, plain),
        ] {
            assert_eq!(shortcut(key, held), Some(Shortcut::Nothing), "{key:x}");
        }
        // Find, print, text size, copy, paste, moving by word, typing.
        for (key, held) in [
            (letter(b'F'), control),
            (letter(b'P'), control),
            (0xBB, control),
            (0xBD, control),
            (letter(b'C'), control),
            (letter(b'V'), control),
            (0x25, control),
            (0x25, plain),
            (letter(b'1'), plain),
            (letter(b'1'), alt_gr),
            (letter(b'0'), alt_gr),
            (letter(b'W'), alt_gr),
            (0x73, alt),
        ] {
            assert_eq!(shortcut(key, held), None, "{key:x}");
        }
    }
}
