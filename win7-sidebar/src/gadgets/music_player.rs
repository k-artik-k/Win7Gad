use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct MusicPlayerGadget {
    last_sig: (bool, bool, String),
}

impl MusicPlayerGadget {
    pub fn new() -> Self {
        Self {
            last_sig: (false, false, String::new()),
        }
    }
}

impl Gadget for MusicPlayerGadget {
    fn id(&self) -> &'static str {
        "music_player"
    }
    fn name(&self) -> &'static str {
        "Music Controls"
    }
    fn description(&self) -> &'static str {
        "WinRT media session card with Now Playing metadata and Play/Pause/Skip controls."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 114.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((212.0, 134.0))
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
        let by = h - 32.0;
        let bw = (w - 28.0) / 3.0;
        if pt_in_rect(pt.x, pt.y, 10.0, by, bw, 24.0) {
            return GadgetAction::MediaPrev;
        }
        if pt_in_rect(pt.x, pt.y, 14.0 + bw, by, bw, 24.0) {
            return GadgetAction::MediaPlayPause;
        }
        if pt_in_rect(pt.x, pt.y, 18.0 + bw * 2.0, by, bw, 24.0) {
            return GadgetAction::MediaNext;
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
        let hdr = if snap.media.source_app.is_empty() {
            "Media Player"
        } else {
            snap.media.source_app.as_str()
        };
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(hdr), hovered, focused, 3.5);

        if snap.media.active {
            let title = if snap.media.title.is_empty() {
                "Playing Media"
            } else {
                snap.media.title.as_str()
            };
            let artist = if snap.media.artist.is_empty() {
                "Windows Media Session"
            } else {
                snap.media.artist.as_str()
            };
            c.draw_text("🎵", 10.0, 30.0, 22.0, 22.0, 15.0, FontWeight::Bold, Align::Center, c.pal.accent_bright, c.is_dark());
            c.draw_text(title, 34.0, 29.0, w - 42.0, 18.0, 11.0, FontWeight::Bold, Align::Left, c.pal.text_primary, c.is_dark());
            c.draw_text(artist, 34.0, 47.0, w - 42.0, 16.0, 9.8, FontWeight::Normal, Align::Left, c.pal.text_secondary, c.is_dark());
        } else {
            c.draw_text("No Active Audio", 10.0, 34.0, w - 20.0, 18.0, 11.0, FontWeight::SemiBold, Align::Center, c.pal.text_secondary, c.is_dark());
            c.draw_text("Spotify / Chrome / VLC", 10.0, 52.0, w - 20.0, 14.0, 9.2, FontWeight::Normal, Align::Center, c.pal.text_muted, c.is_dark());
        }

        let by = h - 32.0;
        let bw = (w - 28.0) / 3.0;
        c.draw_aero_button(10.0, by, bw, 23.0, "⏮", hovered, false);
        c.draw_aero_button(
            14.0 + bw,
            by,
            bw,
            23.0,
            if snap.media.is_playing { "❚❚" } else { "▶" },
            hovered,
            true,
        );
        c.draw_aero_button(18.0 + bw * 2.0, by, bw, 23.0, "⏭", hovered, false);
    }
}
