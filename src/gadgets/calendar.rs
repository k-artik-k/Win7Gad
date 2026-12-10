use std::collections::HashMap;
use chrono::{Datelike, NaiveDate};
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::system_info::win32_local_now;
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct CalendarGadget {
    start_monday: bool,
    force_month_view: bool,
    view_year: Option<i32>,
    view_month: Option<u32>,
    last_day: u32,
}

impl CalendarGadget {
    pub fn new() -> Self {
        Self {
            start_monday: false,
            force_month_view: false,
            view_year: None,
            view_month: None,
            last_day: 0,
        }
    }

    fn displayed_ym(&self) -> (i32, u32) {
        let now = win32_local_now().0;
        (
            self.view_year.unwrap_or(now.year()),
            self.view_month.unwrap_or(now.month()),
        )
    }

    fn shift_month(&mut self, delta: i32) {
        let (mut y, mut m) = self.displayed_ym();
        let mut total = (y * 12 + (m as i32 - 1)) + delta;
        if total < 1200 {
            total = 1200;
        }
        y = total.div_euclid(12);
        m = (total.rem_euclid(12) + 1) as u32;
        self.view_year = Some(y);
        self.view_month = Some(m);
    }
}

impl Gadget for CalendarGadget {
    fn id(&self) -> &'static str {
        "calendar"
    }
    fn name(&self) -> &'static str {
        "Calendar"
    }
    fn description(&self) -> &'static str {
        "Classic Windows 7 Calendar with orange day sheet and expandable monthly grid."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "cal_single_orange"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 166.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((268.0, 188.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        30000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("start_monday").and_then(|v| v.as_bool()) {
            self.start_monday = v;
        }
        if let Some(v) = s.get("force_month_view").and_then(|v| v.as_bool()) {
            self.force_month_view = v;
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("start_monday".into(), Value::Bool(self.start_monday));
        m.insert("force_month_view".into(), Value::Bool(self.force_month_view));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "start_monday".into(),
                label: "Week Starts on Monday".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.start_monday),
            },
            SettingField {
                key: "force_month_view".into(),
                label: "Show Month Grid in Small Size".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.force_month_view),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        let d = win32_local_now().0.day();
        if d != self.last_day {
            self.last_day = d;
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
        let is_wide = w > 210.0;
        let show_month = is_wide || self.force_month_view;
        if show_month {
            let gx = if is_wide { 132.0 } else { 8.0 };
            let gw = w - gx - 8.0;
            if pt_in_rect(pt.x, pt.y, gx, 12.0, 26.0, 22.0) {
                self.shift_month(-1);
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, gx + gw - 26.0, 12.0, 26.0, 22.0) {
                self.shift_month(1);
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, gx + 28.0, 12.0, gw - 56.0, 22.0) {
                self.view_year = None;
                self.view_month = None;
                return GadgetAction::Redraw;
            }
        }
        // Clicking the date sheet toggles compact Day vs Month view
        if !is_wide {
            self.force_month_view = !self.force_month_view;
            return GadgetAction::RedrawAndSave;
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
        let is_wide = w > 210.0;
        let now = win32_local_now().0;

        if is_wide {
            c.draw_bitmap("cal_double_bkg", 2.0, 2.0, w - 4.0, h - 4.0, 1.0);
            draw_day_sheet(c, now, 10.0, 10.0, 118.0, h - 22.0);
            let (vy, vm) = self.displayed_ym();
            draw_month_grid(
                c,
                vy,
                vm,
                now.date_naive(),
                self.start_monday,
                134.0,
                14.0,
                w - 144.0,
                h - 28.0,
                true,
            );
        } else if self.force_month_view {
            c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 3.5);
            let (vy, vm) = self.displayed_ym();
            draw_month_grid(
                c,
                vy,
                vm,
                now.date_naive(),
                self.start_monday,
                8.0,
                10.0,
                w - 16.0,
                h - 20.0,
                c.is_dark(),
            );
        } else {
            draw_day_sheet(c, now, 4.0, 4.0, w - 8.0, h - 8.0);
            if hovered || focused {
                c.draw_rounded_rect(4.0, 4.0, w - 8.0, h - 8.0, 4.0, c.pal.border_focus, 1.0);
            }
        }
    }
}

