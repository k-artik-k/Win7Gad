use windows::core::HSTRING;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};

use crate::theme::{rgba, AeroPalette, AppearanceTheme};
use crate::win32::layered_window::{d2d, LayeredSurface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    SemiBold,
    Bold,
}

pub struct Canvas<'a> {
    pub surface: &'a mut LayeredSurface,
    pub rt: ID2D1RenderTarget,
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub pal: AeroPalette,
    pub theme: AppearanceTheme,
    pub w: f32,
    pub h: f32,
}

impl<'a> Canvas<'a> {
    pub fn begin(surface: &'a mut LayeredSurface, theme: AppearanceTheme, w: f32, h: f32) -> Self {
        let globals = d2d();
        let rt = surface.render_target();
        unsafe {
            rt.BeginDraw();
            let clear = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            rt.Clear(Some(&clear));
            rt.SetTransform(&Matrix3x2 {
                M11: 1.0,
                M12: 0.0,
                M21: 0.0,
                M22: 1.0,
                M31: 0.0,
                M32: 0.0,
            });
        }
        Self {
            surface,
            rt,
            factory: globals.factory.clone(),
            dwrite: globals.dwrite.clone(),
            pal: theme.palette(),
            theme,
            w,
            h,
        }
    }

    pub fn end(self) {
        unsafe {
            let _ = self.rt.EndDraw(None, None);
        }
    }

    pub fn is_dark(&self) -> bool {
        self.theme == AppearanceTheme::Dark
    }

    /// Draws authentic Windows Vista/7 Aero Glass frame (subtle translucent gradient, top specular reflection, fine double bevel)
    pub fn draw_aero_frame(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        title: Option<&str>,
        hovered: bool,
        focused: bool,
        radius: f32,
    ) {
        // Soft Aero drop-shadow halo beneath card
        self.draw_rounded_rect(x - 0.5, y + 0.5, w + 1.0, h + 1.5, radius + 1.0, rgba(0, 0, 0, 0.28), 2.0);
        self.fill_gradient_v(x, y, w, h, radius, self.pal.bg_top, self.pal.bg_bottom);

        // Specular Aero glass reflection sheen across top 36%
        self.fill_gradient_v(
            x + 1.0,
            y + 1.0,
            w - 2.0,
            (h * 0.36).min(38.0),
            (radius - 0.5).max(0.0),
            self.pal.glass_shine_top,
            self.pal.glass_shine_mid,
        );

        // Crisp 1px outer dark frame + 1px inner bright glass specular bevel
        let outer_col = if focused {
            self.pal.border_focus
        } else if hovered {
            self.pal.accent_bright
        } else {
            self.pal.border_outer
        };
        self.draw_rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, outer_col, 1.0);
        self.draw_rounded_rect(
            x + 1.5,
            y + 1.5,
            w - 3.0,
            h - 3.0,
            (radius - 1.0).max(0.0),
            self.pal.border_inner,
            1.0,
        );

