use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::Canvas;
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::win32::dialogs::{GadgetCatalogEntry, GadgetCategory, SettingField};

pub mod analog_clock;
pub mod audio_volume;
pub mod battery;
pub mod calendar;
pub mod canvas;
pub mod clipboard_history;
pub mod cpu_ram;
pub mod currency;
pub mod custom_sysinfo;
pub mod digital_clock;
pub mod disk_usage;
pub mod media_center;
pub mod music_player;
pub mod network;
pub mod puzzle;
pub mod rss_reader;
pub mod slideshow;
pub mod sticky_notes;
pub mod timer_stopwatch;
pub mod todo_list;
pub mod uptime;
pub mod weather;
pub mod wifi_info;
pub mod world_clocks;

#[derive(Debug, Clone, Copy)]
pub struct MousePoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GadgetAction {
    None,
    Redraw,
    RedrawAndSave,
    OpenFlyout,
    CloseFlyout,
    OpenUrl(String),
    CopyToClipboard(String),
    TriggerWeatherFetch(String),
    TriggerRssFetch(String),
    TriggerFxFetch,
    SetVolume(u8),
    ToggleMute,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    ShowOptions,
}

pub trait Gadget {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn category(&self) -> GadgetCategory;
    fn icon_key(&self) -> &'static str {
        "app_icon"
    }
    fn default_size(&self) -> (f32, f32);
    fn expanded_size(&self) -> Option<(f32, f32)> {
        None
    }
    fn resizable(&self) -> bool {
        self.expanded_size().is_some()
    }
    fn supports_dock(&self) -> bool {
        true
    }
    fn has_flyout(&self) -> bool {
        false
    }
    fn flyout_size(&self) -> (f32, f32) {
        (268.0, 200.0)
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds::default()
    }
    fn tick_interval_ms(&self) -> u32 {
        1000
    }
    fn apply_settings(&mut self, settings: &HashMap<String, Value>);
    fn export_settings(&self) -> HashMap<String, Value> {
        HashMap::new()
    }
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }
    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        GadgetAction::None
    }
    fn on_mouse_move(&mut self, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        false
    }
    fn on_mouse_down(
        &mut self,
        _pt: MousePoint,
        _btn: MouseBtn,
        _w: f32,
        _h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        GadgetAction::None
    }
    fn on_mouse_wheel(&mut self, _delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        false
    }
    fn on_char(&mut self, _ch: char) -> GadgetAction {
        GadgetAction::None
    }
    fn on_key_down(&mut self, _vk: u32) -> GadgetAction {
        GadgetAction::None
    }
    fn render(
        &self,
        c: &mut Canvas,
        snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        focused: bool,
    );
    fn render_flyout(&self, _c: &mut Canvas, _snap: &ServiceSnapshot, _w: f32, _h: f32) {}
    fn on_flyout_click(
        &mut self,
        _pt: MousePoint,
        _w: f32,
        _h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        GadgetAction::None
    }
}

pub const ALL_GADGET_IDS: &[&str] = &[
    // Exact 9 Classic Windows 7 Gadgets + Digital Clock / Sticky Notes / Network / Uptime
    "calendar",
    "analog_clock",
    "cpu_ram",
    "weather",
    "currency",
    "rss_reader",
    "puzzle",
    "slideshow",
    "media_center",
    "sticky_notes",
    "digital_clock",
    "network",
    "uptime",
    // Modern Desktop Utilities
    "battery",
    "disk_usage",
    "audio_volume",
    "wifi_info",
    "timer_stopwatch",
    "world_clocks",
    "todo_list",
    "music_player",
    "clipboard_history",
    "custom_sysinfo",
];

pub fn create_gadget(gadget_id: &str, settings: &HashMap<String, Value>) -> Box<dyn Gadget> {
    let mut g: Box<dyn Gadget> = match gadget_id {
        "analog_clock" => Box::new(analog_clock::AnalogClockGadget::new()),
        "digital_clock" => Box::new(digital_clock::DigitalClockGadget::new()),
        "calendar" => Box::new(calendar::CalendarGadget::new()),
        "weather" => Box::new(weather::WeatherGadget::new()),
        "currency" => Box::new(currency::CurrencyGadget::new()),
        "cpu_ram" => Box::new(cpu_ram::CpuRamGadget::new()),
        "network" => Box::new(network::NetworkGadget::new()),
        "puzzle" => Box::new(puzzle::PuzzleGadget::new()),
        "slideshow" => Box::new(slideshow::SlideshowGadget::new()),
        "media_center" => Box::new(media_center::MediaCenterGadget::new()),
        "sticky_notes" => Box::new(sticky_notes::StickyNotesGadget::new()),
        "rss_reader" => Box::new(rss_reader::RssReaderGadget::new()),
        "uptime" => Box::new(uptime::UptimeGadget::new()),
        "battery" => Box::new(battery::BatteryGadget::new()),
        "disk_usage" => Box::new(disk_usage::DiskUsageGadget::new()),
        "audio_volume" => Box::new(audio_volume::AudioVolumeGadget::new()),
        "wifi_info" => Box::new(wifi_info::WifiInfoGadget::new()),
        "timer_stopwatch" => Box::new(timer_stopwatch::TimerStopwatchGadget::new()),
        "world_clocks" => Box::new(world_clocks::WorldClocksGadget::new()),
        "todo_list" => Box::new(todo_list::TodoListGadget::new()),
        "music_player" => Box::new(music_player::MusicPlayerGadget::new()),
        "clipboard_history" => Box::new(clipboard_history::ClipboardHistoryGadget::new()),
        "custom_sysinfo" => Box::new(custom_sysinfo::CustomSysInfoGadget::new()),
        _ => Box::new(analog_clock::AnalogClockGadget::new()),
    };
    g.apply_settings(settings);
    g
}

pub fn catalog() -> Vec<GadgetCatalogEntry> {
    ALL_GADGET_IDS
        .iter()
        .map(|id| {
            let g = create_gadget(id, &HashMap::new());
            GadgetCatalogEntry {
                id: g.id().to_string(),
                name: g.name().to_string(),
                description: g.description().to_string(),
                category: g.category(),
                icon_key: g.icon_key().to_string(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_all_23_gadgets_catalog_and_defaults() {
        let items = catalog();
        assert_eq!(items.len(), ALL_GADGET_IDS.len());
        let classic = items
            .iter()
            .filter(|i| i.category == GadgetCategory::Classic)
            .count();
        let modern = items
            .iter()
            .filter(|i| i.category == GadgetCategory::Modern)
            .count();
        assert_eq!(classic, 13);
        assert_eq!(modern, 10);

        for id in ALL_GADGET_IDS {
            let g = create_gadget(id, &HashMap::new());
            assert_eq!(g.id(), *id);
            let (w, h) = g.default_size();
            assert!(w >= 100.0 && h >= 60.0, "bad default size for {}", id);
        }
    }
}
