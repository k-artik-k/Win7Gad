use std::collections::HashMap;
use chrono::Timelike;
use chrono_tz::Tz;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::system_info::{win32_local_now, win32_utc_now};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct WorldClocksGadget {
    zones: [String; 4],
    last_min: u32,
}

const CITY_PRESETS: [(&str, &str); 10] = [
    ("America/New_York", "New York"),
    ("America/Los_Angeles", "San Francisco"),
    ("Europe/London", "London"),
    ("Europe/Paris", "Paris"),
    ("Asia/Dubai", "Dubai"),
    ("Asia/Kolkata", "New Delhi"),
    ("Asia/Singapore", "Singapore"),
    ("Asia/Tokyo", "Tokyo"),
    ("Australia/Sydney", "Sydney"),
    ("UTC", "UTC"),
];

impl WorldClocksGadget {
    pub fn new() -> Self {
        Self {
            zones: [
                "America/New_York".into(),
                "Europe/London".into(),
                "Asia/Tokyo".into(),
                "Asia/Kolkata".into(),
            ],
            last_min: 99,
        }
    }
}

impl Gadget for WorldClocksGadget {
    fn id(&self) -> &'static str {
        "world_clocks"
    }
    fn name(&self) -> &'static str {
        "World Clocks"
    }
    fn description(&self) -> &'static str {
        "Live DST-aware international clocks across time zones with day/night badges."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 134.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((212.0, 174.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        15000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        for i in 0..4 {
            let key = format!("tz{}", i + 1);
            if let Some(v) = s.get(&key).and_then(|v| v.as_str()) {
                if v.parse::<Tz>().is_ok() {
                    self.zones[i] = v.to_string();
                }
            }
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        for i in 0..4 {
            m.insert(format!("tz{}", i + 1), Value::String(self.zones[i].clone()));
        }
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        let opts: Vec<(String, String)> = CITY_PRESETS
            .iter()
            .map(|(z, lbl)| ((*z).to_string(), format!("{} ({})", lbl, z)))
            .collect();
        (0..4)
            .map(|i| SettingField {
                key: format!("tz{}", i + 1),
                label: format!("City Slot {}", i + 1),
                kind: SettingKind::Select {
                    options: opts.clone(),
                },
                value: Value::String(self.zones[i].clone()),
            })
            .collect()
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        let m = win32_utc_now().minute();
        if m != self.last_min {
            self.last_min = m;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("World Clocks"), hovered, focused, 3.5);
        let utc = win32_utc_now();
        let local_day = win32_local_now().0.date_naive();

        let count = if h > 154.0 { 4 } else { 3 };
        let row_h = ((h - 30.0) / (count as f32)).min(36.0);

        for i in 0..count {
            let ry = 26.0 + (i as f32) * row_h;
            let tz: Tz = self.zones[i].parse().unwrap_or(chrono_tz::UTC);
            let zoned = utc.with_timezone(&tz);
            let city_lbl = CITY_PRESETS
                .iter()
                .find(|(z, _)| *z == self.zones[i])
                .map(|(_, l)| *l)
                .unwrap_or_else(|| self.zones[i].split('/').last().unwrap_or("UTC"));

            c.fill_rounded_rect(7.0, ry + 1.0, w - 14.0, row_h - 3.0, 2.5, c.pal.surface_subtle);
            let hr = zoned.hour();
            let is_day = (6..19).contains(&hr);
            let badge = if is_day { "☀" } else { "🌙" };
            c.draw_text(
                badge,
                10.0,
                ry + 2.0,
                16.0,
                row_h - 4.0,
                10.0,
                FontWeight::Normal,
                Align::Center,
                if is_day {
                    rgba(255, 212, 88, 0.96)
                } else {
                    rgba(148, 196, 255, 0.96)
                },
                false,
            );

            c.draw_text(city_lbl, 27.0, ry + 2.0, w - 84.0, 15.0, 10.2, FontWeight::SemiBold, Align::Left, c.pal.text_primary, c.is_dark());

            let day_diff = (zoned.date_naive() - local_day).num_days();
            let day_tag = match day_diff {
                1 => "Tomorrow",
                -1 => "Yesterday",
                _ => "Today",
            };
            if row_h >= 29.0 {
                c.draw_text(
                    &format!("{}, {}", day_tag, zoned.format("%a")),
                    27.0,
                    ry + 16.0,
                    w - 84.0,
                    12.0,
                    8.5,
                    FontWeight::Normal,
                    Align::Left,
                    c.pal.text_muted,
                    c.is_dark(),
                );
            }

            c.draw_text(
                &zoned.format("%H:%M").to_string(),
                w - 58.0,
                ry + 2.0,
                48.0,
                row_h - 4.0,
                13.0,
                FontWeight::Bold,
                Align::Right,
                c.pal.accent_bright,
                c.is_dark(),
            );
        }
    }
}
