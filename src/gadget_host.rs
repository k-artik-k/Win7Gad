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

static GADGET_WND_CLASS: OnceLock<()> = OnceLock::new();
static FLYOUT_WND_CLASS: OnceLock<()> = OnceLock::new();

pub struct GadgetHost {
    pub cfg: GadgetInstanceConfig,
    pub gadget: Box<dyn Gadget>,
    pub hwnd: HWND,
    pub surface: LayeredSurface,
    pub dpi: u32,
    pub hovered: bool,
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
                scale_dip_to_px(cfg.width, 96),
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
        let px_w = scale_dip_to_px(cfg.width, dpi).max(20) as u32;
        let px_h = scale_dip_to_px(cfg.height, dpi).max(20) as u32;

        let effective_z = if cfg.docked {
            ZOrderMode::Normal
        } else {
            cfg.z_order
        };
        if !hwnd.0.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, z_to_isize(effective_z));
                apply_z_order(hwnd, effective_z, true);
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
            focused: false,
            dirty: true,
            next_tick_at: Instant::now(),
            dragging: false,
            drag_origin_cursor: POINT::default(),
            drag_origin_win: POINT::default(),
            drag_moved_dist: 0,
        }
    }

    pub fn update_z_order(&self, sidebar_always_on_top: bool) {
        if self.hwnd.0.is_null() {
            return;
        }
        let z = if self.cfg.docked {
            if sidebar_always_on_top {
                ZOrderMode::AlwaysOnTop
            } else {
                ZOrderMode::Normal
            }
        } else {
            self.cfg.z_order
        };
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, z_to_isize(z));
            apply_z_order(self.hwnd, z, false);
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
        let px_w = scale_dip_to_px(self.cfg.width, dpi).max(20) as u32;
        let px_h = scale_dip_to_px(self.cfg.height, dpi).max(20) as u32;
        self.surface.ensure_size(px_w, px_h, dpi);

        {
            let mut c = Canvas::begin(
                &mut self.surface,
                config.theme,
                self.cfg.width,
                self.cfg.height,
            );
            self.gadget.render(
                &mut c,
                snap,
                self.cfg.width,
                self.cfg.height,
                self.hovered,
                self.focused,
            );
            if self.hovered {
                draw_hover_chrome(&mut c, self.cfg.width, self.cfg.docked, self.gadget.supports_dock());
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
        let w = self.cfg.width;
        // Floating pill at top-right: Drag | Dock/Undock | Options | Close
        if pt_in_rect(x_dip, y_dip, w - 21.0, 4.0, 17.0, 17.0) {
            return Some(ChromeHit::Close);
        }
        if pt_in_rect(x_dip, y_dip, w - 39.0, 4.0, 17.0, 17.0) {
            return Some(ChromeHit::Options);
        }
        if self.gadget.supports_dock() && pt_in_rect(x_dip, y_dip, w - 57.0, 4.0, 17.0, 17.0) {
            return Some(ChromeHit::DockToggle);
        }
        if y_dip <= 23.0 && x_dip >= w - 76.0 && x_dip <= w - 58.0 {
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
        let (pw, ph) = self.surface.pixel_size();
        let (nx, ny) = snap_to_monitor_work_area(self.screen_x, self.screen_y, pw as i32, ph as i32);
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
    Options,
    DockToggle,
    Drag,
}

fn draw_hover_chrome(c: &mut Canvas, w: f32, docked: bool, supports_dock: bool) {
    let pill_w = if supports_dock { 74.0 } else { 56.0 };
    let px = (w - pill_w - 3.0).max(4.0);
    c.fill_rounded_rect(px, 3.0, pill_w, 19.0, 3.0, rgba(16, 24, 36, 0.84));
    c.draw_rounded_rect(px, 3.0, pill_w, 19.0, 3.0, rgba(255, 255, 255, 0.35), 0.9);

    // Drag grip, Dock/Undock, Options, Close using authentic extracted Win7 chrome assets
    c.draw_bitmap("chrome_drag", w - 74.0, 5.0, 14.0, 15.0, 0.95);
    if supports_dock {
        let dock_key = if docked { "chrome_undock" } else { "chrome_dock" };
        c.draw_bitmap(dock_key, w - 56.0, 5.0, 15.0, 15.0, 0.95);
    }
    c.draw_bitmap("chrome_options", w - 38.0, 5.0, 15.0, 15.0, 0.95);
    c.draw_bitmap("chrome_close", w - 20.0, 5.0, 15.0, 15.0, 0.95);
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
        let (gpx_w, _) = host.surface.pixel_size();

        // Position beside gadget cleanly based on the active monitor's midpoint
        let mon_mid_x = unsafe {
            let hmon = MonitorFromPoint(
                POINT {
                    x: host.screen_x + (gpx_w as i32) / 2,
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
        let candidate_x = if host.screen_x + (gpx_w as i32) / 2 > mon_mid_x {
            host.screen_x - fpx_w - 8
        } else {
            host.screen_x + (gpx_w as i32) + 8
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