        if let Some(t) = title {
            self.draw_text(
                t,
                x + 9.0,
                y + 5.0,
                w - 18.0,
                16.0,
                10.5,
                FontWeight::SemiBold,
                Align::Left,
                self.pal.text_primary,
                self.is_dark(),
            );
            self.draw_line(x + 8.0, y + 23.0, x + w - 8.0, y + 23.0, self.pal.divider, 1.0);
        }
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: D2D1_COLOR_F) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let r = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                self.rt.FillRectangle(&r, &br);
            }
        }
    }

    pub fn draw_rect(&self, x: f32, y: f32, w: f32, h: f32, color: D2D1_COLOR_F, stroke: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let r = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                self.rt.DrawRectangle(&r, &br, stroke, None);
            }
        }
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: D2D1_COLOR_F) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.FillRoundedRectangle(&rr, &br);
            }
        }
    }

    pub fn draw_rounded_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        color: D2D1_COLOR_F,
        stroke: f32,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.DrawRoundedRectangle(&rr, &br, stroke, None);
            }
        }
    }

    pub fn fill_gradient_v(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        top: D2D1_COLOR_F,
        bot: D2D1_COLOR_F,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: top,
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: bot,
            },
        ];
        unsafe {
            if let Ok(coll) = self
                .rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x, y },
                    endPoint: D2D_POINT_2F { x, y: y + h },
                };
                if let Ok(br) = self.rt.CreateLinearGradientBrush(&props, None, &coll) {
                    if r <= 0.1 {
                        let rc = D2D_RECT_F {
                            left: x,
                            top: y,
                            right: x + w,
                            bottom: y + h,
                        };
                        self.rt.FillRectangle(&rc, &br);
                    } else {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: x,
                                top: y,
                                right: x + w,
                                bottom: y + h,
                            },
                            radiusX: r,
                            radiusY: r,
                        };
                        self.rt.FillRoundedRectangle(&rr, &br);
                    }
                }
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let ell = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.FillEllipse(&ell, &br);
            }
        }
    }

    pub fn draw_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F, stroke: f32) {
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let ell = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.DrawEllipse(&ell, &br, stroke, None);
            }
        }
    }

    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: D2D1_COLOR_F,
        stroke: f32,
    ) {
        unsafe {
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &br,
                    stroke,
                    None,
                );
            }
        }
    }

    pub fn draw_bitmap(&mut self, key: &str, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        let Some(bmp) = self.surface.get_or_load_bitmap(key) else {
            return;
        };
        let dst = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.rt.DrawBitmap(
                &bmp,
                Some(&dst),
                alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub fn draw_bitmap_src(
        &mut self,
        key: &str,
        sx: f32,
        sy: f32,
        sw: f32,
        sh: f32,
        dx: f32,
        dy: f32,
        dw: f32,
        dh: f32,
        alpha: f32,
    ) {
        let Some(bmp) = self.surface.get_or_load_bitmap(key) else {
            return;
        };
        let src = D2D_RECT_F {
            left: sx,
            top: sy,
            right: sx + sw,
            bottom: sy + sh,
        };
        let dst = D2D_RECT_F {
            left: dx,
            top: dy,
            right: dx + dw,
            bottom: dy + dh,
        };
        unsafe {
            self.rt.DrawBitmap(
                &bmp,
                Some(&dst),
                alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&src),
            );
        }
    }

    pub fn draw_bitmap_fit(
        &mut self,
        key: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cover: bool,
        alpha: f32,
    ) {
        let Some(bmp) = self.surface.get_or_load_bitmap(key) else {
            return;
        };
        unsafe {
            let sz = bmp.GetSize();
            if sz.width <= 1.0 || sz.height <= 1.0 || w <= 1.0 || h <= 1.0 {
                return;
            }
            let sx = w / sz.width;
            let sy = h / sz.height;
            let scale = if cover { sx.max(sy) } else { sx.min(sy) };
            let dw = sz.width * scale;
            let dh = sz.height * scale;
            let dx = x + (w - dw) * 0.5;
            let dy = y + (h - dh) * 0.5;
            let clip = D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            self.rt.PushAxisAlignedClip(
                &clip,
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
            let dst = D2D_RECT_F {
                left: dx,
                top: dy,
                right: dx + dw,
                bottom: dy + dh,
            };
            self.rt.DrawBitmap(
                &bmp,
                Some(&dst),
                alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            self.rt.PopAxisAlignedClip();
        }
    }

    pub fn draw_bitmap_rotated(
        &mut self,
        key: &str,
        cx: f32,
        cy: f32,
        angle_deg: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        alpha: f32,
    ) {
        let Some(bmp) = self.surface.get_or_load_bitmap(key) else {
            return;
        };
        let rad = angle_deg.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        let m = Matrix3x2 {
            M11: cos,
            M12: sin,
            M21: -sin,
            M22: cos,
            M31: cx - cx * cos + cy * sin,
            M32: cy - cx * sin - cy * cos,
        };
        let dst = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.rt.SetTransform(&m);
            self.rt.DrawBitmap(
                &bmp,
                Some(&dst),
                alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            self.rt.SetTransform(&Matrix3x2 {
                M11: 1.0,
                M12: 0.0,
                M21: 0.0,
                M22: 1.0,
                M31: 0.0,
                M32: 0.0,
            });
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        align: Align,
        color: D2D1_COLOR_F,
        shadow: bool,
    ) {
        self.draw_text_impl(text, x, y, w, h, size, weight, align, color, shadow, false);
    }

    pub fn draw_text_wrap(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        align: Align,
        color: D2D1_COLOR_F,
        shadow: bool,
    ) {
        self.draw_text_impl(text, x, y, w, h, size, weight, align, color, shadow, true);
    }

    fn draw_text_impl(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        align: Align,
        color: D2D1_COLOR_F,
        shadow: bool,
        wrap: bool,
    ) {
        if w <= 1.0 || h <= 1.0 || text.is_empty() {
            return;
        }
        let dw_weight = match weight {
            FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        let u16t: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(fmt) = self.dwrite.CreateTextFormat(
                &HSTRING::from("Segoe UI"),
                None,
                dw_weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                &HSTRING::from("en-us"),
            ) else {
                return;
            };
            let _ = fmt.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = fmt.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });

            if shadow {
                if let Ok(sh_br) = self.rt.CreateSolidColorBrush(&self.pal.text_shadow, None) {
                    let sr = D2D_RECT_F {
                        left: x + 0.8,
                        top: y + 0.9,
                        right: x + w + 0.8,
                        bottom: y + h + 0.9,
                    };
                    self.rt.DrawText(
                        &u16t,
                        &fmt,
                        &sr,
                        &sh_br,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
            if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
                let tr = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                self.rt.DrawText(
                    &u16t,
                    &fmt,
                    &tr,
                    &br,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    pub fn draw_aero_progress_bar(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fraction: f32,
        fill_top: D2D1_COLOR_F,
        fill_bot: D2D1_COLOR_F,
    ) {
        self.fill_rounded_rect(x, y, w, h, 2.0, self.pal.meter_track);
        self.draw_rounded_rect(x, y, w, h, 2.0, self.pal.border_inner, 1.0);
        let fw = ((w - 2.0) * fraction.clamp(0.0, 1.0)).max(0.0);
        if fw > 1.5 {
            self.fill_gradient_v(x + 1.0, y + 1.0, fw, h - 2.0, 1.5, fill_top, fill_bot);
            self.fill_rect(
                x + 1.0,
                y + 1.0,
                fw,
                ((h - 2.0) * 0.45).max(2.0),
                rgba(255, 255, 255, 0.25),
            );
        }
    }

    pub fn draw_aero_button(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        hovered: bool,
        accent: bool,
    ) {
        let (top, bot) = if accent {
            (
                rgba(76, 166, 240, if hovered { 0.85 } else { 0.68 }),
                rgba(24, 96, 178, if hovered { 0.90 } else { 0.78 }),
            )
        } else if self.is_dark() {
            (
                rgba(110, 128, 152, if hovered { 0.62 } else { 0.44 }),
                rgba(46, 58, 74, if hovered { 0.72 } else { 0.56 }),
            )
        } else {
            (
                rgba(255, 255, 255, if hovered { 0.92 } else { 0.80 }),
                rgba(202, 218, 236, if hovered { 0.92 } else { 0.80 }),
            )
        };
        self.fill_gradient_v(x, y, w, h, 2.5, top, bot);
        self.fill_rect(x + 1.0, y + 1.0, w - 2.0, h * 0.44, rgba(255, 255, 255, 0.22));
        let border = if accent || hovered {
            self.pal.border_focus
        } else {
            self.pal.border_inner
        };
        self.draw_rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 2.5, border, 1.0);
        let text_col = if accent || self.is_dark() {
            rgba(255, 255, 255, 0.96)
        } else {
            self.pal.text_primary
        };
        self.draw_text(
            label,
            x + 2.0,
            y,
            w - 4.0,
            h,
            10.5,
            FontWeight::SemiBold,
            Align::Center,
            text_col,
            accent || self.is_dark(),
        );
    }

    pub fn draw_sparkline(
        &self,
        samples: &[f32],
        max_val: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        line_color: D2D1_COLOR_F,
    ) {
        self.fill_rounded_rect(x, y, w, h, 2.0, self.pal.meter_track);
        // Subtle perfmon grid lines
        let grid_col = rgba(128, 150, 175, 0.22);
        for i in 1..4 {
            let gy = y + h * (i as f32 / 4.0);
            self.draw_line(x + 1.0, gy, x + w - 1.0, gy, grid_col, 0.7);
        }
        self.draw_rounded_rect(x, y, w, h, 2.0, self.pal.border_inner, 1.0);

        if samples.len() < 2 {
            return;
        }
        let denom = max_val.max(1.0);
        let step_x = (w - 4.0) / ((samples.len() - 1) as f32);
        let base_y = y + h - 2.0;
        let usable_h = (h - 4.0).max(2.0);
        for i in 0..(samples.len() - 1) {
            let v0 = (samples[i] / denom).clamp(0.0, 1.0);
            let v1 = (samples[i + 1] / denom).clamp(0.0, 1.0);
            let x0 = x + 2.0 + (i as f32) * step_x;
            let y0 = base_y - v0 * usable_h;
            let x1 = x + 2.0 + ((i + 1) as f32) * step_x;
            let y1 = base_y - v1 * usable_h;
            self.draw_line(x0, y0, x1, y1, line_color, 1.5);
        }
    }

    pub fn push_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        let rc = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.rt.PushAxisAlignedClip(
                &rc,
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }
}

pub fn pt_in_rect(pt_x: f32, pt_y: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    pt_x >= x && pt_x <= x + w && pt_y >= y && pt_y <= y + h
}
