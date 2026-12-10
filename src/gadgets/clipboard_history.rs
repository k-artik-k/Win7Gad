use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct ClipboardHistoryGadget {
    scroll: usize,
    last_copied_idx: Option<usize>,
    last_len: usize,
    last_top: String,
}

impl ClipboardHistoryGadget {
    pub fn new() -> Self {
        Self {
            scroll: 0,
            last_copied_idx: None,
            last_len: 0,
            last_top: String::new(),
        }
    }
}

impl Gadget for ClipboardHistoryGadget {
    fn id(&self) -> &'static str {
        "clipboard_history"
    }
    fn name(&self) -> &'static str {
        "Clipboard History"
    }
    fn description(&self) -> &'static str {
        "Win32 live clipboard listener with scrollable snippets; click any entry to copy."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 148.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((218.0, 206.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        3000
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let top = snap.clipboard.front().map(|e| e.text.clone()).unwrap_or_default();
        if snap.clipboard.len() != self.last_len || top != self.last_top {
            self.last_len = snap.clipboard.len();
            self.last_top = top;
            self.last_copied_idx = None;
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        if delta < 0 {
            self.scroll = self.scroll.saturating_add(1).min(20);
        } else {
            self.scroll = self.scroll.saturating_sub(1);
        }
        true
    }

    fn on_mouse_down(
        &mut self,
        pt: MousePoint,
        btn: MouseBtn,
        _w: f32,
        h: f32,
        snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left || pt.y < 26.0 {
            return GadgetAction::None;
        }
        let max_rows = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 32.0) / (max_rows as f32);
        let idx = self.scroll + (((pt.y - 26.0) / row_h).floor() as usize);
        if let Some(entry) = snap.clipboard.get(idx) {
            self.last_copied_idx = Some(idx);
            return GadgetAction::CopyToClipboard(entry.text.clone());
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
        let hdr = format!("Clipboard ({})", snap.clipboard.len());
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(&hdr), hovered, focused, 3.5);

        if snap.clipboard.is_empty() {
            c.draw_text_wrap(
                "Copy any text (Ctrl+C) in Windows to populate history.",
                12.0,
                42.0,
                w - 24.0,
                50.0,
                10.0,
                FontWeight::Normal,
                Align::Center,
                c.pal.text_secondary,
                c.is_dark(),
            );
            return;
        }

        let max_rows = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 32.0) / (max_rows as f32);
        let start = self.scroll.min(snap.clipboard.len().saturating_sub(1));

        for (vi, ent) in snap.clipboard.iter().skip(start).take(max_rows).enumerate() {
            let abs_idx = start + vi;
            let ry = 26.0 + (vi as f32) * row_h;
            let bg = if self.last_copied_idx == Some(abs_idx) {
                rgba(48, 136, 224, 0.35)
            } else {
                c.pal.surface_subtle
            };
            c.fill_rounded_rect(7.0, ry + 1.0, w - 14.0, row_h - 3.0, 2.0, bg);
            let single = ent.text.replace(['\r', '\n'], " ");
            c.draw_text(&single, 11.0, ry + 2.0, w - 22.0, 14.0, 9.8, FontWeight::SemiBold, Align::Left, c.pal.text_primary, c.is_dark());
            let sub = if self.last_copied_idx == Some(abs_idx) {
                "Copied!"
            } else {
                ent.timestamp.as_str()
            };
            c.draw_text(sub, 11.0, ry + 14.0, w - 22.0, 12.0, 8.2, FontWeight::Normal, Align::Left, c.pal.text_muted, c.is_dark());
        }
    }
}
