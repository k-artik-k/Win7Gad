use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use serde_json::Value;

use crate::assets::assets;
use crate::gadgets::canvas::pt_in_rect;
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
        if self.folder.trim().is_empty() {
            return;
        }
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
        "Slide Show"
    }
    fn description(&self) -> &'static str {
        "Display a continuous slide show of your pictures."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_slideshow"
    }
    fn default_size(&self) -> (f32, f32) {
        (156.0, 108.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((234.0, 162.0))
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
        let cx = w * 0.5;
        let by = h - 24.0;
        if pt.y >= by - 2.0 {
            if pt_in_rect(pt.x, pt.y, cx - 28.0, by, 20.0, 17.0) {
                self.step(-1);
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, cx - 8.5, by, 17.0, 17.0) {
                self.paused = !self.paused;
                return GadgetAction::Redraw;
            }
            if pt_in_rect(pt.x, pt.y, cx + 8.5, by, 17.0, 17.0) {
                self.step(1);
                return GadgetAction::Redraw;
            }
        }
        GadgetAction::None
    }

    fn render(
        &self,
        c: &mut crate::gadgets::canvas::Canvas,
        _snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        _focused: bool,
    ) {
        // Authentic Win7 blank.png matte frame with crisp Aero glass bevel
        c.draw_bitmap("ss_blank", 0.0, 0.0, w, h, 1.0);
        c.draw_rounded_rect(0.5, 0.5, w - 1.0, h - 1.0, 3.0, rgba(226, 238, 252, 0.42), 1.1);
        let pad_x = w * (9.0 / 156.0);
        let pad_top = h * (8.0 / 108.0);
        let pad_bot = h * (11.0 / 108.0);
        let key = self.active_image_key();
        c.draw_bitmap_fit(
            &key,
            pad_x,
            pad_top,
            w - pad_x * 2.0,
            h - pad_top - pad_bot,
            self.cover_fit,
            1.0,
        );
        c.draw_rounded_rect(
            pad_x - 0.5,
            pad_top - 0.5,
            w - pad_x * 2.0 + 1.0,
            h - pad_top - pad_bot + 1.0,
            1.0,
            rgba(255, 255, 255, 0.24),
            1.0,
        );

        if hovered || self.paused {
            let cx = w * 0.5;
            let by = h - 25.0;
            c.draw_bitmap(
                if hovered { "ss_prev_hov" } else { "ss_prev_rest" },
                cx - 28.0,
                by,
                20.0,
                17.0,
                1.0,
            );
            let mid_key = if self.paused {
                if hovered { "ss_play_hov" } else { "ss_play_rest" }
            } else if hovered {
                "ss_pause_hov"
            } else {
                "ss_pause_rest"
            };
            c.draw_bitmap(mid_key, cx - 8.5, by, 17.0, 17.0, 1.0);
            c.draw_bitmap(
                if hovered { "ss_next_hov" } else { "ss_next_rest" },
                cx + 8.5,
                by,
                17.0,
                17.0,
                1.0,
            );
        }
    }
}
