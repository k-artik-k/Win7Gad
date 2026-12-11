use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::rss::{preset_feeds, RssFeed};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct RssReaderGadget {
    url: String,
    page_offset: usize,
    selected_idx: usize,
    hover_row: Option<usize>,
    fetch_requested: bool,
}

impl RssReaderGadget {
    pub fn new() -> Self {
        Self {
            url: preset_feeds()[0].0.to_string(),
            page_offset: 0,
            selected_idx: 0,
            hover_row: None,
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
        "Track breaking news, sports, and entertainment from RSS feeds."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_rss"
    }
    fn default_size(&self) -> (f32, f32) {
        (296.0, 232.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((142.0, 188.0))
    }
    fn has_flyout(&self) -> bool {
        true
    }
    fn flyout_size(&self) -> (f32, f32) {
        (303.0, 225.0)
    }
    fn tick_interval_ms(&self) -> u32 {
        30000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("preset").and_then(|v| v.as_str()) {
            if v != "custom" && v != self.url {
                self.url = v.to_string();
                self.fetch_requested = false;
                self.page_offset = 0;
            }
        }
        if let Some(v) = s.get("url").and_then(|v| v.as_str()) {
            let trimmed = v.trim();
            if !trimmed.is_empty() && trimmed != self.url {
                self.url = trimmed.to_string();
                self.fetch_requested = false;
                self.page_offset = 0;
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

    fn on_mouse_move(&mut self, pt: MousePoint, _w: f32, h: f32) -> bool {
        let old = self.hover_row;
        if pt.y >= 16.0 && pt.y <= h - 36.0 {
            let row_h = (h - 54.0) / 4.0;
            let rel = ((pt.y - 16.0) / row_h).floor() as usize;
            self.hover_row = if rel < 4 { Some(rel) } else { None };
        } else {
            self.hover_row = None;
        }
        self.hover_row != old
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        if delta < 0 {
            self.page_offset = (self.page_offset + 4).min(12);
        } else {
            self.page_offset = self.page_offset.saturating_sub(4);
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
        let nav_x = (w - 14.0 - 78.0) * 0.5;
        let nav_y = h - 33.0;
        if pt_in_rect(pt.x, pt.y, nav_x, nav_y, 24.0, 22.0) {
            self.page_offset = self.page_offset.saturating_sub(4);
            return GadgetAction::Redraw;
        }
        if pt_in_rect(pt.x, pt.y, nav_x + 54.0, nav_y, 24.0, 22.0) {
            let max_off = self.feed(snap).map(|f| f.items.len().saturating_sub(1)).unwrap_or(0);
            if self.page_offset + 4 <= max_off {
                self.page_offset += 4;
            }
            return GadgetAction::Redraw;
        }
        let row_h = (h - 54.0) / 4.0;
        if pt.y >= 16.0 && pt.y < nav_y - 2.0 {
            let rel = ((pt.y - 16.0) / row_h).floor() as usize;
            let idx = self.page_offset + rel;
            if let Some(feed) = self.feed(snap) {
                if idx < feed.items.len() {
                    self.selected_idx = idx;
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
        _hovered: bool,
        _focused: bool,
    ) {
        let is_wide = w > 200.0;
        let bg_key = if is_wide {
            "rss_back_undock"
        } else {
            "rss_back_dock"
        };
        c.draw_bitmap(bg_key, 0.0, 0.0, w, h, 1.0);

        let items = self.feed(snap).map(|f| &f.items[..]).unwrap_or(&[]);
        let feed_title = self
            .feed(snap)
            .map(|f| f.title.as_str())
            .unwrap_or("Headlines");

        let rows_vis = 4usize;
        let top_y = 14.0;
        let pad_l = 16.0;
        let pad_r = if is_wide { 30.0 } else { 20.0 };
        let inner_w = (w - pad_l - pad_r).max(80.0);
        let list_h = h - 52.0;
        let row_h = list_h / (rows_vis as f32);
        let total = items.len();
        let start = if total == 0 {
            0
        } else {
            self.page_offset.min(total - 1)
        };

        for vi in 0..rows_vis {
            let ry = top_y + (vi as f32) * row_h;
            if let Some(item) = items.get(start + vi) {
                if self.hover_row == Some(vi) {
                    let hov_k = if is_wide {
                        "rss_hover_float"
                    } else {
                        "rss_hover_dock"
                    };
                    c.draw_bitmap(hov_k, 14.0, ry, inner_w + 4.0, row_h - 2.0, 0.92);
                }
                c.draw_text_wrap(
                    &item.title,
                    pad_l,
                    ry + 1.0,
                    inner_w,
                    26.0,
                    if is_wide { 10.2 } else { 9.5 },
                    FontWeight::Bold,
                    Align::Left,
                    rgba(255, 255, 255, 0.98),
                    true,
                );
                let meta_left = if is_wide { feed_title } else { "" };
                let date_str = if item.date.is_empty() { "Today" } else { &item.date };
                if !meta_left.is_empty() {
                    c.draw_text(
                        meta_left,
                        pad_l,
                        ry + 28.0,
                        inner_w * 0.62,
                        14.0,
                        9.0,
                        FontWeight::Normal,
                        Align::Left,
                        rgba(176, 196, 224, 0.78),
                        false,
                    );
                }
                c.draw_text(
                    date_str,
                    pad_l,
                    ry + 28.0,
                    inner_w,
                    14.0,
                    9.0,
                    FontWeight::Normal,
                    Align::Right,
                    rgba(176, 196, 224, 0.78),
                    false,
                );
            }
            if vi < rows_vis - 1 {
                c.draw_line(pad_l, ry + row_h - 1.0, w - pad_r + 4.0, ry + row_h - 1.0, rgba(255, 255, 255, 0.14), 1.0);
            }
        }

        // Authentic bottom pill nav bar ("navBack.png" + up/down arrows + "1-4")
        let nav_x = (w - 14.0 - 78.0) * 0.5;
        let nav_y = h - 32.0;
        c.draw_bitmap("rss_nav_bg", nav_x, nav_y, 78.0, 20.0, 1.0);
        c.draw_bitmap(
            if start > 0 { "rss_up_on" } else { "rss_up_off" },
            nav_x + 4.0,
            nav_y + 2.0,
            16.0,
            16.0,
            1.0,
        );
        let end_idx = (start + rows_vis).min(total);
        let range_lbl = if total == 0 {
            "0-0".to_string()
        } else {
            format!("{}-{}", start + 1, end_idx)
        };
        c.draw_text(
            &range_lbl,
            nav_x + 18.0,
            nav_y + 1.0,
            42.0,
            18.0,
            10.0,
            FontWeight::SemiBold,
            Align::Center,
            rgba(240, 246, 255, 0.95),
            false,
        );
        c.draw_bitmap(
            if start + rows_vis < total {
                "rss_down_on"
            } else {
                "rss_down_off"
            },
            nav_x + 58.0,
            nav_y + 2.0,
            16.0,
            16.0,
            1.0,
        );
    }

    fn render_flyout(&self, c: &mut Canvas, snap: &ServiceSnapshot, w: f32, h: f32) {
        c.draw_bitmap("rss_flyout_bg", 0.0, 0.0, w, h, 1.0);
        if let Some(item) = self.feed(snap).and_then(|f| f.items.get(self.selected_idx)) {
            c.draw_text_wrap(
                &item.title,
                16.0,
                16.0,
                w - 32.0,
                46.0,
                12.5,
                FontWeight::Bold,
                Align::Left,
                rgba(255, 255, 255, 0.98),
                true,
            );
            c.draw_line(16.0, 64.0, w - 16.0, 64.0, rgba(255, 255, 255, 0.16), 1.0);
            let body = if item.summary.is_empty() {
                item.date.as_str()
            } else {
                item.summary.as_str()
            };
            c.draw_text_wrap(
                body,
                16.0,
                72.0,
                w - 32.0,
                h - 114.0,
                10.8,
                FontWeight::Normal,
                Align::Left,
                rgba(220, 234, 248, 0.92),
                true,
            );
            c.draw_aero_button(w - 134.0, h - 38.0, 118.0, 24.0, "Open in Browser", true, true);
        }
    }

    fn on_flyout_click(
        &mut self,
        pt: MousePoint,
        w: f32,
        h: f32,
        snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if pt_in_rect(pt.x, pt.y, w - 134.0, h - 38.0, 118.0, 24.0) {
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
