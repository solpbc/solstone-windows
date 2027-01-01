// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Direct2D schematic renderer for the four Windows `how glow works` scenes
//! and the header pause/play glyph. All device-dependent brushes and layers
//! are created per draw call so `D2DERR_RECREATE_TARGET` recovery stays valid,
//! and viewBox coordinates map in Rust so the render target transform stays
//! identity.

use crate::glow_guide::{
    aspect_fit, clamp01, ease_in_out, ease_out, inv, is_typing, lerp, GuidePalette, GuideScene,
    GuideSky, RectF, Rgba, GUIDE_VIEWBOX_H, GUIDE_VIEWBOX_W,
};
use std::mem::ManuallyDrop;
use windows::{
    core::{w, Interface},
    Win32::Graphics::{
        Direct2D::{
            Common::{
                D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
                D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D_RECT_F,
                D2D_SIZE_F,
            },
            ID2D1DCRenderTarget, ID2D1Factory, ID2D1Geometry, ID2D1PathGeometry,
            ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
            D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
            D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
            D2D1_ROUNDED_RECT, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
        },
        DirectWrite::{
            IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        },
    },
};

pub fn to_color_f(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c.hex >> 16) & 0xff) as f32 / 255.0,
        g: ((c.hex >> 8) & 0xff) as f32 / 255.0,
        b: (c.hex & 0xff) as f32 / 255.0,
        a: c.alpha.clamp(0.0, 1.0),
    }
}

macro_rules! v2 {
    ($x:expr, $y:expr) => {{
        let mut p = D2D1_ELLIPSE::default().point;
        p.X = $x;
        p.Y = $y;
        p
    }};
}

struct Stage<'a> {
    factory: &'a ID2D1Factory,
    dwrite: &'a IDWriteFactory,
    rt: &'a ID2D1DCRenderTarget,
    round_cap: &'a ID2D1StrokeStyle,
    round_join: &'a ID2D1StrokeStyle,
    ox: f32,
    oy: f32,
    s: f32,
}

impl<'a> Stage<'a> {
    fn x(&self, vx: f32) -> f32 {
        self.ox + vx * self.s
    }

    fn y(&self, vy: f32) -> f32 {
        self.oy + vy * self.s
    }

