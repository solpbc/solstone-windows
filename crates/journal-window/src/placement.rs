// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Where the journal window was left, and where it opens when the displays
//! have changed since.

use serde_json::{json, Value};

use crate::window_strip::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub span: Span,
    pub maximized: bool,
    /// The display's scale when it was left there.
    pub dpi: u32,
}

/// One display, without its taskbar. The first in a list is the main one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Display {
    pub work: Span,
    pub dpi: u32,
}

impl Span {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    /// A new window has no owner-chosen position to preserve off screen.
    pub fn fit_new(&self, work: Span, center: bool) -> Span {
        let width = self.width().min(work.width());
        let height = self.height().min(work.height());
        let (left, top) = if center {
            (
                work.left + (work.width() - width) / 2,
                work.top + (work.height() - height) / 2,
            )
        } else {
            (
                self.left.clamp(work.left, work.right - width),
                self.top.clamp(work.top, work.bottom - height),
            )
        };
        Span {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn overlap(&self, other: &Span) -> i64 {
        let width = self.right.min(other.right) - self.left.max(other.left);
        let height = self.bottom.min(other.bottom) - self.top.max(other.top);
        i64::from(width.max(0)) * i64::from(height.max(0))
    }
}

impl Placement {
    pub fn write(&self) -> Value {
        let Span {
            left,
            top,
            right,
            bottom,
        } = self.span;
        json!({"left": left, "top": top, "right": right, "bottom": bottom,
            "maximized": self.maximized, "dpi": self.dpi})
    }

    pub fn read(value: &Value) -> Option<Self> {
        let number = |key: &str| i32::try_from(value[key].as_i64()?).ok();
        let span = Span {
            left: number("left")?,
            top: number("top")?,
            right: number("right")?,
            bottom: number("bottom")?,
        };
        let sane = |v: i32| (-100_000..=100_000).contains(&v);
        let dpi = u32::try_from(value["dpi"].as_u64()?).ok()?;
        ([span.left, span.top, span.right, span.bottom]
            .into_iter()
            .all(sane)
            && span.width() > 0
            && span.height() > 0
            && (96..=960).contains(&dpi))
        .then(|| Self {
            span,
            maximized: value["maximized"].as_bool() == Some(true),
            dpi,
        })
    }

    /// The same place if the owner can still reach its strip there. Otherwise
    /// the nearest place where all of it shows.
    pub fn fit(&self, displays: &[Display]) -> Option<Self> {
        let on = displays
            .iter()
            .filter(|display| display.work.overlap(&self.span) > 0)
            .max_by_key(|display| display.work.overlap(&self.span));
        let display = on.or(displays.first())?;
        let work = display.work;
        let scaled =
            |size: i32| (i64::from(size) * i64::from(display.dpi) / i64::from(self.dpi)) as i32;
        let (mut width, mut height) = (scaled(self.span.width()), scaled(self.span.height()));
        // Its size is the owner's, also across two displays, while there is
        // room for it. A window snapped to an edge reaches a few pixels past
        // it, where Windows keeps the border that can't be seen.
        let border = crate::dashboard_lock::scale_px(16, display.dpi);
        let all = displays.iter().fold(work, |all, display| Span {
            left: all.left.min(display.work.left),
            top: all.top.min(display.work.top),
            right: all.right.max(display.work.right),
            bottom: all.bottom.max(display.work.bottom),
        });
        if on.is_none() || width > all.width() + border || height > all.height() + border {
            width = width.min(work.width());
            height = height.min(work.height());
        }
        let (left, top) = if on.is_none() {
            (
                work.left + (work.width() - width) / 2,
                work.top + (work.height() - height) / 2,
            )
        } else {
            // Enough of the strip to take hold of, clear of the buttons.
            let hold = crate::dashboard_lock::scale_px(240, display.dpi).min(width);
            (
                self.span
                    .left
                    .clamp(work.left + hold - width, work.right - hold),
                self.span
                    .top
                    .clamp(work.top, work.bottom - scaled(48).min(work.height())),
            )
        };
        Some(Self {
            span: Span {
                left,
                top,
                right: left + width,
                bottom: top + height,
            },
            maximized: self.maximized,
            dpi: display.dpi,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(left: i32, top: i32, width: i32, height: i32) -> Span {
        Span {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
    fn display(work: Span, dpi: u32) -> Display {
        Display { work, dpi }
    }
    fn at(span: Span) -> Placement {
        Placement {
            span,
            maximized: false,
            dpi: 96,
        }
    }

    #[test]
    fn new_windows_fit_the_work_area_in_physical_pixels() {
        for (scale, taskbar) in [(1.0, 48), (1.25, 60)] {
            let work = span(-1024, taskbar, 1024, 768 - taskbar);
            for (width, height, center) in [(1180, 760, false), (1100, 800, true)] {
                let outer = span(
                    -990,
                    10,
                    (f64::from(width) * scale) as i32,
                    (f64::from(height) * scale) as i32,
                );
                assert_eq!(outer.fit_new(work, center), work);
            }
        }
        let work = span(40, 0, 1880, 1040);
        let normal = span(60, 60, 1100, 800);
        assert_eq!(normal.fit_new(work, false), normal);
        assert_eq!(normal.fit_new(work, true), span(430, 120, 1100, 800));
        assert_eq!(
            span(900, 300, 1100, 800).fit_new(work, false),
            span(820, 240, 1100, 800)
        );
    }

    #[test]
    fn a_window_returns_to_where_it_was() {
        let main = display(span(0, 0, 1920, 1040), 96);
        let right = display(span(1920, 0, 2560, 1400), 96);
        for place in [
            span(300, 200, 700, 900),
            span(2200, 40, 1100, 800),
            // Partly off the side is the owner's own choice.
            span(-300, 200, 900, 700),
            // Snapped to the left half, and across both displays.
            span(-7, 0, 974, 1047),
            span(600, 100, 2800, 800),
        ] {
            assert_eq!(at(place).fit(&[main, right]), Some(at(place)));
        }
    }

    #[test]
    fn a_window_on_a_display_that_is_gone_comes_back_whole() {
        let main = display(span(0, 0, 1280, 680), 96);
        let back = at(span(2200, 40, 1600, 1200)).fit(&[main]).unwrap().span;
        assert_eq!(back, main.work);
        let back = at(span(-1500, -900, 800, 600)).fit(&[main]).unwrap().span;
        assert_eq!((back.width(), back.height()), (800, 600));
        assert_eq!(main.work.overlap(&back), 800 * 600);
    }

    #[test]
    fn a_window_too_large_for_what_is_left_of_the_displays_shrinks() {
        let main = display(span(0, 0, 1280, 680), 96);
        let back = at(span(0, 0, 1600, 1200)).fit(&[main]).unwrap().span;
        assert_eq!(back, main.work);
    }

    #[test]
    fn its_strip_can_always_be_reached() {
        let main = display(span(0, 40, 1920, 1040), 96);
        for place in [
            span(300, -500, 900, 700),
            span(-890, 200, 900, 700),
            span(1910, 1070, 900, 700),
        ] {
            let back = at(place).fit(&[main]).unwrap().span;
            assert!(back.top >= main.work.top && back.top < main.work.bottom);
            let strip = span(back.left, back.top, back.width() - 138, 32);
            assert!(main.work.overlap(&strip) >= 100 * 32, "{back:?}");
        }
    }

    #[test]
    fn a_new_scale_keeps_the_size_the_owner_sees() {
        let main = display(span(0, 0, 3840, 2100), 192);
        let back = at(span(100, 100, 800, 600)).fit(&[main]).unwrap();
        assert_eq!((back.span.width(), back.span.height()), (1600, 1200));
        assert_eq!(back.dpi, 192);
    }

    #[test]
    fn only_a_whole_record_is_used() {
        let place = Placement {
            maximized: true,
            ..at(span(10, 20, 700, 500))
        };
        assert_eq!(Placement::read(&place.write()), Some(place));
        assert_eq!(Placement::read(&json!({"left": 1})), None);
        assert_eq!(Placement::read(&at(span(10, 20, 0, 500)).write()), None);
    }
}
