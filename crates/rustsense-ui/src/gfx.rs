//! Lightweight Direct2D (Software/CPU) + DirectWrite rendering layer.
//!
//! Explicitly selects `D2D1_RENDER_TARGET_TYPE_SOFTWARE` to avoid loading OpenGL/Vulkan/D3D
//! shader compiler DLLs (~100+ MB) and to prevent waking the RTX 5050 dGPU on battery.

use windows::core::{w, Interface};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::state::RectF;

#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_d2d(self, a: f32) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a,
        }
    }
}

// Flat, industrial dark palette (no gradients, minimal contrast)
pub const BG_CANVAS: Rgb = Rgb::new(17, 19, 23);
pub const BG_SIDEBAR: Rgb = Rgb::new(22, 25, 31);
pub const BG_PANEL: Rgb = Rgb::new(23, 27, 34);
pub const BG_CONTROL: Rgb = Rgb::new(31, 36, 46);
pub const BG_CONTROL_HOVER: Rgb = Rgb::new(41, 48, 61);
pub const BORDER: Rgb = Rgb::new(40, 46, 58);
pub const BORDER_STRONG: Rgb = Rgb::new(56, 65, 82);
pub const TEXT_PRIMARY: Rgb = Rgb::new(232, 236, 242);
pub const TEXT_SECONDARY: Rgb = Rgb::new(139, 149, 165);
pub const TEXT_MUTED: Rgb = Rgb::new(90, 100, 117);
pub const BLUE: Rgb = Rgb::new(59, 130, 246);
pub const GREEN: Rgb = Rgb::new(34, 197, 94);
pub const AMBER: Rgb = Rgb::new(234, 179, 8);
pub const RED: Rgb = Rgb::new(217, 56, 41);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    Brand,
    Title,
    Section,
    Body,
    BodySemi,
    Small,
    Tiny,
    ValueLg,
    ValueMd,
}

pub struct GfxContext {
    d2d: ID2D1Factory,
    rt: Option<ID2D1HwndRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
    f_brand: IDWriteTextFormat,
    f_title: IDWriteTextFormat,
    f_section: IDWriteTextFormat,
    f_body: IDWriteTextFormat,
    f_body_semi: IDWriteTextFormat,
    f_small: IDWriteTextFormat,
    f_tiny: IDWriteTextFormat,
    f_value_lg: IDWriteTextFormat,
    f_value_md: IDWriteTextFormat,
    utf16_scratch: Vec<u16>,
    pts_scratch: Vec<(f32, f32)>,
}

