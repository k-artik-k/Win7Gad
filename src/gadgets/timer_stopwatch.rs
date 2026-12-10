use std::collections::HashMap;
use std::time::{Duration, Instant};
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};
use crate::win32::sound::play_notify_sound;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Stopwatch,
    Timer,
}

pub struct TimerStopwatchGadget {
    mode: Mode,
    running: bool,
    started_at: Option<Instant>,
    sw_accum_ms: u64,
    timer_total_secs: u64,
    timer_rem_ms: u64,
    finished_flash: bool,
}

impl TimerStopwatchGadget {
    pub fn new() -> Self {
        Self {
            mode: Mode::Stopwatch,
            running: false,
            started_at: None,
            sw_accum_ms: 0,
            timer_total_secs: 300,
            timer_rem_ms: 300_000,
            finished_flash: false,
        }
    }

    fn current_sw_ms(&self) -> u64 {
        let live = if self.running && self.mode == Mode::Stopwatch {
            self.started_at
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0)
        } else {
            0
        };
        self.sw_accum_ms + live
    }

    fn current_timer_ms(&self) -> u64 {
        if self.running && self.mode == Mode::Timer {
            let elapsed = self
                .started_at
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0);
            self.timer_rem_ms.saturating_sub(elapsed)
        } else {
            self.timer_rem_ms
        }
    }

    fn toggle_run(&mut self) {
        self.finished_flash = false;
        if self.running {
            let el = self
                .started_at
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0);
            match self.mode {
                Mode::Stopwatch => self.sw_accum_ms += el,
                Mode::Timer => self.timer_rem_ms = self.timer_rem_ms.saturating_sub(el),
            }
            self.running = false;
            self.started_at = None;
        } else {
            if self.mode == Mode::Timer && self.timer_rem_ms == 0 {
                self.timer_rem_ms = self.timer_total_secs * 1000;
            }
            self.running = true;
            self.started_at = Some(Instant::now());
        }
    }

    fn reset(&mut self) {
        self.running = false;
        self.started_at = None;
        self.finished_flash = false;
        match self.mode {
            Mode::Stopwatch => self.sw_accum_ms = 0,
            Mode::Timer => self.timer_rem_ms = self.timer_total_secs * 1000,
        }
    }
}

impl Gadget for TimerStopwatchGadget {
    fn id(&self) -> &'static str {
        "timer_stopwatch"
    }
    fn name(&self) -> &'static str {
        "Timer & Stopwatch"
    }
    fn description(&self) -> &'static str {
        "Precision Aero stopwatch & countdown timer with audible completion alert."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 134.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((200.0, 162.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        if self.running {
            100
        } else {
            60000
        }
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("timer_total_secs").and_then(|v| v.as_u64()) {
            self.timer_total_secs = v.clamp(10, 7200);
            if !self.running {
                self.timer_rem_ms = self.timer_total_secs * 1000;
            }
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert(
            "timer_total_secs".into(),
            Value::Number(self.timer_total_secs.into()),
        );
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        if !self.running {
            return GadgetAction::None;
        }
        if self.mode == Mode::Timer && self.current_timer_ms() == 0 {
            self.running = false;
            self.started_at = None;
            self.timer_rem_ms = 0;
            self.finished_flash = true;
            play_notify_sound();
            return GadgetAction::Redraw;
        }
        GadgetAction::Redraw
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
        let half = (w - 18.0) * 0.5;
        if pt_in_rect(pt.x, pt.y, 8.0, 26.0, half, 20.0) {
            if self.mode != Mode::Stopwatch {
                self.running = false;
                self.started_at = None;
                self.mode = Mode::Stopwatch;
                self.finished_flash = false;
            }
            return GadgetAction::Redraw;
        }
        if pt_in_rect(pt.x, pt.y, 10.0 + half, 26.0, half, 20.0) {
            if self.mode != Mode::Timer {
                self.running = false;
                self.started_at = None;
                self.mode = Mode::Timer;
                self.finished_flash = false;
            }
            return GadgetAction::Redraw;
        }

        if self.mode == Mode::Timer && !self.running && pt.y >= 82.0 && pt.y <= 102.0 {
            let bw = (w - 24.0) / 3.0;
            if pt_in_rect(pt.x, pt.y, 9.0, 82.0, bw, 20.0) {
                self.timer_total_secs = self.timer_total_secs.saturating_sub(60).max(30);
            } else if pt_in_rect(pt.x, pt.y, 12.0 + bw, 82.0, bw, 20.0) {
                self.timer_total_secs = (self.timer_total_secs + 60).min(7200);
            } else if pt_in_rect(pt.x, pt.y, 15.0 + bw * 2.0, 82.0, bw, 20.0) {
                self.timer_total_secs = (self.timer_total_secs + 300).min(7200);
            }
            self.timer_rem_ms = self.timer_total_secs * 1000;
            self.finished_flash = false;
            return GadgetAction::RedrawAndSave;
        }

        let by = h - 30.0;
        let bw = (w - 22.0) * 0.5;
        if pt_in_rect(pt.x, pt.y, 8.0, by, bw, 22.0) {
            self.toggle_run();
            return GadgetAction::Redraw;
        }
        if pt_in_rect(pt.x, pt.y, 14.0 + bw, by, bw, 22.0) {
            self.reset();
            return GadgetAction::Redraw;
        }
        GadgetAction::None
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Stopwatch & Timer"), hovered, focused, 3.5);
        let half = (w - 18.0) * 0.5;
        c.draw_aero_button(8.0, 26.0, half, 19.0, "Stopwatch", false, self.mode == Mode::Stopwatch);
        c.draw_aero_button(10.0 + half, 26.0, half, 19.0, "Timer", false, self.mode == Mode::Timer);

        let display_str = match self.mode {
            Mode::Stopwatch => {
                let ms = self.current_sw_ms();
                let secs = ms / 1000;
                let mins = secs / 60;
                let s = secs % 60;
                let d = (ms % 1000) / 100;
                format!("{:02}:{:02}.{}", mins, s, d)
            }
            Mode::Timer => {
                let d = Duration::from_millis(self.current_timer_ms() + if self.running { 900 } else { 0 });
                let s = d.as_secs();
                format!("{:02}:{:02}", s / 60, s % 60)
            }
        };

        let lcd_bg = if self.finished_flash {
            rgba(180, 62, 30, 0.55)
        } else {
            c.pal.meter_track
        };
        c.fill_rounded_rect(9.0, 49.0, w - 18.0, 31.0, 2.5, lcd_bg);
        c.draw_rounded_rect(9.0, 49.0, w - 18.0, 31.0, 2.5, c.pal.border_inner, 1.0);
        c.draw_text(&display_str, 10.0, 49.0, w - 20.0, 31.0, 21.0, FontWeight::Bold, Align::Center, c.pal.text_primary, c.is_dark());

        if self.mode == Mode::Timer && !self.running {
            let bw = (w - 24.0) / 3.0;
            c.draw_aero_button(9.0, 83.0, bw, 18.0, "-1m", hovered, false);
            c.draw_aero_button(12.0 + bw, 83.0, bw, 18.0, "+1m", hovered, false);
            c.draw_aero_button(15.0 + bw * 2.0, 83.0, bw, 18.0, "+5m", hovered, false);
        }

        let by = h - 29.0;
        let bw = (w - 22.0) * 0.5;
        let run_lbl = if self.running { "Pause" } else { "Start" };
        c.draw_aero_button(8.0, by, bw, 22.0, run_lbl, hovered, !self.running);
        c.draw_aero_button(14.0 + bw, by, bw, 22.0, "Reset", hovered, false);
    }
}
