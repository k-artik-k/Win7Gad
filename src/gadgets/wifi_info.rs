use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction};
use crate::services::{ServiceNeeds, ServiceSnapshot};
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField};

pub struct WifiInfoGadget {
    last_key: (bool, u32, String),
}

impl WifiInfoGadget {
    pub fn new() -> Self {
        Self {
            last_key: (false, 999, String::new()),
        }
    }
}

impl Gadget for WifiInfoGadget {
    fn id(&self) -> &'static str {
        "wifi_info"
    }
    fn name(&self) -> &'static str {
        "Wi-Fi Monitor"
    }
    fn description(&self) -> &'static str {
        "Native Win32 WLAN SSID, signal bars, Rx/Tx link speed, and security encryption."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Modern
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 124.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((212.0, 152.0))
    }
    fn service_needs(&self) -> ServiceNeeds {
        ServiceNeeds {
            wifi: true,
            ..Default::default()
        }
    }
    fn tick_interval_ms(&self) -> u32 {
        3000
    }

    fn apply_settings(&mut self, _s: &HashMap<String, Value>) {}
    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn on_tick(&mut self, snap: &ServiceSnapshot) -> GadgetAction {
        let k = (snap.wifi.connected, snap.wifi.signal_percent, snap.wifi.ssid.clone());
        if k != self.last_key {
            self.last_key = k;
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
        c.draw_aero_frame(2.0, 2.0, w - 4.0, h - 4.0, Some("Wi-Fi Signal"), hovered, focused, 3.5);
        let wf = &snap.wifi;

        // 5-bar signal visualizer
        let active_bars = if !wf.connected {
            0
        } else {
            ((wf.signal_percent as f32 / 20.0).ceil() as usize).clamp(1, 5)
        };
        let bx = 12.0;
        let base_y = 66.0;
        for i in 0..5 {
            let bh = 7.0 + (i as f32) * 6.0;
            let bar_x = bx + (i as f32) * 8.0;
            let bar_col = if i < active_bars {
                if wf.signal_percent >= 50 {
                    rgba(92, 224, 134, 0.96)
                } else {
                    rgba(255, 198, 76, 0.96)
                }
            } else {
                c.pal.meter_track
            };
            c.fill_rounded_rect(bar_x, base_y - bh, 5.5, bh, 1.0, bar_col);
        }

        let sig_txt = if wf.connected {
            format!("{}%", wf.signal_percent)
        } else {
            "Off".to_string()
        };
        c.draw_text(&sig_txt, 58.0, 32.0, w - 68.0, 24.0, 19.0, FontWeight::Bold, Align::Right, c.pal.text_primary, c.is_dark());

        let ssid = if wf.connected && !wf.ssid.is_empty() {
            wf.ssid.as_str()
        } else if wf.adapter_present {
            "Not Connected"
        } else {
            "No Wi-Fi Adapter"
        };
        c.draw_text(ssid, 58.0, 56.0, w - 68.0, 16.0, 10.5, FontWeight::SemiBold, Align::Right, c.pal.accent_bright, c.is_dark());

        c.draw_line(10.0, 76.0, w - 10.0, 76.0, c.pal.divider, 1.0);

        if wf.connected {
            let spd = format!("Link: ↓{} / ↑{} Mbps", wf.rx_mbps, wf.tx_mbps);
            c.draw_text(&spd, 10.0, 81.0, w - 20.0, 15.0, 9.8, FontWeight::SemiBold, Align::Left, c.pal.text_primary, c.is_dark());
            let sec = format!(
                "{} • {}",
                pretty_auth(&wf.auth),
                pretty_cipher(&wf.cipher)
            );
            c.draw_text(&sec, 10.0, h - 22.0, w - 20.0, 15.0, 9.2, FontWeight::Normal, Align::Left, c.pal.text_secondary, c.is_dark());
        } else {
            let desc = if wf.iface_desc.is_empty() {
                "WLAN interface offline".to_string()
            } else {
                wf.iface_desc.clone()
            };
            c.draw_text(&desc, 10.0, 86.0, w - 20.0, 28.0, 9.5, FontWeight::Normal, Align::Left, c.pal.text_muted, c.is_dark());
        }
    }
}

fn pretty_auth(s: &str) -> &str {
    if s.contains("WPA3") {
        "WPA3"
    } else if s.contains("RSNA_PSK") {
        "WPA2-Personal"
    } else if s.contains("RSNA") {
        "WPA2-Enterprise"
    } else {
        s
    }
}

fn pretty_cipher(s: &str) -> &str {
    if s.contains("CCMP") {
        "AES"
    } else if s.contains("GCMP") {
        "GCMP"
    } else {
        s
    }
}
