use std::ffi::c_void;
use windows::core::s;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32, // ABGR
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

type SetWindowCompositionAttribFn =
    unsafe extern "system" fn(HWND, *const WindowCompositionAttribData) -> BOOL;

/// Enables Aero-like translucent Acrylic/BlurBehind on Windows 10 & Windows 11.
/// Note: works best on non-WS_EX_LAYERED or WS_EX_NOREDIRECTIONBITMAP windows and
/// fails silently if Desktop Window Manager composition is unavailable.
pub fn apply_sidebar_glass_blur(hwnd: HWND, dark_mode: bool, enable: bool) {
    unsafe {
        if let Ok(user32) = GetModuleHandleA(s!("user32.dll")) {
            if let Some(proc) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) {
                let func: SetWindowCompositionAttribFn = std::mem::transmute(proc);
                let mut policy = if enable {
                    AccentPolicy {
                        accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
                        accent_flags: 2,
                        gradient_color: if dark_mode { 0xA818120C } else { 0xB8EBF4FC },
                        animation_id: 0,
                    }
                } else {
                    AccentPolicy {
                        accent_state: ACCENT_DISABLED,
                        accent_flags: 0,
                        gradient_color: 0,
                        animation_id: 0,
                    }
                };
                let data = WindowCompositionAttribData {
                    attrib: WCA_ACCENT_POLICY,
                    pv_data: &mut policy as *mut _ as *mut c_void,
                    cb_data: std::mem::size_of::<AccentPolicy>(),
                };
                let res = func(hwnd, &data);
                if !res.as_bool() && enable {
                    let mut fallback = AccentPolicy {
                        accent_state: ACCENT_ENABLE_BLURBEHIND,
                        accent_flags: policy.accent_flags,
                        gradient_color: policy.gradient_color,
                        animation_id: 0,
                    };
                    let data2 = WindowCompositionAttribData {
                        attrib: WCA_ACCENT_POLICY,
                        pv_data: &mut fallback as *mut _ as *mut c_void,
                        cb_data: std::mem::size_of::<AccentPolicy>(),
                    };
                    let _ = func(hwnd, &data2);
                }
            }
        }
    }
}

pub fn extend_glass_margins(hwnd: HWND) {
    unsafe {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let corner: u32 = 1; // DWMWCP_DONOTROUND - crisp Vista/7 style corners
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}
