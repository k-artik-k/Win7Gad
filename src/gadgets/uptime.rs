use std::collections::HashMap;
use chrono::Duration;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::system_info::win32_local_now;
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct UptimeGadget {
    last_secs: u64,
}

impl UptimeGadget {
    pub fn new() -> Self {
        Self { last_secs: 0 }
    }
}

impl Gadget for UptimeGadget {
    fn id(&self) -> &'static str {
        "uptime"
    }
    fn name(&self) -> &'static str {
        "System Uptime"
    }
    fn description(&self) -> &'static str {
        "Displays continuous Windows session uptime, boot time, hostname, and active processes."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "app_icon"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 108.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((198.0, 138.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            sys: true,
            ..Default::default()
        }
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        if snap.sys.uptime_secs != self.last_secs {
            self.last_secs = snap.sys.uptime_secs;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(&snap.sys.hostname), hovered, focused, 3.5);

        let secs = snap.sys.uptime_secs;
        let days = secs / 86400;
        let hrs = (secs % 86400) / 3600;
        let mins = (secs % 3600) / 60;
        let rem = secs % 60;
        let up_text = if days > 0 {
            format!("{}d {:02}:{:02}:{:02}", days, hrs, mins, rem)
        } else {
            format!("{:02}:{:02}:{:02}", hrs, mins, rem)
        };

        c.fill_rounded_rect(9.0, 28.0, w - 18.0, 34.0, 2.5, c.pal.meter_track);
        c.draw_rounded_rect(9.0, 28.0, w - 18.0, 34.0, 2.5, c.pal.border_inner, 1.0);
        c.draw_text(
            &up_text,
            10.0,
            28.0,
            w - 20.0,
            34.0,
            19.0,
            FontWeight::Bold,
            Align::Center,
            c.pal.accent_bright,
            c.is_dark(),
        );

        let boot_time = win32_local_now().0 - Duration::seconds(secs as i64);
        let boot_line = format!("Boot: {}", boot_time.format("%b %d %H:%M"));
        c.draw_text(&boot_line, 10.0, 66.0, w - 20.0, 15.0, 9.5, FontWeight::SemiBold, Align::Center, c.pal.text_secondary, c.is_dark());

        let proc_line = format!(
            "{} Procs • {} Threads",
            snap.sys.process_count, snap.sys.thread_count
        );
        c.draw_text(&proc_line, 10.0, h - 22.0, w - 20.0, 16.0, 9.5, FontWeight::Normal, Align::Center, c.pal.text_muted, c.is_dark());
    }
}
