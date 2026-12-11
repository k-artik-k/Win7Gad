use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{BOOL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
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

use crate::config::AppConfig;
use crate::theme::{rgba, AppearanceTheme};
use crate::win32::dpi::{scale_dip_to_px, scale_px_to_dip, window_dpi};
use crate::win32::layered_window::{d2d, LayeredSurface};

pub const WM_APP_GALLERY_ADD: u32 = WM_APP + 201;
pub const WM_APP_GALLERY_TOGGLE_THEME: u32 = WM_APP + 202;
pub const WM_APP_GALLERY_TOGGLE_AUTOSTART: u32 = WM_APP + 204;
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
        let _ = dialog.SetTitle(w!("Select Pictures Folder for Slide Show"));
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
// Native Windows 7 Desktop Gadgets Gallery (Pixel-faithful v2 look)
// ============================================================================

const IDC_GAL_SEARCH: i32 = 401;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FilterMode {
    All,
    Classic,
    Modern,
}

struct GalleryState {
    owner_hwnd: HWND,
    hwnd: HWND,
    canvas_hwnd: HWND,
    catalog: Vec<GadgetCatalogEntry>,
    active_counts: HashMap<String, usize>,
    filtered_indices: Vec<usize>,
    selected_filtered_idx: Option<usize>,
    hover_filtered_idx: Option<usize>,
    filter: FilterMode,
    search: String,
    page: usize,
    details_expanded: bool,
    theme: AppearanceTheme,
    auto_start: bool,
    surface: LayeredSurface,
    font: HFONT,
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
            let _ = InvalidateRect(st.canvas_hwnd, None, false);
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
            lpfnWndProc: Some(gallery_canvas_proc),
            hInstance: hinst,
            hCursor: hand,
            lpszClassName: w!("Win7SidebarGalleryCanvas"),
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
            let _ = InvalidateRect(st.canvas_hwnd, None, false);
        }
        return;
    }

    let dpi = window_dpi(owner_hwnd).max(96);
    let w_px = scale_dip_to_px(760.0, dpi);
    let h_px = scale_dip_to_px(515.0, dpi);
    let mut active_counts = HashMap::new();
    for inst in &config.instances {
        *active_counts.entry(inst.gadget_id.clone()).or_insert(0) += 1;
    }

    let boxed = Box::new(GalleryState {
        owner_hwnd,
        hwnd: HWND::default(),
        canvas_hwnd: HWND::default(),
        catalog,
        active_counts,
        filtered_indices: Vec::new(),
        selected_filtered_idx: Some(0),
        hover_filtered_idx: None,
        filter: FilterMode::All,
        search: String::new(),
        page: 0,
        details_expanded: true,
        theme: config.theme,
        auto_start: config.auto_start,
        surface: LayeredSurface::new(760, 480, 96),
        font: create_segoe_font(12, false),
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
            apply_immersive_dark_titlebar(hwnd, false);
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
        let tp = self.total_pages();
        if self.page >= tp {
            self.page = tp - 1;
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
    }

    fn per_page(&self, w_dip: f32, h_dip: f32) -> (usize, usize) {
        let cols = ((w_dip - 40.0) / 168.0).floor().max(1.0) as usize;
        let footer_h = if self.details_expanded { 108.0 } else { 32.0 };
        let grid_h = (h_dip - 40.0 - footer_h).max(120.0);
        let rows = ((grid_h - 12.0) / 118.0).floor().max(1.0) as usize;
        (cols, cols * rows)
    }

    fn total_pages(&self) -> usize {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.canvas_hwnd, &mut rc);
        }
        let dpi = window_dpi(self.canvas_hwnd).max(96);
        let w_dip = scale_px_to_dip((rc.right - rc.left).max(740), dpi);
        let h_dip = scale_px_to_dip((rc.bottom - rc.top).max(460), dpi);
        let (_, pp) = self.per_page(w_dip, h_dip);
        ((self.filtered_indices.len() + pp - 1) / pp.max(1)).max(1)
    }

    fn sync_config(&mut self, config: &AppConfig) {
        self.theme = config.theme;
        self.auto_start = config.auto_start;
        self.active_counts.clear();
        for inst in &config.instances {
            *self.active_counts.entry(inst.gadget_id.clone()).or_insert(0) += 1;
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
            if !self.canvas_hwnd.0.is_null() {
                let _ = MoveWindow(self.canvas_hwnd, 0, 0, w, h, true);
            }
            if let Ok(search) = GetDlgItem(self.hwnd, IDC_GAL_SEARCH) {
                let sw = scale_dip_to_px(170.0, dpi);
                let sh = scale_dip_to_px(18.0, dpi);
                let sx = w - scale_dip_to_px(210.0, dpi);
                let sy = scale_dip_to_px(10.0, dpi);
                let _ = MoveWindow(search, sx, sy, sw, sh, true);
            }
        }
    }

    fn hit_tile(&self, x_dip: f32, y_dip: f32, w_dip: f32, h_dip: f32) -> Option<usize> {
        let footer_h = if self.details_expanded { 108.0 } else { 32.0 };
        if y_dip < 42.0 || y_dip >= h_dip - footer_h {
            return None;
        }
        let (cols, pp) = self.per_page(w_dip, h_dip);
        let cell_w = ((w_dip - 48.0) / (cols as f32)).min(190.0);
        let grid_left = (w_dip - (cols as f32) * cell_w) * 0.5;
        if x_dip < grid_left || x_dip >= grid_left + (cols as f32) * cell_w {
            return None;
        }
        let col = ((x_dip - grid_left) / cell_w).floor() as usize;
        let row = ((y_dip - 54.0) / 118.0).floor() as isize;
        if row < 0 || col >= cols {
            return None;
        }
        let rel = (row as usize) * cols + col;
        if rel >= pp {
            return None;
        }
        let fidx = self.page * pp + rel;
        if fidx < self.filtered_indices.len() {
            Some(fidx)
        } else {
            None
        }
    }

    fn handle_canvas_click(&mut self, px_x: i32, px_y: i32, dbl: bool) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.canvas_hwnd, &mut rc);
        }
        let dpi = window_dpi(self.canvas_hwnd).max(96);
        let w = scale_px_to_dip(rc.right - rc.left, dpi);
        let h = scale_px_to_dip(rc.bottom - rc.top, dpi);
        let x = scale_px_to_dip(px_x, dpi);
        let y = scale_px_to_dip(px_y, dpi);

        // Toolbar bar (0..38 DIP)
        if y < 38.0 {
            if x >= 14.0 && x <= 34.0 {
                if self.page > 0 {
                    self.page -= 1;
                }
            } else if x >= 38.0 && x <= 58.0 {
                let tp = self.total_pages();
                if self.page + 1 < tp {
                    self.page += 1;
                }
            } else if x >= 146.0 && x <= 200.0 {
                self.filter = FilterMode::All;
                self.page = 0;
                self.rebuild_filter();
            } else if x >= 204.0 && x <= 278.0 {
                self.filter = FilterMode::Classic;
                self.page = 0;
                self.rebuild_filter();
            } else if x >= 282.0 && x <= 350.0 {
                self.filter = FilterMode::Modern;
                self.page = 0;
                self.rebuild_filter();
            } else if x >= w - 344.0 && x <= w - 226.0 {
                unsafe {
                    let _ = PostMessageW(self.owner_hwnd, WM_APP_GALLERY_TOGGLE_THEME, WPARAM(0), LPARAM(0));
                }
            }
            unsafe {
                let _ = InvalidateRect(self.canvas_hwnd, None, false);
            }
            return;
        }

        // Footer panel
        let footer_h = if self.details_expanded { 108.0 } else { 32.0 };
        let fy = h - footer_h;
        if y >= fy {
            if y <= fy + 28.0 && x < 160.0 {
                self.details_expanded = !self.details_expanded;
            } else if self.details_expanded && x >= w - 144.0 && x <= w - 16.0 && y >= fy + 32.0 && y <= fy + 62.0 {
                self.trigger_add_selected();
            } else if self.details_expanded && x >= w - 178.0 && x <= w - 16.0 && y >= fy + 70.0 {
                unsafe {
                    let _ = PostMessageW(self.owner_hwnd, WM_APP_GALLERY_TOGGLE_AUTOSTART, WPARAM(0), LPARAM(0));
                }
            }
            unsafe {
                let _ = InvalidateRect(self.canvas_hwnd, None, false);
            }
            return;
        }

        // Grid tiles
        if let Some(fidx) = self.hit_tile(x, y, w, h) {
            self.selected_filtered_idx = Some(fidx);
            if dbl {
                self.trigger_add_selected();
            }
            unsafe {
                let _ = InvalidateRect(self.canvas_hwnd, None, false);
            }
        }
    }

    fn render_canvas(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.canvas_hwnd, &mut rc);
        }
        let px_w = (rc.right - rc.left).max(1) as u32;
        let px_h = (rc.bottom - rc.top).max(1) as u32;
        let dpi = window_dpi(self.canvas_hwnd).max(96);
        self.surface.ensure_size(px_w, px_h, dpi);

        let w = scale_px_to_dip(px_w as i32, dpi);
        let h = scale_px_to_dip(px_h as i32, dpi);
        let (cols, pp) = self.per_page(w, h);
        let tp = ((self.filtered_indices.len() + pp - 1) / pp.max(1)).max(1);
        if self.page >= tp {
            self.page = tp - 1;
        }
        let footer_h = if self.details_expanded { 108.0 } else { 32.0 };

        let dw = d2d().dwrite.clone();
        unsafe {
            let fmt_ui = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    11.5,
                    w!("en-us"),
                )
                .ok();
            let fmt_bold = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_BOLD,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    13.0,
                    w!("en-us"),
                )
                .ok();
            let fmt_tile = dw
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    11.5,
                    w!("en-us"),
                )
                .ok();
            if let Some(ref f) = fmt_tile {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }
            if let Some(ref f) = fmt_ui {
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }

            let rt = self.surface.render_target();
            rt.BeginDraw();
            rt.Clear(Some(&rgba(255, 255, 255, 1.0)));

            // 1. Authentic Midnight-Sapphire Top Gallery Toolbar (rcdata_20045)
            if let Some(bg) = self.surface.get_or_load_bitmap("gal_toolbar_bg") {
                let r = D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w,
                    bottom: 38.0,
                };
                rt.DrawBitmap(&bg, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            } else {
                let br = rt.CreateSolidColorBrush(&rgba(18, 44, 76, 1.0), None).ok();
                if let Some(ref b) = br {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: 38.0 }, b);
                }
            }

            let br_blue_line = rt.CreateSolidColorBrush(&rgba(43, 111, 179, 1.0), None).ok();
            if let Some(ref b) = br_blue_line {
                rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 38.0, right: w, bottom: 40.0 }, b);
            }

            // Left page arrow buttons (rcdata_20012 / 20015 cropped 22x23)
            if let Some(al) = self.surface.get_or_load_bitmap("gal_arrow_left") {
                let sy = if self.page == 0 { 69.0 } else { 0.0 };
                rt.DrawBitmap(
                    &al,
                    Some(&D2D_RECT_F { left: 12.0, top: 7.0, right: 34.0, bottom: 30.0 }),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    Some(&D2D_RECT_F { left: 0.0, top: sy, right: 22.0, bottom: sy + 23.0 }),
                );
            }
            if let Some(ar) = self.surface.get_or_load_bitmap("gal_arrow_right") {
                let sy = if self.page + 1 >= tp { 69.0 } else { 0.0 };
                rt.DrawBitmap(
                    &ar,
                    Some(&D2D_RECT_F { left: 36.0, top: 7.0, right: 58.0, bottom: 30.0 }),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    Some(&D2D_RECT_F { left: 0.0, top: sy, right: 22.0, bottom: sy + 23.0 }),
                );
            }

            let br_white = rt.CreateSolidColorBrush(&rgba(240, 247, 255, 1.0), None).ok();
            let br_pill = rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.16), None).ok();
            let br_pill_act = rt.CreateSolidColorBrush(&rgba(66, 152, 232, 0.45), None).ok();
            let br_pill_rim = rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.34), None).ok();

            if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_white) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let pg: Vec<u16> = format!("Page {} of {}", self.page + 1, tp).encode_utf16().collect();
                rt.DrawText(&pg, fmt, &D2D_RECT_F { left: 66.0, top: 0.0, right: 142.0, bottom: 38.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }

            // Filter & Theme toolbar pills
            let pills = [
                (146.0, 52.0, "All", self.filter == FilterMode::All),
                (204.0, 72.0, "Classics", self.filter == FilterMode::Classic),
                (282.0, 66.0, "Modern", self.filter == FilterMode::Modern),
                (
                    w - 344.0,
                    118.0,
                    if self.theme == AppearanceTheme::Dark {
                        "Theme: Dark"
                    } else {
                        "Theme: Light"
                    },
                    false,
                ),
            ];
            for (px, pw, lbl, active) in pills {
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: px, top: 8.0, right: px + pw, bottom: 30.0 },
                    radiusX: 3.0,
                    radiusY: 3.0,
                };
                if active {
                    if let Some(ref b) = br_pill_act { rt.FillRoundedRectangle(&rr, b); }
                } else if let Some(ref b) = br_pill {
                    rt.FillRoundedRectangle(&rr, b);
                }
                if let Some(ref b) = br_pill_rim { rt.DrawRoundedRectangle(&rr, b, 1.0, None); }
                if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_white) {
                    let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                    let u16t: Vec<u16> = lbl.encode_utf16().collect();
                    rt.DrawText(&u16t, fmt, &rr.rect, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }

            // White search box frame around native EDIT + magnifying lens (rcdata_5004)
            let sbox = D2D_RECT_F { left: w - 216.0, top: 8.0, right: w - 14.0, bottom: 30.0 };
            rt.FillRectangle(&sbox, br_white.as_ref().unwrap());
            if let Some(srch_ico) = self.surface.get_or_load_bitmap("chrome_search") {
                rt.DrawBitmap(
                    &srch_ico,
                    Some(&D2D_RECT_F { left: w - 34.0, top: 10.0, right: w - 16.0, bottom: 28.0 }),
                    0.9,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }

            // 2. Pure White Win7 Icon Grid Viewport
            let cell_w = ((w - 48.0) / (cols as f32)).min(190.0);
            let grid_left = (w - (cols as f32) * cell_w) * 0.5;

            let br_sel_bg = rt.CreateSolidColorBrush(&rgba(230, 243, 255, 1.0), None).ok();
            let br_sel_bd = rt.CreateSolidColorBrush(&rgba(140, 196, 250, 1.0), None).ok();
            let br_hov_bg = rt.CreateSolidColorBrush(&rgba(242, 248, 255, 1.0), None).ok();
            let br_ink = rt.CreateSolidColorBrush(&rgba(30, 57, 91, 1.0), None).ok();
            let br_badge = rt.CreateSolidColorBrush(&rgba(43, 125, 233, 1.0), None).ok();

            let start_idx = self.page * pp;
            for (rel, &cidx) in self.filtered_indices.iter().skip(start_idx).take(pp).enumerate() {
                let abs_fidx = start_idx + rel;
                let item = &self.catalog[cidx];
                let r = rel / cols;
                let col = rel % cols;
                let tx = grid_left + (col as f32) * cell_w + 6.0;
                let ty = 52.0 + (r as f32) * 118.0;
                let tw = cell_w - 12.0;
                let th = 108.0;
                let tr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: tx, top: ty, right: tx + tw, bottom: ty + th },
                    radiusX: 3.0,
                    radiusY: 3.0,
                };

                if self.selected_filtered_idx == Some(abs_fidx) {
                    if let Some(ref b) = br_sel_bg { rt.FillRoundedRectangle(&tr, b); }
                    if let Some(ref b) = br_sel_bd { rt.DrawRoundedRectangle(&tr, b, 1.0, None); }
                } else if self.hover_filtered_idx == Some(abs_fidx) {
                    if let Some(ref b) = br_hov_bg { rt.FillRoundedRectangle(&tr, b); }
                    if let Some(ref b) = br_sel_bd { rt.DrawRoundedRectangle(&tr, b, 0.7, None); }
                }

                // Real Win7 64x64 Gadget Icon centered cleanly
                let icon_sz = 62.0;
                if let Some(bmp) = self.surface.get_or_load_bitmap(&item.icon_key) {
                    let ix = tx + (tw - icon_sz) * 0.5;
                    let iy = ty + 8.0;
                    rt.DrawBitmap(
                        &bmp,
                        Some(&D2D_RECT_F { left: ix, top: iy, right: ix + icon_sz, bottom: iy + icon_sz }),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }

                if let Some(&cnt) = self.active_counts.get(&item.id) {
                    if cnt > 0 {
                        let bx = tx + tw - 22.0;
                        let by = ty + 14.0;
                        if let Some(ref b) = br_badge {
                            rt.FillEllipse(&D2D1_ELLIPSE { point: windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F { x: bx, y: by }, radiusX: 9.0, radiusY: 9.0 }, b);
                        }
                        if let (Some(ref fmt), Some(ref br)) = (&fmt_tile, &br_white) {
                            let ctxt: Vec<u16> = cnt.to_string().encode_utf16().collect();
                            rt.DrawText(&ctxt, fmt, &D2D_RECT_F { left: bx - 9.0, top: by - 9.0, right: bx + 9.0, bottom: by + 9.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                        }
                    }
                }

                if let (Some(ref fmt), Some(ref br)) = (&fmt_tile, &br_ink) {
                    let u16n: Vec<u16> = item.name.encode_utf16().collect();
                    rt.DrawText(&u16n, fmt, &D2D_RECT_F { left: tx + 4.0, top: ty + 74.0, right: tx + tw - 4.0, bottom: ty + 102.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }

            // 3. Light-Blue Frosted Footer Details Strip (matching v2 gallery.png)
            let fy = h - footer_h;
            let br_fbg = rt.CreateSolidColorBrush(&rgba(241, 245, 251, 1.0), None).ok();
            let br_fborder = rt.CreateSolidColorBrush(&rgba(202, 214, 232, 1.0), None).ok();
            let br_muted = rt.CreateSolidColorBrush(&rgba(92, 114, 144, 1.0), None).ok();
            if let Some(ref b) = br_fbg {
                rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: fy, right: w, bottom: h }, b);
            }
            if let Some(ref b) = br_fborder {
                rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: fy, right: w, bottom: fy + 1.0 }, b);
            }

            if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_ink) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let toggle_lbl: Vec<u16> = (if self.details_expanded { "▾  Hide details" } else { "▸  Show details" }).encode_utf16().collect();
                rt.DrawText(&toggle_lbl, fmt, &D2D_RECT_F { left: 16.0, top: fy + 4.0, right: 160.0, bottom: fy + 26.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
            if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_muted) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
                let hint: Vec<u16> = "Double-click a gadget to add it to your desktop.".encode_utf16().collect();
                rt.DrawText(&hint, fmt, &D2D_RECT_F { left: 180.0, top: fy + 4.0, right: w - 16.0, bottom: fy + 26.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }

            if self.details_expanded {
                if let Some(fidx) = self.selected_filtered_idx {
                    if let Some(&cidx) = self.filtered_indices.get(fidx) {
                        let sel = &self.catalog[cidx];
                        if let (Some(ref fmt), Some(ref br)) = (&fmt_bold, &br_ink) {
                            let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                            let n_u16: Vec<u16> = sel.name.encode_utf16().collect();
                            rt.DrawText(&n_u16, fmt, &D2D_RECT_F { left: 16.0, top: fy + 32.0, right: w - 190.0, bottom: fy + 52.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                        }
                        if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_muted) {
                            let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                            let meta: Vec<u16> = format!(
                                "{}  •  Native Rust Direct2D\n{}",
                                if sel.category == GadgetCategory::Classic { "Windows 7 Classic" } else { "Modern Desktop Utility" },
                                sel.description
                            )
                            .encode_utf16()
                            .collect();
                            rt.DrawText(&meta, fmt, &D2D_RECT_F { left: 16.0, top: fy + 54.0, right: w - 190.0, bottom: h - 6.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                        }
                    }
                }

                // Vista/Win7 "Add to Desktop" button + Auto-Start checkbox
                let add_r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: w - 144.0, top: fy + 34.0, right: w - 16.0, bottom: fy + 62.0 },
                    radiusX: 3.0,
                    radiusY: 3.0,
                };
                if let Some(ref b) = br_sel_bg { rt.FillRoundedRectangle(&add_r, b); }
                if let Some(ref b) = br_sel_bd { rt.DrawRoundedRectangle(&add_r, b, 1.2, None); }
                if let (Some(ref fmt), Some(ref br)) = (&fmt_ui, &br_ink) {
                    let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                    let ab: Vec<u16> = "Add to Desktop".encode_utf16().collect();
                    rt.DrawText(&ab, fmt, &add_r.rect, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);

                    let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
                    let chk_txt: Vec<u16> = format!(
                        "{}  Start with Windows",
                        if self.auto_start { "☑" } else { "☐" }
                    )
                    .encode_utf16()
                    .collect();
                    rt.DrawText(&chk_txt, fmt, &D2D_RECT_F { left: w - 190.0, top: fy + 70.0, right: w - 16.0, bottom: fy + 94.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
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
            st.canvas_hwnd = CreateWindowExW(
                Default::default(),
                w!("Win7SidebarGalleryCanvas"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                740,
                480,
                hwnd,
                None,
                hinst,
                Some(ptr as *const _),
            )
            .unwrap_or_default();

            let search = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                160,
                18,
                hwnd,
                HMENU(IDC_GAL_SEARCH as isize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(search, WM_SETFONT, WPARAM(st.font.0 as usize), LPARAM(1));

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
            if id == IDC_GAL_SEARCH && code == windows::Win32::UI::WindowsAndMessaging::EN_CHANGE {
                if let Ok(h) = GetDlgItem(hwnd, IDC_GAL_SEARCH) {
                    let len = GetWindowTextLengthW(h).max(0) as usize;
                    let mut buf = vec![0u16; len + 1];
                    let n = GetWindowTextW(h, &mut buf) as usize;
                    st.search = String::from_utf16_lossy(&buf[..n]);
                    st.page = 0;
                    st.rebuild_filter();
                    let _ = InvalidateRect(st.canvas_hwnd, None, false);
                }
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
                if !boxed.canvas_hwnd.0.is_null() {
                    SetWindowLongPtrW(boxed.canvas_hwnd, GWLP_USERDATA, 0);
                }
                let _ = DeleteObject(boxed.font);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn gallery_canvas_proc(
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
                st.render_canvas();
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
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let dpi = window_dpi(hwnd).max(96);
                let w = scale_px_to_dip(rc.right - rc.left, dpi);
                let h = scale_px_to_dip(rc.bottom - rc.top, dpi);
                let x = scale_px_to_dip((lparam.0 & 0xFFFF) as i16 as i32, dpi);
                let y = scale_px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as i32, dpi);
                let hov = st.hit_tile(x, y, w, h);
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
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                (*ptr).handle_canvas_click(x, y, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                (*ptr).handle_canvas_click(x, y, true);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GalleryState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let delta = ((wparam.0 >> 16) as i16) as f32;
                let tp = st.total_pages();
                if delta < 0.0 && st.page + 1 < tp {
                    st.page += 1;
                } else if delta > 0.0 && st.page > 0 {
                    st.page -= 1;
                }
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
