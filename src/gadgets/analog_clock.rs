use std::collections::HashMap;
use chrono::{DateTime, FixedOffset, Timelike};
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MousePoint};
use crate::services::system_info::win32_local_now;
use crate::services::ServiceSnapshot;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct AnalogClockGadget {
    dial: String,
    show_seconds: bool,
    show_caption: bool,
    caption: String,
    cached_sec: u32,
}

impl AnalogClockGadget {
    pub fn new() -> Self {
        Self {
            dial: "system".to_string(),
            show_seconds: true,
            show_caption: false,
            caption: "Local Time".to_string(),
            cached_sec: 99,
        }
    }

    fn key_for(&self, suffix: &str) -> String {
        format!("clock_{}{}", self.dial, suffix)
    }

    fn current_time(&self) -> DateTime<FixedOffset> {
        win32_local_now().0
    }
}

impl Gadget for AnalogClockGadget {
    fn id(&self) -> &'static str {
        "analog_clock"
    }
    fn name(&self) -> &'static str {
        "Clock"
    }
    fn description(&self) -> &'static str {
        "Classic Windows 7 analog clock with 8 authentic Aero dials and sweeping hands."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "clock_modern"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 146.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((188.0, 188.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        if self.show_seconds {
            1000
        } else {
            15000
        }
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("dial").and_then(|v| v.as_str()) {
            self.dial = v.to_string();
        }
        if let Some(v) = s.get("show_seconds").and_then(|v| v.as_bool()) {
            self.show_seconds = v;
        }
        if let Some(v) = s.get("show_caption").and_then(|v| v.as_bool()) {
            self.show_caption = v;
        }
        if let Some(v) = s.get("caption").and_then(|v| v.as_str()) {
            self.caption = v.to_string();
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("dial".into(), Value::String(self.dial.clone()));
        m.insert("show_seconds".into(), Value::Bool(self.show_seconds));
        m.insert("show_caption".into(), Value::Bool(self.show_caption));
        m.insert("caption".into(), Value::String(self.caption.clone()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "dial".into(),
                label: "Clock Dial Style".into(),
                kind: SettingKind::Select {
                    options: vec![
                        ("modern".into(), "Modern Aero Slate".into()),
                        ("trad".into(), "Traditional Roman".into()),
                        ("flower".into(), "Floral Blossom".into()),
                        ("square".into(), "Classic Square".into()),
                        ("diner".into(), "Chrome Diner".into()),
                        ("novelty".into(), "Novelty Dark".into()),
                        ("crono".into(), "Chronograph".into()),
                        ("system".into(), "Windows System Gold".into()),
                    ],
                },
                value: Value::String(self.dial.clone()),
            },
            SettingField {
                key: "show_seconds".into(),
                label: "Second Hand".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_seconds),
            },
            SettingField {
                key: "show_caption".into(),
                label: "Show Time Caption".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_caption),
            },
            SettingField {
                key: "caption".into(),
                label: "Clock Label".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.caption.clone()),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        let now = self.current_time();
        let sec = if self.show_seconds {
            now.second()
        } else {
            now.minute()
        };
        if sec != self.cached_sec {
            self.cached_sec = sec;
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
    }

    fn on_mouse_move(&mut self, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        false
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
        if hovered || focused {
            c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 4.0);
        }

        let bottom_pad = if self.show_caption { 20.0 } else { 4.0 };
        let side = (w - 12.0).min(h - 10.0 - bottom_pad).max(60.0);
        let dx = (w - side) * 0.5;
        let dy = ((h - bottom_pad) - side) * 0.5;
        let cx = dx + side * 0.5;
        let cy = dy + side * 0.5;

        // Dial background
        c.draw_bitmap(&self.key_for(""), dx, dy, side, side, 1.0);

        let now = self.current_time();
        let sec = now.second() as f32;
        let min = now.minute() as f32 + sec / 60.0;
        let hour = (now.hour() % 12) as f32 + min / 60.0;

        // Authentic Win7 Clock.Gadget hand sprites are 13x129 centered around 130x130 face center
        let scale = side / 130.0;
        let hw = 13.0 * scale;
        let hh = 129.0 * scale;
        let hx = cx - hw * 0.5;
        let hy = cy - hh * 0.5;

        c.draw_bitmap_rotated(&self.key_for("_h"), cx, cy, hour * 30.0, hx, hy, hw, hh, 1.0);
        c.draw_bitmap_rotated(&self.key_for("_m"), cx, cy, min * 6.0, hx, hy, hw, hh, 1.0);
        if self.show_seconds {
            c.draw_bitmap_rotated(&self.key_for("_s"), cx, cy, sec * 6.0, hx, hy, hw, hh, 1.0);
        }
        c.draw_bitmap(&self.key_for("_dot"), hx, hy, hw, hh, 1.0);

        if self.show_caption {
            let cap = if self.caption.trim().is_empty() {
                now.format("%I:%M %p").to_string()
            } else {
                format!("{}  {}", self.caption, now.format("%H:%M"))
            };
            c.fill_rounded_rect(14.0, h - 22.0, w - 28.0, 17.0, 3.0, c.pal.surface_subtle);
            c.draw_text(
                &cap,
                16.0,
                h - 22.0,
                w - 32.0,
                17.0,
                10.5,
                FontWeight::SemiBold,
                Align::Center,
                c.pal.text_primary,
                c.is_dark(),
            );
        }
    }
}
