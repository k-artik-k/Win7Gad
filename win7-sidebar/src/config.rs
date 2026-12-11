use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::theme::AppearanceTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZOrderMode {
    Normal,
    AlwaysOnTop,
    DesktopLayer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GadgetInstanceConfig {
    pub instance_id: String,
    pub gadget_id: String,
    pub docked: bool,
    pub dock_order: usize,
    pub x: i32,
    pub y: i32,
    pub width: f32,
    pub height: f32,
    pub opacity: u8,
    pub z_order: ZOrderMode,
    #[serde(default)]
    pub settings: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    pub sidebar_visible: bool,
    pub dock_side: DockSide,
    pub monitor_index: usize,
    pub sidebar_always_on_top: bool,
    pub sidebar_page: usize,
    pub theme: AppearanceTheme,
    pub auto_start: bool,
    pub instances: Vec<GadgetInstanceConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        // Compute crisp Windows 7 right-edge desktop placement directly on user's work area
        let mon = crate::win32::dpi::get_monitor_or_primary(0);
        let right_edge = mon.work_rect.right;
        let top_start = mon.work_rect.top + 22;

        Self {
            version: 4,
            // Authentic Windows 7 Desktop Gadgets mode: no permanent side strip on screen
            sidebar_visible: false,
            dock_side: DockSide::Right,
            monitor_index: 0,
            sidebar_always_on_top: false,
            sidebar_page: 0,
            theme: AppearanceTheme::Dark,
            auto_start: false,
            instances: vec![
                GadgetInstanceConfig {
                    instance_id: "default-clock-1".into(),
                    gadget_id: "analog_clock".into(),
                    docked: false,
                    dock_order: 0,
                    x: right_edge - 166,
                    y: top_start,
                    width: 138.0,
                    height: 138.0,
                    opacity: 100,
                    z_order: ZOrderMode::DesktopLayer,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-calendar-1".into(),
                    gadget_id: "calendar".into(),
                    docked: false,
                    dock_order: 1,
                    x: right_edge - 166,
                    y: top_start + 150,
                    width: 138.0,
                    height: 150.0,
                    opacity: 100,
                    z_order: ZOrderMode::DesktopLayer,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-cpu-1".into(),
                    gadget_id: "cpu_ram".into(),
                    docked: false,
                    dock_order: 2,
                    x: right_edge - 166,
                    y: top_start + 314,
                    width: 138.0,
                    height: 112.0,
                    opacity: 100,
                    z_order: ZOrderMode::DesktopLayer,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-weather-1".into(),
                    gadget_id: "weather".into(),
                    docked: false,
                    dock_order: 3,
                    x: right_edge - 294,
                    y: top_start + 440,
                    width: 264.0,
                    height: 194.0,
                    opacity: 100,
                    z_order: ZOrderMode::DesktopLayer,
                    settings: HashMap::new(),
                },
            ],
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Win7SidebarRust");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_file_path() -> PathBuf {
    app_data_dir().join("config.json")
}

impl AppConfig {
    pub fn load_or_default() -> Self {
        let p = config_file_path();
        if let Ok(text) = fs::read_to_string(&p) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
                if cfg.version < 4 {
                    // Upgrade legacy v3 side-rail config smoothly to authentic Windows 7 floating mode
                    let fresh = Self::default();
                    return fresh;
                }
                if cfg.instances.is_empty() {
                    cfg.instances = AppConfig::default().instances;
                }
                for inst in &mut cfg.instances {
                    inst.opacity = inst.opacity.clamp(20, 100);
                    inst.width = if inst.width.is_finite() {
                        inst.width.clamp(80.0, 520.0)
                    } else {
                        146.0
                    };
                    inst.height = if inst.height.is_finite() {
                        inst.height.clamp(60.0, 520.0)
                    } else {
                        146.0
                    };
                }
                return cfg;
            }
        }
        let cfg = Self::default();
        cfg.save();
        cfg
    }

    pub fn save(&self) {
        let p = config_file_path();
        let tmp = p.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp, &json).is_ok() && fs::rename(&tmp, &p).is_err() {
                let _ = fs::write(&p, &json);
                let _ = fs::remove_file(&tmp);
            }
        }
    }
}
