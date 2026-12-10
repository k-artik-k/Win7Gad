use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub monitor_rect: RECT,
    pub work_rect: RECT,
}

pub fn init_per_monitor_v2_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn window_dpi(hwnd: windows::Win32::Foundation::HWND) -> u32 {
    unsafe {
        let d = GetDpiForWindow(hwnd);
        if d == 0 {
            96
        } else {
            d
        }
    }
}

pub fn scale_dip_to_px(dip: f32, dpi: u32) -> i32 {
    ((dip * (dpi as f32)) / 96.0).round() as i32
}

pub fn scale_px_to_dip(px: i32, dpi: u32) -> f32 {
    (px as f32) * 96.0 / (dpi as f32)
}

unsafe extern "system" fn enum_mon_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let vec = &mut *(lparam.0 as *mut Vec<MonitorMetrics>);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        vec.push(MonitorMetrics {
            monitor_rect: info.rcMonitor,
            work_rect: info.rcWork,
        });
    }
    BOOL(1)
}

pub fn enumerate_monitors() -> Vec<MonitorMetrics> {
    let mut list: Vec<MonitorMetrics> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_mon_proc),
            LPARAM(&mut list as *mut Vec<MonitorMetrics> as isize),
        );
    }
    if list.is_empty() {
        list.push(MonitorMetrics {
            monitor_rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
        });
    }
    list
}

pub fn get_monitor_or_primary(index: usize) -> MonitorMetrics {
    let list = enumerate_monitors();
    list.get(index).copied().unwrap_or(list[0])
}
