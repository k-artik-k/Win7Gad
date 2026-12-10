use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::rss::{preset_feeds, RssFeed};
use crate::services::ServiceSnapshot;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct RssReaderGadget {
    url: String,
    scroll_idx: usize,
    selected_idx: usize,
    fetch_requested: bool,
}

impl RssReaderGadget {
    pub fn new() -> Self {
        Self {
            url: preset_feeds()[0].0.to_string(),
            scroll_idx: 0,
            selected_idx: 0,
            fetch_requested: false,
        }
    }

    fn feed<'a>(&self, snap: &'a ServiceSnapshot) -> Option<&'a RssFeed> {
        snap.rss_by_url.get(&self.url)
    }
}

impl Gadget for RssReaderGadget {
    fn id(&self) -> &'static str {
        "rss_reader"
    }
    fn name(&self) -> &'static str {
        "Feed Headlines"
    }
    fn description(&self) -> &'static str {
        "Windows 7 RSS & Atom news reader with scrollable headlines and story flyout."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "app_icon"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 148.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((224.0, 212.0))
    }
    fn has_flyout(&self) -> bool {
        true
    }
    fn flyout_size(&self) -> (f32, f32) {
        (300.0, 210.0)
    }
    fn tick_interval_ms(&self) -> u32 {
        30000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("preset").and_then(|v| v.as_str()) {
            if v != "custom" && v != self.url {
                self.url = v.to_string();
                self.fetch_requested = false;
                self.scroll_idx = 0;
            }
        }
        if let Some(v) = s.get("url").and_then(|v| v.as_str()) {
            let trimmed = v.trim();
            if !trimmed.is_empty() && trimmed != self.url {
                self.url = trimmed.to_string();
                self.fetch_requested = false;
                self.scroll_idx = 0;
            }
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("url".into(), Value::String(self.url.clone()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        let mut opts: Vec<(String, String)> = preset_feeds()
            .into_iter()
            .map(|(u, n)| (u.to_string(), n.to_string()))
            .collect();
        opts.push(("custom".into(), "Use Custom URL Below".into()));
        let cur_preset = if opts.iter().any(|(u, _)| u == &self.url) {
            self.url.clone()
        } else {
            "custom".to_string()
        };
        vec![
            SettingField {
                key: "preset".into(),
                label: "Preset Feed".into(),
                kind: SettingKind::Select { options: opts },
                value: Value::String(cur_preset),
            },
            SettingField {
                key: "url".into(),
                label: "Custom Feed URL".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.url.clone()),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        if !self.fetch_requested {
            self.fetch_requested = true;
            return GadgetAction::TriggerRssFetch(self.url.clone());
        }
        GadgetAction::None
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        if delta < 0 {
            self.scroll_idx = self.scroll_idx.saturating_add(1).min(11);
        } else {
            self.scroll_idx = self.scroll_idx.saturating_sub(1);
        }
        true
    }

    fn on_mouse_down(
        &mut self,
        pt: MousePoint,
        btn: MouseBtn,
        w: f32,
        h: f32,
        snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left {
            return GadgetAction::None;
        }
        if pt_in_rect(pt.x, pt.y, w - 26.0, 5.0, 20.0, 18.0) {
            return GadgetAction::TriggerRssFetch(self.url.clone());
        }
        let rows_vis = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 34.0) / (rows_vis as f32);
        if pt.y >= 26.0 {
            let rel = ((pt.y - 26.0) / row_h).floor() as usize;
            let item_idx = self.scroll_idx + rel;
            if let Some(feed) = self.feed(snap) {
                if item_idx < feed.items.len() {
                    self.selected_idx = item_idx;
                    return GadgetAction::OpenFlyout;
                }
            }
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
        let title = self
            .feed(snap)
            .map(|f| f.title.as_str())
            .unwrap_or("Headlines");
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(title), hovered, focused, 3.5);
        if hovered {
            c.draw_text("↻", w - 24.0, 4.0, 18.0, 18.0, 11.5, FontWeight::Bold, Align::Center, c.pal.accent_bright, c.is_dark());
        }

        let Some(feed) = self.feed(snap) else {
            c.draw_text("Loading feed...", 10.0, 42.0, w - 20.0, 24.0, 11.0, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
            return;
        };
        if feed.items.is_empty() {
            c.draw_text("Fetching RSS...", 10.0, 42.0, w - 20.0, 24.0, 11.0, FontWeight::Normal, Align::Center, c.pal.text_secondary, c.is_dark());
            return;
        }

        let rows_vis = if h > 180.0 { 6 } else { 4 };
        let row_h = (h - 32.0) / (rows_vis as f32);
        for (vi, item) in feed
            .items
            .iter()
            .skip(self.scroll_idx)
            .take(rows_vis)
            .enumerate()
        {
            let ry = 26.0 + (vi as f32) * row_h;
            c.fill_rounded_rect(7.0, ry + 1.0, w - 14.0, row_h - 3.0, 2.0, c.pal.surface_subtle);
            c.draw_text_wrap(
                &item.title,
                11.0,
                ry + 3.0,
                w - 22.0,
                row_h - 6.0,
                10.0,
                FontWeight::SemiBold,
                Align::Left,
                c.pal.text_primary,
                c.is_dark(),
            );
        }
    }

    fn render_flyout(&self, c: &mut Canvas, snap: &ServiceSnapshot, w: f32, h: f32) {
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Story Details"), false, true, 4.0);
        if let Some(item) = self.feed(snap).and_then(|f| f.items.get(self.selected_idx)) {
            c.draw_text_wrap(
                &item.title,
                12.0,
                30.0,
                w - 24.0,
                46.0,
                12.5,
                FontWeight::Bold,
                Align::Left,
                c.pal.text_primary,
                c.is_dark(),
            );
            let body = if item.summary.is_empty() {
                item.date.as_str()
            } else {
                item.summary.as_str()
            };
            c.draw_text_wrap(
                body,
                12.0,
                82.0,
                w - 24.0,
                h - 122.0,
                10.5,
                FontWeight::Normal,
                Align::Left,
                c.pal.text_secondary,
                c.is_dark(),
            );
            c.draw_aero_button(w - 132.0, h - 34.0, 118.0, 24.0, "Open in Browser", true, true);
        }
    }

    fn on_flyout_click(
        &mut self,
        pt: MousePoint,
        w: f32,
        h: f32,
        snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if pt_in_rect(pt.x, pt.y, w - 132.0, h - 34.0, 118.0, 24.0) {
            if let Some(url) = self
                .feed(snap)
                .and_then(|f| f.items.get(self.selected_idx))
                .map(|i| i.link.clone())
            {
                if !url.is_empty() {
                    return GadgetAction::OpenUrl(url);
                }
            }
        }
        GadgetAction::None
    }
}
