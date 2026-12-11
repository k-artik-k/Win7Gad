use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_LEFTALIGN,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
};

use crate::config::{GadgetInstanceConfig, ZOrderMode};

pub mod cmd {
    pub const ADD_GADGETS: u32 = 2001;
    pub const OPTIONS: u32 = 2004;
    pub const CLOSE_GADGET: u32 = 2005;
    pub const SIZE_TOGGLE: u32 = 2010;
    pub const OPACITY_20: u32 = 2020;
    pub const OPACITY_40: u32 = 2021;
    pub const OPACITY_60: u32 = 2022;
    pub const OPACITY_80: u32 = 2023;
    pub const OPACITY_100: u32 = 2024;
    pub const LAYER_TOPMOST: u32 = 2030;
    pub const LAYER_NORMAL: u32 = 2031;
    pub const LAYER_DESKTOP: u32 = 2032;
}

pub fn show_gadget_context_menu(
    owner_hwnd: HWND,
    inst: &GadgetInstanceConfig,
    resizable: bool,
    has_options: bool,
) -> Option<u32> {
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return None;
        };
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::ADD_GADGETS as usize, w!("Add gadgets..."));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

        if resizable {
            let _ = AppendMenuW(hmenu, MF_STRING, cmd::SIZE_TOGGLE as usize, w!("Change Size"));
        }

        let _ = AppendMenuW(
            hmenu,
            MF_STRING | if inst.z_order == ZOrderMode::AlwaysOnTop { MF_CHECKED } else { MF_UNCHECKED },
            cmd::LAYER_TOPMOST as usize,
            w!("Always on top"),
        );
        let _ = AppendMenuW(
            hmenu,
            MF_STRING | if inst.z_order == ZOrderMode::DesktopLayer { MF_CHECKED } else { MF_UNCHECKED },
            cmd::LAYER_DESKTOP as usize,
            w!("Desktop layer (Behind windows)"),
        );
        let _ = AppendMenuW(
            hmenu,
            MF_STRING | if inst.z_order == ZOrderMode::Normal { MF_CHECKED } else { MF_UNCHECKED },
            cmd::LAYER_NORMAL as usize,
            w!("Normal window layer"),
        );

        if let Ok(op_menu) = CreatePopupMenu() {
            let opts = [
                (cmd::OPACITY_20, 20u8, w!("20%")),
                (cmd::OPACITY_40, 40u8, w!("40%")),
                (cmd::OPACITY_60, 60u8, w!("60%")),
                (cmd::OPACITY_80, 80u8, w!("80%")),
                (cmd::OPACITY_100, 100u8, w!("100%")),
            ];
            for (id, pct, lbl) in opts {
                let chk = if (inst.opacity as i32 - pct as i32).abs() <= 10 {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                let _ = AppendMenuW(op_menu, MF_STRING | chk, id as usize, lbl);
            }
            let _ = AppendMenuW(hmenu, MF_POPUP, op_menu.0 as usize, w!("Opacity"));
        }

        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
        let opt_flags = if has_options { MF_STRING } else { MF_STRING | MF_GRAYED };
        let _ = AppendMenuW(hmenu, opt_flags, cmd::OPTIONS as usize, w!("Options..."));
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::CLOSE_GADGET as usize, w!("Close gadget"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(owner_hwnd);
        let res = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            owner_hwnd,
            None,
        );
        let _ = DestroyMenu(hmenu);
        if res.0 > 0 {
            Some(res.0 as u32)
        } else {
            None
        }
    }
}
