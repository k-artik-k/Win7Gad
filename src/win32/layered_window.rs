use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use windows::core::Interface;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
    D2D1_BITMAP_PROPERTIES, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

use crate::assets::assets;

pub struct D2DGlobals {
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
}

impl D2DGlobals {
    fn new() -> Self {
        unsafe {
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .expect("Failed to create ID2D1Factory");
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .expect("Failed to create IDWriteFactory");
            Self { factory, dwrite }
        }
    }
}

thread_local! {
    static D2D_INSTANCE: RefCell<Option<Rc<D2DGlobals>>> = const { RefCell::new(None) };
}

pub fn d2d() -> Rc<D2DGlobals> {
    D2D_INSTANCE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if borrow.is_none() {
            *borrow = Some(Rc::new(D2DGlobals::new()));
        }
        Rc::clone(borrow.as_ref().unwrap())
    })
}

pub fn shutdown_d2d() {
    D2D_INSTANCE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

pub struct LayeredSurface {
    hdc_mem: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    px_w: u32,
    px_h: u32,
    dpi: u32,
    rt: ID2D1DCRenderTarget,
    bitmaps: HashMap<String, ID2D1Bitmap>,
}

impl LayeredSurface {
    pub fn new(px_w: u32, px_h: u32, dpi: u32) -> Self {
        let px_w = px_w.max(1);
        let px_h = px_h.max(1);
        let globals = d2d();
        unsafe {
            let hdc_mem = CreateCompatibleDC(None);
            let (hbmp, bits) = create_argb_dib(px_w, px_h);
            let old_obj = SelectObject(hdc_mem, hbmp);

            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = globals
                .factory
                .CreateDCRenderTarget(&props)
                .expect("CreateDCRenderTarget failed");
            let rc = RECT {
                left: 0,
                top: 0,
                right: px_w as i32,
                bottom: px_h as i32,
            };
            rt.BindDC(hdc_mem, &rc).expect("BindDC failed");

            Self {
                hdc_mem,
                hbmp,
                old_obj,
                bits,
                px_w,
                px_h,
                dpi,
                rt,
                bitmaps: HashMap::new(),
            }
        }
    }

    pub fn ensure_size(&mut self, px_w: u32, px_h: u32, dpi: u32) {
        let px_w = px_w.max(1);
        let px_h = px_h.max(1);
        if self.px_w != px_w || self.px_h != px_h {
            unsafe {
                SelectObject(self.hdc_mem, self.old_obj);
                let _ = DeleteObject(self.hbmp);
                let (hbmp, bits) = create_argb_dib(px_w, px_h);
                self.hbmp = hbmp;
                self.bits = bits;
                self.old_obj = SelectObject(self.hdc_mem, self.hbmp);
                self.px_w = px_w;
                self.px_h = px_h;
                let rc = RECT {
                    left: 0,
                    top: 0,
                    right: px_w as i32,
                    bottom: px_h as i32,
                };
                let _ = self.rt.BindDC(self.hdc_mem, &rc);
            }
        }
        if self.dpi != dpi {
            self.dpi = dpi;
            unsafe {
                self.rt.SetDpi(dpi as f32, dpi as f32);
            }
        }
    }

    pub fn pixel_size(&self) -> (u32, u32) {
        (self.px_w, self.px_h)
    }

    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn hdc(&self) -> HDC {
        self.hdc_mem
    }

    pub fn render_target(&self) -> ID2D1RenderTarget {
        self.rt.cast().expect("ID2D1RenderTarget cast failed")
    }

    pub fn dc_render_target(&self) -> &ID2D1DCRenderTarget {
        &self.rt
    }

    pub fn get_or_load_bitmap(&mut self, key: &str) -> Option<ID2D1Bitmap> {
        if let Some(bmp) = self.bitmaps.get(key) {
            return Some(bmp.clone());
        }
        let decoded = assets().get(key)?;
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let size = D2D_SIZE_U {
            width: decoded.width,
            height: decoded.height,
        };
        let pitch = decoded.width * 4;
        unsafe {
            if let Ok(bmp) =
                self.rt
                    .CreateBitmap(size, Some(decoded.bgra.as_ptr() as *const _), pitch, &props)
            {
                if self.bitmaps.len() > 220 {
                    // Keep dynamic slideshow cache bounded while retaining core assets cleanly
                    self.bitmaps.retain(|k, _| !k.starts_with("file:"));
                }
                self.bitmaps.insert(key.to_string(), bmp.clone());
                return Some(bmp);
            }
        }
        None
    }

    pub fn commit_to_window(&self, hwnd: HWND, screen_x: i32, screen_y: i32, opacity: u8) {
        let pt_dst = POINT {
            x: screen_x,
            y: screen_y,
        };
        let sz = SIZE {
            cx: self.px_w as i32,
            cy: self.px_h as i32,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let alpha = ((opacity as u32 * 255) / 100).clamp(20, 255) as u8;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let _ = UpdateLayeredWindow(
                hwnd,
                HDC::default(),
                Some(&pt_dst),
                Some(&sz),
                self.hdc_mem,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        if self.bits.is_null() {
            return Err("Surface buffer is null".to_string());
        }
        let len = (self.px_w * self.px_h * 4) as usize;
        let src = unsafe { std::slice::from_raw_parts(self.bits, len) };
        let mut rgba = vec![0u8; len];
        for (dst_px, src_px) in rgba.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            let b = src_px[0];
            let g = src_px[1];
            let r = src_px[2];
            let a = src_px[3];
            if a == 0 {
                dst_px.copy_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                dst_px[0] = r;
                dst_px[1] = g;
                dst_px[2] = b;
                dst_px[3] = 255;
            } else {
                let af = a as u16;
                dst_px[0] = ((r as u16 * 255) / af).min(255) as u8;
                dst_px[1] = ((g as u16 * 255) / af).min(255) as u8;
                dst_px[2] = ((b as u16 * 255) / af).min(255) as u8;
                dst_px[3] = a;
            }
        }
        let img = image::RgbaImage::from_raw(self.px_w, self.px_h, rgba)
            .ok_or_else(|| "Failed to construct RGBA image".to_string())?;
        img.save(path).map_err(|e| e.to_string())
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc_mem, self.old_obj);
            let _ = DeleteObject(self.hbmp);
            let _ = DeleteDC(self.hdc_mem);
        }
    }
}

unsafe fn create_argb_dib(w: u32, h: u32) -> (HBITMAP, *mut u8) {
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32), // Top-down DIB matching Direct2D coordinates
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut ptr, None, 0)
        .expect("CreateDIBSection failed");
    (hbmp, ptr as *mut u8)
}
