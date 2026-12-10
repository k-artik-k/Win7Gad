use std::sync::OnceLock;

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW, RegisterClassW,
    SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_ARROW, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
    WM_WINDOWPOSCHANGING, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::config::{AppConfig, DockSide, ZOrderMode};
use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::theme::rgba;
use crate::win32::desktop_layer::{
    apply_z_order, compute_sidebar_rect, handle_windowposchanging, SIDEBAR_WIDTH_DIP,
};
use crate::win32::dpi::{scale_dip_to_px, scale_px_to_dip, window_dpi};
use crate::win32::layered_window::LayeredSurface;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarEvent {
    OpenGallery,
    PrevPage,
    NextPage,
    ToggleTheme,
    ToggleSide,
    ScrollPage(i32),
    ContextMenu,
}

static SIDEBAR_CLASS: OnceLock<()> = OnceLock::new();

pub struct SidebarWindow {
    pub hwnd: HWND,
    pub surface: LayeredSurface,
    pub rect: RECT,
    pub dpi: u32,
    pub z_mode: ZOrderMode,
    hover_pt: Option<(f32, f32)>,
}

impl SidebarWindow {
    pub fn create(config: &AppConfig) -> Self {
        SIDEBAR_CLASS.get_or_init(|| unsafe {
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(sidebar_wnd_proc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("Win7SidebarRailWnd"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        });

        let init_rect = compute_sidebar_rect(config.dock_side, config.monitor_index, 96);
        let z_mode = if config.sidebar_always_on_top {
            ZOrderMode::AlwaysOnTop
        } else {
            ZOrderMode::Normal
        };
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                w!("Win7SidebarRailWnd"),
                w!("Windows Sidebar"),
                WS_POPUP,
                init_rect.left,
                init_rect.top,
                init_rect.right - init_rect.left,
                init_rect.bottom - init_rect.top,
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
        let rect = compute_sidebar_rect(config.dock_side, config.monitor_index, dpi);
        let px_w = (rect.right - rect.left).max(scale_dip_to_px(SIDEBAR_WIDTH_DIP, dpi)) as u32;
        let px_h = (rect.bottom - rect.top).max(200) as u32;

        let mut s = Self {
            hwnd,
            surface: LayeredSurface::new(px_w, px_h, dpi),
            rect,
            dpi,
            z_mode,
            hover_pt: None,
        };
        if !hwnd.0.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, z_mode as isize);
            }
            s.sync_geometry(config);
        }
        s
    }

    pub fn sync_geometry(&mut self, config: &AppConfig) {
        if self.hwnd.0.is_null() {
            return;
        }
        self.dpi = window_dpi(self.hwnd).max(96);
        self.rect = compute_sidebar_rect(config.dock_side, config.monitor_index, self.dpi);
        self.z_mode = if config.sidebar_always_on_top {
            ZOrderMode::AlwaysOnTop
        } else {
            ZOrderMode::Normal
        };
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, self.z_mode as isize);
        }
        let px_w = (self.rect.right - self.rect.left).max(1) as u32;
        let px_h = (self.rect.bottom - self.rect.top).max(1) as u32;
        self.surface.ensure_size(px_w, px_h, self.dpi);

        unsafe {
            if config.sidebar_visible {
                apply_z_order(self.hwnd, self.z_mode, false);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn render(&mut self, config: &AppConfig, total_pages: usize) {
        let (pw, ph) = self.surface.pixel_size();
        let w_dip = scale_px_to_dip(pw as i32, self.dpi);
        let h_dip = scale_px_to_dip(ph as i32, self.dpi);
        let hover = self.hover_pt;

        {
            let mut c = Canvas::begin(&mut self.surface, config.theme, w_dip, h_dip);
            draw_sidebar_surface(&mut c, config, total_pages, hover);
            c.end();
        }
        if !self.hwnd.0.is_null() && config.sidebar_visible {
            self.surface
                .commit_to_window(self.hwnd, self.rect.left, self.rect.top, 98);
        }
    }

    pub fn render_offline(
        surface: &mut LayeredSurface,
        config: &AppConfig,
        total_pages: usize,
    ) {
        let (pw, ph) = surface.pixel_size();
        let w_dip = scale_px_to_dip(pw as i32, surface.dpi());
        let h_dip = scale_px_to_dip(ph as i32, surface.dpi());
        let mut c = Canvas::begin(surface, config.theme, w_dip, h_dip);
        draw_sidebar_surface(&mut c, config, total_pages, None);
        c.end();
    }

    pub fn set_hover_px(&mut self, px_x: i32, px_y: i32) {
        self.hover_pt = Some((
            scale_px_to_dip(px_x, self.dpi),
            scale_px_to_dip(px_y, self.dpi),
        ));
    }

    pub fn clear_hover(&mut self) {
        self.hover_pt = None;
    }

    pub fn hit_test_px(&self, px_x: i32, px_y: i32) -> Option<SidebarEvent> {
        let x = scale_px_to_dip(px_x, self.dpi);
        let y = scale_px_to_dip(px_y, self.dpi);
        if pt_in_rect(x, y, 8.0, 6.0, 26.0, 22.0) {
            return Some(SidebarEvent::OpenGallery);
        }
        if pt_in_rect(x, y, 37.0, 6.0, 24.0, 22.0) {
            return Some(SidebarEvent::PrevPage);
        }
        if pt_in_rect(x, y, 84.0, 6.0, 24.0, 22.0) {
            return Some(SidebarEvent::NextPage);
        }
        if pt_in_rect(x, y, 111.0, 6.0, 22.0, 22.0) {
            return Some(SidebarEvent::ToggleTheme);
        }
        if pt_in_rect(x, y, 135.0, 6.0, 22.0, 22.0) {
            return Some(SidebarEvent::ToggleSide);
        }
        None
    }

    pub fn contains_screen_pt(&self, pt: POINT) -> bool {
        pt.x >= self.rect.left
            && pt.x <= self.rect.right
            && pt.y >= self.rect.top
            && pt.y <= self.rect.bottom
    }
}

fn draw_sidebar_surface(
    c: &mut Canvas,
    config: &AppConfig,
    total_pages: usize,
    hover: Option<(f32, f32)>,
) {
    let w = c.w;
    let h = c.h;

    let (top, bot) = if c.is_dark() {
        (rgba(16, 24, 36, 0.72), rgba(10, 16, 26, 0.80))
    } else {
        (rgba(224, 238, 252, 0.72), rgba(190, 212, 236, 0.78))
    };
    c.fill_gradient_v(0.0, 0.0, w, h, 0.0, top, bot);

    // Soft vertical specular reflection across left 35% (authentic Win7 Sidebar sheen)
    c.fill_gradient_v(
        0.0,
        0.0,
        w * 0.36,
        h,
        0.0,
        rgba(255, 255, 255, if c.is_dark() { 0.08 } else { 0.24 }),
        rgba(255, 255, 255, 0.02),
    );

    // Crisp outer rim & inner highlight along inner dock edge
    let edge_x = if config.dock_side == DockSide::Right {
        0.5
    } else {
        w - 1.5
    };
    let inner_x = if config.dock_side == DockSide::Right {
        1.5
    } else {
        w - 2.5
    };
    c.draw_line(edge_x, 0.0, edge_x, h, c.pal.border_outer, 1.0);
    c.draw_line(inner_x, 0.0, inner_x, h, c.pal.border_inner, 1.0);

    // Header command bar
    c.fill_rect(2.0, 0.0, w - 4.0, 34.0, rgba(255, 255, 255, if c.is_dark() { 0.05 } else { 0.18 }));
    c.draw_line(6.0, 34.0, w - 6.0, 34.0, c.pal.divider, 1.0);

    let h_test = |x: f32, y: f32, bw: f32, bh: f32| -> bool {
        hover.map(|(hx, hy)| pt_in_rect(hx, hy, x, y, bw, bh)).unwrap_or(false)
    };

    c.draw_aero_button(8.0, 6.0, 26.0, 22.0, "+", h_test(8.0, 6.0, 26.0, 22.0), true);
    c.draw_aero_button(37.0, 6.0, 22.0, 22.0, "◀", h_test(37.0, 6.0, 22.0, 22.0), false);
    let page_txt = format!("{}/{}", config.sidebar_page + 1, total_pages.max(1));
    c.draw_text(
        &page_txt,
        59.0,
        6.0,
        25.0,
        22.0,
        10.0,
        FontWeight::SemiBold,
        Align::Center,
        c.pal.text_primary,
        c.is_dark(),
    );
    c.draw_aero_button(84.0, 6.0, 22.0, 22.0, "▶", h_test(84.0, 6.0, 22.0, 22.0), false);

    let th_lbl = if c.is_dark() { "◐" } else { "☀" };
    c.draw_aero_button(111.0, 6.0, 22.0, 22.0, th_lbl, h_test(111.0, 6.0, 22.0, 22.0), false);
    let sd_lbl = if config.dock_side == DockSide::Right {
        "⇥"
    } else {
        "⇤"
    };
    c.draw_aero_button(135.0, 6.0, 22.0, 22.0, sd_lbl, h_test(135.0, 6.0, 22.0, 22.0), false);
}

// Sidebar callback channel via thread-local event queue processed cleanly by App loop
thread_local! {
    static SIDEBAR_EVENTS: std::cell::RefCell<std::collections::VecDeque<SidebarEvent>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

pub fn drain_sidebar_events() -> Vec<SidebarEvent> {
    SIDEBAR_EVENTS.with(|c| c.borrow_mut().drain(..).collect())
}

fn push_sidebar_event(ev: SidebarEvent) {
    SIDEBAR_EVENTS.with(|c| c.borrow_mut().push_back(ev));
}

unsafe extern "system" fn sidebar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            let raw_z = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            let mode = match raw_z {
                1 => ZOrderMode::AlwaysOnTop,
                2 => ZOrderMode::DesktopLayer,
                _ => ZOrderMode::Normal,
            };
            handle_windowposchanging(lparam, mode);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::on_sidebar_mouse_down(x, y);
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
            crate::app::on_sidebar_mouse_move(x, y);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            crate::app::on_sidebar_mouse_leave();
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            push_sidebar_event(SidebarEvent::ScrollPage(delta));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            push_sidebar_event(SidebarEvent::ContextMenu);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            crate::app::on_dpi_or_display_changed();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