    fn r(&self, vx: f32, vy: f32, vw: f32, vh: f32) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x(vx),
            top: self.y(vy),
            right: self.x(vx + vw),
            bottom: self.y(vy + vh),
        }
    }

    fn rr(&self, vx: f32, vy: f32, vw: f32, vh: f32, rad: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: self.r(vx, vy, vw, vh),
            radiusX: rad * self.s,
            radiusY: rad * self.s,
        }
    }

    fn ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE {
        D2D1_ELLIPSE {
            point: v2!(self.x(cx), self.y(cy)),
            radiusX: rx * self.s,
            radiusY: ry * self.s,
        }
    }

    unsafe fn brush(&self, color: Rgba) -> Result<ID2D1SolidColorBrush, String> {
        self.rt
            .CreateSolidColorBrush(&to_color_f(color), None)
            .map_err(|_| "d2d_brush".into())
    }

    unsafe fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: Rgba) -> Result<(), String> {
        if color.alpha <= 0.001 || w <= 0.0 || h <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        self.rt.FillRectangle(&self.r(x, y, w, h), &b);
        Ok(())
    }

    unsafe fn fill_rr(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        color: Rgba,
    ) -> Result<(), String> {
        if color.alpha <= 0.001 || w <= 0.0 || h <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        self.rt.FillRoundedRectangle(&self.rr(x, y, w, h, rad), &b);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn stroke_rr(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        sw: f32,
        color: Rgba,
    ) -> Result<(), String> {
        if color.alpha <= 0.001 || w <= 0.0 || h <= 0.0 || sw <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        self.rt
            .DrawRoundedRectangle(&self.rr(x, y, w, h, rad), &b, sw * self.s, None);
        Ok(())
    }

    unsafe fn fill_circle(&self, cx: f32, cy: f32, rad: f32, color: Rgba) -> Result<(), String> {
        if color.alpha <= 0.001 || rad <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        self.rt.FillEllipse(&self.ellipse(cx, cy, rad, rad), &b);
        Ok(())
    }

    unsafe fn stroke_circle(
        &self,
        cx: f32,
        cy: f32,
        rad: f32,
        sw: f32,
        color: Rgba,
    ) -> Result<(), String> {
        if color.alpha <= 0.001 || rad <= 0.0 || sw <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        self.rt
            .DrawEllipse(&self.ellipse(cx, cy, rad, rad), &b, sw * self.s, None);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        sw: f32,
        color: Rgba,
        rounded: bool,
    ) -> Result<(), String> {
        if color.alpha <= 0.001 || sw <= 0.0 {
            return Ok(());
        }
        let b = self.brush(color)?;
        if rounded {
            self.rt.DrawLine(
                v2!(self.x(x1), self.y(y1)),
                v2!(self.x(x2), self.y(y2)),
                &b,
                sw * self.s,
                self.round_cap,
            );
        } else {
            self.rt.DrawLine(
                v2!(self.x(x1), self.y(y1)),
                v2!(self.x(x2), self.y(y2)),
                &b,
                sw * self.s,
                None,
            );
        }
        Ok(())
    }

    unsafe fn with_rounded_clip(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        body: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let rr = self.rr(x, y, w, h, rad);
        let mask = self
            .factory
            .CreateRoundedRectangleGeometry(&rr)
            .map_err(|_| "d2d_mask")?;
        let mask_geom: ID2D1Geometry = mask.cast().map_err(|_| "d2d_mask_cast")?;
        let layer = self.rt.CreateLayer(None).map_err(|_| "d2d_layer")?;

        let mut identity = D2D1_LAYER_PARAMETERS::default().maskTransform;
        identity.M11 = 1.0;
        identity.M22 = 1.0;
        let bounds = D2D_RECT_F {
            left: rr.rect.left - 1.0,
            top: rr.rect.top - 1.0,
            right: rr.rect.right + 1.0,
            bottom: rr.rect.bottom + 1.0,
        };
        let mut params = D2D1_LAYER_PARAMETERS {
            contentBounds: bounds,
            geometricMask: ManuallyDrop::new(Some(mask_geom)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: identity,
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        self.rt.PushLayer(&params, &layer);
        // SAFETY: `PushLayer` has already retained/copied what it needs; drop our
        // `ManuallyDrop` handle now so the COM reference does not leak per frame.
        ManuallyDrop::drop(&mut params.geometricMask);
        let res = body();
        self.rt.PopLayer();
        res
    }

    unsafe fn draw_desktop_shell(
        &self,
        cx: f32,
        cy: f32,
        w: f32,
        h: f32,
        p: &GuidePalette,
        screen: impl FnOnce(f32, f32, f32, f32) -> Result<(), String>,
    ) -> Result<(), String> {
        let x = cx - w * 0.5;
        let y = cy - h * 0.5;
        let r = 8.0;
        self.fill_rr(
            cx - 12.0,
            y + h + 2.5,
            24.0,
            6.0,
            1.0,
            p.bezel_stroke.with_alpha(0.35),
        )?;
        self.fill_rr(
            cx - 26.0,
            y + h + 8.0,
            52.0,
            2.6,
            1.3,
            p.bezel_stroke.with_alpha(0.5),
        )?;
        self.fill_rr(x - 2.5, y - 2.5, w + 5.0, h + 5.0, r + 2.0, p.bezel)?;
        self.stroke_rr(
            x - 2.5,
            y - 2.5,
            w + 5.0,
            h + 5.0,
            r + 2.0,
            2.0,
            p.bezel_stroke,
        )?;
        self.with_rounded_clip(x, y, w, h, r, || screen(x, y, w, h))
    }

    /// Every scene paints its glow screen through here.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_sky(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        p: &GuidePalette,
        sky: GuideSky,
        opacity: f32,
        ripple_phase: f32,
        max_r: f32,
    ) -> Result<(), String> {
        match sky {
            GuideSky::Day => self.draw_day_sky(x, y, w, h, p, opacity, ripple_phase, max_r),
            GuideSky::Night => self.draw_night_sky(x, y, w, h, p, opacity),
        }
    }

    /// A text-free notice: a long bar for the message and a short one for the way out.
    unsafe fn draw_access_notice(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        opacity: f32,
    ) -> Result<(), String> {
        let op = clamp01(opacity);
        if op <= 0.001 {
            return Ok(());
        }
        self.fill_rr(x, y, w, h, 4.0, Rgba::new(0x1E1916, 0.92 * op))?;
        self.stroke_rr(x, y, w, h, 4.0, 0.9, Rgba::new(0x514840, op))?;
        let inner = w - 10.0;
        let action = (inner * 0.30).max(8.0);
        let message = (inner - action - 4.5).max(8.0);
        let bar_y = y + (h - 2.4) * 0.5;
        self.fill_rr(
            x + 5.0,
            bar_y,
            message,
            2.4,
            1.2,
            Rgba::new(0xFCF3E4, 0.85 * op),
        )?;
        self.fill_rr(
            x + 5.0 + message + 4.5,
            bar_y,
            action,
            2.4,
            1.2,
            Rgba::new(0xF2A451, 0.95 * op),
        )
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_day_sky(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        p: &GuidePalette,
        opacity: f32,
        ripple_phase: f32,
        max_r: f32,
    ) -> Result<(), String> {
        let op = clamp01(opacity);
        if op <= 0.001 {
            return Ok(());
        }
        self.fill_rect(x, y, w, h, p.day_bg.with_alpha(op))?;

        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_color_f(p.day_wash_a.with_alpha(op)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.56,
                color: to_color_f(p.day_wash_b.with_alpha(op)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_color_f(Rgba::new(0xFEFCF7, 0.0)),
            },
        ];
        let stop_col = self
            .rt
            .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            .map_err(|_| "d2d_stops")?;
        let rg_props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: v2!(self.x(x + w * 0.5), self.y(y + h * 0.46)),
            gradientOriginOffset: v2!(0.0, 0.0),
            radiusX: w * 0.62 * self.s,
            radiusY: h * 0.62 * self.s,
        };
        let rg_brush = self
            .rt
            .CreateRadialGradientBrush(&rg_props, None, &stop_col)
            .map_err(|_| "d2d_rg")?;
        self.rt.FillRectangle(&self.r(x, y, w, h), &rg_brush);

        const STARS: &[(f32, f32, f32)] = &[
            (0.22, 0.28, 1.6),
            (0.74, 0.24, 1.3),
            (0.32, 0.68, 1.4),
            (0.78, 0.72, 1.7),
            (0.18, 0.56, 1.1),
            (0.62, 0.34, 1.1),
            (0.54, 0.78, 1.2),
        ];
        for &(fx, fy, rad) in STARS {
            self.fill_circle(
                x + w * fx,
                y + h * fy,
                rad,
                p.day_star.with_alpha(0.42 * op),
            )?;
        }

        for &(ph, sw) in &[(ripple_phase, 1.5), (ripple_phase - 0.34, 1.2)] {
            if ph > 0.0 && ph < 1.0 {
                let rad = 6.0 + ease_out(ph) * (max_r - 6.0);
                let a = (ph * std::f32::consts::PI).sin() * 0.62 * op;
                self.stroke_circle(
                    x + w * 0.5,
                    y + h * 0.5,
                    rad,
                    sw,
                    p.day_ripple.with_alpha(a),
                )?;
            }
        }
        Ok(())
    }

    unsafe fn draw_night_sky(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        p: &GuidePalette,
        opacity: f32,
    ) -> Result<(), String> {
        let op = clamp01(opacity);
        if op <= 0.001 {
            return Ok(());
        }
        self.fill_rect(x, y, w, h, p.night_bg.with_alpha(op))?;
        const STARS: &[(f32, f32, f32, f32)] = &[
            (0.16, 0.20, 1.10, 0.55),
            (0.34, 0.14, 0.90, 0.40),
            (0.68, 0.18, 1.20, 0.60),
            (0.84, 0.28, 0.95, 0.45),
            (0.20, 0.44, 1.00, 0.38),
            (0.82, 0.52, 1.10, 0.50),
            (0.28, 0.72, 0.90, 0.40),
            (0.72, 0.76, 1.00, 0.45),
        ];
        for &(fx, fy, rad, sop) in STARS {
            self.fill_circle(
                x + w * fx,
                y + h * fy,
                rad,
                p.night_star.with_alpha(sop * op),
            )?;
        }
        Ok(())
    }

    unsafe fn draw_sun_mark(&self, cx: f32, cy: f32, size: f32, color: Rgba) -> Result<(), String> {
        // Ten-ray sun beams matching the canonical 32x32 brand mark (bounds 2.5..29.5).
        #[allow(clippy::type_complexity)]
        const BEAMS: &[((f32, f32), (f32, f32), (f32, f32), (f32, f32), (f32, f32))] = &[
            (
                (16.0, 2.5),
                (17.058, 5.008),
                (18.59, 7.257),
                (13.41, 7.257),
                (14.942, 5.008),
            ),
            (
                (23.935, 5.078),
                (23.317, 7.729),
                (23.234, 10.449),
                (19.044, 7.405),
                (21.605, 6.485),
            ),
            (
                (28.839, 11.828),
                (26.781, 13.609),
                (25.115, 15.761),
                (23.514, 10.835),
                (26.127, 11.597),
            ),
            (
                (28.839, 20.172),
                (26.127, 20.403),
                (23.514, 21.165),
                (25.115, 16.239),
                (26.781, 18.391),
            ),
            (
                (23.935, 26.922),
                (21.605, 25.515),
                (19.044, 24.595),
                (23.234, 21.551),
                (23.317, 24.271),
            ),
            (
                (16.0, 29.5),
                (14.942, 26.992),
                (13.41, 24.743),
                (18.59, 24.743),
                (17.058, 26.992),
            ),
            (
                (8.065, 26.922),
                (8.683, 24.271),
                (8.766, 21.551),
                (12.956, 24.595),
                (10.395, 25.515),
            ),
            (
                (3.161, 20.172),
                (5.219, 18.391),
                (6.885, 16.239),
                (8.486, 21.165),
                (5.873, 20.403),
            ),
            (
                (3.161, 11.828),
                (5.873, 11.597),
                (8.486, 10.835),
                (6.885, 15.761),
                (5.219, 13.609),
            ),
            (
                (8.065, 5.078),
                (10.395, 6.485),
                (12.956, 7.405),
                (8.766, 10.449),
                (8.683, 7.729),
            ),
        ];
        let k = size / 27.0;
        let map = |(mx, my): (f32, f32)| {
            v2!(
                self.x(cx - size * 0.5 + (mx - 2.5) * k),
                self.y(cy - size * 0.5 + (my - 2.5) * k)
            )
        };
        let arc_r = 9.118 * k * self.s;
        let path: ID2D1PathGeometry = self.factory.CreatePathGeometry().map_err(|_| "d2d_path")?;
        let sink = path.Open().map_err(|_| "d2d_sink")?;
        for &(tip, c1, p1, p2, c2) in BEAMS {
            sink.BeginFigure(map(tip), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: map(c1),
                point2: map(p1),
            });
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: map(p2),
                size: D2D_SIZE_F {
                    width: arc_r,
                    height: arc_r,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: map(c2),
                point2: map(tip),
            });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        sink.Close().map_err(|_| "d2d_sink_close")?;
        let brush = self.brush(color)?;
        self.rt.FillGeometry(&path, &brush, None);
        self.stroke_circle(cx, cy, 6.5 * k, 2.0 * k, color)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_cursor(
        &self,
        cx: f32,
        cy: f32,
        opacity: f32,
        scale: f32,
        rip_phase: f32,
        on_night: bool,
        p: &GuidePalette,
    ) -> Result<(), String> {
        let op = clamp01(opacity);
        if op <= 0.001 {
            return Ok(());
        }
        if rip_phase > 0.0 && rip_phase < 1.0 {
            let rad = 2.0 + ease_out(rip_phase) * 12.0;
            let a = (1.0 - rip_phase) * 0.72 * op;
            let stroke = if on_night {
                p.touch_stroke_night
            } else {
                p.touch_stroke_day
            };
            self.stroke_circle(cx, cy, rad, 1.5, stroke.with_alpha(a))?;
        }
        const VERTS: &[(f32, f32)] = &[
            (0.0, 0.0),
            (0.0, 12.2),
            (3.1, 9.5),
            (5.3, 14.1),
            (7.1, 13.2),
            (4.9, 8.7),
            (8.8, 8.6),
        ];
        let map = |(vx, vy): (f32, f32)| v2!(self.x(cx + vx * scale), self.y(cy + vy * scale));
        let path: ID2D1PathGeometry = self.factory.CreatePathGeometry().map_err(|_| "d2d_path")?;
        let sink = path.Open().map_err(|_| "d2d_sink")?;
        sink.BeginFigure(map(VERTS[0]), D2D1_FIGURE_BEGIN_FILLED);
        let rest = [
            map(VERTS[1]),
            map(VERTS[2]),
            map(VERTS[3]),
            map(VERTS[4]),
            map(VERTS[5]),
            map(VERTS[6]),
        ];
        sink.AddLines(&rest);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().map_err(|_| "d2d_sink_close")?;
        let fill = self.brush(p.cursor_fill.with_alpha(op))?;
        let stroke = self.brush(p.cursor_stroke.with_alpha(op))?;
        self.rt.FillGeometry(&path, &fill, None);
        self.rt
            .DrawGeometry(&path, &stroke, 1.25 * self.s, self.round_join);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_keycap(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        pressed: f32,
        p: &GuidePalette,
    ) -> Result<(), String> {
        let pr = clamp01(pressed);
        let dy = pr * 2.0;
        let hit = pr > 0.35;
        self.fill_rr(
            x,
            y + 2.5,
            w,
            h,
            4.5,
            p.key_bevel.with_alpha(1.0 - pr * 0.55),
        )?;
        self.fill_rr(
            x,
            y + dy,
            w,
            h,
            4.5,
            if hit { p.key_hit_bg } else { p.key_bg },
        )?;
        self.stroke_rr(
            x,
            y + dy,
            w,
            h,
            4.5,
            1.1,
            if hit { p.key_hit_stroke } else { p.key_stroke },
        )?;
        if !label.is_empty() {
            let font_size = (if label.len() > 2 { 8.5 } else { 10.5 }) * self.s;
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    font_size.max(5.0),
                    w!(""),
                )
                .map_err(|_| "dwrite_key_fmt")?;
            let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let wide: Vec<u16> = label.encode_utf16().collect();
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, &fmt, (w * self.s).max(1.0), (h * self.s).max(1.0))
                .map_err(|_| "dwrite_key_layout")?;
            let ink = self.brush(if hit { p.key_hit_ink } else { p.key_ink })?;
            self.rt.DrawTextLayout(
                v2!(self.x(x), self.y(y + dy)),
                &layout,
                &ink,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
        Ok(())
    }

    unsafe fn draw_keycap_row(
        &self,
        cx: f32,
        y: f32,
        labels: &[&str],
        p: &GuidePalette,
    ) -> Result<(), String> {
        let h = 20.0;
        let gap = 5.0;
        let key_w = |l: &str| {
            if l.len() >= 6 {
                46.0
            } else if l.len() >= 4 {
                34.0
            } else if l.len() == 3 {
                28.0
            } else {
                22.0
            }
        };
        let total: f32 = labels.iter().map(|l| key_w(l)).sum::<f32>()
            + gap * (labels.len().saturating_sub(1)) as f32;
        let mut cur = cx - total * 0.5;
        for &l in labels {
            let w = key_w(l);
            self.draw_keycap(cur, y, w, h, l, 0.0, p)?;
            cur += w + gap;
        }
        Ok(())
    }

    /// External schematic mic-state pip drawn outside the device frame.
    unsafe fn draw_mic_pip(
        &self,
        cx: f32,
        cy: f32,
        muted: bool,
        p: &GuidePalette,
    ) -> Result<(), String> {
        self.fill_rr(
            cx - 14.0,
            cy - 10.0,
            28.0,
            20.0,
            10.0,
            if muted { p.pip_bg } else { p.pip_on_bg },
        )?;
        self.stroke_rr(
            cx - 14.0,
            cy - 10.0,
            28.0,
            20.0,
            10.0,
            1.2,
            if muted { p.pip_stroke } else { p.pip_on_stroke },
        )?;
        let col = if muted { p.pip_off_ink } else { p.pip_on_ink };
        self.fill_rr(cx - 2.3, cy - 5.2, 4.6, 7.4, 2.3, col)?;
        let path: ID2D1PathGeometry = self.factory.CreatePathGeometry().map_err(|_| "d2d_path")?;
        let sink = path.Open().map_err(|_| "d2d_sink")?;
        sink.BeginFigure(
            v2!(self.x(cx - 4.4), self.y(cy - 0.5)),
            D2D1_FIGURE_BEGIN_HOLLOW,
        );
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: v2!(self.x(cx + 4.4), self.y(cy - 0.5)),
            size: D2D_SIZE_F {
                width: 4.4 * self.s,
                height: 4.4 * self.s,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close().map_err(|_| "d2d_sink_close")?;
        let b = self.brush(col)?;
        self.rt
            .DrawGeometry(&path, &b, 1.3 * self.s, self.round_cap);
        self.line(cx, cy + 3.9, cx, cy + 6.0, 1.3, col, true)?;
        if muted {
            self.line(
                cx - 5.8,
                cy + 5.6,
                cx + 5.8,
                cy - 5.6,
                1.6,
                p.pip_off_ink,
                true,
            )?;
        }
        Ok(())
    }
}

pub struct DrawCtx<'a> {
    pub factory: &'a ID2D1Factory,
    pub dwrite: &'a IDWriteFactory,
    pub rt: &'a ID2D1DCRenderTarget,
    pub round_cap: &'a ID2D1StrokeStyle,
    pub round_join: &'a ID2D1StrokeStyle,
}

/// Render one of the four Windows desktop scenes centered via aspect-fit inside `stage`.
///
/// # Safety
/// Must be called between `BeginDraw` and `EndDraw` on the STA render target.
pub unsafe fn draw_scene(
    ctx: &DrawCtx<'_>,
    scene: GuideScene,
    stage: RectF,
    t: f32,
    is_static: bool,
    mic_refused: bool,
    p: &GuidePalette,
) -> Result<(), String> {
    let (ox, oy, s) = aspect_fit(GUIDE_VIEWBOX_W, GUIDE_VIEWBOX_H, stage);
    if s <= 0.0 {
        return Ok(());
    }
    let st = Stage {
        factory: ctx.factory,
        dwrite: ctx.dwrite,
        rt: ctx.rt,
        round_cap: ctx.round_cap,
        round_join: ctx.round_join,
        ox,
        oy,
        s,
    };
    let t = clamp01(t);
    match scene {
        GuideScene::OpenWindows => draw_open_windows(&st, t, is_static, mic_refused, p),
        GuideScene::ModeType => draw_mode_type(&st, t, is_static, mic_refused, p),
        GuideScene::ModeVoice => draw_mode_voice(&st, t, is_static, mic_refused, p),
        GuideScene::CloseDesktop => draw_close_desktop(&st, t, is_static, mic_refused, p),
    }
}

unsafe fn draw_open_windows(
    st: &Stage<'_>,
    t: f32,
    is_static: bool,
    mic_refused: bool,
    p: &GuidePalette,
) -> Result<(), String> {
    let (sx, sy, sw, sh) = (120.0 - 87.0, 74.0 - 54.0, 174.0, 108.0);
    let bar_h = 14.0;
    let bar_y = sy + sh - bar_h;
    let sun_x = sx + sw - 18.0;
    let sun_y = bar_y + bar_h * 0.5;
    let (mw, mh) = (54.0, 34.0);
    let mx = sx + sw - mw - 6.0;
    let my = bar_y - mh - 3.0;
    let row_cx = mx + mw * 0.52;
    let row_cy = my + 8.0;

    let (menu_op, row_hit_op, halo_op, glow_op, rip_ph, cur_x, cur_y, cur_op, cur_scale, cur_rip) =
        if is_static {
            (1.0, 1.0, 1.0, 0.0, 0.0, row_cx, row_cy, 1.0, 0.96, 0.35)
        } else {
            let move1 = ease_in_out(inv(t, 0.08, 0.22));
            let click1 = inv(t, 0.22, 0.30);
            let menu_in = ease_out(inv(t, 0.24, 0.30));
            let move2 = ease_in_out(inv(t, 0.30, 0.39));
            let click2 = inv(t, 0.39, 0.46);
            let open_glow = ease_out(inv(t, 0.43, 0.52));
            let reset = ease_in_out(inv(t, 0.82, 0.90));
            let start_x = sx + sw * 0.55;
            let start_y = sy + sh * 0.52;
            let cx = lerp(lerp(start_x, sun_x, move1), row_cx, move2);
            let cy = lerp(lerp(start_y, sun_y, move1), row_cy, move2);
            let dip = if (click1 > 0.0 && click1 < 0.5) || (click2 > 0.0 && click2 < 0.5) {
                0.88
            } else {
                1.0
            };
            let cop = ease_out(inv(t, 0.05, 0.12)) * (1.0 - open_glow * 0.85) * (1.0 - reset);
            (
                menu_in * (1.0 - open_glow),
                ease_out(inv(t, 0.34, 0.40)),
                menu_in * (1.0 - open_glow),
                open_glow * (1.0 - reset),
                inv(t, 0.48, 0.82),
                cx,
                cy,
                cop,
                dip,
                if click2 > 0.0 { click2 } else { click1 },
            )
        };

    st.draw_desktop_shell(120.0, 74.0, sw, sh, p, |x, y, w, h| {
        st.fill_rect(x, y, w, h, p.desk_bg)?;
        st.fill_rr(x + 28.0, y + 22.0, 102.0, 64.0, 5.0, p.desk_win)?;
        st.stroke_rr(x + 28.0, y + 22.0, 102.0, 64.0, 5.0, 1.0, p.desk_win_stroke)?;
        st.fill_rr(x + 36.0, y + 32.0, 32.0, 4.0, 2.0, p.home_tile)?;
        st.fill_rr(x + 36.0, y + 42.0, 84.0, 22.0, 3.0, p.home_tile_2)?;

        // Bottom Windows taskbar + system tray sun icon.
        st.fill_rect(x, bar_y, w, bar_h, p.bar_bg)?;
        st.line(x, bar_y, x + w, bar_y, 0.9, p.bar_stroke, false)?;
        st.fill_circle(sun_x, sun_y, 6.5, p.menu_hit.with_alpha(halo_op))?;
        st.draw_sun_mark(sun_x, sun_y, 9.5, p.ink)?;

        if menu_op > 0.001 {
            st.fill_rr(mx, my, mw, mh, 4.5, p.menu_bg.with_alpha(menu_op))?;
            st.stroke_rr(mx, my, mw, mh, 4.5, 1.0, p.menu_stroke.with_alpha(menu_op))?;
            st.fill_rr(
                mx + 3.0,
                my + 3.0,
                mw - 6.0,
                10.0,
                2.5,
                p.menu_hit.with_alpha(menu_op * row_hit_op),
            )?;
            st.fill_rr(
                mx + 7.0,
                my + 6.5,
                30.0,
                3.0,
                1.5,
                p.menu_hit_bar.with_alpha(menu_op),
            )?;
            st.line(
                mx + 5.0,
                my + 16.0,
                mx + mw - 5.0,
                my + 16.0,
                0.7,
                p.bar_stroke.with_alpha(menu_op),
                false,
            )?;
            st.fill_rr(
                mx + 7.0,
                my + 20.0,
                22.0,
                2.8,
                1.4,
                p.menu_bar.with_alpha(0.7 * menu_op),
            )?;
            st.fill_rr(
                mx + 7.0,
                my + 26.0,
                32.0,
                2.8,
                1.4,
                p.menu_bar.with_alpha(0.55 * menu_op),
            )?;
        }

        if glow_op > 0.001 {
            let sky = GuideScene::OpenWindows.sky(t, is_static, mic_refused);
            st.draw_sky(x, y, w, h, p, sky, glow_op, rip_ph, 54.0)?;
        }
        Ok(())
    })?;

    st.draw_cursor(cur_x, cur_y, cur_op, cur_scale, cur_rip, false, p)?;
    st.draw_keycap_row(120.0, 148.0, &["Ctrl", "G"], p)
}

unsafe fn draw_mode_type(
    st: &Stage<'_>,
    t: f32,
    is_static: bool,
    mic_refused: bool,
    p: &GuidePalette,
) -> Result<(), String> {
    let is_night = is_static || is_typing(t);
    let night_op = if is_static {
        1.0
    } else if is_night {
        1.0 - inv(t, 0.80, 0.86)
    } else {
        0.0
    };
    let day_rip = if !is_night { inv(t, 0.0, 0.28) } else { 0.0 };

    // Voice, or a night already there when the microphone is refused.
    let base = if mic_refused {
        GuideSky::Night
    } else {
        GuideSky::Day
    };
    st.draw_desktop_shell(120.0, 74.0, 174.0, 108.0, p, |x, y, w, h| {
        st.draw_sky(x, y, w, h, p, base, 1.0, day_rip, 52.0)?;
        if night_op > 0.001 {
            st.draw_night_sky(x, y, w, h, p, night_op)?;
            if is_static {
                st.fill_rr(92.0, 66.0, 56.0, 4.0, 2.0, p.night_text.with_alpha(0.9))?;
                st.fill_rr(104.0, 76.0, 32.0, 4.0, 2.0, p.night_text.with_alpha(0.72))?;
                st.fill_rr(139.0, 74.0, 1.5, 9.0, 0.75, p.night_text)?;
            } else {
                let w1 = ease_out(inv(t, 0.30, 0.48)) * 68.0;
                let w2 = ease_out(inv(t, 0.50, 0.64)) * 44.0;
                let on2 = w2 > 0.5;
                let cx = if on2 {
                    120.0 + w2 * 0.5 + 2.0
                } else {
                    120.0 + w1 * 0.5 + 2.0
                };
                let cy = if on2 { 74.0 } else { 64.0 };
                let rph = inv(t, 0.34, 0.58);
                let nrip_a = (rph * std::f32::consts::PI).sin() * 0.42 * night_op;
                if nrip_a > 0.001 {
                    st.stroke_circle(
                        cx,
                        cy + 4.0,
                        4.0 + ease_out(rph) * 34.0,
                        1.2,
                        p.night_ripple.with_alpha(nrip_a),
                    )?;
                }
                st.fill_rr(
                    120.0 - w1 * 0.5,
                    66.0,
                    w1,
                    4.0,
                    2.0,
                    p.night_text.with_alpha(0.9 * night_op),
                )?;
                st.fill_rr(
                    120.0 - w2 * 0.5,
                    76.0,
                    w2,
                    4.0,
                    2.0,
                    p.night_text.with_alpha(0.72 * night_op),
                )?;
                let caret_a = if (t * 40.0).sin() > -0.25 { 0.95 } else { 0.2 };
                st.fill_rr(
                    cx,
                    cy,
                    1.5,
                    9.0,
                    0.75,
                    p.night_text.with_alpha(caret_a * night_op),
                )?;
            }
        }
        Ok(())
    })?;

    let (k1, k2, k3) = if is_static {
        (0.0, 0.95, 0.0)
    } else if is_night {
        (
            (inv(t, 0.30, 0.40) * std::f32::consts::PI).sin(),
            (inv(t, 0.40, 0.50) * std::f32::consts::PI).sin(),
            (inv(t, 0.50, 0.60) * std::f32::consts::PI).sin(),
        )
    } else {
        (0.0, 0.0, 0.0)
    };
    st.draw_keycap(86.0, 148.0, 20.0, 18.0, "", k1, p)?;
    st.draw_keycap(110.0, 148.0, 20.0, 18.0, "", k2, p)?;
    st.draw_keycap(134.0, 148.0, 20.0, 18.0, "", k3, p)?;
    st.draw_mic_pip(194.0, 157.0, is_night || mic_refused, p)?;

    if !is_static {
        let m = ease_in_out(inv(t, 0.14, 0.25));
        let click = inv(t, 0.25, 0.33);
        let cop = ease_out(inv(t, 0.10, 0.16)) * (1.0 - ease_out(inv(t, 0.32, 0.40)));
        let dip = if click > 0.0 && click < 0.45 {
            0.88
        } else {
            1.0
        };
        st.draw_cursor(
            lerp(154.0, 120.0, m),
            lerp(96.0, 72.0, m),
            cop,
            dip,
            click,
            is_night || mic_refused,
            p,
        )?;
    }
    Ok(())
}

unsafe fn draw_mode_voice(
    st: &Stage<'_>,
    t: f32,
    is_static: bool,
    mic_refused: bool,
    p: &GuidePalette,
) -> Result<(), String> {
    let (sx, sy, sw, sh) = (120.0 - 87.0, 74.0 - 54.0, 174.0, 108.0);
    let scene = GuideScene::ModeVoice;
    let is_day = scene.sky(t, is_static, mic_refused) == GuideSky::Day;
    let show_night = !is_day;
    let edge_op = if is_static {
        0.78
    } else if is_day {
        0.0
    } else if mic_refused {
        // Refused, the edge cue answers the click and gives way to the notice.
        ease_out(inv(t, 0.14, 0.24)) * (1.0 - ease_out(inv(t, 0.38, 0.46))) * 0.82
    } else {
        ease_out(inv(t, 0.14, 0.24)) * 0.82
    };
    let day_rip = if is_day { inv(t, 0.35, 0.78) } else { 0.0 };

    let base = if mic_refused {
        GuideSky::Night
    } else {
        GuideSky::Day
    };
    st.draw_desktop_shell(120.0, 74.0, sw, sh, p, |x, y, w, h| {
        st.draw_sky(x, y, w, h, p, base, 1.0, day_rip, 54.0)?;
        if show_night {
            st.draw_night_sky(x, y, w, h, p, 1.0)?;
            st.fill_rr(90.0, 66.0, 60.0, 4.0, 2.0, p.night_text.with_alpha(0.85))?;
            st.fill_rr(102.0, 76.0, 36.0, 4.0, 2.0, p.night_text.with_alpha(0.68))?;
            if edge_op > 0.001 {
                st.stroke_rr(
                    x + 8.0,
                    y + 8.0,
                    w - 16.0,
                    h - 16.0,
                    4.0,
                    16.0,
                    p.edge_glow.with_alpha(edge_op),
                )?;
            }
        }
        if scene.shows_access_notice(t, is_static, mic_refused) {
            let opacity = if is_static {
                1.0
            } else {
                ease_out(inv(t, 0.38, 0.46)) * (1.0 - ease_out(inv(t, 0.72, 0.80)))
            };
            st.draw_access_notice(x + w * 0.5 - 36.0, y + 8.0, 72.0, 14.0, opacity)?;
        }
        Ok(())
    })?;

    st.draw_keycap_row(108.0, 148.0, &["Ctrl", "Shift", "M"], p)?;
    // Static preview keeps the unmuted pip as the visual cue for returning to voice,
    // unless there is no voice to return to.
    let muted = if is_static { mic_refused } else { !is_day };
    st.draw_mic_pip(194.0, 157.0, muted, p)?;

    if is_static {
        st.draw_cursor(sx + 11.0, sy + sh * 0.48, 1.0, 0.94, 0.35, true, p)?;
    } else {
        let m = ease_in_out(inv(t, 0.16, 0.30));
        let click = inv(t, 0.30, 0.38);
        let cop = ease_out(inv(t, 0.10, 0.18)) * (1.0 - ease_out(inv(t, 0.42, 0.52)));
        let dip = if click > 0.0 && click < 0.45 {
            0.88
        } else {
            1.0
        };
        st.draw_cursor(
            lerp(sx + 56.0, sx + 10.0, m),
            lerp(sy + 66.0, sy + 54.0, m),
            cop,
            dip,
            click,
            !is_day,
            p,
        )?;
    }
    Ok(())
}

unsafe fn draw_close_desktop(
    st: &Stage<'_>,
    t: f32,
    is_static: bool,
    mic_refused: bool,
    p: &GuidePalette,
) -> Result<(), String> {
    let (sx, sy, sw, sh) = (120.0 - 87.0, 74.0 - 54.0, 174.0, 108.0);
    let bx = sx + sw - 13.0;
    let by = sy + 13.0;

    let (glow_op, btn_op, rip_ph, cur_x, cur_y, cur_op, cur_scale, cur_rip) = if is_static {
        (1.0, 1.0, 0.0, bx, by, 1.0, 0.94, 0.3)
    } else {
        let m = ease_in_out(inv(t, 0.14, 0.32));
        let reveal = ease_out(inv(t, 0.24, 0.34));
        let click = inv(t, 0.36, 0.44);
        let dismiss = ease_out(inv(t, 0.40, 0.50));
        let reset = ease_in_out(inv(t, 0.80, 0.92));
        let gop = clamp01((1.0 - dismiss) + reset * dismiss);
        let cop = ease_out(inv(t, 0.10, 0.16)) * (1.0 - ease_out(inv(t, 0.46, 0.56)));
        let dip = if click > 0.0 && click < 0.45 {
            0.86
        } else {
            1.0
        };
        (
            gop,
            reveal * (1.0 - dismiss),
            inv(t, 0.0, 0.30),
            lerp(sx + 116.0, bx, m),
            lerp(sy + 62.0, by, m),
            cop,
            dip,
            click,
        )
    };

    st.draw_desktop_shell(120.0, 74.0, sw, sh, p, |x, y, w, h| {
        st.fill_rect(x, y, w, h, p.desk_bg)?;
        st.fill_rr(x + 28.0, y + 22.0, 102.0, 64.0, 5.0, p.desk_win)?;
        st.stroke_rr(x + 28.0, y + 22.0, 102.0, 64.0, 5.0, 1.0, p.desk_win_stroke)?;
        st.fill_rr(x + 36.0, y + 34.0, 34.0, 4.0, 2.0, p.home_tile)?;

        if glow_op > 0.001 {
            let sky = GuideScene::CloseDesktop.sky(t, is_static, mic_refused);
            st.draw_sky(x, y, w, h, p, sky, glow_op, rip_ph, 48.0)?;
            let bop = glow_op * btn_op;
            if bop > 0.001 {
                st.fill_circle(bx, by, 7.5, Rgba::new(0xFEFCF7, bop))?;
                st.stroke_circle(bx, by, 7.5, 1.0, Rgba::new(0xD5C6AA, bop))?;
                let xcol = Rgba::new(0x1A1A1A, bop);
                st.line(bx - 2.8, by - 2.8, bx + 2.8, by + 2.8, 1.4, xcol, true)?;
                st.line(bx + 2.8, by - 2.8, bx - 2.8, by + 2.8, 1.4, xcol, true)?;
            }
        }
        Ok(())
    })?;

    let on_night = mic_refused && glow_op > 0.5;
    st.draw_cursor(cur_x, cur_y, cur_op, cur_scale, cur_rip, on_night, p)?;
    st.draw_keycap_row(120.0, 148.0, &["esc", "Ctrl+W"], p)
}

/// Draw the centered pause-bars or play-triangle icon inside `disc` (28x28 dp).
///
/// # Safety
/// Must be called between `BeginDraw` and `EndDraw` on the STA render target.
pub unsafe fn draw_pause_glyph(
    factory: &ID2D1Factory,
    rt: &ID2D1DCRenderTarget,
    disc: RectF,
    paused: bool,
    color: Rgba,
) -> Result<(), String> {
    let icon = disc.width().min(disc.height()) * (11.0 / 28.0);
    let ox = disc.left + (disc.width() - icon) * 0.5;
    let oy = disc.top + (disc.height() - icon) * 0.5;
    let s = icon / 12.0;
    let brush = rt
        .CreateSolidColorBrush(&to_color_f(color), None)
        .map_err(|_| "d2d_brush")?;
    if paused {
        let path: ID2D1PathGeometry = factory.CreatePathGeometry().map_err(|_| "d2d_path")?;
        let sink = path.Open().map_err(|_| "d2d_sink")?;
        sink.BeginFigure(v2!(ox + 3.0 * s, oy + 1.8 * s), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[
            v2!(ox + 10.0 * s, oy + 6.0 * s),
            v2!(ox + 3.0 * s, oy + 10.2 * s),
        ]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().map_err(|_| "d2d_sink_close")?;
        rt.FillGeometry(&path, &brush, None);
    } else {
        for &bx in &[2.2f32, 7.2f32] {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: ox + bx * s,
                    top: oy + 2.0 * s,
                    right: ox + (bx + 2.6) * s,
                    bottom: oy + 10.0 * s,
                },
                radiusX: 0.8 * s,
                radiusY: 0.8 * s,
            };
            rt.FillRoundedRectangle(&rr, &brush);
        }
    }
    Ok(())
}
