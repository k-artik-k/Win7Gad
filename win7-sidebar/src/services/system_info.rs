use std::collections::VecDeque;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use windows::core::HSTRING;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
};
use windows::Win32::System::SystemInformation::{
    ComputerNameDnsHostname, GetComputerNameExW, GetLocalTime, GetSystemTimeAsFileTime,
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Default)]
pub struct DiskDriveInfo {
    pub root: String,
    pub label: String,
    pub drive_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_percent: u8,
}

#[derive(Debug, Clone, Default)]
pub struct BatteryMetrics {
    pub present: bool,
    pub ac_online: bool,
    pub charging: bool,
    pub percent: u8,
    pub remaining_secs: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct SystemMetrics {
    pub cpu_percent: f32,
    pub cpu_history: VecDeque<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_percent: u8,
    pub ram_history: VecDeque<f32>,
    pub uptime_secs: u64,
    pub process_count: u32,
    pub thread_count: u32,
    pub hostname: String,
    pub os_name: String,
    pub os_build: String,
    pub cpu_model: String,
    pub local_offset_secs: i32,
}

impl Default for SystemMetrics {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            cpu_history: VecDeque::with_capacity(48),
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            ram_percent: 0,
            ram_history: VecDeque::with_capacity(48),
            uptime_secs: 0,
            process_count: 0,
            thread_count: 0,
            hostname: read_hostname(),
            os_name: read_os_name(),
            os_build: read_os_build(),
            cpu_model: read_cpu_model(),
            local_offset_secs: 0,
        }
    }
}

pub fn win32_utc_now() -> DateTime<Utc> {
    let ft = unsafe { GetSystemTimeAsFileTime() };
    let ticks_100ns = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    // Windows FILETIME epoch: 1601-01-01; Unix epoch: 1970-01-01 = 11644473600 seconds
    const WIN_TO_UNIX_100NS: u64 = 116_444_736_000_000_000;
    let unix_100ns = ticks_100ns.saturating_sub(WIN_TO_UNIX_100NS);
    let secs = (unix_100ns / 10_000_000) as i64;
    let nanos = ((unix_100ns % 10_000_000) * 100) as u32;
    DateTime::<Utc>::from_timestamp(secs, nanos).unwrap_or_default()
}

pub fn win32_local_now() -> (DateTime<FixedOffset>, i32) {
    let utc = win32_utc_now();
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    let date = NaiveDate::from_ymd_opt(st.wYear as i32, st.wMonth as u32, st.wDay as u32)
        .unwrap_or_else(|| utc.date_naive());
    let time = NaiveTime::from_hms_milli_opt(
        st.wHour as u32,
        st.wMinute as u32,
        st.wSecond as u32,
        st.wMilliseconds as u32,
    )
    .unwrap_or_else(|| utc.time());
    let local_naive = NaiveDateTime::new(date, time);
    let raw_diff = (local_naive - utc.naive_utc()).num_seconds();
    // Round to nearest 15 minutes cleanly to avoid millisecond boundary jitter
    let rounded_mins = ((raw_diff as f64) / 900.0).round() as i32 * 15;
    let offset_secs = rounded_mins * 60;
    let offset = FixedOffset::east_opt(offset_secs).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    (utc.with_timezone(&offset), offset_secs)
}

#[derive(Default)]
pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    pub fn sample(&mut self) -> f32 {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }
        }
        let i = ft_u64(idle);
        let k = ft_u64(kernel);
        let u = ft_u64(user);
        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return 0.0;
        }
        let di = i.saturating_sub(self.prev_idle);
        let dk = k.saturating_sub(self.prev_kernel);
        let du = u.saturating_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = dk + du;
        if total == 0 {
            return 0.0;
        }
        let busy = total.saturating_sub(di);
        ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub fn sample_memory_and_uptime(metrics: &mut SystemMetrics, cpu: f32) {
    metrics.cpu_percent = cpu;
    if metrics.cpu_history.len() >= 48 {
        metrics.cpu_history.pop_front();
    }
    metrics.cpu_history.push_back(cpu);

    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut ms).is_ok() {
            let total = ms.ullTotalPhys as f64;
            let avail = ms.ullAvailPhys as f64;
            let used = (total - avail).max(0.0);
            metrics.ram_total_gb = (total / (1024.0 * 1024.0 * 1024.0)) as f32;
            metrics.ram_used_gb = (used / (1024.0 * 1024.0 * 1024.0)) as f32;
            metrics.ram_percent = ms.dwMemoryLoad.min(100) as u8;
            if metrics.ram_history.len() >= 48 {
                metrics.ram_history.pop_front();
            }
            metrics.ram_history.push_back(metrics.ram_percent as f32);
        }
        metrics.uptime_secs = GetTickCount64() / 1000;
    }

    let (_, offset) = win32_local_now();
    metrics.local_offset_secs = offset;

    unsafe {
        let mut perf = windows::Win32::System::ProcessStatus::PERFORMANCE_INFORMATION {
            cb: std::mem::size_of::<windows::Win32::System::ProcessStatus::PERFORMANCE_INFORMATION>()
                as u32,
            ..Default::default()
        };
        if windows::Win32::System::ProcessStatus::K32GetPerformanceInfo(
            &mut perf,
            perf.cb,
        )
        .as_bool()
        {
            metrics.process_count = perf.ProcessCount;
            metrics.thread_count = perf.ThreadCount;
        }
    }
}

