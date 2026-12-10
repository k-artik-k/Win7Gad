use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::weather::WeatherReport;
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct WeatherGadget {
    city: String,
    unit: String,
    fetch_requested: bool,
}

impl WeatherGadget {
    pub fn new() -> Self {
        Self {
            city: "Seattle".to_string(),
            unit: "C".to_string(),
            fetch_requested: false,
        }
    }

    fn report<'a>(&self, snap: &'a ServiceSnapshot) -> WeatherReport {
        let key = self.city.trim().to_lowercase();
        snap.weather_by_city
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    fn fmt_temp(&self, c: f32) -> String {
        if self.unit == "F" {
            format!("{}°", (c * 9.0 / 5.0 + 32.0).round() as i32)
        } else {
            format!("{}°", c.round() as i32)
        }
    }
}

impl Gadget for WeatherGadget {
    fn id(&self) -> &'static str {
        "weather"
    }
    fn name(&self) -> &'static str {
        "Weather"
    }
    fn description(&self) -> &'static str {
        "Authentic Windows 7 live weather with sky scenes, high/low, and 3-day forecast flyout."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "w_30"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 124.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((210.0, 196.0))
    }
    fn has_flyout(&self) -> bool {
        true
    }
    fn flyout_size(&self) -> (f32, f32) {
        (268.0, 200.0)
    }
    fn tick_interval_ms(&self) -> u32 {
        30000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("city").and_then(|v| v.as_str()) {
            let trimmed = v.trim();
            if !trimmed.is_empty() && trimmed != self.city {
                self.city = trimmed.to_string();
                self.fetch_requested = false;
            }
        }
        if let Some(v) = s.get("unit").and_then(|v| v.as_str()) {
            self.unit = if v.eq_ignore_ascii_case("F") {
                "F".to_string()
            } else {
                "C".to_string()
            };
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("city".into(), Value::String(self.city.clone()));
        m.insert("unit".into(), Value::String(self.unit.clone()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "city".into(),
                label: "City Name".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.city.clone()),
            },
            SettingField {
                key: "unit".into(),
                label: "Temperature Unit".into(),
                kind: SettingKind::Select {
                    options: vec![
                        ("C".into(), "Celsius (°C)".into()),
                        ("F".into(), "Fahrenheit (°F)".into()),
                    ],
                },
                value: Value::String(self.unit.clone()),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        if !self.fetch_requested {
            self.fetch_requested = true;
            return GadgetAction::TriggerWeatherFetch(self.city.clone());
        }
        GadgetAction::None
    }

    fn on_mouse_down(
        &mut self,
        pt: MousePoint,
        btn: MouseBtn,
        w: f32,
        h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left {
            return GadgetAction::None;
        }
        if pt_in_rect(pt.x, pt.y, w - 26.0, 6.0, 22.0, 20.0) {
            return GadgetAction::TriggerWeatherFetch(self.city.clone());
        }
        if pt_in_rect(pt.x, pt.y, 4.0, h - 22.0, w - 8.0, 20.0) || pt.y > 28.0 {
            return GadgetAction::OpenFlyout;
        }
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
    ) {
        let wx = self.report(snap);
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 4.0);
        c.draw_bitmap_fit(&wx.bg_key, 4.0, 4.0, w - 8.0, h - 8.0, true, 0.85);
        c.fill_rounded_rect(4.0, 4.0, w - 8.0, h - 8.0, 3.0, rgba(8, 18, 32, 0.35));

        let white = rgba(255, 255, 255, 0.98);
        let sub = rgba(226, 238, 252, 0.90);

        // City + Refresh glyph
        c.draw_text(
            &wx.city_display,
            10.0,
            8.0,
            w - 34.0,
            18.0,
            11.0,
            FontWeight::SemiBold,
            Align::Left,
            white,
            true,
        );
        if hovered {
            c.draw_text("↻", w - 24.0, 6.0, 18.0, 18.0, 12.0, FontWeight::Bold, Align::Center, sub, true);
        }

        // Main sky icon + Temp (fit preserving 42x34 aspect ratio)
        let icon_sz = if w > 180.0 { 68.0 } else { 54.0 };
        c.draw_bitmap_fit(&wx.icon_key, 8.0, 27.0, icon_sz, icon_sz * 0.82, false, 1.0);
        c.draw_text(
            &self.fmt_temp(wx.temp_c),
            icon_sz + 4.0,
            26.0,
            w - icon_sz - 14.0,
            40.0,
            if w > 180.0 { 34.0 } else { 28.0 },
            FontWeight::Bold,
            Align::Right,
            white,
            true,
        );
        c.draw_text(
            &wx.condition_text,
            10.0,
            if w > 180.0 { 92.0 } else { 77.0 },
            w - 20.0,
            18.0,
            11.0,
            FontWeight::SemiBold,
            Align::Left,
            sub,
            true,
        );

        let unit_tag = format!("{} • Feels {}", self.unit, self.fmt_temp(wx.feels_c));
        c.draw_text(
            &unit_tag,
            10.0,
            if w > 180.0 { 110.0 } else { h - 24.0 },
            w - 20.0,
            16.0,
            9.5,
            FontWeight::Normal,
            Align::Left,
            sub,
            true,
        );

        // Extended 3-day strip when expanded
        if w > 180.0 && !wx.forecast.is_empty() {
            c.draw_line(10.0, 130.0, w - 10.0, 130.0, rgba(255, 255, 255, 0.22), 1.0);
            let cols = wx.forecast.len().min(3);
            let cw = (w - 16.0) / (cols as f32);
            for (i, d) in wx.forecast.iter().take(3).enumerate() {
                let fx = 8.0 + (i as f32) * cw;
                c.draw_text(&d.day_label, fx, 133.0, cw, 14.0, 9.5, FontWeight::Bold, Align::Center, white, true);
                c.draw_bitmap(&d.icon_key, fx + (cw - 24.0) * 0.5, 147.0, 24.0, 24.0, 1.0);
                let hl = format!("{}/{}", self.fmt_temp(d.t_max_c), self.fmt_temp(d.t_min_c));
                c.draw_text(&hl, fx, 171.0, cw, 16.0, 9.5, FontWeight::Normal, Align::Center, sub, true);
            }
        }
    }

    fn render_flyout(&self, c: &mut Canvas, snap: &ServiceSnapshot, w: f32, h: f32) {
        let wx = self.report(snap);
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(&wx.city_display), false, true, 4.0);
        c.draw_bitmap_fit(&wx.icon_key, 12.0, 30.0, 56.0, 46.0, false, 1.0);
        c.draw_text(
            &format!("{}  {}", self.fmt_temp(wx.temp_c), wx.condition_text),
            74.0,
            30.0,
            w - 86.0,
            24.0,
            14.5,
            FontWeight::Bold,
            Align::Left,
            c.pal.text_primary,
            c.is_dark(),
        );
        let details = format!(
            "Feels {}  •  Hum {}%  •  Wind {:.0} km/h",
            self.fmt_temp(wx.feels_c),
            wx.humidity,
            wx.wind_kph
        );
        c.draw_text(
            &details,
            74.0,
            56.0,
            w - 84.0,
            18.0,
            9.8,
            FontWeight::Normal,
            Align::Left,
            c.pal.text_secondary,
            c.is_dark(),
        );

        c.draw_line(10.0, 90.0, w - 10.0, 90.0, c.pal.divider, 1.0);
        if wx.forecast.is_empty() {
            c.draw_text(
                "3-Day Forecast loads once online",
                12.0,
                105.0,
                w - 24.0,
                30.0,
                11.0,
                FontWeight::Normal,
                Align::Center,
                c.pal.text_secondary,
                c.is_dark(),
            );
        } else {
            let col_w = (w - 24.0) / (wx.forecast.len().min(3) as f32);
            for (i, d) in wx.forecast.iter().take(3).enumerate() {
                let fx = 12.0 + (i as f32) * col_w;
                c.fill_rounded_rect(fx + 2.0, 98.0, col_w - 4.0, 82.0, 3.0, c.pal.surface_subtle);
                c.draw_text(&d.day_label, fx, 102.0, col_w, 16.0, 11.0, FontWeight::Bold, Align::Center, c.pal.text_primary, c.is_dark());
                c.draw_bitmap(&d.icon_key, fx + (col_w - 34.0) * 0.5, 118.0, 34.0, 34.0, 1.0);
                let hl = format!("{} / {}", self.fmt_temp(d.t_max_c), self.fmt_temp(d.t_min_c));
                c.draw_text(&hl, fx, 156.0, col_w, 18.0, 10.5, FontWeight::SemiBold, Align::Center, c.pal.text_secondary, c.is_dark());
            }
        }
    }
}
