use std::collections::VecDeque;
use std::time::Instant;

use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetIpAddrTable, MIB_IF_TABLE2, MIB_IPADDRTABLE,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};

#[derive(Debug, Clone)]
pub struct NetworkMetrics {
    pub down_bps: f64,
    pub up_bps: f64,
    pub down_history: VecDeque<f32>,
    pub up_history: VecDeque<f32>,
    pub total_down_bytes: u64,
    pub total_up_bytes: u64,
    pub local_ipv4: String,
    pub active_iface: String,
}

impl Default for NetworkMetrics {
    fn default() -> Self {
        Self {
            down_bps: 0.0,
            up_bps: 0.0,
            down_history: VecDeque::with_capacity(48),
            up_history: VecDeque::with_capacity(48),
            total_down_bytes: 0,
            total_up_bytes: 0,
            local_ipv4: "127.0.0.1".to_string(),
            active_iface: "Disconnected".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct WifiMetrics {
    pub adapter_present: bool,
    pub connected: bool,
    pub ssid: String,
    pub signal_percent: u32,
    pub rx_mbps: u32,
    pub tx_mbps: u32,
    pub auth: String,
    pub cipher: String,
    pub iface_desc: String,
}

pub struct NetworkSampler {
    prev_rx: u64,
    prev_tx: u64,
    prev_time: Option<Instant>,
    session_base_rx: Option<u64>,
    session_base_tx: Option<u64>,
}

impl Default for NetworkSampler {
    fn default() -> Self {
        Self {
            prev_rx: 0,
            prev_tx: 0,
            prev_time: None,
            session_base_rx: None,
            session_base_tx: None,
        }
    }
}

impl NetworkSampler {
    pub fn sample(&mut self, metrics: &mut NetworkMetrics) {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let mut rx_sum = 0u64;
        let mut tx_sum = 0u64;
        let mut best_iface = String::new();
        let mut best_octets = 0u64;

        unsafe {
            if GetIfTable2(&mut table_ptr).is_ok() && !table_ptr.is_null() {
                let table = &*table_ptr;
                let rows = std::slice::from_raw_parts(
                    table.Table.as_ptr(),
                    table.NumEntries as usize,
                );
                for row in rows {
                    // 6 = Ethernet, 71 = IEEE 802.11 Wireless
                    let is_lan_or_wifi = row.Type == 6 || row.Type == 71;
                    let is_up = row.OperStatus == IfOperStatusUp;
                    // HardwareInterface bit (bit 0) avoids counting NDIS filter shims multiple times
                    let is_hw = (row.InterfaceAndOperStatusFlags._bitfield & 0x01) != 0;
                    if is_lan_or_wifi && is_up && is_hw {
                        rx_sum = rx_sum.saturating_add(row.InOctets);
                        tx_sum = tx_sum.saturating_add(row.OutOctets);
                        let tot = row.InOctets.saturating_add(row.OutOctets);
                        if tot >= best_octets {
                            best_octets = tot;
                            best_iface = utf16_z_str(&row.Description);
                        }
                    }
                }
                FreeMibTable(table_ptr as *const _);
            }
        }

        let now = Instant::now();
        if self.session_base_rx.is_none() {
            self.session_base_rx = Some(rx_sum);
            self.session_base_tx = Some(tx_sum);
        }
        metrics.total_down_bytes = rx_sum.saturating_sub(self.session_base_rx.unwrap_or(rx_sum));
        metrics.total_up_bytes = tx_sum.saturating_sub(self.session_base_tx.unwrap_or(tx_sum));

        if let Some(prev_t) = self.prev_time {
            let dt = now.duration_since(prev_t).as_secs_f64().max(0.1);
            metrics.down_bps = rx_sum.saturating_sub(self.prev_rx) as f64 / dt;
            metrics.up_bps = tx_sum.saturating_sub(self.prev_tx) as f64 / dt;
        }
        self.prev_rx = rx_sum;
        self.prev_tx = tx_sum;
        self.prev_time = Some(now);

        if metrics.down_history.len() >= 48 {
            metrics.down_history.pop_front();
        }
        metrics.down_history.push_back((metrics.down_bps / 1024.0) as f32);
        if metrics.up_history.len() >= 48 {
            metrics.up_history.pop_front();
        }
        metrics.up_history.push_back((metrics.up_bps / 1024.0) as f32);

        if !best_iface.is_empty() {
            metrics.active_iface = best_iface;
        } else {
            metrics.active_iface = "No Active Hardware NIC".to_string();
        }
        metrics.local_ipv4 = query_primary_ipv4();
    }
}

fn query_primary_ipv4() -> String {
    unsafe {
        let mut size = 0u32;
        let _ = GetIpAddrTable(None, &mut size, false);
        if size < std::mem::size_of::<u32>() as u32 {
            return "—".to_string();
        }
        // Aligned u32 allocation guarantees alignment for MIB_IPADDRTABLE
        let words = ((size as usize) + 3) / 4;
        let mut buf = vec![0u32; words];
        let tbl_ptr = buf.as_mut_ptr() as *mut MIB_IPADDRTABLE;
        if GetIpAddrTable(Some(tbl_ptr), &mut size, false) == 0 {
            let tbl = &*tbl_ptr;
            let row_sz = std::mem::size_of_val(&tbl.table[0]);
            let avail_bytes = (size as usize).min(words * 4).saturating_sub(4);
            let max_rows = avail_bytes / row_sz.max(1);
            let count = (tbl.dwNumEntries as usize).min(max_rows);
            let rows = std::slice::from_raw_parts(tbl.table.as_ptr(), count);
            for r in rows {
                let ip = r.dwAddr.to_le_bytes();
                // Skip loopback 127.x and APIPA 0.0.0.0 / 169.254.x
                if ip[0] != 0 && ip[0] != 127 && !(ip[0] == 169 && ip[1] == 254) {
                    return format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
                }
            }
        }
    }
    "—".to_string()
}

pub fn sample_wifi() -> WifiMetrics {
    let mut res = WifiMetrics::default();
    unsafe {
        let mut neg_ver = 0u32;
        let mut client = HANDLE::default();
        if WlanOpenHandle(2, None, &mut neg_ver, &mut client) != 0 || client == INVALID_HANDLE_VALUE
        {
            return res;
        }

        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
            let list = &*list_ptr;
            let count = list.dwNumberOfItems as usize;
            res.adapter_present = count > 0;
            let ifaces = std::slice::from_raw_parts(list.InterfaceInfo.as_ptr(), count);
            for iface in ifaces {
                res.iface_desc = utf16_z_str(&iface.strInterfaceDescription);
                if iface.isState == wlan_interface_state_connected {
                    let mut data_size = 0u32;
                    let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
                    let qres = WlanQueryInterface(
                        client,
                        &iface.InterfaceGuid,
                        wlan_intf_opcode_current_connection,
                        None,
                        &mut data_size,
                        &mut data_ptr,
                        None,
                    );
                    if qres == 0 && !data_ptr.is_null() {
                        let attr = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                        let assoc = &attr.wlanAssociationAttributes;
                        let ssid_len = (assoc.dot11Ssid.uSSIDLength as usize).min(32);
                        res.connected = true;
                        res.ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..ssid_len])
                            .to_string();
                        res.signal_percent = assoc.wlanSignalQuality;
                        res.rx_mbps = assoc.ulRxRate / 1000;
                        res.tx_mbps = assoc.ulTxRate / 1000;
                        res.auth = match attr.wlanSecurityAttributes.dot11AuthAlgorithm.0 {
                            1 => "Open".to_string(),
                            2 => "Shared".to_string(),
                            3 => "WPA".to_string(),
                            4 => "WPA-PSK".to_string(),
                            5 => "WPA-None".to_string(),
                            6 => "WPA2-Ent".to_string(),
                            7 => "WPA2-PSK".to_string(),
                            8 => "WPA3-Ent".to_string(),
                            9 | 10 => "WPA3-SAE".to_string(),
                            other => format!("Auth({})", other),
                        };
                        res.cipher = match attr.wlanSecurityAttributes.dot11CipherAlgorithm.0 {
                            0 => "None".to_string(),
                            1 | 5 => "WEP".to_string(),
                            2 => "TKIP".to_string(),
                            4 => "AES-CCMP".to_string(),
                            6 => "BIP".to_string(),
                            8 => "GCMP".to_string(),
                            9 => "GCMP-256".to_string(),
                            other => format!("Cipher({})", other),
                        };
                        WlanFreeMemory(data_ptr);
                    }
                    break;
                }
            }
            WlanFreeMemory(list_ptr as *mut _);
        }
        let _ = WlanCloseHandle(client, None);
    }
    res
}

fn utf16_z_str(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}