pub fn sample_battery() -> BatteryMetrics {
    let mut ps = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut ps).is_err() {
            return BatteryMetrics::default();
        }
    }
    let no_battery = (ps.BatteryFlag & 128) != 0 || ps.BatteryFlag == 255;
    BatteryMetrics {
        present: !no_battery,
        ac_online: ps.ACLineStatus == 1,
        charging: (ps.BatteryFlag & 8) != 0,
        percent: if ps.BatteryLifePercent <= 100 {
            ps.BatteryLifePercent
        } else {
            100
        },
        remaining_secs: if ps.BatteryLifeTime != u32::MAX {
            Some(ps.BatteryLifeTime)
        } else {
            None
        },
    }
}

pub fn sample_disks() -> Vec<DiskDriveInfo> {
    let mut out = Vec::new();
    let mut buf = vec![0u16; 512];
    unsafe {
        let len = GetLogicalDriveStringsW(Some(&mut buf)) as usize;
        if len == 0 {
            return out;
        }
        let mut start = 0;
        while start < len {
            let Some(rel_end) = buf[start..len].iter().position(|&c| c == 0) else {
                break;
            };
            if rel_end == 0 {
                break;
            }
            let drive_w = &buf[start..start + rel_end];
            let root = String::from_utf16_lossy(drive_w);
            let root_h = HSTRING::from(&root);
            let dtype = GetDriveTypeW(&root_h);
            // 2 = removable, 3 = fixed, 4 = network
            if dtype == 2 || dtype == 3 || dtype == 4 {
                let mut free_avail = 0u64;
                let mut total = 0u64;
                let mut total_free = 0u64;
                if GetDiskFreeSpaceExW(
                    &root_h,
                    Some(&mut free_avail),
                    Some(&mut total),
                    Some(&mut total_free),
                )
                .is_ok()
                    && total > 0
                {
                    let mut vol_name = vec![0u16; 128];
                    let _ = GetVolumeInformationW(
                        &root_h,
                        Some(&mut vol_name),
                        None,
                        None,
                        None,
                        None,
                    );
                    let label_end = vol_name.iter().position(|&c| c == 0).unwrap_or(0);
                    let mut label = String::from_utf16_lossy(&vol_name[..label_end]);
                    if label.is_empty() {
                        label = match dtype {
                            2 => "Removable".to_string(),
                            4 => "Network".to_string(),
                            _ => "Local Disk".to_string(),
                        };
                    }
                    let used = total.saturating_sub(free_avail);
                    let pct = ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as u8;
                    out.push(DiskDriveInfo {
                        root: root.trim_end_matches('\\').to_string(),
                        label,
                        drive_type: match dtype {
                            2 => "USB",
                            4 => "Net",
                            _ => "SSD/HDD",
                        }
                        .to_string(),
                        total_bytes: total,
                        free_bytes: free_avail,
                        used_percent: pct,
                    });
                }
            }
            start += rel_end + 1;
        }
    }
    out
}

fn read_hostname() -> String {
    let mut buf = vec![0u16; 128];
    let mut size = buf.len() as u32;
    unsafe {
        if GetComputerNameExW(
            ComputerNameDnsHostname,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok()
        {
            return String::from_utf16_lossy(&buf[..size as usize]);
        }
    }
    "WINDOWS-PC".to_string()
}

fn read_hklm_string(subkey: &str, value_name: &str) -> Option<String> {
    let sub_h = HSTRING::from(subkey);
    let val_h = HSTRING::from(value_name);
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &sub_h, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut ty = 0u32;
        let mut buf = vec![0u16; 256];
        let mut size = (buf.len() * 2) as u32;
        let res = RegQueryValueExW(
            hkey,
            &val_h,
            None,
            Some(&mut ty as *mut u32 as *mut _),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if res.is_err() || ty != REG_SZ.0 || size < 2 {
            return None;
        }
        let u16_len = ((size as usize) / 2).min(buf.len());
        let end = buf[..u16_len]
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(u16_len);
        Some(String::from_utf16_lossy(&buf[..end]).trim().to_string())
    }
}

fn read_os_build() -> String {
    let disp = read_hklm_string(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "DisplayVersion",
    )
    .unwrap_or_default();
    let bld = read_hklm_string(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuild",
    )
    .unwrap_or_default();
    if disp.is_empty() {
        format!("Build {}", bld)
    } else {
        format!("{} ({})", disp, bld)
    }
}

fn read_os_name() -> String {
    let raw = read_hklm_string(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".to_string());
    let bld_num: u32 = read_hklm_string(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuild",
    )
    .and_then(|s| s.parse().ok())
    .unwrap_or(0);
    // Win11 keeps ProductName "Windows 10 ..." in registry for compatibility; fix display cleanly above build 22000
    if bld_num >= 22000 && raw.contains("Windows 10") {
        raw.replace("Windows 10", "Windows 11")
    } else {
        raw
    }
}

fn read_cpu_model() -> String {
    read_hklm_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "x64 Processor".to_string())
}
