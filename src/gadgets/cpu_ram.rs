use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct CpuRamGadget {
    show_graph: bool,
    last_cpu_i: i32,
    last_ram_u8: u8,
}

impl CpuRamGadget {
    pub fn new() -> Self {
        Self {
            show_graph: true,
            last_cpu_i: -1,
            last_ram_u8: 255,
        }
    }
}

impl Gadget for CpuRamGadget {
    fn id(&self) -> &'static str {
        "cpu_ram"
    }
    fn name(&self) -> &'static str {
        "CPU & RAM Meter"
    }
    fn description(&self) -> &'static str {
        "Classic Windows 7 dual analog CPU/RAM gauges plus real-time performance history."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "cpu_back"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 154.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((198.0, 194.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            sys: true,
            ..Default::default()
        }
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("show_graph").and_then(|v| v.as_bool()) {
            self.show_graph = v;
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("show_graph".into(), Value::Bool(self.show_graph));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![SettingField {
            key: "show_graph".into(),
            label: "Show Sparkline Graph".into(),
            kind: SettingKind::Bool,
            value: Value::Bool(self.show_graph),
        }]
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let ci = snap.sys.cpu_percent.round() as i32;
        if ci != self.last_cpu_i || snap.sys.ram_percent != self.last_ram_u8 {
            self.last_cpu_i = ci;
            self.last_ram_u8 = snap.sys.ram_percent;
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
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
        let is_large = w > 175.0;
        let gauge_h = if self.show_graph { h - 46.0 } else { h - 22.0 };

        if hovered || focused {
            c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 4.0);
        }

        let back_key = if is_large { "cpu_back_lrg" } else { "cpu_back" };
        // back.png native aspect ratio is 130x103
        let gw = (w - 8.0).min(gauge_h * (130.0 / 103.0));
        let gh = gw * (103.0 / 130.0);
        let scale = gw / 130.0;
        let gx = (w - gw) * 0.5;
        let gy = 4.0;
        c.draw_bitmap(back_key, gx, gy, gw, gh, 1.0);

        // Measured exact hub center in back.png (130x103): CPU hub = (41.5, 57.5), needle = 8x72
        let cpu_cx = gx + 41.5 * scale;
        let cpu_cy = gy + 57.5 * scale;
        let cpu_angle = -135.0 + (snap.sys.cpu_percent.clamp(0.0, 100.0) / 100.0) * 270.0;
        let nw = 8.0 * scale;
        let nh = 72.0 * scale;
        c.draw_bitmap_rotated(
            "cpu_dial",
            cpu_cx,
            cpu_cy,
            cpu_angle,
            cpu_cx - nw * 0.5,
            cpu_cy - nh * 0.5,
            nw,
            nh,
            1.0,
        );

        // Measured exact hub center in back.png (130x103): RAM hub = (95.0, 34.5), needle = 8x50
        let ram_cx = gx + 95.0 * scale;
        let ram_cy = gy + 34.5 * scale;
        let ram_angle = -120.0 + ((snap.sys.ram_percent as f32).clamp(0.0, 100.0) / 100.0) * 240.0;
        let sw = 8.0 * scale;
        let sh = 50.0 * scale;
        c.draw_bitmap_rotated(
            "cpu_dial_sml",
            ram_cx,
            ram_cy,
            ram_angle,
            ram_cx - sw * 0.5,
            ram_cy - sh * 0.5,
            sw,
            sh,
            1.0,
        );

        // dialdot.png (130x101) covers both gauge hubs with classic silicon chip caps
        c.draw_bitmap("cpu_dialdot", gx, gy, gw, 101.0 * scale, 1.0);
        c.draw_bitmap("cpu_glass", gx, gy, gw, gh, 0.92);

        // Put % numbers neatly inside the black digital LCD bezels on back.png
        c.draw_text(
            &format!("{:.0}%", snap.sys.cpu_percent),
            gx + 30.0 * scale,
            gy + 78.0 * scale,
            26.0 * scale,
            13.0 * scale,
            9.0 * scale.max(0.85),
            FontWeight::Bold,
            Align::Center,
            rgba(180, 232, 255, 0.98),
            false,
        );
        c.draw_text(
            &format!("{}%", snap.sys.ram_percent),
            gx + 83.0 * scale,
            gy + 45.0 * scale,
            26.0 * scale,
            12.0 * scale,
            8.2 * scale.max(0.85),
            FontWeight::Bold,
            Align::Center,
            rgba(180, 232, 255, 0.98),
            false,
        );

        // Bottom info strip + optional sparkline (non-overlapping layout)
        let info_y = gy + gh + 3.0;
        let footer_y = h - 21.0;
        if self.show_graph && footer_y - info_y >= 16.0 {
            let spark_h = footer_y - info_y - 3.0;
            let hist: Vec<f32> = snap.sys.cpu_history.iter().copied().collect();
            c.draw_sparkline(
                &hist,
                100.0,
                8.0,
                info_y,
                w - 16.0,
                spark_h,
                rgba(76, 196, 255, 0.95),
            );
        }
        let footer = format!(
            "CPU {:.0}% • RAM {:.1}/{:.0}G",
            snap.sys.cpu_percent, snap.sys.ram_used_gb, snap.sys.ram_total_gb
        );
        c.fill_rounded_rect(6.0, footer_y, w - 12.0, 17.0, 2.5, c.pal.surface_subtle);
        c.draw_text(
            &footer,
            8.0,
            footer_y,
            w - 16.0,
            17.0,
            9.5,
            FontWeight::SemiBold,
            Align::Center,
            c.pal.text_primary,
            c.is_dark(),
        );
    }
}
