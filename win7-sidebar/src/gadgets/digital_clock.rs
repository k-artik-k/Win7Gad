use std::collections::HashMap;
use chrono::Timelike;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::system_info::win32_local_now;
use crate::services::ServiceSnapshot;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct DigitalClockGadget {
    hour_24: bool,
    show_seconds: bool,
    long_date: bool,
    last_tick_key: u32,
}

impl DigitalClockGadget {
    pub fn new() -> Self {
        Self {
            hour_24: false,
            show_seconds: true,
            long_date: true,
            last_tick_key: 999,
        }
    }
}

impl Gadget for DigitalClockGadget {
    fn id(&self) -> &'static str {
        "digital_clock"
    }
    fn name(&self) -> &'static str {
        "Digital Clock"
    }
    fn description(&self) -> &'static str {
        "Clean Aero glass digital clock with weekday, date, and optional seconds."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "clock_crono"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 92.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((196.0, 114.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        if self.show_seconds {
            1000
        } else {
            15000
        }
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("hour_24").and_then(|v| v.as_bool()) {
            self.hour_24 = v;
        }
        if let Some(v) = s.get("show_seconds").and_then(|v| v.as_bool()) {
            self.show_seconds = v;
        }
        if let Some(v) = s.get("long_date").and_then(|v| v.as_bool()) {
            self.long_date = v;
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("hour_24".into(), Value::Bool(self.hour_24));
        m.insert("show_seconds".into(), Value::Bool(self.show_seconds));
        m.insert("long_date".into(), Value::Bool(self.long_date));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "hour_24".into(),
                label: "24-Hour Format".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.hour_24),
            },
            SettingField {
                key: "show_seconds".into(),
                label: "Show Seconds".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_seconds),
            },
            SettingField {
                key: "long_date".into(),
                label: "Full Weekday Date".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.long_date),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        let now = win32_local_now().0;
        let k = if self.show_seconds {
            now.second()
        } else {
            now.minute()
        };
        if k != self.last_tick_key {
            self.last_tick_key = k;
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
    }

    fn render(
        &self,
        c: &mut Canvas,
        _snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        focused: bool,
    ) {
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 3.5);
        let now = win32_local_now().0;

        let main_time = if self.hour_24 {
            now.format("%H:%M").to_string()
        } else {
            now.format("%I:%M").to_string()
        };
        let ampm = if self.hour_24 {
            "24H".to_string()
        } else {
            now.format("%p").to_string()
        };
        let secs = format!(":{:02}", now.second());

        let big_size = if w > 170.0 { 36.0 } else { 28.0 };
        let time_y = (h - 54.0) * 0.42;

        // Recessed Aero LCD display backing
        c.fill_rounded_rect(9.0, 9.0, w - 18.0, h - 38.0, 2.5, c.pal.meter_track);
        c.draw_rounded_rect(9.0, 9.0, w - 18.0, h - 38.0, 2.5, c.pal.border_inner, 1.0);

        let left_w = w - 52.0;
        c.draw_text(
            &main_time,
            12.0,
            time_y.max(10.0),
            left_w,
            36.0,
            big_size,
            FontWeight::Bold,
            Align::Center,
            c.pal.text_primary,
            c.is_dark(),
        );

        let right_x = w - 42.0;
        c.draw_text(
            &ampm,
            right_x,
            13.0,
            30.0,
            16.0,
            10.5,
            FontWeight::Bold,
            Align::Left,
            c.pal.accent_bright,
            c.is_dark(),
        );
        if self.show_seconds {
            c.draw_text(
                &secs,
                right_x,
                31.0,
                30.0,
                16.0,
                12.0,
                FontWeight::SemiBold,
                Align::Left,
                c.pal.text_secondary,
                c.is_dark(),
            );
        }

        let date_str = if self.long_date {
            now.format("%a, %b %d").to_string()
        } else {
            now.format("%m/%d/%Y").to_string()
        };
        c.draw_line(10.0, h - 25.0, w - 10.0, h - 25.0, c.pal.divider, 1.0);
        c.draw_text(
            &date_str,
            10.0,
            h - 23.0,
            w - 20.0,
            18.0,
            11.0,
            FontWeight::SemiBold,
            Align::Center,
            c.pal.text_secondary,
            c.is_dark(),
        );
    }
}
