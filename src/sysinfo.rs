// Сбор системной информации с роутера через оболочку.

use crate::telnet::TelnetConn;

#[derive(Clone, Default)]
pub struct SysInfo {
    pub uptime_sec: u64,
    pub loadavg: String,
    pub mem_total_kb: u64,
    pub mem_free_kb: u64,
    pub mem_available_kb: u64,
    pub cpu_temp: Option<String>,
    pub wan_ip: String,
    pub wan_gw: String,
    pub wan_mask: String,
    pub wan_iface: String,
    pub iptv_ip: String,
    pub lan_ip: String,
    pub lan_mask: String,
    pub dns: Vec<String>,
    pub route_default: String,
    pub wifi_clients_24: Vec<WifiClient>,
    pub wifi_clients_5: Vec<WifiClient>,
    pub arp: Vec<ArpEntry>,
    pub hosts: Vec<DhcpHost>,
    pub lan_ports: Vec<LanPort>,
    pub system_time: String,
    pub mem_used_pct: f32,
}

#[derive(Clone, Default)]
pub struct DhcpHost {
    pub mac: String,
    pub ip: String,
    pub name: String,
    pub port: String,
}

#[derive(Clone, Default)]
pub struct LanPort {
    pub name: String,
    pub link: bool,
    pub speed: String,
    pub duplex: String,
}

#[derive(Clone, Default)]
pub struct WifiClient {
    pub mac: String,
    pub aid: String,
    pub chan: String,
    pub txrate: String,
    pub rxrate: String,
    pub rssi: String,
    pub mode: String,
    pub time: String,
}

#[derive(Clone, Default)]
pub struct ArpEntry {
    pub ip: String,
    pub mac: String,
    pub iface: String,
}