fn draw_day_sheet(
    c: &mut Canvas,
    now: chrono::DateTime<chrono::FixedOffset>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    c.draw_bitmap("cal_single_orange", x, y, w, h, 1.0);
    c.draw_bitmap("cal_rings", x + w * 0.14, y - 2.0, w * 0.72, 22.0, 0.95);

    let month_str = now.format("%B").to_string().to_uppercase();
    let day_num = now.format("%d").to_string();
    let weekday = now.format("%A").to_string();

    c.draw_text(
        &month_str,
        x + 8.0,
        y + h * 0.17,
        w - 16.0,
        20.0,
        11.5,
        FontWeight::Bold,
        Align::Center,
        rgba(255, 255, 255, 0.96),
        true,
    );
    c.draw_text(
        &day_num,
        x + 8.0,
        y + h * 0.30,
        w - 16.0,
        h * 0.44,
        46.0,
        FontWeight::Bold,
        Align::Center,
        rgba(46, 36, 30, 0.94),
        false,
    );
    c.draw_text(
        &weekday,
        x + 8.0,
        y + h * 0.76,
        w - 16.0,
        20.0,
        12.0,
        FontWeight::SemiBold,
        Align::Center,
        rgba(84, 58, 42, 0.92),
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_month_grid(
    c: &mut Canvas,
    year: i32,
    month: u32,
    today: NaiveDate,
    start_monday: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    light_text: bool,
) {
    let txt_col = if light_text {
        rgba(245, 248, 255, 0.96)
    } else {
        rgba(22, 34, 48, 0.96)
    };
    let mut_col = if light_text {
        rgba(195, 210, 232, 0.80)
    } else {
        rgba(70, 90, 114, 0.85)
    };

    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
    let title = first.format("%b %Y").to_string();
    c.draw_text(
        "<",
        x,
        y,
        20.0,
        20.0,
        12.0,
        FontWeight::Bold,
        Align::Center,
        txt_col,
        light_text,
    );
    c.draw_text(
        &title,
        x + 20.0,
        y,
        w - 40.0,
        20.0,
        11.5,
        FontWeight::Bold,
        Align::Center,
        txt_col,
        light_text,
    );
    c.draw_text(
        ">",
        x + w - 20.0,
        y,
        20.0,
        20.0,
        12.0,
        FontWeight::Bold,
        Align::Center,
        txt_col,
        light_text,
    );

    let headers = if start_monday {
        ["M", "T", "W", "T", "F", "S", "S"]
    } else {
        ["S", "M", "T", "W", "T", "F", "S"]
    };
    let col_w = w / 7.0;
    let hdr_y = y + 22.0;
    for (i, hd) in headers.iter().enumerate() {
        c.draw_text(
            hd,
            x + (i as f32) * col_w,
            hdr_y,
            col_w,
            16.0,
            9.5,
            FontWeight::Bold,
            Align::Center,
            mut_col,
            light_text,
        );
    }

    let first_wd = if start_monday {
        first.weekday().num_days_from_monday()
    } else {
        first.weekday().num_days_from_sunday()
    };
    let next_m = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .unwrap_or(today);
    let days_in_month = (next_m - first).num_days().clamp(28, 31) as u32;

    let grid_y = hdr_y + 18.0;
    let row_h = ((h - 42.0) / 6.0).max(16.0);
    for day in 1..=days_in_month {
        let cell = (first_wd + day - 1) as usize;
        let col = cell % 7;
        let row = cell / 7;
        let cx = x + (col as f32) * col_w;
        let cy = grid_y + (row as f32) * row_h;
        let is_today = year == today.year() && month == today.month() && day == today.day();
        if is_today {
            c.fill_rounded_rect(
                cx + 1.0,
                cy + 1.0,
                col_w - 2.0,
                row_h - 2.0,
                2.5,
                rgba(228, 118, 36, 0.92),
            );
        }
        c.draw_text(
            &day.to_string(),
            cx,
            cy,
            col_w,
            row_h,
            10.0,
            if is_today {
                FontWeight::Bold
            } else {
                FontWeight::Normal
            },
            Align::Center,
            if is_today {
                rgba(255, 255, 255, 1.0)
            } else {
                txt_col
            },
            light_text && !is_today,
        );
    }
}
