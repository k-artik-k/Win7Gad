use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsWindow, SetWindowLongPtrW, SetWindowPos, GWLP_HWNDPARENT, HWND_BOTTOM,
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, WINDOWPOS,
};

use crate::config::{DockSide, ZOrderMode};
use crate::win32::dpi::{get_monitor_or_primary, scale_dip_to_px};

pub const SIDEBAR_WIDTH_DIP: f32 = 164.0;

pub fn find_progman_hwnd() -> Option<HWND> {
    unsafe {
        let hwnd = FindWindowW(w!("Progman"), None).ok()?;
        if !hwnd.0.is_null() && IsWindow(hwnd).as_bool() {
            Some(hwnd)
        } else {
            None
        }
    }
}

pub fn apply_z_order(hwnd: HWND, mode: ZOrderMode, show: bool) {
    unsafe {
        let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if show {
            flags |= SWP_SHOWWINDOW;
        }
        match mode {
            ZOrderMode::AlwaysOnTop => {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
            }
            ZOrderMode::Normal => {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
                let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
            }
            ZOrderMode::DesktopLayer => {
                if let Some(progman) = find_progman_hwnd() {
                    SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, progman.0 as isize);
                } else {
                    SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
                }
                let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags | SWP_NOZORDER);
                let _ = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            }
        }
    }
}

pub fn handle_windowposchanging(lparam: LPARAM, mode: ZOrderMode) {
    if mode != ZOrderMode::DesktopLayer || lparam.0 == 0 {
        return;
    }
    unsafe {
        let pos = &mut *(lparam.0 as *mut WINDOWPOS);
        if (pos.flags & SWP_NOZORDER).0 == 0 {
            pos.hwndInsertAfter = HWND_BOTTOM;
        }
    }
}

pub fn bring_to_front_temporarily(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn snap_to_monitor_work_area(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let rc = RECT {
            left: x,
            top: y,
            right: x + w.max(40),
            bottom: y + h.max(40),
        };
        let hmon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let bounds = info.rcWork;
            let min_x = bounds.left - 8;
            let min_y = bounds.top - 8;
            let max_x = (bounds.right - w + 8).max(min_x);
            let max_y = (bounds.bottom - h + 8).max(min_y);
            return (x.clamp(min_x, max_x), y.clamp(min_y, max_y));
        }
    }
    (x, y)
}

pub fn compute_sidebar_rect(side: DockSide, monitor_index: usize, dpi: u32) -> RECT {
    let mon = get_monitor_or_primary(monitor_index);
    let w = scale_dip_to_px(SIDEBAR_WIDTH_DIP, dpi);
    match side {
        DockSide::Left => RECT {
            left: mon.work_rect.left,
            top: mon.work_rect.top,
            right: mon.work_rect.left + w,
            bottom: mon.work_rect.bottom,
        },
        DockSide::Right => RECT {
            left: mon.work_rect.right - w,
            top: mon.work_rect.top,
            right: mon.work_rect.right,
            bottom: mon.work_rect.bottom,
        },
    }
}
