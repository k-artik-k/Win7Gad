use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowLongPtrW, LoadCursorW,
    RegisterClassW, SetWindowLongPtrW, ShowWindow, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, IDC_ARROW, SW_HIDE, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CAPTURECHANGED,
    WM_CHAR, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONUP, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::config::{AppConfig, GadgetInstanceConfig, ZOrderMode};
use crate::gadgets::canvas::{pt_in_rect, Canvas};
use crate::gadgets::{create_gadget, Gadget, MouseBtn};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::desktop_layer::{
    apply_z_order, handle_windowposchanging, snap_to_monitor_work_area,
};
use crate::win32::dpi::{scale_dip_to_px, window_dpi};
use crate::win32::layered_window::LayeredSurface;

/// Transparent right-hand gutter on each gadget HWND reserved exclusively for the floating Win7 hover toolbar
pub const CHROME_GUTTER_DIP: f32 = 26.0;

static GADGET_WND_CLASS: OnceLock<()> = OnceLock::new();
static FLYOUT_WND_CLASS: OnceLock<()> = OnceLock::new();

pub struct GadgetHost {
    pub cfg: GadgetInstanceConfig,
    pub gadget: Box<dyn Gadget>,
    pub hwnd: HWND,
    pub surface: LayeredSurface,
    pub dpi: u32,
    pub hovered: bool,
    pub hover_btn: Option<ChromeHit>,
    pub focused: bool,
    pub dirty: bool,
    pub next_tick_at: Instant,
    pub screen_x: i32,
    pub screen_y: i32,
    pub dragging: bool,
    pub drag_origin_cursor: POINT,
    pub drag_origin_win: POINT,
    pub drag_moved_dist: i32,
}

