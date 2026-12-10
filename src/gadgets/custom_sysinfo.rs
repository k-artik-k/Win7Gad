use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct CustomSysInfoGadget {
    title: String,
    show_os: bool,
    show_cpu: bool,
    show_ram: bool,
    show_ip: bool,
    show_uptime: bool,
    show_disk: bool,
    last_sig: (u64, u8),
}

impl CustomSysInfoGadget {
    pub fn new() -> Self {
        Self {
            title: "System Summary".to_string(),
            show_os: true,
            show_cpu: true,
            show_ram: true,
            show_ip: true,
            show_uptime: true,
            show_disk: true,
            last_sig: (0, 255),
        }
    }
}

impl Gadget for CustomSysInfoGadget {
    fn id(&self) -> &'static str {
        "custom_sysinfo"
    }
    fn name(&self) -> &'static str {
        "System Monitor"
    }
    fn description(&self) -> &'static str {
        "Configurable hardware & OS dashboard combining CPU, RAM, IP, disk & Windows build."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 154.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((224.0, 200.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            sys: true,
            disks: self.show_disk,
            net: self.show_ip,
            ..Default::default()
        }
    }
    fn tick_interval_ms(&self) -> u32 {
        2000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("title").and_then(|v| v.as_str()) {
            if !v.trim().is_empty() {
                self.title = v.to_string();
            }
        }
        if let Some(v) = s.get("show_os").and_then(|v| v.as_bool()) {
            self.show_os = v;
        }
        if let Some(v) = s.get("show_cpu").and_then(|v| v.as_bool()) {
            self.show_cpu = v;
        }
        if let Some(v) = s.get("show_ram").and_then(|v| v.as_bool()) {
            self.show_ram = v;
        }
        if let Some(v) = s.get("show_ip").and_then(|v| v.as_bool()) {
            self.show_ip = v;
        }
        if let Some(v) = s.get("show_uptime").and_then(|v| v.as_bool()) {
            self.show_uptime = v;
        }
        if let Some(v) = s.get("show_disk").and_then(|v| v.as_bool()) {
            self.show_disk = v;
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("title".into(), Value::String(self.title.clone()));
        m.insert("show_os".into(), Value::Bool(self.show_os));
        m.insert("show_cpu".into(), Value::Bool(self.show_cpu));
        m.insert("show_ram".into(), Value::Bool(self.show_ram));
        m.insert("show_ip".into(), Value::Bool(self.show_ip));
        m.insert("show_uptime".into(), Value::Bool(self.show_uptime));
        m.insert("show_disk".into(), Value::Bool(self.show_disk));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField {
                key: "title".into(),
                label: "Header Title".into(),
                kind: SettingKind::Text { multiline: false },
                value: Value::String(self.title.clone()),
            },
            SettingField {
                key: "show_os".into(),
                label: "Windows Edition".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_os),
            },
            SettingField {
                key: "show_cpu".into(),
                label: "CPU Load".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_cpu),
            },
            SettingField {
                key: "show_ram".into(),
                label: "Memory Usage".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_ram),
            },
            SettingField {
                key: "show_ip".into(),
                label: "Local IPv4".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_ip),
            },
            SettingField {
                key: "show_uptime".into(),
                label: "Session Uptime".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_uptime),
            },
            SettingField {
                key: "show_disk".into(),
                label: "Primary Drive Free".into(),
                kind: SettingKind::Bool,
                value: Value::Bool(self.show_disk),
            },
        ]
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let k = (snap.sys.uptime_secs, snap.sys.cpu_percent.round() as u8);
        if k != self.last_sig {
            self.last_sig = k;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some(&self.title), hovered, focused, 3.5);

        let mut rows: Vec<(String, String)> = Vec::new();
        if self.show_os {
            let short_os = snap
                .sys
                .os_name
                .replace("Windows ", "Win")
                .replace(" Home Single Language", " Home SL")
                .replace(" Professional", " Pro");
            rows.push(("OS".into(), format!("{} {}", short_os, snap.sys.os_build)));
        }
        if self.show_cpu {
            let short_cpu = snap
                .sys
                .cpu_model
                .replace("(R)", "")
                .replace("(TM)", "")
                .replace(" with Radeon Graphics", "")
                .replace(" Processor", "")
                .trim()
                .to_string();
            rows.push(("CPU".into(), format!("{:.0}% {}", snap.sys.cpu_percent, short_cpu)));
        }
        if self.show_ram {
            rows.push((
                "RAM".into(),
                format!(
                    "{:.1}/{:.0} GB ({}%)",
                    snap.sys.ram_used_gb, snap.sys.ram_total_gb, snap.sys.ram_percent
                ),
            ));
        }
        if self.show_disk {
            if let Some(d) = snap.disks.first() {
                let free_g = (d.free_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
                rows.push(("Disk".into(), format!("{} {:.0} GB free", d.root, free_g)));
            }
        }
        if self.show_ip {
            rows.push(("IPv4".into(), snap.net.local_ipv4.clone()));
        }
        if self.show_uptime {
            let u = snap.sys.uptime_secs;
            rows.push(("Up".into(), format!("{}h {:02}m {:02}s", u / 3600, (u % 3600) / 60, u % 60)));
        }

        let max_ch = if w > 180.0 { 28 } else { 18 };
        let n = rows.len().max(1);
        let row_h = ((h - 32.0) / (n as f32)).min(28.0);
        for (i, (k, v)) in rows.into_iter().enumerate() {
            let ry = 26.0 + (i as f32) * row_h;
            c.fill_rounded_rect(7.0, ry + 1.0, w - 14.0, row_h - 3.0, 2.0, c.pal.surface_subtle);
            c.draw_text(&k, 10.0, ry, 34.0, row_h, 9.2, FontWeight::Bold, Align::Left, c.pal.accent_bright, c.is_dark());
            let trimmed = ellipsize(&v, max_ch);
            c.draw_text(&trimmed, 44.0, ry, w - 52.0, row_h, 9.0, FontWeight::SemiBold, Align::Right, c.pal.text_primary, c.is_dark());
        }
    }
}

fn ellipsize(s: &str, max_chars: usize) -> String {
    let cnt = s.chars().count();
    if cnt <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", head.trim_end())
    }
}
