use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateFontW, DeleteObject, EndPaint, GetStockObject, InvalidateRect,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_QUALITY, FF_SWISS, FW_NORMAL, FW_SEMIBOLD,
    HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetDlgItem,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MoveWindow,
    PostMessageW, RegisterClassW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CB_ADDSTRING,
    CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW,
    ES_AUTOHSCROLL, ES_MULTILINE, ES_WANTRETURN, GWLP_USERDATA, HMENU, IDC_ARROW, IDC_HAND,
    SW_HIDE, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETFONT, WM_SIZE, WNDCLASSW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, WS_EX_DLGMODALFRAME,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::config::{AppConfig, DockSide};
use crate::theme::{rgba, AppearanceTheme};
use crate::win32::dpi::{scale_dip_to_px, scale_px_to_dip, window_dpi};
use crate::win32::layered_window::{d2d, LayeredSurface};

pub const WM_APP_GALLERY_ADD: u32 = WM_APP + 201;
pub const WM_APP_GALLERY_TOGGLE_THEME: u32 = WM_APP + 202;
pub const WM_APP_GALLERY_TOGGLE_SIDE: u32 = WM_APP + 203;
pub const WM_APP_GALLERY_TOGGLE_AUTOSTART: u32 = WM_APP + 204;
pub const WM_APP_GALLERY_TOGGLE_TOPMOST: u32 = WM_APP + 205;
pub const WM_APP_OPTIONS_APPLIED: u32 = WM_APP + 206;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetCategory {
    Classic,
    Modern,
}

#[derive(Debug, Clone)]
pub struct GadgetCatalogEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: GadgetCategory,
    pub icon_key: String,
}

#[derive(Debug, Clone)]
pub enum SettingKind {
    Text { multiline: bool },
    Select { options: Vec<(String, String)> },
    Bool,
    IntRange { min: i32, max: i32 },
    FolderPath,
}

#[derive(Debug, Clone)]
pub struct SettingField {
    pub key: String,
    pub label: String,
    pub kind: SettingKind,
    pub value: serde_json::Value,
}

pub fn pick_folder_dialog(owner: HWND) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().unwrap_or_default();
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let _ = dialog.SetTitle(w!("Select Pictures Folder for Slideshow"));
        if dialog.Show(owner).is_ok() {
            if let Ok(item) = dialog.GetResult() {
                if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    let s = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

pub fn apply_immersive_dark_titlebar(hwnd: HWND, dark: bool) {
    let val: BOOL = BOOL(if dark { 1 } else { 0 });
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &val as *const BOOL as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

fn create_segoe_font(pt_px: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -pt_px,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            DEFAULT_QUALITY.0 as u32,
            FF_SWISS.0 as u32,
            w!("Segoe UI"),
        )
    }
}

fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).unwrap_or_default().into() }
}

// ============================================================================
// Native Desktop Gadgets Gallery Window
// ============================================================================

const IDC_GAL_SEARCH: i32 = 401;
const IDC_GAL_CAT_ALL: i32 = 402;
const IDC_GAL_CAT_CLASSIC: i32 = 403;
const IDC_GAL_CAT_MODERN: i32 = 404;
const IDC_GAL_THEME: i32 = 405;
const IDC_GAL_SIDE: i32 = 406;
const IDC_GAL_AUTOSTART: i32 = 407;
const IDC_GAL_TOPMOST: i32 = 408;
const IDC_GAL_ADD_BTN: i32 = 409;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FilterMode {
    All,
    Classic,
    Modern,
}

struct GalleryState {
    owner_hwnd: HWND,
    hwnd: HWND,
    grid_hwnd: HWND,
    catalog: Vec<GadgetCatalogEntry>,
    filtered_indices: Vec<usize>,
    selected_filtered_idx: Option<usize>,
    hover_filtered_idx: Option<usize>,
    filter: FilterMode,
    search: String,
    scroll_y: f32,
    content_h: f32,
    theme: AppearanceTheme,
    dock_side: DockSide,
    auto_start: bool,
    sidebar_topmost: bool,
    surface: LayeredSurface,
    font: HFONT,
    font_bold: HFONT,
}

