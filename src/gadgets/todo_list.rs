use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TodoItem {
    text: String,
    done: bool,
}

pub struct TodoListGadget {
    items: Vec<TodoItem>,
    draft: String,
    typing: bool,
    scroll: usize,
}

impl TodoListGadget {
    pub fn new() -> Self {
        Self {
            items: vec![
                TodoItem {
                    text: "Review Windows Sidebar gadgets".into(),
                    done: true,
                },
                TodoItem {
                    text: "Clean up desktop shortcuts".into(),
                    done: false,
                },
                TodoItem {
                    text: "Commit Rust release".into(),
                    done: false,
                },
            ],
            draft: String::new(),
            typing: false,
            scroll: 0,
        }
    }
}

impl Gadget for TodoListGadget {
    fn id(&self) -> &'static str {
        "todo_list"
    }
    fn name(&self) -> &'static str {
        "To-Do List"
    }
    fn description(&self) -> &'static str {
        "Interactive Aero task checklist with inline creation, completion ticks, and auto-save."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 152.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((216.0, 206.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        60000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(val) = s.get("items") {
            if let Ok(parsed) = serde_json::from_value::<Vec<TodoItem>>(val.clone()) {
                self.items = parsed;
            }
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        if let Ok(v) = serde_json::to_value(&self.items) {
            m.insert("items".into(), v);
        }
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        if delta < 0 {
            if self.scroll + 1 < self.items.len() {
                self.scroll += 1;
            }
        } else {
            self.scroll = self.scroll.saturating_sub(1);
        }
        true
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
        if pt.y >= h - 27.0 {
            self.typing = true;
            return GadgetAction::Redraw;
        }
        self.typing = false;
        let max_rows = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 58.0) / (max_rows as f32);
        if pt.y >= 26.0 && pt.y < h - 29.0 {
            let idx = self.scroll + (((pt.y - 26.0) / row_h).floor() as usize);
            if idx < self.items.len() {
                if pt_in_rect(pt.x, pt.y, w - 24.0, 26.0 + ((idx - self.scroll) as f32) * row_h, 18.0, row_h) {
                    self.items.remove(idx);
                    self.scroll = self.scroll.min(self.items.len().saturating_sub(1));
                } else {
                    self.items[idx].done = !self.items[idx].done;
                }
                return GadgetAction::RedrawAndSave;
            }
        }
        GadgetAction::Redraw
    }

    fn on_char(&mut self, ch: char) -> GadgetAction {
        if !self.typing {
            return GadgetAction::None;
        }
        match ch {
            '\x08' => {
                self.draft.pop();
                GadgetAction::Redraw
            }
            '\r' => {
                let t = self.draft.trim().to_string();
                if !t.is_empty() {
                    self.items.push(TodoItem { text: t, done: false });
                    self.draft.clear();
                    return GadgetAction::RedrawAndSave;
                }
                GadgetAction::None
            }
            '\x1b' => {
                self.typing = false;
                GadgetAction::Redraw
            }
            c if !c.is_control() => {
                if self.draft.len() < 80 {
                    self.draft.push(c);
                }
                GadgetAction::Redraw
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
        let done_cnt = self.items.iter().filter(|i| i.done).count();
        let hdr = format!("To-Do ({}/{})", done_cnt, self.items.len());
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(&hdr), hovered, focused, 3.5);

        let max_rows = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 58.0) / (max_rows as f32);

        for (vi, item) in self.items.iter().skip(self.scroll).take(max_rows).enumerate() {
            let ry = 27.0 + (vi as f32) * row_h;
            c.fill_rounded_rect(7.0, ry + 1.0, w - 14.0, row_h - 3.0, 2.0, c.pal.surface_subtle);
            let chk = if item.done { "☑" } else { "☐" };
            c.draw_text(
                chk,
                9.0,
                ry,
                16.0,
                row_h,
                11.0,
                FontWeight::Bold,
                Align::Center,
                if item.done {
                    rgba(96, 218, 134, 0.96)
                } else {
                    c.pal.accent_bright
                },
                false,
            );
            let max_c = if w > 180.0 { 24 } else { 15 };
            let txt_fit = if item.text.chars().count() > max_c {
                let s: String = item.text.chars().take(max_c - 1).collect();
                format!("{}…", s.trim_end())
            } else {
                item.text.clone()
            };
            c.draw_text(
                &txt_fit,
                25.0,
                ry,
                w - if hovered { 44.0 } else { 32.0 },
                row_h,
                9.8,
                if item.done { FontWeight::Normal } else { FontWeight::SemiBold },
                Align::Left,
                if item.done { c.pal.text_muted } else { c.pal.text_primary },
                c.is_dark(),
            );
            if hovered {
                c.draw_text("✕", w - 22.0, ry, 14.0, row_h, 9.5, FontWeight::Bold, Align::Center, c.pal.text_muted, false);
            }
        }

        // Bottom Add box
        c.fill_rounded_rect(8.0, h - 25.0, w - 16.0, 19.0, 2.5, c.pal.meter_track);
        c.draw_rounded_rect(
            8.0,
            h - 25.0,
            w - 16.0,
            19.0,
            2.5,
            if self.typing && focused {
                c.pal.border_focus
            } else {
                c.pal.border_inner
            },
            1.0,
        );
        let box_txt = if self.typing && focused {
            format!("{}|", self.draft)
        } else if self.draft.is_empty() {
            "+ Type task & Enter".to_string()
        } else {
            self.draft.clone()
        };
        c.draw_text(
            &box_txt,
            12.0,
            h - 25.0,
            w - 24.0,
            19.0,
            9.5,
            FontWeight::Normal,
            Align::Left,
            if self.draft.is_empty() && !self.typing {
                c.pal.text_muted
            } else {
                c.pal.text_primary
            },
            false,
        );
    }
}
