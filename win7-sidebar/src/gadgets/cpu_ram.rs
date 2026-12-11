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
            show_graph: false,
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
        "CPU Meter"
    }
    fn description(&self) -> &'static str {
        "Monitors your computer's CPU and RAM usage with authentic dual chrome dials."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_cpu"
    }
    fn default_size(&self) -> (f32, f32) {
        (138.0, 112.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((198.0, 166.0))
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
        _hovered: bool,
        _focused: bool,
    ) {
        let is_large = w > 175.0;
        let show_graph_now = self.show_graph || is_large;
        let gauge_h = if show_graph_now && h > 158.0 {
            h - 32.0
        } else {
            h - 4.0
        };

        let back_key = if is_large { "cpu_back_lrg" } else { "cpu_back" };
        let gw = (w - 4.0).min(gauge_h * (130.0 / 103.0));
        let gh = gw * (103.0 / 130.0);
        let scale = gw / 130.0;
        let gx = (w - gw) * 0.5;
        let gy = 2.0;
        c.draw_bitmap(back_key, gx, gy, gw, gh, 1.0);

        // Measured exact hub center in back.png (130x103): CPU hub = (41.5, 57.5), needle = 8x72
        let cpu_cx = gx + 41.5 * scale;
        let cpu_cy = gy + 57.5 * scale;
        let cpu_angle = -135.0 + (snap.sys.cpu_percent.clamp(0.0, 100.0) / 100.0) * 270.0;
        let nw = 8.0 * scale;
        let nh = 72.0 * scale;
        c.draw_bitmap_rotated(
            if is_large { "cpu_dial_lrg" } else { "cpu_dial" },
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
            if is_large { "cpu_dial_lrg_sml" } else { "cpu_dial_sml" },
            ram_cx,
            ram_cy,
            ram_angle,
            ram_cx - sw * 0.5,
            ram_cy - sh * 0.5,
            sw,
            sh,
            1.0,
        );

        c.draw_bitmap(
            if is_large { "cpu_dialdot_lrg" } else { "cpu_dialdot" },
            gx,
            gy,
            gw,
            101.0 * scale,
            1.0,
        );
        c.draw_bitmap(
            if is_large { "cpu_glass_lrg" } else { "cpu_glass" },
            gx,
            gy,
            gw,
            gh,
            0.94,
        );

        c.draw_text(
            &format!("{:.0}%", snap.sys.cpu_percent),
            gx + 30.0 * scale,
            gy + 78.0 * scale,
            26.0 * scale,
            13.0 * scale,
            9.0 * scale.max(0.85),
            FontWeight::Bold,
            Align::Center,
            rgba(235, 246, 255, 0.98),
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
            rgba(235, 246, 255, 0.98),
            false,
        );

        if show_graph_now && h - (gy + gh) >= 22.0 {
            let info_y = gy + gh + 2.0;
            let hist: Vec<f32> = snap.sys.cpu_history.iter().copied().collect();
            c.draw_sparkline(
                &hist,
                100.0,
                8.0,
                info_y,
                w - 16.0,
                (h - info_y - 4.0).max(16.0),
                rgba(76, 196, 255, 0.95),
            );
        }
    }
}
