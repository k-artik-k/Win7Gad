use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct StickyNotesGadget {
    text: String,
    color_idx: usize,
}

const NOTE_PALETTE: [(&str, (u8, u8, u8), (u8, u8, u8)); 5] = [
    ("Butter Yellow", (255, 248, 178), (242, 224, 116)),
    ("Soft Pink", (255, 214, 228), (240, 176, 200)),
    ("Mint Green", (212, 250, 214), (166, 228, 172)),
    ("Sky Blue", (206, 236, 255), (156, 206, 244)),
    ("Warm Ivory", (248, 248, 242), (222, 222, 212)),
];

impl StickyNotesGadget {
    pub fn new() -> Self {
        Self {
            text: "Click to type a note...\n- Call Mom\n- Finish Win7 build".to_string(),
            color_idx: 0,
        }
    }
}

impl Gadget for StickyNotesGadget {
    fn id(&self) -> &'static str {
        "sticky_notes"
    }
    fn name(&self) -> &'static str {
        "Sticky Notes"
    }
    fn description(&self) -> &'static str {
        "Tinted Aero sticky note with direct inline typing and 5 classic paper colors."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "app_icon"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 144.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((212.0, 198.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        60000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("text").and_then(|v| v.as_str()) {
            self.text = v.to_string();
        }
        if let Some(v) = s.get("color_idx").and_then(|v| v.as_u64()) {
            self.color_idx = (v as usize) % NOTE_PALETTE.len();
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("text".into(), Value::String(self.text.clone()));
        m.insert("color_idx".into(), Value::Number((self.color_idx as u64).into()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "color_idx".into(),
                label: "Note Color".into(),
                kind: SettingKind::Select {
                    options: NOTE_PALETTE
                        .iter()
                        .enumerate()
                        .map(|(i, (name, _, _))| (i.to_string(), (*name).to_string()))
                        .collect(),
                },
                value: Value::String(self.color_idx.to_string()),
            },
            SettingField {
                key: "text".into(),
                label: "Note Content".into(),
                kind: SettingKind::Text { multiline: true },
                value: Value::String(self.text.clone()),
            },
        ]
    }

    fn on_mouse_down(
        &mut self,
        pt: MousePoint,
        btn: MouseBtn,
        w: f32,
        _h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left {
            return GadgetAction::None;
        }
        for i in 0..NOTE_PALETTE.len() {
            let cx = 10.0 + (i as f32) * 16.0;
            if pt_in_rect(pt.x, pt.y, cx, 6.0, 14.0, 14.0) {
                self.color_idx = i;
                return GadgetAction::RedrawAndSave;
            }
        }
        if pt_in_rect(pt.x, pt.y, w - 24.0, 5.0, 18.0, 16.0) {
            self.text.clear();
            return GadgetAction::RedrawAndSave;
        }
        GadgetAction::Redraw
    }

    fn on_char(&mut self, ch: char) -> GadgetAction {
        match ch {
            '\x08' => {
                self.text.pop();
                GadgetAction::RedrawAndSave
            }
            '\r' => {
                self.text.push('\n');
                GadgetAction::RedrawAndSave
            }
            '\x1b' => GadgetAction::None,
            c if !c.is_control() => {
                if self.text.len() < 1200 {
                    self.text.push(c);
                }
                GadgetAction::RedrawAndSave
            }
            _ => GadgetAction::None,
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
        let (_, top_rgb, bot_rgb) = NOTE_PALETTE[self.color_idx % NOTE_PALETTE.len()];
        let top = rgba(top_rgb.0, top_rgb.1, top_rgb.2, 0.94);
        let bot = rgba(bot_rgb.0, bot_rgb.1, bot_rgb.2, 0.92);
        c.fill_gradient_v(2.0, 2.0, w - 4.0, h - 4.0, 3.0, top, bot);
        c.fill_rect(2.0, 2.0, w - 4.0, 22.0, rgba(0, 0, 0, 0.08));
        let border = if focused {
            rgba(54, 128, 214, 0.95)
        } else if hovered {
            rgba(255, 255, 255, 0.72)
        } else {
            rgba(140, 126, 86, 0.65)
        };
        c.draw_rounded_rect(2.0, 2.0, w - 4.0, h - 4.0, 3.0, border, if focused { 1.5 } else { 1.0 });

        for (i, (_, rgb, _)) in NOTE_PALETTE.iter().enumerate() {
            let cx = 15.0 + (i as f32) * 16.0;
            c.fill_circle(cx, 13.0, 5.0, rgba(rgb.0, rgb.1, rgb.2, 1.0));
            c.draw_circle(
                cx,
                13.0,
                5.0,
                if i == self.color_idx {
                    rgba(40, 40, 40, 0.95)
                } else {
                    rgba(90, 90, 90, 0.55)
                },
                if i == self.color_idx { 1.5 } else { 0.8 },
            );
        }
        if hovered || focused {
            c.draw_text("✕", w - 22.0, 5.0, 16.0, 16.0, 10.0, FontWeight::Bold, Align::Center, rgba(70, 55, 35, 0.8), false);
        }

        let display = if focused {
            format!("{}|", self.text)
        } else if self.text.is_empty() {
            "Click & type note...".to_string()
        } else {
            self.text.clone()
        };
        let col = if self.text.is_empty() && !focused {
            rgba(95, 85, 65, 0.65)
        } else {
            rgba(38, 32, 24, 0.96)
        };
        c.draw_text_wrap(&display, 9.0, 28.0, w - 18.0, h - 34.0, 11.0, FontWeight::Normal, Align::Left, col, false);
    }
}
