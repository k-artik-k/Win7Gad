use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct BatteryGadget {
    last_state: (bool, bool, bool, u8, Option<u32>),
}

impl BatteryGadget {
    pub fn new() -> Self {
        Self {
            last_state: (false, false, false, 255, None),
        }
    }
}

impl Gadget for BatteryGadget {
    fn id(&self) -> &'static str {
        "battery"
    }
    fn name(&self) -> &'static str {
        "Battery & Power"
    }
    fn description(&self) -> &'static str {
        "Win32 battery level, charging state, AC adapter indicator, and runtime estimate."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 108.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((196.0, 134.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            battery: true,
            ..Default::default()
        }
    }
    fn tick_interval_ms(&self) -> u32 {
        4000
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let b = &snap.battery;
        let k = (b.present, b.ac_online, b.charging, b.percent, b.remaining_secs);
        if k != self.last_state {
            self.last_state = k;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Power"), hovered, focused, 3.5);
        let b = &snap.battery;

        if !b.present {
            c.draw_text("AC Mains", 10.0, 34.0, w - 20.0, 24.0, 16.0, FontWeight::Bold, Align::Center, c.pal.accent_bright, c.is_dark());
            c.draw_text("Desktop Power Online", 10.0, 62.0, w - 20.0, 20.0, 10.5, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
            return;
        }

        // Vista-style horizontal glass battery graphic on left
        let bx = 14.0;
        let by = 34.0;
        let bw = 46.0;
        let bh = 24.0;
        c.fill_rounded_rect(bx, by, bw, bh, 3.0, c.pal.meter_track);
        c.draw_rounded_rect(bx, by, bw, bh, 3.0, c.pal.border_inner, 1.2);
        c.fill_rect(bx + bw, by + 6.0, 3.5, bh - 12.0, c.pal.border_inner);

        let (top_col, bot_col) = if b.percent <= 15 && !b.ac_online {
            (rgba(255, 110, 96, 0.95), rgba(190, 42, 34, 0.95))
        } else if b.percent <= 40 && !b.ac_online {
            (rgba(255, 204, 86, 0.95), rgba(210, 140, 20, 0.95))
        } else {
            (rgba(116, 232, 134, 0.95), rgba(38, 168, 66, 0.95))
        };
        let fill_w = ((bw - 6.0) * (b.percent as f32 / 100.0)).max(2.0);
        c.fill_gradient_v(bx + 3.0, by + 3.0, fill_w, bh - 6.0, 1.5, top_col, bot_col);
        c.fill_rect(bx + 3.0, by + 3.0, fill_w, 7.0, rgba(255, 255, 255, 0.28));

        let pct_txt = format!("{}%", b.percent);
        c.draw_text(&pct_txt, bx + bw + 10.0, 31.0, w - bx - bw - 18.0, 28.0, 21.0, FontWeight::Bold, Align::Right, c.pal.text_primary, c.is_dark());

        let status = if b.charging {
            "⚡ Charging on AC".to_string()
        } else if b.ac_online {
            "Plugged in, Fully Charged".to_string()
        } else {
            "On Battery Power".to_string()
        };
        c.draw_text(&status, 10.0, 66.0, w - 20.0, 16.0, 10.5, FontWeight::SemiBold, Align::Center, c.pal.text_primary, c.is_dark());

        let rem_str = match b.remaining_secs {
            Some(secs) if !b.ac_online && secs > 0 => {
                let hrs = secs / 3600;
                let mins = (secs % 3600) / 60;
                format!("Est: {}h {:02}m remaining", hrs, mins)
            }
            _ => {
                if b.ac_online {
                    "Balanced Power Plan".to_string()
                } else {
                    "Estimating runtime...".to_string()
                }
            }
        };
        c.draw_text(&rem_str, 10.0, h - 22.0, w - 20.0, 16.0, 9.5, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
    }
}
