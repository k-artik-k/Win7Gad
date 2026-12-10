use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use serde_json::Value;

use crate::assets::assets;
use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct SlideshowGadget {
    folder: String,
    interval_secs: u64,
    cover_fit: bool,
    paused: bool,
    files: Vec<String>,
    index: usize,
    last_advance: Instant,
    loaded_folder: String,
}

impl SlideshowGadget {
    pub fn new() -> Self {
        let mut s = Self {
            folder: String::new(),
            interval_secs: 10,
            cover_fit: true,
            paused: false,
            files: Vec::new(),
            index: 0,
            last_advance: Instant::now(),
            loaded_folder: String::new(),
        };
        s.scan_folder();
        s
    }

    fn scan_folder(&mut self) {
        self.files.clear();
        self.index = 0;
        self.loaded_folder = self.folder.clone();
        let path = PathBuf::from(self.folder.trim());
        if let Ok(entries) = std::fs::read_dir(path) {
            for ent in entries.flatten() {
                let p = ent.path();
                if !p.is_file() {
                    continue;
                }
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png") {
                        self.files.push(p.to_string_lossy().into_owned());
                        if self.files.len() >= 120 {
                            break;
                        }
                    }
                }
            }
        }
        self.files.sort();
    }

    fn active_image_key(&self) -> String {
        if let Some(path) = self.files.get(self.index) {
            if let Some(key) = assets().load_file_cached(path, 520) {
                return key;
            }
        }
        "slideshow_tulip".to_string()
    }

    fn step(&mut self, delta: isize) {
        if self.files.is_empty() {
            return;
        }
        let n = self.files.len() as isize;
        self.index = (((self.index as isize) + delta).rem_euclid(n)) as usize;
        self.last_advance = Instant::now();
    }
}

impl Gadget for SlideshowGadget {
    fn id(&self) -> &'static str {
        "slideshow"
    }
    fn name(&self) -> &'static str {
        "Picture Slide Show"
    }
    fn description(&self) -> &'static str {
        "Aero framed photo showcase cycling your Pictures folder or Win7 sample images."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "slideshow_tulip"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 128.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((228.0, 188.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        1000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("folder").and_then(|v| v.as_str()) {
            self.folder = v.to_string();
        }
        if let Some(v) = s.get("interval_secs").and_then(|v| v.as_u64()) {
            self.interval_secs = v.clamp(2, 600);
        }
        if let Some(v) = s.get("cover_fit").and_then(|v| v.as_bool()) {
            self.cover_fit = v;
        }
        if self.folder != self.loaded_folder {
            self.scan_folder();
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("folder".into(), Value::String(self.folder.clone()));
        m.insert("interval_secs".into(), Value::Number(self.interval_secs.into()));
        m.insert("cover_fit".into(), Value::Bool(self.cover_fit));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "folder".into(),
                label: "Pictures Folder".into(),
                kind: SettingKind::FolderPath,
                value: Value::String(self.folder.clone()),
            },
            SettingField {
                key: "interval_secs".into(),
                label: "Interval (sec)".into(),
                kind: SettingKind::IntRange { min: 2, max: 300 },
                value: Value::Number(self.interval_secs.into()),
            },
            SettingField {
                key: "cover_fit".into(),
                label: "Crop to Fill Frame".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.cover_fit),
            },
        ]
    }

    fn on_tick(&mut self, _snap: &ServiceSnapshot) -> GadgetAction {
        if !self.paused && !self.files.is_empty() && self.last_advance.elapsed().as_secs() >= self.interval_secs {
            self.step(1);
            return GadgetAction::Redraw;
        }
        GadgetAction::None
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
        if pt.y > h - 26.0 {
            if pt_in_rect(pt.x, pt.y, w * 0.5 - 38.0, h - 24.0, 24.0, 20.0) {
                self.step(-1);
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, w * 0.5 - 12.0, h - 24.0, 24.0, 20.0) {
                self.paused = !self.paused;
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, w * 0.5 + 14.0, h - 24.0, 24.0, 20.0) {
                self.step(1);
                return GadgetAction::Redraw;
            }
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, None, hovered, focused, 4.0);
        c.fill_rounded_rect(7.0, 7.0, w - 14.0, h - 14.0, 2.0, rgba(10, 14, 20, 0.72));

        let key = self.active_image_key();
        c.draw_bitmap_fit(&key, 8.0, 8.0, w - 16.0, h - 16.0, self.cover_fit, 1.0);
        c.draw_rect(8.0, 8.0, w - 16.0, h - 16.0, rgba(255, 255, 255, 0.32), 1.0);

        if hovered || self.paused {
            c.fill_rounded_rect(w * 0.5 - 42.0, h - 26.0, 84.0, 20.0, 3.0, rgba(12, 18, 28, 0.80));
            c.draw_text("◀", w * 0.5 - 38.0, h - 26.0, 24.0, 20.0, 11.0, FontWeight::Bold, Align::Center, rgba(255, 255, 255, 0.95), false);
            c.draw_text(
                if self.paused { "▶" } else { "❚❚" },
                w * 0.5 - 12.0,
                h - 26.0,
                24.0,
                20.0,
                10.5,
                FontWeight::Bold,
                Align::Center,
                rgba(255, 255, 255, 0.95),
                false,
            );
            c.draw_text("▶", w * 0.5 + 14.0, h - 26.0, 24.0, 20.0, 11.0, FontWeight::Bold, Align::Center, rgba(255, 255, 255, 0.95), false);
        }
    }
}
