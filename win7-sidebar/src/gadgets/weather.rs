use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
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
            unit: "F".to_string(),
            fetch_requested: false,
        }
    }

    fn report(&self, snap: &ServiceSnapshot) -> WeatherReport {
        let key = self.city.trim().to_lowercase();
        snap.weather_by_city.get(&key).cloned().unwrap_or_default()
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
        "View the current weather and extended forecast for locations around the world."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_weather"
    }
    fn default_size(&self) -> (f32, f32) {
        (264.0, 194.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((138.0, 72.0))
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
            self.unit = if v.eq_ignore_ascii_case("C") {
                "C".to_string()
            } else {
                "F".to_string()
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
                label: "Location / City".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.city.clone()),
            },
            SettingField {
                key: "unit".into(),
                label: "Temperature Unit".into(),
                kind: SettingKind::Select {
                    options: vec![
                        ("F".into(), "Fahrenheit (°F)".into()),
                        ("C".into(), "Celsius (°C)".into()),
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
        _pt: MousePoint,
        btn: MouseBtn,
        _w: f32,
        _h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn == MouseBtn::Left {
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
        _hovered: bool,
        _focused: bool,
    ) {
        let wx = self.report(snap);
        let is_wide = w > 200.0;

        if !is_wide {
            // Compact Windows 7 Weather (130x67)
            c.draw_bitmap(&wx.dock_bg_key, 0.0, 0.0, w, h, 1.0);
            let main_col = if wx.light_text {
                rgba(255, 255, 255, 0.96)
            } else {
                rgba(16, 28, 42, 0.96)
            };
            let sub_col = if wx.light_text {
                rgba(225, 238, 252, 0.90)
            } else {
                rgba(26, 48, 72, 0.90)
            };
            c.draw_text(
                &self.fmt_temp(wx.temp_c),
                56.0,
                8.0,
                w - 64.0,
                26.0,
                22.0,
                FontWeight::SemiBold,
                Align::Right,
                main_col,
                wx.light_text,
            );
            c.draw_text(
                &wx.city_display,
                56.0,
                34.0,
                w - 64.0,
                16.0,
                10.0,
                FontWeight::SemiBold,
                Align::Right,
                sub_col,
                wx.light_text,
            );
            c.draw_text(
                &wx.condition_text,
                56.0,
                48.0,
                w - 64.0,
                14.0,
                9.0,
                FontWeight::Normal,
                Align::Right,
                sub_col,
                wx.light_text,
            );
            return;
        }

        // Authentic Extended Windows 7 Weather (264x194 matching v2 weather.png)
        c.draw_bitmap(&wx.undock_bg_key, 0.0, 0.0, w, h, 1.0);

        let top_txt = if wx.light_text {
            rgba(255, 255, 255, 0.98)
        } else {
            rgba(16, 26, 38, 0.96)
        };
        let top_sub = if wx.light_text {
            rgba(224, 238, 254, 0.92)
        } else {
            rgba(20, 38, 56, 0.88)
        };

        // Top right temperature + condition + Hi-Lo + city
        c.draw_text(
            &self.fmt_temp(wx.temp_c),
            116.0,
            10.0,
            124.0,
            38.0,
            33.0,
            FontWeight::Normal,
            Align::Right,
            top_txt,
            wx.light_text,
        );
        c.draw_text(
            &wx.condition_text,
            110.0,
            49.0,
            130.0,
            16.0,
            11.0,
            FontWeight::Normal,
            Align::Right,
            top_txt,
            wx.light_text,
        );
        let hi_lo = format!(
            "{}  -  {}",
            self.fmt_temp(wx.t_high_c),
            self.fmt_temp(wx.t_low_c)
        );
        c.draw_text(
            &hi_lo,
            110.0,
            66.0,
            130.0,
            15.0,
            10.5,
            FontWeight::Normal,
            Align::Right,
            top_sub,
            wx.light_text,
        );
        c.draw_text(
            &wx.city_display,
            88.0,
            84.0,
            152.0,
            20.0,
            13.5,
            FontWeight::SemiBold,
            Align::Right,
            top_txt,
            wx.light_text,
        );

        // Bottom 3-day extended forecast strip inside translucent lower band
        let bot_white = rgba(255, 255, 255, 0.96);
        let bot_muted = rgba(220, 238, 255, 0.86);
        let col_x = [16.0, 94.0, 172.0];
        for (i, d) in wx.forecast.iter().take(3).enumerate() {
            let fx = col_x[i];
            if i > 0 {
                c.draw_bitmap("wx_div_v", fx - 6.0, 118.0, 2.0, 48.0, 0.65);
            }
            c.draw_text(&d.day_label, fx, 114.0, 34.0, 15.0, 10.5, FontWeight::Normal, Align::Left, bot_muted, true);
            c.draw_text(&self.fmt_temp(d.t_max_c), fx, 130.0, 34.0, 15.0, 10.8, FontWeight::SemiBold, Align::Left, bot_white, true);
            c.draw_text(&self.fmt_temp(d.t_min_c), fx, 146.0, 34.0, 15.0, 10.5, FontWeight::Normal, Align::Left, bot_muted, true);
            c.draw_bitmap_fit(&d.icon_key, fx + 28.0, 124.0, 42.0, 34.0, false, 1.0);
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
        let col_w = (w - 24.0) / (wx.forecast.len().clamp(1, 3) as f32);
        for (i, d) in wx.forecast.iter().take(3).enumerate() {
            let fx = 12.0 + (i as f32) * col_w;
            c.fill_rounded_rect(fx + 2.0, 98.0, col_w - 4.0, 82.0, 3.0, c.pal.surface_subtle);
            c.draw_text(&d.day_label, fx, 102.0, col_w, 16.0, 11.0, FontWeight::Bold, Align::Center, c.pal.text_primary, c.is_dark());
            c.draw_bitmap_fit(&d.icon_key, fx + (col_w - 38.0) * 0.5, 120.0, 38.0, 31.0, false, 1.0);
            let hl = format!("{} / {}", self.fmt_temp(d.t_max_c), self.fmt_temp(d.t_min_c));
            c.draw_text(&hl, fx, 156.0, col_w, 18.0, 10.5, FontWeight::SemiBold, Align::Center, c.pal.text_secondary, c.is_dark());
        }
    }
}
