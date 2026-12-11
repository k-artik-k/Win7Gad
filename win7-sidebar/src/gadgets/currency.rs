use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::currency::currency_choices;
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct CurrencyGadget {
    amount_str: String,
    from_curr: String,
    to_curr1: String,
    to_curr2: String,
    fetch_requested: bool,
}

impl CurrencyGadget {
    pub fn new() -> Self {
        Self {
            amount_str: "100".to_string(),
            from_curr: "USD".to_string(),
            to_curr1: "EUR".to_string(),
            to_curr2: "INR".to_string(),
            fetch_requested: false,
        }
    }

    fn amount(&self) -> f64 {
        self.amount_str.trim().parse::<f64>().unwrap_or(1.0).max(0.0)
    }
}

impl Gadget for CurrencyGadget {
    fn id(&self) -> &'static str {
        "currency"
    }
    fn name(&self) -> &'static str {
        "Currency"
    }
    fn description(&self) -> &'static str {
        "Convert currency exchange rates around the world in real time."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_currency"
    }
    fn default_size(&self) -> (f32, f32) {
        (254.0, 171.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((138.0, 88.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        30000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("amount").and_then(|v| v.as_str()) {
            let clean: String = v.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
            if !clean.is_empty() {
                self.amount_str = clean;
            }
        }
        if let Some(v) = s.get("from_curr").and_then(|v| v.as_str()) {
            self.from_curr = v.to_uppercase();
        }
        if let Some(v) = s.get("to_curr1").and_then(|v| v.as_str()) {
            self.to_curr1 = v.to_uppercase();
        }
        if let Some(v) = s.get("to_curr2").and_then(|v| v.as_str()) {
            self.to_curr2 = v.to_uppercase();
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("amount".into(), Value::String(self.amount_str.clone()));
        m.insert("from_curr".into(), Value::String(self.from_curr.clone()));
        m.insert("to_curr1".into(), Value::String(self.to_curr1.clone()));
        m.insert("to_curr2".into(), Value::String(self.to_curr2.clone()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        let opts: Vec<(String, String)> = currency_choices()
            .into_iter()
            .map(|(c, l)| (c.to_string(), l.to_string()))
            .collect();
        vec![
            SettingField {
                key: "amount".into(),
                label: "Amount".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.amount_str.clone()),
            },
            SettingField {
                key: "from_curr".into(),
                label: "From Currency".into(),
                kind: SettingKind::Select { options: opts.clone() },
                value: Value::String(self.from_curr.clone()),
            },
            SettingField {
                key: "to_curr1".into(),
                label: "Convert To #1".into(),
                kind: SettingKind::Select { options: opts.clone() },
                value: Value::String(self.to_curr1.clone()),
            },
            SettingField {
                key: "to_curr2".into(),
                label: "Convert To #2".into(),
                kind: SettingKind::Select { options: opts },
                value: Value::String(self.to_curr2.clone()),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        if !self.fetch_requested {
            self.fetch_requested = true;
            return GadgetAction::TriggerFxFetch;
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
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
    }

    fn on_char(&mut self, ch: char) -> GadgetAction {
        match ch {
            '\x08' => {
                self.amount_str.pop();
                if self.amount_str.is_empty() {
                    self.amount_str.push('0');
                }
                GadgetAction::RedrawAndSave
            }
            c if c.is_ascii_digit() || (c == '.' && !self.amount_str.contains('.')) => {
                if self.amount_str == "0" && c != '.' {
                    self.amount_str.clear();
                }
                if self.amount_str.len() < 10 {
                    self.amount_str.push(c);
                }
                GadgetAction::RedrawAndSave
            }
            _ => GadgetAction::None,
        }
    }

    fn render(
        &self,
        c: &mut Canvas,
        snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        _hovered: bool,
        focused: bool,
    ) {
        let amt = self.amount();
        let val1 = snap.fx.convert(amt, &self.from_curr, &self.to_curr1);
        let val2 = snap.fx.convert(amt, &self.from_curr, &self.to_curr2);
        let is_wide = w > 200.0;

        if !is_wide {
            c.draw_bitmap("curr_dock", 0.0, 0.0, w, h, 1.0);
            c.draw_text(
                &format!("{} {}", self.amount_str, self.from_curr),
                12.0,
                14.0,
                w - 24.0,
                20.0,
                11.0,
                FontWeight::SemiBold,
                Align::Left,
                rgba(48, 36, 12, 0.94),
                false,
            );
            c.draw_text(
                &format!("{:.2} {}", val1, self.to_curr1),
                12.0,
                40.0,
                w - 24.0,
                24.0,
                15.0,
                FontWeight::Bold,
                Align::Right,
                rgba(28, 22, 8, 0.98),
                false,
            );
            return;
        }

        c.draw_bitmap("curr_undock_2", 0.0, 0.0, w, h, 1.0);

        let dark_ink = rgba(36, 26, 8, 0.96);
        let muted_ink = rgba(70, 52, 16, 0.88);
        let left_x = 14.0;
        let box_w = w - 40.0;
        c.draw_text("Currency", left_x, 12.0, 110.0, 20.0, 12.0, FontWeight::Bold, Align::Left, dark_ink, false);
        c.draw_text(
            if snap.fx.live { "Live FX" } else { "Cached FX" },
            left_x + box_w - 78.0,
            12.0,
            78.0,
            18.0,
            9.5,
            FontWeight::SemiBold,
            Align::Right,
            muted_ink,
            false,
        );

        // Editable From Input strip
        c.fill_rounded_rect(left_x, 42.0, box_w, 28.0, 2.5, rgba(255, 250, 226, 0.84));
        c.draw_rounded_rect(
            left_x,
            42.0,
            box_w,
            28.0,
            2.5,
            if focused {
                rgba(48, 120, 210, 0.95)
            } else {
                rgba(130, 102, 28, 0.72)
            },
            1.2,
        );
        let disp_amt = if focused {
            format!("{}|", self.amount_str)
        } else {
            self.amount_str.clone()
        };
        c.draw_text(&disp_amt, left_x + 8.0, 42.0, 120.0, 28.0, 14.0, FontWeight::Bold, Align::Left, dark_ink, false);
        c.draw_text(&self.from_curr, left_x + box_w - 66.0, 42.0, 58.0, 28.0, 12.0, FontWeight::Bold, Align::Right, dark_ink, false);

        // Converted Row 1
        c.fill_rounded_rect(left_x, 80.0, box_w, 32.0, 2.5, rgba(255, 252, 236, 0.72));
        c.draw_text(&self.to_curr1, left_x + 8.0, 80.0, 54.0, 32.0, 12.0, FontWeight::Bold, Align::Left, muted_ink, false);
        c.draw_text(&format!("{:.2}", val1), left_x + 62.0, 80.0, box_w - 70.0, 32.0, 15.5, FontWeight::Bold, Align::Right, dark_ink, false);

        // Converted Row 2
        c.fill_rounded_rect(left_x, 118.0, box_w, 32.0, 2.5, rgba(255, 252, 236, 0.72));
        c.draw_text(&self.to_curr2, left_x + 8.0, 118.0, 54.0, 32.0, 12.0, FontWeight::Bold, Align::Left, muted_ink, false);
        c.draw_text(&format!("{:.2}", val2), left_x + 62.0, 118.0, box_w - 70.0, 32.0, 15.5, FontWeight::Bold, Align::Right, dark_ink, false);
    }
}
