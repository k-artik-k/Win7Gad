use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct NetworkGadget {
    show_totals: bool,
    last_key: (u64, u64),
}

impl NetworkGadget {
    pub fn new() -> Self {
        Self {
            show_totals: true,
            last_key: (0, 0),
        }
    }
}

impl Gadget for NetworkGadget {
    fn id(&self) -> &'static str {
        "network"
    }
    fn name(&self) -> &'static str {
        "Network Meter"
    }
    fn description(&self) -> &'static str {
        "Real-time Win32 Download/Upload throughput, dual sparklines, active NIC & local IPv4."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "app_icon"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 128.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((200.0, 168.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            net: true,
            ..Default::default()
        }
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("show_totals").and_then(|v| v.as_bool()) {
            self.show_totals = v;
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("show_totals".into(), Value::Bool(self.show_totals));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![SettingField {
            key: "show_totals".into(),
            label: "Show Session Rx/Tx".into(),
            kind: SettingKind::Bool,
            value: Value::Bool(self.show_totals),
        }]
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let k = (snap.net.down_bps as u64, snap.net.up_bps as u64);
        if k != self.last_key {
            self.last_key = k;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Network"), hovered, focused, 3.5);

        let down_col = rgba(80, 200, 255, 0.96);
        let up_col = rgba(120, 232, 130, 0.96);

        c.draw_text("↓ Down", 10.0, 26.0, 56.0, 16.0, 10.0, FontWeight::SemiBold, Align::Left, down_col, c.is_dark());
        c.draw_text(
            &fmt_speed(snap.net.down_bps),
            62.0,
            26.0,
            w - 72.0,
            16.0,
            10.5,
            FontWeight::Bold,
            Align::Right,
            c.pal.text_primary,
            c.is_dark(),
        );

        c.draw_text("↑ Up", 10.0, 43.0, 56.0, 16.0, 10.0, FontWeight::SemiBold, Align::Left, up_col, c.is_dark());
        c.draw_text(
            &fmt_speed(snap.net.up_bps),
            62.0,
            43.0,
            w - 72.0,
            16.0,
            10.5,
            FontWeight::Bold,
            Align::Right,
            c.pal.text_primary,
            c.is_dark(),
        );

        let spark_y = 62.0;
        let spark_h = (h - spark_y - if self.show_totals { 36.0 } else { 22.0 }).max(20.0);
        let down_hist: Vec<f32> = snap.net.down_history.iter().copied().collect();
        let up_hist: Vec<f32> = snap.net.up_history.iter().copied().collect();
        let peak = down_hist
            .iter()
            .chain(up_hist.iter())
            .copied()
            .fold(16.0_f32, f32::max);

        c.draw_sparkline(&down_hist, peak, 9.0, spark_y, w - 18.0, spark_h, down_col);

        let mut foot_y = spark_y + spark_h + 4.0;
        if self.show_totals {
            let tot = format!(
                "Rx {} • Tx {}",
                fmt_bytes(snap.net.total_down_bytes),
                fmt_bytes(snap.net.total_up_bytes)
            );
            c.draw_text(&tot, 9.0, foot_y, w - 18.0, 14.0, 9.0, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
            foot_y += 14.0;
        }
        let ip_info = format!("IP {}", snap.net.local_ipv4);
        c.draw_text(&ip_info, 9.0, foot_y, w - 18.0, 15.0, 9.5, FontWeight::SemiBold, Align::Center, c.pal.text_muted, c.is_dark());
    }
}

pub fn fmt_speed(bps: f64) -> String {
    if bps >= 1_048_576.0 {
        format!("{:.1} MB/s", bps / 1_048_576.0)
    } else if bps >= 1024.0 {
        format!("{:.0} KB/s", bps / 1024.0)
    } else {
        format!("{:.0} B/s", bps)
    }
}

pub fn fmt_bytes(b: u64) -> String {
    let f = b as f64;
    if f >= 1_073_741_824.0 {
        format!("{:.1}G", f / 1_073_741_824.0)
    } else if f >= 1_048_576.0 {
        format!("{:.1}M", f / 1_048_576.0)
    } else {
        format!("{:.0}K", f / 1024.0)
    }
}
