use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_LEFTALIGN,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
};

use crate::config::{AppConfig, DockSide, GadgetInstanceConfig, ZOrderMode};
use crate::theme::AppearanceTheme;

pub mod cmd {
    pub const ADD_GADGETS: u32 = 2001;
    pub const DOCK_TOGGLE: u32 = 2002;
    pub const OPTIONS: u32 = 2004;
    pub const CLOSE_GADGET: u32 = 2005;
    pub const SIZE_NORMAL: u32 = 2010;
    pub const SIZE_LARGE: u32 = 2011;
    pub const OPACITY_20: u32 = 2020;
    pub const OPACITY_40: u32 = 2021;
    pub const OPACITY_60: u32 = 2022;
    pub const OPACITY_80: u32 = 2023;
    pub const OPACITY_100: u32 = 2024;
    pub const LAYER_TOPMOST: u32 = 2030;
    pub const LAYER_NORMAL: u32 = 2031;
    pub const LAYER_DESKTOP: u32 = 2032;
    pub const MOVE_UP: u32 = 2040;
    pub const MOVE_DOWN: u32 = 2041;
    pub const SHOW_SIDEBAR: u32 = 2050;
    pub const SIDE_LEFT: u32 = 2051;
    pub const SIDE_RIGHT: u32 = 2052;
    pub const THEME_DARK: u32 = 2053;
    pub const THEME_LIGHT: u32 = 2054;
    pub const SIDEBAR_TOPMOST: u32 = 2055;
    pub const AUTOSTART: u32 = 2056;
    pub const EXIT: u32 = 2059;
}

pub fn show_gadget_context_menu(
    owner_hwnd: HWND,
    inst: &GadgetInstanceConfig,
    supports_dock: bool,
    resizable: bool,
    has_options: bool,
) -> Option<u32> {
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return None;
        };
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::ADD_GADGETS as usize, w!("Add gadgets..."));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

        if supports_dock {
            let label = if inst.docked {
                w!("Detach from Sidebar")
            } else {
                w!("Attach to Sidebar")
            };
            let _ = AppendMenuW(hmenu, MF_STRING, cmd::DOCK_TOGGLE as usize, label);
        }

        if inst.docked {
            let _ = AppendMenuW(hmenu, MF_STRING, cmd::MOVE_UP as usize, w!("Move Up in Sidebar"));
            let _ = AppendMenuW(hmenu, MF_STRING, cmd::MOVE_DOWN as usize, w!("Move Down in Sidebar"));
        }

        if resizable {
            if let Ok(sz_menu) = CreatePopupMenu() {
                let is_large = inst.width > 160.0 || inst.height > 170.0;
                let _ = AppendMenuW(
                    sz_menu,
                    MF_STRING | if !is_large { MF_CHECKED } else { MF_UNCHECKED },
                    cmd::SIZE_NORMAL as usize,
                    w!("Normal Size"),
                );
                let _ = AppendMenuW(
                    sz_menu,
                    MF_STRING | if is_large { MF_CHECKED } else { MF_UNCHECKED },
                    cmd::SIZE_LARGE as usize,
                    w!("Expanded Size"),
                );
                let _ = AppendMenuW(hmenu, MF_POPUP, sz_menu.0 as usize, w!("Size"));
            }
        }

        if !inst.docked {
            if let Ok(layer_menu) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    layer_menu,
                    MF_STRING | if inst.z_order == ZOrderMode::AlwaysOnTop { MF_CHECKED } else { MF_UNCHECKED },
                    cmd::LAYER_TOPMOST as usize,
                    w!("Always on Top"),
                );
                let _ = AppendMenuW(
                    layer_menu,
                    MF_STRING | if inst.z_order == ZOrderMode::Normal { MF_CHECKED } else { MF_UNCHECKED },
                    cmd::LAYER_NORMAL as usize,
                    w!("Normal Window Layer"),
                );
                let _ = AppendMenuW(
                    layer_menu,
                    MF_STRING | if inst.z_order == ZOrderMode::DesktopLayer { MF_CHECKED } else { MF_UNCHECKED },
                    cmd::LAYER_DESKTOP as usize,
                    w!("Desktop Layer (Behind Windows)"),
                );
                let _ = AppendMenuW(hmenu, MF_POPUP, layer_menu.0 as usize, w!("Window Layer"));
            }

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

pub fn show_sidebar_context_menu(owner_hwnd: HWND, config: &AppConfig) -> Option<u32> {
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return None;
        };
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::ADD_GADGETS as usize, w!("Add gadgets..."));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

        if let Ok(side_sub) = CreatePopupMenu() {
            let _ = AppendMenuW(
                side_sub,
                MF_STRING | if config.dock_side == DockSide::Left { MF_CHECKED } else { MF_UNCHECKED },
                cmd::SIDE_LEFT as usize,
                w!("Left Side of Screen"),
            );
            let _ = AppendMenuW(
                side_sub,
                MF_STRING | if config.dock_side == DockSide::Right { MF_CHECKED } else { MF_UNCHECKED },
                cmd::SIDE_RIGHT as usize,
                w!("Right Side of Screen"),
            );
            let _ = AppendMenuW(hmenu, MF_POPUP, side_sub.0 as usize, w!("Dock Sidebar On"));
        }

        if let Ok(theme_sub) = CreatePopupMenu() {
            let _ = AppendMenuW(
                theme_sub,
                MF_STRING | if config.theme == AppearanceTheme::Dark { MF_CHECKED } else { MF_UNCHECKED },
                cmd::THEME_DARK as usize,
                w!("Aero Dark Glass"),
            );
            let _ = AppendMenuW(
                theme_sub,
                MF_STRING | if config.theme == AppearanceTheme::Light { MF_CHECKED } else { MF_UNCHECKED },
                cmd::THEME_LIGHT as usize,
                w!("Aero Light Frosted"),
            );
            let _ = AppendMenuW(hmenu, MF_POPUP, theme_sub.0 as usize, w!("Appearance"));
        }

        let _ = AppendMenuW(
            hmenu,
            MF_STRING | if config.sidebar_always_on_top { MF_CHECKED } else { MF_UNCHECKED },
            cmd::SIDEBAR_TOPMOST as usize,
            w!("Sidebar is always on top of other windows"),
        );
        let _ = AppendMenuW(
            hmenu,
            MF_STRING | if config.auto_start { MF_CHECKED } else { MF_UNCHECKED },
            cmd::AUTOSTART as usize,
            w!("Start Sidebar when Windows starts"),
        );
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::SHOW_SIDEBAR as usize, w!("Hide Sidebar"));
        let _ = AppendMenuW(hmenu, MF_STRING, cmd::EXIT as usize, w!("Exit Sidebar"));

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
