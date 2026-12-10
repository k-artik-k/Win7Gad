pub mod audio;
pub mod clipboard;
pub mod http;
pub mod media;
pub mod network;
pub mod rss;
pub mod system_info;
pub mod weather;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, RwLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::services::audio::{sample_audio, AudioMetrics};
use crate::services::clipboard::ClipboardEntry;
use crate::services::network::{sample_wifi, NetworkMetrics, NetworkSampler, WifiMetrics};
use crate::services::rss::{fetch_rss, preset_feeds, RssFeed};
use crate::services::system_info::{
    sample_battery, sample_disks, sample_memory_and_uptime, win32_local_now, BatteryMetrics,
    CpuSampler, DiskDriveInfo, SystemMetrics,
};
use crate::services::weather::{fetch_weather, load_weather_cache, WeatherReport};

pub const WM_APP_SERVICE_TICK: u32 = WM_APP + 220;

#[derive(Debug, Clone, Copy, Default)]
pub struct ServiceNeeds {
    pub sys: bool,
    pub disks: bool,
    pub battery: bool,
    pub net: bool,
    pub wifi: bool,
    pub audio: bool,
    pub media: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ServiceSnapshot {
    pub sys: SystemMetrics,
    pub disks: Vec<DiskDriveInfo>,
    pub battery: BatteryMetrics,
    pub net: NetworkMetrics,
    pub wifi: WifiMetrics,
    pub audio: AudioMetrics,
    pub media: crate::services::media::MediaMetrics,
    pub clipboard: VecDeque<ClipboardEntry>,
    pub weather_by_city: std::collections::HashMap<String, WeatherReport>,
    pub rss_by_url: std::collections::HashMap<String, RssFeed>,
}

pub struct ServiceHub {
    pub snapshot: Arc<RwLock<ServiceSnapshot>>,
    needs: Arc<Mutex<ServiceNeeds>>,
    stop_flag: Arc<AtomicBool>,
    notify_hwnd: isize,
    in_flight_weather: Arc<Mutex<std::collections::HashSet<String>>>,
    in_flight_rss: Arc<Mutex<std::collections::HashSet<String>>>,
}

impl ServiceHub {
    pub fn start(notify_hwnd: HWND) -> Arc<Self> {
        let mut init_snap = ServiceSnapshot::default();
        init_snap.disks = sample_disks();
        init_snap.battery = sample_battery();
        init_snap.audio = sample_audio();
        // Pre-seed default cached weather if present
        if let Some(cached) = load_weather_cache("Seattle") {
            init_snap.weather_by_city.insert("seattle".to_string(), cached);
        } else {
            init_snap
                .weather_by_city
                .insert("seattle".to_string(), WeatherReport::default());
        }
        // Seed placeholder RSS feed until network responds
        let (def_url, def_name) = preset_feeds()[0];
        init_snap.rss_by_url.insert(
            def_url.to_string(),
            RssFeed {
                title: def_name.to_string(),
                items: Vec::new(),
            },
        );

        let hub = Arc::new(Self {
            snapshot: Arc::new(RwLock::new(init_snap)),
            needs: Arc::new(Mutex::new(ServiceNeeds::default())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            notify_hwnd: notify_hwnd.0 as isize,
            in_flight_weather: Arc::new(Mutex::new(std::collections::HashSet::new())),
            in_flight_rss: Arc::new(Mutex::new(std::collections::HashSet::new())),
        });

        let h = Arc::clone(&hub);
        std::thread::Builder::new()
            .name("win7sidebar-poll".to_string())
            .spawn(move || h.poll_loop())
            .expect("Failed to spawn service poller");

        hub
    }

    pub fn update_needs(&self, needs: ServiceNeeds) {
        if let Ok(mut n) = self.needs.lock() {
            *n = needs;
        }
    }

    pub fn push_clipboard_entry(&self, text: String) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let truncated: String = trimmed.chars().take(600).collect();
        let (now, _) = win32_local_now();
        let ts = now.format("%H:%M:%S").to_string();
        if let Ok(mut s) = self.snapshot.write() {
            if let Some(front) = s.clipboard.front() {
                if front.text == truncated {
                    return;
                }
            }
            s.clipboard.retain(|e| e.text != truncated);
            if s.clipboard.len() >= 24 {
                s.clipboard.pop_back();
            }
            s.clipboard.push_front(ClipboardEntry {
                text: truncated,
                timestamp: ts,
            });
        }
        self.notify_ui();
    }

