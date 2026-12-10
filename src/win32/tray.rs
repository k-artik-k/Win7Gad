use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
    GetCursorPos, LookupIconIdFromDirectoryEx, SetForegroundWindow, TrackPopupMenu, HICON,
    LR_DEFAULTCOLOR, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP,
};

use crate::assets::raw_tray_ico_bytes;
use crate::config::{AppConfig, DockSide};
use crate::theme::AppearanceTheme;

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 101;

pub const ID_TRAY_SHOW_SIDEBAR: usize = 3001;
pub const ID_TRAY_DOCK_LEFT: usize = 3002;
pub const ID_TRAY_DOCK_RIGHT: usize = 3003;
pub const ID_TRAY_GALLERY: usize = 3004;
pub const ID_TRAY_THEME_DARK: usize = 3005;
pub const ID_TRAY_THEME_LIGHT: usize = 3006;
pub const ID_TRAY_TOPMOST: usize = 3007;
pub const ID_TRAY_DESKTOP_LAYER_ALL: usize = 3008;
pub const ID_TRAY_AUTOSTART: usize = 3009;
pub const ID_TRAY_BRING_FRONT: usize = 3010;
pub const ID_TRAY_EXIT: usize = 3099;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    id: u32,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Option<Self> {
        let ico = raw_tray_ico_bytes();
        let hicon = load_ico_from_memory(ico)?;
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = "Windows Desktop Gadgets (Rust Native)";
        let tip_utf16: Vec<u16> = tip.encode_utf16().collect();
        let copy_len = tip_utf16.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip_utf16[..copy_len]);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
        Some(Self { hwnd, hicon, id: 1 })
    }

    pub fn update_tooltip(&self, tip: &str) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        let tip_utf16: Vec<u16> = tip.encode_utf16().collect();
        let copy_len = tip_utf16.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip_utf16[..copy_len]);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_menu(&self, config: &AppConfig) {
        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(
                hmenu,
                MF_STRING | if config.sidebar_visible { MF_CHECKED } else { MF_UNCHECKED },
                ID_TRAY_SHOW_SIDEBAR,
                w!("Show Sidebar Dock"),
            );
            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_GALLERY, w!("Desktop Gadgets Gallery..."));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

            if let Ok(dock_sub) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    dock_sub,
                    MF_STRING | if config.dock_side == DockSide::Left { MF_CHECKED } else { MF_UNCHECKED },
                    ID_TRAY_DOCK_LEFT,
                    w!("Left Edge of Screen"),
                );
                let _ = AppendMenuW(
                    dock_sub,
                    MF_STRING | if config.dock_side == DockSide::Right { MF_CHECKED } else { MF_UNCHECKED },
                    ID_TRAY_DOCK_RIGHT,
                    w!("Right Edge of Screen"),
                );
                let _ = AppendMenuW(hmenu, MF_POPUP, dock_sub.0 as usize, w!("Sidebar Position"));
            }

            if let Ok(theme_sub) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    theme_sub,
                    MF_STRING | if config.theme == AppearanceTheme::Dark { MF_CHECKED } else { MF_UNCHECKED },
                    ID_TRAY_THEME_DARK,
                    w!("Aero Dark Glass"),
                );
                let _ = AppendMenuW(
                    theme_sub,
                    MF_STRING | if config.theme == AppearanceTheme::Light { MF_CHECKED } else { MF_UNCHECKED },
                    ID_TRAY_THEME_LIGHT,
                    w!("Aero Light Frosted"),
                );
                let _ = AppendMenuW(hmenu, MF_POPUP, theme_sub.0 as usize, w!("Appearance Theme"));
            }

            let _ = AppendMenuW(
                hmenu,
                MF_STRING | if config.sidebar_always_on_top { MF_CHECKED } else { MF_UNCHECKED },
                ID_TRAY_TOPMOST,
                w!("Keep Sidebar on Top of Other Windows"),
            );
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TRAY_DESKTOP_LAYER_ALL,
                w!("Send Floating Gadgets to Desktop Layer"),
            );
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TRAY_BRING_FRONT,
                w!("Bring All Gadgets to Front"),
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                hmenu,
                MF_STRING | if config.auto_start { MF_CHECKED } else { MF_UNCHECKED },
                ID_TRAY_AUTOSTART,
                w!("Start Automatically with Windows"),
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_EXIT, w!("Exit Windows Sidebar"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            if !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

fn load_ico_from_memory(bytes: &[u8]) -> Option<HICON> {
    if bytes.len() < 22 {
        return None;
    }
    unsafe {
        let offset = LookupIconIdFromDirectoryEx(bytes.as_ptr(), true, 32, 32, LR_DEFAULTCOLOR);
        if offset <= 0 || (offset as usize) >= bytes.len() {
            return None;
        }
        let slice = &bytes[offset as usize..];
        CreateIconFromResourceEx(slice, true, 0x00030000, 32, 32, LR_DEFAULTCOLOR).ok()
    }
}