impl GfxContext {
    pub fn new() -> windows::core::Result<Self> {
        // SAFETY: Standard Direct2D and DirectWrite factory creation (COM-independent).
        unsafe {
            let d2d: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let mk = |size: f32, weight| -> windows::core::Result<IDWriteTextFormat> {
                let fmt = dwrite.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )?;
                fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                Ok(fmt)
            };

            let f_brand = mk(15.0, DWRITE_FONT_WEIGHT_BOLD)?;
            let f_title = mk(18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let f_section = mk(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let f_body = mk(12.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let f_body_semi = mk(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let f_small = mk(11.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let f_tiny = mk(10.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let f_value_lg = mk(24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let f_value_md = mk(17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;

            Ok(Self {
                d2d,
                rt: None,
                brush: None,
                f_brand,
                f_title,
                f_section,
                f_body,
                f_body_semi,
                f_small,
                f_tiny,
                f_value_lg,
                f_value_md,
                utf16_scratch: Vec::with_capacity(256),
                pts_scratch: Vec::with_capacity(512),
            })
        }
    }

    pub fn ensure_target(&mut self, hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<()> {
        if self.rt.is_some() {
            return Ok(());
        }
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: dpi,
            dpiY: dpi,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: width_px.max(1),
                height: height_px.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: Valid live HWND and properly initialized descriptor structs.
        unsafe {
            let rt = self.d2d.CreateHwndRenderTarget(&rt_props, &hwnd_props)?;
            let base: ID2D1RenderTarget = rt.cast()?;
            let brush = base.CreateSolidColorBrush(&TEXT_PRIMARY.to_d2d(1.0), None)?;
            self.rt = Some(rt);
            self.brush = Some(brush);
        }
        Ok(())
    }

    pub fn resize(&self, width_px: u32, height_px: u32) {
        if let Some(rt) = &self.rt {
            let size = D2D_SIZE_U {
                width: width_px.max(1),
                height: height_px.max(1),
            };
            // SAFETY: Valid live render target.
            unsafe {
                let _ = rt.Resize(&size);
            }
        }
    }

    pub fn set_dpi(&self, dpi: f32) {
        if let Some(rt) = &self.rt {
            // SAFETY: Valid live render target.
            unsafe {
                rt.SetDpi(dpi, dpi);
            }
        }
    }

    pub fn discard_target(&mut self) {
        self.brush = None;
        self.rt = None;
    }

    pub fn begin_draw(&self) -> bool {
        let Some(rt) = &self.rt else {
            return false;
        };
        // SAFETY: Paired with `end_draw`.
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&BG_CANVAS.to_d2d(1.0)));
        }
        true
    }

    pub fn end_draw(&mut self) -> bool {
        let Some(rt) = &self.rt else {
            return true;
        };
        // SAFETY: Paired with `begin_draw`.
        let res = unsafe { rt.EndDraw(None, None) };
        if res.is_err() {
            self.discard_target();
            return false;
        }
        true
    }

    pub fn fill_rect(&self, rect: RectF, color: Rgb) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let r = d2d_rect(rect);
        // SAFETY: Valid render target & reused brush.
        unsafe {
            b.SetColor(&color.to_d2d(1.0));
            rt.FillRectangle(&r, b);
        }
    }

    pub fn draw_rect(&self, rect: RectF, color: Rgb, width: f32) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let r = d2d_rect(rect);
        // SAFETY: Valid render target & reused brush.
        unsafe {
            b.SetColor(&color.to_d2d(1.0));
            rt.DrawRectangle(&r, b, width, None);
        }
    }

    pub fn fill_round_rect(&self, rect: RectF, radius: f32, color: Rgb) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let rr = D2D1_ROUNDED_RECT {
            rect: d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: Valid render target & reused brush.
        unsafe {
            b.SetColor(&color.to_d2d(1.0));
            rt.FillRoundedRectangle(&rr, b);
        }
    }

    pub fn draw_round_rect(&self, rect: RectF, radius: f32, color: Rgb, width: f32) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let rr = D2D1_ROUNDED_RECT {
            rect: d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: Valid render target & reused brush.
        unsafe {
            b.SetColor(&color.to_d2d(1.0));
            rt.DrawRoundedRectangle(&rr, b, width, None);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: Rgb, width: f32) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        // SAFETY: Valid render target & reused brush.
        unsafe {
            b.SetColor(&color.to_d2d(1.0));
            rt.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x2, y: y2 }, b, width, None);
        }
    }

    /// Draws a series directly into a reused scratch buffer (zero per-frame heap alloc).
    pub fn draw_series_points<F>(
        &mut self,
        inner: RectF,
        points: &[rustsense_core::TelemetryPoint],
        min_y: f32,
        max_y: f32,
        color: Rgb,
        width: f32,
        extract: F,
    ) where
        F: Fn(&rustsense_core::TelemetryPoint) -> Option<f32>,
    {
        if points.len() < 2 {
            return;
        }
        let span_y = (max_y - min_y).max(1.0);
        // Decimate to ~pixel width so 3600-point 1h graphs stay sub-millisecond in CPU D2D
        let max_px = (inner.width().max(32.0) as usize).min(600);
        let stride = (points.len() / max_px).max(1);
        let count = (points.len() + stride - 1) / stride;
        let step_x = inner.width() / count.saturating_sub(1).max(1) as f32;

        self.pts_scratch.clear();
        let mut out_i = 0usize;
        let mut i = 0usize;
        while i < points.len() {
            if let Some(v) = extract(&points[i]) {
                let x = inner.left + out_i as f32 * step_x;
                let frac = ((v - min_y) / span_y).clamp(0.0, 1.0);
                let y = inner.bottom - frac * inner.height();
                self.pts_scratch.push((x, y));
            }
            out_i += 1;
            i += stride;
        }
        if self.pts_scratch.len() < 2 {
            return;
        }
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        // SAFETY: Valid factory, sink closed cleanly before DrawGeometry.
        unsafe {
            let Ok(geo) = self.d2d.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F { x: self.pts_scratch[0].0, y: self.pts_scratch[0].1 },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for &(x, y) in &self.pts_scratch[1..] {
                sink.AddLine(D2D_POINT_2F { x, y });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                b.SetColor(&color.to_d2d(1.0));
                rt.DrawGeometry(&geo, b, width, None);
            }
        }
    }

    pub fn draw_polyline(&self, points: &[(f32, f32)], color: Rgb, width: f32) {
        if points.len() < 2 {
            return;
        }
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        // SAFETY: Valid factory, sink closed cleanly before DrawGeometry.
        unsafe {
            let Ok(geo) = self.d2d.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F { x: points[0].0, y: points[0].1 },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for &(x, y) in &points[1..] {
                sink.AddLine(D2D_POINT_2F { x, y });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                b.SetColor(&color.to_d2d(1.0));
                rt.DrawGeometry(&geo, b, width, None);
            }
        }
    }

    /// Draws a clean flat radial arc gauge (240° sweep) inspired by hardware dials.
    pub fn draw_arc_gauge(&self, cx: f32, cy: f32, radius: f32, fraction: f32, track: Rgb, fill: Rgb, stroke: f32) {
        let start_deg = 150.0f32;
        let sweep_deg = 240.0f32;
        self.draw_arc(cx, cy, radius, start_deg, sweep_deg, track, stroke);
        let frac = fraction.clamp(0.0, 1.0);
        if frac > 0.005 {
            self.draw_arc(cx, cy, radius, start_deg, sweep_deg * frac, fill, stroke);
        }
    }

    fn draw_arc(&self, cx: f32, cy: f32, radius: f32, start_deg: f32, sweep_deg: f32, color: Rgb, width: f32) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let sweep = sweep_deg.clamp(0.1, 359.0);
        let a0 = start_deg.to_radians();
        let a1 = (start_deg + sweep).to_radians();
        let p0 = D2D_POINT_2F { x: cx + radius * a0.cos(), y: cy + radius * a0.sin() };
        let p1 = D2D_POINT_2F { x: cx + radius * a1.cos(), y: cy + radius * a1.sin() };
        // SAFETY: Valid factory & geometry sink.
        unsafe {
            let Ok(geo) = self.d2d.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: p1,
                size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep > 180.0 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                b.SetColor(&color.to_d2d(1.0));
                rt.DrawGeometry(&geo, b, width, None);
            }
        }
    }

    pub fn draw_text(&mut self, text: &str, rect: RectF, kind: FontKind, color: Rgb, align: TextAlign) {
        let (Some(rt), Some(b)) = (&self.rt, &self.brush) else {
            return;
        };
        let fmt = match kind {
            FontKind::Brand => &self.f_brand,
            FontKind::Title => &self.f_title,
            FontKind::Section => &self.f_section,
            FontKind::Body => &self.f_body,
            FontKind::BodySemi => &self.f_body_semi,
            FontKind::Small => &self.f_small,
            FontKind::Tiny => &self.f_tiny,
            FontKind::ValueLg => &self.f_value_lg,
            FontKind::ValueMd => &self.f_value_md,
        };
        self.utf16_scratch.clear();
        self.utf16_scratch.extend(text.encode_utf16());
        let d2d_align = match align {
            TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        let r = d2d_rect(rect);
        // SAFETY: Valid DirectWrite format, scratch UTF-16 slice, reused brush.
        unsafe {
            let _ = fmt.SetTextAlignment(d2d_align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            b.SetColor(&color.to_d2d(1.0));
            rt.DrawText(
                &self.utf16_scratch,
                fmt,
                &r,
                b,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