pub fn collect(conn: &mut TelnetConn) -> SysInfo {
    let mut info = SysInfo::default();

    if let Ok(txt) = conn.cmd("cat /proc/uptime") {
        info.uptime_sec = txt
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<f64>().ok())
            .map(|f| f as u64)
            .unwrap_or(0);
    }
    if let Ok(txt) = conn.cmd("cat /proc/loadavg") {
        info.loadavg = txt.lines().next().unwrap_or("").trim().to_string();
    }
    if let Ok(txt) = conn.cmd("cat /proc/meminfo") {
        for line in txt.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let val: u64 = parts[1].parse().unwrap_or(0);
                match parts[0] {
                    "MemTotal:" => info.mem_total_kb = val,
                    "MemFree:" => info.mem_free_kb = val,
                    "MemAvailable:" => info.mem_available_kb = val,
                    _ => {}
                }
            }
        }
        if info.mem_total_kb > 0 {
            let used = info.mem_total_kb.saturating_sub(info.mem_free_kb);
            info.mem_used_pct = used as f32 / info.mem_total_kb as f32 * 100.0;
        }
    }
    if let Ok(txt) = conn.cmd("cat /proc/net/arp") {
        for line in txt.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 6 && p[3] != "00:00:00:00:00:00" {
                info.arp.push(ArpEntry {
                    ip: p[0].to_string(),
                    mac: p[3].to_string(),
                    iface: p[5].to_string(),
                });
            }
        }
    }
    // Интерфейсы: адреса и маски.
    if let Ok(txt) = conn.cmd("ifconfig") {
        let mut iface = String::new();
        for line in txt.lines() {
            let trimmed = line.trim();
            if !line.starts_with(' ') && !line.starts_with('\t') {
                iface = trimmed.split_whitespace().next().unwrap_or("").to_string();
            }
            if trimmed.starts_with("inet addr:") {
                let addr = trimmed
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix("addr:"))
                    .unwrap_or("")
                    .trim_start_matches("inet")
                    .to_string();
                let addr = if addr.is_empty() {
                    trimmed.split_whitespace().nth(1).unwrap_or("").trim_start_matches("addr:").to_string()
                } else {
                    addr
                };
                let mask = trimmed
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix("Mask:"))
                    .unwrap_or("")
                    .to_string();
                match iface.as_str() {
                    "br0" => {
                        info.lan_ip = addr.clone();
                        info.lan_mask = mask.clone();
                    }
                    "nbif1" => {
                        info.wan_ip = addr.clone();
                        info.wan_mask = mask.clone();
                        info.wan_iface = "nbif1".into();
                    }
                    "nbif2" => {
                        if info.iptv_ip.is_empty() {
                            info.iptv_ip = addr.clone();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("ip route") {
        for line in txt.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("default") {
                info.route_default = trimmed.to_string();
                if let Some(idx) = trimmed.find("via ") {
                    info.wan_gw = trimmed[idx + 4..].split_whitespace().next().unwrap_or("").to_string();
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("cat /etc/resolv.conf") {
        for line in txt.lines() {
            if let Some(rest) = line.trim().strip_prefix("nameserver") {
                let ip = rest.trim().to_string();
                if !ip.is_empty() && !info.dns.contains(&ip) {
                    info.dns.push(ip);
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("date") {
        info.system_time = txt.lines().next().unwrap_or("").trim().to_string();
    }
    if let Ok(txt) = conn.cmd("wlanconfig wlan0 list") {
        parse_wlan_list(&txt, &mut info.wifi_clients_24);
    }
    if let Ok(txt) = conn.cmd("wlanconfig wlan4 list") {
        parse_wlan_list(&txt, &mut info.wifi_clients_5);
    }
    // Устройства из таблицы DHCP: MAC, IP, имя и порт (нужны для подсказок и названий).
    if let Ok(txt) = conn.cmd("sendcmd 01 DB p DHCPSHostInfo") {
        if let Some(t) = crate::db::parse_table(&txt) {
            for row in &t.rows {
                let g = |k: &str| row.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let mac = g("MacAddr");
                if !mac.trim().is_empty() {
                    info.hosts.push(DhcpHost {
                        mac,
                        ip: g("IpAddr"),
                        name: g("HostName"),
                        port: g("PhyPort"),
                    });
                }
            }
        }
    }
    // Порты LAN: имя порта и живое состояние линка/скорости из коммутатора.
    if let Ok(txt) = conn.cmd("sendcmd 01 DB p LANInfo") {
        if let Some(t) = crate::db::parse_table(&txt) {
            for row in &t.rows {
                let g = |k: &str| row.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let name = g("LanName");
                if !name.starts_with("LAN") {
                    continue;
                }
                let sw = g("SWPortNo");
                let mut link = false;
                let mut speed_code = String::new();
                let mut duplex_code = String::new();
                if !sw.is_empty() {
                    if let Ok(st) = conn.cmd(&format!("switchtst -gplinkstatus {}", sw)) {
                        for line in st.lines() {
                            let l = line.trim();
                            if let Some(v) = l.strip_prefix("link = ") {
                                link = v.trim() == "1";
                            } else if let Some(v) = l.strip_prefix("speed = ") {
                                speed_code = v.trim().to_string();
                            } else if let Some(v) = l.strip_prefix("duplex = ") {
                                duplex_code = v.trim().to_string();
                            }
                        }
                    }
                }
                let speed = match speed_code.as_str() {
                    "0" => "10M",
                    "1" => "100M",
                    "2" => "1000M",
                    _ => "—",
                };
                let duplex = if !link {
                    "—"
                } else if duplex_code == "1" {
                    "Полный дуплекс"
                } else {
                    "Полудуплекс"
                };
                info.lan_ports.push(LanPort {
                    name,
                    link,
                    speed: if link { speed.to_string() } else { "—".to_string() },
                    duplex: duplex.to_string(),
                });
            }
        }
    }
    info
}

fn parse_wlan_list(txt: &str, out: &mut Vec<WifiClient>) {
    for line in txt.lines().skip(1) {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 6 && p[0].contains(':') {
            out.push(WifiClient {
                mac: p[0].to_string(),
                aid: p[1].to_string(),
                chan: p[2].to_string(),
                txrate: p[3].to_string(),
                rxrate: p[4].to_string(),
                rssi: p[5].to_string(),
                mode: p.last().map(|s| s.to_string()).unwrap_or_default(),
                time: p.get(7).map(|s| s.to_string()).unwrap_or_default(),
            });
        }
    }
}

pub fn fmt_uptime(sec: u64) -> String {
    let d = sec / 86400;
    let h = (sec % 86400) / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if d > 0 {
        format!("{d} д {h} ч {m} мин")
    } else if h > 0 {
        format!("{h} ч {m} мин")
    } else {
        format!("{m} мин {s} с")
    }
}
