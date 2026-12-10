pub mod acrylic;
pub mod autostart;
pub mod context_menu;
pub mod desktop_layer;
pub mod dialogs;
pub mod dpi;
pub mod layered_window;
pub mod sound;
pub mod tray;

use windows::core::HSTRING;

pub fn wide(s: &str) -> HSTRING {
    HSTRING::from(s)
}
