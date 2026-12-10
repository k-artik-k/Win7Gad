use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MousePoint};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct DiskUsageGadget {
    scroll: usize,
    last_count: usize,
}

impl DiskUsageGadget {
    pub fn new() -> Self {
        Self {
            scroll: 0,
            last_count: 0,
        }
    }
}

impl Gadget for DiskUsageGadget {
    fn id(&self) -> &'static str {
        "disk_usage"
    }
    fn name(&self) -> &'static str {
        "Disk Usage"
    }
    fn description(&self) -> &'static str {
        "Windows 7 Explorer style volume meters showing used & free space per drive."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 138.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((216.0, 186.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            disks: true,
            ..Default::default()
        }
    }
    fn tick_interval_ms(&self) -> u32 {
        8000
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        if snap.disks.len() != self.last_count {
            self.last_count = snap.disks.len();
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        if delta < 0 {
            self.scroll = self.scroll.saturating_add(1);
        } else {
            self.scroll = self.scroll.saturating_sub(1);
        }
        true
    }

    fn render(
        &self,
        c: &mut Canvas,
        snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        focused: bool,
    ) {
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Drives"), hovered, focused, 3.5);
        if snap.disks.is_empty() {
            c.draw_text("Scanning drives...", 10.0, 48.0, w - 20.0, 20.0, 10.5, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
            return;
        }

        let max_rows = if h > 160.0 { 4 } else { 3 };
        let start = self.scroll.min(snap.disks.len().saturating_sub(1));
        let row_h = ((h - 32.0) / (max_rows as f32)).min(38.0);

        for (i, d) in snap.disks.iter().skip(start).take(max_rows).enumerate() {
            let ry = 27.0 + (i as f32) * row_h;
            let free_gb = (d.free_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
            let total_gb = (d.total_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
            let title = format!("{} ({})", d.root, d.label);
            c.draw_text(&title, 10.0, ry, w - 58.0, 14.0, 9.8, FontWeight::SemiBold, Align::Left, c.pal.text_primary, c.is_dark());
            c.draw_text(
                &format!("{}%", d.used_percent),
                w - 46.0,
                ry,
                36.0,
                14.0,
                9.5,
                FontWeight::Bold,
                Align::Right,
                if d.used_percent >= 90 {
                    rgba(255, 110, 100, 0.98)
                } else {
                    c.pal.accent_bright
                },
                c.is_dark(),
            );

            let (bar_t, bar_b) = if d.used_percent >= 90 {
                (rgba(235, 76, 76, 0.96), rgba(176, 30, 30, 0.96))
            } else {
                (rgba(52, 174, 244, 0.96), rgba(18, 108, 188, 0.96))
            };
            c.draw_aero_progress_bar(10.0, ry + 14.0, w - 20.0, 9.0, (d.used_percent as f32) / 100.0, bar_t, bar_b);

            let sub = format!("{:.0} GB free / {:.0} GB", free_gb, total_gb);
            c.draw_text(&sub, 10.0, ry + 23.0, w - 20.0, 12.0, 8.6, FontWeight::Normal, Align::Left, c.pal.text_muted, c.is_dark());
        }
    }
}