    pub fn trigger_weather_fetch(self: &Arc<Self>, city: &str, force: bool) {
        let key = city.trim().to_lowercase();
        let key = if key.is_empty() {
            "seattle".to_string()
        } else {
            key
        };
        if !force {
            if let Ok(s) = self.snapshot.read() {
                if let Some(existing) = s.weather_by_city.get(&key) {
                    if existing.fetched_ok {
                        return;
                    }
                }
            }
            if let Some(cached) = load_weather_cache(&key) {
                if let Ok(mut s) = self.snapshot.write() {
                    s.weather_by_city.insert(key.clone(), cached);
                }
            }
        }
        {
            let Ok(mut set) = self.in_flight_weather.lock() else {
                return;
            };
            if set.contains(&key) {
                return;
            }
            set.insert(key.clone());
        }
        let hub = Arc::clone(self);
        let city_q = city.trim().to_string();
        std::thread::spawn(move || {
            if let Ok(report) = fetch_weather(&city_q) {
                if let Ok(mut s) = hub.snapshot.write() {
                    s.weather_by_city.insert(key.clone(), report);
                }
                hub.notify_ui();
            }
            if let Ok(mut set) = hub.in_flight_weather.lock() {
                set.remove(&key);
            }
        });
    }

    pub fn trigger_rss_fetch(self: &Arc<Self>, url: &str, force: bool) {
        let key = url.trim().to_string();
        if key.is_empty() {
            return;
        }
        if !force {
            if let Ok(s) = self.snapshot.read() {
                if let Some(feed) = s.rss_by_url.get(&key) {
                    if !feed.items.is_empty() {
                        return;
                    }
                }
            }
        }
        {
            let Ok(mut set) = self.in_flight_rss.lock() else {
                return;
            };
            if set.contains(&key) {
                return;
            }
            set.insert(key.clone());
        }
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            if let Ok(feed) = fetch_rss(&key) {
                if let Ok(mut s) = hub.snapshot.write() {
                    s.rss_by_url.insert(key.clone(), feed);
                }
                hub.notify_ui();
            }
            if let Ok(mut set) = hub.in_flight_rss.lock() {
                set.remove(&key);
            }
        });
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    fn notify_ui(&self) {
        if self.notify_hwnd != 0 {
            unsafe {
                let hwnd = HWND(self.notify_hwnd as *mut _);
                let _ = PostMessageW(hwnd, WM_APP_SERVICE_TICK, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn poll_loop(&self) {
        let mut cpu = CpuSampler::default();
        let mut net = NetworkSampler::default();
        let mut tick: u64 = 0;

        while !self.stop_flag.load(Ordering::Relaxed) {
            let needs = self.needs.lock().map(|n| *n).unwrap_or_default();
            let any_active = needs.sys
                || needs.disks
                || needs.battery
                || needs.net
                || needs.wifi
                || needs.audio
                || needs.media;

            if any_active {
                let cpu_val = if needs.sys { cpu.sample() } else { 0.0 };
                let disks_val = if needs.disks && tick % 8 == 0 {
                    Some(sample_disks())
                } else {
                    None
                };
                let bat_val = if needs.battery && tick % 4 == 0 {
                    Some(sample_battery())
                } else {
                    None
                };
                let wifi_val = if needs.wifi && tick % 3 == 0 {
                    Some(sample_wifi())
                } else {
                    None
                };
                let audio_val = if needs.audio {
                    Some(sample_audio())
                } else {
                    None
                };
                let media_val = if needs.media && tick % 2 == 0 {
                    Some(crate::services::media::sample_media())
                } else {
                    None
                };

                if let Ok(mut snap) = self.snapshot.write() {
                    if needs.sys {
                        sample_memory_and_uptime(&mut snap.sys, cpu_val);
                    }
                    if needs.net {
                        net.sample(&mut snap.net);
                    }
                    if let Some(d) = disks_val {
                        snap.disks = d;
                    }
                    if let Some(b) = bat_val {
                        snap.battery = b;
                    }
                    if let Some(w) = wifi_val {
                        snap.wifi = w;
                    }
                    if let Some(a) = audio_val {
                        snap.audio = a;
                    }
                    if let Some(m) = media_val {
                        snap.media = m;
                    }
                }
                self.notify_ui();
            }

            tick = tick.wrapping_add(1);
            let step_start = Instant::now();
            while step_start.elapsed() < Duration::from_secs(1) {
                if self.stop_flag.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}
