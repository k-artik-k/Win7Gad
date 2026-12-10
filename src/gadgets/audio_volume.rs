use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct AudioVolumeGadget {
    last_state: (u8, bool),
}

impl AudioVolumeGadget {
    pub fn new() -> Self {
        Self {
            last_state: (255, false),
        }
    }
}

impl Gadget for AudioVolumeGadget {
    fn id(&self) -> &'static str {
        "audio_volume"
    }
    fn name(&self) -> &'static str {
        "Audio Volume"
    }
    fn description(&self) -> &'static str {
        "Direct WASAPI master speaker volume slider, quick mute button, and scroll control."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 96.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((198.0, 114.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            audio: true,
            ..Default::default()
        }
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let cur = (snap.audio.volume_percent, snap.audio.muted);
        if cur != self.last_state {
            self.last_state = cur;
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
        _h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left {
            return GadgetAction::None;
        }
        if pt_in_rect(pt.x, pt.y, 10.0, 28.0, 32.0, 28.0) {
            return GadgetAction::ToggleMute;
        }
        // Slider track hit
        let sx = 12.0;
        let sw = w - 24.0;
        if pt.y >= 56.0 && pt.y <= 82.0 && pt.x >= sx - 4.0 && pt.x <= sx + sw + 4.0 {
            let pct = (((pt.x - sx) / sw) * 100.0).round().clamp(0.0, 100.0) as u8;
            return GadgetAction::SetVolume(pct);
        }
        GadgetAction::None
    }

    fn on_mouse_wheel(&mut self, delta: i32, _pt: MousePoint, _w: f32, _h: f32) -> bool {
        let cur = crate::services::audio::sample_audio().volume_percent as i32;
        let step = if delta > 0 { 4 } else { -4 };
        let next = (cur + step).clamp(0, 100) as u8;
        crate::services::audio::set_master_volume_percent(next);
        true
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Master Volume"), hovered, focused, 3.5);
        let muted = snap.audio.muted;
        let vol = snap.audio.volume_percent;

        // Mute button
        let mute_lbl = if muted { "🔇" } else { "🔊" };
        c.draw_aero_button(10.0, 30.0, 32.0, 24.0, mute_lbl, hovered, muted);

        let val_txt = if muted {
            "MUTED".to_string()
        } else {
            format!("{}%", vol)
        };
        c.draw_text(
            &val_txt,
            46.0,
            29.0,
            w - 56.0,
            26.0,
            18.0,
            FontWeight::Bold,
            Align::Right,
            if muted {
                rgba(255, 130, 120, 0.95)
            } else {
                c.pal.text_primary
            },
            c.is_dark(),
        );

        // Aero slider track
        let sx = 12.0;
        let sy = 64.0;
        let sw = w - 24.0;
        let frac = if muted { 0.0 } else { vol as f32 / 100.0 };
        c.draw_aero_progress_bar(
            sx,
            sy,
            sw,
            10.0,
            frac,
            rgba(76, 184, 255, 0.95),
            rgba(24, 112, 198, 0.95),
        );

        // Aero thumb knob
        let kx = sx + frac * (sw - 8.0) + 4.0;
        c.fill_circle(kx, sy + 5.0, 6.5, rgba(242, 248, 255, 0.98));
        c.draw_circle(kx, sy + 5.0, 6.5, rgba(46, 122, 200, 0.98), 1.4);

        c.draw_text(
            "Click bar or scroll wheel",
            8.0,
            h - 18.0,
            w - 16.0,
            14.0,
            8.8,
            FontWeight::Normal,
            Align::Center,
            c.pal.text_muted,
            c.is_dark(),
        );
    }
}
