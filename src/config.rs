use crate::theme::AppearanceTheme;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockSide {
    Left,
    Right,
}

impl Default for DockSide {
    fn default() -> Self {
        Self::Right
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZOrderMode {
    Normal,
    AlwaysOnTop,
    DesktopLayer,
}

impl Default for ZOrderMode {
    fn default() -> Self {
        Self::DesktopLayer
    }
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
    pub opacity: u8, // 20..=100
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
        Self {
            version: 3,
            sidebar_visible: true,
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
                    docked: true,
                    dock_order: 0,
                    x: 100,
                    y: 40,
                    width: 132.0,
                    height: 132.0,
                    opacity: 100,
                    z_order: ZOrderMode::Normal,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-calendar-1".into(),
                    gadget_id: "calendar".into(),
                    docked: true,
                    dock_order: 1,
                    x: 100,
                    y: 190,
                    width: 132.0,
                    height: 140.0,
                    opacity: 100,
                    z_order: ZOrderMode::Normal,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-weather-1".into(),
                    gadget_id: "weather".into(),
                    docked: true,
                    dock_order: 2,
                    x: 100,
                    y: 344,
                    width: 132.0,
                    height: 76.0,
                    opacity: 100,
                    z_order: ZOrderMode::Normal,
                    settings: HashMap::new(),
                },
                GadgetInstanceConfig {
                    instance_id: "default-cpu-1".into(),
                    gadget_id: "cpu_ram".into(),
                    docked: true,
                    dock_order: 3,
                    x: 100,
                    y: 432,
                    width: 132.0,
                    height: 104.0,
                    opacity: 100,
                    z_order: ZOrderMode::Normal,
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
                if cfg.instances.is_empty() {
                    cfg.instances = AppConfig::default().instances;
                }
                for inst in &mut cfg.instances {
                    inst.opacity = inst.opacity.clamp(20, 100);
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
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json);
        }
    }
}