thread_local! {
    static GALLERY_PTR: RefCell<Option<*mut GalleryState>> = const { RefCell::new(None) };
    static PENDING_GALLERY_ADD: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn take_pending_gallery_add() -> Option<String> {
    PENDING_GALLERY_ADD.with(|c| c.borrow_mut().take())
}

pub fn sync_gallery_if_open(config: &AppConfig) {
    if let Some(ptr) = GALLERY_PTR.with(|c| *c.borrow()) {
        unsafe {
            let st = &mut *ptr;
            st.sync_config(config);
            let _ = InvalidateRect(st.grid_hwnd, None, false);
        }
    }
}

static GALLERY_CLASSES: OnceLock<()> = OnceLock::new();

pub fn show_gallery_window(
    owner_hwnd: HWND,
    catalog: Vec<GadgetCatalogEntry>,
    config: &AppConfig,
) {
    GALLERY_CLASSES.get_or_init(|| unsafe {
        let hinst = hinstance();
        let arrow = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(gallery_wnd_proc),
            hInstance: hinst,
            hCursor: arrow,
            lpszClassName: w!("Win7SidebarGalleryWnd"),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hand = LoadCursorW(None, IDC_HAND).unwrap_or(arrow);
        let grid_wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(gallery_grid_proc),
            hInstance: hinst,
            hCursor: hand,
            lpszClassName: w!("Win7SidebarGalleryGrid"),
            ..Default::default()
        };
        RegisterClassW(&grid_wc);
    });

    if let Some(ptr) = GALLERY_PTR.with(|c| *c.borrow()) {
        unsafe {
            let st = &mut *ptr;
            st.sync_config(config);
            let _ = ShowWindow(st.hwnd, SW_SHOW);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(st.hwnd);
            let _ = InvalidateRect(st.grid_hwnd, None, false);
        }
        return;
    }

    let w_px = scale_dip_to_px(760.0, window_dpi(owner_hwnd).max(96));
    let h_px = scale_dip_to_px(560.0, window_dpi(owner_hwnd).max(96));
    let boxed = Box::new(GalleryState {
        owner_hwnd,
        hwnd: HWND::default(),
        grid_hwnd: HWND::default(),
        catalog,
        filtered_indices: Vec::new(),
        selected_filtered_idx: Some(0),
        hover_filtered_idx: None,
        filter: FilterMode::All,
        search: String::new(),
        scroll_y: 0.0,
        content_h: 500.0,
        theme: config.theme,
        dock_side: config.dock_side,
        auto_start: config.auto_start,
        sidebar_topmost: config.sidebar_always_on_top,
        surface: LayeredSurface::new(720, 420, 96),
        font: create_segoe_font(13, false),
        font_bold: create_segoe_font(14, true),
    });
    let raw = Box::into_raw(boxed);
    GALLERY_PTR.with(|c| *c.borrow_mut() = Some(raw));

    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            w!("Win7SidebarGalleryWnd"),
            w!("Desktop Gadgets"),
            WS_OVERLAPPED
                | WS_CAPTION
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_SIZEBOX
                | WS_CLIPCHILDREN,
            140,
            100,
            w_px,
            h_px,
            None,
            None,
            hinstance(),
            Some(raw as *const _),
        )
        .unwrap_or_default();
        if !hwnd.0.is_null() {
            apply_immersive_dark_titlebar(hwnd, config.theme == AppearanceTheme::Dark);
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

impl GalleryState {
    fn rebuild_filter(&mut self) {
        let q = self.search.trim().to_lowercase();
        self.filtered_indices.clear();
        for (i, item) in self.catalog.iter().enumerate() {
            let cat_ok = match self.filter {
                FilterMode::All => true,
                FilterMode::Classic => item.category == GadgetCategory::Classic,
                FilterMode::Modern => item.category == GadgetCategory::Modern,
            };
            let q_ok = q.is_empty()
                || item.name.to_lowercase().contains(&q)
                || item.description.to_lowercase().contains(&q);
            if cat_ok && q_ok {
                self.filtered_indices.push(i);
            }
        }
        if self.filtered_indices.is_empty() {
            self.selected_filtered_idx = None;
        } else if self
            .selected_filtered_idx
            .map(|x| x >= self.filtered_indices.len())
            .unwrap_or(true)
        {
            self.selected_filtered_idx = Some(0);
        }
        self.scroll_y = 0.0;
    }

    fn sync_config(&mut self, config: &AppConfig) {
        self.theme = config.theme;
        self.dock_side = config.dock_side;
        self.auto_start = config.auto_start;
        self.sidebar_topmost = config.sidebar_always_on_top;
        apply_immersive_dark_titlebar(self.hwnd, self.theme == AppearanceTheme::Dark);
        unsafe {
            if let Ok(h) = GetDlgItem(self.hwnd, IDC_GAL_THEME) {
                let lbl = if self.theme == AppearanceTheme::Dark {
                    w!("Theme: Dark Glass")
                } else {
                    w!("Theme: Light Frosted")
                };
                let _ = SetWindowTextW(h, lbl);
            }
            if let Ok(h) = GetDlgItem(self.hwnd, IDC_GAL_SIDE) {
                let lbl = if self.dock_side == DockSide::Right {
                    w!("Dock: Right")
                } else {
                    w!("Dock: Left")
                };
                let _ = SetWindowTextW(h, lbl);
            }
            if let Ok(h) = GetDlgItem(self.hwnd, IDC_GAL_AUTOSTART) {
                SendMessageW(
                    h,
                    BM_SETCHECK,
                    WPARAM(if self.auto_start { 1 } else { 0 }),
                    LPARAM(0),
                );
            }
            if let Ok(h) = GetDlgItem(self.hwnd, IDC_GAL_TOPMOST) {
                SendMessageW(
                    h,
                    BM_SETCHECK,
                    WPARAM(if self.sidebar_topmost { 1 } else { 0 }),
                    LPARAM(0),
                );
            }
        }
    }

    fn trigger_add_selected(&self) {
        if let Some(fidx) = self.selected_filtered_idx {
            if let Some(&cidx) = self.filtered_indices.get(fidx) {
                let id = self.catalog[cidx].id.clone();
                PENDING_GALLERY_ADD.with(|c| *c.borrow_mut() = Some(id));
                unsafe {
                    let _ = PostMessageW(self.owner_hwnd, WM_APP_GALLERY_ADD, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    fn layout_controls(&mut self) {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let dpi = window_dpi(self.hwnd).max(96);
            let pad = scale_dip_to_px(10.0, dpi);
            let top_h = scale_dip_to_px(30.0, dpi);
            let bot_h = scale_dip_to_px(38.0, dpi);

            let btn_w = scale_dip_to_px(84.0, dpi);
            let gap = scale_dip_to_px(6.0, dpi);
            let mut x = pad;
            let y = pad;
            for id in [IDC_GAL_CAT_ALL, IDC_GAL_CAT_CLASSIC, IDC_GAL_CAT_MODERN] {
                if let Ok(c) = GetDlgItem(self.hwnd, id) {
                    let _ = MoveWindow(c, x, y, btn_w, top_h, true);
                    x += btn_w + gap;
                }
            }
            if let Ok(theme_b) = GetDlgItem(self.hwnd, IDC_GAL_THEME) {
                let tw = scale_dip_to_px(128.0, dpi);
                let _ = MoveWindow(theme_b, x, y, tw, top_h, true);
                x += tw + gap;
            }
            if let Ok(side_b) = GetDlgItem(self.hwnd, IDC_GAL_SIDE) {
                let sw = scale_dip_to_px(92.0, dpi);
                let _ = MoveWindow(side_b, x, y, sw, top_h, true);
                x += sw + gap;
            }
            if let Ok(search) = GetDlgItem(self.hwnd, IDC_GAL_SEARCH) {
                let rem = (w - pad - x).max(110);
                let _ = MoveWindow(search, x, y + 2, rem, top_h - 4, true);
            }

            let grid_y = y + top_h + pad;
            let grid_h = (h - grid_y - bot_h - pad).max(120);
            if !self.grid_hwnd.0.is_null() {
                let _ = MoveWindow(self.grid_hwnd, pad, grid_y, w - pad * 2, grid_h, true);
            }

            let by = h - bot_h + scale_dip_to_px(4.0, dpi);
            let bh = scale_dip_to_px(26.0, dpi);
            if let Ok(cb1) = GetDlgItem(self.hwnd, IDC_GAL_AUTOSTART) {
                let _ = MoveWindow(cb1, pad, by, scale_dip_to_px(185.0, dpi), bh, true);
            }
            if let Ok(cb2) = GetDlgItem(self.hwnd, IDC_GAL_TOPMOST) {
                let _ = MoveWindow(
                    cb2,
                    pad + scale_dip_to_px(192.0, dpi),
                    by,
                    scale_dip_to_px(220.0, dpi),
                    bh,
                    true,
                );
            }
            if let Ok(add_b) = GetDlgItem(self.hwnd, IDC_GAL_ADD_BTN) {
                let aw = scale_dip_to_px(150.0, dpi);
                let _ = MoveWindow(add_b, w - pad - aw, by, aw, bh, true);
            }
        }
    }

    fn grid_hit_test(&self, px_x: i32, px_y: i32) -> Option<usize> {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.grid_hwnd, &mut rc);
        }
        let dpi = window_dpi(self.grid_hwnd).max(96);
        let w_dip = scale_px_to_dip(rc.right - rc.left, dpi);
        let x_dip = scale_px_to_dip(px_x, dpi);
        let y_dip = scale_px_to_dip(px_y, dpi) + self.scroll_y;

        let cols = ((w_dip - 12.0) / 172.0).floor().max(1.0) as usize;
        let card_w = (w_dip - 12.0 - ((cols - 1) as f32) * 8.0) / (cols as f32);
        let card_h = 92.0_f32;
        if x_dip < 6.0 || y_dip < 6.0 {
            return None;
        }
        let col = ((x_dip - 6.0) / (card_w + 8.0)).floor() as usize;
        let row = ((y_dip - 6.0) / (card_h + 8.0)).floor() as usize;
        if col >= cols {
            return None;
        }
        let idx = row * cols + col;
        if idx < self.filtered_indices.len() {
            Some(idx)
        } else {
            None
        }
    }

    fn render_grid(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.grid_hwnd, &mut rc);
        }
        let px_w = (rc.right - rc.left).max(1) as u32;
        let px_h = (rc.bottom - rc.top).max(1) as u32;
        let dpi = window_dpi(self.grid_hwnd).max(96);
        self.surface.ensure_size(px_w, px_h, dpi);

        let w_dip = scale_px_to_dip(px_w as i32, dpi);
        let h_dip = scale_px_to_dip(px_h as i32, dpi);
        let pal = self.theme.palette();

        let cols = ((w_dip - 12.0) / 172.0).floor().max(1.0) as usize;
        let card_w = (w_dip - 12.0 - ((cols - 1) as f32) * 8.0) / (cols as f32);
        let card_h = 92.0_f32;
        let rows = (self.filtered_indices.len() + cols - 1) / cols.max(1);
        self.content_h = 12.0 + (rows as f32) * (card_h + 8.0);
        let max_scroll = (self.content_h - h_dip).max(0.0);
        if self.scroll_y > max_scroll {
            self.scroll_y = max_scroll;
        }

        let dw = d2d().dwrite.clone();
        unsafe {
            let title_fmt = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_BOLD,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    12.5,
                    w!("en-us"),
                )
                .ok();
            let desc_fmt = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    10.5,
                    w!("en-us"),
                )
                .ok();
            let badge_fmt = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    9.0,
                    w!("en-us"),
                )
                .ok();
            if let Some(ref f) = desc_fmt {
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
            if let Some(ref f) = title_fmt {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }

            let rt = self.surface.render_target().clone();
            rt.BeginDraw();
            let bg_clear = if self.theme == AppearanceTheme::Dark {
                rgba(18, 26, 36, 1.0)
            } else {
                rgba(232, 240, 248, 1.0)
            };
            rt.Clear(Some(&bg_clear));

            let card_bg = rt.CreateSolidColorBrush(&pal.surface_subtle, None).ok();
            let card_hov = rt.CreateSolidColorBrush(&pal.surface_hover, None).ok();
            let card_sel = rt
                .CreateSolidColorBrush(&rgba(54, 130, 212, 0.30), None)
                .ok();
            let br_norm = rt.CreateSolidColorBrush(&pal.border_inner, None).ok();
            let br_sel = rt.CreateSolidColorBrush(&pal.border_focus, None).ok();
            let txt_prim = rt.CreateSolidColorBrush(&pal.text_primary, None).ok();
            let txt_sec = rt.CreateSolidColorBrush(&pal.text_secondary, None).ok();
            let classic_pill = rt
                .CreateSolidColorBrush(&rgba(60, 148, 224, 0.25), None)
                .ok();
            let modern_pill = rt
                .CreateSolidColorBrush(&rgba(80, 192, 130, 0.25), None)
                .ok();

            for (fidx, &cidx) in self.filtered_indices.iter().enumerate() {
                let item = &self.catalog[cidx];
                let r = fidx / cols;
                let c = fidx % cols;
                let x = 6.0 + (c as f32) * (card_w + 8.0);
                let y = 6.0 + (r as f32) * (card_h + 8.0) - self.scroll_y;
                if y + card_h < 0.0 || y > h_dip {
                    continue;
                }
                let card_rect = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + card_w,
                    bottom: y + card_h,
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: card_rect,
                    radiusX: 3.0,
                    radiusY: 3.0,
                };
                let is_sel = self.selected_filtered_idx == Some(fidx);
                let is_hov = self.hover_filtered_idx == Some(fidx);
                if is_sel {
                    if let Some(ref b) = card_sel {
                        rt.FillRoundedRectangle(&rr, b);
                    }
                    if let Some(ref b) = br_sel {
                        rt.DrawRoundedRectangle(&rr, b, 1.5, None);
                    }
                } else {
                    if is_hov {
                        if let Some(ref b) = card_hov {
                            rt.FillRoundedRectangle(&rr, b);
                        }
                    } else if let Some(ref b) = card_bg {
                        rt.FillRoundedRectangle(&rr, b);
                    }
                    if let Some(ref b) = br_norm {
                        rt.DrawRoundedRectangle(&rr, b, 1.0, None);
                    }
                }

                // Icon thumbnail
                if let Some(bmp) = self.surface.get_or_load_bitmap(&item.icon_key) {
                    let dst = D2D_RECT_F {
                        left: x + 8.0,
                        top: y + 10.0,
                        right: x + 46.0,
                        bottom: y + 48.0,
                    };
                    rt.DrawBitmap(
                        &bmp,
                        Some(&dst),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }

                // Title
                if let (Some(ref fmt), Some(ref br)) = (&title_fmt, &txt_prim) {
                    let name_u16: Vec<u16> = item.name.encode_utf16().collect();
                    let tr = D2D_RECT_F {
                        left: x + 52.0,
                        top: y + 8.0,
                        right: x + card_w - 8.0,
                        bottom: y + 26.0,
                    };
                    rt.DrawText(&name_u16, fmt, &tr, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }

                // Category badge
                let (pill_br, pill_txt) = if item.category == GadgetCategory::Classic {
                    (&classic_pill, "Classic Win7")
                } else {
                    (&modern_pill, "Modern")
                };
                if let Some(ref pb) = pill_br {
                    let pr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x + 52.0,
                            top: y + 28.0,
                            right: x + 122.0,
                            bottom: y + 43.0,
                        },
                        radiusX: 2.0,
                        radiusY: 2.0,
                    };
                    rt.FillRoundedRectangle(&pr, pb);
                }
                if let (Some(ref fmt), Some(ref br)) = (&badge_fmt, &txt_prim) {
                    let u16t: Vec<u16> = pill_txt.encode_utf16().collect();
                    let pr = D2D_RECT_F {
                        left: x + 56.0,
                        top: y + 28.0,
                        right: x + 124.0,
                        bottom: y + 43.0,
                    };
                    rt.DrawText(&u16t, fmt, &pr, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }

                // Description
                if let (Some(ref fmt), Some(ref br)) = (&desc_fmt, &txt_sec) {
                    let u16t: Vec<u16> = item.description.encode_utf16().collect();
                    let dr = D2D_RECT_F {
                        left: x + 10.0,
                        top: y + 52.0,
                        right: x + card_w - 8.0,
                        bottom: y + card_h - 6.0,
                    };
                    rt.DrawText(&u16t, fmt, &dr, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }

            let _ = rt.EndDraw(None, None);
        }
    }
}

unsafe extern "system" fn gallery_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let ptr = cs.lpCreateParams as *mut GalleryState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            let st = &mut *ptr;
            st.hwnd = hwnd;
            st.rebuild_filter();

            let hinst = hinstance();
            let mk_btn = |id: i32, text: PCWSTR, is_def: bool| {
                let style = WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        if is_def { BS_DEFPUSHBUTTON } else { BS_PUSHBUTTON } as u32,
                    );
                let h = CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    text,
                    style,
                    0,
                    0,
                    80,
                    26,
                    hwnd,
                    HMENU(id as isize as *mut _),
                    hinst,
                    None,
                )
                .unwrap_or_default();
                SendMessageW(h, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                h
            };

            mk_btn(IDC_GAL_CAT_ALL, w!("All (20)"), false);
            mk_btn(IDC_GAL_CAT_CLASSIC, w!("Classic (10)"), false);
            mk_btn(IDC_GAL_CAT_MODERN, w!("Modern (10)"), false);
            let theme_lbl = if st.theme == AppearanceTheme::Dark {
                w!("Theme: Dark Glass")
            } else {
                w!("Theme: Light Frosted")
            };
            mk_btn(IDC_GAL_THEME, theme_lbl, false);
            let side_lbl = if st.dock_side == DockSide::Right {
                w!("Dock: Right")
            } else {
                w!("Dock: Left")
            };
            mk_btn(IDC_GAL_SIDE, side_lbl, false);

            let search = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                160,
                24,
                hwnd,
                HMENU(IDC_GAL_SEARCH as isize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(search, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));

            let mk_chk = |id: i32, text: PCWSTR, checked: bool| {
                let h = CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    text,
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_TABSTOP
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            BS_AUTOCHECKBOX as u32,
                        ),
                    0,
                    0,
                    180,
                    24,
                    hwnd,
                    HMENU(id as isize as *mut _),
                    hinst,
                    None,
                )
                .unwrap_or_default();
                SendMessageW(h, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                SendMessageW(
                    h,
                    BM_SETCHECK,
                    WPARAM(if checked { 1 } else { 0 }),
                    LPARAM(0),
                );
                h
            };
            mk_chk(IDC_GAL_AUTOSTART, w!("Start with Windows"), st.auto_start);
            mk_chk(IDC_GAL_TOPMOST, w!("Keep Sidebar on Top"), st.sidebar_topmost);
            mk_btn(IDC_GAL_ADD_BTN, w!("Add Gadget"), true);

            st.grid_hwnd = CreateWindowExW(
                Default::default(),
                w!("Win7SidebarGalleryGrid"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                0,
                0,
                400,
                300,
                hwnd,
                None,
                hinst,
                Some(ptr as *const _),
            )
            .unwrap_or_default();

            st.layout_controls();
            LRESULT(0)
        }
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                (*ptr).layout_controls();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let st = &mut *ptr;
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            match id {
                IDC_GAL_CAT_ALL => {
                    st.filter = FilterMode::All;
                    st.rebuild_filter();
                    let _ = InvalidateRect(st.grid_hwnd, None, false);
                }
                IDC_GAL_CAT_CLASSIC => {
                    st.filter = FilterMode::Classic;
                    st.rebuild_filter();
                    let _ = InvalidateRect(st.grid_hwnd, None, false);
                }
                IDC_GAL_CAT_MODERN => {
                    st.filter = FilterMode::Modern;
                    st.rebuild_filter();
                    let _ = InvalidateRect(st.grid_hwnd, None, false);
                }
                IDC_GAL_SEARCH if code == windows::Win32::UI::WindowsAndMessaging::EN_CHANGE => {
                    if let Ok(h) = GetDlgItem(hwnd, IDC_GAL_SEARCH) {
                        let len = GetWindowTextLengthW(h).max(0) as usize;
                        let mut buf = vec![0u16; len + 1];
                        let n = GetWindowTextW(h, &mut buf) as usize;
                        st.search = String::from_utf16_lossy(&buf[..n]);
                        st.rebuild_filter();
                        let _ = InvalidateRect(st.grid_hwnd, None, false);
                    }
                }
                IDC_GAL_THEME => {
                    let _ = PostMessageW(st.owner_hwnd, WM_APP_GALLERY_TOGGLE_THEME, WPARAM(0), LPARAM(0));
                }
                IDC_GAL_SIDE => {
                    let _ = PostMessageW(st.owner_hwnd, WM_APP_GALLERY_TOGGLE_SIDE, WPARAM(0), LPARAM(0));
                }
                IDC_GAL_AUTOSTART => {
                    let _ = PostMessageW(st.owner_hwnd, WM_APP_GALLERY_TOGGLE_AUTOSTART, WPARAM(0), LPARAM(0));
                }
                IDC_GAL_TOPMOST => {
                    let _ = PostMessageW(st.owner_hwnd, WM_APP_GALLERY_TOGGLE_TOPMOST, WPARAM(0), LPARAM(0));
                }
                IDC_GAL_ADD_BTN => {
                    st.trigger_add_selected();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                GALLERY_PTR.with(|c| *c.borrow_mut() = None);
                let boxed = Box::from_raw(ptr);
                if !boxed.grid_hwnd.0.is_null() {
                    SetWindowLongPtrW(boxed.grid_hwnd, GWLP_USERDATA, 0);
                }
                let _ = DeleteObject(boxed.font);
                let _ = DeleteObject(boxed.font_bold);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn gallery_grid_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let st = &mut *ptr;
                st.render_grid();
                let (pw, ph) = st.surface.pixel_size();
                let _ = BitBlt(hdc, 0, 0, pw as i32, ph as i32, st.surface.hdc(), 0, 0, SRCCOPY);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let hov = st.grid_hit_test(x, y);
                if hov != st.hover_filtered_idx {
                    st.hover_filtered_idx = hov;
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                st.selected_filtered_idx = st.grid_hit_test(x, y);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if let Some(hit) = st.grid_hit_test(x, y) {
                    st.selected_filtered_idx = Some(hit);
                    st.trigger_add_selected();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let delta = ((wparam.0 >> 16) as i16) as f32;
                st.scroll_y = (st.scroll_y - (delta / 120.0) * 44.0).max(0.0);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================================================================
// Dynamic Per-Gadget Options Dialog Window
// ============================================================================

const IDC_OPT_OK: i32 = 9001;
const IDC_OPT_CANCEL: i32 = 9002;
const IDC_OPT_BASE_CTRL: i32 = 9100;
const IDC_OPT_BASE_BROWSE: i32 = 9200;

struct OptionsState {
    owner_hwnd: HWND,
    hwnd: HWND,
    instance_id: String,
    gadget_name: String,
    fields: Vec<SettingField>,
    font: HFONT,
    font_bold: HFONT,
}

static OPTIONS_CLASS: OnceLock<()> = OnceLock::new();

thread_local! {
    static PENDING_OPTIONS_SAVE: RefCell<Option<(String, HashMap<String, serde_json::Value>)>> =
        const { RefCell::new(None) };
}

pub fn take_pending_options_save() -> Option<(String, HashMap<String, serde_json::Value>)> {
    PENDING_OPTIONS_SAVE.with(|c| c.borrow_mut().take())
}

pub fn show_options_dialog(
    owner_hwnd: HWND,
    instance_id: String,
    gadget_name: String,
    fields: Vec<SettingField>,
    dark: bool,
) {
    OPTIONS_CLASS.get_or_init(|| unsafe {
        let hinst = hinstance();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(options_wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: std::mem::transmute(GetStockObject(
                windows::Win32::Graphics::Gdi::WHITE_BRUSH,
            )),
            lpszClassName: w!("Win7SidebarOptionsDlg"),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });

    let field_count = fields.len().max(1) as f32;
    let extra_multiline: f32 = fields
        .iter()
        .map(|f| match f.kind {
            SettingKind::Text { multiline: true } => 44.0,
            _ => 0.0,
        })
        .sum();
    let dpi = window_dpi(owner_hwnd).max(96);
    let w_px = scale_dip_to_px(430.0, dpi);
    let h_px = scale_dip_to_px(130.0 + field_count * 40.0 + extra_multiline, dpi).min(640);

    let title = format!("{} - Options", gadget_name);
    let state = Box::new(OptionsState {
        owner_hwnd,
        hwnd: HWND::default(),
        instance_id,
        gadget_name,
        fields,
        font: create_segoe_font(13, false),
        font_bold: create_segoe_font(14, true),
    });
    let raw = Box::into_raw(state);

    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT,
            w!("Win7SidebarOptionsDlg"),
            &HSTRING::from(&title),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            240,
            180,
            w_px,
            h_px,
            owner_hwnd,
            None,
            hinstance(),
            Some(raw as *const _),
        )
        .unwrap_or_default();
        if !hwnd.0.is_null() {
            apply_immersive_dark_titlebar(hwnd, dark);
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

unsafe extern "system" fn options_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let ptr = cs.lpCreateParams as *mut OptionsState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            let st = &mut *ptr;
            st.hwnd = hwnd;

            let dpi = window_dpi(hwnd).max(96);
            let hinst = hinstance();
            let mut y = scale_dip_to_px(18.0, dpi);
            let lx = scale_dip_to_px(16.0, dpi);
            let lw = scale_dip_to_px(136.0, dpi);
            let cx = scale_dip_to_px(158.0, dpi);
            let cw = scale_dip_to_px(240.0, dpi);

            for (i, field) in st.fields.iter().enumerate() {
                let ctrl_id = IDC_OPT_BASE_CTRL + i as i32;
                let lbl = CreateWindowExW(
                    Default::default(),
                    w!("STATIC"),
                    &HSTRING::from(&field.label),
                    WS_CHILD | WS_VISIBLE,
                    lx,
                    y + 3,
                    lw,
                    scale_dip_to_px(24.0, dpi),
                    hwnd,
                    None,
                    hinst,
                    None,
                )
                .unwrap_or_default();
                SendMessageW(lbl, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));

                match &field.kind {
                    SettingKind::Text { multiline } => {
                        let h = if *multiline {
                            scale_dip_to_px(66.0, dpi)
                        } else {
                            scale_dip_to_px(24.0, dpi)
                        };
                        let flags = WS_CHILD
                            | WS_VISIBLE
                            | WS_BORDER
                            | WS_TABSTOP
                            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(if *multiline {
                                ((ES_MULTILINE | ES_WANTRETURN) as u32) | WS_VSCROLL.0
                            } else {
                                ES_AUTOHSCROLL as u32
                            });
                        let val_s = field.value.as_str().unwrap_or("");
                        let ed = CreateWindowExW(
                            Default::default(),
                            w!("EDIT"),
                            &HSTRING::from(val_s),
                            flags,
                            cx,
                            y,
                            cw,
                            h,
                            hwnd,
                            HMENU(ctrl_id as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(ed, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        y += h + scale_dip_to_px(10.0, dpi);
                    }
                    SettingKind::Select { options } => {
                        let cb = CreateWindowExW(
                            Default::default(),
                            w!("COMBOBOX"),
                            w!(""),
                            WS_CHILD
                                | WS_VISIBLE
                                | WS_TABSTOP
                                | WS_VSCROLL
                                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                                    CBS_DROPDOWNLIST as u32,
                                ),
                            cx,
                            y,
                            cw,
                            scale_dip_to_px(180.0, dpi),
                            hwnd,
                            HMENU(ctrl_id as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(cb, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        let cur_val = field.value.as_str().unwrap_or("");
                        let mut sel_idx = 0usize;
                        for (oi, (val, label)) in options.iter().enumerate() {
                            let hstr = HSTRING::from(label);
                            SendMessageW(cb, CB_ADDSTRING, WPARAM(0), LPARAM(hstr.as_ptr() as isize));
                            if val == cur_val {
                                sel_idx = oi;
                            }
                        }
                        SendMessageW(cb, CB_SETCURSEL, WPARAM(sel_idx), LPARAM(0));
                        y += scale_dip_to_px(34.0, dpi);
                    }
                    SettingKind::Bool => {
                        let chk = CreateWindowExW(
                            Default::default(),
                            w!("BUTTON"),
                            w!("Enabled"),
                            WS_CHILD
                                | WS_VISIBLE
                                | WS_TABSTOP
                                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                                    BS_AUTOCHECKBOX as u32,
                                ),
                            cx,
                            y,
                            cw,
                            scale_dip_to_px(24.0, dpi),
                            hwnd,
                            HMENU(ctrl_id as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(chk, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        let b = field.value.as_bool().unwrap_or(false);
                        SendMessageW(chk, BM_SETCHECK, WPARAM(if b { 1 } else { 0 }), LPARAM(0));
                        y += scale_dip_to_px(34.0, dpi);
                    }
                    SettingKind::IntRange { min, max } => {
                        let v = field.value.as_i64().unwrap_or(*min as i64);
                        let ed = CreateWindowExW(
                            Default::default(),
                            w!("EDIT"),
                            &HSTRING::from(&v.to_string()),
                            WS_CHILD
                                | WS_VISIBLE
                                | WS_BORDER
                                | WS_TABSTOP
                                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                                    ES_AUTOHSCROLL as u32,
                                ),
                            cx,
                            y,
                            scale_dip_to_px(100.0, dpi),
                            scale_dip_to_px(24.0, dpi),
                            hwnd,
                            HMENU(ctrl_id as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(ed, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        let range_txt = format!("({} .. {})", min, max);
                        let rl = CreateWindowExW(
                            Default::default(),
                            w!("STATIC"),
                            &HSTRING::from(&range_txt),
                            WS_CHILD | WS_VISIBLE,
                            cx + scale_dip_to_px(108.0, dpi),
                            y + 3,
                            scale_dip_to_px(120.0, dpi),
                            scale_dip_to_px(22.0, dpi),
                            hwnd,
                            None,
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(rl, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        y += scale_dip_to_px(34.0, dpi);
                    }
                    SettingKind::FolderPath => {
                        let val_s = field.value.as_str().unwrap_or("");
                        let ed = CreateWindowExW(
                            Default::default(),
                            w!("EDIT"),
                            &HSTRING::from(val_s),
                            WS_CHILD
                                | WS_VISIBLE
                                | WS_BORDER
                                | WS_TABSTOP
                                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                                    ES_AUTOHSCROLL as u32,
                                ),
                            cx,
                            y,
                            cw - scale_dip_to_px(66.0, dpi),
                            scale_dip_to_px(24.0, dpi),
                            hwnd,
                            HMENU(ctrl_id as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(ed, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        let br = CreateWindowExW(
                            Default::default(),
                            w!("BUTTON"),
                            w!("Browse"),
                            WS_CHILD
                                | WS_VISIBLE
                                | WS_TABSTOP
                                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                                    BS_PUSHBUTTON as u32,
                                ),
                            cx + cw - scale_dip_to_px(62.0, dpi),
                            y,
                            scale_dip_to_px(62.0, dpi),
                            scale_dip_to_px(24.0, dpi),
                            hwnd,
                            HMENU((IDC_OPT_BASE_BROWSE + i as i32) as isize as *mut _),
                            hinst,
                            None,
                        )
                        .unwrap_or_default();
                        SendMessageW(br, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
                        y += scale_dip_to_px(34.0, dpi);
                    }
                }
            }

            let by = y + scale_dip_to_px(10.0, dpi);
            let ok_b = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("OK"),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        BS_DEFPUSHBUTTON as u32,
                    ),
                scale_dip_to_px(220.0, dpi),
                by,
                scale_dip_to_px(85.0, dpi),
                scale_dip_to_px(28.0, dpi),
                hwnd,
                HMENU(IDC_OPT_OK as isize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(ok_b, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));

            let can_b = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Cancel"),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        BS_PUSHBUTTON as u32,
                    ),
                scale_dip_to_px(312.0, dpi),
                by,
                scale_dip_to_px(85.0, dpi),
                scale_dip_to_px(28.0, dpi),
                hwnd,
                HMENU(IDC_OPT_CANCEL as isize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(can_b, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OptionsState;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let id = (wparam.0 & 0xFFFF) as i32;
            let field_count = (*ptr).fields.len() as i32;
            if id >= IDC_OPT_BASE_BROWSE && id < IDC_OPT_BASE_BROWSE + field_count {
                let idx = id - IDC_OPT_BASE_BROWSE;
                if let Some(folder) = pick_folder_dialog(hwnd) {
                    if let Ok(ed) = GetDlgItem(hwnd, IDC_OPT_BASE_CTRL + idx) {
                        let _ = SetWindowTextW(ed, &HSTRING::from(&folder));
                    }
                }
                return LRESULT(0);
            }
            if id == IDC_OPT_OK {
                let owner_hwnd;
                let instance_id;
                let mut map = HashMap::new();
                {
                    let st = &*ptr;
                    owner_hwnd = st.owner_hwnd;
                    instance_id = st.instance_id.clone();
                    for (i, field) in st.fields.iter().enumerate() {
                        let Ok(ctrl) = GetDlgItem(hwnd, IDC_OPT_BASE_CTRL + i as i32) else {
                            continue;
                        };
                        match &field.kind {
                            SettingKind::Text { .. } | SettingKind::FolderPath => {
                                let len = GetWindowTextLengthW(ctrl).max(0) as usize;
                                let mut buf = vec![0u16; len + 1];
                                let n = GetWindowTextW(ctrl, &mut buf) as usize;
                                let txt = String::from_utf16_lossy(&buf[..n]);
                                map.insert(field.key.clone(), serde_json::Value::String(txt));
                            }
                            SettingKind::Select { options } => {
                                let idx = SendMessageW(ctrl, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                                if idx >= 0 && (idx as usize) < options.len() {
                                    map.insert(
                                        field.key.clone(),
                                        serde_json::Value::String(options[idx as usize].0.clone()),
                                    );
                                }
                            }
                            SettingKind::Bool => {
                                let chk = SendMessageW(ctrl, BM_GETCHECK, WPARAM(0), LPARAM(0)).0;
                                map.insert(field.key.clone(), serde_json::Value::Bool(chk == 1));
                            }
                            SettingKind::IntRange { min, max } => {
                                let len = GetWindowTextLengthW(ctrl).max(0) as usize;
                                let mut buf = vec![0u16; len + 1];
                                let n = GetWindowTextW(ctrl, &mut buf) as usize;
                                let txt = String::from_utf16_lossy(&buf[..n]);
                                if let Ok(parsed) = txt.trim().parse::<i32>() {
                                    map.insert(
                                        field.key.clone(),
                                        serde_json::Value::Number((parsed.clamp(*min, *max)).into()),
                                    );
                                }
                            }
                        }
                    }
                }
                PENDING_OPTIONS_SAVE.with(|c| {
                    *c.borrow_mut() = Some((instance_id, map));
                });
                let _ = PostMessageW(owner_hwnd, WM_APP_OPTIONS_APPLIED, WPARAM(0), LPARAM(0));
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if id == IDC_OPT_CANCEL {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OptionsState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                let boxed = Box::from_raw(ptr);
                let _ = DeleteObject(boxed.font);
                let _ = DeleteObject(boxed.font_bold);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