impl GadgetHost {
    pub fn create(cfg: GadgetInstanceConfig) -> Self {
        GADGET_WND_CLASS.get_or_init(|| unsafe {
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(gadget_wnd_proc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("Win7SidebarGadgetWnd"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        });

        let gadget = create_gadget(&cfg.gadget_id, &cfg.settings);
        let (def_w, def_h) = gadget.default_size();
        let mut cfg = cfg;
        if cfg.width < 60.0 {
            cfg.width = def_w;
        }
        if cfg.height < 50.0 {
            cfg.height = def_h;
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                w!("Win7SidebarGadgetWnd"),
                w!("Win7 Gadget"),
                WS_POPUP,
                cfg.x,
                cfg.y,
                scale_dip_to_px(cfg.width + CHROME_GUTTER_DIP, 96),
                scale_dip_to_px(cfg.height, 96),
                None,
                None,
                GetModuleHandleW(None).unwrap_or_default(),
                None,
            )
            .unwrap_or_default()
        };

        let dpi = if !hwnd.0.is_null() {
            window_dpi(hwnd).max(96)
        } else {
            96
        };
        let px_w = scale_dip_to_px(cfg.width + CHROME_GUTTER_DIP, dpi).max(20) as u32;
        let px_h = scale_dip_to_px(cfg.height, dpi).max(20) as u32;

        if !hwnd.0.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, z_to_isize(cfg.z_order));
                apply_z_order(hwnd, cfg.z_order, true);
            }
        }

        Self {
            screen_x: cfg.x,
            screen_y: cfg.y,
            cfg,
            gadget,
            hwnd,
            surface: LayeredSurface::new(px_w, px_h, dpi),
            dpi,
            hovered: false,
            hover_btn: None,
            focused: false,
            dirty: true,
            next_tick_at: Instant::now(),
            dragging: false,
            drag_origin_cursor: POINT::default(),
            drag_origin_win: POINT::default(),
            drag_moved_dist: 0,
        }
    }

    pub fn update_z_order(&self, _sidebar_always_on_top: bool) {
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, z_to_isize(self.cfg.z_order));
            apply_z_order(self.hwnd, self.cfg.z_order, false);
        }
    }

    pub fn set_visible(&self, visible: bool, sidebar_always_on_top: bool) {
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            if visible {
                self.update_z_order(sidebar_always_on_top);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn render(&mut self, config: &AppConfig, snap: &ServiceSnapshot) {
        let dpi = if !self.hwnd.0.is_null() {
            window_dpi(self.hwnd).max(96)
        } else {
            96
        };
        self.dpi = dpi;
        let total_w = self.cfg.width + CHROME_GUTTER_DIP;
        let px_w = scale_dip_to_px(total_w, dpi).max(20) as u32;
        let px_h = scale_dip_to_px(self.cfg.height, dpi).max(20) as u32;
        self.surface.ensure_size(px_w, px_h, dpi);

        {
            let mut c = Canvas::begin(&mut self.surface, config.theme, total_w, self.cfg.height);
            self.gadget.render(
                &mut c,
                snap,
                self.cfg.width,
                self.cfg.height,
                self.hovered,
                self.focused,
            );
            if self.hovered {
                let is_alt_size = self
                    .gadget
                    .expanded_size()
                    .map(|(ew, _)| (self.cfg.width - ew).abs() < 4.0)
                    .unwrap_or(false);
                let alt_is_smaller = self
                    .gadget
                    .expanded_size()
                    .map(|(ew, _)| ew < self.cfg.width)
                    .unwrap_or(false);
                let use_smaller_icon = is_alt_size || alt_is_smaller;
                draw_win7_vertical_chrome(
                    &mut c,
                    self.cfg.width,
                    self.gadget.resizable(),
                    !self.gadget.settings_schema().is_empty(),
                    use_smaller_icon,
                    self.hover_btn,
                );
            }
            c.end();
        }

        if !self.hwnd.0.is_null() {
            self.surface
                .commit_to_window(self.hwnd, self.screen_x, self.screen_y, self.cfg.opacity);
        }
        self.dirty = false;
    }

    pub fn render_offline(
        gadget_id: &str,
        theme: crate::theme::AppearanceTheme,
        snap: &ServiceSnapshot,
        dpi: u32,
        out_path: &std::path::Path,
    ) -> Result<(u32, u32), String> {
        let g = create_gadget(gadget_id, &HashMap::new());
        let (w, h) = g.default_size();
        let px_w = scale_dip_to_px(w, dpi).max(20) as u32;
        let px_h = scale_dip_to_px(h, dpi).max(20) as u32;
        let mut surface = LayeredSurface::new(px_w, px_h, dpi);
        {
            let mut c = Canvas::begin(&mut surface, theme, w, h);
            g.render(&mut c, snap, w, h, false, false);
            c.end();
        }
        surface.save_png(out_path)?;
        Ok((px_w, px_h))
    }

    pub fn chrome_hit(&self, x_dip: f32, y_dip: f32) -> Option<ChromeHit> {
        if !self.hovered {
            return None;
        }
        let bx = self.cfg.width + 2.0;
        if x_dip < bx - 1.0 || x_dip > bx + 23.0 {
            return None;
        }
        let mut by = 4.0;
        if pt_in_rect(x_dip, y_dip, bx, by, 22.0, 21.0) {
            return Some(ChromeHit::Close);
        }
        by += 22.0;
        if self.gadget.resizable() {
            if pt_in_rect(x_dip, y_dip, bx, by, 22.0, 21.0) {
                return Some(ChromeHit::SizeToggle);
            }
            by += 22.0;
        }
        if !self.gadget.settings_schema().is_empty() {
            if pt_in_rect(x_dip, y_dip, bx, by, 22.0, 21.0) {
                return Some(ChromeHit::Options);
            }
            by += 22.0;
        }
        if pt_in_rect(x_dip, y_dip, bx, by, 22.0, 21.0) {
            return Some(ChromeHit::Drag);
        }
        None
    }

    pub fn sync_exported_settings(&mut self) {
        let exp = self.gadget.export_settings();
        if !exp.is_empty() {
            for (k, v) in exp {
                self.cfg.settings.insert(k, v);
            }
        }
    }

    pub fn schedule_next_tick(&mut self) {
        let ms = self.gadget.tick_interval_ms().max(80) as u64;
        self.next_tick_at = Instant::now() + Duration::from_millis(ms);
    }

    pub fn clamp_screen_pos(&mut self) {
        let gw_px = scale_dip_to_px(self.cfg.width, self.dpi);
        let gh_px = scale_dip_to_px(self.cfg.height, self.dpi);
        let (nx, ny) = snap_to_monitor_work_area(self.screen_x, self.screen_y, gw_px, gh_px);
        self.screen_x = nx;
        self.screen_y = ny;
        self.cfg.x = nx;
        self.cfg.y = ny;
    }
}

impl Drop for GadgetHost {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeHit {
    Close,
    SizeToggle,
    Options,
    Drag,
}

fn draw_win7_vertical_chrome(
    c: &mut Canvas,
    gadget_w: f32,
    resizable: bool,
    has_options: bool,
    use_smaller_icon: bool,
    hover_btn: Option<ChromeHit>,
) {
    let bx = gadget_w + 2.0;
    let mut btn_count = 2; // Close + Drag always present
    if resizable {
        btn_count += 1;
    }
    if has_options {
        btn_count += 1;
    }
    let bar_h = 6.0 + (btn_count as f32) * 22.0;

    // Exact Windows 7 hover bar dark translucent glass pill to right of gadget
    c.fill_gradient_v(
        bx,
        2.0,
        22.0,
        bar_h,
        4.0,
        rgba(45, 52, 64, 0.88),
        rgba(18, 22, 28, 0.92),
    );
    c.draw_rounded_rect(bx, 2.0, 22.0, bar_h, 4.0, rgba(255, 255, 255, 0.30), 1.0);

    let mut y = 4.0;
    let sy_close = if hover_btn == Some(ChromeHit::Close) {
        21.0
    } else {
        0.0
    };
    c.draw_bitmap_src("chrome_close", 0.0, sy_close, 21.0, 21.0, bx + 0.5, y, 21.0, 21.0, 1.0);
    y += 22.0;

    if resizable {
        let key = if use_smaller_icon {
            "chrome_size_small"
        } else {
            "chrome_size_large"
        };
        let sy_sz = if hover_btn == Some(ChromeHit::SizeToggle) {
            21.0
        } else {
            0.0
        };
        c.draw_bitmap_src(key, 0.0, sy_sz, 21.0, 21.0, bx + 0.5, y, 21.0, 21.0, 1.0);
        y += 22.0;
    }

    if has_options {
        let sy_opt = if hover_btn == Some(ChromeHit::Options) {
            21.0
        } else {
            0.0
        };
        c.draw_bitmap_src("chrome_options", 0.0, sy_opt, 21.0, 21.0, bx + 0.5, y, 21.0, 21.0, 1.0);
        y += 22.0;
    }

    c.draw_bitmap(
        "chrome_drag",
        bx + 0.5,
        y,
        21.0,
        21.0,
        if hover_btn == Some(ChromeHit::Drag) {
            1.0
        } else {
            0.86
        },
    );
}

// ============================================================================
// Flyout Popup Host (Aero Detail Flyout next to active gadget)
// ============================================================================

pub struct FlyoutHost {
    pub hwnd: HWND,
    pub surface: LayeredSurface,
    pub owner_instance_id: Option<String>,
    pub screen_x: i32,
    pub screen_y: i32,
    pub width_dip: f32,
    pub height_dip: f32,
    pub dpi: u32,
}

impl FlyoutHost {
    pub fn new() -> Self {
        FLYOUT_WND_CLASS.get_or_init(|| unsafe {
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(flyout_wnd_proc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("Win7SidebarFlyoutWnd"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        });

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                w!("Win7SidebarFlyoutWnd"),
                w!("Gadget Details"),
                WS_POPUP,
                0,
                0,
                250,
                210,
                None,
                None,
                GetModuleHandleW(None).unwrap_or_default(),
                None,
            )
            .unwrap_or_default()
        };

        Self {
            hwnd,
            surface: LayeredSurface::new(250, 210, 96),
            owner_instance_id: None,
            screen_x: 0,
            screen_y: 0,
            width_dip: 250.0,
            height_dip: 210.0,
            dpi: 96,
        }
    }

    pub fn open_for(&mut self, host: &GadgetHost, config: &AppConfig, snap: &ServiceSnapshot) {
        if self.hwnd.0.is_null() {
            return;
        }
        let (fw, fh) = host.gadget.flyout_size();
        self.width_dip = fw;
        self.height_dip = fh;
        self.dpi = host.dpi;
        let fpx_w = scale_dip_to_px(fw, self.dpi);
        let fpx_h = scale_dip_to_px(fh, self.dpi);
        let gpx_w = scale_dip_to_px(host.cfg.width, self.dpi);

        let mon_mid_x = unsafe {
            let hmon = MonitorFromPoint(
                POINT {
                    x: host.screen_x + gpx_w / 2,
                    y: host.screen_y,
                },
                MONITOR_DEFAULTTONEAREST,
            );
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                (info.rcWork.left + info.rcWork.right) / 2
            } else {
                960
            }
        };
        let candidate_x = if host.screen_x + gpx_w / 2 > mon_mid_x {
            host.screen_x - fpx_w - 8
        } else {
            host.screen_x + gpx_w + 8
        };
        let (sx, sy) = snap_to_monitor_work_area(candidate_x, host.screen_y, fpx_w, fpx_h);
        self.screen_x = sx;
        self.screen_y = sy;
        self.owner_instance_id = Some(host.cfg.instance_id.clone());

        self.render(host, config, snap);
        unsafe {
            let _ = ShowWindow(self.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOW);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
        }
    }

    pub fn render(&mut self, host: &GadgetHost, config: &AppConfig, snap: &ServiceSnapshot) {
        let px_w = scale_dip_to_px(self.width_dip, self.dpi).max(40) as u32;
        let px_h = scale_dip_to_px(self.height_dip, self.dpi).max(40) as u32;
        self.surface.ensure_size(px_w, px_h, self.dpi);
        {
            let mut c = Canvas::begin(&mut self.surface, config.theme, self.width_dip, self.height_dip);
            host.gadget
                .render_flyout(&mut c, snap, self.width_dip, self.height_dip);
            c.end();
        }
        if !self.hwnd.0.is_null() {
            self.surface
                .commit_to_window(self.hwnd, self.screen_x, self.screen_y, 99);
        }
    }

    pub fn close(&mut self) {
        self.owner_instance_id = None;
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for FlyoutHost {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn z_to_isize(z: ZOrderMode) -> isize {
    match z {
        ZOrderMode::Normal => 0,
        ZOrderMode::AlwaysOnTop => 1,
        ZOrderMode::DesktopLayer => 2,
    }
}

unsafe extern "system" fn gadget_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            let mode = match GetWindowLongPtrW(hwnd, GWLP_USERDATA) {
                1 => ZOrderMode::AlwaysOnTop,
                2 => ZOrderMode::DesktopLayer,
                _ => ZOrderMode::Normal,
            };
            handle_windowposchanging(lparam, mode);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::on_gadget_mouse_move(hwnd, x, y);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            crate::app::on_gadget_mouse_leave(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = SetCapture(hwnd);
            let _ = SetFocus(hwnd);
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::on_gadget_mouse_down(hwnd, MouseBtn::Left, x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            crate::app::on_gadget_mouse_up(hwnd);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            crate::app::on_gadget_mouse_up(hwnd);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::on_gadget_mouse_down(hwnd, MouseBtn::Right, x, y);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            crate::app::on_gadget_mouse_wheel(hwnd, delta, pt);
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                crate::app::on_gadget_char(hwnd, ch);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            crate::app::on_gadget_key_down(hwnd, wparam.0 as u32);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            crate::app::on_dpi_or_display_changed();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                crate::app::on_flyout_deactivate();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::on_flyout_click(x, y);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
