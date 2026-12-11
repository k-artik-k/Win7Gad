use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct MediaCenterGadget {
    last_sig: (bool, bool, String),
}

impl MediaCenterGadget {
    pub fn new() -> Self {
        Self {
            last_sig: (false, false, String::new()),
        }
    }
}

impl Gadget for MediaCenterGadget {
    fn id(&self) -> &'static str {
        "media_center"
    }
    fn name(&self) -> &'static str {
        "Windows Media Center"
    }
    fn description(&self) -> &'static str {
        "Quick-launch TV, music, and media playback using Windows Aero Media Center styling."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_mediacenter"
    }
    fn default_size(&self) -> (f32, f32) {
        (224.0, 124.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((134.0, 132.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            media: true,
            ..Default::default()
        }
    }
    fn tick_interval_ms(&self) -> u32 {
        2000
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let sig = (
            snap.media.active,
            snap.media.is_playing,
            snap.media.title.clone(),
        );
        if sig != self.last_sig {
            self.last_sig = sig;
            GadgetAction::Redraw
        } else {
            GadgetAction::None
        }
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
        if pt_in_rect(pt.x, pt.y, w * 0.5 - 24.0, h * 0.5 - 24.0, 48.0, 48.0) {
            return GadgetAction::MediaPlayPause;
        }
        if pt.x < w * 0.35 && pt.y > h - 34.0 {
            return GadgetAction::MediaPrev;
        }
        if pt.x > w * 0.65 && pt.y > h - 34.0 {
            return GadgetAction::MediaNext;
        }
        GadgetAction::MediaPlayPause
    }

    fn render(
        &self,
        c: &mut Canvas,
        snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        _focused: bool,
    ) {
        let is_wide = w > 180.0;
        if is_wide {
            c.draw_bitmap("mce_quicklaunch", 0.0, 0.0, w, h, 1.0);
            c.fill_rounded_rect(4.0, h - 26.0, w - 8.0, 22.0, 3.0, rgba(8, 16, 30, 0.56));
            c.draw_bitmap("mce_logo", (w - 48.0) * 0.5, 18.0, 48.0, 48.0, 0.98);
            c.draw_bitmap_fit("mce_wordmark", (w - 142.0) * 0.5, h - 21.0, 142.0, 12.0, false, 0.96);
            if hovered {
                c.fill_rounded_rect(4.0, 4.0, w - 8.0, h - 8.0, 4.0, rgba(255, 255, 255, 0.08));
                c.draw_bitmap("mce_play", (w - 22.0) * 0.5, 31.0, 22.0, 22.0, 0.94);
            }
        } else {
            c.draw_bitmap("mce_main_bg", 0.0, 0.0, w, h, 1.0);
            c.fill_rounded_rect(4.0, 4.0, w - 8.0, h - 8.0, 4.0, rgba(8, 20, 40, if hovered { 0.36 } else { 0.22 }));
            c.draw_bitmap("mce_logo", (w - 42.0) * 0.5, 22.0, 42.0, 42.0, 0.96);
            c.draw_bitmap_fit("mce_wordmark", 16.0, h - 24.0, w - 32.0, 12.0, false, 0.95);
            if hovered || snap.media.active {
                c.draw_bitmap("mce_play", (w - 22.0) * 0.5, h - 48.0, 22.0, 22.0, 0.96);
            }
        }

        if snap.media.active {
            let line = if snap.media.title.is_empty() {
                "Now Playing"
            } else {
                &snap.media.title
            };
            c.fill_rounded_rect(10.0, h - 28.0, w - 20.0, 18.0, 3.0, rgba(8, 16, 28, 0.78));
            c.draw_text(line, 14.0, h - 28.0, w - 28.0, 18.0, 10.0, FontWeight::SemiBold, Align::Center, rgba(255, 255, 255, 0.98), true);
        }
    }
}
